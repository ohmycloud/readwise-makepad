//! Navigation, responsive desktop/mobile layout, virtual keyboard, and reload recovery.

use crate::app::*;

impl App {
    pub(in crate::app) fn hide_db_status(&self, cx: &mut Cx) {
        let status = self.ui.widget(cx, ids!(db_status));
        status.set_visible(cx, false);
        self.ui.label(cx, ids!(db_status)).set_text(cx, "");
    }

    pub(in crate::app) fn format_vocab_summary(
        total: usize,
        due: usize,
        learning: usize,
        mastered: usize,
        known_count: usize,
        visible_count: usize,
        english: bool,
    ) -> String {
        if english {
            format!(
                "{total} words · Due {due} · Learning {learning} · Mastered {mastered} · Known {known_count} · Showing {visible_count}"
            )
        } else {
            format!(
                "共 {total} 词 · 待复习 {due} · 学习中 {learning} · 已掌握 {mastered} · 已认识 {known_count} · 当前显示 {visible_count}"
            )
        }
    }

    pub(in crate::app) fn project_known_word_count(&self, cx: &mut Cx, known_count: usize) {
        let counts = {
            let mut cached = DB_READY_COUNTS.write().unwrap();
            cached.as_mut().map(|(vocab_count, cached_known_count)| {
                // Concurrent saves can finish in a different order than their
                // UI actions. Marking known words only increases this count.
                *cached_known_count = (*cached_known_count).max(known_count);
                (*vocab_count, *cached_known_count)
            })
        };
        if let Some((vocab_count, known_count)) = counts {
            self.hide_db_status(cx);
            if !self.vocab.entries.is_empty() || vocab_count == 0 {
                let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
                let total = self.vocab.entries.len();
                let due = self
                    .vocab
                    .entries
                    .iter()
                    .filter(|entry| readwise_core::vocab::fsrs::is_due(entry, now_ms))
                    .count();
                let learning = self
                    .vocab
                    .entries
                    .iter()
                    .filter(|entry| entry.status == "learning")
                    .count();
                let mastered = total.saturating_sub(learning);
                let visible_count = VOCAB_VISIBLE.read().unwrap().entries.len();
                let summary = Self::format_vocab_summary(
                    total,
                    due,
                    learning,
                    mastered,
                    known_count,
                    visible_count,
                    app_language() == AppLanguage::English,
                );
                self.ui
                    .label(cx, ids!(vocab_summary))
                    .set_text(cx, &summary);
            } else {
                self.project_db_ready_status(cx, vocab_count, known_count);
            }
        }
    }

    pub(in crate::app) fn project_db_ready_status(
        &self,
        cx: &mut Cx,
        vocab_count: usize,
        known_count: usize,
    ) {
        self.hide_db_status(cx);
        let summary = if app_language() == AppLanguage::English {
            format!("{vocab_count} words · Known {known_count}; loading list…")
        } else {
            format!("共 {vocab_count} 词 · 已认识 {known_count}，正在加载列表…")
        };
        self.ui
            .label(cx, ids!(vocab_summary))
            .set_text(cx, &summary);
    }

