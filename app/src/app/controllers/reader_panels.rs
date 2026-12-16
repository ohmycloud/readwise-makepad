//! Reader toolbar layout, TOC/bookmarks/search/notes/AI side panels, and image/figure viewer.

use crate::app::*;

impl App {
    pub(in crate::app) fn sync_reader_toolbar_placement(&mut self, cx: &mut Cx) {
        let overlay_toolbar = self.nav.compact_layout || is_touch_platform();
        let in_caption = self.nav.on_reader_page
            && !overlay_toolbar
            && self.ui.widget(cx, ids!(main_window.caption_bar)).visible();
        let titlebar = self.ui.widget(cx, ids!(reader_titlebar));
        if titlebar.visible() != in_caption {
            titlebar.set_visible(cx, in_caption);
            self.ui.widget(cx, ids!(main_window.caption_bar)).redraw(cx);
        }
        let header = self.ui.widget(cx, ids!(header));
        let header_visible = !in_caption
            && (!overlay_toolbar || (self.nav.on_reader_page && self.reader.toolbar_visible));
        if header.visible() != header_visible {
            header.set_visible(cx, header_visible);
            self.ui.widget(cx, ids!(page_reader)).redraw(cx);
        }
        let body_top = reader_body_top_inset(overlay_toolbar, in_caption);
        let body = self.ui.widget(cx, ids!(reader_body));
        if let Some(mut inner) = body.borrow_mut::<View>() {
            if inner.walk.margin.top != body_top {
                inner.walk.margin.top = body_top;
                inner.redraw(cx);
            }
        }
        if self.reader.arrow_caption_layout != Some(in_caption) {
            self.reader.arrow_caption_layout = Some(in_caption);
            self.sync_reader_popup_arrow_alignment(cx, in_caption);
        }
    }

    pub(in crate::app) fn sync_reader_toolbar_active_states(&self, cx: &mut Cx) {
        let palette = reader_scene_palette(
            *READER_BACKGROUND.read().unwrap(),
            *READER_THEME.read().unwrap(),
        );
        let toolbar_ink = reader_toolbar_ink(palette);
        for (toolbar_id, titlebar_id, active, is_icon) in [
            (id!(toc_btn), id!(titlebar_toc_btn), self.reader.toc_open, true),
            (
                id!(reader_bookmarks_btn),
                id!(titlebar_bookmarks_btn),
                self.reader.bookmarks_open,
                true,
            ),
            (id!(notes_btn), id!(titlebar_notes_btn), self.reader.note_open, true),
            (
                id!(reader_appearance_btn),
                id!(titlebar_appearance_btn),
                self.customise.draft.is_some(),
                false,
            ),
            (
                id!(reader_search_btn),
                id!(titlebar_search_btn),
                self.reader.search_open,
                true,
            ),
        ] {
            let icon_color = if active { palette.accent } else { toolbar_ink };
            for id in [toolbar_id, titlebar_id] {
                let widget = self.ui.widget(cx, &[id]);
                apply_reader_toolbar_button_palette(cx, widget.clone(), palette, active);
                if is_icon {
                    apply_reader_icon_palette(cx, widget.clone(), icon_color);
                }
                if let Some(mut inner) = widget.as_button().borrow_mut() {
                    if !is_icon {
                        // Modal overlay swallows FingerHoverOut when moving off `aA`.
                        inner.animator_cut(cx, ids!(hover.off));
                        inner.animator_cut(cx, ids!(focus.off));
                    }
                    inner.draw_bg.redraw(cx);
                }
            }
        }
        self.ui.widget(cx, ids!(main_window.caption_bar)).redraw(cx);
        self.ui.widget(cx, ids!(header)).redraw(cx);
    }

