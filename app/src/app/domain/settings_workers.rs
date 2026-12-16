//! Reader settings persistence, layout-vs-paint change classification, and swatch row specs.

use crate::app::*;

#[derive(Debug)]
pub(in crate::app) enum ReaderSettingsAction {
    Saved,
    Error(String),
}

/// The segmented settings editor owns input; draw/measure/reload events still
/// reach the chapter underneath it without changing the reading viewport.
pub(in crate::app) fn reader_colour_panel_blocks_event(panel_open: bool, event: &Event) -> bool {
    panel_open
        && matches!(
            event,
            Event::MouseDown(_)
                | Event::MouseMove(_)
                | Event::MouseUp(_)
                | Event::Scroll(_)
                | Event::TouchUpdate(_)
                | Event::LongPress(_)
                | Event::KeyDown(_)
                | Event::KeyUp(_)
        )
}

/// Only settings that alter chapter HTML/gloss chunks require rebuilding `PARAGRAPHS`.
/// Pure typography, column, and margin changes reflow the existing paragraphs in-place
/// without bumping `READER_CONTENT_VERSION` or dropping `reflow_source`.
pub(in crate::app) fn reader_settings_change_requires_chapter_rebuild(
    current: &ReaderSettings,
    next: &ReaderSettings,
) -> bool {
    current.english_level != next.english_level || current.gloss_enabled != next.gloss_enabled
}

/// Page geometry is independent of scene/annotation paints and UI preferences.
pub(in crate::app) fn reader_settings_change_requires_layout(
    current: &ReaderSettings,
    next: &ReaderSettings,
) -> bool {
    current.english_level != next.english_level
        || current.font != next.font
        || current.font_size != next.font_size
        || current.bold_text != next.bold_text
        || current.spacing != next.spacing
        || current.character_spacing != next.character_spacing
        || current.word_spacing != next.word_spacing
        || current.margin != next.margin
        || current.justify_text != next.justify_text
        || current.text_width != next.text_width
        || current.indent_paragraphs != next.indent_paragraphs
        || current.columns != next.columns
        || current.turn_mode != next.turn_mode
        || current.gloss_enabled != next.gloss_enabled
        || current.gloss_font_size != next.gloss_font_size
}

/// Selection/highlighter paint has no effect on page geometry or existing marks.
pub(in crate::app) fn reader_customise_change_is_paint_only(
    current: &ReaderSettings,
    draft: &ReaderSettings,
) -> bool {
    let mut expected = current.clone();
    expected.highlight_color_slot = draft.highlight_color_slot;
    expected.selection_color_slot = draft.selection_color_slot;
    expected != *current && expected == *draft
}

#[cfg(test)]
#[allow(dead_code)]
pub(in crate::app) fn settings_swatch_rows(
    settings: &ReaderSettings,
) -> [([LiveId; 4], LiveId, ColorKind, usize); 6] {
    [
        (
            [id!(gc0), id!(gc1), id!(gc2), id!(gc3)],
            id!(gloss_color_name),
            ColorKind::Gloss,
            settings.gloss_color_slot,
        ),
        (
            [id!(gb0), id!(gb1), id!(gb2), id!(gb3)],
            id!(gloss_bg_name),
            ColorKind::Background,
            settings.gloss_background_slot,
        ),
        (
            [id!(wc0), id!(wc1), id!(wc2), id!(wc3)],
            id!(word_color_name),
            ColorKind::Word,
            settings.word_color_slot,
        ),
        (
            [id!(wb0), id!(wb1), id!(wb2), id!(wb3)],
            id!(word_bg_name),
            ColorKind::Background,
            settings.word_background_slot,
        ),
        (
            [id!(sc0), id!(sc1), id!(sc2), id!(sc3)],
            id!(selection_color_name),
            ColorKind::Selection,
            settings.selection_color_slot,
        ),
        (
            [id!(hc0), id!(hc1), id!(hc2), id!(hc3)],
            id!(highlight_color_name),
            ColorKind::Highlight,
            settings.highlight_color_slot,
        ),
    ]
}