    /// Mobile rotation can instantiate subtrees that were hidden in the other
    /// responsive mode. Re-project business state after a complete Draw so DSL
    /// placeholder values cannot win and WidgetRef setters cannot hit an empty
    /// reference.
    pub(in crate::app) fn restore_projected_ui_after_draw(&mut self, cx: &mut Cx) {
        self.activate_page(cx, self.nav.active_page);
        if self.nav.on_reader_page {
            self.sync_reader_panel_layout(cx);
            // Reload can reset label text even when cached page geometry is unchanged.
            self.update_progress_label(cx);
            self.update_reader_page_footer(cx);
            if self.overlays.card.is_some() {
                self.project_word_card(cx);
                self.position_word_card(cx);
            }
            // Reload resets draw Areas; repaint cached batches after projecting labels.
            cx.redraw_all();
        }
        if let Some((vocab_count, known_count)) = *DB_READY_COUNTS.read().unwrap() {
            if !self.vocab.entries.is_empty() || vocab_count == 0 {
                self.hide_db_status(cx);
                self.refresh_vocab_projection(cx);
            } else {
                self.project_db_ready_status(cx, vocab_count, known_count);
            }
        }
        self.refresh_shelf_projection(cx);
        let shelf_count = SHELF.read().unwrap().len();
        let visible_count = SHELF_VISIBLE.read().unwrap().entries.len();
        ::log::info!(
            "Responsive projection after draw: shelf={shelf_count}, visible={visible_count}, page={:?}",
            self.nav.active_page
        );
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn activate_page(&mut self, cx: &mut Cx, page: AppPage) {
        let returning_to_reader = !self.nav.on_reader_page && page == AppPage::Reader;
        if page != AppPage::Library && self.library.import_dialog_open {
            self.close_library_import_dialog(cx);
        }
        if page != AppPage::Library {
            self.ui
                .widget(cx, ids!(book_shelf))
                .shelf_list(cx, ids!(list))
                .stop_scrolling();
        }
        let retain_toolbar = self.nav.on_reader_page && page == AppPage::Reader;
        if self.nav.on_reader_page && page != AppPage::Reader {
            // Reader overlays retain their own local visibility even after the
            // whole reader page is hidden. Clear them before another page gets
            // pointer events so no stale Area from the old draw list survives.
            self.clear_reader_selection(cx);
            self.close_word_card(cx);
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                reader.page_turn.cancel();
                reader.scrollbar_pointer.cancel();
                reader.view.reader_list(cx, ids!(list)).stop_scrolling();
            }
        }
        if page != AppPage::Library && self.library.action_book_id.is_some() {
            self.close_library_action_menu(cx);
        }
        self.ui
            .page_flip(cx, ids!(pages))
            .set_active_page(cx, page.live_id());
        self.nav.active_page = page;
        ACTIVE_PAGE.store(page.persisted(), Ordering::Relaxed);
        self.nav.on_reader_page = page == AppPage::Reader;
        if returning_to_reader {
            self.reader.code_refresh_frame = Some(cx.new_next_frame());
        } else if !self.nav.on_reader_page {
            self.reader.code_refresh_frame = None;
        }
        if !self.nav.on_reader_page {
            READER_INFO_POPUP_OPEN.store(false, Ordering::Relaxed);
            if self.customise.draft.is_some() {
                self.close_reader_customise(cx);
            }
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                reader.page_turn.release_textures(cx);
            }
        }
        self.ui
            .widget(cx, ids!(sidebar))
            .set_visible(cx, !self.nav.compact_layout && !self.nav.on_reader_page);
        self.ui
            .widget(cx, ids!(sidebar_divider))
            .set_visible(cx, !self.nav.compact_layout && !self.nav.on_reader_page);
        self.sync_mobile_chrome(cx);
        self.set_reader_toolbar_visible(cx, retain_toolbar && self.reader.toolbar_visible);
        self.sync_reader_toolbar_placement(cx);
        self.apply_reader_background(cx, *READER_BACKGROUND.read().unwrap());
        if page == AppPage::Settings {
            self.refresh_swatches(cx);
            self.sync_settings_active_theme_label(cx);
        }
        if page == AppPage::Themes {
            self.refresh_themes_page(cx, true);
        }
        self.sync_reading_home(cx);
        if page == AppPage::Skills {
            spawn_load_skills();
        }
        if page == AppPage::Notes {
            self.sync_all_notes_status(cx);
        }
        if let Some(snapshot) = PROFILE_STATISTICS.read().unwrap().as_ref() {
            self.apply_statistics(cx, snapshot);
        }
    }

    pub(in crate::app) fn sync_all_notes_status(&self, cx: &mut Cx) {
        let count = ALL_NOTES.read().unwrap().len();
        self.ui.label(cx, ids!(all_notes_status)).set_text(
            cx,
            &if count == 0 {
                tr("no_notes_hint").to_string()
            } else {
                format!("{} · {}", localized("累计笔记", "Total notes"), count)
            },
        );
    }

    pub(in crate::app) fn reading_home_book() -> Option<ShelfItem> {
        let current_id = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map(|book| book.id.clone());
        let shelf = SHELF.read().unwrap();
        recent_read_shelf_item(&shelf, current_id.as_deref()).cloned()
    }

    pub(in crate::app) fn sync_reading_home(&self, cx: &mut Cx) {
        let book = Self::reading_home_book();
        self.ui.label(cx, ids!(reading_continue_title)).set_text(
            cx,
            book.as_ref()
                .map(|b| b.title.as_str())
                .unwrap_or(localized("从一本好书开始", "Start with a good book")),
        );
        self.ui.label(cx, ids!(reading_continue_hint)).set_text(
            cx,
            &book
                .as_ref()
                .map(|b| {
                    format!(
                        "{} · {}",
                        b.author,
                        if b.progress_total > 0 {
                            format!("{} / {}", b.progress_current, b.progress_total)
                        } else {
                            localized("开始阅读", "Start reading").to_string()
                        }
                    )
                })
                .unwrap_or(
                    localized(
                        "在书架选择一本书，开始阅读。",
                        "Choose a book from your bookshelf to start reading.",
                    )
                    .to_string(),
                ),
        );
        self.ui.button(cx, ids!(reading_continue)).set_text(
            cx,
            if book.is_some() {
                localized("继续阅读", "Continue reading")
            } else {
                tr("browse_books")
            },
        );
    }

    pub(in crate::app) fn apply_navigation_palette(&self, cx: &mut Cx, page: AppPage) {
        let mut controls = AppUiIndex::default();
        controls.begin_projection(&self.ui);
        let palette = if ACTIVE_THEME.read().unwrap().is_some() {
            current_scene_palette()
        } else {
            let theme = *READER_THEME.read().unwrap();
            navigation_palette_for_page(page, *READER_BACKGROUND.read().unwrap(), theme)
        };

        // Quiet Ink & Air (Scheme 2): sidebar merges seamlessly with the paper canvas,
        // separated only by a whisper-thin hairline; the active nav item carries a 3px
        // left accent bar + light hover wash rather than a heavy block fill.
        for id in [id!(sidebar), id!(mobile_safe_top), id!(mobile_nav)] {
            apply_reader_surface_palette(
                cx,
                controls.widget(cx, &[id]),
                palette.surface,
                palette.border,
            );
        }
        let soft_divider = vec4(palette.border.x, palette.border.y, palette.border.z, 0.50);
        for id in [id!(sidebar_divider), id!(sidebar_footer_divider)] {
            apply_reader_surface_palette(cx, controls.widget(cx, &[id]), soft_divider, soft_divider);
        }
        apply_reader_surface_palette(
            cx,
            controls.widget(cx, ids!(main_window.caption_bar)),
            palette.surface,
            palette.surface,
        );
        apply_reader_label_palette(cx, controls.widget(cx, ids!(app_title)), palette.text);
        apply_reader_label_palette(cx, controls.widget(cx, ids!(db_status)), palette.muted);
        let nav_idle_ink = reader_toolbar_ink(palette);
        let nav_clear = vec4(palette.hover.x, palette.hover.y, palette.hover.z, 0.0);
        for (id, selected) in [
            (id!(nav_library), page == AppPage::Library),
            (
                id!(nav_reader),
                matches!(page, AppPage::Reader | AppPage::ReadingHome),
            ),
            (id!(nav_chat), page == AppPage::Chat),
            (id!(nav_skills), page == AppPage::Skills),
            (id!(nav_themes), page == AppPage::Themes),
            (id!(nav_vocab), page == AppPage::Vocab),
            (id!(nav_statistics), page == AppPage::Statistics),
            (id!(nav_settings), page == AppPage::Settings),
        ] {
            let widget = controls.widget(cx, &[id]);
            let bg = if selected { palette.hover } else { nav_clear };
            let fg = if selected {
                palette.text
            } else {
                nav_idle_ink
            };
            let icon = if selected {
                palette.accent
            } else {
                palette.muted
            };
            let bar_flag = if selected { 1.0 } else { 0.0 };
            apply_widget_paint(
                cx,
                widget.clone(),
                &[
                    (ids!(draw_bg.color), bg),
                    (ids!(draw_bg.color_hover), palette.hover),
                    (ids!(draw_bg.color_down), palette.pressed),
                    (ids!(draw_bg.color_focus), bg),
                    (ids!(draw_bg.border_color), palette.accent),
                    (ids!(draw_bg.border_color_hover), palette.accent),
                    (ids!(draw_bg.border_color_down), palette.accent),
                    (ids!(draw_bg.border_color_focus), palette.accent),
                    (ids!(draw_text.color), fg),
                    (ids!(draw_text.color_hover), palette.text),
                    (ids!(draw_text.color_down), palette.text),
                    (ids!(draw_text.color_focus), fg),
                ],
                &[
                    (ids!(draw_bg.border_size), bar_flag),
                    (ids!(draw_bg.border_radius), 3.5),
                ],
            );
            apply_reader_icon_palette(cx, widget, icon);
        }
        for id in [
            id!(mobile_nav_library),
            id!(mobile_nav_reader),
            id!(mobile_nav_vocab),
            id!(mobile_nav_profile),
        ] {
            apply_reader_button_palette_with_focus(
                cx,
                controls.widget(cx, &[id]),
                palette,
                palette.field,
            );
        }
        for (id, selected) in [
            (
                id!(mobile_nav_reader),
                matches!(page, AppPage::Reader | AppPage::ReadingHome),
            ),
            (id!(mobile_nav_library), page == AppPage::Library),
            (id!(mobile_nav_vocab), page == AppPage::Vocab),
            (
                id!(mobile_nav_profile),
                matches!(
                    page,
                    AppPage::Profile
                        | AppPage::Chat
                        | AppPage::Skills
                        | AppPage::Themes
                        | AppPage::Statistics
                        | AppPage::Settings
                        | AppPage::Notes
                ),
            ),
        ] {
            let color = if selected {
                palette.accent
            } else {
                palette.muted
            };
            let mut tab = controls.widget(cx, &[id]);
            script_apply_eval!(cx, tab, {draw_text +: {color: #(color) color_hover: #(color) color_focus: #(color) color_down: #(color)}});
            apply_reader_icon_palette(cx, tab.clone(), color);
            apply_flat_entry_background(cx, tab, palette);
        }
        controls.widget(cx, ids!(sidebar)).redraw(cx);
        controls.widget(cx, ids!(mobile_nav)).redraw(cx);
    }

    pub(in crate::app) fn restore_after_script_reload(&mut self, cx: &mut Cx) {
        self.nav.pending_ui_projection_after_draw = true;
        self.customise.active_font_applied = None;
        self.customise.preview_font_applied = None;
        self.reader.arrow_caption_layout = None;
        self.overlays.word_card_action_style_key = None;
        self.overlays.selection_action_style_key = None;
        self.activate_page(cx, self.nav.active_page);
        self.customise.pending_preview_after_draw = self.customise.draft.is_some();
        self.nav.responsive_layout_initialized = false;
        self.update_responsive_layout(
            cx,
            cx.display_context.screen_size,
            cx.display_context.safe_area_insets,
        );
        self.apply_reader_settings(cx, current_reader_settings());
        self.sync_reader_panel_layout(cx);
        self.sync_reader_open_state(cx);
        if self.nav.on_reader_page {
            let title = CURRENT_BOOK
                .read()
                .unwrap()
                .as_ref()
                .map(|book| book.title.clone());
            if let Some(title) = title {
                self.set_reader_title_text(cx, &title);
                self.refresh_bookmark_button(cx);
            }
        }

        if self.overlays.selection_popup_anchor.is_some() {
            self.ui.widget(cx, ids!(sel_bar)).set_visible(cx, true);
            self.ui
                .widget(cx, ids!(selection_ai_input))
                .set_text(cx, &self.overlays.selection_ai_draft);
            self.relayout_selection_popup(cx);
        }
        self.refresh_shelf_projection(cx);
        if self.customise.draft.is_some() {
            self.ui.modal(cx, ids!(reader_customise_modal)).open(cx);
            self.sync_reader_customise_controls(cx);
        } else {
            READER_CUSTOMISE_OPEN.store(false, Ordering::Release);
        }
        if self.library.action_book_id.is_some() {
            self.close_library_action_menu(cx);
        }
        if self.library.import_dialog_open {
            self.sync_library_import_dialog(cx);
        }

        let notes_are_empty = NOTES.read().unwrap().entries.is_empty();
        self.ui
            .widget(cx, ids!(note_empty))
            .set_visible(cx, notes_are_empty);
        self.ui
            .widget(cx, ids!(note_list))
            .set_visible(cx, !notes_are_empty);
        self.ui
            .widget(cx, ids!(note_composer))
            .set_visible(cx, !self.reader.note_quote_text.is_empty());

        self.refresh_vocab_projection(cx);
        self.refresh_pending_skill_indicator(cx);
        self.set_chat_streaming_controls(cx, self.ai.request.is_some());
        if matches!(self.nav.active_page, AppPage::Statistics | AppPage::Profile) {
            spawn_load_statistics();
        }
        if self.nav.active_page == AppPage::Themes {
            self.refresh_themes_page(cx, true);
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn sync_mobile_chrome(&self, cx: &mut Cx) {
        self.ui.label(cx, ids!(library_title)).set_text(
            cx,
            if self.nav.compact_layout {
                tr("bookshelf")
            } else {
                tr("library")
            },
        );
        let detail_key = match self.nav.active_page {
            AppPage::Chat => Some("chat"),
            AppPage::Skills => Some("skills"),
            AppPage::Themes => Some("themes"),
            AppPage::Statistics => Some("statistics"),
            AppPage::Settings => Some("settings"),
            AppPage::Notes => Some("notes"),
            _ => None,
        };
        self.ui
            .widget(cx, ids!(profile_back_bar))
            .set_visible(cx, self.nav.compact_layout && detail_key.is_some());
        if let Some(key) = detail_key {
            self.ui
                .label(cx, ids!(profile_detail_title))
                .set_text(cx, tr(key));
        }
        self.ui.widget(cx, ids!(mobile_nav)).set_visible(
            cx,
            !self.nav.on_reader_page
                && should_show_mobile_nav(self.nav.compact_layout, self.nav.virtual_keyboard_open),
        );
    }

    pub(in crate::app) fn sync_keyboard_spacer(&self, cx: &mut Cx) {
        let show = self.nav.virtual_keyboard_open && self.nav.virtual_keyboard_height > 0.0;
        let height = if show {
            self.nav.virtual_keyboard_height
        } else {
            0.0
        };
        let mut spacer = self.ui.widget(cx, ids!(keyboard_spacer));
        spacer.set_visible(cx, show);
        script_apply_eval!(cx, spacer, {height: #(height)});
    }

    pub(in crate::app) fn handle_virtual_keyboard(
        &mut self,
        cx: &mut Cx,
        event: &VirtualKeyboardEvent,
    ) {
        let (open, height) = match event {
            VirtualKeyboardEvent::WillShow { height, .. }
            | VirtualKeyboardEvent::DidShow { height, .. } => (true, (*height).max(0.0)),
            // iOS emits WillHide before DidHide. Keep the bottom navigation hidden
            // throughout that animation; Android currently emits DidHide only.
            VirtualKeyboardEvent::WillHide { .. } => return,
            VirtualKeyboardEvent::DidHide { .. } => (false, 0.0),
        };
        if self.nav.virtual_keyboard_open == open
            && (self.nav.virtual_keyboard_height - height).abs() < 0.5
        {
            return;
        }
        self.nav.virtual_keyboard_open = open;
        self.nav.virtual_keyboard_height = height;
        if open {
            self.reader.swipe.cancel();
        }
        self.sync_mobile_chrome(cx);
        self.sync_keyboard_spacer(cx);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn update_responsive_layout(
        &mut self,
        cx: &mut Cx,
        size: DVec2,
        safe_area_insets: SafeAreaInsets,
    ) -> bool {
        if size.x <= 0.0 || size.y <= 0.0 {
            return false;
        }
        let compact = uses_compact_layout(size);
        let layout_changed =
            !self.nav.responsive_layout_initialized || compact != self.nav.compact_layout;
        let size_changed = self.nav.responsive_window_size != size;
        let safe_area_changed = safe_area_insets != self.nav.safe_area_insets;
        if !layout_changed && !safe_area_changed && !size_changed {
            return false;
        }

        self.nav.responsive_layout_initialized = true;
        self.nav.responsive_window_size = size;
        self.nav.compact_layout = compact;
        self.nav.safe_area_insets = safe_area_insets;
        self.layout_reader_image_viewer(cx);
        self.ui
            .widget(cx, ids!(sidebar))
            .set_visible(cx, !compact && !self.nav.on_reader_page);
        self.ui
            .widget(cx, ids!(sidebar_divider))
            .set_visible(cx, !compact && !self.nav.on_reader_page);
        self.sync_mobile_chrome(cx);
        self.ui.widget(cx, ids!(mobile_safe_top)).set_visible(
            cx,
            (compact || is_touch_platform()) && safe_area_insets.top > 0.0,
        );
        self.ui.widget(cx, ids!(title)).set_visible(cx, true);
        self.ui.widget(cx, ids!(status)).set_visible(cx, !compact);
        self.ui
            .widget(cx, ids!(reader_footer_spacer))
            .set_visible(cx, compact);
        self.configure_reader_toolbar_layout(cx, size);
        self.configure_reader_customise_layout(cx);
        self.configure_library_import_layout(cx);
        if self.customise.draft.is_some() {
            self.close_reader_customise_dropdowns(cx);
            self.sync_reader_customise_controls(cx);
        }
        self.set_reader_toolbar_visible(cx, self.nav.on_reader_page && self.reader.toolbar_visible);
        self.sync_reader_toolbar_placement(cx);

        for id in [
            id!(chat_title),
            id!(skills_title),
            id!(statistics_title),
            id!(settings_title),
        ] {
            self.ui.widget(cx, &[id]).set_visible(cx, !compact);
        }
        let stack_skills = compact || size.x < 920.0;
        let mut skills_body = self.ui.widget(cx, ids!(skills_body));
        let skills_flow = if stack_skills {
            Flow::Down
        } else {
            Flow::right()
        };
        script_apply_eval!(cx, skills_body, {flow: #(skills_flow)});
        let mut skills_list = self.ui.widget(cx, ids!(skills_left));
        let list_width = if stack_skills {
            Size::fill()
        } else if size.x < 1080.0 {
            Size::Fixed(280.0)
        } else {
            Size::Fixed(330.0)
        };
        let list_height = if stack_skills {
            Size::fit()
        } else {
            Size::fill()
        };
        script_apply_eval!(cx, skills_list, {width: #(list_width) height: #(list_height)});
        let skill_list_widget = self.ui.widget(cx, ids!(skill_list));
        if let Some(mut inner) = skill_list_widget.borrow_mut::<SkillList>() {
            inner.set_stacked(stack_skills);
        }
        let mut skill_portal = skill_list_widget.widget(cx, ids!(list));
        let skill_portal_drag = !stack_skills;
        let skill_portal_bar_size = if stack_skills { 0.0 } else { 10.0 };
        let skill_portal_padding = if stack_skills {
            Inset::default()
        } else {
            Inset {
                right: 8.0,
                bottom: 8.0,
                ..Inset::default()
            }
        };
        script_apply_eval!(cx, skill_portal, {
            drag_scrolling: #(skill_portal_drag)
            padding: #(skill_portal_padding)
            scroll_bar +: {bar_size: #(skill_portal_bar_size)}
        });
        let mut editor = self.ui.widget(cx, ids!(skill_editor));
        let editor_height = if stack_skills {
            Size::Fixed(if compact { 560.0 } else { 460.0 })
        } else {
            Size::fill()
        };
        script_apply_eval!(cx, editor, {height: #(editor_height)});
        let mut shelf_header = self.ui.widget(cx, ids!(lib_title_row));
        let shelf_header_flow = if compact { Flow::Down } else { Flow::right() };
        script_apply_eval!(cx, shelf_header, {flow: #(shelf_header_flow)});
        let mut filters = self.ui.widget(cx, ids!(library_filter_row));
        let filter_flow = if compact { Flow::Down } else { Flow::right() };
        script_apply_eval!(cx, filters, {flow: #(filter_flow)});
        let stack_vocab_toolbar = compact || size.x < 820.0;
        let vocab_toolbar_flow = if stack_vocab_toolbar {
            Flow::Down
        } else {
            Flow::right()
        };
        let mut vocab_toolbar = self.ui.widget(cx, ids!(vocab_toolbar));
        script_apply_eval!(cx, vocab_toolbar, {flow: #(vocab_toolbar_flow)});
        let mut vocab_filters = self.ui.widget(cx, ids!(vocab_filters));
        let vocab_filters_width = if stack_vocab_toolbar {
            Size::fill()
        } else {
            Size::fit()
        };
        script_apply_eval!(cx, vocab_filters, {width: #(vocab_filters_width)});
        let mut dropdown = self.ui.widget(cx, ids!(library_tag_filter));
        let filter_width = if compact {
            Size::fill()
        } else {
            Size::Fixed(180.0)
        };
        script_apply_eval!(cx, dropdown, {width: #(filter_width)});
        let mut summary = self.ui.widget(cx, ids!(statistics_summary));
        // Stack the two 2-card rows vertically below 960px so KPI numbers like
        // "12 小时 35 分" never clip inside narrow desktop or mobile cards.
        let summary_flow = if compact || size.x < 960.0 {
            Flow::Down
        } else {
            Flow::right()
        };
        script_apply_eval!(cx, summary, {flow: #(summary_flow)});
        let safe_top = safe_area_insets.top;
        let mobile_nav_padding = Inset {
            left: safe_area_insets.left + 4.0,
            right: safe_area_insets.right + 4.0,
            top: 5.0,
            bottom: safe_area_insets.bottom + 5.0,
        };
        let mut mobile_safe_top = self.ui.widget(cx, ids!(mobile_safe_top));
        let mut mobile_nav = self.ui.widget(cx, ids!(mobile_nav));
        script_apply_eval!(cx, mobile_safe_top, {height: #(safe_top)});
        script_apply_eval!(cx, mobile_nav, {padding: #(mobile_nav_padding)});
        let content_padding = Inset {
            left: safe_area_insets.left + 20.0,
            right: safe_area_insets.right + 20.0,
            top: 20.0,
            bottom: 20.0,
        };
        for id in [id!(page_profile), id!(page_reading_home)] {
            let mut page = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, page, {padding: #(content_padding)});
        }
        let detail_padding = Inset {
            left: safe_area_insets.left + 12.0,
            right: safe_area_insets.right + 16.0,
            top: 4.0,
            bottom: 4.0,
        };
        let mut detail = self.ui.widget(cx, ids!(profile_back_bar));
        script_apply_eval!(cx, detail, {padding: #(detail_padding)});
        let side_padding = Inset {
            left: safe_area_insets.left,
            right: safe_area_insets.right,
            top: 0.0,
            bottom: 0.0,
        };
        for id in [
            id!(page_notes),
            id!(page_library),
            id!(page_chat),
            id!(page_skills),
        ] {
            let mut page = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, page, {padding: #(side_padding)});
        }
        let scroll_padding = Inset {
            left: safe_area_insets.left + 24.0,
            right: safe_area_insets.right + 24.0,
            top: 24.0,
            bottom: 24.0,
        };
        let mut statistics_page = self.ui.widget(cx, ids!(page_statistics));
        script_apply_eval!(cx, statistics_page, {padding: #(scroll_padding)});
        self.sync_themes_page_layout(cx);
        self.sync_vocab_review_stage_layout(cx);
        let vocab_padding = if compact {
            Inset {
                left: safe_area_insets.left + 16.0,
                right: safe_area_insets.right + 16.0,
                top: 14.0,
                bottom: 8.0,
            }
        } else {
            scroll_padding
        };
        let mut vocab_page = self.ui.widget(cx, ids!(page_vocab));
        script_apply_eval!(cx, vocab_page, {padding: #(vocab_padding)});
        self.sync_settings_page_layout(cx);
        let reader_safe_padding = Inset {
            left: safe_area_insets.left,
            right: safe_area_insets.right,
            top: 0.0,
            bottom: safe_area_insets.bottom,
        };
        let mut reader_surface = self.ui.widget(cx, ids!(reader_surface));
        script_apply_eval!(cx, reader_surface, {padding: #(reader_safe_padding)});
        let modal_max_width =
            (size.x - safe_area_insets.left - safe_area_insets.right - 24.0).max(240.0);
        for (modal_id, preferred) in [
            (id!(library_tag_modal), 360.0),
            (id!(library_delete_modal), 380.0),
            (id!(library_rename_modal), 400.0),
        ] {
            let width = modal_max_width.min(preferred);
            let mut content = self.ui.widget(cx, &[modal_id, id!(content)]);
            script_apply_eval!(cx, content, {width: #(width)});
        }
        self.sync_keyboard_spacer(cx);
        self.sync_reader_panel_layout(cx);
        self.ui.redraw(cx);
        true
    }

    pub(in crate::app) fn sync_settings_page_layout(&self, cx: &mut Cx) {
        let size = if self.nav.responsive_window_size.x > 0.0 {
            self.nav.responsive_window_size
        } else {
            cx.display_context.screen_size
        };
        if size.x <= 0.0 {
            return;
        }
        let safe = self.nav.safe_area_insets;
        let usable_width = (size.x - safe.left - safe.right).max(240.0);
        let layout = settings_option_row_layout(
            usable_width,
            self.nav.compact_layout,
            app_language() == AppLanguage::English,
        );
        let settings_padding = Inset {
            left: safe.left + layout.page_pad_x,
            right: safe.right + layout.page_pad_x,
            top: if self.nav.compact_layout { 16.0 } else { 24.0 },
            bottom: 24.0,
        };
        let mut settings_page = self.ui.widget(cx, ids!(page_settings));
        script_apply_eval!(cx, settings_page, {padding: #(settings_padding)});
        let section_top = if self.nav.compact_layout { 14.0 } else { 18.0 };
        let section_padding = Inset {
            left: 0.0,
            right: 0.0,
            top: section_top,
            bottom: 8.0,
        };
        for card_id in [
            id!(settings_reading_card),
            id!(settings_annotations_card),
            id!(settings_ai_card),
        ] {
            let mut card = self.ui.widget(cx, &[card_id]);
            script_apply_eval!(cx, card, {padding: #(section_padding)});
        }

        if let Some(mut row) = self
            .ui
            .widget(cx, ids!(reader_turn_mode_row))
            .borrow_mut::<View>()
        {
            row.layout.flow = if layout.stack_label {
                Flow::Down
            } else {
                Flow::right()
            };
            row.layout.spacing = layout.row_spacing;
            row.layout.align = if layout.stack_label {
                Align { x: 0.0, y: 0.0 }
            } else {
                Align { x: 0.0, y: 0.5 }
            };
        }
        if let Some(mut group) = self
            .ui
            .widget(cx, ids!(reader_turn_mode_options))
            .borrow_mut::<View>()
        {
            group.layout.flow = Flow::right();
            group.layout.spacing = layout.option_spacing;
            group.layout.align = Align { x: 0.0, y: 0.5 };
        }
        for row_id in [
            id!(language_row),
            id!(theme_row),
            id!(active_theme_row),
            id!(reader_columns_row),
            id!(line_spacing_row),
        ] {
            if let Some(mut row) = self.ui.widget(cx, &[row_id]).borrow_mut::<View>() {
                row.layout.spacing = layout.row_spacing;
            }
        }
        for label_id in [
            id!(language_label),
            id!(english_level_label),
            id!(theme_label),
            id!(active_theme_label),
            id!(reader_turn_mode_label),
            id!(reader_columns_label),
            id!(font_family_label),
            id!(line_spacing_label),
            id!(font_size_title),
            id!(gloss_size_title),
        ] {
            if let Some(mut label) = self.ui.label(cx, &[label_id]).borrow_mut() {
                label.draw_text.text_style.font_size = layout.font_size;
            }
        }
        let tab_padding = Inset {
            left: layout.tab_pad_x,
            right: layout.tab_pad_x,
            top: layout.tab_pad_y,
            bottom: layout.tab_pad_y,
        };
        for tab_id in [
            id!(language_chinese),
            id!(language_english),
            id!(theme_dark),
            id!(theme_light),
            id!(reader_turn_curl),
            id!(reader_turn_slide),
            id!(reader_turn_scroll),
            id!(reader_columns_one),
            id!(reader_columns_two),
            id!(reader_columns_auto),
            id!(reader_spacing_default),
            id!(reader_spacing_comfortable),
            id!(reader_spacing_relaxed),
        ] {
            let mut tab = self.ui.widget(cx, &[tab_id]);
            script_apply_eval!(cx, tab, {
                padding: #(tab_padding)
                draw_text +: { text_style +: { font_size: #(layout.font_size) } }
            });
        }
    }

    pub(in crate::app) fn text_input_has_focus(&self, cx: &Cx) -> bool {
        [
            ids!(note_extra),
            ids!(selection_ai_input),
            ids!(reader_chat_input),
            ids!(chat_input),
            ids!(ai_endpoint),
            ids!(ai_model),
            ids!(ai_api_key),
            ids!(local_ai_binary),
            ids!(local_ai_model_path),
            ids!(local_ai_port),
            ids!(local_ai_context),
            ids!(local_ai_threads),
            ids!(local_ai_gpu_layers),
            ids!(skill_name_input),
            ids!(skill_content_input),
            ids!(vocab_search),
            ids!(library_tag_input),
            ids!(theme_hex_input),
            ids!(theme_name_input),
        ]
        .into_iter()
        .any(|path| self.ui.text_input(cx, path).key_focus(cx))
    }

    pub(in crate::app) fn handle_db_action(&mut self, cx: &mut Cx, db_action: &DbAction) {
        match db_action {
            DbAction::Ready {
                vocab_count,
                known_count,
                reader_settings,
                themes,
                active_theme_id,
            } => {
                if let Some(elapsed) = startup_elapsed_ms() {
                    ::log::info!("Startup: database and settings ready in {elapsed}ms");
                }
                self.project_db_ready_status(cx, *vocab_count, *known_count);
                self.apply_reader_settings(cx, reader_settings.clone());
                self.init_themes_from_db(
                    cx,
                    themes.clone(),
                    active_theme_id.clone(),
                    reader_settings.background,
                );
                spawn_load_shelf();
                spawn_load_ai_state();
                spawn_load_skills();
                spawn_load_local_ai_settings();
                spawn_load_vocab();
            }
            DbAction::Failed(e) => {
                let status = if app_language() == AppLanguage::English {
                    format!("Database failed:\n{e}")
                } else {
                    format!("数据库失败:\n{e}")
                };
                self.ui.widget(cx, ids!(db_status)).set_visible(cx, true);
                self.ui.label(cx, ids!(db_status)).set_text(cx, &status);
            }
        }
    }

    pub(in crate::app) fn handle_all_notes_action(
        &mut self,
        cx: &mut Cx,
        notes_action: &AllNotesAction,
    ) {
        match notes_action {
            AllNotesAction::Loaded(notes) => {
                *ALL_NOTES.write().unwrap() = notes.clone();
                self.sync_all_notes_status(cx);
                self.ui
                    .widget(cx, ids!(all_notes_list))
                    .portal_list(cx, ids!(list))
                    .set_first_id_and_scroll(0, 0.0);
                self.ui.widget(cx, ids!(all_notes_list)).redraw(cx);
            }
            AllNotesAction::Error(error) => self
                .ui
                .label(cx, ids!(all_notes_status))
                .set_text(cx, error),
        }
    }

    pub(in crate::app) fn handle_navigation_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(nav_reader)).clicked(actions) {
            if let Some(book) = Self::reading_home_book() {
                self.library.pending_last_read_open = false;
                if CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|current| current.id == book.id)
                {
                    self.activate_page(cx, AppPage::Reader);
                    self.start_reading_timer();
                } else {
                    self.open_book_for_reading(cx, book);
                }
            } else {
                self.library.pending_last_read_open = !self.library.shelf_ready;
                self.activate_page(cx, AppPage::ReadingHome);
            }
        }
        if controls
            .button(cx, ids!(mobile_nav_reader))
            .clicked(actions)
        {
            self.activate_page(cx, AppPage::ReadingHome);
        }
        if controls.button(cx, ids!(reading_continue)).clicked(actions) {
            if let Some(book) = Self::reading_home_book() {
                if CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|current| current.id == book.id)
                {
                    self.activate_page(cx, AppPage::Reader);
                    self.start_reading_timer();
                } else {
                    self.open_book_for_reading(cx, book);
                }
            } else {
                self.activate_page(cx, AppPage::Library);
                self.refresh_shelf_projection(cx);
            }
        }
        if controls
            .button(cx, ids!(mobile_nav_profile))
            .clicked(actions)
            || controls.button(cx, ids!(profile_back)).clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, true);
            } else {
                spawn_load_statistics();
            }
            self.activate_page(cx, AppPage::Profile);
        }
        if controls
            .widget(cx, ids!(profile_notes))
            .button(cx, ids!(metric_button))
            .clicked(actions)
        {
            self.activate_page(cx, AppPage::Notes);
            controls
                .label(cx, ids!(all_notes_status))
                .set_text(cx, localized("正在读取笔记…", "Loading notes…"));
            spawn_load_all_notes();
        }
        for (id, filter) in [
            (id!(profile_reading), READING_FILTER),
            (id!(profile_completed), COMPLETED_FILTER),
        ] {
            if controls
                .widget(cx, &[id])
                .button(cx, ids!(metric_button))
                .clicked(actions)
            {
                self.library.tag_filter = Some(filter.to_string());
                self.activate_page(cx, AppPage::Library);
                self.refresh_shelf_projection(cx);
            }
        }
        if controls.button(cx, ids!(nav_chat)).clicked(actions)
            || controls.button(cx, ids!(profile_chat)).clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
            }
            self.activate_page(cx, AppPage::Chat);
        }
        if controls.button(cx, ids!(nav_skills)).clicked(actions)
            || controls.button(cx, ids!(profile_skills)).clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
            }
            self.activate_page(cx, AppPage::Skills);
        }
        if controls.button(cx, ids!(nav_themes)).clicked(actions)
            || controls.button(cx, ids!(profile_themes)).clicked(actions)
            || controls
                .button(cx, ids!(settings_open_themes))
                .clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
            }
            self.activate_page(cx, AppPage::Themes);
        }
        if controls.button(cx, ids!(nav_vocab)).clicked(actions)
            || controls.button(cx, ids!(mobile_nav_vocab)).clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
            }
            self.activate_page(cx, AppPage::Vocab);
            spawn_load_vocab();
        }
        if controls.button(cx, ids!(nav_statistics)).clicked(actions)
            || controls
                .widget(cx, ids!(profile_duration))
                .button(cx, ids!(metric_button))
                .clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, true);
            } else {
                spawn_load_statistics();
            }
            self.activate_page(cx, AppPage::Statistics);
            controls
                .label(cx, ids!(statistics_status))
                .set_text(cx, localized("正在更新统计数据…", "Updating statistics…"));
        }
        if controls.button(cx, ids!(nav_settings)).clicked(actions)
            || controls.button(cx, ids!(profile_settings)).clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
            }
            self.activate_page(cx, AppPage::Settings);
        }
        if controls
            .button(cx, ids!(statistics_refresh))
            .clicked(actions)
        {
            controls
                .label(cx, ids!(statistics_status))
                .set_text(cx, localized("正在更新统计数据…", "Updating statistics…"));
            spawn_load_statistics();
        }
    }
}
