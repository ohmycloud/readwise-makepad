//! Active book session: open/sync, chapter navigation, scrolling/paging, reading timer,
//! keyboard shortcuts, and progress/footer projection.

use crate::app::*;

impl App {
    pub(in crate::app) fn handle_reader_open_notice(&mut self, cx: &mut Cx, reader: &ReaderAction) {
        match reader {
            ReaderAction::Opened {
                resume,
                bookmarks,
                gloss_count,
                parse_ms,
                prepare_ms,
                initial_gloss_ms,
                ..
            } => {
                let requested_id = CURRENT_ITEM
                    .read()
                    .unwrap()
                    .as_ref()
                    .map(|item| item.id.clone());
                let Some(mut book) = reader.take_opened_book(
                    OPEN_BOOK_REQUEST_ID.load(Ordering::Acquire),
                    requested_id.as_deref(),
                ) else {
                    return;
                };
                // A queued result may predate a word/annotation write. Do not
                // publish a stale reusable context, even if its request is current.
                if book
                    .source_key
                    .as_ref()
                    .is_some_and(|key| !key.current_data())
                {
                    if let Some(item) = CURRENT_ITEM.read().unwrap().clone() {
                        spawn_open_book(item, OPEN_BOOK_REQUEST_ID.load(Ordering::Acquire));
                    }
                    std::thread::spawn(move || drop(book));
                    return;
                }
                // Settings may have changed while the worker was busy.
                book.set_english_level(*ENGLISH_LEVEL.read().unwrap());
                *CURRENT_BOOK.write().unwrap() = Some(book);
                *READER_OPEN_ERROR.write().unwrap() = None;
                ::log::info!(
                            "Opened book: core={}ms, prepared={}ms, initial chapter gloss={}ms, lazy remaining chapters",
                            parse_ms,
                            prepare_ms,
                            initial_gloss_ms
                        );
                *READER_BOOKMARKS.write().unwrap() = bookmarks.clone();
                self.reader.page_span = 0;
                // The reader can receive a TOC click while the first
                // book is still loading. Project the panel again now
                // that its chapter titles are available.
                self.sync_reader_panel_layout(cx);
                self.ui.widget(cx, ids!(toc_list)).redraw(cx);
                if self.reader.note_open {
                    self.refresh_reader_highlights(cx);
                }
                self.set_chapter_at(cx, resume.chapter, resume.block, resume.scroll, false);
                self.sync_reader_open_state(cx);
                if let Some(mut reader) = self
                    .ui
                    .widget(cx, ids!(chapter_list))
                    .borrow_mut::<ChapterList>()
                {
                    reader.pager.requested_source =
                        resume.source.map(|source| (resume.block, source));
                }
                self.update_progress_label(cx);
                if *GLOSS_ENABLED.read().unwrap() && *gloss_count == 0 {
                    self.ui.label(cx, ids!(status)).set_text(
                        cx,
                        localized(
                            "注音未显示：释义库为空（需生成或导入词义数据）",
                            "Glosses are hidden because the definition library is empty",
                        ),
                    );
                }
                if let Some((book_id, key, _)) = reader_book_content_key() {
                    spawn_load_notes(book_id.clone());
                    self.reader.pagination_content_key = key;
                    spawn_build_reader_pagination(book_id, key);
                }
                self.start_reading_timer();
            }
            ReaderAction::OpenError { request_id, error } => {
                if *request_id != OPEN_BOOK_REQUEST_ID.load(Ordering::Acquire) {
                    return;
                }
                *READER_OPEN_ERROR.write().unwrap() = Some(error.clone());
                self.sync_reader_open_state(cx);
            }
        }
    }

    pub(in crate::app) fn sync_reader_open_state(&self, cx: &mut Cx) {
        let ready = requested_book_is_ready();
        let requested = CURRENT_ITEM.read().unwrap();
        let title = requested.as_ref().map(|item| format!("《{}》", item.title));
        let message = requested
            .as_ref()
            .filter(|_| !ready)
            .map(|item| {
                if let Some(error) = READER_OPEN_ERROR.read().unwrap().as_deref() {
                    if app_language() == AppLanguage::English {
                        format!("Failed to open “{}”: {error}", item.title)
                    } else {
                        format!("《{}》打开失败：{error}", item.title)
                    }
                } else {
                    String::new()
                }
            })
            .filter(|message| !message.is_empty());
        drop(requested);
        self.ui
            .widget(cx, ids!(chapter_list))
            .set_visible(cx, ready);
        self.ui
            .widget(cx, ids!(reader_open_state))
            .set_visible(cx, message.is_some());
        self.ui
            .widget(cx, ids!(reader_footer))
            .set_visible(cx, ready && READER_TURN_MODE.read().unwrap().is_paged());
        if let Some(title) = title {
            self.set_reader_title_text(cx, &title);
        }
        self.ui
            .label(cx, ids!(reader_open_message))
            .set_text(cx, message.as_deref().unwrap_or_default());
        self.ui.widget(cx, ids!(reader_surface)).redraw(cx);
    }

