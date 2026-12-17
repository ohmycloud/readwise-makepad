//! Full-app reader background & scene palette projection (`ReaderControls::apply_reader_background`).

use crate::app::*;

impl ReaderControls<'_> {
    pub(in crate::app) fn apply_reader_background(
        &self,
        cx: &mut Cx,
        background: ReaderBackground,
    ) {
        let palette = if let Some(theme) = ACTIVE_THEME.read().unwrap().as_ref() {
            scene_palette_for_theme(theme)
        } else {
            reader_scene_palette(background, *READER_THEME.read().unwrap())
        };
        let is_dark = if let Some(theme) = ACTIVE_THEME.read().unwrap().as_ref() {
            theme.dark
        } else {
            background == ReaderBackground::Night
                || (background == ReaderBackground::FollowTheme
                    && *READER_THEME.read().unwrap() == ReaderTheme::Dark)
        };
        let reader = self.ui.widget(cx, ids!(chapter_list));
        let list = reader
            .borrow::<ChapterList>()
            .map(|reader| reader.view.widget(cx, ids!(list)));
        if let Some(list) = list {
            apply_widget_paint(
                cx,
                list,
                &[
                    (ids!(scroll_bar.draw_bg.color), palette.muted),
                    (ids!(scroll_bar.draw_bg.color_hover), palette.text),
                    (ids!(scroll_bar.draw_bg.color_drag), palette.text),
                ],
                &[],
            );
        }
        apply_library_control_palette(cx, self.ui.widget(cx, ids!(library_tag_filter)), palette);
        for id in [
            id!(library_view_segment),
            id!(vocab_filters),
            id!(language_options),
            id!(theme_options),
            id!(themes_filter_tabs),
            id!(reader_turn_mode_options),
            id!(reader_columns_options),
            id!(line_spacing_options),
        ] {
            apply_segmented_container_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        for id in [id!(library_view_list), id!(library_view_grid)] {
            apply_radio_tab_palette(cx, self.ui.widget(cx, &[id]), palette);
        }

        for id in [
            id!(main_column),
            id!(vocab_review_stage),
            id!(page_reader),
            id!(reader_body),
            id!(reader_surface),
            id!(page_chat),
            id!(page_skills),
            id!(page_vocab),
            id!(page_statistics),
            id!(page_profile),
            id!(page_notes),
            id!(page_reading_home),
            id!(page_themes),
            id!(page_settings),
        ] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.surface,
                palette.surface,
            );
        }
        // These pages are built from reusable Makepad widgets whose initial
        // draw colors are resolved before the saved reading background is
        // loaded. Re-apply their surfaces here so no stale white/gray panels
        // remain after navigation or a background change.
        for id in [
            id!(vocab_review_panel),
            id!(vocab_review_answer_box),
            id!(profile_tools),
            id!(reading_continue_card),
            id!(skills_left),
            id!(skill_editor),
        ] {
            apply_reader_card_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(vocab_review_context_box)),
            palette.surface,
            palette.border,
        );
        for id in [id!(vocab_review_scroll), id!(vocab_review_gloss_scroll)] {
            crate::reader_paint::apply_scroll_view_bar_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.border,
                palette.muted,
                palette.text,
            );
        }
        for id in [
            id!(stat_today_card),
            id!(stat_total_card),
            id!(stat_days_card),
            id!(stat_books_card),
            id!(reading_chart_card),
            id!(vocab_chart_card),
            id!(settings_reading_card),
            id!(settings_annotations_card),
            id!(settings_ai_card),
        ] {
            apply_quiet_section_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        let chart_vocab = if is_dark {
            Vec4f::from_u32(0x88b4_d6ff)
        } else {
            Vec4f::from_u32(0x3f7a_68ff)
        };
        if let Some(mut chart) = self
            .ui
            .widget(cx, ids!(reading_chart))
            .borrow_mut::<StatsBars>()
        {
            chart.draw_bg.color = palette.surface;
            chart.draw_grid.color = vec4(palette.border.x, palette.border.y, palette.border.z, 0.55);
            chart.draw_bar.color = palette.accent;
            chart.draw_bg.redraw(cx);
        }
        if let Some(mut chart) = self
            .ui
            .widget(cx, ids!(vocab_chart))
            .borrow_mut::<StatsBars>()
        {
            chart.draw_bg.color = palette.surface;
            chart.draw_grid.color = vec4(palette.border.x, palette.border.y, palette.border.z, 0.55);
            chart.draw_bar.color = chart_vocab;
            chart.draw_bg.redraw(cx);
        }
        let page_button_palette = ReaderScenePalette {
            field: palette.card,
            ..palette
        };
        for id in [
            id!(vocab_accent_toggle),
            id!(vocab_review_accent_toggle),
            id!(vocab_review_auto_speak),
            id!(vocab_review_close),
            id!(vocab_review_speak),
            id!(vocab_review_open_book),
            id!(vocab_review_speak_sentence),
            id!(vocab_review_again),
            id!(vocab_review_hard),
            id!(vocab_review_easy),
            id!(vocab_review_done_back),
            id!(skill_new),
            id!(skill_active_edit),
            id!(skill_cancel),
            id!(chat_cancel),
            id!(chat_clear),
            id!(settings_open_themes),
            id!(theme_hex_apply),
            id!(theme_clear_color_btn),
            id!(theme_live_preview_btn),
            id!(theme_reset_btn),
            id!(theme_delete_btn),
        ] {
            apply_reader_button_palette(cx, self.ui.widget(cx, &[id]), page_button_palette);
        }
        for id in [
            id!(vocab_review_speak),
            id!(vocab_review_speak_sentence),
        ] {
            apply_reader_icon_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
        for id in [
            id!(import_epub_btn),
            id!(reading_continue),
            id!(vocab_start_review),
            id!(vocab_review_reveal),
            id!(vocab_review_good),
            id!(vocab_review_next_group),
            id!(skill_save),
            id!(chat_send),
            id!(ai_save),
            id!(local_ai_start),
            id!(library_tag_save),
            id!(library_rename_save),
            id!(theme_save_btn),
        ] {
            apply_primary_button_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        apply_destructive_button_palette(cx, self.ui.widget(cx, ids!(library_delete_confirm)));
        for id in [
            id!(vocab_filter_all),
            id!(vocab_filter_due),
            id!(vocab_filter_learning),
            id!(vocab_filter_mastered),
            id!(language_chinese),
            id!(language_english),
            id!(theme_dark),
            id!(theme_light),
            id!(theme_filter_all),
            id!(theme_filter_builtin),
            id!(theme_filter_fav),
            id!(theme_filter_custom),
            id!(theme_target_surface),
            id!(theme_target_text),
            id!(theme_target_accent),
            id!(theme_target_gloss),
            id!(theme_target_gloss_bg),
            id!(theme_target_word_color),
            id!(theme_target_hl),
            id!(theme_target_sel),
            id!(reader_columns_one),
            id!(reader_columns_two),
            id!(reader_columns_auto),
            id!(reader_turn_curl),
            id!(reader_turn_slide),
            id!(reader_turn_scroll),
            id!(reader_spacing_default),
            id!(reader_spacing_comfortable),
            id!(reader_spacing_relaxed),
        ] {
            apply_radio_tab_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        for id in [
            id!(font_size_slider),
            id!(gloss_size_slider),
            id!(theme_rgb_r),
            id!(theme_rgb_g),
            id!(theme_rgb_b),
            id!(reader_customise_size_slider),
            id!(reader_customise_gloss_size_slider),
        ] {
            apply_slider_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        // Keep dropdowns and checkboxes aligned with the active reading scene.
        for id in [
            id!(reader_font_choice),
            id!(english_level_choice),
            id!(gloss_enable),
            id!(local_ai_auto_start),
        ] {
            apply_library_control_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        apply_reader_dropdown_popup_palette(
            cx,
            self.ui.widget(cx, ids!(english_level_choice)),
            palette,
            english_level_menu_width(
                cx.display_context.screen_size,
                cx.display_context.safe_area_insets,
            ),
            24.0,
            Inset {
                left: 15.0,
                right: 3.0,
                top: 3.0,
                bottom: 3.0,
            },
        );
        apply_reader_dropdown_popup_palette(
            cx,
            self.ui.widget(cx, ids!(reader_font_choice)),
            palette,
            190.0,
            24.0,
            Inset {
                left: 15.0,
                right: 3.0,
                top: 3.0,
                bottom: 3.0,
            },
        );
        for id in [
            id!(profile_title),
            id!(reading_home_title),
            id!(reading_continue_title),
            id!(profile_detail_title),
            id!(all_notes_status),
            id!(themes_title),
            id!(theme_target_label),
            id!(theme_hex_label),
            id!(theme_name_label),
            id!(theme_rgb_r_label),
            id!(theme_rgb_g_label),
            id!(theme_rgb_b_label),
            id!(theme_rgb_r_val),
            id!(theme_rgb_g_val),
            id!(theme_rgb_b_val),
            id!(settings_active_theme_name),
            id!(vocab_review_word),
            id!(vocab_review_context),
            id!(vocab_review_gloss),
            id!(vocab_review_done_title),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.text);
        }
        for id in [
            id!(profile_hint),
            id!(reading_home_hint),
            id!(reading_continue_hint),
            id!(profile_status),
            id!(theme_editor_status),
            id!(vocab_review_progress),
            id!(vocab_review_progress_m),
            id!(vocab_review_phonetic),
            id!(vocab_review_book_source),
            id!(vocab_review_done_summary),
            id!(vocab_review_shortcut_hint),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
        for id in [
            id!(profile_notes),
            id!(profile_reading),
            id!(profile_completed),
            id!(profile_duration),
        ] {
            let metric = self.ui.widget(cx, &[id]);
            apply_reader_button_palette(cx, metric.widget(cx, ids!(metric_button)), palette);
            apply_reader_icon_palette(cx, metric.widget(cx, ids!(metric_icon)), palette.accent);
            apply_reader_label_palette(cx, metric.widget(cx, ids!(metric_title)), palette.text);
            apply_reader_label_palette(
                cx,
                metric.widget(cx, ids!(metric_description)),
                palette.muted,
            );
        }
        for id in [
            id!(profile_chat),
            id!(profile_skills),
            id!(profile_themes),
            id!(profile_settings),
            id!(reading_browse),
            id!(profile_back),
        ] {
            let widget = self.ui.widget(cx, &[id]);
            apply_reader_button_palette(cx, widget.clone(), palette);
            apply_reader_icon_palette(cx, widget, palette.accent);
        }

        for id in [
            id!(profile_chat),
            id!(profile_skills),
            id!(profile_themes),
            id!(profile_settings),
            id!(reading_browse),
            id!(profile_back),
        ] {
            let widget = self.ui.widget(cx, &[id]);
            apply_flat_entry_background(cx, widget, palette);
        }

        for id in [
            id!(statistics_refresh),
            id!(reload_button),
            id!(local_ai_save),
            id!(local_ai_stop),
        ] {
            apply_reader_toolbar_button_palette(cx, self.ui.widget(cx, &[id]), palette, false);
        }
        let quiet_input_palette = ReaderScenePalette {
            border: vec4(palette.border.x, palette.border.y, palette.border.z, 0.55),
            ..palette
        };
        let card_input_palette = ReaderScenePalette {
            field: palette.surface,
            border: vec4(palette.border.x, palette.border.y, palette.border.z, 0.55),
            ..palette
        };
        for id in [
            id!(vocab_search),
            id!(chat_input),
            id!(ai_endpoint),
            id!(ai_model),
            id!(ai_api_key),
            id!(local_ai_binary),
            id!(local_ai_model_path),
            id!(local_ai_port),
            id!(local_ai_context),
            id!(local_ai_threads),
            id!(local_ai_gpu_layers),
            id!(theme_hex_input),
            id!(theme_name_input),
        ] {
            apply_reader_input_palette(cx, self.ui.widget(cx, &[id]), quiet_input_palette);
        }
        for id in [id!(skill_name_input), id!(skill_content_input)] {
            apply_reader_input_palette(cx, self.ui.widget(cx, &[id]), card_input_palette);
        }
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(header)),
            palette.surface,
            palette.border,
        );
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(reader_ai_panel)),
            palette.surface,
            palette.border,
        );
        for id in [
            id!(note_composer),
            id!(word_card),
            id!(indicator_bg),
            id!(reader_customise_card),
        ] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.surface,
                palette.border,
            );
        }
        for id in [
            id!(tag_modal_card),
            id!(library_delete_card),
            id!(library_rename_card),
            id!(library_import_card),
        ] {
            apply_reader_card_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        // Reader popovers use the same fill as the current reading page;
        // their border and shadow still separate them from the text below.
        for id in [
            id!(toc_panel),
            id!(reader_bookmarks_panel),
            id!(note_panel),
            id!(reader_search_panel),
            id!(toc_arrow),
            id!(reader_bookmarks_arrow),
            id!(note_arrow),
            id!(reader_search_arrow),
        ] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.surface,
                palette.border,
            );
        }
        for id in [id!(library_action_menu)] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.field,
                palette.border,
            );
        }
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(image_viewer_card)),
            palette.surface,
            palette.border,
        );

        for id in [
            id!(title),
            id!(mobile_reader_title),
            id!(titlebar_reader_title),
            id!(status),
            id!(toc_title),
            id!(note_panel_title),
            id!(reader_highlights_title),
            id!(note_empty_title),
            id!(reader_ai_title),
            id!(reader_bookmarks_title),
            id!(reader_search_title),
            id!(card_word),
            id!(library_rename_title),
            id!(library_import_title),
            id!(reader_turn_mode_label),
            id!(reader_customise_gloss_title),
            id!(reader_customise_size_value),
            id!(reader_customise_gloss_size_value),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.text);
        }
        for id in [
            id!(chapter_pos),
            id!(page_text),
            id!(reader_pages_left),
            id!(reader_open_message),
            id!(toc_loading),
            id!(note_hint),
            id!(note_empty_hint),
            id!(reader_chat_status),
            id!(reader_bookmarks_hint),
            id!(reader_search_hint),
            id!(card_hint),
            id!(library_rename_status),
            id!(library_import_instructions),
            id!(library_import_status),
            id!(reader_customise_columns_title),
            id!(reader_customise_font_label),
            id!(reader_customise_size_label),
            id!(reader_customise_gloss_size_label),
            id!(reader_customise_gloss_color_label),
            id!(reader_customise_gloss_bg_label),
            id!(reader_customise_word_color_label),
            id!(reader_customise_word_bg_label),
            id!(reader_customise_line_label),
            id!(reader_customise_margin_label),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
        for row_id in super::reader_word_card::word_card_gloss_row_ids() {
            let row = self.ui.widget(cx, &[row_id]);
            apply_reader_label_palette(cx, row.widget(cx, ids!(num)), palette.text);
            apply_reader_label_palette(cx, row.widget(cx, ids!(meaning)), palette.text);
        }
        for id in [
            id!(card_phonetic),
            id!(card_context),
            id!(card_context_title),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(card_divider)),
            palette.border,
            palette.border,
        );
        crate::reader_paint::apply_scroll_view_bar_palette(
            cx,
            self.ui.widget(cx, ids!(card_body)),
            palette.border,
            palette.muted,
            palette.text,
        );
        for id in [id!(word_card_arrow), id!(word_card_arrow_bottom)] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.surface,
                palette.border,
            );
        }
        for id in [
            id!(card_speak_btn),
            id!(card_accent_btn),
            id!(card_speak_context_btn),
            id!(close_card_btn),
        ] {
            apply_flat_entry_background(cx, self.ui.widget(cx, &[id]), palette);
            apply_reader_icon_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
        for id in [id!(card_accent_btn), id!(card_speak_context_btn)] {
            apply_reader_button_palette(cx, self.ui.widget(cx, &[id]), page_button_palette);
        }
        for id in [
            id!(add_vocab_btn),
            id!(card_dictionary_btn),
            id!(card_copy_btn),
            id!(card_copied_btn),
        ] {
            apply_reader_icon_palette(cx, self.ui.widget(cx, &[id]), palette.text);
        }
        for id in [id!(note_quote_title)] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.accent);
        }

        for id in [
            id!(toc_btn),
            id!(toc_close_btn),
            id!(notes_btn),
            id!(reader_ai_btn),
            id!(note_close_btn),
            id!(note_cancel_btn),
            id!(note_save_btn),
            id!(reader_ai_close),
            id!(reader_chat_send),
            id!(reader_chat_cancel),
            id!(reader_chat_clear),
            id!(add_vocab_btn),
            id!(know_btn),
            id!(card_dictionary_btn),
            id!(card_copy_btn),
            id!(card_copied_btn),
            id!(image_viewer_close),
            id!(library_rename_cancel),
            id!(library_rename_save),
            id!(reader_bookmarks_close),
            id!(reader_search_close),
            id!(reader_search_submit),
            id!(reader_customise_font_choice),
            id!(reader_customise_reset),
        ] {
            apply_reader_button_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        for id in [
            id!(reader_back_btn),
            id!(reader_bookmark_btn),
            id!(reader_bookmark_filled_btn),
            id!(titlebar_back_btn),
            id!(titlebar_bookmark_btn),
            id!(titlebar_bookmark_filled_btn),
        ] {
            apply_reader_toolbar_button_palette(cx, self.ui.widget(cx, &[id]), palette, false);
        }
        let toolbar_ink = reader_toolbar_ink(palette);
        for id in [
            id!(reader_back_btn),
            id!(reader_bookmark_btn),
            id!(titlebar_back_btn),
            id!(titlebar_bookmark_btn),
        ] {
            apply_reader_icon_palette(cx, self.ui.widget(cx, &[id]), toolbar_ink);
        }
        for id in [
            id!(reader_bookmark_filled_btn),
            id!(titlebar_bookmark_filled_btn),
        ] {
            apply_reader_icon_palette(cx, self.ui.widget(cx, &[id]), palette.accent);
        }
        self.sync_reader_toolbar_active_states(cx);
        let divider_color = vec4(palette.border.x, palette.border.y, palette.border.z, 0.65);
        for id in [id!(reader_back_divider), id!(titlebar_back_divider)] {
            apply_widget_paint(
                cx,
                self.ui.widget(cx, &[id]),
                &[(ids!(draw_bg.color), divider_color)],
                &[],
            );
        }
        self.sync_reader_customise_controls(cx);
        let popup_button_palette = ReaderScenePalette {
            field: palette.surface,
            ..palette
        };
        for id in [
            id!(library_share_book),
            id!(library_want_to_read),
            id!(library_add_collection),
            id!(library_mark_finished),
            id!(library_rename_book),
            id!(library_delete_book),
            id!(library_import_local),
            id!(library_import_lan),
            id!(library_import_copy),
            id!(library_import_background),
            id!(library_import_restart),
            id!(library_import_stop),
            id!(library_import_close),
        ] {
            apply_reader_button_palette(cx, self.ui.widget(cx, &[id]), popup_button_palette);
        }
        let destructive = if is_dark {
            Vec4f::from_u32(0xff8a_84ff)
        } else {
            Vec4f::from_u32(0xb43c_36ff)
        };
        let mut delete_button = self.ui.widget(cx, ids!(library_delete_book));
        script_apply_eval!(cx, delete_button, {
            draw_text +: {
                color: #(destructive)
                color_hover: #(destructive)
                color_down: #(destructive)
                color_focus: #(destructive)
            }
        });
        for id in [
            id!(reader_chat_input),
            id!(reader_search_input),
            id!(library_rename_input),
            id!(library_import_urls),
        ] {
            apply_reader_input_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        let note_input_palette = ReaderScenePalette {
            field: palette.surface,
            ..palette
        };
        for id in [id!(note_quote), id!(note_extra)] {
            apply_reader_input_palette(cx, self.ui.widget(cx, &[id]), note_input_palette);
        }

        if let Some(mut toc) = self.ui.widget(cx, ids!(toc_list)).borrow_mut::<TocList>() {
            toc.active_bg = palette.field;
            toc.inactive_bg = palette.surface;
            toc.text_color = palette.text;
        }
        for id in [
            id!(reader_bookmark_list),
            id!(reader_search_list),
            id!(reader_highlight_list),
        ] {
            if let Some(mut list) = self.ui.widget(cx, &[id]).borrow_mut::<ReaderJumpList>() {
                list.text_color = palette.text;
                list.redraw(cx);
            }
        }
        self.apply_navigation_palette(cx, self.nav.active_page);
        self.ui.widget(cx, ids!(main_column)).redraw(cx);
        self.ui.widget(cx, ids!(page_reader)).redraw(cx);
    }
}
