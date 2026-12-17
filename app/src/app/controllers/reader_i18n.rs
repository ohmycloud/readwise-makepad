//! Runtime UI language projection (`apply_ui_language`) and English proficiency level controls.

use crate::app::*;

impl App {
    pub(in crate::app) fn sync_app_language_controls(&self, cx: &mut Cx, language: AppLanguage) {
        self.reader_controls()
            .sync_app_language_controls(cx, language);
    }
    pub(in crate::app) fn apply_ui_language(&self, cx: &mut Cx, language: AppLanguage) {
        self.reader_controls().apply_ui_language(cx, language);
    }

    pub(in crate::app) fn set_app_language(&mut self, cx: &mut Cx, language: AppLanguage) {
        if app_language() == language {
            self.sync_app_language_controls(cx, language);
            return;
        }
        *APP_LANGUAGE.write().unwrap() = language;
        self.sync_app_language_controls(cx, language);
        self.apply_ui_language(cx, language);
        self.sync_settings_active_theme_label(cx);
        self.reader_controls()
            .sync_reader_mode_controls(cx, *READER_BACKGROUND.read().unwrap());
        if self.nav.active_page == AppPage::Themes {
            self.refresh_themes_page(cx, false);
        }
        if self.library.import_dialog_open {
            self.sync_library_import_dialog(cx);
        }
        self.refresh_shelf_projection(cx);
        self.refresh_vocab_projection(cx);
        self.refresh_pending_skill_indicator(cx);
        if matches!(self.nav.active_page, AppPage::Statistics | AppPage::Profile) {
            spawn_load_statistics();
        }
        self.persist_reader_settings(cx);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn set_english_level(&mut self, cx: &mut Cx, level: EnglishLevel) {
        if *ENGLISH_LEVEL.read().unwrap() == level {
            self.reader_controls()
                .sync_english_level_controls(cx, level);
            return;
        }
        *ENGLISH_LEVEL.write().unwrap() = level;
        let changed = CURRENT_BOOK
            .write()
            .unwrap()
            .as_mut()
            .is_some_and(|book| book.set_english_level(level));
        self.reader_controls()
            .sync_english_level_controls(cx, level);
        self.close_word_card(cx);
        if changed {
            self.refresh_current_chapter(cx);
        }
        self.persist_reader_settings(cx);
    }
}

impl ReaderControls<'_> {
    pub(in crate::app) fn sync_english_level_controls(&self, cx: &mut Cx, level: EnglishLevel) {
        let choice = self.ui.drop_down(cx, ids!(english_level_choice));
        choice.set_labels(cx, english_level_labels(app_language()));
        choice.set_selected_item(
            cx,
            EnglishLevel::ALL
                .iter()
                .position(|candidate| *candidate == level)
                .unwrap_or(0),
        );
    }

    pub(in crate::app) fn sync_app_language_controls(&self, cx: &mut Cx, language: AppLanguage) {
        self.ui.radio_button(cx, ids!(language_chinese)).set_active(
            cx,
            language == AppLanguage::Chinese,
            Animate::No,
        );
        self.ui.radio_button(cx, ids!(language_english)).set_active(
            cx,
            language == AppLanguage::English,
            Animate::No,
        );
    }