    pub(in crate::app) fn open_book_for_reading(&mut self, cx: &mut Cx, book: ShelfItem) {
        // Capture the old book's logical position before retiring its identity
        // and widgets; a loading/error surface must never save a fake location.
        self.stop_reading_timer(cx, false);
        self.clear_reader_selection(cx);
        self.close_word_card(cx);
        self.close_note_composer(cx);
        self.reader.swipe.cancel();
        self.close_library_action_menu(cx);
        let key = reader_prepare::Key::capture(&book);
        let same_ready = requested_book_is_ready()
            && key.as_ref().is_some_and(|key| {
                CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|current| {
                        current.id == book.id && current.source_key.as_ref() == Some(key)
                    })
            });
        if same_ready {
            // Returning to the SAME validated reader must not reconstruct its
            // paragraphs, native layout, page measurements or turn history.
            *CURRENT_ITEM.write().unwrap() = Some(book.clone());
            if let Some(current) = CURRENT_BOOK.write().unwrap().as_mut() {
                current.title = book.title;
            }
            self.activate_page(cx, AppPage::Reader);
            self.sync_reader_open_state(cx);
            self.start_reading_timer();
            ::log::info!("Opened book: retained current reader");
            return;
        }
        let prepared = reader_prepare::take(&book, key.as_ref());
        let old_location = self
            .current_reader_progress_snapshot(cx)
            .map(|p| p.location);
        let previous = CURRENT_BOOK.write().unwrap().take();
        if let (Some(previous), Some(location)) = (previous, old_location) {
            reader_prepare::remember(previous, location, READER_BOOKMARKS.read().unwrap().clone());
        }
        let request_id = begin_open_book_request(book.clone());
        let chapter_list = self.ui.widget(cx, ids!(chapter_list));
        if let Some(mut reader) = chapter_list.borrow_mut::<ChapterList>() {
            reader.reset_for_book_open(cx);
        }
        self.reader.chapter_idx = 0;
        self.reader.page_span = 0;
        self.reader.footer_signature = 0;
        self.reader.pagination_content_key = 0;
        self.reader.pending_pagination_layout = false;
        self.reader.toc_open = false;
        self.reader.note_open = false;
        self.reader.ai_open = false;
        self.reader.bookmarks_open = false;
        self.reader.search_open = false;
        self.reader.search_query.clear();
        self.reader.pending_toc_first_draw = false;
        READER_BOOKMARKS.write().unwrap().clear();
        READER_SEARCH_RESULTS.write().unwrap().clear();
        READER_HIGHLIGHT_JUMPS.write().unwrap().clear();
        self.ui
            .text_input(cx, ids!(reader_search_input))
            .set_text(cx, "");
        self.ui
            .widget(cx, ids!(toc_list))
            .shelf_list(cx, ids!(list))
            .set_first_id_and_scroll(0, 0.0);
        self.replace_notes(cx, Vec::new());
        self.sync_reader_open_state(cx);
        self.activate_page(cx, AppPage::Reader);
        self.sync_reader_panel_layout(cx);
        if let Some(prepared) = prepared {
            // Publish in this click, before a draw can show an empty reader.
            self.handle_reader_open_notice(cx, &prepared.into_action(request_id));
        } else {
            spawn_open_book(book, request_id);
        }
    }

    pub(in crate::app) fn track_reader_swipe(
        &mut self,
        cx: &mut Cx,
        event: &Event,
    ) -> Option<ReaderSwipeDirection> {
        if READER_CUSTOMISE_OPEN.load(Ordering::Acquire) {
            self.reader.swipe.cancel();
            return None;
        }
        let paged = READER_TURN_MODE.read().unwrap().is_paged();
        match event {
            Event::LongPress(_) | Event::SelectionHandleDrag(_) => {
                self.reader.swipe.cancel();
                None
            }
            Event::TouchUpdate(event) => {
                if event.touches.len() != 1 {
                    self.reader.swipe.cancel();
                    return None;
                }
                let touch = &event.touches[0];
                if touch.state == TouchState::Start {
                    let chapter_rect = self
                        .ui
                        .widget(cx, ids!(chapter_list))
                        .area()
                        .clipped_rect(cx);
                    let can_begin = !self.nav.virtual_keyboard_open
                        && self.nav.on_reader_page
                        && self.overlays.word_card_anchor.is_none()
                        && !self.reader.toc_open
                        && !self.reader.note_open
                        && !self.reader.bookmarks_open
                        && !self.reader.search_open
                        && !self.reader.ai_open
                        && !self.ui.modal(cx, ids!(reader_image_modal)).is_open()
                        && SEL_RANGE.read().unwrap().is_none()
                        && SELECTED_TEXT.read().unwrap().is_empty()
                        && chapter_rect.contains(touch.abs);
                    if can_begin {
                        self.reader.swipe.begin(touch.uid, touch.abs, event.time);
                        if !paged {
                            // Only a new swipe that STARTS at a chapter edge
                            // crosses it. Native drag/inertia within the chapter
                            // must not skip its final or first screen.
                            let list = self
                                .ui
                                .widget(cx, ids!(chapter_list))
                                .reader_list(cx, ids!(list));
                            self.reader.swipe.vertical = true;
                            self.reader.swipe.allow_next = list.is_at_end();
                            self.reader.swipe.allow_previous =
                                list.first_id() == 0 && list.scroll_position() >= -0.5;
                        }
                    } else {
                        self.reader.swipe.cancel();
                    }
                    return None;
                }
                self.reader.swipe.update(touch, event.time)
            }
            _ => None,
        }
    }

    pub(in crate::app) fn format_reading_duration(seconds: i64) -> String {
        let english = app_language() == AppLanguage::English;
        if seconds > 0 && seconds < 60 {
            return if english { "< 1 min" } else { "< 1 分钟" }.to_string();
        }
        let minutes = seconds.max(0) / 60;
        if minutes < 60 {
            if english {
                format!("{minutes} min")
            } else {
                format!("{minutes} 分钟")
            }
        } else {
            let hours = minutes / 60;
            let remainder = minutes % 60;
            if remainder == 0 {
                if english {
                    format!("{hours} hr")
                } else {
                    format!("{hours} 小时")
                }
            } else if english {
                format!("{hours} hr {remainder} min")
            } else {
                format!("{hours} 小时 {remainder} 分")
            }
        }
    }

    pub(in crate::app) fn start_reading_timer(&mut self) {
        if !self.nav.app_in_foreground
            || !self.nav.on_reader_page
            || self.reader.session_id.is_some()
            || self.reader.session_pending
        {
            return;
        }
        let book_id = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map(|book| book.id.clone());
        let Some(book_id) = book_id else { return };
        self.reader.session_pending = true;
        self.reader.session_invalidated = false;
        spawn_start_reading_session(book_id);
    }

    pub(in crate::app) fn stop_reading_timer(&mut self, cx: &mut Cx, load_statistics: bool) {
        self.flush_reader_progress(cx);
        let was_pending = self.reader.session_pending;
        if was_pending {
            self.reader.session_invalidated = true;
        }
        cx.stop_timer(self.reader.checkpoint_timer);
        self.reader.checkpoint_timer = Timer::default();
        if let Some(id) = self.reader.session_id.take() {
            spawn_finish_reading_session(id, load_statistics || self.nav.compact_layout);
        } else if load_statistics {
            if was_pending {
                self.reader.statistics_after_pending_session = true;
            } else {
                spawn_load_statistics();
            }
        }
    }

    pub(in crate::app) fn current_reader_progress_snapshot(
        &self,
        cx: &mut Cx,
    ) -> Option<ReaderProgressSnapshot> {
        self.reader_controls().current_reader_progress_snapshot(cx)
    }

    pub(in crate::app) fn queue_reader_progress_save(&self, cx: &mut Cx) {
        if let Some(snapshot) = self.current_reader_progress_snapshot(cx) {
            spawn_save_progress(snapshot);
        }
    }

    pub(in crate::app) fn debounce_reader_progress_save(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.reader.progress_save_timer);
        self.reader.progress_save_timer = cx.start_timeout(0.75);
    }

    pub(in crate::app) fn handle_reader_scroll_notice(&mut self, cx: &mut Cx, actions: &Actions) {
        if !self.nav.on_reader_page || CURRENT_BOOK.read().unwrap().is_none() {
            return;
        }
        let list = self
            .ui
            .widget(cx, ids!(chapter_list))
            .reader_list(cx, ids!(list));
        if !list.scrolled(actions) {
            return;
        }
        if self.nav.compact_layout && self.reader.toolbar_visible {
            self.set_reader_toolbar_visible(cx, false);
        }
        if self.overlays.card.is_some() || self.overlays.word_card_anchor.is_some() {
            self.close_word_card(cx);
        }
        self.update_progress_label(cx);
        self.debounce_reader_progress_save(cx);
    }

    pub(in crate::app) fn handle_scroll_boundary(
        &mut self,
        cx: &mut Cx,
        turn: &ScrollBoundaryTurn,
    ) {
        if !self.nav.on_reader_page
            || READER_TURN_MODE.read().unwrap().is_paged()
            || self.reader_page_navigation_blocked(cx)
        {
            return;
        }
        let chapters = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map_or(0, |book| book.chapters.len());
        let Some(target) = turn.target(
            self.reader.chapter_idx,
            READER_CONTENT_VERSION.load(Ordering::Relaxed),
            chapters,
        ) else {
            return;
        };
        let target = self
            .adjacent_nonblank_chapter(self.reader.chapter_idx, turn.forward)
            .unwrap_or(target);
        self.set_chapter_at(
            cx,
            target,
            if turn.forward { 0 } else { usize::MAX },
            0.0,
            false,
        );
        self.update_progress_label(cx);
        self.debounce_reader_progress_save(cx);
    }

    pub(in crate::app) fn flush_reader_progress(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.reader.progress_save_timer);
        self.reader.progress_save_timer = Timer::default();
        if let Some(snapshot) = self.current_reader_progress_snapshot(cx) {
            save_progress_now(snapshot);
        }
    }

    /// 切换到指定章节并恢复章内位置。普通章节跳转传入章首并立即保存；
    /// 从数据库/进程状态恢复时不先写入章首，避免覆盖尚未应用的旧位置。
    pub(in crate::app) fn set_chapter_at(
        &mut self,
        cx: &mut Cx,
        idx: usize,
        block: usize,
        scroll: f64,
        persist: bool,
    ) {
        let (id, title, total, chunks) = {
            let mut guard = CURRENT_BOOK.write().unwrap();
            let Some(book) = guard.as_mut() else { return };
            if idx >= book.chapters.len() {
                return;
            }
            // Never flash the extracted flat formula first, or disturb the
            // current page/history while its destination is being compiled.
            if book
                .math
                .defer_navigation(idx, &book.chapters[idx], block, scroll, persist)
            {
                return;
            }
            if book.math.take_pagination_change(idx) {
                READER_BOOK_PAGINATION_REVISION.fetch_add(1, Ordering::Relaxed);
            }
            let Some(chunks) = build_chapter_chunks(book, idx) else {
                return;
            };
            book.math.warm_neighbors(&book.chapters);
            (
                book.id.clone(),
                book.title.clone(),
                book.chapters.len(),
                chunks,
            )
        };
        let restored_block = if block == usize::MAX {
            reader_last_page_start(chunks.len(), self.reader.page_span)
        } else {
            block.min(chunks.len().saturating_sub(1))
        };
        // An old text-only PDF location may point at a now-hidden diagram
        // label. Restore its visible figure, not an empty page of proxies;
        // source blocks/bytes and stored highlights remain untouched.
        let figure_owner = crate::reader_math::figure_owner_block(&chunks, restored_block);
        let restored_block = figure_owner.unwrap_or(restored_block);
        let restored_scroll = if figure_owner.is_some() {
            0.
        } else if scroll.is_finite() {
            scroll
        } else {
            0.0
        };
        let mut ui = AppUiIndex::default();
        ui.begin_projection(&self.ui);
        let chapter_list = ui.widget(cx, ids!(chapter_list));
        // Continuous scrolling crosses every PDF source page. Closed overlays
        // have nothing to clear: looking up their many hidden controls here
        // stalls each boundary. Still cancel pending taps/selection gestures.
        if self.overlays.selection_popup_anchor.is_some()
            || self.overlays.pending_selection_popup_layout
            || self.overlays.selection_ai_open
            || self.overlays.selection_more_open
            || !self.overlays.selection_ai_draft.is_empty()
            || SEL_RANGE.read().unwrap().is_some()
            || !SELECTED_TEXT.read().unwrap().is_empty()
        {
            self.clear_reader_selection(cx);
        } else {
            SELECTION_POPUP_POINTER.store(false, Ordering::Relaxed);
            if let Some(mut reader) = chapter_list.borrow_mut::<ChapterList>() {
                reader.cancel_reader_tap(cx);
                reader.reset_selection_gesture();
            }
        }
        if self.overlays.card.is_some() || self.overlays.word_card_anchor.is_some() {
            self.close_word_card(cx);
        }
        if self.reader.note_open || !self.reader.note_quote_text.is_empty() {
            self.close_note_composer(cx);
        }
        self.reader.chapter_idx = idx;
        CURRENT_CHAPTER.store(idx, std::sync::atomic::Ordering::Relaxed);
        CURRENT_READER_BLOCK.store(restored_block, Ordering::Relaxed);
        CURRENT_READER_SCROLL_BITS.store(restored_scroll.to_bits(), Ordering::Relaxed);
        CURRENT_READER_SOURCE.store(usize::MAX, Ordering::Relaxed);
        if let Some(mut reader) = chapter_list.borrow_mut::<ChapterList>() {
            reader.pager.requested_last_page = block == usize::MAX;
            reader.page_turn.finish();
            reader.pager.spread_ready = false;
            reader.pager.did_navigate();
            reader.pager.pending_turn = None;
            reader.pager.turn_history.clear();
        }
        replace_paragraphs(chunks);
        self.reader.page_span = 0;
        self.reader.pending_pagination_layout = true;
        let title = format!("《{}》", title);
        for id in [
            id!(title),
            id!(mobile_reader_title),
            id!(titlebar_reader_title),
        ] {
            ui.label(cx, &[id]).set_text(cx, &title);
        }
        ui.label(cx, ids!(chapter_pos))
            .set_text(cx, &format!("{}/{}", idx + 1, total));
        chapter_list
            .reader_list(cx, ids!(list))
            .set_first_id_and_scroll(restored_block, restored_scroll);
        if persist {
            spawn_save_progress(ReaderProgressSnapshot {
                book_id: id,
                chapter_count: total,
                location: ReaderLocation {
                    chapter: idx,
                    block: restored_block,
                    scroll: restored_scroll,
                    source: None,
                },
            });
        }
        self.update_reader_page_footer(cx);
        // A PDF crosses a source-page/chapter boundary every few screens. Only
        // reader content changed; labels above redraw themselves. Invalidating
        // the whole application also repaints unrelated shelf/settings trees.
        chapter_list.redraw(cx);
    }

    pub(in crate::app) fn adjacent_nonblank_chapter(
        &self,
        from: usize,
        forward: bool,
    ) -> Option<usize> {
        let guard = CURRENT_BOOK.read().unwrap();
        let book = guard.as_ref()?;
        let is_blank = |i: usize| {
            let path = book
                .chapter_paths
                .get(i)
                .map(String::as_str)
                .unwrap_or_default();
            readwise_core::books::epub_meta::is_blank_pdf_page_html(path, &book.chapters[i])
        };
        if forward {
            ((from + 1)..book.chapters.len()).find(|&i| !is_blank(i))
        } else {
            (0..from).rev().find(|&i| !is_blank(i))
        }
    }

    pub(in crate::app) fn set_chapter(&mut self, cx: &mut Cx, idx: usize) {
        self.set_chapter_at(cx, idx, 0, 0.0, true);
    }

    /// Re-project the process-lifetime reader state into a freshly-created
    /// widget tree. This is the fallback for Android vendors that recreate the
    /// Activity despite the manifest configuration-change declaration.
    pub(in crate::app) fn restore_reader_after_rebuild(&mut self, cx: &mut Cx) {
        if CURRENT_BOOK.read().unwrap().is_none() {
            return;
        }
        let chapter = CURRENT_CHAPTER.load(Ordering::Relaxed);
        let first_block = CURRENT_READER_BLOCK.load(Ordering::Relaxed);
        let first_scroll = f64::from_bits(CURRENT_READER_SCROLL_BITS.load(Ordering::Relaxed));
        let source = CURRENT_READER_SOURCE.load(Ordering::Relaxed);
        self.set_chapter_at(cx, chapter, first_block, first_scroll, false);
        if source != usize::MAX {
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                reader.pager.requested_source = Some((first_block, source));
            }
        }
        self.update_progress_label(cx);
    }
    pub(in crate::app) fn update_reader_page_footer(&mut self, cx: &mut Cx) {
        self.reader_controls().update_reader_page_footer(cx)
    }

    pub(in crate::app) fn invalidate_reader_pagination_layout(&mut self, cx: &mut Cx) {
        self.reader.pending_pagination_layout = true;
        self.ui.redraw(cx);
    }

    /// 必须在一次完整 Draw 后读取 PortalList 的真实可见项目数；提前读取会得到旧布局，
    /// 导致字号或横竖屏变化后页码与翻页步长不一致。
    pub(in crate::app) fn resolve_reader_pagination_layout_after_draw(&mut self, cx: &mut Cx) {
        if let Some((book_id, key, _)) = reader_book_content_key() {
            if self.reader.pagination_content_key != key {
                self.reader.pagination_content_key = key;
                spawn_build_reader_pagination(book_id, key);
            }
        }
        let paged_signature = self
            .ui
            .widget(cx, ids!(chapter_list))
            .borrow::<ChapterList>()
            .filter(|reader| reader.pager.active)
            .map(|reader| {
                use std::hash::Hash;
                let pager = &reader.pager;
                hash_u64(|h| {
                    pager.signature.hash(h);
                    pager.layout.count.hash(h);
                    pager.layout.width.to_bits().hash(h);
                    pager.layout.height.to_bits().hash(h);
                    pager.anchor.block.hash(h);
                    pager.anchor.y.to_bits().hash(h);
                    pager.page_index.starts.len().hash(h);
                    pager.page_index.complete.hash(h);
                    reader.book_pages.revision.hash(h);
                    pager.visible_pages.hash(h);
                    pager.spread_ready.hash(h);
                })
            });
        if let Some(signature) = paged_signature {
            if self.reader.footer_signature != signature {
                self.reader.footer_signature = signature;
                // update_progress_label already updates the progress snapshot,
                // page footer, and bookmark indicator in one AppUiIndex walk.
                self.update_progress_label(cx);
            }
            return;
        }
        if !self.reader.pending_pagination_layout || CURRENT_BOOK.read().unwrap().is_none() {
            return;
        }
        let visible = self
            .ui
            .widget(cx, ids!(chapter_list))
            .reader_list(cx, ids!(list))
            .visible_items();
        if visible == 0 {
            return;
        }
        self.reader.page_span = visible.saturating_sub(1).max(1);
        self.reader.pending_pagination_layout = false;
        self.update_reader_page_footer(cx);
    }

    /// 章内进度标签：`第x/y章 · z%`（z 按已读到的块估算）。
    pub(in crate::app) fn update_progress_label(&mut self, cx: &mut Cx) {
        self.reader_controls().update_progress_label(cx)
    }

    /// 视口翻屏；到底/到顶时跨章。
    pub(in crate::app) fn page_scroll(&mut self, cx: &mut Cx, down: bool) {
        if self.reader_page_navigation_blocked(cx) {
            return;
        }
        if let Some(book) = CURRENT_BOOK.write().unwrap().as_mut() {
            book.math.cancel_navigation();
        }
        if self.nav.compact_layout {
            self.set_reader_toolbar_visible(cx, false);
        }
        let chapter_widget = self.ui.widget(cx, ids!(chapter_list));
        let selecting = chapter_widget
            .borrow::<ChapterList>()
            .is_some_and(|reader| reader.selecting);
        if !selecting {
            self.clear_reader_selection(cx);
            self.close_word_card(cx);
        }
        let paged = chapter_widget
            .borrow_mut::<ChapterList>()
            .and_then(|mut reader| reader.pager.active.then(|| reader.turn_page(cx, down)));
        if let Some(turned) = paged {
            if !turned && CURRENT_BOOK.read().unwrap().is_some() {
                let previous_chapter = self.reader.chapter_idx;
                if down {
                    if let Some(idx) = self.adjacent_nonblank_chapter(self.reader.chapter_idx, true)
                    {
                        self.set_chapter(cx, idx);
                    }
                } else if let Some(idx) =
                    self.adjacent_nonblank_chapter(self.reader.chapter_idx, false)
                {
                    self.set_chapter_at(cx, idx, usize::MAX, 0.0, true);
                }
                if self.reader.chapter_idx != previous_chapter && !selecting {
                    if let Some(mut reader) = chapter_widget.borrow_mut::<ChapterList>() {
                        reader.page_turn.request(cx, down);
                    }
                }
            }
            self.update_progress_label(cx);
            self.debounce_reader_progress_save(cx);
            return;
        }
        let list = self
            .ui
            .widget(cx, ids!(chapter_list))
            .reader_list(cx, ids!(list));
        let first = list.first_id();
        let scroll = list.scroll_position();
        let distance = (list.area().rect(cx).size.y * 0.85).max(1.0);
        if down {
            if list.is_at_end() {
                if let Some(idx) = self.adjacent_nonblank_chapter(self.reader.chapter_idx, true) {
                    self.set_chapter(cx, idx);
                }
            } else {
                list.set_first_id_and_scroll(first, scroll - distance);
                self.ui.redraw(cx);
            }
        } else if first == 0 && scroll >= -0.5 {
            if let Some(idx) = self.adjacent_nonblank_chapter(self.reader.chapter_idx, false) {
                self.set_chapter_at(cx, idx, usize::MAX, 0.0, true);
            }
        } else {
            list.set_first_id_and_scroll(first, scroll + distance);
            self.ui.redraw(cx);
        }
        self.update_progress_label(cx);
        self.debounce_reader_progress_save(cx);
    }

    /// Overlay controls own navigation until dismissed; background page turns
    /// must not close a card or silently change the text behind a popover.
    pub(in crate::app) fn reader_page_navigation_blocked(&self, cx: &Cx) -> bool {
        !requested_book_is_ready()
            || self.overlays.word_card_anchor.is_some()
            || self.reader.toc_open
            || self.reader.bookmarks_open
            || self.reader.note_open
            || self.reader.search_open
            || self.overlays.selection_popup_anchor.is_some()
            || READER_CUSTOMISE_OPEN.load(Ordering::Acquire)
            || self.ui.modal(cx, ids!(reader_image_modal)).is_open()
    }

    /// 阅读页快捷键：空格/PgDn/→ 下一屏，PgUp/← 上一屏，Shift+←/→ 跨章，Home 回章首。
    pub(in crate::app) fn handle_reader_key(&mut self, cx: &mut Cx, ke: &KeyEvent) {
        if !self.nav.on_reader_page
            || self.reader_page_navigation_blocked(cx)
            || self.text_input_has_focus(cx)
        {
            return;
        }
        let shift = ke.modifiers.shift;
        match ke.key_code {
            KeyCode::Space | KeyCode::PageDown => self.page_scroll(cx, true),
            KeyCode::PageUp => self.page_scroll(cx, false),
            KeyCode::ArrowRight if shift => {
                if let Some(idx) = self.adjacent_nonblank_chapter(self.reader.chapter_idx, true) {
                    self.set_chapter(cx, idx);
                }
            }
            KeyCode::ArrowLeft if shift => {
                if let Some(idx) = self.adjacent_nonblank_chapter(self.reader.chapter_idx, false) {
                    self.set_chapter(cx, idx);
                }
            }
            KeyCode::ArrowRight => self.page_scroll(cx, true),
            KeyCode::ArrowLeft => self.page_scroll(cx, false),
            KeyCode::Home => {
                if let Some(mut reader) = self
                    .ui
                    .widget(cx, ids!(chapter_list))
                    .borrow_mut::<ChapterList>()
                {
                    reader.page_turn.cancel();
                    reader.pager.pending_turn = None;
                    reader.pager.turn_history.clear();
                    reader.pager.did_navigate();
                }
                self.ui
                    .widget(cx, ids!(chapter_list))
                    .reader_list(cx, ids!(list))
                    .set_first_id_and_scroll(0, 0.0);
                self.ui.redraw(cx);
                self.update_progress_label(cx);
                self.debounce_reader_progress_save(cx);
            }
            _ => {}
        }
    }

    /// 调整阅读字号（clamp 到 [8, 20]），设置页标签同步。

    pub(in crate::app) fn handle_reading_session_action(
        &mut self,
        cx: &mut Cx,
        session_action: &ReadingSessionAction,
    ) {
        match session_action {
            ReadingSessionAction::Started { id, book_id } => {
                self.reader.session_pending = false;
                let invalidated = std::mem::take(&mut self.reader.session_invalidated);
                let is_current_book = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|book| book.id == *book_id);
                if should_keep_started_reading_session(
                    invalidated,
                    self.nav.app_in_foreground,
                    self.nav.on_reader_page,
                    is_current_book,
                ) {
                    self.reader.statistics_after_pending_session = false;
                    self.reader.session_id = Some(id.clone());
                    self.reader.checkpoint_timer = cx.start_interval(30.0);
                } else {
                    let load_statistics = self.reader.statistics_after_pending_session;
                    self.reader.statistics_after_pending_session = false;
                    spawn_finish_reading_session(id.clone(), load_statistics);
                    if self.nav.app_in_foreground && self.nav.on_reader_page && is_current_book {
                        self.start_reading_timer();
                    }
                }
            }
            ReadingSessionAction::Error(error) => {
                self.reader.session_pending = false;
                self.reader.session_invalidated = false;
                if self.reader.statistics_after_pending_session {
                    self.reader.statistics_after_pending_session = false;
                    spawn_load_statistics();
                }
                ::log::error!("{error}");
                if self.nav.on_reader_page {
                    self.ui.label(cx, ids!(status)).set_text(
                        cx,
                        &if app_language() == AppLanguage::English {
                            format!("Reading timer failed: {error}")
                        } else {
                            format!("阅读计时失败：{error}")
                        },
                    );
                }
            }
        }
    }

    pub(in crate::app) fn handle_reader_pagination_action(
        &mut self,
        cx: &mut Cx,
        pagination: &ReaderPaginationAction,
    ) {
        match pagination {
            ReaderPaginationAction::Ready { book_id, content } => {
                let is_current = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|book| book.id == *book_id);
                if is_current
                    && reader_book_content_key().is_some_and(|(_, key, _)| key == content.key)
                {
                    // Reuse background-annotated chapter chunks for unvisited non-math
                    // chapters so jumping chapters avoids synchronous UI annotation.
                    if *GLOSS_ENABLED.read().unwrap() {
                        if let Some(book) = CURRENT_BOOK.write().unwrap().as_mut() {
                            if book.id == *book_id && !book.glosses.is_empty() {
                                for (idx, chapter) in content.chapters.iter().enumerate() {
                                    let empty_placeholder = chapter.paragraphs.len() == 1
                                        && chapter.paragraphs[0].is_empty();
                                    if !chapter.paragraphs.is_empty()
                                        && !empty_placeholder
                                        && book
                                            .glossed_chapter_chunks
                                            .get(idx)
                                            .is_some_and(Option::is_none)
                                        && book
                                            .chapters
                                            .get(idx)
                                            .is_some_and(|raw| book.math.page(idx, raw).is_none())
                                    {
                                        book.glossed_chapter_chunks[idx] =
                                            Some(chapter.paragraphs.clone());
                                    }
                                }
                            }
                        }
                    }
                    let widget = self.ui.widget(cx, ids!(chapter_list));
                    if let Some(mut reader) = widget.borrow_mut::<ChapterList>() {
                        reader.book_pages.set_content(content.clone());
                    }
                    widget.redraw(cx);
                }
            }
        }
    }
}

