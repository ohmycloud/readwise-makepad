//! Persistent reading location (`ReaderLocation`), progress snapshots, and pagination math tests.

use crate::app::*;

/// 持久化阅读位置：兼容旧章节号和 v2 像素偏移；v3 使用原文 UTF-8 偏移，
/// 字号、分栏和横竖屏重排后恢复到包含该字符的行。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::app) struct ReaderLocation {
    pub(in crate::app) chapter: usize,
    pub(in crate::app) block: usize,
    pub(in crate::app) scroll: f64,
    pub(in crate::app) source: Option<usize>,
}

impl ReaderLocation {
    pub(in crate::app) fn encode(self) -> String {
        let scroll = if self.scroll.is_finite() {
            self.scroll
        } else {
            0.0
        };
        if let Some(source) = self.source {
            format!("v3:{}:{}:{source}", self.chapter, self.block)
        } else {
            format!("v2:{}:{}:{scroll}", self.chapter, self.block)
        }
    }

    pub(in crate::app) fn decode(value: &str, chapter_count: usize) -> Self {
        let legacy = || {
            value
                .parse::<usize>()
                .ok()
                .filter(|chapter| *chapter < chapter_count)
                .map(|chapter| Self {
                    chapter,
                    ..Self::default()
                })
                .unwrap_or_default()
        };
        let v3 = value.starts_with("v3:");
        let Some(encoded) = value
            .strip_prefix("v2:")
            .or_else(|| value.strip_prefix("v3:"))
        else {
            return legacy();
        };
        let mut fields = encoded.split(':');
        let Some(chapter) = fields.next().and_then(|field| field.parse::<usize>().ok()) else {
            return legacy();
        };
        let Some(block) = fields.next().and_then(|field| field.parse::<usize>().ok()) else {
            return legacy();
        };
        let Some(position) = fields.next() else {
            return legacy();
        };
        let source = if v3 {
            position.parse::<usize>().ok()
        } else {
            None
        };
        if v3 && source.is_none() {
            return legacy();
        }
        let Some(scroll) = (if v3 {
            Some(0.0)
        } else {
            position.parse::<f64>().ok()
        }) else {
            return legacy();
        };
        if fields.next().is_some() || chapter >= chapter_count || !scroll.is_finite() {
            return legacy();
        }
        Self {
            chapter,
            block,
            scroll,
            source,
        }
    }
}

pub(in crate::app) fn bookmark_covers_location(
    bookmark: ReaderLocation,
    current: ReaderLocation,
) -> bool {
    bookmark.chapter == current.chapter
        && bookmark.block == current.block
        && bookmark
            .source
            .zip(current.source)
            .is_none_or(|(saved, now)| saved.abs_diff(now) < 256)
}

#[derive(Clone, Debug)]
pub(in crate::app) struct ReaderProgressSnapshot {
    pub(in crate::app) book_id: String,
    pub(in crate::app) chapter_count: usize,
    pub(in crate::app) location: ReaderLocation,
}

pub(in crate::app) fn write_reader_progress(
    snapshot: &ReaderProgressSnapshot,
) -> Result<(), String> {
    let Some(db) = DB.get() else { return Ok(()) };
    db.update_progress(
        &snapshot.book_id,
        (snapshot.location.chapter + 1) as i64,
        snapshot.chapter_count as i64,
        &snapshot.location.encode(),
    )
}

/// 串行、去旧地保存滚动位置，避免密集滚动产生的后台写入乱序覆盖新位置。
pub(in crate::app) fn spawn_save_progress(snapshot: ReaderProgressSnapshot) {
    let version = READER_PROGRESS_SAVE_VERSION.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        let Ok(_guard) = READER_PROGRESS_SAVE_LOCK.lock() else {
            ::log::error!("阅读进度保存队列已损坏");
            return;
        };
        if version != READER_PROGRESS_SAVE_VERSION.load(Ordering::Relaxed) {
            return;
        }
        if let Err(error) = write_reader_progress(&snapshot) {
            ::log::error!("保存阅读进度失败: {error}");
        }
    });
}

