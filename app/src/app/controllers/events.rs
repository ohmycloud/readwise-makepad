//! `AppMain` implementation: Splash registration and structured top-level event pipeline.

use crate::app::*;

impl App {
    fn handle_pending_next_frames(&mut self, cx: &mut Cx, event: &Event) {
        if self
            .overlays
            .selection_popup_layout_frame
            .as_ref()
            .and_then(|frame| frame.is_event(event))
            .is_some()
        {
            self.overlays.selection_popup_layout_frame = None;
            self.ui.widget(cx, ids!(sel_bar)).redraw(cx);
        }
        if self
            .reader
            .code_refresh_frame
            .as_ref()
            .and_then(|frame| frame.is_event(event))
            .is_some()
        {
            self.reader.code_refresh_frame = None;
            if self.nav.on_reader_page {
                if let Some(mut reader) = self
                    .ui
                    .widget(cx, ids!(chapter_list))
                    .borrow_mut::<ChapterList>()
                {
                    reader.redraw_visible_code_views(cx);
                }
            }
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        if self
            .library
            .import_picker_frame
            .as_ref()
            .and_then(|frame| frame.is_event(event))
            .is_some()
        {
            self.library.import_picker_frame = None;
            if let Err(error) = crate::desktop_import::open_epub_picker(
                localized("导入 EPUB / PDF", "Import EPUB / PDF"),
                localized("导入", "Import"),
            ) {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Could not open the file picker: {error}")
                    } else {
                        format!("无法打开文件选择器：{error}")
                    },
                );
            }
        }
    }

    /// Intercepts pointer/escape/back events belonging to active floating overlays.
    /// Returns `None` if the event was consumed, or `Some(card_captures_pointer)` to continue.
    fn handle_overlay_pointer_interception(&mut self, cx: &mut Cx, event: &Event) -> Option<bool> {
        // The Zen paper vocabulary review stage owns keyboard & back input while open.
        // Intercepting before `self.ui.handle_event` ensures Space/Enter/1-4 never
        // trigger a previously focused button underneath (such as `vocab_start_review`).
        if self.vocab.is_review_stage_open() {
            if event.back_pressed() {
                self.finish_vocab_review(cx, "");
                return None;
            }
            match event {
                Event::KeyDown(ke) if self.handle_vocab_review_key_down(cx, ke) => {
                    return None;
                }
                Event::KeyUp(ke)
                    if !ke.modifiers.logo
                        && !ke.modifiers.control
                        && !ke.modifiers.alt
                        && matches!(
                            ke.key_code,
                            KeyCode::Space
                                | KeyCode::ReturnKey
                                | KeyCode::Escape
                                | KeyCode::Key1
                                | KeyCode::Key2
                                | KeyCode::Key3
                                | KeyCode::Key4
                                | KeyCode::KeyP
                                | KeyCode::KeyS
                                | KeyCode::KeyE
                        ) =>
                {
                    return None;
                }
                _ => {}
            }
        }
        // The word card owns pointer input while open. A press outside closes
        // it immediately; a press inside must not start selection underneath.
        let word_card_press = match event {
            Event::MouseDown(e) => Some(e.abs),
            Event::TouchUpdate(e) => e
                .touches
                .iter()
                .find(|touch| touch.state == TouchState::Start)
                .map(|touch| touch.abs),
            _ => None,
        };
        if self.overlays.word_card_anchor.is_some()
            && (matches!(event, Event::KeyDown(key) if key.key_code == KeyCode::Escape)
                || event.back_pressed())
        {
            self.close_word_card(cx);
            return None;
        }
        let card_captures_pointer = if self.overlays.word_card_anchor.is_some() {
            if let Some(abs) = word_card_press {
                let card_rect =
                    current_clipped_rect(cx, self.ui.widget(cx, ids!(word_card)).area());
                if !card_rect.contains(abs) {
                    let continue_double_tap = self.nav.on_reader_page
                        && self
                            .ui
                            .widget(cx, ids!(chapter_list))
                            .borrow::<ChapterList>()
                            .is_some_and(|reader| reader.would_begin_double_tap(cx, event));
                    self.close_word_card(cx);
                    if !continue_double_tap {
                        return None;
                    }
                    false
                } else {
                    true
                }
            } else if let Event::Scroll(scroll) = event {
                // Wheel input has its own hit test. The press capture is
                // deliberately cleared on release and cannot describe it.
                current_clipped_rect(cx, self.ui.widget(cx, ids!(word_card)).area())
                    .contains(scroll.abs)
            } else {
                SELECTION_POPUP_POINTER.load(Ordering::Relaxed)
            }
        } else {
            false
        };
        // Dismiss from the window-level owner, not only the shelf body's
        // transparent overlay. Consume this press so it cannot open a book or
        // activate a control underneath the disappearing menu.
        if self.library.action_book_id.is_some() {
            let press = match event {
                Event::MouseDown(e) => Some(e.abs),
                Event::TouchUpdate(e) => e
                    .touches
                    .iter()
                    .find(|touch| touch.state == TouchState::Start)
                    .map(|touch| touch.abs),
                _ => None,
            };
            if let Some(abs) = press {
                let menu =
                    current_clipped_rect(cx, self.ui.widget(cx, ids!(library_action_menu)).area());
                if !menu.contains(abs) {
                    self.close_library_action_menu(cx);
                    return None;
                }
            }
        }
        if self.library.action_book_id.is_some()
            && (matches!(event, Event::KeyDown(key) if key.key_code == KeyCode::Escape)
                || event.back_pressed())
        {
            self.close_library_action_menu(cx);
            return None;
        }
        if matches!(
            event,
            Event::LiveEdit | Event::ScriptReapply | Event::WindowGeomChange(_)
        ) {
            self.close_reader_customise_dropdowns(cx);
        }
        if self.customise.open_dropdown == Some(id!(reader_customise_font_choice))
            && self
                .ui
                .widget(cx, ids!(reader_customise_font_menu))
                .visible()
        {
            if matches!(event, Event::KeyDown(key) if key.key_code == KeyCode::Escape)
                || event.back_pressed()
            {
                self.close_reader_customise_dropdowns(cx);
                return None;
            }
            if let Event::Scroll(scroll) = event {
                let menu = current_clipped_rect(
                    cx,
                    self.ui.widget(cx, ids!(reader_customise_font_menu)).area(),
                );
                let trigger = current_clipped_rect(
                    cx,
                    self.ui
                        .widget(cx, ids!(reader_customise_font_choice))
                        .area(),
                );
                if scroll.scroll.length() >= 2.0
                    && menu.size.x > 0.0
                    && !menu.contains(scroll.abs)
                    && !trigger.contains(scroll.abs)
                {
                    self.close_reader_customise_dropdowns(cx);
                    return None;
                }
            }
        }
        if self.overlays.selection_more_open && self.overlays.selection_popup_anchor.is_some() {
            if matches!(event, Event::KeyDown(key) if key.key_code == KeyCode::Escape)
                || event.back_pressed()
            {
                self.overlays.selection_more_open = false;
                self.relayout_selection_popup(cx);
                return None;
            }
            if let Event::MouseDown(e) = event {
                let menu =
                    current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_more)).area());
                let toolbar =
                    current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_popup)).area());
                if !menu.contains(e.abs) && !toolbar.contains(e.abs) {
                    self.overlays.selection_more_open = false;
                    self.relayout_selection_popup(cx);
                    return None;
                }
            }
            if let Event::TouchUpdate(e) = event {
                if let Some(touch) = e
                    .touches
                    .iter()
                    .find(|touch| touch.state == TouchState::Start)
                {
                    let menu =
                        current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_more)).area());
                    let toolbar =
                        current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_popup)).area());
                    if !menu.contains(touch.abs) && !toolbar.contains(touch.abs) {
                        self.overlays.selection_more_open = false;
                        self.relayout_selection_popup(cx);
                        return None;
                    }
                }
            }
        }
        if self.overlays.selection_ai_open
            && self.overlays.selection_popup_anchor.is_some()
            && (matches!(event, Event::KeyDown(key) if key.key_code == KeyCode::Escape)
                || event.back_pressed())
        {
            self.overlays.selection_ai_open = false;
            self.relayout_selection_popup(cx);
            cx.set_key_focus(Area::Empty);
            return None;
        }
        Some(card_captures_pointer)
    }

    /// Handles pointer/scroll capture on reader overlays and Android/system back navigation.
    /// Returns `true` if the event was consumed.
    fn handle_reader_pointer_and_back_navigation(
        &mut self,
        cx: &mut Cx,
        event: &Event,
        card_captures_pointer: bool,
    ) -> bool {
        let pointer_start = match event {
            Event::MouseDown(e) => Some(e.abs),
            Event::TouchUpdate(e) => e
                .touches
                .iter()
                .find(|touch| touch.state == TouchState::Start)
                .map(|touch| touch.abs),
            _ => None,
        };
        if let Some(abs) = pointer_start {
            if self.dismiss_reader_customise_dropdowns_outside(cx, abs) {
                return true;
            }
        }
        if self.nav.on_reader_page
            && (self.reader.toc_open
                || self.reader.bookmarks_open
                || self.reader.note_open
                || self.reader.search_open)
        {
            if matches!(event, Event::KeyDown(key) if key.key_code == KeyCode::Escape)
                || event.back_pressed()
            {
                self.close_reader_info_popup(cx);
                return true;
            }
            if let Some(abs) = pointer_start {
                let panel_id = if self.reader.toc_open {
                    id!(toc_panel)
                } else if self.reader.bookmarks_open {
                    id!(reader_bookmarks_panel)
                } else if self.reader.search_open {
                    id!(reader_search_panel)
                } else {
                    id!(note_panel)
                };
                let panel = current_clipped_rect(cx, self.ui.widget(cx, &[panel_id]).area());
                if !panel.contains(abs) {
                    let toolbar_id = if self.ui.widget(cx, ids!(reader_titlebar)).visible() {
                        id!(reader_titlebar)
                    } else {
                        id!(header)
                    };
                    let header = current_clipped_rect(cx, self.ui.widget(cx, &[toolbar_id]).area());
                    let info_trigger = header.contains(abs)
                        && [
                            id!(toc_btn),
                            id!(reader_bookmarks_btn),
                            id!(notes_btn),
                            id!(titlebar_toc_btn),
                            id!(titlebar_bookmarks_btn),
                            id!(titlebar_notes_btn),
                            id!(reader_search_btn),
                            id!(titlebar_search_btn),
                        ]
                        .into_iter()
                        .any(|id| {
                            current_clipped_rect(cx, self.ui.widget(cx, &[id]).area()).contains(abs)
                        });
                    if !info_trigger {
                        self.close_reader_info_popup(cx);
                        if !header.contains(abs) {
                            return true;
                        }
                    }
                }
            }
        }
        if event.back_pressed() {
            if self.nav.on_reader_page && self.reader.ai_open {
                self.set_reader_ai_visible(cx, false);
                return true;
            }
            if self.nav.on_reader_page
                && (self.overlays.selection_popup_anchor.is_some()
                    || SEL_RANGE.read().unwrap().is_some())
            {
                self.clear_reader_selection(cx);
                self.ui.widget(cx, ids!(page_reader)).redraw(cx);
                return true;
            }
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
                self.activate_page(cx, AppPage::Library);
                self.refresh_shelf_projection(cx);
                return true;
            }
            if self.nav.compact_layout
                && matches!(
                    self.nav.active_page,
                    AppPage::Chat
                        | AppPage::Skills
                        | AppPage::Statistics
                        | AppPage::Settings
                        | AppPage::Notes
                )
            {
                self.activate_page(cx, AppPage::Profile);
                return true;
            }
        }
        if let Some(abs) = pointer_start {
            let selection_popup_open = self.nav.on_reader_page
                && self.overlays.selection_popup_anchor.is_some()
                && self.ui.widget(cx, ids!(sel_bar)).visible();
            let selection_exists = SEL_RANGE.read().unwrap().is_some();
            let popup_captures_pointer = selection_popup_captures_pointer(
                selection_popup_open,
                selection_exists,
                || current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_popup)).area()),
                abs,
            );
            let menu_captures_pointer = selection_popup_open
                && self.overlays.selection_more_open
                && current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_more)).area())
                    .contains(abs);
            SELECTION_POPUP_POINTER.store(
                popup_captures_pointer
                    || menu_captures_pointer
                    || card_captures_pointer
                    || (self.nav.on_reader_page
                        && self.nav.compact_layout
                        && self.reader.toolbar_visible
                        && current_clipped_rect(cx, self.ui.widget(cx, ids!(header)).area())
                            .contains(abs)),
                Ordering::Relaxed,
            );
        }
        if let Event::Scroll(scroll) = event {
            let over_selection = self.overlays.selection_popup_anchor.is_some()
                && self.ui.widget(cx, ids!(sel_bar)).visible()
                && (current_clipped_rect(cx, self.ui.widget(cx, ids!(selection_popup)).area())
                    .contains(scroll.abs)
                    || (self.overlays.selection_more_open
                        && current_clipped_rect(
                            cx,
                            self.ui.widget(cx, ids!(selection_more)).area(),
                        )
                        .contains(scroll.abs)));
            SELECTION_POPUP_POINTER
                .store(over_selection || card_captures_pointer, Ordering::Relaxed);
        }
        false
    }

    fn handle_ai_network_event(&mut self, cx: &mut Cx, event: &Event) {
        let wire_outcome = self
            .ai
            .request
            .and_then(|request| inspect_ai_network_event(event, request));
        let stream_updates = if let Some(request) = self.ai.request {
            self.decode_ai_stream_event(event, request)
        } else {
            Vec::new()
        };
        if let Some(outcome) = wire_outcome {
            match outcome {
                AiWireOutcome::NonStreamComplete(text) => {
                    if let Some(request_id) = self.ai.request {
                        if let Some(backend) = &mut self.ai.backend {
                            backend.cancel_request(cx, request_id);
                        }
                    }
                    self.finish_chat(cx, text);
                }
                AiWireOutcome::Failure(error) => self.fail_chat(cx, error),
            }
        } else {
            let mut stream_failure = None;
            let mut stream_text = String::new();
            let mut reasoning_started = false;
            let mut stream_done = false;
            for update in stream_updates {
                match update {
                    AiSseUpdate::ReasoningStarted => {
                        reasoning_started = true;
                    }
                    AiSseUpdate::Text(text) => {
                        stream_text.push_str(&text);
                    }
                    AiSseUpdate::Done => {
                        stream_done = true;
                    }
                    AiSseUpdate::Failure(error) => {
                        stream_failure.get_or_insert(error);
                    }
                }
            }
            if !stream_text.is_empty() {
                {
                    let mut data = CHAT_DATA.write().unwrap();
                    data.streaming_text.push_str(&stream_text);
                    data.streaming_revision = data.streaming_revision.wrapping_add(1);
                }
                self.set_chat_status(cx, tr("outputting_answer"));
                self.redraw_chat(cx);
            } else if reasoning_started {
                self.set_chat_status(cx, tr("model_thinking"));
            }
            if let Some(error) = stream_failure {
                self.fail_chat(cx, error);
            } else if stream_done && self.ai.request.is_some() {
                let has_text = !CHAT_DATA.read().unwrap().streaming_text.is_empty();
                if has_text {
                    self.finish_chat(cx, String::new());
                } else {
                    let error = if self.ai.stream.saw_reasoning {
                        localized(
                            "模型完成了思考，但没有返回可显示的正文（可能达到输出上限）",
                            "The model finished reasoning but returned no visible answer (it may have reached the output limit)",
                        )
                    } else {
                        localized(
                            "服务端完成了请求，但没有返回文本",
                            "The server completed the request but returned no text",
                        )
                    };
                    self.fail_chat(cx, error.to_string());
                }
            }
        }
    }

    fn handle_window_and_system_event(&mut self, cx: &mut Cx, event: &Event) {
        match event {
            Event::LiveEdit | Event::ScriptReapply => self.restore_after_script_reload(cx),
            Event::Startup => {
                let _ = APP_STARTED_AT.set(Instant::now());
                #[cfg(target_os = "ios")]
                crate::ios_scene::install_keyboard_workarounds();
                #[cfg(target_os = "macos")]
                crate::desktop_window::ensure_reader_minimum_content_width(
                    DESKTOP_MIN_WINDOW_WIDTH,
                );
                self.update_responsive_layout(
                    cx,
                    cx.display_context.screen_size,
                    cx.display_context.safe_area_insets,
                );
                if cfg!(any(target_os = "android", target_os = "ios")) {
                    self.ui.label(cx, ids!(library_hint)).set_text(
                        cx,
                        localized(
                            "点击“导入书籍”，从系统文件选择器中选择 EPUB / PDF。",
                            "Choose Import books to select EPUB / PDF files from the system picker.",
                        ),
                    );
                    self.ui.label(cx, ids!(library_empty_hint)).set_text(
                        cx,
                        localized(
                            "点击右上角“导入书籍”添加 EPUB / PDF",
                            "Choose Import books in the top-right corner to add EPUB / PDF",
                        ),
                    );
                }
                spawn_db_init(cx.get_data_dir().map(std::path::PathBuf::from));
            }
            Event::WindowGeomChange(event) => {
                #[cfg(target_os = "macos")]
                {
                    let main_window = self.ui.window(cx, ids!(main_window));
                    if main_window.window_id() == Some(event.window_id) {
                        crate::desktop_window::ensure_reader_minimum_content_width(
                            DESKTOP_MIN_WINDOW_WIDTH,
                        );
                    }
                }
                if CURRENT_BOOK.read().unwrap().is_some() {
                    self.reader.pending_pagination_layout = true;
                }
                if self.overlays.selection_popup_anchor.is_some() {
                    self.overlays.pending_selection_popup_layout = true;
                }
                if self.overlays.word_card_anchor.is_some() {
                    self.overlays.pending_word_card_layout = true;
                }
                if self.library.action_anchor.is_some() {
                    self.library.pending_action_layout = true;
                }
                let responsive_changed = self.update_responsive_layout(
                    cx,
                    event.new_geom.inner_size,
                    event.new_geom.safe_area_insets,
                );
                let restore_mobile_geometry = cfg!(any(target_os = "android", target_os = "ios"))
                    && (responsive_changed
                        || screen_orientation_changed(
                            event.old_geom.inner_size,
                            event.new_geom.inner_size,
                        ));
                if restore_mobile_geometry {
                    self.nav.pending_ui_projection_after_draw = true;
                    self.ui.redraw(cx);
                }
            }
            Event::VirtualKeyboard(event) => self.handle_virtual_keyboard(cx, event),
            Event::KeyDown(ke) => self.handle_reader_key(cx, ke),
            Event::MouseMove(event) if self.nav.on_reader_page && !self.nav.compact_layout => {
                let (toolbar_id, toolbar_height) =
                    if self.ui.widget(cx, ids!(reader_titlebar)).visible() {
                        (id!(reader_titlebar), 36.0)
                    } else {
                        (id!(header), 54.0)
                    };
                let header = current_clipped_rect(cx, self.ui.widget(cx, &[toolbar_id]).area());
                // The caption view can retain a stale Area after a theme
                // reapply. Its top strip is still the toolbar hover target.
                let over_header = if header.size.y > 0.0 {
                    header.contains(event.abs)
                } else {
                    event.abs.y >= 0.0 && event.abs.y <= toolbar_height
                };
                let visible = over_header
                    || self.customise.draft.is_some()
                    || self.reader.toc_open
                    || self.reader.bookmarks_open
                    || self.reader.note_open
                    || self.reader.search_open;
                if visible != self.reader.toolbar_visible {
                    self.set_reader_toolbar_visible(cx, visible);
                }
            }
            // 拖入悬停：声明接受拷贝，否则系统不触发 Drop。
            Event::Drag(de) => {
                if de.items.iter().any(is_book_item) {
                    *de.response.lock().unwrap() = DragResponse::Copy;
                }
            }
            // 松手放下：收集 epub 路径后台导入。
            Event::Drop(de) => {
                let paths: Vec<String> = de
                    .items
                    .iter()
                    .filter_map(|it| match it {
                        DragItem::FilePath { path, .. } if is_book_path(path) => {
                            Some(percent_decode_path(path))
                        }
                        _ => None,
                    })
                    .collect();
                if !paths.is_empty() {
                    spawn_import(paths, false);
                }
            }
            _ => {}
        }
    }

    fn dispatch_ui_and_finalize(
        &mut self,
        cx: &mut Cx,
        event: &Event,
        reader_swipe: Option<ReaderSwipeDirection>,
    ) {
        self.match_event(cx, event);
        if self.customise.draft.is_some() && self.customise.tab == ReaderSettingsTab::Text {
            let id = if self
                .ui
                .widget(cx, ids!(reader_customise_font_menu))
                .visible()
            {
                id!(reader_customise_font_menu)
            } else {
                id!(reader_customise_font_choice)
            };
            let rect = current_clipped_rect(cx, self.ui.widget(cx, &[id]).area());
            self.customise.font_tap.track(event, rect);
        } else {
            self.customise.font_tap.cancel();
        }
        let suppress_phantom_click = self
            .nav
            .trackpad_guard
            .observe_event_for_phantom_click(event);
        if suppress_phantom_click {
            // Still forward MouseUp so every widget clears its finger capture
            // and pressed visual state, while dropping phantom click actions.
            let mut actions = cx.capture_actions(|cx| {
                self.ui.handle_event(cx, event, &mut Scope::empty());
            });
            actions.retain(|action| {
                !action.as_widget_action().is_some_and(|action| {
                    matches!(action.cast(), ViewAction::FingerUp(_))
                        || matches!(action.cast(), ButtonAction::Clicked(_))
                })
            });
            cx.extend_actions(actions);
        } else {
            self.ui.handle_event(cx, event, &mut Scope::empty());
        }
        if matches!(event, Event::Draw(_) | Event::WindowGeomChange(_)) {
            self.sync_reader_toolbar_placement(cx);
            if self.customise.draft.is_some() {
                self.sync_reader_customise_anchor(cx);
            }
        }
        if let Event::WindowDragQuery(query) = event {
            // Makepad treats the whole caption bar as a window drag target.
            // The button groups disappear when the toolbar is idle, so their
            // Areas can be empty when the drag query arrives. Their enclosing
            // slots stay laid out and keep clicks out of titlebar drag handling.
            if self.nav.on_reader_page
                && self.ui.widget(cx, ids!(reader_titlebar)).visible()
                && [id!(reader_titlebar_left), id!(reader_titlebar_right)]
                    .into_iter()
                    .any(|id| {
                        current_clipped_rect(cx, self.ui.widget(cx, &[id]).area())
                            .contains(query.abs)
                    })
            {
                query.response.set(WindowDragQueryResponse::Client);
            }
        }
        if matches!(event, Event::Draw(_)) {
            self.finish_toc_first_draw(cx);
            if self.nav.on_reader_page {
                self.load_reader_font(cx, *READER_FONT.read().unwrap(), false);
            }
            if self.customise.pending_preview_after_draw {
                self.customise.pending_preview_after_draw = false;
                if self.customise.draft.is_some() {
                    self.load_reader_font(cx, self.customise.draft.as_ref().unwrap().font, true);
                    self.sync_reader_customise_controls(cx);
                }
            }
            if self.nav.pending_ui_projection_after_draw {
                self.nav.pending_ui_projection_after_draw = false;
                self.restore_projected_ui_after_draw(cx);
            }
            self.resolve_reader_pagination_layout_after_draw(cx);
            if self.overlays.pending_selection_popup_layout {
                self.overlays.pending_selection_popup_layout = false;
                if self.position_selection_popup(cx, true) {
                    // Apply the measured position in a fresh frame. Updating
                    // a cached draw list after Draw leaves its pixels behind.
                    self.overlays.selection_popup_layout_frame = Some(cx.new_next_frame());
                }
            }
            if self.overlays.pending_word_card_layout {
                self.overlays.pending_word_card_layout = false;
                if self.position_word_card(cx) {
                    self.ui.redraw(cx);
                }
            }
            if self.library.pending_action_layout {
                self.library.pending_action_layout = false;
                if self.position_library_action_menu(cx, true) {
                    self.ui.redraw(cx);
                }
            }
        }
        if let Some(direction) = reader_swipe {
            let selection_is_clear =
                SEL_RANGE.read().unwrap().is_none() && SELECTED_TEXT.read().unwrap().is_empty();
            if !self.nav.virtual_keyboard_open
                && self.nav.on_reader_page
                && !self.reader.toc_open
                && !self.reader.note_open
                && !self.reader.ai_open
                && selection_is_clear
            {
                self.page_scroll(cx, direction == ReaderSwipeDirection::Next);
            }
        }
        if matches!(event, Event::MouseUp(_))
            || matches!(event, Event::TouchUpdate(e) if e.touches.iter().any(|t| t.state == TouchState::Stop))
        {
            SELECTION_POPUP_POINTER.store(false, Ordering::Relaxed);
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        palette::register_theme_mod(vm);
        makepad_widgets::widgets_mod(vm);
        makepad_code_editor::script_mod(vm);
        crate::shelf_list::script_mod(vm);
        crate::reader_scroll_bar::script_mod(vm);
        crate::reader_list::script_mod(vm);
        crate::ruby_word::script_mod(vm);
        crate::reader_hit::script_mod(vm);
        crate::reader_math::script_mod(vm);
        crate::reader_inline_code::script_mod(vm);
        crate::reader_paragraph::script_mod(vm);
        crate::reader_link::script_mod(vm);
        crate::chapter_image::script_mod(vm);
        crate::reader_page_turn::script_mod(vm);
        crate::mark_span::script_mod(vm);
        crate::settings_swatch::script_mod(vm);
        crate::reader_selection::script_mod(vm);
        crate::reader_settings_panel::script_mod(vm);
        widgets::script_mod(vm);
        ui::register_and_build(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        self.handle_pending_next_frames(cx, event);
        let Some(card_captures_pointer) = self.handle_overlay_pointer_interception(cx, event)
        else {
            return;
        };
        let reader_swipe = self.track_reader_swipe(cx, event);
        if self.handle_reader_pointer_and_back_navigation(cx, event, card_captures_pointer) {
            return;
        }
        self.handle_ai_network_event(cx, event);
        self.handle_window_and_system_event(cx, event);
        self.dispatch_ui_and_finalize(cx, event, reader_swipe);
    }
}
