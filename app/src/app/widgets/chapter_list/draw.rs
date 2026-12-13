//! Chapter scrolling/paged drawing, page turns, and book-open layout reset.

use super::*;
use crate::app::*;

const VISIBLE_MEASURE_MAX_BLOCKS: usize = 48;
const VISIBLE_MEASURE_BUDGET_MS: u128 = 14;
const ALIGN_MEASURE_BUDGET_MS: u128 = 12;
const ACTIVE_MEASURE_MAX_BLOCKS: usize = 64;
const ACTIVE_MEASURE_BUDGET_MS: u128 = 8;
const IDLE_PREWARM_MAX_BLOCKS: usize = 24;
const IDLE_PREWARM_BUDGET_MS: u128 = 3;
const MEASURE_TEMPLATE_COUNT: usize = 5;
const MEASURE_FRAME_MAX_BLOCKS: usize = (if ACTIVE_MEASURE_MAX_BLOCKS > VISIBLE_MEASURE_MAX_BLOCKS {
    ACTIVE_MEASURE_MAX_BLOCKS
} else {
    VISIBLE_MEASURE_MAX_BLOCKS
}) + IDLE_PREWARM_MAX_BLOCKS;
const VISIBLE_PAGE_SLOT_START: usize = MEASURE_FRAME_MAX_BLOCKS * MEASURE_TEMPLATE_COUNT;