/// 进入后台、离开阅读页或退出时同步落盘；版本号会淘汰仍在等待的旧异步写入。
pub(in crate::app) fn save_progress_now(snapshot: ReaderProgressSnapshot) {
    READER_PROGRESS_SAVE_VERSION.fetch_add(1, Ordering::Relaxed);
    let Ok(_guard) = READER_PROGRESS_SAVE_LOCK.lock() else {
        ::log::error!("阅读进度保存队列已损坏");
        return;
    };
    if let Err(error) = write_reader_progress(&snapshot) {
        ::log::error!("保存阅读进度失败: {error}");
    }
}

#[cfg(test)]
mod reader_location_tests {
    use super::*;

    #[test]
    fn reader_location_round_trips_chapter_block_and_scroll() {
        let location = ReaderLocation {
            chapter: 3,
            block: 27,
            scroll: -18.75,
            source: None,
        };
        assert_eq!(ReaderLocation::decode(&location.encode(), 8), location);
    }

    #[test]
    fn reader_location_v3_preserves_source_anchor_independently_of_pixels() {
        let location = ReaderLocation {
            chapter: 3,
            block: 27,
            scroll: 0.0,
            source: Some(195),
        };
        assert_eq!(location.encode(), "v3:3:27:195");
        assert_eq!(ReaderLocation::decode(&location.encode(), 8), location);
        for value in ["v3:3:27:-1", "v3:3:27:NaN", "v3:3:27:1:2", "v3:8:27:1"] {
            assert_eq!(ReaderLocation::decode(value, 8), ReaderLocation::default());
        }
    }

    #[test]
    fn reader_location_accepts_legacy_chapters_and_rejects_invalid_values() {
        assert_eq!(
            ReaderLocation::decode("4", 8),
            ReaderLocation {
                chapter: 4,
                ..ReaderLocation::default()
            }
        );
        assert_eq!(ReaderLocation::decode("9", 8), ReaderLocation::default());
        assert_eq!(
            ReaderLocation::decode("v2:2:10:NaN", 8),
            ReaderLocation::default()
        );
        assert_eq!(
            ReaderLocation::decode("v2:20:10:-1", 8),
            ReaderLocation::default()
        );
    }
}

#[cfg(test)]
mod reader_pagination_tests {
    use super::*;

    #[test]
    fn chapter_page_count_is_not_a_page_turn_readiness_gate() {
        let mut pager = ReaderPagedState {
            spread_ready: true,
            needs_page_alignment: true,
            ..Default::default()
        };
        assert!(!pager.page_index.complete);
        assert!(pager.page_ready());
        pager.pending_source = Some((5, 20));
        assert!(!pager.page_ready());
        pager.pending_source = None;
        pager.requested_last_page = true;
        assert!(!pager.page_ready());
        pager.requested_last_page = false;
        pager.spread_ready = false;
        assert!(!pager.page_ready());
    }

    #[test]
    fn rapid_turns_coalesce_and_resume_once_the_page_and_animation_are_ready() {
        let mut pager = ReaderPagedState::default();
        for _ in 0..100 {
            pager.pending_turn = Some(true);
        }
        assert_eq!(pager.take_pending_turn(false), None);
        assert_eq!(pager.pending_turn, Some(true));
        pager.spread_ready = true;
        assert_eq!(pager.take_pending_turn(true), None);
        assert_eq!(pager.take_pending_turn(false), Some(true));
        assert_eq!(pager.take_pending_turn(false), None);
        assert!(!pager.page_index.complete);
    }

    #[test]
    fn reverse_a_quick_turn_before_the_chapter_index_is_ready() {
        use crate::reader_columns::PageAnchor;
        let mut pager = ReaderPagedState {
            spread_ready: true,
            anchor: PageAnchor { block: 50, y: 40.0 },
            pending_turn: Some(false),
            ..Default::default()
        };
        // An unvisited previous page must wait for a known boundary.
        assert_eq!(pager.take_pending_turn(false), None);
        pager.turn_history.push(PageAnchor { block: 49, y: 10.0 });
        assert_eq!(pager.take_pending_turn(false), Some(false));
    }

