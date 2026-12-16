//! `MatchEvent` lifecycle hooks and central action routing dispatcher.
//!
//! Keeps fast-path passive guards and typed async notice routing before any
//! widget tree projection (`AppUiIndex`), then delegates to per-domain handlers.

use crate::app::*;

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        crate::reader_word::warm_up();
        self.nav.app_in_foreground = true;
        let has_current_book = requested_book_is_ready();
        let has_reader_context = CURRENT_ITEM.read().unwrap().is_some();
        let page =
            restored_page_after_rebuild(ACTIVE_PAGE.load(Ordering::Relaxed), has_reader_context);
        self.activate_page(cx, page);
        self.sync_reader_open_state(cx);
        self.refresh_shelf_projection(cx);
        if has_current_book {
            self.restore_reader_after_rebuild(cx);
            if page == AppPage::Reader {
                self.start_reading_timer();
            }
        }
    }

    fn handle_foreground(&mut self, _cx: &mut Cx) {
        self.nav.app_in_foreground = true;
        self.start_reading_timer();
    }

    fn handle_resume(&mut self, _cx: &mut Cx) {
        self.nav.app_in_foreground = true;
        self.start_reading_timer();
    }

    fn handle_background(&mut self, cx: &mut Cx) {
        self.nav.app_in_foreground = false;
        self.stop_reading_timer(cx, false);
    }

    fn handle_pause(&mut self, cx: &mut Cx) {
        self.nav.app_in_foreground = false;
        self.stop_reading_timer(cx, false);
    }

    fn handle_timer(&mut self, cx: &mut Cx, event: &TimerEvent) {
        if self.reader.progress_save_timer.is_timer(event).is_some() {
            self.reader.progress_save_timer = Timer::default();
            self.queue_reader_progress_save(cx);
        }
        if self.reader.checkpoint_timer.is_timer(event).is_some() {
            if let Some(id) = self.reader.session_id.clone() {
                spawn_checkpoint_reading_session(id);
            }
        }
        if self.ai.request.is_some() && self.ai.timeout.is_timer(event).is_some() {
            self.fail_chat(
                cx,
                localized(
                    "请求超过 60 秒仍未完成，请检查网络或接口设置",
                    "The request did not finish within 60 seconds; check the network and API settings",
                )
                .to_string(),
            );
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        if self.ai.local_session.is_some() && self.ai.local_poll_timer.is_timer(event).is_some() {
            let exit = LOCAL_AI_MANAGER
                .lock()
                .map_err(|_| "本地 AI 进程状态锁已损坏".to_string())
                .and_then(|mut manager| manager.poll_exit());
            match exit {
                Ok(Some(message)) => {
                    self.ai.local_session = None;
                    cx.stop_timer(self.ai.local_poll_timer);
                    self.ai.local_poll_timer = Timer::default();
                    self.set_local_ai_running(cx, false);
                    self.ui.label(cx, ids!(local_ai_status)).set_text(
                        cx,
                        &if app_language() == AppLanguage::English {
                            format!("{message}; chat switched back to the remote API")
                        } else {
                            format!("{message}，聊天已恢复远程 API")
                        },
                    );
                    self.configure_ai_backend(cx);
                }
                Ok(None) => {}
                Err(error) => self
                    .ui
                    .label(cx, ids!(local_ai_status))
                    .set_text(cx, &error),
            }
        }
    }

    fn handle_shutdown(&mut self, cx: &mut Cx) {
        self.library.lan_transfer = None;
        #[cfg(target_os = "ios")]
        crate::ios_scene::set_lan_transfer_active(false);
        self.flush_reader_progress(cx);
        if let Some(id) = self.reader.session_id.take() {
            if let Some(db) = DB.get() {
                let _ = db.finish_reading_session(&id);
            }
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        {
            LOCAL_AI_CANCEL.store(true, Ordering::Relaxed);
            if let Ok(mut manager) = LOCAL_AI_MANAGER.lock() {
                let _ = manager.stop();
            }
        }
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if reader_boundary_notices_only(actions) {
            for action in actions {
                self.handle_scroll_boundary(
                    cx,
                    action.downcast_ref::<ScrollBoundaryTurn>().unwrap(),
                );
            }
            return;
        }
        if self.nav.on_reader_page && reader_scroll_notices_only(actions) {
            self.handle_reader_scroll_notice(cx, actions);
            return;
        }
        if app_action_batch_is_passive(actions, self.nav.on_reader_page) {
            return;
        }
        // Save acknowledgements are delivered before the next Draw. They must
        // update their hint, not scan every unrelated control and delay paint.
        if reader_settings_notices_only(actions) {
            for action in actions {
                if let Some(notice) = action.downcast_ref::<ReaderSettingsAction>() {
                    self.handle_reader_settings_notice(cx, notice);
                }
            }
            return;
        }
        if self.customise.draft.is_some() {
            let panel = self.ui.widget(cx, ids!(reader_customise_card));
            let tabs = ReaderSettingsTab::ALL
                .map(|tab| (panel.widget(cx, &[tab.button()]).widget_uid(), tab));
            if let Some(tab) = crate::reader_settings_panel::tab_button_choice(actions, &tabs) {
                self.select_reader_settings_tab(cx, tab);
                return;
            }
            let controls = self.reader_controls();
            let mode_ids = crate::reader_settings_panel::theme_modes();
            let buttons: Vec<(WidgetUid, usize)> = mode_ids
                .iter()
                .enumerate()
                .map(|(idx, (id, _))| (controls.ui.widget(cx, &[*id]).widget_uid(), idx))
                .collect();
            let choice = crate::reader_settings_panel::theme_slot_choice(actions, &buttons);
            drop(controls);
            if let Some(slot) = choice {
                if let Some(chosen) = Self::quick_reader_themes().get(slot).cloned() {
                    self.apply_color_theme(cx, chosen, true);
                    self.sync_reader_customise_controls(cx);
                    return;
                }
            }
        }
        // A menu action can close the overlay before this action batch reaches
        // the shelf-card loop. Preserve the state from the start of the batch
        // so that the same pointer release can never open a book underneath.
        let library_action_menu_was_open = self.library.action_book_id.is_some();
        self.handle_reader_scroll_notice(cx, actions);
        for action in actions {
            if let Some(transfer) = action.downcast_ref::<LanTransferAction>() {
                self.handle_lan_transfer_action(cx, transfer);
                continue;
            }
            if action.downcast_ref::<ReaderToolbarTap>().is_some() {
                self.handle_reader_toolbar_tap(cx);
                continue;
            }
            if let Some(turn) = action.downcast_ref::<ReaderPageTurn>() {
                self.page_scroll(cx, turn.0);
                continue;
            }
            if let Some(turn) = action.downcast_ref::<ScrollBoundaryTurn>() {
                self.handle_scroll_boundary(cx, turn);
                continue;
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            if let Some(import_action) =
                action.downcast_ref::<crate::desktop_import::DesktopImportAction>()
            {
                self.handle_desktop_import_action(cx, import_action);
                continue;
            }
            #[cfg(target_os = "ios")]
            if let Some(import_action) =
                action.downcast_ref::<crate::mobile_import::IosImportAction>()
            {
                self.handle_ios_import_action(cx, import_action);
                continue;
            }
            #[cfg(target_os = "android")]
            if let Some(import_action) =
                action.downcast_ref::<crate::android_import::AndroidImportAction>()
            {
                self.handle_android_import_action(cx, import_action);
                continue;
            }
            if let Some(db_action) = action.downcast_ref::<DbAction>() {
                self.handle_db_action(cx, db_action);
                continue;
            }
            if let Some(theme_action) = action.downcast_ref::<ThemeAction>() {
                self.handle_theme_action(cx, theme_action);
                continue;
            }
            if let Some(settings_action) = action.downcast_ref::<ReaderSettingsAction>() {
                self.handle_reader_settings_notice(cx, settings_action);
                continue;
            }
            if let Some(session_action) = action.downcast_ref::<ReadingSessionAction>() {
                self.handle_reading_session_action(cx, session_action);
                continue;
            }
            if let Some(notes_action) = action.downcast_ref::<AllNotesAction>() {
                self.handle_all_notes_action(cx, notes_action);
                continue;
            }
            if let Some(statistics_action) = action.downcast_ref::<StatisticsAction>() {
                self.handle_statistics_action(cx, statistics_action);
                continue;
            }
            if let Some(skill_action) = action.downcast_ref::<SkillAction>() {
                self.handle_skill_action(cx, skill_action);
                continue;
            }
            if let Some(vocab) = action.downcast_ref::<VocabAction>() {
                self.handle_vocab_action(cx, vocab);
                continue;
            }
            if let Some(local_ai) = action.downcast_ref::<LocalAiAction>() {
                self.handle_local_ai_action(cx, local_ai);
                continue;
            }
            if let Some(ai_state) = action.downcast_ref::<AiStateAction>() {
                self.handle_ai_state_action(cx, ai_state);
                continue;
            }
            if let Some(card) = action.downcast_ref::<CardAction>() {
                self.handle_card_action(cx, card);
                continue;
            }
            if let Some(sel) = action.downcast_ref::<SelAction>() {
                self.handle_sel_action(cx, sel);
                continue;
            }
            if let Some(highlight_action) = action.downcast_ref::<HlAction>() {
                self.handle_highlight_action(cx, highlight_action);
                continue;
            }
            if let Some(note) = action.downcast_ref::<NoteAction>() {
                self.handle_note_action(cx, note);
                continue;
            }
            if let Some(ready) = action.downcast_ref::<crate::reader_math::Ready>() {
                self.handle_reader_math_ready_action(cx, ready);
                continue;
            }
            if let Some(reader) = action.downcast_ref::<ReaderAction>() {
                self.handle_reader_open_notice(cx, reader);
                continue;
            }
            if let Some(bookmark_action) = action.downcast_ref::<BookmarkAction>() {
                self.handle_bookmark_action(cx, bookmark_action);
                continue;
            }
            if let Some(search_action) = action.downcast_ref::<ReaderSearchAction>() {
                self.handle_reader_search_action(cx, search_action);
                continue;
            }
            if let Some(pagination) = action.downcast_ref::<ReaderPaginationAction>() {
                self.handle_reader_pagination_action(cx, pagination);
                continue;
            }
            if let Some(shelf) = action.downcast_ref::<ShelfAction>() {
                self.handle_shelf_action(cx, shelf);
                continue;
            }
            if let Some(widget_action) = action.as_widget_action() {
                self.handle_reader_inline_widget_action(cx, widget_action);
            }
        }
        if !app_actions_have_widgets(actions) {
            return;
        }
        // One projection-local walk, including negative lookups. Never retain
        // paragraph handles or this index across events / script reapplication.
        let mut controls = AppUiIndex::default();
        controls.begin_projection(&self.ui);
        self.handle_library_widget_actions(cx, &controls, actions, library_action_menu_was_open);
        self.handle_library_import_widget_actions(cx, &controls, actions);
        self.handle_skill_list_widget_actions(cx, &controls, actions);
        self.handle_vocab_list_widget_actions(cx, &controls, actions);
        self.handle_reader_entry_and_customise_actions(cx, &controls, actions);
        self.handle_navigation_widget_actions(cx, &controls, actions);
        self.handle_skill_editor_widget_actions(cx, &controls, actions);
        self.handle_vocab_review_widget_actions(cx, &controls, actions);
        self.handle_themes_widget_actions(cx, &controls, actions);
        self.handle_settings_page_widget_actions(cx, &controls, actions);
        self.handle_selection_widget_actions(cx, &controls, actions);
        self.handle_note_and_word_card_widget_actions(cx, &controls, actions);
        self.handle_reader_toolbar_and_panel_actions(cx, &controls, actions);
        self.handle_chat_and_ai_settings_widget_actions(cx, &controls, actions);
        if controls.button(cx, ids!(reload_button)).clicked(actions) {
            self.reload_count += 1;
            replace_paragraphs(sample_chapter::build_paragraphs(PARA_COUNT));
            let status = if app_language() == AppLanguage::English {
                format!("Rendered {} times", self.reload_count)
            } else {
                format!("已重新渲染 {} 次", self.reload_count)
            };
            controls.label(cx, ids!(status)).set_text(cx, &status);
            controls.redraw(cx);
        }
    }
}
