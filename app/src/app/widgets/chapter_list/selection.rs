//! Unified hit-testing, word selection, drag/scroll extension, and toolbar tap tracking.

use super::*;
use crate::app::*;

impl ChapterList {
    pub fn cancel_pending_reader_tap(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.reader_tap_timer);
        self.reader_tap_timer = Timer::empty();
        self.pending_reader_tap.clear();
        self.pending_tap_context = None;
    }

    pub fn cancel_reader_tap(&mut self, cx: &mut Cx) {
        self.word_tap.cancel();
        self.toolbar_tap.cancel();
        self.cancel_pending_reader_tap(cx);
    }

    pub fn would_begin_double_tap(&self, cx: &mut Cx, event: &Event) -> bool {
        self.word_tap
            .would_begin_second_press(event, self.reader_rect(cx))
    }

    pub fn defer_reader_tap(&mut self, cx: &mut Cx, actions: ActionsBuf) {
        if actions.is_empty() {
            return;
        }
        cx.extend_actions(std::mem::take(&mut self.pending_reader_tap));
        cx.stop_timer(self.reader_tap_timer);
        self.pending_reader_tap = actions;
        self.pending_tap_context = Some((
            READER_CONTENT_VERSION.load(Ordering::Relaxed),
            CURRENT_CHAPTER.load(Ordering::Relaxed),
        ));
        self.reader_tap_timer =
            cx.start_timeout(makepad_widgets::makepad_platform::event::finger::TAP_COUNT_TIME);
    }

    pub fn word_at_pointer(&self, cx: &mut Cx, abs: DVec2) -> Option<TextRange> {
        // Unlike drag selection, double-click must not snap blank margins to
        // an unrelated paragraph. Hit the painted glyph rather than its caret.
        for (id, widget, clip) in self.active_items(cx) {
            if !clip.contains(abs) {
                continue;
            }
            let paragraphs = PARAGRAPHS.read().unwrap();
            let paragraph = paragraphs.get(id)?;
            let offset = if let Some((_, _, runs)) = self
                .hit_runs
                .get(&widget.widget_uid())
                .filter(|(block, hash, _)| *block == id && *hash == reader_source_hash(paragraph))
            {
                let native =
                    crate::reader_hit::hit_word_index(runs, abs - widget.area().rect(cx).pos)?;
                self.text_map(id, paragraph)?.source_index(native)
            } else {
                self.hit_block_char(cx, abs)
                    .filter(|(block, _)| *block == id)?
                    .1
            };
            let text = readwise_core::vocab::annotate::rendered_text(paragraph);
            let (start, end) = word_range_at(&text, offset)?;
            return Some(((id, start), (id, end)));
        }
        None
    }

    pub fn select_pointer_word(&mut self, cx: &mut Cx, abs: DVec2) {
        self.reset_selection_gesture();
        *SEL_RANGE.write().unwrap() = self.word_at_pointer(cx, abs);
        self.last_abs = Some(abs);
        SELECTED_TEXT.write().unwrap().clear();
        self.apply_visible_selection(cx);
        self.finish_selection();
    }

    pub fn track_toolbar_tap(&mut self, cx: &mut Cx, event: &Event) -> Option<DVec2> {
        // Touch tablets (iPad, unfolded foldables) use non-compact layout but
        // never emit MouseMove hover, so they must keep tap-to-toggle toolbar.
        if !self.compact_layout && !is_touch_platform() {
            self.toolbar_tap.cancel();
            return None;
        }
        if let Event::TouchUpdate(event) = event {
            if event.touches.len() != 1 {
                self.toolbar_tap.cancel();
                return None;
            }
            let touch = &event.touches[0];
            match touch.state {
                TouchState::Start => {
                    if self.reader_rect(cx).contains(touch.abs)
                        && !SEL_RANGE.read().unwrap().is_some_and(|(a, b)| a != b)
                    {
                        self.toolbar_tap.begin(touch.uid, touch.abs, event.time);
                    } else {
                        self.toolbar_tap.cancel();
                    }
                }
                TouchState::Move => self.toolbar_tap.move_to(touch.uid, touch.abs),
                TouchState::Stop => {
                    let tapped = self.toolbar_tap.end(touch.uid, touch.abs, event.time);
                    return (tapped && self.reader_rect(cx).contains(touch.abs))
                        .then_some(touch.abs);
                }
                TouchState::Cancel => self.toolbar_tap.cancel(),
                TouchState::Stable => {}
            }
        }
        // External pointers on phones use the same tap/drag policy.
        match event {
            Event::MouseDown(event) if event.button == MouseButton::PRIMARY => {
                if self.reader_rect(cx).contains(event.abs)
                    && !SEL_RANGE.read().unwrap().is_some_and(|(a, b)| a != b)
                {
                    self.toolbar_tap.begin(0, event.abs, event.time);
                } else {
                    self.toolbar_tap.cancel();
                }
            }
            Event::MouseMove(event) => self.toolbar_tap.move_to(0, event.abs),
            Event::MouseUp(event) if event.button == MouseButton::PRIMARY => {
                let tapped = self.toolbar_tap.end(0, event.abs, event.time);
                return (tapped && self.reader_rect(cx).contains(event.abs)).then_some(event.abs);
            }
            Event::LongPress(_) | Event::SelectionHandleDrag(_) => self.toolbar_tap.cancel(),
            _ => {}
        }
        None
    }

    pub fn reset_selection_gesture(&mut self) {
        self.sel_anchor = None;
        self.sel_cursor = None;
        self.selecting = false;
        self.last_abs = None;
        self.touch_selection = None;
    }

    /// 把富文本的可见正文按当前阅读字体统一排版。实际 Html 仍按各个富文本
    /// run 绘制；统一布局只服务于精确命中，以及注音段落连续的选区底色。
    pub fn unified_markup_layout(
        &self,
        cx: &mut Cx,
        widget: &WidgetRef,
        html_source: &str,
    ) -> Option<UnifiedReaderLayout> {
        let plain = readwise_core::vocab::annotate::rendered_text(html_source);
        if plain.is_empty() {
            return None;
        }
        let html_ref = widget.widget(cx, ids!(para_html));
        let rect = html_ref.area().rect(cx);
        let host_rect = widget.area().rect(cx);
        let mut html = html_ref.borrow_mut::<Html>()?;
        let text_flow = &mut html.text_flow;

        // Gloss templates replace Html's theme inset with 22px of top room
        // for ruby annotations and zero horizontal inset.
        let has_gloss = html_source.to_ascii_lowercase().contains("<ruby");
        let (padding_left, padding_right, padding_top) = if has_gloss {
            (0.0, 0.0, 22.0)
        } else {
            (
                self.html_default_inset,
                self.html_default_inset,
                self.html_default_inset,
            )
        };
        let trimmed = html_source.trim_start().to_ascii_lowercase();
        let (heading_scale, block_margin_top) = if trimmed.starts_with("<h1") {
            (2.0, text_flow.heading_margin.top)
        } else if trimmed.starts_with("<h2") {
            (1.5, text_flow.heading_margin.top)
        } else if trimmed.starts_with("<h3") {
            (1.17, text_flow.heading_margin.top)
        } else if trimmed.starts_with("<h4") {
            (1.0, text_flow.heading_margin.top)
        } else if trimmed.starts_with("<h5") {
            (0.83, text_flow.heading_margin.top)
        } else if trimmed.starts_with("<h6") {
            (0.67, text_flow.heading_margin.top)
        } else if trimmed.starts_with("<p") {
            (1.0, text_flow.paragraph_margin.top)
        } else {
            (1.0, 0.0)
        };

        let saved_style = text_flow.draw_text.text_style.clone();
        let saved_max_lines = text_flow.draw_text.max_lines;
        let font_scale = text_flow.draw_text.font_scale;
        let mut hit_style = if trimmed.starts_with("<h") {
            text_flow.text_style_bold.clone()
        } else {
            text_flow.text_style_normal.clone()
        };
        hit_style.font_size = text_flow.font_size * heading_scale;
        let top_drop = hit_style.top_drop;
        text_flow.draw_text.text_style = hit_style;
        text_flow.draw_text.max_lines = 0;
        let max_width = reader_markup_available_width(host_rect, rect, padding_left, padding_right);
        let laidout = text_flow.draw_text.layout(
            cx,
            0.0,
            0.0,
            Some(max_width),
            true,
            Align::default(),
            &plain,
        );
        text_flow.draw_text.text_style = saved_style;
        text_flow.draw_text.max_lines = saved_max_lines;

        if laidout.rows.is_empty() {
            return None;
        }
        // TextFlow 在排版之后才通过 temp_y_shift 应用 top_drop。统一布局的
        // 字符位置必须补上同一偏移，否则选区会整体停在实际文字的上方。
        let text_y_shift = laidout
            .rows
            .first()
            .and_then(|row| row.glyphs.first())
            .map(|glyph| glyph.font_size_in_lpxs * top_drop)
            .unwrap_or(0.0) as f64;
        let origin = rect.pos
            + dvec2(
                padding_left,
                padding_top
                    + text_flow.font_size as f64 * heading_scale as f64 * block_margin_top
                    + text_y_shift,
            );
        Some(UnifiedReaderLayout {
            laidout,
            origin,
            font_scale,
            text_len: plain.len(),
        })
    }

    /// 正文统一按连续的可见文本布局命中，不读取 TextFlow 每次重绘生成的
    /// SelectionTracker Area。这样重复选择、取消和窗口缩放都使用同一套坐标。
    pub fn unified_markup_hit_index(
        &self,
        cx: &mut Cx,
        widget: &WidgetRef,
        html_source: &str,
        abs: DVec2,
    ) -> Option<usize> {
        let layout = self.unified_markup_layout(cx, widget, html_source)?;
        let local = LayoutPoint::new(
            ((abs.x - layout.origin.x) / layout.font_scale as f64) as f32,
            ((abs.y - layout.origin.y) / layout.font_scale as f64) as f32,
        );
        Some(
            layout
                .laidout
                .point_in_lpxs_to_cursor(local)
                .index
                .min(layout.text_len),
        )
    }

    /// 命中可见块的 (块id, 正文字符下标)。点位在视口外或块间隙时吸附到
    /// 最近边界，与 ReaderList 原生选择规则保持一致。
    pub fn hit_block_char(&self, cx: &mut Cx, abs: DVec2) -> Option<(usize, usize)> {
        let mut abs = abs;
        let mut items = self.active_items(cx);
        if self.pager.active {
            let closest = items
                .iter()
                .map(|(_, _, clip)| {
                    (clip.pos.x - abs.x)
                        .max(abs.x - clip.pos.x - clip.size.x)
                        .max(0.0)
                })
                .fold(f64::INFINITY, f64::min);
            items.retain(|(_, _, clip)| {
                (clip.pos.x - abs.x)
                    .max(abs.x - clip.pos.x - clip.size.x)
                    .max(0.0)
                    <= closest + 0.5
            });
            let (_, _, nearest) = items.iter().min_by(|a, b| {
                let distance =
                    |r: &Rect| (r.pos.y - abs.y).max(abs.y - r.pos.y - r.size.y).max(0.0);
                distance(&a.2).total_cmp(&distance(&b.2))
            })?;
            abs.y = abs
                .y
                .clamp(nearest.pos.y + 0.1, nearest.pos.y + nearest.size.y - 0.1);
        }
        let mut visible: Vec<_> = items
            .into_iter()
            .map(|(id, widget, _)| {
                let rect = widget.area().rect(cx);
                (id, widget, rect)
            })
            .collect();
        visible.sort_by_key(|(id, _, _)| *id);
        let (first_id, _, _) = visible.first()?;
        for (id, widget, rect) in &visible {
            // Horizontal margin is still on this visual row. Sending it to
            // the block/viewport start selects unrelated preceding paragraphs.
            if crate::reader_hit::contains_row(*rect, abs.y) {
                let paragraphs = PARAGRAPHS.read().unwrap();
                let paragraph = paragraphs.get(*id)?;
                let plain_len = readwise_core::vocab::annotate::rendered_text(paragraph).len();
                if let Some((run_block, source_hash, runs)) =
                    self.hit_runs.get(&widget.widget_uid())
                {
                    if *run_block == *id && *source_hash == reader_source_hash(paragraph) {
                        if let Some(index) = crate::reader_hit::hit_index(runs, abs - rect.pos) {
                            return Some((*id, self.text_map(*id, paragraph)?.source_index(index)));
                        }
                    }
                }
                let is_code = CODE_BLOCKS
                    .read()
                    .unwrap()
                    .get(*id)
                    .and_then(Option::as_ref)
                    .is_some();
                let char_idx = if supports_unified_reader_hit_test(paragraph) && !is_code {
                    let fallback = self
                        .unified_markup_hit_index(cx, widget, paragraph, abs)
                        .map(|index| index.min(plain_len));
                    let native = self.text_map(*id, paragraph).and_then(|map| {
                        widget
                            .selection_point_to_char_index(cx, abs)
                            .map(|index| map.source_index(index))
                    });
                    if let (Some(native), Some(fallback), Some(previous), Some(previous_abs)) = (
                        native,
                        fallback,
                        self.sel_cursor.filter(|point| point.0 == *id),
                        self.last_abs,
                    ) {
                        let pointer_moved = self
                            .last_abs
                            .map(|last| (abs - last).length() > 1.0)
                            .unwrap_or(false);
                        choose_reader_hit_index(
                            native,
                            fallback,
                            previous.1,
                            reader_drag_moves_forward(previous_abs, abs),
                            pointer_moved,
                        )
                    } else {
                        // A paginated right-column Html item can paint correctly
                        // while its native selection Area is absent. In that case
                        // use the same source-text layout as the drag fallback.
                        native.or(fallback)?
                    }
                } else {
                    let native = widget.selection_point_to_char_index(cx, abs)?;
                    if is_code {
                        native
                    } else {
                        self.text_map(*id, paragraph)?.source_index(native)
                    }
                };
                return Some((*id, char_idx.min(plain_len)));
            }
        }
        if let Some((id, widget, _)) = visible
            .iter()
            .rev()
            .find(|(_, _, rect)| rect.pos.y + rect.size.y <= abs.y)
        {
            let len = PARAGRAPHS
                .read()
                .unwrap()
                .get(*id)
                .map(|paragraph| readwise_core::vocab::annotate::rendered_text(paragraph).len())
                .unwrap_or_else(|| widget.selection_text_len());
            return Some((*id, len));
        }
        Some((*first_id, 0))
    }

    pub fn set_cursor(&mut self, cursor: (usize, usize)) {
        let Some(anchor) = self.sel_anchor else {
            return;
        };
        self.sel_cursor = Some(cursor);
        *SEL_RANGE.write().unwrap() = Some(ordered_selection_range(anchor, cursor));
    }

    /// Pointer platforms may coalesce the final move before a release. Always hit-test
    /// the release coordinate itself so the persisted range and painted range end at the
    /// place where the reader actually let go, rather than at an older MouseMove sample.
    pub fn update_selection_cursor_at(&mut self, cx: &mut Cx, abs: DVec2) {
        if let Some(cursor) = self.hit_block_char(cx, abs) {
            self.set_cursor(cursor);
            self.apply_visible_selection(cx);
        }
        self.last_abs = Some(abs);
    }

    /// ReaderList 会复用/回收离屏 item，因此每次滚动与重绘都要把全局区间
    /// 重新投影到当前可见 widget，而不能依赖上一次的原生选择状态。
    pub fn apply_visible_selection(&mut self, cx: &mut Cx) {
        let range = *SEL_RANGE.read().unwrap();
        let paragraphs = PARAGRAPHS.read().unwrap();
        let list = self.view.reader_list(cx, ids!(list));
        for (id, widget, _) in self.active_items(cx) {
            let paragraph = paragraphs.get(id).map(String::as_str).unwrap_or("");
            let source_len = readwise_core::vocab::annotate::rendered_text(paragraph).len();
            let is_code = CODE_BLOCKS
                .read()
                .unwrap()
                .get(id)
                .is_some_and(Option::is_some);
            let native_range = range
                .and_then(|range| selection_range_in_block(range, id, source_len))
                .and_then(|range| {
                    if is_code {
                        Some(range)
                    } else {
                        self.text_map(id, paragraph)?.native_range(range)
                    }
                });
            if let Some((start, end)) = native_range {
                widget.selection_set(start, end);
            } else {
                widget.selection_clear();
            }
            widget.redraw(cx);
        }
        list.redraw(cx);
        self.view.redraw(cx);
    }

    pub fn extend_after_scroll(&mut self, cx: &mut Cx) {
        let Some(abs) = self.last_abs else { return };
        if let Some(hit) = self.hit_block_char(cx, abs) {
            self.set_cursor(hit);
            self.apply_visible_selection(cx);
            return;
        }

        // 新的可见项会在下一帧才绑定；先按视口比例估算块，再在后续 MouseMove
        // 中用精确字形命中修正。这样按住鼠标滚轮时选区会立即跨块延伸。
        let list = self.view.reader_list(cx, ids!(list));
        let first = list.first_id();
        let visible = list.visible_items().max(1);
        let rect = list.area().rect(cx);
        let fraction = ((abs.y - rect.pos.y) / rect.size.y.max(1.0)).clamp(0.0, 0.999);
        let max_id = PARAGRAPHS.read().unwrap().len().saturating_sub(1);
        let id = (first + (fraction * visible as f64) as usize).min(max_id);
        let len = PARAGRAPHS
            .read()
            .unwrap()
            .get(id)
            .map(|block| readwise_core::vocab::annotate::rendered_text(block).len())
            .unwrap_or(0);
        let text_offset = self
            .sel_anchor
            .map(|anchor| if id >= anchor.0 { len } else { 0 })
            .unwrap_or(0);
        self.set_cursor((id, text_offset));
        self.apply_visible_selection(cx);
    }

    pub fn finish_selection(&mut self) {
        let popup_anchor = self.last_abs;
        let range = *SEL_RANGE.read().unwrap();
        let non_empty = range.map(|(a, b)| a != b).unwrap_or(false);
        if let Some(range) = range.filter(|(a, b)| a != b) {
            *SELECTED_TEXT.write().unwrap() =
                readwise_core::vocab::annotate::rendered_text_for_range(
                    &PARAGRAPHS.read().unwrap(),
                    range,
                );
        }
        self.reset_selection_gesture();
        Cx::post_action(if non_empty {
            SelAction::Show {
                anchor: popup_anchor,
            }
        } else {
            SelAction::Hide
        });
    }

    pub fn handle_child_event(
        &mut self,
        cx: &mut Cx,
        event: &Event,
        scope: &mut Scope,
        selecting_touch: bool,
    ) {
        if self.pager.active {
            for (_, item, _) in self.active_items(cx) {
                let html = item.widget(cx, ids!(para_html));
                let previous = html
                    .borrow_mut::<Html>()
                    .map(|mut h| std::mem::replace(&mut h.text_flow.selectable, false));
                if selecting_touch {
                    let _ = cx.capture_actions(|cx| item.handle_event(cx, event, scope));
                } else {
                    item.handle_event(cx, event, scope);
                }
                if let (Some(previous), Some(mut h)) = (previous, html.borrow_mut::<Html>()) {
                    h.text_flow.selectable = previous;
                };
            }
            return;
        }
        if !matches!(event, Event::TouchUpdate(_) | Event::LongPress(_)) {
            if selecting_touch {
                // Deliver release for capture cleanup (e.g. RubyWord / ReaderList)
                // without re-opening a word card or link on a double-click release.
                let _ = cx.capture_actions(|cx| self.view.handle_event(cx, event, scope));
            } else {
                self.view.handle_event(cx, event, scope);
            }
            return;
        }
        // Keep selection metadata enabled while drawing, but let ChapterList
        // own touch gestures. TextFlow's standalone touch handling selects on
        // finger-down and shows a native copy toolbar, conflicting with scroll
        // and our highlight menu. Inline widgets must still receive ordinary taps.
        let list = self.view.reader_list(cx, ids!(list));
        let list_selectable = list
            .borrow_mut()
            .map(|mut inner| std::mem::replace(&mut inner.selectable, false));
        let mut flows = Vec::new();
        for id in list.first_id()..list.first_id() + list.visible_items() + 1 {
            if let Some((_, item)) = list.get_item(id) {
                let html = item.widget(cx, ids!(para_html));
                let previous = html
                    .borrow_mut::<Html>()
                    .map(|mut inner| std::mem::replace(&mut inner.text_flow.selectable, false));
                if let Some(previous) = previous {
                    flows.push((html, previous));
                }
            }
        }
        if selecting_touch {
            // Deliver long-press/release for capture cleanup (including RubyWord
            // and ReaderList), without opening word cards or activating links.
            let _ = cx.capture_actions(|cx| self.view.handle_event(cx, event, scope));
        } else {
            self.view.handle_event(cx, event, scope);
        }
        for (html, previous) in flows {
            if let Some(mut inner) = html.borrow_mut::<Html>() {
                inner.text_flow.selectable = previous;
            }
        }
        if let (Some(previous), Some(mut inner)) = (list_selectable, list.borrow_mut()) {
            inner.selectable = previous;
        };
    }

    pub fn track_selection(&mut self, cx: &mut Cx, event: &Event) {
        match event {
            Event::MouseDown(e) => {
                if e.button != MouseButton::PRIMARY {
                    return;
                }
                if !self.reader_rect(cx).contains(e.abs) {
                    return;
                }
                let had_selection = SEL_RANGE.write().unwrap().take().is_some();
                SELECTED_TEXT.write().unwrap().clear();
                self.reset_selection_gesture();
                self.last_abs = Some(e.abs);
                Cx::post_action(SelAction::Hide);
                // 清除上一轮原生选区的 item 状态后再建立新锚点，避免快速
                // “选择→取消→再选择”时旧选区 Area 留到下一次完整 Draw。
                if had_selection {
                    self.apply_visible_selection(cx);
                }
                // Inline text widgets (ruby words and links) must keep receiving
                // clicks, but they are also valid text-selection starting points.
                // Their FingerUp `was_tap()` check distinguishes a click from a drag.
                if let Some(hit) = self.hit_block_char(cx, e.abs) {
                    self.sel_anchor = Some(hit);
                    self.sel_cursor = Some(hit);
                    self.selecting = true;
                }
            }
            Event::MouseMove(e) => {
                if self.selecting {
                    self.update_selection_cursor_at(cx, e.abs);
                }
            }
            Event::Scroll(_) if self.selecting => self.extend_after_scroll(cx),
            Event::MouseUp(event) if self.selecting => {
                self.update_selection_cursor_at(cx, event.abs);
                self.finish_selection();
            }
            Event::LongPress(event) => {
                if !self.reader_rect(cx).contains(event.abs) {
                    return;
                }
                let Some(((block_id, start), (_, end))) = self.word_at_pointer(cx, event.abs)
                else {
                    return;
                };
                self.sel_anchor = Some((block_id, start));
                self.sel_cursor = Some((block_id, end));
                self.selecting = true;
                self.touch_selection = Some(crate::reader_touch::TouchSelection::new(
                    event.uid,
                    event.abs,
                    ((block_id, start), (block_id, end)),
                ));
                self.last_abs = Some(event.abs);
                *SEL_RANGE.write().unwrap() = Some(((block_id, start), (block_id, end)));
                SELECTED_TEXT.write().unwrap().clear();
                Cx::post_action(SelAction::Hide);
                self.apply_visible_selection(cx);
            }
            Event::TouchUpdate(event) if self.touch_selection.is_some() => {
                let uid = self.touch_selection.as_ref().unwrap().uid;
                let Some(touch) = event.touches.iter().find(|touch| touch.uid == uid) else {
                    return;
                };
                match touch.state {
                    TouchState::Move | TouchState::Stop => {
                        if let Some(hit) = self.hit_block_char(cx, touch.abs) {
                            let range = self
                                .touch_selection
                                .as_mut()
                                .unwrap()
                                .range_at(touch.abs, hit);
                            self.sel_anchor = Some(range.0);
                            self.sel_cursor = Some(range.1);
                            *SEL_RANGE.write().unwrap() = Some(range);
                            self.last_abs = Some(touch.abs);
                            self.apply_visible_selection(cx);
                        }
                        if touch.state == TouchState::Stop {
                            self.finish_selection();
                        }
                    }
                    TouchState::Cancel => self.finish_selection(),
                    TouchState::Start | TouchState::Stable => {}
                }
            }
            _ => {}
        }
    }
}
