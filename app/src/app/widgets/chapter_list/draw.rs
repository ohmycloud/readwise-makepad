//! Chapter scrolling/paged drawing, page turns, and book-open layout reset.

use super::*;
use crate::app::*;

impl ChapterList {
    /// Book identity changed, not merely its annotations or page-count revision.
    pub fn reset_for_book_open(&mut self, cx: &mut Cx) {
        self.cancel_reader_tap(cx);
        self.reset_selection_gesture();
        self.page_turn.cancel();
        self.pager = ReaderPagedState::default();
        self.book_pages = BookPages::default();
        self.range_geometry_cache.clear();
        self.item_layout_widths.clear();
        self.hit_runs.clear();
        self.text_maps.clear();
        self.paragraph_cache.clear();
        self.scrollbar_pointer.cancel();
        self.view
            .reader_list(cx, ids!(list))
            .set_first_id_and_scroll(0, 0.0);
    }

    pub fn redraw_visible_code_views(&mut self, cx: &mut Cx) {
        // Code blocks keep their own draw lists. Repaint both levels after a page
        // switch so glyphs cached while another list was scrolling are refreshed.
        let codes = CODE_BLOCKS.read().unwrap();
        for (block, item, _) in &self.pager.drawn {
            if codes.get(*block).is_some_and(Option::is_some) {
                item.redraw(cx);
                item.widget(cx, ids!(code_view)).redraw(cx);
            }
        }
    }

    pub fn source_anchor(&self, block: usize, scroll: f64) -> Option<(usize, usize)> {
        self.pager.source_anchor(
            block,
            scroll,
            READER_CONTENT_VERSION.load(Ordering::Relaxed),
        )
    }

