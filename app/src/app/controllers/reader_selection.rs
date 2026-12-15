//! Text selection popup, highlight add/remove persistence, and selection toolbar actions.

use crate::app::*;

impl App {
    pub(in crate::app) fn refresh_reader_highlights(&self, cx: &mut Cx) {
        let hits = {
            let guard = CURRENT_BOOK.read().unwrap();
            let Some(book) = guard.as_ref() else { return };
            let mut chapters: Vec<_> = book.highlights.iter().collect();
            chapters.sort_by_key(|(index, _)| **index);
            let mut hits = Vec::new();
            for (index, highlights) in chapters {
                let Some(html) = book.chapters.get(*index) else {
                    continue;
                };
                let blocks = readwise_core::books::epub_meta::split_blocks(html);
                let mut highlights = highlights.clone();
                highlights.sort_by_key(|highlight| highlight.start_block);
                for highlight in highlights {
                    let excerpt = blocks
                        .get(highlight.start_block)
                        .map(|block| readwise_core::vocab::annotate::rendered_text(block))
                        .unwrap_or_default();
                    let excerpt: String = excerpt
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(100)
                        .collect();
                    hits.push(ReaderSearchHit {
                        chapter: *index,
                        block: highlight.start_block,
                        excerpt: if excerpt.is_empty() {
                            localized("高亮", "Highlight").to_string()
                        } else {
                            excerpt
                        },
                    });
                }
            }
            hits
        };
        let has_highlights = !hits.is_empty();
        *READER_HIGHLIGHT_JUMPS.write().unwrap() = hits;
        self.ui
            .widget(cx, ids!(reader_highlights_title))
            .set_visible(cx, has_highlights);
        self.ui
            .widget(cx, ids!(reader_highlight_list))
            .set_visible(cx, has_highlights);
        self.ui.widget(cx, ids!(reader_highlight_list)).redraw(cx);
    }

    pub(in crate::app) fn redraw_reader_annotations(&self, cx: &mut Cx) {
        let chapter = self.ui.widget(cx, ids!(chapter_list));
        if let Some(mut reader) = chapter.borrow_mut::<ChapterList>() {
            reader.page_turn.cancel();
        }
        chapter.redraw(cx);
    }

    pub(in crate::app) fn selected_highlight_ids(&self) -> Vec<String> {
        let Some(range) = *SEL_RANGE.read().unwrap() else {
            return Vec::new();
        };
        CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .and_then(|book| book.highlights.get(&self.reader.chapter_idx))
            .map(|highlights| overlapping_highlight_ids(highlights, range))
            .unwrap_or_default()
    }

    pub(in crate::app) fn update_highlight_action_label(&self, cx: &mut Cx) {
        self.sync_selection_popup(cx);
    }