pub(in crate::app) fn current_reader_settings() -> ReaderSettings {
    use crate::ruby_word::*;

    ReaderSettings {
        language: *APP_LANGUAGE.read().unwrap(),
        english_level: *ENGLISH_LEVEL.read().unwrap(),
        library_view_mode: *LIBRARY_VIEW_MODE.read().unwrap(),
        theme: *READER_THEME.read().unwrap(),
        background: *READER_BACKGROUND.read().unwrap(),
        columns: *READER_COLUMNS.read().unwrap(),
        turn_mode: *READER_TURN_MODE.read().unwrap(),
        font: *READER_FONT.read().unwrap(),
        bold_text: *READER_BOLD_TEXT.read().unwrap(),
        spacing: *READER_SPACING.read().unwrap(),
        character_spacing: *READER_CHARACTER_SPACING.read().unwrap(),
        word_spacing: *READER_WORD_SPACING.read().unwrap(),
        margin: *READER_MARGIN.read().unwrap(),
        justify_text: *READER_JUSTIFY_TEXT.read().unwrap(),
        text_width: *READER_TEXT_WIDTH.read().unwrap(),
        indent_paragraphs: *READER_INDENT_PARAGRAPHS.read().unwrap(),
        font_size: *READER_FONT_SIZE.read().unwrap(),
        gloss_enabled: *GLOSS_ENABLED.read().unwrap(),
        gloss_font_size: *GLOSS_FONT_SIZE.read().unwrap(),
        gloss_color_slot: GLOSS_PRESETS
            .iter()
            .position(|(_, color)| *color == *GLOSS_COLOR.read().unwrap())
            .unwrap_or(0),
        gloss_background_slot: BG_PRESETS
            .iter()
            .position(|(_, color)| *color == *GLOSS_BG.read().unwrap())
            .unwrap_or(0),
        word_color_slot: WORD_COLOR_PRESETS
            .iter()
            .position(|(_, color)| *color == *WORD_COLOR.read().unwrap())
            .unwrap_or(0),
        word_background_slot: BG_PRESETS
            .iter()
            .position(|(_, color)| *color == *WORD_BG.read().unwrap())
            .unwrap_or(0),
        selection_color_slot: *SELECTION_SLOT.read().unwrap(),
        highlight_color_slot: *crate::mark_span::HL_SLOT.read().unwrap(),
    }
}

pub(in crate::app) fn spawn_save_reader_settings(settings: ReaderSettings) {
    let version = READER_SETTINGS_SAVE_VERSION.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        let Ok(_guard) = READER_SETTINGS_SAVE_LOCK.lock() else {
            Cx::post_action(ReaderSettingsAction::Error(
                "阅读设置保存队列已损坏".to_string(),
            ));
            return;
        };
        if version != READER_SETTINGS_SAVE_VERSION.load(Ordering::Relaxed) {
            return;
        }
        let Some(db) = DB.get() else { return };
        match db.save_reader_settings(&settings) {
            Ok(()) if version == READER_SETTINGS_SAVE_VERSION.load(Ordering::Relaxed) => {
                Cx::post_action(ReaderSettingsAction::Saved);
            }
            Ok(()) => {}
            Err(error) => Cx::post_action(ReaderSettingsAction::Error(error)),
        }
    });
}

#[cfg(test)]
mod customise_highlight_tests {
    use super::*;

    #[test]
    fn appearance_scrolling_cannot_reach_the_chapter_but_reload_still_can() {
        use makepad_widgets::makepad_platform::event::{
            ScrollEvent, ScrollPhase, TouchUpdateEvent,
        };
        let scroll = Event::Scroll(ScrollEvent {
            window_id: WindowId(0, 0),
            scroll: dvec2(0.0, 120.0),
            abs: dvec2(600.0, 200.0),
            modifiers: Default::default(),
            handled_x: Default::default(),
            handled_y: Default::default(),
            is_mouse: true,
            time: 1.0,
            phase: ScrollPhase::None,
        });
        let touch = Event::TouchUpdate(TouchUpdateEvent {
            window_id: WindowId(0, 0),
            time: 1.0,
            modifiers: Default::default(),
            touches: vec![],
        });
        for open in [false, true] {
            for event in [&scroll, &touch] {
                assert_eq!(reader_colour_panel_blocks_event(open, event), open);
            }
            for event in [&Event::LiveEdit, &Event::ScriptReapply] {
                assert!(!reader_colour_panel_blocks_event(open, event));
            }
        }
    }