/// Each View's DrawStateWrap runs once per redraw ID. Give every measurement in
/// this frame a distinct slot, retaining template lanes for reuse across frames.
fn offscreen_measure_slot(para: &str, code_text: Option<&str>, ordinal: usize) -> usize {
    let template = if code_text.is_some() {
        4
    } else {
        match (is_table_block(para), para.contains("<ruby")) {
            (true, true) => 3,
            (true, false) => 2,
            (false, true) => 1,
            (false, false) => 0,
        }
    };
    ordinal * MEASURE_TEMPLATE_COUNT + template
}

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
        self.measure_paragraph_cache.clear();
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
                            cx, &mut list, item_id, item_id, para, code, false, None,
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
                        None,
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
        use crate::reader_columns::{compose_page, PageAnchor};
        let dpi = cx.current_dpi_factor();
        self.last_viewport_size = viewport.size;
        self.last_dpi_factor = dpi;
        let font = READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(self.font_default_size);
        let layout = self.resolve_column_layout(
            viewport.size,
            *READER_COLUMNS.read().unwrap(),
            self.pager.layout.count,
        );
        let content_version = READER_CONTENT_VERSION.load(Ordering::Relaxed);
        let layout_signature = self.layout_signature_for(layout, font, dpi);
        let chapter = CURRENT_CHAPTER.load(Ordering::Relaxed);
        if let Some((_, key, chapters)) = reader_book_content_key() {
            self.book_pages.configure_with_area(
                key,
                layout_signature,
                chapters,
                layout.width * layout.height,
            );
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
        // If the chapter index is already cached (e.g. backward chapter turn
        // or returning to a cached column layout), land directly on the final
        // spread before composing Frame 1.
        self.pager
            .page_index
            .advance(&self.pager.metrics, layout.height);
        if self.pager.page_index.complete && self.pager.requested_last_page {
            let last = self.pager.page_index.starts.len().saturating_sub(1);
            let target = self
                .pager
                .page_index
                .starts
                .get(last / layout.count * layout.count)
                .copied()
                .unwrap_or_default();
            anchor = target;
            pool.set_first_id_and_scroll(target.block, -target.y);
            self.pager.requested_last_page = false;
            self.pager.needs_page_alignment = false;
        }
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
            // Snap to the canonical page start BEFORE composing & painting
            // whenever the chapter prefix is already measured, eliminating
            // post-draw jumps and 1-frame footer placeholders.
            if missing.is_none()
                && self.pager.needs_page_alignment
                && self.pager.pending_source.is_none()
            {
                self.pager
                    .page_index
                    .advance(&self.pager.metrics, layout.height);
                if let Some(target) = self.pager.page_index.containing(anchor) {
                    if target != anchor {
                        anchor = target;
                        cursor = anchor;
                        pool.set_first_id_and_scroll(anchor.block, -anchor.y);
                    }
                    self.pager.needs_page_alignment = false;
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
            if measured >= VISIBLE_MEASURE_MAX_BLOCKS
                || (measured > 0 && started.elapsed().as_millis() >= VISIBLE_MEASURE_BUDGET_MS)
            {
                pages.clear();
                self.view.area().redraw(cx);
                break;
            }
            let Some(para) = paragraphs.get(block) else {
                break;
            };
            let code = codes.get(block).and_then(Option::as_deref);
            let slot = offscreen_measure_slot(para, code, measured);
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
            let metric =
                self.draw_reader_paragraph(cx, &mut pool, block, slot, para, code, true, None);
            cx.end_turtle();
            self.pager.metrics[block] = Some(metric);
            measured += 1;
        }
        // On a cold reflow, try to finish measuring `0..=anchor.block` within
        // the Frame-1 budget so canonical page alignment happens BEFORE drawing
        // `pages` (preventing a visible Frame-2 jump on typical chapters).
        if self.pager.needs_page_alignment
            && self.pager.pending_source.is_none()
            && !pages.is_empty()
            && !paragraphs.is_empty()
        {
            let prefix_end = anchor.block.min(paragraphs.len() - 1);
            while measured < VISIBLE_MEASURE_MAX_BLOCKS
                && started.elapsed().as_millis() < ALIGN_MEASURE_BUDGET_MS
            {
                let Some(block) = self.pager.metrics[..=prefix_end]
                    .iter()
                    .position(Option::is_none)
                else {
                    break;
                };
                let para = &paragraphs[block];
                let code = codes.get(block).and_then(Option::as_deref);
                let slot = offscreen_measure_slot(para, code, measured);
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
                    cx, &mut pool, block, slot, para, code, true, None,
                );
                cx.end_turtle();
                self.pager.metrics[block] = Some(metric);
                measured += 1;
            }
            self.pager
                .page_index
                .advance(&self.pager.metrics, layout.height);
            if let Some(target) = self.pager.page_index.containing(anchor) {
                self.pager.needs_page_alignment = false;
                if target != anchor {
                    let mut cursor = target;
                    let mut recomposed = Vec::with_capacity(layout.count);
                    let mut ok = true;
                    for _ in 0..layout.count {
                        match compose_page(&self.pager.metrics, cursor, layout.height) {
                            Ok(page) => {
                                cursor = page.next;
                                recomposed.push(page);
                            }
                            Err(_) => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok && !recomposed.is_empty() {
                        anchor = target;
                        self.pager.next = cursor;
                        pages = recomposed;
                        pool.set_first_id_and_scroll(anchor.block, -anchor.y);
                    }
                }
            }
        }
        // Fill in the chapter and book index progressively with a bounded frame
        // budget. Priority: next spread -> current chapter prefix -> rest of
        // current chapter -> preceding chapters -> remaining chapters.
        while !self.page_turn.busy()
            && measured < ACTIVE_MEASURE_MAX_BLOCKS
            && started.elapsed().as_millis() < ACTIVE_MEASURE_BUDGET_MS
        {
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
            let current_prefix = if paragraphs.is_empty() {
                None
            } else {
                let end = anchor.block.min(paragraphs.len() - 1);
                self.pager.metrics[..=end].iter().position(Option::is_none)
            };
            let current_block = upcoming
                .or(current_prefix)
                .or_else(|| self.pager.metrics.iter().position(Option::is_none));
            if let Some(block) = current_block {
                let para = &paragraphs[block];
                let code = codes.get(block).and_then(Option::as_deref);
                let slot = offscreen_measure_slot(para, code, measured);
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
                    cx, &mut pool, block, slot, para, code, true, None,
                );
                cx.end_turtle();
                self.pager.metrics[block] = Some(metric);
                measured += 1;
            } else if let Some((other_chapter, block, content)) = self
                .book_pages
                .next_work(chapter, true)
                .or_else(|| self.book_pages.next_work(chapter, false))
            {
                let para_ch = &content.chapters[other_chapter];
                let para = &para_ch.paragraphs[block];
                let code = para_ch.codes[block].as_deref();
                let slot = offscreen_measure_slot(para, code, measured);
                cx.begin_turtle(
                    Walk {
                        abs_pos: Some(viewport.pos),
                        width: Size::Fixed(layout.width),
                        height: Size::Fixed(0.0),
                        ..Walk::default()
                    },
                    Layout::flow_down(),
                );
                let metric = self.measure_isolated_paragraph(
                    cx,
                    &mut pool,
                    block,
                    slot,
                    para,
                    code,
                    layout.height,
                );
                cx.end_turtle();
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
                // Reserve every active/background/prewarm measurement slot.
                let cache_id = VISIBLE_PAGE_SLOT_START + slot * 2 + column;
                self.draw_reader_paragraph(
                    cx,
                    &mut pool,
                    fragment.block,
                    cache_id,
                    &paragraphs[fragment.block],
                    codes.get(fragment.block).and_then(Option::as_deref),
                    false,
                    Some(clip),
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
            self.pager.anchor = target;
            self.pager.requested_last_page = false;
            self.pager.needs_page_alignment = false;
            self.pager.spread_ready = false;
            self.pager.measure_frame = cx.new_next_frame();
        } else if self.pager.needs_page_alignment && self.pager.pending_source.is_none() {
            // A restored source offset must remain visible, but subsequent
            // turns must land on the same canonical page starts as the footer.
            // Keep spread_ready true so the footer never blinks to a placeholder.
            if let Some(target) = self.pager.page_index.containing(anchor) {
                if target != anchor {
                    pool.set_first_id_and_scroll(target.block, -target.y);
                    self.pager.anchor = target;
                    self.pager.measure_frame = cx.new_next_frame();
                }
                self.pager.needs_page_alignment = false;
            }
        }
        if !self.pager.page_index.complete || self.book_pages.next_work(chapter, false).is_some() {
            self.pager.measure_frame = cx.new_next_frame();
        } else if !self.selecting && !self.page_turn.busy() {
            // Once the active column layout is 100% measured, gently pre-warm
            // the opposite single/two-column layout during idle frames so even
            // the very first 1-col <-> 2-col switch renders exact pages on Frame 1.
            if let Some((alt_layout, alt_sig)) =
                self.alternate_column_layout(viewport.size, layout, font, dpi)
            {
                let alt_area = alt_layout.width * alt_layout.height;
                let prewarm_started = Instant::now();
                let mut prewarmed = 0usize;
                while prewarmed < IDLE_PREWARM_MAX_BLOCKS
                    && prewarm_started.elapsed().as_millis() < IDLE_PREWARM_BUDGET_MS
                {
                    let Some((other_chapter, block, content)) = self
                        .book_pages
                        .next_prewarm_work(alt_sig, alt_area, chapter)
                    else {
                        break;
                    };
                    let para_ch = &content.chapters[other_chapter];
                    let para = &para_ch.paragraphs[block];
                    let code = para_ch.codes[block].as_deref();
                    let slot = offscreen_measure_slot(para, code, measured + prewarmed);
                    cx.begin_turtle(
                        Walk {
                            abs_pos: Some(viewport.pos),
                            width: Size::Fixed(alt_layout.width),
                            height: Size::Fixed(0.0),
                            ..Walk::default()
                        },
                        Layout::flow_down(),
                    );
                    let metric = self.measure_isolated_paragraph(
                        cx,
                        &mut pool,
                        block,
                        slot,
                        para,
                        code,
                        alt_layout.height,
                    );
                    cx.end_turtle();
                    self.book_pages.record_prewarm_block(
                        alt_sig,
                        other_chapter,
                        block,
                        metric,
                        alt_layout.height,
                    );
                    prewarmed += 1;
                }
                if self
                    .book_pages
                    .next_prewarm_work(alt_sig, alt_area, chapter)
                    .is_some()
                {
                    self.pager.measure_frame = cx.new_next_frame();
                }
            }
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

    pub fn resolve_column_layout(
        &self,
        viewport_size: DVec2,
        mode: ReaderColumns,
        previous_count: usize,
    ) -> crate::reader_columns::ColumnLayout {
        let font = READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(self.font_default_size);
        let margin = *READER_MARGIN.read().unwrap();
        let text_width = *READER_TEXT_WIDTH.read().unwrap();
        resolve_reader_column_layout(
            viewport_size,
            mode,
            previous_count,
            font,
            text_width,
            margin,
        )
    }

    pub fn layout_signature_for(
        &self,
        layout: crate::reader_columns::ColumnLayout,
        font: f32,
        dpi: f64,
    ) -> u64 {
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
    }

    pub fn alternate_column_layout(
        &self,
        viewport_size: DVec2,
        active: crate::reader_columns::ColumnLayout,
        font: f32,
        dpi: f64,
    ) -> Option<(crate::reader_columns::ColumnLayout, u64)> {
        let margin = *READER_MARGIN.read().unwrap();
        let text_width = *READER_TEXT_WIDTH.read().unwrap();
        let alt = alternate_reader_column_layout(viewport_size, active, font, text_width, margin)?;
        Some((alt, self.layout_signature_for(alt, font, dpi)))
    }

    /// Synchronously previews a column/typography layout switch before the next
    /// draw so warm layouts resolve exact canonical spreads immediately and cold
    /// layouts project calibrated proportional page numbers on Frame 1.
    pub fn sync_layout_preview(&mut self, cx: &mut Cx, chapter: usize) -> bool {
        use crate::reader_columns::{compose_page, PageAnchor};
        if !READER_TURN_MODE.read().unwrap().is_paged() {
            return false;
        }
        let viewport_size = if self.last_viewport_size.x > 1.0 && self.last_viewport_size.y > 1.0 {
            self.last_viewport_size
        } else {
            self.view.area().rect(cx).size
        };
        let dpi = self.last_dpi_factor;
        if viewport_size.x <= 1.0 || viewport_size.y <= 1.0 || dpi <= 0.0 {
            return false;
        }
        let font = READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(self.font_default_size);
        let layout = self.resolve_column_layout(
            viewport_size,
            *READER_COLUMNS.read().unwrap(),
            self.pager.layout.count,
        );
        let layout_signature = self.layout_signature_for(layout, font, dpi);
        let content_version = READER_CONTENT_VERSION.load(Ordering::Relaxed);
        let signature = reader_page_layout_signature(chapter, content_version, layout_signature);
        let paragraphs_len = PARAGRAPHS.read().unwrap().len();
        if self.pager.active
            && self.pager.signature == signature
            && self.pager.metrics.len() == paragraphs_len
        {
            return false;
        }
        self.page_turn.cancel();
        self.pager.pending_turn = None;
        if let Some((_, key, chapters)) = reader_book_content_key() {
            self.book_pages.configure_with_area(
                key,
                layout_signature,
                chapters,
                layout.width * layout.height,
            );
        }
        let list_ref = self.view.reader_list(cx, ids!(list));
        let mut anchor = PageAnchor {
            block: list_ref.first_id(),
            y: (-list_ref.scroll_position()).max(0.0),
        };
        self.pager.needs_page_alignment = true;
        self.pager.begin_reflow(anchor, content_version);
        (self.pager.metrics, self.pager.page_index) = self
            .book_pages
            .restore(chapter, paragraphs_len)
            .unwrap_or_else(|| (vec![None; paragraphs_len], Default::default()));
        self.pager.turn_history.clear();
        self.pager.signature = signature;
        self.pager.content_version = content_version;
        self.pager.layout = layout;
        self.pager.active = true;
        self.range_geometry_cache.clear();
        self.item_layout_widths.clear();
        self.hit_runs.clear();
        self.text_maps.clear();
        if let Some(requested) = self.pager.requested_source.take() {
            self.pager.pending_source = Some(requested);
            self.pager.reflow_source = Some(requested);
            self.pager.needs_page_alignment = true;
        }
        self.pager.pending_source = self
            .pager
            .pending_source
            .filter(|(block, _)| *block < paragraphs_len);
        self.pager.reflow_source = self
            .pager
            .reflow_source
            .filter(|(block, _)| *block < paragraphs_len);

        self.pager
            .page_index
            .advance(&self.pager.metrics, layout.height);
        if let Some((block, source)) = self.pager.pending_source {
            if let Some(metric) = self.pager.metrics.get(block).and_then(Option::as_ref) {
                anchor = PageAnchor {
                    block,
                    y: metric.y_at(source),
                };
                self.pager.pending_source = None;
            }
        }
        if self.pager.needs_page_alignment && self.pager.pending_source.is_none() {
            if let Some(target) = self.pager.page_index.containing(anchor) {
                anchor = target;
                self.pager.needs_page_alignment = false;
            }
        }
        let mut cursor = anchor;
        let mut visible_pages = 0usize;
        let mut composed_all = self.pager.pending_source.is_none();
        if composed_all {
            for _ in 0..layout.count {
                match compose_page(&self.pager.metrics, cursor, layout.height) {
                    Ok(page) => {
                        if !page.fragments.is_empty() {
                            visible_pages += 1;
                        }
                        cursor = page.next;
                    }
                    Err(_) => {
                        composed_all = false;
                        break;
                    }
                }
            }
        }
        if composed_all {
            list_ref.set_first_id_and_scroll(anchor.block, -anchor.y);
            self.pager.anchor = anchor;
            self.pager.next = cursor;
            self.pager.visible_pages = visible_pages;
            self.pager.spread_ready = visible_pages > 0;
        } else {
            self.pager.anchor = self
                .pager
                .pending_source
                .map_or(anchor, |(block, _)| PageAnchor { block, y: 0.0 });
            self.pager.visible_pages = layout.count;
            self.pager.spread_ready = false;
        }
        true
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

pub(in crate::app) fn resolve_reader_column_layout(
    viewport_size: DVec2,
    mode: ReaderColumns,
    previous_count: usize,
    font: f32,
    text_width: readwise_core::settings::ReaderTextWidth,
    margin: f32,
) -> crate::reader_columns::ColumnLayout {
    let mut layout = crate::reader_columns::ColumnLayout::resolve_with_margin(
        mode,
        viewport_size.x,
        viewport_size.y,
        font as f64,
        previous_count,
        ReaderSettings::text_margin_pixels(text_width, margin) as f64,
    );
    // Width presets change horizontal measure, not the page's top/bottom inset.
    layout.top = (ReaderSettings::margin_pixels(margin) as f64 - 20.0).clamp(8.0, 60.0);
    layout.height = (viewport_size.y - layout.top * 2.0).max(1.0);
    layout
}

pub(in crate::app) fn alternate_reader_column_layout(
    viewport_size: DVec2,
    active: crate::reader_columns::ColumnLayout,
    font: f32,
    text_width: readwise_core::settings::ReaderTextWidth,
    margin: f32,
) -> Option<crate::reader_columns::ColumnLayout> {
    let opposite = if active.count == 2 {
        ReaderColumns::One
    } else {
        ReaderColumns::Two
    };
    let alt = resolve_reader_column_layout(
        viewport_size,
        opposite,
        active.count,
        font,
        text_width,
        margin,
    );
    (alt.count != active.count).then_some(alt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_template_measurements_use_distinct_widgets_in_one_frame() {
        let mut slots = HashSet::new();
        for ordinal in 0..MEASURE_FRAME_MAX_BLOCKS {
            let paragraph = if ordinal % 2 == 0 {
                "<h2>Short heading</h2>"
            } else {
                "<p>A much longer paragraph with several wrapped lines.</p>"
            };
            let slot = offscreen_measure_slot(paragraph, None, ordinal);
            assert!(
                slots.insert(slot),
                "measurement {ordinal} repeats widget {slot}"
            );
            assert!(
                slot < VISIBLE_PAGE_SLOT_START,
                "measurement overlaps visible items"
            );
        }
    }

    #[test]
    fn measurement_template_lanes_remain_stable_without_visible_slot_collisions() {
        let templates = [
            ("<p>Plain text</p>", None),
            ("<p><ruby>word</ruby></p>", None),
            ("<table><tr><td>cell</td></tr></table>", None),
            ("<table><tr><td><ruby>word</ruby></td></tr></table>", None),
            ("<pre>code</pre>", Some("code")),
        ];
        let mut frame_slots = HashSet::new();
        for ordinal in 0..MEASURE_FRAME_MAX_BLOCKS {
            for (paragraph, code) in templates {
                let slot = offscreen_measure_slot(paragraph, code, ordinal);
                assert!(
                    frame_slots.insert(slot),
                    "template lane aliases another measurement"
                );
                assert!(slot < VISIBLE_PAGE_SLOT_START);
                assert_eq!(
                    slot,
                    offscreen_measure_slot(paragraph, code, ordinal),
                    "the next frame must reuse the same template slot"
                );
            }
        }
        for column in 0..2 {
            for fragment in 0..ACTIVE_MEASURE_MAX_BLOCKS {
                assert!(!frame_slots.contains(&(VISIBLE_PAGE_SLOT_START + fragment * 2 + column)));
            }
        }
    }
}