// Progress is a small projection; resolve its fixed controls once per notice.
impl ReaderControls<'_> {
    pub(in crate::app) fn current_reader_progress_snapshot(
        &self,
        cx: &mut Cx,
    ) -> Option<ReaderProgressSnapshot> {
        let (book_id, chapter_count) = {
            let guard = CURRENT_BOOK.read().unwrap();
            let book = guard.as_ref()?;
            (book.id.clone(), book.chapters.len())
        };
        let list = self
            .ui
            .widget(cx, ids!(chapter_list))
            .reader_list(cx, ids!(list));
        let block_count = PARAGRAPHS.read().unwrap().len();
        let block = list.first_id().min(block_count.saturating_sub(1));
        let scroll = list.scroll_position();
        let scroll = if scroll.is_finite() { scroll } else { 0.0 };
        let location = self
            .ui
            .widget(cx, ids!(chapter_list))
            .borrow::<ChapterList>()
            .and_then(|reader| {
                reader.pager.source_location(
                    block,
                    scroll,
                    READER_CONTENT_VERSION.load(Ordering::Relaxed),
                )
            });
        // The logical point can be in a later block than the displayed page
        // start. Persist the matching block/byte pair, not a byte offset from
        // that later block attached to the earlier visual block.
        let (block, scroll, source) = location
            .map(|(block, scroll, source)| (block, scroll, Some(source)))
            .unwrap_or((block, scroll, None));
        CURRENT_READER_BLOCK.store(block, Ordering::Relaxed);
        CURRENT_READER_SCROLL_BITS.store(scroll.to_bits(), Ordering::Relaxed);
        CURRENT_READER_SOURCE.store(source.unwrap_or(usize::MAX), Ordering::Relaxed);
        Some(ReaderProgressSnapshot {
            book_id,
            chapter_count,
            location: ReaderLocation {
                chapter: self.reader.chapter_idx.min(chapter_count.saturating_sub(1)),
                block,
                scroll,
                source,
            },
        })
    }

    pub(in crate::app) fn refresh_bookmark_button(&self, cx: &mut Cx) {
        let Some(snapshot) = self.current_reader_progress_snapshot(cx) else {
            return;
        };
        let marked = READER_BOOKMARKS.read().unwrap().iter().any(|bookmark| {
            bookmark_covers_location(
                ReaderLocation::decode(&bookmark.location, snapshot.chapter_count),
                snapshot.location,
            )
        });
        self.ui
            .widget(cx, ids!(reader_bookmark_btn))
            .set_visible(cx, !marked);
        self.ui
            .widget(cx, ids!(reader_bookmark_filled_btn))
            .set_visible(cx, marked);
        self.ui
            .widget(cx, ids!(titlebar_bookmark_btn))
            .set_visible(cx, !marked);
        self.ui
            .widget(cx, ids!(titlebar_bookmark_filled_btn))
            .set_visible(cx, marked);
    }

    pub(in crate::app) fn update_reader_page_footer(&self, cx: &mut Cx) {
        let paged_mode = requested_book_is_ready() && READER_TURN_MODE.read().unwrap().is_paged();
        self.ui
            .view(cx, ids!(reader_footer))
            .set_visible(cx, paged_mode);
        if !paged_mode {
            return;
        }
        let widget = self.ui.widget(cx, ids!(chapter_list));
        let (visible_pages, summary) = widget
            .borrow::<ChapterList>()
            .map(|reader| {
                let pager = &reader.pager;
                (
                    pager.visible_pages,
                    (pager.active && pager.spread_ready)
                        .then(|| {
                            reader.book_pages.summary(
                                self.reader.chapter_idx,
                                &pager.page_index,
                                pager.anchor,
                                pager.layout.count.max(1),
                            )
                        })
                        .flatten(),
                )
            })
            .unwrap_or((0, None));
        self.ui
            .view(cx, ids!(reader_page_second))
            .set_visible(cx, visible_pages == 2);
        for (offset, id) in [
            id!(reader_page_indicator),
            id!(reader_page_indicator_second),
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(mut indicator) = self
                .ui
                .widget(cx, &[id])
                .borrow_mut::<ReaderPageIndicator>()
            {
                match summary {
                    Some(summary) if offset == 0 || offset < visible_pages => indicator.set_pages(
                        cx,
                        summary.current + offset,
                        summary.total.unwrap_or(0),
                    ),
                    _ => indicator.set_pages(cx, 0, 0),
                }
            }
        }
        let pages_left = match summary.and_then(|summary| summary.pages_left_in_chapter) {
            Some(left) if app_language() == AppLanguage::English => {
                format!(
                    "{} {} left in chapter",
                    left,
                    if left == 1 { "page" } else { "pages" }
                )
            }
            Some(left) => format!("本章还剩 {left} 页"),
            None if app_language() == AppLanguage::English => "Calculating pages…".to_string(),
            None => "正在计算页码…".to_string(),
        };
        self.ui
            .label(cx, ids!(reader_pages_left))
            .set_text(cx, &pages_left);
    }

    pub(in crate::app) fn update_progress_label(&self, cx: &mut Cx) {
        let total_ch = {
            let guard = CURRENT_BOOK.read().unwrap();
            let Some(book) = guard.as_ref() else { return };
            book.chapters.len()
        };
        let list = self
            .ui
            .widget(cx, ids!(chapter_list))
            .reader_list(cx, ids!(list));
        // Keep process-lifetime resume state as the same logical block/byte
        // pair used for persistence; the visible page may start earlier.
        let _ = self.current_reader_progress_snapshot(cx);
        let blocks = PARAGRAPHS.read().unwrap().len().max(1);
        let read_to = self
            .ui
            .widget(cx, ids!(chapter_list))
            .borrow::<ChapterList>()
            .filter(|reader| reader.pager.active)
            .map(|reader| reader.pager.next.block + usize::from(reader.pager.next.y > 0.0))
            .unwrap_or(list.first_id() + list.visible_items())
            .min(blocks);
        let pct = read_to * 100 / blocks;
        let text = format!("{}/{} · {}%", self.reader.chapter_idx + 1, total_ch, pct);
        self.ui.label(cx, ids!(chapter_pos)).set_text(cx, &text);
        self.update_reader_page_footer(cx);
        self.refresh_bookmark_button(cx);
    }
}