    #[test]
    fn scene_and_annotation_paints_never_invalidate_page_geometry() {
        let current = ReaderSettings::default();
        assert!(!reader_settings_change_requires_layout(&current, &current));
        for background in [
            ReaderBackground::Original,
            ReaderBackground::Paper,
            ReaderBackground::Sepia,
            ReaderBackground::Sage,
            ReaderBackground::Blush,
            ReaderBackground::Stone,
            ReaderBackground::Night,
            ReaderBackground::Quiet,
            ReaderBackground::Snow,
            ReaderBackground::FollowTheme,
        ] {
            let mut next = current.clone();
            next.background = background;
            next.theme = ReaderTheme::Dark;
            next.gloss_color_slot = 3;
            next.gloss_background_slot = 3;
            next.word_color_slot = 3;
            next.word_background_slot = 3;
            next.selection_color_slot = 6;
            next.highlight_color_slot = 7;
            next.language = AppLanguage::English;
            next.library_view_mode = LibraryViewMode::Grid;
            assert!(!reader_settings_change_requires_layout(&current, &next));
        }
    }

    #[test]
    fn english_level_dropdown_labels_keep_all_seven_levels_in_storage_order() {
        let chinese = english_level_labels(AppLanguage::Chinese);
        assert_eq!(
            chinese,
            [
                "A1-入门",
                "A2-初级",
                "B1-中级",
                "B2-中高级",
                "C1-高级",
                "C2-精通",
                "C3-自定义"
            ]
        );
        for language in [AppLanguage::Chinese, AppLanguage::English] {
            let labels = english_level_labels(language);
            assert_eq!(labels.len(), EnglishLevel::ALL.len());
            for (label, level) in labels.iter().zip(EnglishLevel::ALL) {
                assert!(label.starts_with(level.as_str()));
            }
            assert!(!crate::i18n::text(language, "english_level").contains("CEFR"));
        }
    }

    #[test]
    fn english_level_dropdown_menu_fits_narrow_safe_viewports() {
        assert_eq!(
            english_level_menu_width(dvec2(320.0, 568.0), SafeAreaInsets::default()),
            180.0
        );
        let safe = SafeAreaInsets {
            left: 44.0,
            right: 44.0,
            top: 0.0,
            bottom: 20.0,
        };
        assert_eq!(english_level_menu_width(dvec2(844.0, 390.0), safe), 180.0);
        assert_eq!(english_level_menu_width(dvec2(300.0, 568.0), safe), 164.0);
    }

    #[test]
    fn english_level_changes_invalidate_layout_only_when_level_changes() {
        let current = ReaderSettings::default();
        for level in EnglishLevel::ALL {
            let mut next = current.clone();
            next.english_level = level;
            assert_eq!(
                reader_settings_change_requires_layout(&current, &next),
                level != current.english_level
            );
        }
    }

    #[test]
    fn every_real_typography_change_still_invalidates_layout() {
        let current = ReaderSettings::default();
        let changes: [fn(&mut ReaderSettings); 14] = [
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
            |s| s.columns = ReaderColumns::Two,
            |s| s.turn_mode = ReaderTurnMode::Slide,
            |s| s.gloss_enabled = false,
            |s| s.gloss_font_size = 10.0,
        ];
        for change in changes {
            let mut next = current.clone();
            change(&mut next);
            assert!(
                reader_settings_change_requires_layout(&current, &next),
                "{next:?}"
            );
        }
    }

    #[test]
    fn theme_click_repaints_without_requesting_whole_app_script_reload() {
        let source = include_str!("../controllers/reader_appearance.rs");
        let method = source
            .split("\n    pub(in crate::app) fn apply_runtime_theme(")
            .nth(1)
            .unwrap()
            .split("    pub(in crate::app) fn set_font_size(")
            .next()
            .unwrap();
        assert!(!method.contains("request_script_reapply"));
        assert!(method.contains("cx.redraw_all()"));
        assert!(method.contains("self.redraw_reader_annotations(cx)"));
    }