    pub(in crate::app) fn sync_reader_popup_arrow_alignment(&self, cx: &mut Cx, in_caption: bool) {
        let button_size =
            mobile_reader_button_size(self.nav.responsive_window_size.x, self.nav.safe_area_insets);
        let usable_width = self.nav.responsive_window_size.x
            - self.nav.safe_area_insets.left
            - self.nav.safe_area_insets.right;
        let compact_divider_extra = if self.nav.compact_layout && usable_width >= 360.0 {
            7.0
        } else {
            0.0
        };
        let fallback_left = if self.nav.compact_layout {
            [1.0, 2.0, 3.0].map(|index| {
                index * (button_size + 2.0) + compact_divider_extra + button_size * 0.5 - 18.0
            })
        } else if in_caption {
            // titlebar padding.left(92) + back(28) + gap(3) + divider(4+1+4) + gap(3) = 135
            // minus reader_panel_layer padding.left(18) and half arrow(8) = 109 + center(14) = 123
            [123.0, 154.0, 185.0]
        } else {
            // header padding.left(18) + back(36) + gap(3) + divider(4+1+4) + gap(3) = 69
            // minus reader_panel_layer padding.left(18) and half arrow(8) = 43 + center(18) = 61
            [61.0, 100.0, 139.0]
        };
        let fallback_search_right = if self.nav.compact_layout {
            (button_size + 2.0 + button_size * 0.5 - 18.0).max(12.0)
        } else if in_caption {
            // bookmark(28) + gap(3) + half search(14) - half arrow(8) = 37
            37.0
        } else {
            // bookmark(36) + gap(3) + half search(18) - half arrow(8) = 49
            49.0
        };

        let layer_rect =
            current_clipped_rect(cx, self.ui.widget(cx, ids!(reader_panel_layer)).area());
        let panel_left = layer_rect.pos.x + self.nav.safe_area_insets.left + 18.0;
        let panel_right =
            layer_rect.pos.x + layer_rect.size.x - self.nav.safe_area_insets.right - 18.0;

        let left_triggers = if in_caption {
            [
                id!(titlebar_toc_btn),
                id!(titlebar_bookmarks_btn),
                id!(titlebar_notes_btn),
            ]
        } else {
            [id!(toc_btn), id!(reader_bookmarks_btn), id!(notes_btn)]
        };
        for ((row_id, trigger_id), fallback) in [
            id!(toc_arrow_row),
            id!(reader_bookmarks_arrow_row),
            id!(note_arrow_row),
        ]
        .into_iter()
        .zip(left_triggers)
        .zip(fallback_left)
        {
            let left = if layer_rect.size.x > 0.0 {
                let trigger = current_clipped_rect(cx, self.ui.widget(cx, &[trigger_id]).area());
                if trigger.size.x > 0.0 {
                    (trigger.pos.x + trigger.size.x * 0.5 - panel_left - 8.0).max(12.0)
                } else {
                    fallback
                }
            } else {
                fallback
            };
            let padding = Inset {
                left,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            };
            let mut row = self.ui.widget(cx, &[row_id]);
            script_apply_eval!(cx, row, {padding: #(padding)});
        }

        let search_trigger_id = if in_caption {
            id!(titlebar_search_btn)
        } else {
            id!(reader_search_btn)
        };
        let search_right = if layer_rect.size.x > 0.0 {
            let trigger =
                current_clipped_rect(cx, self.ui.widget(cx, &[search_trigger_id]).area());
            if trigger.size.x > 0.0 {
                (panel_right - (trigger.pos.x + trigger.size.x * 0.5) - 8.0).max(12.0)
            } else {
                fallback_search_right
            }
        } else {
            fallback_search_right
        };
        let search_padding = Inset {
            left: 0.0,
            right: search_right,
            top: 0.0,
            bottom: 0.0,
        };
        let mut search_row = self.ui.widget(cx, ids!(reader_search_arrow_row));
        script_apply_eval!(cx, search_row, {padding: #(search_padding)});

        self.ui.widget(cx, ids!(reader_panel_layer)).redraw(cx);
    }

    pub(in crate::app) fn set_reader_toolbar_visible(&mut self, cx: &mut Cx, visible: bool) {
        self.reader.toolbar_visible = visible;
        for id in [
            id!(reader_toolbar_left_buttons),
            id!(reader_toolbar_right_buttons),
            id!(reader_titlebar_left_buttons),
            id!(reader_titlebar_right_buttons),
        ] {
            self.ui.widget(cx, &[id]).set_visible(cx, visible);
        }
        self.ui.widget(cx, ids!(header)).redraw(cx);
        self.ui.widget(cx, ids!(main_window.caption_bar)).redraw(cx);
        self.sync_reader_toolbar_placement(cx);
        self.sync_reader_popup_top_inset(cx);
    }

    pub(in crate::app) fn sync_reader_popup_top_inset(&self, cx: &mut Cx) {
        let top = if self.nav.compact_layout && self.reader.toolbar_visible {
            88.0
        } else if is_touch_platform() && self.reader.toolbar_visible {
            54.0
        } else {
            0.0
        };
        let padding = Inset {
            left: self.nav.safe_area_insets.left + 18.0,
            right: self.nav.safe_area_insets.right + 18.0,
            top,
            bottom: self.nav.safe_area_insets.bottom + 8.0,
        };
        let widget = self.ui.widget(cx, ids!(reader_panel_layer));
        if let Some(mut view) = widget.borrow_mut::<View>() {
            let old = view.layout.padding;
            if old.left != padding.left
                || old.right != padding.right
                || old.top != padding.top
                || old.bottom != padding.bottom
            {
                view.layout.padding = padding;
                view.redraw(cx);
            }
        };
    }

    pub(in crate::app) fn configure_reader_toolbar_layout(&mut self, cx: &mut Cx, size: DVec2) {
        let compact = self.nav.compact_layout;
        let button_size = if compact {
            mobile_reader_button_size(size.x, self.nav.safe_area_insets)
        } else {
            36.0
        };
        let header_height = if compact { 88.0 } else { 54.0 };
        let padding = Inset {
            left: if compact {
                self.nav.safe_area_insets.left + 8.0
            } else {
                18.0
            },
            right: if compact {
                self.nav.safe_area_insets.right + 8.0
            } else {
                18.0
            },
            top: 6.0,
            bottom: 6.0,
        };
        let mut header = self.ui.widget(cx, ids!(header));
        script_apply_eval!(cx, header, {height: #(header_height) padding: #(padding)});
        self.ui
            .widget(cx, ids!(mobile_reader_title))
            .set_visible(cx, compact);
        let mut title = self.ui.widget(cx, ids!(mobile_reader_title));
        let title_width = (size.x - padding.left - padding.right).max(1.0);
        script_apply_eval!(cx, title, {width: #(title_width)});
        self.ui
            .widget(cx, ids!(reader_title_slot))
            .set_visible(cx, !compact);
        let mut left = self.ui.widget(cx, ids!(reader_toolbar_left));
        let mut right = self.ui.widget(cx, ids!(reader_toolbar_right));
        let left_width = if compact {
            Size::fit()
        } else {
            Size::Fixed(180.0)
        };
        let right_width = if compact {
            Size::fill()
        } else {
            Size::Fixed(180.0)
        };
        script_apply_eval!(cx, left, {width: #(left_width)});
        script_apply_eval!(cx, right, {width: #(right_width)});
        for id in [
            id!(reader_toolbar_left_buttons),
            id!(reader_toolbar_right_buttons),
        ] {
            let spacing = if compact { 2.0 } else { 3.0 };
            let mut group = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, group, {spacing: #(spacing)});
        }
        let usable_width = size.x - self.nav.safe_area_insets.left - self.nav.safe_area_insets.right;
        let show_back_divider = !compact || usable_width >= 360.0;
        let divider_margin = if compact {
            Inset {
                left: 2.0,
                right: 2.0,
                top: 0.0,
                bottom: 0.0,
            }
        } else {
            Inset {
                left: 4.0,
                right: 4.0,
                top: 0.0,
                bottom: 0.0,
            }
        };
        let mut back_divider = self.ui.widget(cx, ids!(reader_back_divider));
        back_divider.set_visible(cx, show_back_divider);
        script_apply_eval!(cx, back_divider, {margin: #(divider_margin)});
        for id in [
            id!(reader_back_btn),
            id!(toc_btn),
            id!(reader_bookmarks_btn),
            id!(notes_btn),
            id!(reader_appearance_btn),
            id!(reader_search_btn),
            id!(reader_bookmark_btn),
            id!(reader_bookmark_filled_btn),
        ] {
            let mut button = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, button, {
                width: #(button_size) height: #(button_size) margin: 0
            });
        }
        self.reader.arrow_caption_layout = None;
        self.sync_reader_toolbar_placement(cx);
        self.sync_reader_popup_top_inset(cx);
    }

    pub(in crate::app) fn set_reader_title_text(&self, cx: &mut Cx, text: &str) {
        self.ui.label(cx, ids!(title)).set_text(cx, text);
        self.ui
            .label(cx, ids!(mobile_reader_title))
            .set_text(cx, text);
        self.ui
            .label(cx, ids!(titlebar_reader_title))
            .set_text(cx, text);
    }

    pub(in crate::app) fn open_reader_image_viewer(&mut self, cx: &mut Cx, path: &str) {
        self.clear_reader_selection(cx);
        let image = self.ui.image(cx, ids!(image_viewer_image));
        if let Err(error) = image.load_image_file_by_path(cx, std::path::Path::new(path)) {
            ::log::error!("原图加载失败 {path}: {error:?}");
            self.ui.label(cx, ids!(status)).set_text(
                cx,
                localized("原图加载失败", "Failed to load the original image"),
            );
            return;
        }
        self.layout_reader_image_viewer(cx);
        self.apply_reader_background(cx, *READER_BACKGROUND.read().unwrap());
        self.ui.modal(cx, ids!(reader_image_modal)).open(cx);
    }

    pub(in crate::app) fn open_reader_figure_viewer(&mut self, cx: &mut Cx, png: &[u8]) {
        let image = self.ui.image(cx, ids!(image_viewer_image));
        if let Err(error) = image.load_png_from_data(cx, png) {
            ::log::error!("PDF 图形预览加载失败: {error:?}");
            return;
        }
        self.clear_reader_selection(cx);
        self.layout_reader_image_viewer(cx);
        self.apply_reader_background(cx, *READER_BACKGROUND.read().unwrap());
        self.ui.modal(cx, ids!(reader_image_modal)).open(cx);
    }

    pub(in crate::app) fn layout_reader_image_viewer(&mut self, cx: &mut Cx) {
        let size = self.nav.responsive_window_size;
        let safe = self.nav.safe_area_insets;
        let card_margin = Inset {
            left: safe.left + 12.0,
            right: safe.right + 12.0,
            top: safe.top + 12.0,
            bottom: safe.bottom + 12.0,
        };
        let mut card = self.ui.widget(cx, ids!(image_viewer_card));
        script_apply_eval!(cx, card, {margin: #(card_margin)});
        let image = self.ui.image(cx, ids!(image_viewer_image));
        let Some((image_width, image_height)) = image.size_in_pixels(cx) else {
            return;
        };
        if image_width == 0 || image_height == 0 {
            return;
        }
        // Card margins and padding each consume space on both sides.
        let available_width = (size.x - safe.left - safe.right - 60.0).max(1.0);
        let available_height = (size.y - safe.top - safe.bottom - 60.0).max(1.0);
        let scale =
            (available_width / image_width as f64).min(available_height / image_height as f64);
        if let Some(mut inner) = image.borrow_mut() {
            inner.walk.width = Size::Fixed(image_width as f64 * scale);
            inner.walk.height = Size::Fixed(image_height as f64 * scale);
        }
        image.redraw(cx);
    }

    pub(in crate::app) fn sync_reader_panel_layout(&mut self, cx: &mut Cx) {
        let panel_open = self.reader.ai_open;
        READER_INFO_POPUP_OPEN.store(
            self.nav.on_reader_page
                && (self.reader.toc_open
                    || self.reader.bookmarks_open
                    || self.reader.note_open
                    || self.reader.search_open),
            Ordering::Relaxed,
        );
        let surface_visible = !self.nav.compact_layout || !panel_open;
        let reader_layout_changed = self.ui.widget(cx, ids!(reader_surface)).visible()
            != surface_visible
            || self.ui.widget(cx, ids!(reader_ai_panel)).visible() != self.reader.ai_open;
        let toc_ready = requested_book_is_ready();
        if let Some(mut chapter_list) = self
            .ui
            .widget(cx, ids!(chapter_list))
            .borrow_mut::<ChapterList>()
        {
            chapter_list.set_compact_layout(cx, self.nav.compact_layout);
        }
        self.ui
            .widget(cx, ids!(reader_surface))
            .set_visible(cx, surface_visible);
        self.ui
            .widget(cx, ids!(toc_popup))
            .set_visible(cx, self.reader.toc_open);
        self.ui
            .widget(cx, ids!(toc_list))
            .set_visible(cx, toc_ready);
        self.ui
            .widget(cx, ids!(toc_loading))
            .set_visible(cx, !toc_ready);
        self.ui
            .label(cx, ids!(toc_loading))
            .set_text(cx, localized("目录加载中…", "Loading contents…"));
        self.ui
            .widget(cx, ids!(note_popup))
            .set_visible(cx, self.reader.note_open);
        self.ui
            .widget(cx, ids!(reader_bookmarks_popup))
            .set_visible(cx, self.reader.bookmarks_open);
        self.ui
            .widget(cx, ids!(reader_bookmarks_hint))
            .set_visible(cx, READER_BOOKMARKS.read().unwrap().is_empty());
        self.ui
            .widget(cx, ids!(reader_search_popup_slot))
            .set_visible(cx, self.reader.search_open);
        self.ui
            .widget(cx, ids!(reader_highlights_title))
            .set_visible(
                cx,
                self.reader.note_open && !READER_HIGHLIGHT_JUMPS.read().unwrap().is_empty(),
            );
        self.ui.widget(cx, ids!(reader_highlight_list)).set_visible(
            cx,
            self.reader.note_open && !READER_HIGHLIGHT_JUMPS.read().unwrap().is_empty(),
        );
        self.ui
            .widget(cx, ids!(reader_ai_panel))
            .set_visible(cx, self.reader.ai_open);

        let widths = if self.nav.compact_layout {
            [Size::fill(); 5]
        } else {
            [
                Size::Fixed(320.0),
                Size::Fixed(340.0),
                Size::Fixed(380.0),
                Size::Fixed(340.0),
                Size::Fixed(360.0),
            ]
        };
        for (widget, width) in [
            self.ui.widget(cx, ids!(toc_popup)),
            self.ui.widget(cx, ids!(reader_bookmarks_popup)),
            self.ui.widget(cx, ids!(note_popup)),
            self.ui.widget(cx, ids!(reader_search_popup)),
            self.ui.widget(cx, ids!(reader_ai_panel)),
        ]
        .into_iter()
        .zip(widths)
        {
            if let Some(mut inner) = widget.borrow_mut::<View>() {
                inner.walk.width = width;
            }
        }
        if self.reader.toc_open
            || self.reader.bookmarks_open
            || self.reader.note_open
            || self.reader.search_open
        {
            let in_caption = self.ui.widget(cx, ids!(reader_titlebar)).visible();
            self.sync_reader_popup_arrow_alignment(cx, in_caption);
        }
        self.sync_reader_toolbar_active_states(cx);
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(reader_ai_panel))
            .borrow_mut::<View>()
        {
            let safe = if self.nav.compact_layout {
                self.nav.safe_area_insets
            } else {
                SafeAreaInsets::default()
            };
            // The parent already reserves the top safe area. The full-width
            // AI panel must reserve the side and bottom areas itself.
            panel.layout.padding = Inset {
                left: 12.0 + safe.left,
                right: 12.0 + safe.right,
                top: 12.0,
                bottom: 12.0 + safe.bottom,
            };
        }
        self.ui.widget(cx, ids!(reader_panel_layer)).redraw(cx);
        // Floating contents, bookmarks, notes and search leave the reader's
        // available width alone, so opening them must not repaginate the book.
        if reader_layout_changed {
            self.invalidate_reader_pagination_layout(cx);
        }
    }

    pub(in crate::app) fn close_reader_info_popup(&mut self, cx: &mut Cx) {
        if !self.reader.toc_open
            && !self.reader.bookmarks_open
            && !self.reader.note_open
            && !self.reader.search_open
        {
            return;
        }
        self.reader.toc_open = false;
        self.reader.bookmarks_open = false;
        self.reader.note_open = false;
        self.reader.search_open = false;
        self.reader.pending_toc_first_draw = false;
        self.sync_reader_panel_layout(cx);
    }

    pub(in crate::app) fn finish_toc_first_draw(&mut self, cx: &mut Cx) {
        if !std::mem::take(&mut self.reader.pending_toc_first_draw)
            || !self.nav.on_reader_page
            || !self.reader.toc_open
        {
            return;
        }
        let panel = self.ui.widget(cx, ids!(toc_panel));
        let list = self.ui.widget(cx, ids!(toc_list));
        if panel.borrow::<View>().is_none_or(|view| !view.visible)
            || panel.area().is_empty()
            || (requested_book_is_ready() && list.area().is_empty())
        {
            self.sync_reader_panel_layout(cx);
            self.ui.widget(cx, ids!(reader_panel_layer)).redraw(cx);
        }
    }

    pub(in crate::app) fn refresh_bookmark_button(&self, cx: &mut Cx) {
        self.reader_controls().refresh_bookmark_button(cx)
    }

    pub(in crate::app) fn toggle_reader_bookmark(&mut self, cx: &mut Cx) {
        let Some(snapshot) = self.current_reader_progress_snapshot(cx) else {
            return;
        };
        let remove_id = READER_BOOKMARKS
            .read()
            .unwrap()
            .iter()
            .find_map(|bookmark| {
                bookmark_covers_location(
                    ReaderLocation::decode(&bookmark.location, snapshot.chapter_count),
                    snapshot.location,
                )
                .then(|| bookmark.id.clone())
            });
        let excerpt = PARAGRAPHS
            .read()
            .unwrap()
            .get(snapshot.location.block)
            .map(|block| readwise_core::vocab::annotate::rendered_text(block))
            .unwrap_or_default();
        let excerpt: String = excerpt
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(56)
            .collect();
        let heading = if current_book_is_pdf() {
            if app_language() == AppLanguage::English {
                format!("PDF source page {}", snapshot.location.chapter + 1)
            } else {
                format!("PDF 原始第 {} 页", snapshot.location.chapter + 1)
            }
        } else if app_language() == AppLanguage::English {
            format!("Chapter {}", snapshot.location.chapter + 1)
        } else {
            format!("第 {} 章", snapshot.location.chapter + 1)
        };
        let label = if excerpt.is_empty() {
            heading
        } else {
            format!("{heading} · {excerpt}")
        };
        spawn_bookmark_change(
            snapshot.book_id,
            remove_id,
            snapshot.location.encode(),
            label,
        );
    }

    pub(in crate::app) fn handle_reader_toolbar_tap(&mut self, cx: &mut Cx) {
        if self.nav.on_reader_page
            && self.nav.compact_layout
            && !self.reader.toc_open
            && !self.reader.bookmarks_open
            && !self.reader.note_open
            && !self.reader.search_open
            && self.overlays.card.is_none()
            && !READER_CUSTOMISE_OPEN.load(Ordering::Acquire)
        {
            self.set_reader_toolbar_visible(cx, !self.reader.toolbar_visible);
        }
    }

    pub(in crate::app) fn handle_reader_math_ready_action(
        &mut self,
        cx: &mut Cx,
        ready: &crate::reader_math::Ready,
    ) {
        let accepted = {
            let mut guard = CURRENT_BOOK.write().unwrap();
            guard.as_mut().and_then(|book| {
                let removed = book.math.accept(ready)?;
                for chapter in removed {
                    book.glossed_chapter_chunks[chapter] = None;
                }
                if ready.page.bytes > 0 {
                    book.glossed_chapter_chunks[ready.chapter] = None;
                }
                let current_changed = ready.chapter == self.reader.chapter_idx
                    && book.math.take_pagination_change(ready.chapter);
                let navigation = book.math.take_navigation(ready.chapter);
                if navigation.is_none() {
                    if let Some(chapter) = book.math.waiting_navigation() {
                        book.math.page(chapter, &book.chapters[chapter]);
                    } else {
                        book.math.warm_neighbors(&book.chapters);
                    }
                }
                Some((navigation, current_changed))
            })
        };
        if let Some((navigation, current_changed)) = accepted {
            // Speculative completion must not restart whole-book
            // pagination or touch visible geometry. Apply its revision
            // only when that projected chapter actually becomes visible.
            if current_changed {
                READER_BOOK_PAGINATION_REVISION.fetch_add(1, Ordering::Relaxed);
            }
            if let Some((chapter, block, scroll, persist)) = navigation {
                if self.nav.on_reader_page {
                    self.set_chapter_at(cx, chapter, block, scroll, persist);
                }
            } else if self.nav.on_reader_page
                && ready.page.bytes > 0
                && self.reader.chapter_idx == ready.chapter
            {
                self.refresh_current_chapter(cx);
            }
        }
    }

    pub(in crate::app) fn handle_bookmark_action(
        &mut self,
        cx: &mut Cx,
        bookmark_action: &BookmarkAction,
    ) {
        let active_book_id = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map(|book| book.id.clone());
        match bookmark_action {
            BookmarkAction::Updated { book_id, bookmarks }
                if active_book_id.as_deref() == Some(book_id.as_str()) =>
            {
                *READER_BOOKMARKS.write().unwrap() = bookmarks.clone();
                self.refresh_bookmark_button(cx);
                self.ui
                    .widget(cx, ids!(reader_bookmarks_hint))
                    .set_visible(cx, bookmarks.is_empty());
                self.ui.widget(cx, ids!(reader_bookmark_list)).redraw(cx);
            }
            BookmarkAction::Error { book_id, error }
                if active_book_id.as_deref() == Some(book_id.as_str()) =>
            {
                self.ui.label(cx, ids!(status)).set_text(
                    cx,
                    &format!("{}: {error}", localized("书签操作失败", "Bookmark failed")),
                );
            }
            _ => {}
        }
    }

    pub(in crate::app) fn handle_reader_search_action(
        &mut self,
        cx: &mut Cx,
        action: &ReaderSearchAction,
    ) {
        let ReaderSearchAction::Results {
            book_id,
            query,
            hits,
        } = action;
        let active_book_id = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map(|book| book.id.clone());
        if active_book_id.as_deref() == Some(book_id.as_str()) && self.reader.search_query == *query
        {
            *READER_SEARCH_RESULTS.write().unwrap() = hits.clone();
            self.ui.label(cx, ids!(reader_search_hint)).set_text(
                cx,
                &if app_language() == AppLanguage::English {
                    format!("{} results", hits.len())
                } else {
                    format!("找到 {} 处", hits.len())
                },
            );
            self.ui.widget(cx, ids!(reader_search_list)).redraw(cx);
        }
    }

    pub(in crate::app) fn handle_reader_toolbar_and_panel_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(toc_btn)).clicked(actions)
            || controls.button(cx, ids!(titlebar_toc_btn)).clicked(actions)
        {
            self.reader.toc_open = !self.reader.toc_open;
            self.reader.pending_toc_first_draw = self.reader.toc_open;
            if self.reader.toc_open {
                self.reader.note_open = false;
                self.reader.ai_open = false;
                self.reader.bookmarks_open = false;
                self.reader.search_open = false;
                controls.widget(cx, ids!(toc_list)).redraw(cx);
            }
            self.sync_reader_panel_layout(cx);
            controls.redraw(cx);
        }
        if controls.button(cx, ids!(toc_close_btn)).clicked(actions) {
            self.close_reader_info_popup(cx);
        }
        if controls.button(cx, ids!(notes_btn)).clicked(actions)
            || controls
                .button(cx, ids!(titlebar_notes_btn))
                .clicked(actions)
        {
            self.reader.note_open = !self.reader.note_open;
            if self.reader.note_open {
                self.refresh_reader_highlights(cx);
                self.reader.toc_open = false;
                self.reader.ai_open = false;
                self.reader.bookmarks_open = false;
                self.reader.search_open = false;
            }
            self.sync_reader_panel_layout(cx);
            controls.redraw(cx);
        }
        if controls.button(cx, ids!(reader_ai_btn)).clicked(actions) {
            let visible = !self.reader.ai_open;
            self.set_reader_ai_visible(cx, visible);
        }
        if controls.button(cx, ids!(reader_ai_close)).clicked(actions) {
            self.set_reader_ai_visible(cx, false);
        }
        if controls
            .button(cx, ids!(reader_bookmarks_btn))
            .clicked(actions)
            || controls
                .button(cx, ids!(titlebar_bookmarks_btn))
                .clicked(actions)
        {
            self.reader.bookmarks_open = !self.reader.bookmarks_open;
            if self.reader.bookmarks_open {
                self.reader.toc_open = false;
                self.reader.note_open = false;
                self.reader.ai_open = false;
                self.reader.search_open = false;
                controls.widget(cx, ids!(reader_bookmark_list)).redraw(cx);
            }
            self.sync_reader_panel_layout(cx);
            controls.redraw(cx);
        }
        if controls
            .button(cx, ids!(reader_bookmarks_close))
            .clicked(actions)
        {
            self.reader.bookmarks_open = false;
            self.sync_reader_panel_layout(cx);
        }
        if controls
            .button(cx, ids!(reader_search_btn))
            .clicked(actions)
            || controls
                .button(cx, ids!(titlebar_search_btn))
                .clicked(actions)
        {
            self.reader.search_open = !self.reader.search_open;
            if self.reader.search_open {
                self.reader.toc_open = false;
                self.reader.note_open = false;
                self.reader.ai_open = false;
                self.reader.bookmarks_open = false;
            }
            self.sync_reader_panel_layout(cx);
            controls.redraw(cx);
        }
        if controls
            .button(cx, ids!(reader_search_close))
            .clicked(actions)
        {
            self.reader.search_open = false;
            self.sync_reader_panel_layout(cx);
        }
        let search_return = controls
            .text_input(cx, ids!(reader_search_input))
            .returned(actions);
        if controls
            .button(cx, ids!(reader_search_submit))
            .clicked(actions)
            || search_return.is_some()
        {
            let query = controls
                .text_input(cx, ids!(reader_search_input))
                .text()
                .trim()
                .to_string();
            self.reader.search_query = query.clone();
            READER_SEARCH_RESULTS.write().unwrap().clear();
            controls.widget(cx, ids!(reader_search_list)).redraw(cx);
            if let Some(book_id) = CURRENT_BOOK
                .read()
                .unwrap()
                .as_ref()
                .map(|book| book.id.clone())
            {
                controls
                    .label(cx, ids!(reader_search_hint))
                    .set_text(cx, localized("正在搜索…", "Searching…"));
                spawn_reader_search(book_id, query);
            }
        }
        let bookmark_list = controls
            .widget(cx, ids!(reader_bookmark_list))
            .portal_list(cx, ids!(list));
        for (item_id, item) in bookmark_list.items_with_actions(actions) {
            if item.button(cx, ids!(jump_btn)).clicked(actions) {
                let bookmark = READER_BOOKMARKS.read().unwrap().get(item_id).cloned();
                if let Some(bookmark) = bookmark {
                    let chapter_count = CURRENT_BOOK
                        .read()
                        .unwrap()
                        .as_ref()
                        .map_or(0, |book| book.chapters.len());
                    let location = ReaderLocation::decode(&bookmark.location, chapter_count);
                    self.set_chapter_at(
                        cx,
                        location.chapter,
                        location.block,
                        location.scroll,
                        true,
                    );
                    if let (Some(source), Some(mut reader)) = (
                        location.source,
                        controls
                            .widget(cx, ids!(chapter_list))
                            .borrow_mut::<ChapterList>(),
                    ) {
                        reader.pager.requested_source = Some((location.block, source));
                    }
                    self.reader.bookmarks_open = false;
                    self.sync_reader_panel_layout(cx);
                }
            }
        }
        let search_list = controls
            .widget(cx, ids!(reader_search_list))
            .portal_list(cx, ids!(list));
        for (item_id, item) in search_list.items_with_actions(actions) {
            if item.button(cx, ids!(jump_btn)).clicked(actions) {
                let hit = READER_SEARCH_RESULTS.read().unwrap().get(item_id).cloned();
                if let Some(hit) = hit {
                    self.set_chapter_at(cx, hit.chapter, hit.block, 0.0, true);
                    self.reader.search_open = false;
                    self.sync_reader_panel_layout(cx);
                }
            }
        }
        let highlight_list = controls
            .widget(cx, ids!(reader_highlight_list))
            .portal_list(cx, ids!(list));
        for (item_id, item) in highlight_list.items_with_actions(actions) {
            if item.button(cx, ids!(jump_btn)).clicked(actions) {
                let hit = READER_HIGHLIGHT_JUMPS.read().unwrap().get(item_id).cloned();
                if let Some(hit) = hit {
                    self.set_chapter_at(cx, hit.chapter, hit.block, 0.0, true);
                    self.reader.note_open = false;
                    self.sync_reader_panel_layout(cx);
                }
            }
        }
        let toc_list = controls
            .widget(cx, ids!(toc_list))
            .shelf_list(cx, ids!(list));
        for (item_id, item) in toc_list.items_with_actions(actions) {
            if item.button(cx, ids!(toc_item_btn)).clicked(actions) {
                let target = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .and_then(|book| book.toc.get(item_id).cloned());
                if let Some(target) = target {
                    let block = CURRENT_BOOK
                        .write()
                        .unwrap()
                        .as_mut()
                        .and_then(|book| build_chapter_chunks(book, target.chapter))
                        .map(|chunks| {
                            target
                                .fragment
                                .as_deref()
                                .map_or(0, |fragment| reader_anchor_block(&chunks, fragment))
                        })
                        .unwrap_or(0);
                    self.set_chapter_at(cx, target.chapter, block, 0.0, true);
                    self.reader.toc_open = false;
                    self.sync_reader_panel_layout(cx);
                    controls.redraw(cx);
                }
            }
        }
        let note_list = controls
            .widget(cx, ids!(note_list))
            .portal_list(cx, ids!(list));
        for (item_id, item) in note_list.items_with_actions(actions) {
            if item.button(cx, ids!(note_save_btn)).clicked(actions) {
                let note = NOTES.read().unwrap().entry_for_item_id(item_id).cloned();
                let book_id = CURRENT_BOOK.read().unwrap().as_ref().map(|b| b.id.clone());
                if let (Some(note), Some(book_id)) = (note, book_id) {
                    let (quote, _) = split_note_content(&note.content);
                    let body = item.text_input(cx, ids!(note_body_input)).text();
                    let content = format_note_content(quote, &body);
                    controls
                        .label(cx, ids!(note_hint))
                        .set_text(cx, localized("保存中…", "Saving…"));
                    spawn_update_note(book_id, note.id, content);
                }
            }
            if item.button(cx, ids!(note_delete_btn)).clicked(actions) {
                let note_id = NOTES
                    .read()
                    .unwrap()
                    .entry_for_item_id(item_id)
                    .map(|note| note.id.clone());
                let book_id = CURRENT_BOOK.read().unwrap().as_ref().map(|b| b.id.clone());
                if let (Some(book_id), Some(note_id)) = (book_id, note_id) {
                    controls
                        .label(cx, ids!(note_hint))
                        .set_text(cx, localized("删除中…", "Deleting…"));
                    spawn_delete_note(book_id, note_id);
                }
            }
        }
    }
}