    fn reflow_metrics(
        stride: usize,
        pitch: f64,
    ) -> Vec<Option<crate::reader_columns::BlockMetrics>> {
        use crate::reader_columns::{BlockMetrics, LineBoundary};
        let lines = 50_000usize.div_ceil(stride);
        vec![Some(BlockMetrics {
            height: lines as f64 * pitch,
            boundaries: (0..=lines)
                .map(|row| LineBoundary {
                    y: row as f64 * pitch,
                    source: (row * stride).min(50_000),
                })
                .collect(),
            keep_together: false,
        })]
    }

    #[test]
    fn repeated_column_round_trips_keep_logical_source_and_canonical_pages() {
        use crate::reader_columns::{PageAnchor, PageIndex};
        for pitch in [20.0, 19.7] {
            let original_metrics = reflow_metrics(120, pitch);
            let mut original_index = PageIndex::default();
            original_index.advance(&original_metrics, 113.4);
            let original = original_index.starts[14];
            let source = original_metrics[0].as_ref().unwrap().source_at(original.y);
            let mut pager = ReaderPagedState {
                active: true,
                content_version: 1,
                anchor: original,
                metrics: original_metrics,
                page_index: original_index,
                ..Default::default()
            };
            let mut double_page = None;
            for _ in 0..40 {
                for stride in [65, 120] {
                    pager.begin_reflow(pager.anchor, 1);
                    assert_eq!(pager.pending_source, Some((0, source)));
                    pager.metrics = reflow_metrics(stride, pitch);
                    pager.page_index = PageIndex::default();
                    pager.page_index.advance(&pager.metrics, 113.4);
                    let (block, byte) = pager.pending_source.take().unwrap();
                    let projected = PageAnchor {
                        block,
                        y: pager.metrics[block].as_ref().unwrap().y_at(byte),
                    };
                    // This is the same line rounding + canonical page snap as draw_pages.
                    pager.anchor = pager.page_index.containing(projected).unwrap();
                    assert_eq!(
                        pager.source_anchor(block, -pager.anchor.y, 1),
                        Some((0, source))
                    );
                    let page = pager.page_index.page_number(pager.anchor).unwrap();
                    if stride == 120 {
                        assert_eq!(pager.anchor, original);
                        assert_eq!(page, 14);
                    } else {
                        assert_eq!(page, *double_page.get_or_insert(page));
                        // The projected page's first byte really is earlier. Recapturing
                        // it on the next switch is precisely the old cumulative bug.
                        assert!(
                            pager.metrics[0].as_ref().unwrap().source_at(pager.anchor.y) < source
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn reflow_progress_preserves_the_logical_block_and_byte_pair() {
        let mut pager = ReaderPagedState {
            active: true,
            content_version: 1,
            reflow_source: Some((3, 150)),
            metrics: vec![reflow_metrics(120, 20.0)[0].clone(); 4],
            ..Default::default()
        };
        // The new canonical page begins in block 1, but the original reading
        // point is still in block 3. Saving block 1 + byte 150 corrupts resume.
        assert_eq!(pager.source_location(1, -47.3, 1), Some((3, -20.0, 150)));
        pager.did_navigate();
        assert_eq!(pager.source_location(1, -47.3, 1), Some((1, -47.3, 240)));
        // A footer/progress refresh must not rebind the logical source byte
        // to the visual first block immediately after a correct snapshot.
        let progress = include_str!("../controllers/reader_session.rs")
            .rsplit_once("    pub(in crate::app) fn update_progress_label(&self, cx: &mut Cx)")
            .unwrap()
            .1;
        assert!(progress.contains("self.current_reader_progress_snapshot(cx)"));
        assert!(!progress.contains("CURRENT_READER_BLOCK.store"));
        assert!(!progress.contains("CURRENT_READER_SCROLL_BITS.store"));
    }

    #[test]
    fn pending_and_explicit_sources_survive_fast_reflow_before_measurement() {
        use crate::reader_columns::PageAnchor;
        let mut pager = ReaderPagedState {
            active: true,
            content_version: 1,
            reflow_source: Some((5, 30)),
            pending_source: Some((5, 30)),
            metrics: vec![None; 10],
            ..Default::default()
        };
        for _ in 0..20 {
            pager.begin_reflow(PageAnchor::default(), 1);
            assert_eq!(pager.pending_source, Some((5, 30)));
        }
        pager.requested_source = Some((7, 13));
        pager.begin_reflow(PageAnchor::default(), 1);
        assert_eq!(pager.reflow_source, Some((7, 13)));
        assert_eq!(pager.pending_source, Some((7, 13)));
    }

    #[test]
    fn real_navigation_and_changed_content_do_not_reuse_old_reflow_targets() {
        use crate::reader_columns::PageAnchor;
        let mut pager = ReaderPagedState {
            active: true,
            content_version: 1,
            reflow_source: Some((0, 150)),
            pending_source: Some((0, 150)),
            requested_source: Some((0, 150)),
            metrics: reflow_metrics(120, 20.0),
            ..Default::default()
        };
        pager.did_navigate();
        assert_eq!(pager.reflow_source, None);
        pager.begin_reflow(PageAnchor { block: 0, y: 400.0 }, 1);
        assert_eq!(pager.reflow_source, Some((0, 2400)));
        pager.begin_reflow(PageAnchor::default(), 2);
        assert_eq!(pager.reflow_source, None);
        assert_eq!(pager.pending_source, None);
        // An explicit bookmark/open target belongs to the new content, not
        // the obsolete layout, so it is allowed to override the invalidation.
        pager.requested_source = Some((8, 70));
        pager.begin_reflow(PageAnchor::default(), 2);
        assert_eq!(pager.reflow_source, Some((8, 70)));
    }

    #[test]
    fn previous_chapter_opens_on_its_last_page_boundary() {
        assert_eq!(reader_last_page_start(13, 4), 12);
        assert_eq!(reader_last_page_start(12, 4), 8);
        assert_eq!(reader_last_page_start(0, 4), 0);
    }

    #[test]
    fn two_column_footer_aligns_to_column_geometry_and_anchors_odd_last_page() {
        use crate::reader_book_pages::DisplaySummary;
        use crate::reader_columns::ColumnLayout;

        let two_col = ColumnLayout {
            count: 2,
            width: 480.0,
            height: 700.0,
            left: 112.0,
            top: 24.0,
            gap: 56.0,
        };
        let full_spread = reader_footer_column_spec(two_col, 2);
        assert_eq!(full_spread.padding_x, 112.0);
        assert_eq!(full_spread.spacing, 56.0);
        assert!(full_spread.show_second_column);
        assert!(full_spread.show_second_indicator);

        // Odd final page of a chapter in 2-column mode: keep the second slot
        // visible so column 1's page number stays anchored under column 1.
        let odd_last = reader_footer_column_spec(two_col, 1);
        assert_eq!(odd_last.padding_x, 112.0);
        assert_eq!(odd_last.spacing, 56.0);
        assert!(odd_last.show_second_column);
        assert!(!odd_last.show_second_indicator);

        let one_col = ColumnLayout {
            count: 1,
            width: 960.0,
            height: 700.0,
            left: 80.0,
            top: 24.0,
            gap: 0.0,
        };
        let single = reader_footer_column_spec(one_col, 1);
        assert_eq!(single.padding_x, 80.0);
        assert_eq!(single.spacing, 0.0);
        assert!(!single.show_second_column);
        assert!(!single.show_second_indicator);

        // Cold 2-col preview on the very last page of a book never duplicates
        // the final page number into the right column.
        let end_summary = DisplaySummary {
            current: 100,
            total: Some(100),
            pages_left_in_chapter: Some(0),
            current_exact: false,
            total_exact: false,
            chapter_exact: false,
        };
        assert_eq!(
            effective_footer_visible_pages(two_col, 2, Some(end_summary)),
            1
        );
    }

    #[test]
    fn alternate_column_layout_switches_on_wide_viewports_and_skips_narrow_phones() {
        use readwise_core::settings::ReaderTextWidth;

        let wide = dvec2(1280.0, 800.0);
        let width_preset = ReaderTextWidth::default();
        let one =
            resolve_reader_column_layout(wide, ReaderColumns::One, 1, 16.0, width_preset, 0.35);
        assert_eq!(one.count, 1);
        let alt_two = alternate_reader_column_layout(wide, one, 16.0, width_preset, 0.35)
            .expect("wide viewport supports 2-column alternate");
        assert_eq!(alt_two.count, 2);
        let alt_one = alternate_reader_column_layout(wide, alt_two, 16.0, width_preset, 0.35)
            .expect("2-column layout alternates back to 1-column");
        assert_eq!(alt_one.count, 1);

        let phone = dvec2(390.0, 844.0);
        let mobile_one =
            resolve_reader_column_layout(phone, ReaderColumns::One, 1, 16.0, width_preset, 0.35);
        assert_eq!(mobile_one.count, 1);
        assert!(
            alternate_reader_column_layout(phone, mobile_one, 16.0, width_preset, 0.35).is_none()
        );
    }

    #[test]
    fn column_and_typography_switches_skip_chapter_rebuild_while_gloss_and_level_rebuild() {
        let base = ReaderSettings::default();
        let layout_only: [fn(&mut ReaderSettings); 12] = [
            |s| s.columns = ReaderColumns::Two,
            |s| s.turn_mode = ReaderTurnMode::Slide,
            |s| s.font = ReaderFont::Athelas,
            |s| s.font_size = Some(18.0),
            |s| s.bold_text = true,
            |s| s.spacing = ReaderSpacing::Relaxed,
            |s| s.character_spacing = 0.1,
            |s| s.word_spacing = 0.1,
            |s| s.margin = 0.5,
            |s| s.justify_text = true,
            |s| s.text_width = readwise_core::settings::ReaderTextWidth::Narrow,
            |s| s.indent_paragraphs = true,
        ];
        for change in layout_only {
            let mut next = base.clone();
            change(&mut next);
            assert!(reader_settings_change_requires_layout(&base, &next));
            assert!(
                !reader_settings_change_requires_chapter_rebuild(&base, &next),
                "layout-only change must not rebuild chapter chunks: {next:?}"
            );
        }
        let mut gloss_change = base.clone();
        gloss_change.gloss_enabled = !base.gloss_enabled;
        assert!(reader_settings_change_requires_chapter_rebuild(
            &base,
            &gloss_change
        ));
        let mut level_change = base.clone();
        level_change.english_level = EnglishLevel::C1;
        assert!(reader_settings_change_requires_chapter_rebuild(
            &base,
            &level_change
        ));
    }

    #[test]
    fn live_column_switch_previews_footer_synchronously_and_uses_isolated_measurement() {
        let appearance = include_str!("../controllers/reader_appearance.rs");
        let set_cols = appearance
            .split("    pub(in crate::app) fn set_reader_columns(")
            .nth(1)
            .unwrap()
            .split("    pub(in crate::app) fn sync_reader_turn_controls(")
            .next()
            .unwrap();
        assert!(set_cols.contains("self.preview_reader_layout_change(cx)"));
        assert!(!set_cols.contains("refresh_current_chapter"));

        let apply_inner = appearance
            .split("    fn apply_reader_settings_inner(")
            .nth(1)
            .unwrap()
            .split("    pub(in crate::app) fn persist_reader_settings(")
            .next()
            .unwrap();
        assert!(apply_inner.contains("reader_settings_change_requires_chapter_rebuild"));
        assert!(apply_inner.contains("self.preview_reader_layout_change(cx)"));

        let draw = include_str!("../widgets/chapter_list/draw.rs");
        assert!(draw.contains("configure_with_area("));
        assert!(draw.contains("measure_isolated_paragraph("));
        assert!(draw.contains("next_prewarm_work("));
        assert!(draw.contains("pub fn sync_layout_preview("));
    }
}