    pub(in crate::app) fn apply_ui_language(&self, cx: &mut Cx, language: AppLanguage) {
        macro_rules! set_text {
            ($id:ident, $key:literal) => {
                self.ui
                    .widget(cx, ids!($id))
                    .set_text(cx, crate::i18n::text(language, $key));
            };
        }
        macro_rules! set_empty_text {
            ($id:ident, $key:literal) => {
                self.ui
                    .text_input(cx, ids!($id))
                    .set_empty_text(cx, crate::i18n::text(language, $key).to_string());
            };
        }

        set_text!(nav_library, "library");
        set_text!(nav_reader, "reader");
        set_text!(nav_chat, "chat");
        set_text!(nav_skills, "skills");
        set_text!(nav_themes, "themes");
        set_text!(nav_vocab, "vocabulary");
        set_text!(nav_statistics, "statistics");
        set_text!(nav_settings, "settings");
        set_text!(mobile_nav_library, "bookshelf");
        set_text!(mobile_nav_reader, "reader");
        set_text!(mobile_nav_vocab, "words");
        set_text!(mobile_nav_profile, "me");
        set_text!(profile_title, "me");
        for (id, key) in [
            (id!(profile_notes), "notes"),
            (id!(profile_reading), "reading_books"),
            (id!(profile_completed), "completed_books"),
            (id!(profile_duration), "reading_time"),
        ] {
            self.ui
                .widget(cx, &[id])
                .label(cx, ids!(metric_title))
                .set_text(cx, crate::i18n::text(language, key));
        }
        set_text!(profile_back, "me");
        set_text!(profile_hint, "profile_hint");
        self.sync_mobile_chrome(cx);
        set_text!(profile_chat, "chat");
        set_text!(profile_skills, "skills");
        set_text!(profile_themes, "themes");
        set_text!(profile_settings, "settings");
        set_text!(reading_home_title, "reader");
        set_text!(reading_home_hint, "reading_home_hint");
        set_text!(reading_browse, "browse_books");
        self.sync_reading_home(cx);
        self.sync_all_notes_status(cx);
        if let Some(snapshot) = PROFILE_STATISTICS.read().unwrap().as_ref() {
            self.apply_statistics(cx, snapshot);
        }

        self.ui.widget(cx, ids!(library_title)).set_text(
            cx,
            crate::i18n::text(
                language,
                if self.nav.compact_layout {
                    "bookshelf"
                } else {
                    "library"
                },
            ),
        );
        set_text!(library_view_list, "list_view");
        set_text!(library_view_grid, "grid_view");
        set_text!(import_epub_btn, "import_epub");
        set_text!(library_hint, "library_hint");
        if self.nav.compact_layout {
            self.ui.label(cx, ids!(library_hint)).set_text(
                cx,
                localized(
                    "点击“导入书籍”添加 EPUB / PDF。",
                    "Choose Import books to add EPUB / PDF files.",
                ),
            );
        }
        set_text!(library_empty_title, "library_empty");
        set_text!(library_empty_hint, "library_empty_hint");
        set_text!(library_tag_filter_label, "tag_filter");
        set_text!(library_tag_modal_title, "edit_tags_title");
        set_text!(library_tag_hint, "tag_editor_hint");
        set_text!(library_tag_cancel, "cancel");
        set_text!(library_tag_save, "save");
        set_empty_text!(library_tag_input, "tag_input_placeholder");
        set_text!(library_share_book, "share_book");
        let want_to_read_key = if self
            .library_action_book()
            .is_some_and(|book| book.want_to_read)
        {
            "remove_want_to_read"
        } else {
            "add_want_to_read"
        };
        self.ui
            .widget(cx, ids!(library_want_to_read))
            .set_text(cx, crate::i18n::text(language, want_to_read_key));
        set_text!(library_add_collection, "add_to_collection");
        set_text!(library_mark_finished, "mark_finished");
        set_text!(library_rename_book, "rename_book");
        set_text!(library_delete_book, "delete");
        set_text!(library_rename_title, "rename_book");
        set_text!(library_rename_cancel, "cancel");
        set_text!(library_rename_save, "save");
        set_empty_text!(library_rename_input, "rename_book_placeholder");
        set_text!(library_delete_modal_title, "delete_book_title");
        set_text!(library_delete_cancel, "cancel");
        set_text!(library_delete_confirm, "delete_book_confirm");
        set_text!(image_viewer_close, "close");

        set_text!(toc_title, "contents");
        set_text!(toc_close_btn, "close");
        set_text!(note_panel_title, "note");
        set_text!(note_close_btn, "close");
        set_text!(note_quote_title, "quote");
        set_text!(note_cancel_btn, "cancel");
        set_text!(note_save_btn, "save");
        set_text!(note_hint, "note_select_hint");
        set_text!(note_empty_title, "no_notes");
        set_text!(note_empty_hint, "no_notes_hint");
        set_text!(reader_ai_title, "reader_ai");
        set_text!(reader_ai_close, "close");
        if self.ai.request.is_none() {
            set_text!(reader_chat_status, "reader_ai_hint");
        }
        set_text!(reader_chat_send, "send");
        set_text!(reader_chat_cancel, "stop");
        set_text!(reader_chat_clear, "new_chat");
        set_text!(copy_sel_btn, "copy");
        // Pen and marker remain icon-only.
        set_text!(vocab_from_sel_btn, "word");
        set_text!(translate_sel_btn, "translate");
        set_text!(ask_ai_sel_btn, "ask_ai");
        set_text!(speak_sel_btn, "speak");
        self.sync_selection_popup(cx);
        set_text!(sel_close_btn, "close");
        set_text!(add_vocab_btn, "add_vocabulary");
        set_text!(know_btn, "mark_known");
        set_text!(card_dictionary_btn, "view_dictionary");
        set_text!(card_copy_btn, "copy_word");
        set_text!(card_copied_btn, "copy_word");
        set_text!(card_context_title, "book_context");
        set_text!(card_speak_context_btn, "speak_sentence");
        self.sync_reader_mode_controls(cx, *READER_BACKGROUND.read().unwrap());
        set_text!(reader_quick_pen_label, "reader_pen");
        set_text!(reader_preview_heading, "reader_preview");

        set_text!(reader_customise_font_label, "reader_font");
        set_text!(reader_customise_size_label, "reader_text_size");
        set_text!(reader_customise_highlight_label, "highlight_color");
        set_text!(reader_customise_gloss_title, "reader_annotations");
        for (_, label, key) in crate::reader_settings_panel::annotation_rows() {
            self.ui.widget(cx, &[label]).set_text(
                cx,
                &crate::reader_settings_panel::annotation_title(language, key),
            );
        }
        set_text!(reader_customise_line_label, "reader_line_spacing");
        set_text!(reader_customise_margin_label, "reader_text_width");
        set_text!(reader_customise_columns_title, "reader_columns");
        set_text!(reader_customise_reset, "reader_reset_theme");
        self.sync_reader_customise_font_labels(
            cx,
            self.customise
                .draft
                .as_ref()
                .map(|draft| draft.font)
                .unwrap_or_else(|| *READER_FONT.read().unwrap()),
        );

        set_text!(vocab_title, "vocabulary");
        set_text!(vocab_start_review, "start_review");
        set_text!(vocab_filter_all, "all");
        set_text!(vocab_filter_due, "due_for_review");
        set_text!(vocab_filter_learning, "learning");
        set_text!(vocab_filter_mastered, "mastered");
        set_text!(vocab_review_close, "back_to_vocab_arrow");
        set_text!(vocab_review_done_back, "back_to_vocab");
        set_text!(vocab_review_shortcut_hint, "review_shortcut_hint");
        set_text!(vocab_review_speak, "speak");
        set_text!(vocab_review_speak_sentence, "speak_sentence");
        set_text!(vocab_review_open_book, "open_source_book");
        set_text!(vocab_review_reveal, "show_definition");
        set_text!(vocab_review_again, "fsrs_again");
        set_text!(vocab_review_hard, "fsrs_hard");
        set_text!(vocab_review_good, "fsrs_good");
        set_text!(vocab_review_easy, "fsrs_easy");
        self.sync_pronunciation_accent_labels(cx);
        self.sync_vocab_auto_speak_button(cx);

        set_text!(statistics_title, "reading_statistics");
        set_text!(statistics_refresh, "refresh");
        set_text!(stat_today_title, "today_reading");
        set_text!(stat_total_title, "total_reading");
        set_text!(stat_days_title, "reading_days");
        set_text!(stat_books_title, "finished_books");
        set_text!(reading_chart_title, "last_7_days");
        set_text!(vocab_chart_title, "vocabulary_learning");
        set_text!(vocab_chart_learning, "learning");
        set_text!(vocab_chart_mastered, "mastered");
        set_text!(vocab_chart_reviews, "total_reviews");

        set_text!(chat_title, "chat");
        set_text!(chat_send, "send");
        set_text!(chat_cancel, "stop");
        set_text!(chat_clear, "new_chat");
        set_text!(chat_skill_clear, "cancel_template");
        set_text!(skills_title, "skills");
        set_text!(skill_new, "new_skill");
        set_text!(skill_editor_title, "new_skill_title");
        set_text!(skill_name_title, "name");
        set_text!(skill_active_edit, "enable_skill");
        set_text!(skill_prompt_title, "prompt_template");
        set_text!(skill_cancel, "clear");
        set_text!(skill_save, "save");
        set_empty_text!(note_extra, "note_placeholder");
        set_empty_text!(reader_chat_input, "reader_chat_placeholder");
        set_empty_text!(vocab_search, "vocab_search_placeholder");
        set_empty_text!(chat_input, "chat_placeholder");
        set_empty_text!(skill_name_input, "skill_name_placeholder");
        set_empty_text!(skill_content_input, "skill_prompt_placeholder");
        set_empty_text!(ai_endpoint, "api_endpoint_placeholder");
        set_empty_text!(ai_model, "model_placeholder");
        set_empty_text!(ai_api_key, "api_key_placeholder");
        set_empty_text!(local_ai_binary, "local_binary_placeholder");
        set_empty_text!(local_ai_model_path, "local_model_placeholder");

        set_text!(themes_title, "themes");
        set_text!(theme_filter_all, "theme_filter_all");
        set_text!(theme_filter_builtin, "theme_filter_builtin");
        set_text!(theme_filter_fav, "theme_filter_fav");
        set_text!(theme_filter_custom, "theme_filter_custom");
        set_text!(theme_preview_meta, "theme_preview_meta");
        set_text!(theme_target_label, "theme_target_label");
        set_text!(theme_target_surface, "theme_target_surface");
        set_text!(theme_target_text, "theme_target_text");
        set_text!(theme_target_accent, "theme_target_accent");
        set_text!(theme_target_gloss, "theme_target_gloss");
        set_text!(theme_target_gloss_bg, "theme_target_gloss_bg");
        set_text!(theme_target_word_color, "theme_target_word_color");
        set_text!(theme_target_hl, "theme_target_hl");
        set_text!(theme_target_sel, "theme_target_sel");
        set_text!(theme_hex_label, "theme_hex_label");
        set_text!(theme_hex_apply, "theme_hex_apply");
        set_text!(theme_clear_color_btn, "theme_clear_color_btn");
        set_text!(theme_live_preview_btn, "theme_live_preview_btn");
        set_text!(theme_name_label, "theme_name_label");
        set_empty_text!(theme_name_input, "theme_name_placeholder");
        set_text!(theme_save_btn, "theme_save_btn");
        set_text!(theme_reset_btn, "theme_reset_btn");
        set_text!(theme_delete_btn, "delete");

        set_text!(settings_title, "settings");
        set_text!(settings_reading_heading, "reading_section");
        set_text!(language_label, "language");
        set_text!(language_chinese, "chinese");
        set_text!(language_english, "english");
        set_text!(english_level_label, "english_level");
        self.ui
            .drop_down(cx, ids!(english_level_choice))
            .set_labels(cx, english_level_labels(language));
        set_text!(theme_label, "appearance_theme");
        set_text!(theme_dark, "dark");
        set_text!(theme_light, "light");
        set_text!(active_theme_label, "theme_and_colors");
        set_text!(settings_open_themes, "open_theme_studio");
        self.sync_settings_active_theme_label(cx);
        self.ui
            .label(cx, ids!(reader_columns_label))
            .set_text(cx, localized("正文分栏", "Columns"));
        for (id, zh, en) in [
            (id!(reader_columns_one), "单列", "1 column"),
            (id!(reader_columns_two), "双列", "2 columns"),
            (id!(reader_columns_auto), "自动", "Auto Set"),
        ] {
            self.ui.widget(cx, &[id]).set_text(cx, localized(zh, en));
        }
        set_text!(font_family_label, "body_font");
        self.ui
            .label(cx, ids!(reader_turn_mode_label))
            .set_text(cx, localized("翻页方式", "Page turns"));
        for (id, zh, en) in [
            (id!(reader_turn_curl), "仿真翻页", "Page curl"),
            (id!(reader_turn_slide), "左右滑动", "Horizontal slide"),
            (id!(reader_turn_scroll), "上下滚动", "Vertical scroll"),
        ] {
            self.ui.widget(cx, &[id]).set_text(cx, localized(zh, en));
        }
        set_text!(line_spacing_label, "line_spacing");
        set_text!(reader_spacing_default, "default");
        set_text!(reader_spacing_comfortable, "comfortable");
        set_text!(reader_spacing_relaxed, "relaxed");
        set_text!(font_size_title, "font_size");
        set_text!(settings_gloss_heading, "reader_settings_annotations");
        set_text!(gloss_size_title, "gloss_size");
        set_text!(ai_settings_heading, "ai_settings");
        set_text!(ai_save, "save_ai_settings");
        set_text!(reload_button, "reload_sample");
        set_text!(local_ai_heading, "local_ai");
        set_text!(local_ai_description, "local_ai_hint");
        set_text!(local_ai_port_label, "port");
        set_text!(local_ai_context_label, "context");
        set_text!(local_ai_threads_label, "threads_auto");
        set_text!(local_ai_gpu_layers_label, "gpu_layers");
        set_text!(local_ai_auto_start, "local_auto_start");
        set_text!(local_ai_start, "start_local_ai");
        set_text!(local_ai_save, "save_local_ai");
        set_text!(local_ai_stop, "stop_local_ai");
        if self.ai.local_session.is_none() {
            set_text!(local_ai_status, "local_not_running");
        }

        self.refresh_swatch_names(cx, language);
        self.sync_settings_page_layout(cx);
        self.sync_themes_page_layout(cx);
        self.sync_vocab_review_stage_layout(cx);
    }
}