    pub(in crate::app) fn sync_selection_popup(&self, cx: &mut Cx) {
        let radius = if self.overlays.selection_ai_open {
            10.0_f32
        } else {
            9.0
        };
        let mut popup = self.ui.widget(cx, ids!(selection_popup));
        script_apply_eval!(cx, popup, {draw_bg +: {border_radius: #(radius)}});
        self.ui
            .widget(cx, ids!(remove_hl_sel_btn))
            .set_visible(cx, !self.selected_highlight_ids().is_empty());
        self.ui
            .widget(cx, ids!(selection_actions))
            .set_visible(cx, !self.overlays.selection_ai_open);
        self.ui.widget(cx, ids!(selection_more)).set_visible(
            cx,
            !self.overlays.selection_ai_open && self.overlays.selection_more_open,
        );
        let mut more_button = self.ui.widget(cx, ids!(more_sel_btn));
        let active = if self.overlays.selection_more_open {
            Vec4f::from_u32(0xf0e9_dcff)
        } else {
            Vec4f::from_u32(0xf0e9_dc00)
        };
        script_apply_eval!(cx, more_button, {draw_bg +: {color: #(active)}});
        for (path, title_zh, title_en, hint_zh, hint_en) in [
            (
                ids!(selection_more_define),
                "释义",
                "Define",
                "理解作者在此处使用这个词的含义",
                "The word, as this author uses it",
            ),
            (
                ids!(selection_more_fact),
                "事实核查",
                "Fact-check",
                "是否仍然成立？在浏览器中搜索",
                "Does it still hold up? Search the web",
            ),
            (
                ids!(selection_more_related),
                "相关内容",
                "Related",
                "在书中查找这段文字",
                "Find this text elsewhere in the book",
            ),
            (
                ids!(selection_more_counter),
                "不同观点",
                "Counterpoint",
                "寻找对这个观点最有力的反驳",
                "The strongest objection to it",
            ),
            (
                ids!(selection_more_quote),
                "复制引文",
                "Copy quote",
                "附上书名、章节及段落编号",
                "With the title and paragraph number",
            ),
        ] {
            let item = self.ui.widget(cx, path);
            item.widget(cx, ids!(content.labels.menu_title))
                .set_text(cx, localized(title_zh, title_en));
            item.widget(cx, ids!(content.labels.menu_subtitle))
                .set_text(cx, localized(hint_zh, hint_en));
        }
        self.ui
            .widget(cx, ids!(selection_ai))
            .set_visible(cx, self.overlays.selection_ai_open);
        for (id, zh, en) in [
            (id!(explain_sel_btn), "解释", "Explain"),
            (id!(define_sel_btn), "释义", "Define"),
            (
                id!(selection_ai_why),
                "为什么用这个词？",
                "Why this word here?",
            ),
            (
                id!(selection_ai_origin),
                "这个词源自哪里？",
                "Where does it come from?",
            ),
            (
                id!(selection_ai_example),
                "用它造个句子",
                "Use it in a sentence",
            ),
            (id!(selection_ai_back), "返回", "Back"),
            (id!(remove_hl_sel_btn), "移除高亮", "Remove highlight"),
        ] {
            self.ui.widget(cx, &[id]).set_text(cx, localized(zh, en));
        }
        let mut input = self.ui.widget(cx, ids!(selection_ai_input));
        let placeholder = localized("询问这个词或这段文字", "Ask about this word");
        script_apply_eval!(cx, input, {empty_text: #(placeholder)});
        let slot = *crate::mark_span::HL_SLOT.read().unwrap();
        for (id, value) in [
            (id!(sel_yellow), 4),
            (id!(sel_green), 5),
            (id!(sel_blue), 6),
            (id!(sel_pink), 7),
        ] {
            let mut swatch = self.ui.widget(cx, &[id]);
            let ring = if slot == value { 2.0_f32 } else { 0.0 };
            script_apply_eval!(cx, swatch, {draw_bg +: {border_size: #(ring)}});
        }
    }

    pub(in crate::app) fn relayout_selection_popup(&mut self, cx: &mut Cx) {
        self.sync_selection_popup(cx);
        self.ui
            .view(cx, ids!(selection_scroll))
            .set_scroll_pos(cx, DVec2::default());
        self.overlays.pending_selection_popup_layout = true;
        // Place a newly shown sibling before its first draw, not at (0, 0)
        // for one frame while waiting for the measured-height correction.
        self.position_selection_popup(cx, false);
        self.ui.widget(cx, ids!(sel_bar)).redraw(cx);
    }

    pub(in crate::app) fn selection_context_sentence(&self) -> Option<String> {
        let ((block, start), _) = (*SEL_RANGE.read().unwrap())?;
        PARAGRAPHS
            .read()
            .unwrap()
            .get(block)
            .map(|html| {
                crate::reader_word_card::context_sentence(
                    &readwise_core::vocab::annotate::rendered_text(html),
                    start,
                )
            })
            .filter(|s| !s.trim().is_empty())
    }

    pub(in crate::app) fn submit_selection_question(&mut self, cx: &mut Cx, question: &str) {
        let selected = SELECTED_TEXT.read().unwrap().clone();
        let book_title = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map(|book| book.title.clone());
        let context_sentence = self.selection_context_sentence();
        let Some(prompt) = crate::reader_selection::question_prompt_with_context(
            &selected,
            question,
            book_title.as_deref(),
            context_sentence.as_deref(),
            app_language() == AppLanguage::English,
        ) else {
            self.set_selection_hint(cx, localized("请先输入问题", "Enter a question first"));
            return;
        };
        self.overlays.selection_more_open = false;
        if !self.send_chat_text(cx, prompt) {
            self.overlays.selection_ai_open = true;
            self.overlays.selection_ai_focus_pending = true;
            self.overlays.selection_ai_draft = question.to_string();
            self.ui
                .widget(cx, ids!(selection_ai_input))
                .set_text(cx, question);
            self.set_selection_hint(
                cx,
                if self.ai.request.is_some() {
                    tr("answer_in_progress")
                } else {
                    tr("ai_not_configured")
                },
            );
            self.relayout_selection_popup(cx);
            return;
        }
        self.clear_reader_selection(cx);
        cx.set_key_focus(Area::Empty);
        self.set_reader_ai_visible(cx, true);
    }

    pub(in crate::app) fn reset_selection_action_hover(&self, cx: &mut Cx) {
        let mut controls = AppUiIndex::default();
        controls.begin_projection(&self.ui);
        for path in [
            ids!(selection_more_define.hit),
            ids!(selection_more_fact.hit),
            ids!(selection_more_related.hit),
            ids!(selection_more_counter.hit),
            ids!(selection_more_quote.hit),
        ] {
            controls.button(cx, path).reset_hover(cx);
        }
        for id in [
            id!(explain_sel_btn),
            id!(define_sel_btn),
            id!(more_sel_btn),
            id!(selection_ai_send),
            id!(selection_ai_web),
            id!(selection_ai_why),
            id!(selection_ai_origin),
            id!(selection_ai_example),
            id!(selection_ai_back),
            id!(sel_yellow),
            id!(sel_green),
            id!(sel_blue),
            id!(sel_pink),
            id!(remove_hl_sel_btn),
        ] {
            controls.button(cx, &[id]).reset_hover(cx);
        }
        controls.button(cx, ids!(copy_sel_btn)).reset_hover(cx);
        controls.button(cx, ids!(note_from_sel_btn)).reset_hover(cx);
        controls
            .button(cx, ids!(vocab_from_sel_btn))
            .reset_hover(cx);
        controls.button(cx, ids!(translate_sel_btn)).reset_hover(cx);
        controls.button(cx, ids!(ask_ai_sel_btn)).reset_hover(cx);
        controls.button(cx, ids!(speak_sel_btn)).reset_hover(cx);
        controls.button(cx, ids!(hl_btn)).reset_hover(cx);
        controls.button(cx, ids!(sel_close_btn)).reset_hover(cx);
    }

    pub(in crate::app) fn set_selection_hint(&mut self, cx: &mut Cx, text: &str) {
        let hint = self.ui.widget(cx, ids!(sel_hint));
        hint.set_visible(cx, !text.is_empty());
        hint.set_text(cx, text);
        if self.overlays.selection_popup_anchor.is_some() {
            self.overlays.pending_selection_popup_layout = true;
        }
        hint.redraw(cx);
    }

    /// 将工具条锚定在选区手势结束处，并严格限制在正文视口内。
    /// 第一次使用估算高度立即显示；完成一帧布局后再用真实高度校正一次。
    pub(in crate::app) fn position_selection_popup(
        &mut self,
        cx: &mut Cx,
        use_measured_height: bool,
    ) -> bool {
        let Some(anchor) = self.overlays.selection_popup_anchor else {
            return false;
        };
        let mut viewport = self
            .ui
            .widget(cx, ids!(chapter_list))
            .area()
            .clipped_rect(cx);
        if self.nav.compact_layout {
            viewport = reader_overlay_viewport(
                viewport,
                self.nav.responsive_window_size,
                self.nav.safe_area_insets,
            );
        }
        if viewport.size.x <= 0.0 || viewport.size.y <= 0.0 {
            return false;
        }
        let is_english = app_language() == AppLanguage::English;
        let max_width = if self.overlays.selection_ai_open {
            SELECTION_POPUP_MAX_WIDTH
        } else if is_english {
            500.0
        } else {
            460.0
        };
        let popup = self.ui.view(cx, ids!(selection_popup));
        self.sync_selection_popup(cx);
        let (_, preview_width) = selection_popup_geometry(
            viewport,
            anchor,
            SELECTION_POPUP_ESTIMATED_HEIGHT,
            max_width,
        );
        let action_style = selection_action_style(preview_width, is_english);
        let popup_pad = action_style.popup_pad;
        let style_key = (preview_width.to_bits(), is_english);
        if self.overlays.selection_action_style_key != Some(style_key) {
            if let Some(mut actions_row) = self.ui.view(cx, ids!(selection_actions)).borrow_mut() {
                actions_row.layout.spacing = action_style.row_spacing;
            }
            if let Some(mut divider) = self
                .ui
                .view(cx, ids!(selection_actions_divider))
                .borrow_mut()
            {
                divider.walk.margin = Inset {
                    left: action_style.divider_margin_x,
                    right: action_style.divider_margin_x,
                    top: 0.0,
                    bottom: 0.0,
                };
            }
            let text_padding = Inset {
                left: action_style.text_pad_x,
                right: action_style.text_pad_x,
                top: 4.0,
                bottom: 4.0,
            };
            let text_icon_walk = Walk {
                width: Size::Fixed(action_style.text_icon_size),
                height: Size::Fixed(action_style.text_icon_size),
                ..Walk::default()
            };
            let mut ask_ai = self.ui.widget(cx, ids!(ask_ai_sel_btn));
            script_apply_eval!(cx, ask_ai, {
                height: #(action_style.button_height)
                padding: #(text_padding)
                draw_text +: { text_style +: { font_size: #(action_style.font_size) } }
            });
            for id in [id!(explain_sel_btn), id!(define_sel_btn)] {
                let mut button = self.ui.widget(cx, &[id]);
                script_apply_eval!(cx, button, {
                    height: #(action_style.button_height)
                    padding: #(text_padding)
                    spacing: #(action_style.text_spacing)
                    icon_walk: #(text_icon_walk)
                    draw_text +: { text_style +: { font_size: #(action_style.font_size) } }
                });
            }
            let action_icon_walk = Walk {
                width: Size::Fixed(action_style.action_icon_size),
                height: Size::Fixed(action_style.action_icon_size),
                ..Walk::default()
            };
            let zero_padding = Inset::default();
            for id in [id!(more_sel_btn), id!(hl_btn), id!(note_from_sel_btn)] {
                let mut button = self.ui.widget(cx, &[id]);
                script_apply_eval!(cx, button, {
                    width: #(action_style.icon_btn_w)
                    height: #(action_style.button_height)
                    padding: #(zero_padding)
                    icon_walk: #(action_icon_walk)
                });
            }
            for id in [id!(sel_yellow), id!(sel_green), id!(sel_blue), id!(sel_pink)] {
                let mut swatch = self.ui.widget(cx, &[id]);
                script_apply_eval!(cx, swatch, {
                    width: #(action_style.swatch_size)
                    height: #(action_style.swatch_size)
                });
            }
            self.overlays.selection_action_style_key = Some(style_key);
        }
        let measured_height = self
            .ui
            .widget(cx, ids!(selection_content))
            .area()
            .rect(cx)
            .size
            .y
            + popup_pad * 2.0;
        let popup_height = selection_popup_height(
            viewport,
            if use_measured_height && measured_height > popup_pad * 2.0 {
                measured_height
            } else if self.overlays.selection_ai_open {
                96.0
            } else {
                action_style.button_height + popup_pad * 2.0
            },
        );
        let (position, width) = selection_popup_geometry(viewport, anchor, popup_height, max_width);
        let Some(mut inner) = popup.borrow_mut() else {
            return false;
        };
        inner.layout.padding = Inset {
            left: popup_pad,
            right: popup_pad,
            top: popup_pad,
            bottom: popup_pad,
        };
        let old_position = inner.walk.abs_pos;
        let old_width = match inner.walk.width {
            Size::Fixed(value) => value,
            _ => -1.0,
        };
        let old_height = match inner.walk.height {
            Size::Fixed(value) => value,
            _ => -1.0,
        };
        let changed = old_position
            .map(|old| (old.x - position.x).abs() > 0.5 || (old.y - position.y).abs() > 0.5)
            .unwrap_or(true)
            || (old_width - width).abs() > 0.5
            || (old_height - popup_height).abs() > 0.5;
        inner.walk.abs_pos = Some(position);
        inner.walk.width = Size::Fixed(width);
        inner.walk.height = Size::Fixed(popup_height);
        // A rotation can change the number of wrapped action rows. Measure
        // again after drawing at the new width before finalizing its position.
        if (old_width - width).abs() > 0.5 {
            self.overlays.pending_selection_popup_layout = true;
        }
        drop(inner);
        if use_measured_height
            && self.overlays.selection_ai_open
            && self.overlays.selection_ai_focus_pending
        {
            let input = self.ui.widget(cx, ids!(selection_ai_input));
            if input.area().rect(cx).size.x > 0.0 {
                input.set_key_focus(cx);
                self.overlays.selection_ai_focus_pending = false;
            }
        }
        let pointer = self.ui.view(cx, ids!(selection_pointer));
        pointer.set_visible(cx, position.y + popup_height <= anchor.y);
        if let Some(mut inner) = pointer.borrow_mut() {
            inner.walk.abs_pos = Some(dvec2(
                (anchor.x - 9.0).clamp(
                    position.x + 20.0,
                    (position.x + width - 38.0).max(position.x + 20.0),
                ),
                position.y + popup_height - 1.0,
            ));
        }
        let mut menu_changed = false;
        if self.overlays.selection_more_open && !self.overlays.selection_ai_open {
            let menu = self.ui.view(cx, ids!(selection_more));
            let natural_height = if use_measured_height {
                self.ui
                    .widget(cx, ids!(selection_more_content))
                    .area()
                    .rect(cx)
                    .size
                    .y
                    + 12.0
            } else {
                360.0
            };
            let rect = crate::reader_selection::more_menu_geometry(
                viewport,
                Rect {
                    pos: position,
                    size: dvec2(width, popup_height),
                },
                natural_height.max(1.0),
            );
            if let Some(mut inner) = menu.borrow_mut() {
                let width_changed = !matches!(inner.walk.width, Size::Fixed(value) if (value - rect.size.x).abs() < 0.5);
                let height_changed = !matches!(inner.walk.height, Size::Fixed(value) if (value - rect.size.y).abs() < 0.5);
                menu_changed =
                    inner.walk.abs_pos != Some(rect.pos) || width_changed || height_changed;
                if width_changed {
                    self.overlays.pending_selection_popup_layout = true;
                }
                inner.walk.abs_pos = Some(rect.pos);
                inner.walk.width = Size::Fixed(rect.size.x);
                inner.walk.height = Size::Fixed(rect.size.y);
            };
        }
        if changed || menu_changed {
            self.ui.widget(cx, ids!(sel_bar)).redraw(cx);
        }
        changed || menu_changed
    }

    pub(in crate::app) fn clear_reader_selection(&mut self, cx: &mut Cx) {
        let mut controls = AppUiIndex::default();
        controls.begin_projection(&self.ui);
        *SEL_RANGE.write().unwrap() = None;
        SELECTED_TEXT.write().unwrap().clear();
        SELECTION_POPUP_POINTER.store(false, Ordering::Relaxed);
        self.overlays.selection_popup_anchor = None;
        self.overlays.pending_selection_popup_layout = false;
        self.overlays.selection_ai_open = false;
        self.overlays.selection_ai_focus_pending = false;
        self.overlays.selection_more_open = false;
        self.overlays.selection_ai_draft.clear();
        if controls
            .text_input(cx, ids!(selection_ai_input))
            .key_focus(cx)
        {
            cx.set_key_focus(Area::Empty);
        }
        controls
            .widget(cx, ids!(selection_ai_input))
            .set_text(cx, "");
        self.reset_selection_action_hover(cx);
        controls.widget(cx, ids!(sel_bar)).set_visible(cx, false);
        let chapter_list = controls.widget(cx, ids!(chapter_list));
        if let Some(mut inner) = chapter_list.borrow_mut::<ChapterList>() {
            inner.cancel_reader_tap(cx);
            inner.reset_selection_gesture();
        }
        let list = chapter_list.reader_list(cx, ids!(list));
        if let Some(mut inner) = list.borrow_mut() {
            inner.clear_selection(cx);
        };
    }

    pub(in crate::app) fn handle_sel_action(&mut self, cx: &mut Cx, sel: &SelAction) {
        match sel {
            SelAction::Show { anchor } => {
                if !self.nav.on_reader_page || SEL_RANGE.read().unwrap().is_none() {
                    SELECTION_POPUP_POINTER.store(false, Ordering::Relaxed);
                    self.overlays.selection_popup_anchor = None;
                    self.overlays.pending_selection_popup_layout = false;
                    self.ui.widget(cx, ids!(sel_bar)).set_visible(cx, false);
                    self.ui.redraw(cx);
                    return;
                }
                let viewport = self
                    .ui
                    .widget(cx, ids!(chapter_list))
                    .area()
                    .clipped_rect(cx);
                self.overlays.selection_popup_anchor =
                    Some(anchor.unwrap_or_else(|| viewport.pos + viewport.size * 0.5));
                self.overlays.selection_ai_open = false;
                self.overlays.selection_more_open = false;
                self.overlays.selection_ai_draft.clear();
                self.ui
                    .widget(cx, ids!(selection_ai_input))
                    .set_text(cx, "");
                self.reset_selection_action_hover(cx);
                self.ui.widget(cx, ids!(sel_bar)).set_visible(cx, true);
                self.position_selection_popup(cx, false);
                self.overlays.pending_selection_popup_layout = true;
                self.update_highlight_action_label(cx);
                self.set_selection_hint(cx, "");
            }
            SelAction::Hide => {
                SELECTION_POPUP_POINTER.store(false, Ordering::Relaxed);
                self.overlays.selection_popup_anchor = None;
                self.overlays.pending_selection_popup_layout = false;
                self.overlays.selection_ai_open = false;
                self.overlays.selection_more_open = false;
                self.overlays.selection_ai_draft.clear();
                if self
                    .ui
                    .text_input(cx, ids!(selection_ai_input))
                    .key_focus(cx)
                {
                    cx.set_key_focus(Area::Empty);
                }
                self.reset_selection_action_hover(cx);
                self.ui.widget(cx, ids!(sel_bar)).set_visible(cx, false);
            }
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn handle_highlight_action(
        &mut self,
        cx: &mut Cx,
        highlight_action: &HlAction,
    ) {
        self.overlays.selection_highlight_pending = false;
        match highlight_action {
            HlAction::Applied {
                book_id,
                chapter,
                range,
                highlights,
            } => {
                let changed = CURRENT_BOOK
                    .write()
                    .unwrap()
                    .as_mut()
                    .filter(|book| book.id == *book_id)
                    .is_some_and(|book| {
                        book.highlights.insert(*chapter, highlights.clone());
                        true
                    });
                if changed && *chapter == self.reader.chapter_idx {
                    if *SEL_RANGE.read().unwrap() == Some(*range) {
                        self.clear_reader_selection(cx);
                    }
                    self.redraw_reader_annotations(cx);
                }
                if changed && self.reader.note_open {
                    self.refresh_reader_highlights(cx);
                }
            }
            HlAction::Saved {
                book_id,
                highlight,
                chapter,
            } => {
                if let Some(book) = CURRENT_BOOK
                    .write()
                    .unwrap()
                    .as_mut()
                    .filter(|book| book.id == *book_id)
                {
                    book.highlights
                        .entry(*chapter)
                        .or_default()
                        .push(highlight.clone());
                } else {
                    return;
                }
                self.clear_reader_selection(cx);
                self.redraw_reader_annotations(cx);
                if self.reader.note_open {
                    self.refresh_reader_highlights(cx);
                }
            }
            HlAction::Deleted {
                book_id,
                chapter,
                ids,
            } => {
                // A book reopened while the save was pending may have
                // loaded the old rows. Reconcile only that same book.
                let changed = CURRENT_BOOK
                    .write()
                    .unwrap()
                    .as_mut()
                    .filter(|book| book.id == *book_id)
                    .is_some_and(|book| !book.take_highlights(*chapter, ids).is_empty());
                if changed && *chapter == self.reader.chapter_idx {
                    self.redraw_reader_annotations(cx);
                }
                if changed && self.reader.note_open {
                    self.refresh_reader_highlights(cx);
                }
            }
            HlAction::DeleteFailed {
                book_id,
                chapter,
                removed,
                error,
            } => {
                let restored = CURRENT_BOOK
                    .write()
                    .unwrap()
                    .as_mut()
                    .filter(|book| book.id == *book_id)
                    .is_some_and(|book| book.restore_highlights(*chapter, removed));
                if restored && *chapter == self.reader.chapter_idx {
                    self.redraw_reader_annotations(cx);
                }
                if restored && self.reader.note_open {
                    self.refresh_reader_highlights(cx);
                }
                self.ui.label(cx, ids!(status)).set_text(
                    cx,
                    &format!(
                        "{}: {error}",
                        localized("删除高亮失败", "Could not remove highlight")
                    ),
                );
            }
            HlAction::Error(error) => {
                let message = if app_language() == AppLanguage::English {
                    format!("Highlight operation failed: {error}")
                } else {
                    format!("高亮操作失败：{error}")
                };
                self.set_selection_hint(cx, &message);
            }
        }
    }

    pub(in crate::app) fn handle_selection_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        for (id, slot) in [
            (id!(sel_yellow), 4),
            (id!(sel_green), 5),
            (id!(sel_blue), 6),
            (id!(sel_pink), 7),
        ] {
            if controls.button(cx, &[id]).clicked(actions)
                && !self.overlays.selection_highlight_pending
            {
                *crate::mark_span::HL_SLOT.write().unwrap() = slot;
                self.persist_reader_settings(cx);
                self.sync_selection_popup(cx);
                controls.widget(cx, ids!(sel_bar)).redraw(cx);
                let range = *SEL_RANGE.read().unwrap();
                let book_id = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .map(|book| book.id.clone());
                if let (Some(range), Some(book_id)) = (range, book_id) {
                    self.overlays.selection_highlight_pending = true;
                    self.set_selection_hint(cx, localized("正在添加高亮…", "Adding highlight…"));
                    spawn_apply_highlight(book_id, self.reader.chapter_idx, range, slot);
                }
            }
        }
        if (controls.button(cx, ids!(hl_btn)).clicked(actions)
            || controls
                .button(cx, ids!(remove_hl_sel_btn))
                .clicked(actions))
            && !self.overlays.selection_highlight_pending
        {
            let range = *SEL_RANGE.read().unwrap();
            let book_id = CURRENT_BOOK.read().unwrap().as_ref().map(|b| b.id.clone());
            if let (Some(range), Some(book_id)) = (range, book_id) {
                self.overlays.selection_highlight_pending = true;
                let ids = self.selected_highlight_ids();
                if ids.is_empty() {
                    self.set_selection_hint(cx, localized("正在添加高亮…", "Adding highlight…"));
                    spawn_add_highlight(book_id, self.reader.chapter_idx, range);
                } else {
                    let removed = CURRENT_BOOK
                        .write()
                        .unwrap()
                        .as_mut()
                        .filter(|book| book.id == book_id)
                        .map(|book| book.take_highlights(self.reader.chapter_idx, &ids))
                        .unwrap_or_default();
                    self.clear_reader_selection(cx);
                    self.redraw_reader_annotations(cx);
                    spawn_delete_highlights(book_id, self.reader.chapter_idx, ids, removed);
                }
            }
        }
        if controls
            .button(cx, ids!(note_from_sel_btn))
            .clicked(actions)
        {
            self.open_note_composer(cx);
        }
        if controls.button(cx, ids!(copy_sel_btn)).clicked(actions) {
            let text = SELECTED_TEXT.read().unwrap().trim().to_string();
            if !text.is_empty() {
                cx.copy_to_clipboard(&text);
                self.set_selection_hint(cx, localized("已复制到剪贴板 ✓", "Copied ✓"));
            }
        }
        if controls
            .button(cx, ids!(vocab_from_sel_btn))
            .clicked(actions)
        {
            let selected = SELECTED_TEXT.read().unwrap().clone();
            if let Some(word) = selected_single_word(&selected) {
                let lemma = readwise_core::vocab::lemma::lemmatize(&word);
                let book_id = CURRENT_ITEM.read().unwrap().as_ref().map(|i| i.id.clone());
                let context = self.selection_context_sentence();
                self.set_selection_hint(cx, localized("加入中…", "Adding…"));
                spawn_add_vocab(lemma, word, String::new(), book_id, context);
            } else {
                self.set_selection_hint(
                    cx,
                    localized(
                        "加入生词仅支持选择一个英文单词",
                        "Select one English word to add it to Vocabulary",
                    ),
                );
            }
        }
        if controls
            .button(cx, ids!(translate_sel_btn))
            .clicked(actions)
        {
            let text = SELECTED_TEXT.read().unwrap().trim().to_string();
            if !text.is_empty() {
                let url = format!(
                    "https://translate.google.com/?sl=en&tl=zh-CN&text={}&op=translate",
                    percent_encode_query(&text)
                );
                cx.open_url(&url, OpenUrlInPlace::No);
                self.set_selection_hint(
                    cx,
                    localized("已在浏览器中打开翻译", "Translation opened in the browser"),
                );
            }
        }
        if controls.button(cx, ids!(more_sel_btn)).clicked(actions) {
            self.overlays.selection_more_open = !self.overlays.selection_more_open;
            controls
                .view(cx, ids!(selection_more_scroll))
                .set_scroll_pos(cx, DVec2::default());
            self.relayout_selection_popup(cx);
        }
        if controls
            .button(cx, ids!(selection_more_define.hit))
            .clicked(actions)
        {
            self.submit_selection_question(
                cx,
                localized(
                    "请解释所选词语的含义、词性和在此处的用法。",
                    "Define the selected words and their meaning in this author's context.",
                ),
            );
        }
        if controls
            .button(cx, ids!(selection_more_counter.hit))
            .clicked(actions)
        {
            self.submit_selection_question(cx, localized("请提出对所选观点最有力的反驳，区分事实、假设与意见。", "Give the strongest counterpoint to this claim, distinguishing facts, assumptions and opinions."));
        }
        if controls
            .button(cx, ids!(selection_more_fact.hit))
            .clicked(actions)
        {
            let selected = SELECTED_TEXT.read().unwrap().trim().to_string();
            if !selected.is_empty() {
                cx.open_url(
                    &format!(
                        "https://www.google.com/search?q={}",
                        percent_encode_query(&selected)
                    ),
                    OpenUrlInPlace::No,
                );
                self.overlays.selection_more_open = false;
                self.relayout_selection_popup(cx);
                self.set_selection_hint(
                    cx,
                    localized(
                        "已在浏览器中打开事实核查搜索",
                        "Fact-check search opened in the browser",
                    ),
                );
            }
        }
        if controls
            .button(cx, ids!(selection_more_quote.hit))
            .clicked(actions)
        {
            let selected = SELECTED_TEXT.read().unwrap().trim().to_string();
            let source = CURRENT_BOOK
                .read()
                .unwrap()
                .as_ref()
                .map(|book| book.title.clone());
            let range = *SEL_RANGE.read().unwrap();
            if let (false, Some(title), Some(range)) = (selected.is_empty(), source, range) {
                let quote = crate::reader_selection::citation_quote(
                    &selected,
                    &title,
                    self.reader.chapter_idx,
                    range.0 .0,
                    app_language() == AppLanguage::English,
                );
                cx.copy_to_clipboard(&quote);
                self.overlays.selection_more_open = false;
                self.relayout_selection_popup(cx);
                self.set_selection_hint(
                    cx,
                    localized("已复制引文及出处 ✓", "Quote and source copied ✓"),
                );
            }
        }
        if controls
            .button(cx, ids!(selection_more_related.hit))
            .clicked(actions)
        {
            let query = SELECTED_TEXT.read().unwrap().trim().to_string();
            let book_id = CURRENT_BOOK
                .read()
                .unwrap()
                .as_ref()
                .map(|book| book.id.clone());
            if let (false, Some(book_id)) = (query.is_empty(), book_id) {
                self.clear_reader_selection(cx);
                self.reader.search_query = query.clone();
                controls
                    .text_input(cx, ids!(reader_search_input))
                    .set_text(cx, &query);
                READER_SEARCH_RESULTS.write().unwrap().clear();
                self.reader.search_open = true;
                self.reader.toc_open = false;
                self.reader.note_open = false;
                self.reader.bookmarks_open = false;
                self.reader.ai_open = false;
                self.sync_reader_panel_layout(cx);
                controls
                    .label(cx, ids!(reader_search_hint))
                    .set_text(cx, localized("正在搜索…", "Searching…"));
                spawn_reader_search(book_id, query);
                controls.redraw(cx);
            }
        }
        if controls.button(cx, ids!(ask_ai_sel_btn)).clicked(actions) {
            self.overlays.selection_ai_open = true;
            self.overlays.selection_ai_focus_pending = true;
            self.overlays.selection_more_open = false;
            self.set_selection_hint(cx, "");
            self.relayout_selection_popup(cx);
            controls
                .widget(cx, ids!(selection_ai_input))
                .set_key_focus(cx);
        }
        if controls
            .button(cx, ids!(selection_ai_back))
            .clicked(actions)
        {
            self.overlays.selection_ai_open = false;
            self.relayout_selection_popup(cx);
            cx.set_key_focus(Area::Empty);
        }
        if let Some(text) = controls
            .text_input(cx, ids!(selection_ai_input))
            .changed(actions)
        {
            self.overlays.selection_ai_draft = text;
        }
        if controls.button(cx, ids!(selection_ai_web)).clicked(actions) {
            let selected = SELECTED_TEXT.read().unwrap().trim().to_string();
            let question = controls.text_input(cx, ids!(selection_ai_input)).text();
            if !selected.is_empty() {
                cx.open_url(
                    &format!(
                        "https://www.google.com/search?q={}",
                        percent_encode_query(&format!("{selected} {}", question.trim()))
                    ),
                    OpenUrlInPlace::No,
                );
                self.set_selection_hint(
                    cx,
                    localized("已在浏览器中搜索", "Search opened in the browser"),
                );
            }
        }
        if controls.button(cx, ids!(define_sel_btn)).clicked(actions) {
            let selected = SELECTED_TEXT.read().unwrap().clone();
            let offline_hit = selected_single_word(&selected).and_then(|word| {
                let lemma = readwise_core::vocab::lemma::lemmatize(&word);
                readwise_core::vocab::dictionary::lookup(&word, &lemma)
                    .is_some()
                    .then_some((word, lemma))
            });
            if let Some((word, lemma)) = offline_hit {
                let anchor = self
                    .overlays
                    .selection_popup_anchor
                    .map(|point| WordCardAnchor::from_point(point, 10.0))
                    .unwrap_or_else(|| {
                        let popup_rect = self.ui.widget(cx, ids!(selection_popup)).area().rect(cx);
                        WordCardAnchor::from_rect(popup_rect)
                    });
                let context = self.selection_context_sentence().unwrap_or_default();
                let gloss = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .and_then(|book| book.glosses.get(&lemma).cloned())
                    .unwrap_or_default();
                self.clear_reader_selection(cx);
                self.open_offline_word_card(cx, word, lemma, gloss, anchor, context, None);
            } else {
                self.submit_selection_question(
                    cx,
                    localized(
                        "请解释所选词语的含义、词性和在此处的用法。",
                        "Define the selected words, their parts of speech and their meaning in this context.",
                    ),
                );
            }
        }
        for (id, question) in [
            (
                id!(explain_sel_btn),
                localized(
                    "请解释这段文字，并指出重要词语和表达。",
                    "Explain this passage and its important words and expressions.",
                ),
            ),
            (
                id!(selection_ai_why),
                localized("为什么在这里使用这个词？", "Why this word here?"),
            ),
            (
                id!(selection_ai_origin),
                localized(
                    "这个词源自哪里？请解释它的词源。",
                    "Where does it come from? Explain its etymology.",
                ),
            ),
            (
                id!(selection_ai_example),
                localized(
                    "请用所选词语造句，并解释用法。",
                    "Use it in a sentence and explain its usage.",
                ),
            ),
        ] {
            if controls.button(cx, &[id]).clicked(actions) {
                self.submit_selection_question(cx, question);
            }
        }
        let returned = controls
            .text_input(cx, ids!(selection_ai_input))
            .returned(actions);
        if controls
            .button(cx, ids!(selection_ai_send))
            .clicked(actions)
            || returned.is_some()
        {
            let question = returned
                .map(|(text, _)| text)
                .unwrap_or_else(|| controls.text_input(cx, ids!(selection_ai_input)).text());
            self.submit_selection_question(cx, &question);
        }
        if controls.button(cx, ids!(speak_sel_btn)).clicked(actions) {
            let text = SELECTED_TEXT.read().unwrap().trim().to_string();
            if !text.is_empty() {
                if cfg!(any(
                    target_os = "macos",
                    target_os = "windows",
                    target_os = "linux",
                    target_os = "ios",
                    target_os = "android"
                )) {
                    speak_text(text);
                    self.set_selection_hint(cx, localized("正在发音…", "Speaking…"));
                } else {
                    self.set_selection_hint(
                        cx,
                        localized(
                            "此平台暂不支持发音",
                            "Audio pronunciation is not supported on this platform",
                        ),
                    );
                }
            }
        }
        if controls.button(cx, ids!(sel_close_btn)).clicked(actions) {
            self.clear_reader_selection(cx);
            controls.redraw(cx);
        }
    }
}