    #[test]
    fn both_theme_action_routes_leave_typography_unchanged() {
        let actions_src = include_str!("../controllers/actions.rs");
        let customise_src = include_str!("../controllers/reader_customise.rs");
        let shortcut = actions_src
            .split("\n            if let Some(slot) = choice {")
            .nth(1)
            .unwrap()
            .split("return;")
            .next()
            .unwrap();
        let normal_route = customise_src
            .split(
                "\n        for (idx, (id, _)) in crate::reader_settings_panel::theme_modes()",
            )
            .nth(1)
            .unwrap()
            .split("for tab in crate::reader_settings_panel::ReaderSettingsTab::ALL {")
            .next()
            .unwrap();
        for route in [shortcut, normal_route] {
            assert!(route.contains("self.apply_color_theme(cx, chosen, true);"));
            assert!(!route.contains("draft.bold_text"));
            assert!(!route.contains("draft.font"));
            assert!(!route.contains("draft.spacing"));
        }
    }

    #[test]
    fn tab_selection_is_local_and_does_not_reproject_or_invalidate_reading() {
        let source = include_str!("../controllers/reader_customise.rs");
        let route = source
            .split("\n    pub(in crate::app) fn select_reader_settings_tab(")
            .nth(1)
            .unwrap()
            .split("\n    pub(in crate::app) fn close_reader_customise_dropdowns(")
            .next()
            .unwrap();
        for forbidden in [
            "reader_controls()",
            "sync_reader_customise_controls(cx)",
            "configure_reader_customise_layout(cx)",
            "apply_reader_settings(cx",
            "persist_reader_settings(cx)",
            "load_reader_font(cx",
            "pending_customise_preview_after_draw",
        ] {
            assert!(
                !route.contains(forbidden),
                "tab selection must not call {forbidden}"
            );
        }
        assert!(route.contains("section_visible("));
        assert!(route.contains("sync_reader_customise_anchor(cx)"));
        assert!(route.contains("ids!(draw_bg.border_size)"));
        assert!(!route.contains("reader_settings_motion"));
        assert!(!include_str!("../ui/modals.rs").contains("reader_settings_content :="));
    }

    #[test]
    fn selection_swatch_applies_the_captured_range_not_just_the_default_colour() {
        let source = include_str!("../controllers/reader_selection.rs");
        let route = source
            .rsplit_once("        for (id, slot) in [\n            (id!(sel_yellow), 4)")
            .unwrap()
            .1;
        let route = route.split("ids!(hl_btn)").next().unwrap();
        assert!(
            route.contains("spawn_apply_highlight(book_id, self.reader.chapter_idx, range, slot)")
        );
        assert!(route.contains("!self.overlays.selection_highlight_pending"));
        assert!(route.contains("let range = *SEL_RANGE.read().unwrap()"));
        for forbidden in [
            "refresh_current_chapter",
            "invalidate_layout",
            "set_chapter(",
            "request_script_reapply",
        ] {
            assert!(
                !route.contains(forbidden),
                "swatch must be paint-only, not {forbidden}"
            );
        }
    }

    #[test]
    fn choosing_a_marker_needs_no_chapter_or_layout_rebuild() {
        let current = ReaderSettings::default();
        for slot in crate::mark_span::MARKER_SLOTS {
            let mut draft = current.clone();
            draft.highlight_color_slot = slot;
            assert_eq!(
                reader_customise_change_is_paint_only(&current, &draft),
                slot != current.highlight_color_slot
            );
        }
    }

    #[test]
    fn pen_and_marker_drafts_use_paint_only_apply_without_repagination() {
        let current = ReaderSettings::default();
        for selection in crate::settings_swatch::PEN_SLOTS {
            let mut draft = current.clone();
            draft.selection_color_slot = selection;
            assert!(reader_customise_change_is_paint_only(&current, &draft));
            draft.highlight_color_slot = 7;
            assert!(reader_customise_change_is_paint_only(&current, &draft));
            assert_eq!(current.selection_color_slot, 0);
        }
        assert!(!reader_customise_change_is_paint_only(&current, &current));
    }

    #[test]
    fn mixed_layout_changes_still_use_the_full_settings_apply_path() {
        let current = ReaderSettings::default();
        let mut draft = current.clone();
        draft.highlight_color_slot = 7;
        draft.font_size = Some(18.0);
        assert!(!reader_customise_change_is_paint_only(&current, &draft));
        draft.font_size = current.font_size;
        draft.gloss_enabled = !current.gloss_enabled;
        assert!(!reader_customise_change_is_paint_only(&current, &draft));
    }
}