    pub fn draw_scrolling(
        &mut self,
        cx: &mut Cx2d,
        scope: &mut Scope,
        walk: Walk,
        viewport: Rect,
    ) -> DrawStep {
        self.page_turn.cancel();
        // Scrolling establishes its own reading point as the viewport moves.
        // A paged-to-scroll transition already captured the old logical point
        // in requested_source before entering this draw path.
        self.pager.reflow_source = None;
        let list_ref = self.view.reader_list(cx, ids!(list));
        let content_version = READER_CONTENT_VERSION.load(Ordering::Relaxed);
        let signature = {
            use std::hash::Hash;
            let reader_font = *READER_FONT.read().unwrap();
            let reader_font_size = *READER_FONT_SIZE.read().unwrap();
            let reader_spacing = *READER_SPACING.read().unwrap();
            let gloss_font_size = *crate::ruby_word::GLOSS_FONT_SIZE.read().unwrap();
            let gloss_enabled = *GLOSS_ENABLED.read().unwrap();
            let bold_text = *READER_BOLD_TEXT.read().unwrap();
            let margin = *READER_MARGIN.read().unwrap();
            let char_spacing = *READER_CHARACTER_SPACING.read().unwrap();
            let word_spacing = *READER_WORD_SPACING.read().unwrap();
            let justify = *READER_JUSTIFY_TEXT.read().unwrap();
            let text_width = *READER_TEXT_WIDTH.read().unwrap();
            let indent = *READER_INDENT_PARAGRAPHS.read().unwrap();
            hash_u64(|h| {
                0x5343_524fu32.hash(h);
                content_version.hash(h);
                viewport.size.x.to_bits().hash(h);
                self.compact_layout.hash(h);
                reader_font.as_str().hash(h);
                reader_font_size.map(f32::to_bits).hash(h);
                reader_spacing.plain_line_spacing().to_bits().hash(h);
                gloss_font_size.to_bits().hash(h);
                gloss_enabled.hash(h);
                bold_text.hash(h);
                margin.to_bits().hash(h);
                char_spacing.to_bits().hash(h);
                word_spacing.to_bits().hash(h);
                justify.hash(h);
                text_width.as_str().hash(h);
                indent.hash(h);
            })
        };
        let paragraphs = PARAGRAPHS.read().unwrap();
        let code_blocks = CODE_BLOCKS.read().unwrap();
        if self.pager.signature != signature || self.pager.metrics.len() != paragraphs.len() {
            // Retain the source character at the top, not an old pixel offset
            // measured at the previous column width/font size.
            self.pager.pending_source =
                self.source_anchor(list_ref.first_id(), list_ref.scroll_position());
            self.pager.metrics = vec![None; paragraphs.len()];
            self.pager.signature = signature;
            self.pager.content_version = content_version;
            self.range_geometry_cache.clear();
            self.item_layout_widths.clear();
            self.hit_runs.clear();
            self.text_maps.clear();
            self.paragraph_cache.clear();
            // ReaderList owns a separate height tree. A new PDF page with the
            // same block count must not inherit the preceding page's heights.
            if let Some(mut list) = list_ref.borrow_mut() {
                list.set_item_range(cx, 0, 0);
                list.set_item_range(cx, 0, paragraphs.len());
            }
        }
        if let Some(source) = self.pager.requested_source.take() {
            self.pager.pending_source = Some(source);
        }
        self.pager.pending_source = self
            .pager
            .pending_source
            .filter(|(block, _)| *block < paragraphs.len());
        self.pager.active = false;
        self.pager.drawn.clear();
        self.pager.page_index = Default::default();
        self.pager.pending_turn = None;
        self.pager.turn_history.clear();
        self.pager.measure_frame = NextFrame::default();
        if self.pager.pending_source.is_none() {
            if let Some((block, scroll)) = crate::reader_scroll::seek_large_scroll(
                &self.pager.metrics,
                list_ref.first_id(),
                list_ref.scroll_position(),
                viewport.size.y,
            ) {
                list_ref.set_first_id_and_scroll(block, scroll);
            }
        }
        // ReaderList refreshes its scrollbar position after emitting its draw
        // instance. Synchronize first as well, so restored/programmatic anchors
        // do not leave the thumb one draw behind the body.
        if let Some(mut list) = list_ref.borrow_mut() {
            list.update_scroll_bar(cx);
        }
        let scroll_start = (list_ref.first_id(), list_ref.scroll_position());
        self.view.view(cx, ids!(list_host)).set_visible(cx, true);
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_reader_list().borrow_mut() {
                self.hit_runs.clear();
                let mut drawn_blocks = HashSet::new();
                list.set_item_range(cx, 0, paragraphs.len());
                while let Some(item_id) = list.next_visible_item(cx) {
                    if let Some(para) = paragraphs.get(item_id) {
                        drawn_blocks.insert(item_id);
                        let code = code_blocks.get(item_id).and_then(Option::as_deref);
                        let metrics = self.draw_reader_paragraph(
                            cx, &mut list, item_id, item_id, para, code, false,
                        );
                        self.pager.metrics[item_id] = Some(metrics);
                    }
                }
                self.text_maps.retain(|id, _| drawn_blocks.contains(id));
            }
        }
        // Measure only the top/resume block, at its actual rendered width.
        // A separate clipped slot can probe the whole paragraph without
        // replacing the visible selection/highlight probe or its widget.
        let block = self
            .pager
            .pending_source
            .map_or(list_ref.first_id(), |(block, _)| block);
        if self.pager.metrics.get(block).is_some_and(Option::is_none) {
            let width = list_ref
                .get_item(list_ref.first_id())
                .map(|(_, item)| item.area().rect(cx).size.x)
                .unwrap_or(0.0);
            if width > 0.0 {
                if let Some(mut pool) = list_ref.borrow_mut() {
                    cx.begin_turtle(
                        Walk {
                            abs_pos: Some(viewport.pos),
                            width: Size::Fixed(width),
                            height: Size::Fixed(0.0),
                            ..Walk::default()
                        },
                        Layout::flow_down(),
                    );
                    self.pager.metrics[block] = Some(self.draw_reader_paragraph(
                        cx,
                        &mut pool,
                        block,
                        paragraphs.len(),
                        &paragraphs[block],
                        code_blocks.get(block).and_then(Option::as_deref),
                        true,
                    ));
                    cx.end_turtle();
                }
            }
        }
        if self.pager.requested_last_page {
            self.pager.requested_last_page = false;
            self.pager.pending_source = None;
            list_ref.scroll_to_end(cx);
            self.pager.measure_frame = cx.new_next_frame();
        } else if let Some((block, source)) = self.pager.pending_source {
            if let Some(metric) = self.pager.metrics.get(block).and_then(Option::as_ref) {
                list_ref.set_first_id_and_scroll(block, -metric.y_at(source));
                self.pager.pending_source = None;
                self.pager.measure_frame = cx.new_next_frame();
            }
        }
        if scroll_start.0 != list_ref.first_id()
            || (scroll_start.1 - list_ref.scroll_position()).abs() > 0.01
        {
            // A boundary clamp / first-item normalization happened during draw.
            // One settling draw submits the corrected native thumb geometry.
            self.pager.measure_frame = cx.new_next_frame();
        }
        self.pager.scroll_chapter = Some(CURRENT_CHAPTER.load(Ordering::Relaxed));
        DrawStep::done()
    }

    pub fn draw_pages(
        &mut self,
        cx: &mut Cx2d,
        scope: &mut Scope,
        walk: Walk,
        viewport: Rect,
    ) -> DrawStep {
        self.scrollbar_pointer.cancel();
        use crate::reader_columns::{compose_page, ColumnLayout, PageAnchor};
        let font = READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(self.font_default_size);
        let mut layout = ColumnLayout::resolve_with_margin(
            *READER_COLUMNS.read().unwrap(),
            viewport.size.x,
            viewport.size.y,
            font as f64,
            self.pager.layout.count,
            ReaderSettings::text_margin_pixels(
                *READER_TEXT_WIDTH.read().unwrap(),
                *READER_MARGIN.read().unwrap(),
            ) as f64,
        );
        // Width presets change horizontal measure, not the page's top/bottom inset.
        layout.top = (ReaderSettings::margin_pixels(*READER_MARGIN.read().unwrap()) as f64 - 20.0)
            .clamp(8.0, 60.0);
        layout.height = (viewport.size.y - layout.top * 2.0).max(1.0);
        let content_version = READER_CONTENT_VERSION.load(Ordering::Relaxed);
        let layout_signature = {
            use std::hash::Hash;
            let reader_font = *READER_FONT.read().unwrap();
            let reader_spacing = *READER_SPACING.read().unwrap();
            let gloss_font_size = *crate::ruby_word::GLOSS_FONT_SIZE.read().unwrap();
            let gloss_enabled = *GLOSS_ENABLED.read().unwrap();
            let bold_text = *READER_BOLD_TEXT.read().unwrap();
            let char_spacing = *READER_CHARACTER_SPACING.read().unwrap();
            let word_spacing = *READER_WORD_SPACING.read().unwrap();
            let justify = *READER_JUSTIFY_TEXT.read().unwrap();
            let indent = *READER_INDENT_PARAGRAPHS.read().unwrap();
            let dpi = cx.current_dpi_factor();
            hash_u64(|h| {
                layout.width.to_bits().hash(h);
                layout.height.to_bits().hash(h);
                layout.count.hash(h);
                reader_font.as_str().hash(h);
                reader_spacing.plain_line_spacing().to_bits().hash(h);
                font.to_bits().hash(h);
                gloss_font_size.to_bits().hash(h);
                gloss_enabled.hash(h);
                bold_text.hash(h);
                char_spacing.to_bits().hash(h);
                word_spacing.to_bits().hash(h);
                justify.hash(h);
                indent.hash(h);
                dpi.to_bits().hash(h);
            })
        };
        let chapter = CURRENT_CHAPTER.load(Ordering::Relaxed);
        if let Some((_, key, chapters)) = reader_book_content_key() {
            self.book_pages.configure(key, layout_signature, chapters);
        }
        let signature = reader_page_layout_signature(chapter, content_version, layout_signature);
        let list_ref = self.view.reader_list(cx, ids!(list));
        let mut anchor = PageAnchor {
            block: list_ref.first_id(),
            y: (-list_ref.scroll_position()).max(0.0),
        };
        let paragraphs = PARAGRAPHS.read().unwrap();
        let codes = CODE_BLOCKS.read().unwrap();
        if self.pager.signature != signature || self.pager.metrics.len() != paragraphs.len() {
            self.pager.needs_page_alignment = true;
            self.pager.begin_reflow(anchor, content_version);
            (self.pager.metrics, self.pager.page_index) = self
                .book_pages
                .restore(chapter, paragraphs.len())
                .unwrap_or_else(|| (vec![None; paragraphs.len()], Default::default()));
            self.pager.turn_history.clear();
            self.pager.signature = signature;
            self.pager.content_version = content_version;
            self.range_geometry_cache.clear();
            self.item_layout_widths.clear();
            self.hit_runs.clear();
            self.text_maps.clear();
        }
        self.pager.active = true;
        if let Some(requested) = self.pager.requested_source.take() {
            self.pager.pending_source = Some(requested);
            self.pager.reflow_source = Some(requested);
            self.pager.needs_page_alignment = true;
            self.pager.turn_history.clear();
        }
        self.pager.pending_source = self
            .pager
            .pending_source
            .filter(|(block, _)| *block < paragraphs.len());
        self.pager.reflow_source = self
            .pager
            .reflow_source
            .filter(|(block, _)| *block < paragraphs.len());
        self.pager.layout = layout;
        self.pager.drawn.clear();
        self.view.view(cx, ids!(list_host)).set_visible(cx, false);
        let _ = self.view.draw_walk(cx, scope, walk);
        let Some(mut pool) = list_ref.borrow_mut() else {
            return DrawStep::done();
        };
        let started = Instant::now();
        let mut measured = 0;
        let mut pages = Vec::new();
        loop {
            pages.clear();
            let mut cursor = anchor;
            let mut missing = None;
            if let Some((block, source)) = self.pager.pending_source {
                if let Some(metric) = self.pager.metrics.get(block).and_then(Option::as_ref) {
                    anchor = PageAnchor {
                        block,
                        y: metric.y_at(source),
                    };
                    cursor = anchor;
                    pool.set_first_id_and_scroll(anchor.block, -anchor.y);
                    self.pager.pending_source = None;
                } else {
                    missing = Some(block);
                }
            }
            if missing.is_none() {
                for _ in 0..layout.count {
                    match compose_page(&self.pager.metrics, cursor, layout.height) {
                        Ok(page) => {
                            cursor = page.next;
                            pages.push(page);
                        }
                        Err(block) => {
                            missing = Some(block);
                            break;
                        }
                    }
                }
            }
            let Some(block) = missing else {
                self.pager.next = cursor;
                break;
            };
            if measured >= 8 || (measured > 0 && started.elapsed().as_millis() >= 10) {
                pages.clear();
                self.view.area().redraw(cx);
                break;
            }
            let Some(para) = paragraphs.get(block) else {
                break;
            };
            // A zero-height clipped measuring viewport uses the exact display
            // width while keeping all measurement pixels off screen.
            cx.begin_turtle(
                Walk {
                    abs_pos: Some(viewport.pos),
                    width: Size::Fixed(layout.width),
                    height: Size::Fixed(0.0),
                    ..Walk::default()
                },
                Layout::flow_down(),
            );
            let metric = self.draw_reader_paragraph(
                cx,
                &mut pool,
                block,
                measured,
                para,
                codes.get(block).and_then(Option::as_deref),
                true,
            );
            cx.end_turtle();
            self.pager.metrics[block] = Some(metric);
            measured += 1;
        }
        // Fill in the chapter index progressively. UI text layout stays on the
        // rendering thread, with bounded work per frame instead of blocking an
        // entire chapter before showing its first page.
        while measured < 8 && started.elapsed().as_millis() < 10 {
            // Warm the next spread first so a quick next turn does not wait
            // behind measurement of unrelated blocks elsewhere in the chapter.
            let mut cursor = self.pager.next;
            let mut upcoming = None;
            for _ in 0..layout.count {
                match compose_page(&self.pager.metrics, cursor, layout.height) {
                    Ok(page) => cursor = page.next,
                    Err(block) => {
                        upcoming = Some(block);
                        break;
                    }
                }
            }
            let preceding = self.book_pages.next_work(chapter, true);
            let block = upcoming.or_else(|| {
                preceding
                    .is_none()
                    .then(|| self.pager.metrics.iter().position(Option::is_none))
                    .flatten()
            });
            if let Some(block) = block {
                cx.begin_turtle(
                    Walk {
                        abs_pos: Some(viewport.pos),
                        width: Size::Fixed(layout.width),
                        height: Size::Fixed(0.0),
                        ..Walk::default()
                    },
                    Layout::flow_down(),
                );
                let metric = self.draw_reader_paragraph(
                    cx,
                    &mut pool,
                    block,
                    measured,
                    &paragraphs[block],
                    codes.get(block).and_then(Option::as_deref),
                    true,
                );
                cx.end_turtle();
                self.pager.metrics[block] = Some(metric);
                measured += 1;
            } else if let Some((other_chapter, block, content)) =
                preceding.or_else(|| self.book_pages.next_work(chapter, false))
            {
                // Measure other chapters with the display renderer and isolate
                // their source/selection caches from the visible chapter.
                let geometry = std::mem::take(&mut self.range_geometry_cache);
                let widths = std::mem::take(&mut self.item_layout_widths);
                let runs = std::mem::take(&mut self.hit_runs);
                let maps = std::mem::take(&mut self.text_maps);
                cx.begin_turtle(
                    Walk {
                        abs_pos: Some(viewport.pos),
                        width: Size::Fixed(layout.width),
                        height: Size::Fixed(0.0),
                        ..Walk::default()
                    },
                    Layout::flow_down(),
                );
                let para = &content.chapters[other_chapter];
                let metric = self.draw_reader_paragraph(
                    cx,
                    &mut pool,
                    block,
                    measured,
                    &para.paragraphs[block],
                    para.codes[block].as_deref(),
                    true,
                );
                cx.end_turtle();
                self.range_geometry_cache = geometry;
                self.item_layout_widths = widths;
                self.hit_runs = runs;
                self.text_maps = maps;
                self.book_pages
                    .record_block(other_chapter, block, metric, layout.height);
                measured += 1;
            } else {
                break;
            }
        }
        self.pager.anchor = anchor;
        self.pager.spread_ready = !pages.is_empty();
        self.pager.visible_pages = pages
            .iter()
            .filter(|page| !page.fragments.is_empty())
            .count();
        self.hit_runs.clear();
        for (column, page) in pages.iter().enumerate() {
            for (slot, fragment) in page.fragments.iter().enumerate() {
                let pos = viewport.pos
                    + dvec2(
                        layout.left + column as f64 * (layout.width + layout.gap),
                        layout.top + fragment.top,
                    );
                let clip = Rect {
                    pos,
                    size: dvec2(layout.width, fragment.to - fragment.from),
                };
                cx.begin_turtle(
                    Walk {
                        abs_pos: Some(pos),
                        width: Size::Fixed(clip.size.x),
                        height: Size::Fixed(clip.size.y),
                        ..Walk::default()
                    },
                    Layout::flow_down(),
                );
                cx.begin_turtle(
                    Walk {
                        abs_pos: Some(pos - dvec2(0.0, fragment.from)),
                        width: Size::Fixed(layout.width),
                        height: Size::fit(),
                        ..Walk::default()
                    },
                    Layout::flow_down(),
                );
                // Reuse a bounded set of visible slots, not one retained widget
                // for every paragraph ever visited in a long book.
                // Keep IDs dense: native ReaderList event dispatch visits
                // min_id..=max_id when switching back to continuous scrolling.
                // Slots 0..8 are reserved for offscreen measurement above.
                let cache_id = 8 + slot * 2 + column;
                self.draw_reader_paragraph(
                    cx,
                    &mut pool,
                    fragment.block,
                    cache_id,
                    &paragraphs[fragment.block],
                    codes.get(fragment.block).and_then(Option::as_deref),
                    false,
                );
                if let Some((_, widget)) = pool.get_item(cache_id) {
                    self.pager.drawn.push((fragment.block, widget, clip));
                }
                cx.end_turtle();
                cx.end_turtle();
            }
        }
        self.pager
            .page_index
            .advance(&self.pager.metrics, layout.height);
        self.book_pages
            .record_current(chapter, &self.pager.metrics, &self.pager.page_index);
        if self.pager.page_index.complete && self.pager.requested_last_page {
            let last = self.pager.page_index.starts.len().saturating_sub(1);
            let target = self
                .pager
                .page_index
                .starts
                .get(last / layout.count * layout.count)
                .copied()
                .unwrap_or_default();
            pool.set_first_id_and_scroll(target.block, -target.y);
            self.pager.requested_last_page = false;
            self.pager.needs_page_alignment = false;
            self.pager.spread_ready = false;
            self.pager.measure_frame = cx.new_next_frame();
        } else if self.pager.needs_page_alignment && self.pager.pending_source.is_none() {
            // A restored source offset must remain visible, but subsequent
            // turns must land on the same canonical page starts as the footer.
            if let Some(target) = self.pager.page_index.containing(anchor) {
                if target != anchor {
                    pool.set_first_id_and_scroll(target.block, -target.y);
                    self.pager.spread_ready = false;
                    self.pager.measure_frame = cx.new_next_frame();
                }
                self.pager.needs_page_alignment = false;
            }
        }
        if !self.pager.page_index.complete || self.book_pages.next_work(chapter, false).is_some() {
            self.pager.measure_frame = cx.new_next_frame();
        }
        self.text_maps
            .retain(|id, _| self.pager.drawn.iter().any(|(block, _, _)| block == id));
        drop(pool);
        drop(codes);
        drop(paragraphs);
        if self.pager.extend_selection_after_draw && !pages.is_empty() {
            self.pager.extend_selection_after_draw = false;
            if self.selecting {
                self.extend_after_scroll(cx);
            }
        }
        DrawStep::done()
    }

    pub fn active_items(&self, cx: &mut Cx) -> Vec<(usize, WidgetRef, Rect)> {
        if self.pager.active {
            return self.pager.drawn.clone();
        }
        let list = self.view.reader_list(cx, ids!(list));
        (list.first_id()..list.first_id() + list.visible_items() + 1)
            .filter_map(|id| {
                list.get_item(id).and_then(|(_, item)| {
                    let area = item.area();
                    // Reapply/recycled slots may still reference an older
                    // draw list; clipped_rect cannot dereference those safely.
                    area.is_valid(cx).then(|| (id, item, area.clipped_rect(cx)))
                })
            })
            .collect()
    }

    pub fn reader_rect(&self, cx: &mut Cx) -> Rect {
        if self.pager.active {
            self.view.area().rect(cx)
        } else {
            self.view.reader_list(cx, ids!(list)).area().rect(cx)
        }
    }

    /// Returns false only at an actual chapter boundary. Missing measurements
    /// keep the current page in place until the next draw completes them.
    pub fn turn_page(&mut self, cx: &mut Cx, forward: bool) -> bool {
        use crate::reader_columns::PageAnchor;
        if self.pager.page_ready() {
            // The current destination has already been painted. A quick
            // opposite-direction click should turn from it immediately,
            // even while its visual transition is still finishing.
            self.page_turn.finish_if_ready();
        }
        if self.page_turn.busy() || !self.pager.page_ready() {
            self.pager.pending_turn = Some(forward);
            self.pager.measure_frame = cx.new_next_frame();
            return true;
        }
        self.pager.pending_turn = None;
        let target = if forward {
            if self.pager.next.block >= self.pager.metrics.len() {
                return false;
            }
            self.pager.turn_history.push(self.pager.anchor);
            self.pager.next
        } else if let Some(previous) = self.pager.turn_history.pop() {
            previous
        } else {
            if self.pager.anchor == PageAnchor::default() {
                return false;
            }
            if self
                .pager
                .page_index
                .containing(self.pager.anchor)
                .is_none()
            {
                self.pager.pending_turn = Some(false);
                self.pager.measure_frame = cx.new_next_frame();
                return true;
            }
            let current = self.pager.page_index.starts.partition_point(|a| {
                a.block < self.pager.anchor.block
                    || (a.block == self.pager.anchor.block && a.y < self.pager.anchor.y - 0.5)
            });
            self.pager
                .page_index
                .starts
                .get(current.saturating_sub(self.pager.layout.count))
                .copied()
                .unwrap_or_default()
        };
        self.view
            .reader_list(cx, ids!(list))
            .set_first_id_and_scroll(target.block, -target.y);
        self.pager.anchor = target;
        self.pager.did_navigate();
        // This is an intentional reading move, not a restored offset. Do not
        // snap it backwards later when the rest of the index becomes available.
        self.pager.needs_page_alignment = false;
        self.pager.spread_ready = false;
        self.pager.extend_selection_after_draw = self.selecting;
        if !self.selecting {
            self.page_turn.request(cx, forward);
        }
        self.view.redraw(cx);
        true
    }

    pub fn text_map(&self, block: usize, source: &str) -> Option<&crate::reader_text::TextMap> {
        self.text_maps
            .get(&block)
            .filter(|(hash, _)| *hash == reader_source_hash(source))
            .map(|(_, map)| map)
    }

    pub fn set_compact_layout(&mut self, cx: &mut Cx, compact_layout: bool) {
        if self.compact_layout == compact_layout {
            return;
        }
        self.compact_layout = compact_layout;
        self.cancel_reader_tap(cx);
        self.apply_reader_margin(cx);
        let drag_scrolling = compact_layout || cfg!(any(target_os = "android", target_os = "ios"));
        let mut list_widget = self.view.widget(cx, ids!(list));
        script_apply_eval!(cx, list_widget, {
            drag_scrolling: #(drag_scrolling)
        });
        let list = self.view.reader_list(cx, ids!(list));
        if let Some(mut inner) = list.borrow_mut() {
            inner.selectable = !compact_layout;
            inner.clear_selection(cx);
        }
        self.reset_selection_gesture();
        *SEL_RANGE.write().unwrap() = None;
        SELECTED_TEXT.write().unwrap().clear();
        Cx::post_action(SelAction::Hide);
        self.view.redraw(cx);
    }

    pub fn apply_reader_margin(&mut self, cx: &mut Cx) {
        let margin = ReaderSettings::text_margin_pixels(
            *READER_TEXT_WIDTH.read().unwrap(),
            *READER_MARGIN.read().unwrap(),
        ) as f64;
        let edge = if self.compact_layout {
            (margin * (24.0 / 28.0)).clamp(12.0, 80.0)
        } else {
            margin
        };
        let top = (ReaderSettings::margin_pixels(*READER_MARGIN.read().unwrap()) as f64 - 20.0)
            .clamp(8.0, 60.0);
        let reader_padding = Inset {
            left: edge,
            right: edge,
            top,
            bottom: top,
        };
        let mut list_widget = self.view.widget(cx, ids!(list));
        script_apply_eval!(cx, list_widget, {padding: #(reader_padding)});
        self.view.redraw(cx);
    }
}
