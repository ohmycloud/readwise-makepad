//! Bookshelf projection, tag/view controls, book action menu, rename/tag/delete modals, and shelf actions.

use crate::app::*;

impl App {
    pub(in crate::app) fn sync_library_view_controls(&self, cx: &mut Cx, mode: LibraryViewMode) {
        self.ui
            .radio_button(cx, ids!(library_view_list))
            .set_active(cx, mode == LibraryViewMode::List, Animate::No);
        self.ui
            .radio_button(cx, ids!(library_view_grid))
            .set_active(cx, mode == LibraryViewMode::Grid, Animate::No);
    }

    pub(in crate::app) fn set_library_view_mode(&mut self, cx: &mut Cx, mode: LibraryViewMode) {
        self.close_library_action_menu(cx);
        if *LIBRARY_VIEW_MODE.read().unwrap() == mode {
            self.sync_library_view_controls(cx, mode);
            return;
        }
        *LIBRARY_VIEW_MODE.write().unwrap() = mode;
        self.sync_library_view_controls(cx, mode);
        self.ui.widget(cx, ids!(book_shelf)).redraw(cx);
        self.persist_reader_settings(cx);
    }

    pub(in crate::app) fn available_shelf_tags() -> Vec<String> {
        let shelf = SHELF.read().unwrap();
        let mut tags = shelf
            .iter()
            .flat_map(|book| book.tags.iter().cloned())
            .collect::<Vec<_>>();
        tags.sort_by_key(|tag| tag.to_lowercase());
        tags.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
        tags
    }

    pub(in crate::app) fn refresh_shelf_projection(&mut self, cx: &mut Cx) {
        let tags = Self::available_shelf_tags();
        if self.library.tag_filter.as_ref().is_some_and(|selected| {
            selected != WANT_TO_READ_FILTER
                && selected != READING_FILTER
                && selected != COMPLETED_FILTER
                && !tags.iter().any(|tag| tag.eq_ignore_ascii_case(selected))
        }) {
            self.library.tag_filter = None;
        }

        let all = SHELF.read().unwrap().clone();
        let visible = shelf_items_for_tag(&all, self.library.tag_filter.as_deref());
        let visible_count = visible.len();
        let total = all.len();
        SHELF_VISIBLE.write().unwrap().replace(visible);

        let mut labels = Vec::with_capacity(tags.len() + 2);
        labels.push(tr("all_tags").to_string());
        labels.push(tr("want_to_read").to_string());
        labels.push(tr("reading_books").to_string());
        labels.push(tr("completed_books").to_string());
        labels.extend(tags.iter().cloned());
        let selected_index = self
            .library
            .tag_filter
            .as_ref()
            .and_then(|selected| {
                if selected == WANT_TO_READ_FILTER {
                    Some(1)
                } else if selected == READING_FILTER {
                    Some(2)
                } else if selected == COMPLETED_FILTER {
                    Some(3)
                } else {
                    tags.iter()
                        .position(|tag| tag.eq_ignore_ascii_case(selected))
                        .map(|index| index + 4)
                }
            })
            .unwrap_or(0);
        let dropdown = self.ui.drop_down(cx, ids!(library_tag_filter));
        dropdown.set_labels(cx, labels);
        dropdown.set_selected_item(cx, selected_index);

        let summary = if app_language() == AppLanguage::English {
            format!("Showing {visible_count} of {total} books")
        } else {
            format!("显示 {visible_count} / {total} 本")
        };
        self.ui
            .label(cx, ids!(library_filter_summary))
            .set_text(cx, &summary);

        let is_filtered_empty = total > 0 && visible_count == 0;
        let is_want_to_read_filter =
            self.library.tag_filter.as_deref() == Some(WANT_TO_READ_FILTER);
        self.ui.label(cx, ids!(library_empty_title)).set_text(
            cx,
            if is_filtered_empty && is_want_to_read_filter {
                tr("want_to_read_empty")
            } else if is_filtered_empty {
                tr("no_tag_matches")
            } else {
                tr("library_empty")
            },
        );
        self.ui.label(cx, ids!(library_empty_hint)).set_text(
            cx,
            if is_filtered_empty && is_want_to_read_filter {
                tr("want_to_read_empty_hint")
            } else if is_filtered_empty {
                tr("no_tag_matches_hint")
            } else if cfg!(any(target_os = "android", target_os = "ios")) {
                localized(
                    "点击右上角“导入书籍”从系统文件选择器中添加 EPUB / PDF",
                    "Choose Import books in the top-right corner to add EPUB / PDF files",
                )
            } else if cfg!(any(
                target_os = "macos",
                target_os = "windows",
                target_os = "linux"
            )) {
                localized(
                    "点击右上角“导入书籍”，或把 EPUB / PDF 拖进窗口",
                    "Choose Import books in the top-right corner, or drop an EPUB / PDF here",
                )
            } else {
                tr("library_empty_hint")
            },
        );
        let (show_empty, show_shelf) = library_surface_visibility(visible_count);
        self.ui
            .widget(cx, ids!(library_empty))
            .set_visible(cx, show_empty);
        self.ui
            .widget(cx, ids!(book_shelf))
            .set_visible(cx, show_shelf);
        self.ui.widget(cx, ids!(book_shelf)).redraw(cx);
        self.ui.widget(cx, ids!(page_library)).redraw(cx);
        self.sync_reading_home(cx);
    }

    pub(in crate::app) fn set_library_tag_filter(&mut self, cx: &mut Cx, index: usize) {
        self.close_library_action_menu(cx);
        self.library.tag_filter = match index {
            0 => None,
            1 => Some(WANT_TO_READ_FILTER.to_string()),
            2 => Some(READING_FILTER.to_string()),
            3 => Some(COMPLETED_FILTER.to_string()),
            index => Self::available_shelf_tags().get(index - 4).cloned(),
        };
        self.refresh_shelf_projection(cx);
    }

    pub(in crate::app) fn library_action_book(&self) -> Option<ShelfItem> {
        let book_id = self.library.action_book_id.as_deref()?;
        SHELF
            .read()
            .unwrap()
            .iter()
            .find(|book| book.id == book_id)
            .cloned()
    }

    pub(in crate::app) fn position_library_action_menu(
        &self,
        cx: &mut Cx,
        use_measured_height: bool,
    ) -> bool {
        let Some(anchor) = self.library.action_anchor else {
            return false;
        };
        let viewport = self
            .ui
            .widget(cx, ids!(library_body))
            .area()
            .clipped_rect(cx);
        if viewport.size.x <= 0.0 || viewport.size.y <= 0.0 {
            return false;
        }
        let menu = self.ui.view(cx, ids!(library_action_menu));
        let measured_height = menu.area().rect(cx).size.y;
        let menu_height = if use_measured_height && measured_height > 0.0 {
            measured_height
        } else {
            LIBRARY_ACTION_MENU_ESTIMATED_HEIGHT
        };
        let (position, width) = library_action_menu_geometry(viewport, anchor, menu_height);
        let Some(mut inner) = menu.borrow_mut() else {
            return false;
        };
        let old_position = inner.walk.abs_pos;
        let old_width = match inner.walk.width {
            Size::Fixed(value) => value,
            _ => -1.0,
        };
        let changed = old_position
            .map(|old| (old.x - position.x).abs() > 0.5 || (old.y - position.y).abs() > 0.5)
            .unwrap_or(true)
            || (old_width - width).abs() > 0.5;
        inner.walk.abs_pos = Some(position);
        inner.walk.width = Size::Fixed(width);
        changed
    }

    pub(in crate::app) fn open_library_action_menu(
        &mut self,
        cx: &mut Cx,
        book: &ShelfItem,
        anchor: Rect,
    ) {
        self.library.action_book_id = Some(book.id.clone());
        self.library.action_anchor = Some(anchor);
        self.ui.widget(cx, ids!(library_want_to_read)).set_text(
            cx,
            tr(if book.want_to_read {
                "remove_want_to_read"
            } else {
                "add_want_to_read"
            }),
        );
        self.ui
            .widget(cx, ids!(library_action_dismiss))
            .set_visible(cx, true);
        self.ui
            .widget(cx, ids!(library_action_menu))
            .set_visible(cx, true);
        self.position_library_action_menu(cx, false);
        self.library.pending_action_layout = true;
        self.ui.widget(cx, ids!(library_action_layer)).redraw(cx);
    }

    pub(in crate::app) fn close_library_action_menu(&mut self, cx: &mut Cx) {
        self.library.action_book_id = None;
        self.library.action_anchor = None;
        self.library.pending_action_layout = false;
        self.ui
            .widget(cx, ids!(library_action_dismiss))
            .set_visible(cx, false);
        self.ui
            .widget(cx, ids!(library_action_menu))
            .set_visible(cx, false);
        self.ui.widget(cx, ids!(library_action_layer)).redraw(cx);
    }

    pub(in crate::app) fn open_library_rename_editor(&mut self, cx: &mut Cx, book: &ShelfItem) {
        self.close_library_action_menu(cx);
        self.library.editing_book_title_id = Some(book.id.clone());
        self.ui
            .text_input(cx, ids!(library_rename_input))
            .set_text(cx, &book.title);
        self.ui
            .label(cx, ids!(library_rename_status))
            .set_text(cx, "");
        self.ui.modal(cx, ids!(library_rename_modal)).open(cx);
    }

    pub(in crate::app) fn save_library_rename(&mut self, cx: &mut Cx) {
        let Some(book_id) = self.library.editing_book_title_id.clone() else {
            return;
        };
        let title = self.ui.text_input(cx, ids!(library_rename_input)).text();
        if let Err(error) = readwise_core::books::normalize_book_title(&title) {
            self.ui.label(cx, ids!(library_rename_status)).set_text(
                cx,
                &if app_language() == AppLanguage::English {
                    "Enter a title between 1 and 300 characters.".to_string()
                } else {
                    error
                },
            );
            return;
        }
        self.ui
            .label(cx, ids!(library_rename_status))
            .set_text(cx, localized("正在保存书名…", "Saving title…"));
        spawn_rename_book(book_id, title);
    }

    pub(in crate::app) fn open_library_tag_editor(&mut self, cx: &mut Cx, book: &ShelfItem) {
        self.close_library_action_menu(cx);
        self.library.editing_book_tags_id = Some(book.id.clone());
        self.ui.label(cx, ids!(library_tag_modal_title)).set_text(
            cx,
            &if app_language() == AppLanguage::English {
                format!("Edit Tags · {}", book.title)
            } else {
                format!("编辑标签 · {}", book.title)
            },
        );
        self.ui
            .text_input(cx, ids!(library_tag_input))
            .set_text(cx, &book.tags.join(", "));
        self.ui.label(cx, ids!(library_tag_status)).set_text(cx, "");
        self.ui.modal(cx, ids!(library_tag_modal)).open(cx);
    }

    pub(in crate::app) fn save_library_tag_editor(&mut self, cx: &mut Cx) {
        let Some(book_id) = self.library.editing_book_tags_id.clone() else {
            return;
        };
        let input = self.ui.text_input(cx, ids!(library_tag_input)).text();
        let raw_tags = input
            .split([',', '，', ';', '；'])
            .map(str::to_string)
            .collect::<Vec<_>>();
        let tags = match readwise_core::books::normalize_book_tags(&raw_tags) {
            Ok(tags) => tags,
            Err(error) => {
                self.ui.label(cx, ids!(library_tag_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        "Use up to 8 tags, each no longer than 24 characters.".to_string()
                    } else {
                        error
                    },
                );
                return;
            }
        };
        self.ui
            .label(cx, ids!(library_tag_status))
            .set_text(cx, localized("正在保存标签…", "Saving tags…"));
        spawn_set_book_tags(book_id, tags);
    }

    pub(in crate::app) fn open_delete_book_confirmation(&mut self, cx: &mut Cx, book: &ShelfItem) {
        self.close_library_action_menu(cx);
        self.library.pending_delete_book = Some((book.id.clone(), book.title.clone()));
        let message = if app_language() == AppLanguage::English {
            format!(
                "Delete “{}” from ReadWise? Reading progress, notes, and highlights will also be removed. The original book file outside the app is not affected.",
                book.title
            )
        } else {
            format!(
                "确定要从 ReadWise 删除《{}》吗？阅读进度、笔记和高亮也会一并删除。应用外的原始书籍文件不受影响。",
                book.title
            )
        };
        self.ui
            .label(cx, ids!(library_delete_modal_message))
            .set_text(cx, &message);
        self.ui.modal(cx, ids!(library_delete_modal)).open(cx);
    }

    pub(in crate::app) fn handle_library_book_card_actions(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        card: &WidgetRef,
        book: &ShelfItem,
        library_menu_was_open: bool,
    ) {
        let more_button = card.button(cx, ids!(more_btn));
        if more_button.clicked(actions) {
            if !library_menu_was_open {
                self.open_library_action_menu(cx, book, more_button.area().clipped_rect(cx));
            }
            return;
        }
        if let Some(action) = actions.find_widget_action(card.widget_uid()) {
            if let ViewAction::FingerUp(event) = action.cast() {
                if library_card_release_opens_reader(
                    library_menu_was_open,
                    event.is_over,
                    event.was_tap(),
                ) {
                    self.open_book_for_reading(cx, book.clone());
                }
            }
        }
    }

    pub(in crate::app) fn cancel_delete_book_confirmation(&mut self, cx: &mut Cx) {
        self.library.pending_delete_book = None;
        self.ui.modal(cx, ids!(library_delete_modal)).close(cx);
    }

    pub(in crate::app) fn confirm_delete_book(&mut self, cx: &mut Cx) {
        let Some((book_id, title)) = self.library.pending_delete_book.take() else {
            self.ui.modal(cx, ids!(library_delete_modal)).close(cx);
            return;
        };
        self.ui.modal(cx, ids!(library_delete_modal)).close(cx);
        self.ui.label(cx, ids!(library_hint)).set_text(
            cx,
            &if app_language() == AppLanguage::English {
                format!("Deleting “{title}”…")
            } else {
                format!("正在删除《{title}》…")
            },
        );
        spawn_delete(book_id, title);
    }

    pub(in crate::app) fn handle_shelf_action(&mut self, cx: &mut Cx, shelf: &ShelfAction) {
        match shelf {
            ShelfAction::CoverReady { book_id, path } => {
                update_shelf_cover(&mut SHELF.write().unwrap(), book_id, path);
                let changed =
                    update_shelf_cover(&mut SHELF_VISIBLE.write().unwrap().entries, book_id, path);
                if changed {
                    // Cover-only projection: keep revision, filtering,
                    // current row, scroll motion and reader state intact.
                    SHELF_COVER_REVISION.fetch_add(1, Ordering::Relaxed);
                    self.ui.widget(cx, ids!(book_shelf)).redraw(cx);
                }
            }
            ShelfAction::Loaded {
                items,
                imported,
                import_error,
            } => {
                self.library.shelf_ready = true;
                reader_prepare::warm_recent();
                spawn_pdf_cover_backfill();
                if !INITIAL_LIBRARY_READY_LOGGED.swap(true, Ordering::Relaxed) {
                    if let Some(elapsed) = startup_elapsed_ms() {
                        ::log::info!("Startup: library projection ready in {elapsed}ms");
                    }
                }
                self.refresh_shelf_projection(cx);
                let hint = if let Some(error) = import_error {
                    if *imported > 0 {
                        if app_language() == AppLanguage::English {
                            format!("{items} books ({imported} added; some files failed: {error})")
                        } else {
                            format!("共 {items} 本（新增 {imported} 本，另有文件失败：{error}）")
                        }
                    } else if app_language() == AppLanguage::English {
                        format!("Import failed: {error} · {items} books")
                    } else {
                        format!("导入失败：{error} · 当前共 {items} 本")
                    }
                } else if *imported > 0 {
                    if app_language() == AppLanguage::English {
                        format!("{items} books ({imported} added)")
                    } else {
                        format!("共 {items} 本（本次新增 {imported} 本）")
                    }
                } else if cfg!(any(target_os = "android", target_os = "ios")) {
                    if app_language() == AppLanguage::English {
                        format!("{items} books · Choose Import books to add EPUB / PDF")
                    } else {
                        format!("共 {items} 本 · 点击“导入书籍”添加 EPUB / PDF")
                    }
                } else if cfg!(any(
                    target_os = "macos",
                    target_os = "windows",
                    target_os = "linux"
                )) && app_language() == AppLanguage::English
                {
                    format!("{items} books · Choose Import books or drop an EPUB / PDF here")
                } else if cfg!(any(
                    target_os = "macos",
                    target_os = "windows",
                    target_os = "linux"
                )) {
                    format!("共 {items} 本 · 点击“导入书籍”或拖入 EPUB / PDF")
                } else if app_language() == AppLanguage::English {
                    format!("{items} books · Drop an EPUB / PDF or place it in the import folder")
                } else {
                    format!("共 {items} 本 · 拖入 EPUB / PDF 或放进 import 目录添加")
                };
                self.ui.label(cx, ids!(library_hint)).set_text(cx, &hint);
                self.ui.redraw(cx);
                if std::mem::take(&mut self.library.pending_last_read_open)
                    && self.nav.active_page == AppPage::ReadingHome
                {
                    if let Some(book) = Self::reading_home_book() {
                        self.open_book_for_reading(cx, book);
                    }
                }
            }
            ShelfAction::TagsSaved { items } => {
                self.library.editing_book_tags_id = None;
                self.ui.modal(cx, ids!(library_tag_modal)).close(cx);
                self.refresh_shelf_projection(cx);
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Tags saved · {items} books")
                    } else {
                        format!("标签已保存 · 共 {items} 本")
                    },
                );
            }
            ShelfAction::Renamed {
                items,
                book_id,
                title,
            } => {
                self.library.editing_book_title_id = None;
                self.ui.modal(cx, ids!(library_rename_modal)).close(cx);
                if let Some(item) = CURRENT_ITEM.write().unwrap().as_mut() {
                    if item.id == *book_id {
                        item.title = title.clone();
                    }
                }
                if let Some(book) = CURRENT_BOOK.write().unwrap().as_mut() {
                    if book.id == *book_id {
                        book.title = title.clone();
                    }
                }
                self.refresh_shelf_projection(cx);
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Renamed to “{title}” · {items} books")
                    } else {
                        format!("已重命名为《{title}》 · 共 {items} 本")
                    },
                );
            }
            ShelfAction::WantToReadChanged {
                items,
                book_id,
                enabled,
            } => {
                if let Some(item) = CURRENT_ITEM.write().unwrap().as_mut() {
                    if item.id == *book_id {
                        item.want_to_read = *enabled;
                    }
                }
                self.refresh_shelf_projection(cx);
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!(
                            "{} Want to Read · {items} books",
                            if *enabled { "Added to" } else { "Removed from" }
                        )
                    } else if *enabled {
                        format!("已加入欲读清单 · 共 {items} 本")
                    } else {
                        format!("已移出欲读清单 · 共 {items} 本")
                    },
                );
            }
            ShelfAction::MarkedCompleted {
                items,
                book_id,
                title,
            } => {
                if let Some(item) = CURRENT_ITEM.write().unwrap().as_mut() {
                    if item.id == *book_id {
                        item.status = "completed".to_string();
                        if item.progress_total > 0 {
                            item.progress_current = item.progress_total;
                        }
                    }
                }
                self.refresh_shelf_projection(cx);
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Marked “{title}” as finished · {items} books")
                    } else {
                        format!("已将《{title}》标记为读完 · 共 {items} 本")
                    },
                );
            }
            ShelfAction::TagError(e) => {
                self.ui.label(cx, ids!(library_tag_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Failed to save tags: {e}")
                    } else {
                        format!("标签保存失败：{e}")
                    },
                );
            }
            ShelfAction::UpdateError(e) => {
                let message = if app_language() == AppLanguage::English {
                    format!("Failed to update book: {e}")
                } else {
                    format!("更新书籍失败：{e}")
                };
                if self.library.editing_book_title_id.is_some() {
                    self.ui
                        .label(cx, ids!(library_rename_status))
                        .set_text(cx, &message);
                } else {
                    self.ui.label(cx, ids!(library_hint)).set_text(cx, &message);
                }
            }
            ShelfAction::Deleted { items, title } => {
                self.refresh_shelf_projection(cx);
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Deleted “{title}” · {items} books")
                    } else {
                        format!("已删除《{title}》 · 共 {items} 本")
                    },
                );
            }
            ShelfAction::DeleteError(e) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Failed to delete book: {e}")
                    } else {
                        format!("删除书籍失败：{e}")
                    },
                );
            }
            ShelfAction::Error(e) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Failed to load library: {e}")
                    } else {
                        format!("书架加载失败: {e}")
                    },
                );
            }
        }
    }

    pub(in crate::app) fn handle_library_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
        library_action_menu_was_open: bool,
    ) {
        if let Some(index) = controls
            .drop_down(cx, ids!(library_tag_filter))
            .selected(actions)
        {
            self.set_library_tag_filter(cx, index);
        }
        if controls
            .button(cx, ids!(library_tag_cancel))
            .clicked(actions)
            || controls
                .modal(cx, ids!(library_tag_modal))
                .dismissed(actions)
        {
            self.library.editing_book_tags_id = None;
            controls.modal(cx, ids!(library_tag_modal)).close(cx);
        }
        if controls.button(cx, ids!(library_tag_save)).clicked(actions)
            || controls
                .text_input(cx, ids!(library_tag_input))
                .returned(actions)
                .is_some()
        {
            self.save_library_tag_editor(cx);
        }
        if controls
            .button(cx, ids!(library_delete_cancel))
            .clicked(actions)
            || controls
                .modal(cx, ids!(library_delete_modal))
                .dismissed(actions)
        {
            self.cancel_delete_book_confirmation(cx);
        }
        if controls
            .button(cx, ids!(library_delete_confirm))
            .clicked(actions)
        {
            self.confirm_delete_book(cx);
        }
        if controls
            .button(cx, ids!(library_rename_cancel))
            .clicked(actions)
            || controls
                .modal(cx, ids!(library_rename_modal))
                .dismissed(actions)
        {
            self.library.editing_book_title_id = None;
            controls.modal(cx, ids!(library_rename_modal)).close(cx);
        }
        if controls
            .button(cx, ids!(library_rename_save))
            .clicked(actions)
            || controls
                .text_input(cx, ids!(library_rename_input))
                .returned(actions)
                .is_some()
        {
            self.save_library_rename(cx);
        }

        if controls
            .button(cx, ids!(library_share_book))
            .clicked(actions)
        {
            if let Some(book) = self.library_action_book() {
                let shared = if book.author.trim().is_empty() {
                    book.title
                } else {
                    format!("{} — {}", book.title, book.author)
                };
                cx.copy_to_clipboard(&shared);
                self.close_library_action_menu(cx);
                controls.label(cx, ids!(library_hint)).set_text(
                    cx,
                    localized(
                        "书籍信息已复制，可粘贴到其他应用分享",
                        "Book details copied; paste them into another app to share",
                    ),
                );
            }
        }
        if controls
            .button(cx, ids!(library_want_to_read))
            .clicked(actions)
        {
            if let Some(book) = self.library_action_book() {
                let enabled = !book.want_to_read;
                self.close_library_action_menu(cx);
                controls
                    .label(cx, ids!(library_hint))
                    .set_text(cx, localized("正在更新欲读清单…", "Updating Want to Read…"));
                spawn_set_book_want_to_read(book.id, enabled);
            }
        }
        if controls
            .button(cx, ids!(library_add_collection))
            .clicked(actions)
        {
            if let Some(book) = self.library_action_book() {
                self.open_library_tag_editor(cx, &book);
            }
        }
        if controls
            .button(cx, ids!(library_mark_finished))
            .clicked(actions)
        {
            if let Some(book) = self.library_action_book() {
                self.close_library_action_menu(cx);
                controls
                    .label(cx, ids!(library_hint))
                    .set_text(cx, localized("正在标记为已读完…", "Marking as finished…"));
                spawn_mark_book_completed(book.id, book.title);
            }
        }
        if controls
            .button(cx, ids!(library_rename_book))
            .clicked(actions)
        {
            if let Some(book) = self.library_action_book() {
                self.open_library_rename_editor(cx, &book);
            }
        }
        if controls
            .button(cx, ids!(library_delete_book))
            .clicked(actions)
        {
            if let Some(book) = self.library_action_book() {
                self.open_delete_book_confirmation(cx, &book);
            }
        }
        if controls
            .view(cx, ids!(library_action_dismiss))
            .finger_up(actions)
            .is_some()
        {
            self.close_library_action_menu(cx);
        }
        if controls
            .button(cx, ids!(image_viewer_close))
            .clicked(actions)
            || controls
                .modal(cx, ids!(reader_image_modal))
                .dismissed(actions)
        {
            controls.modal(cx, ids!(reader_image_modal)).close(cx);
        }

        if let Some(index) = controls
            .radio_button_set(cx, ids_array!(library_view_list, library_view_grid))
            .selected(cx, actions)
        {
            self.set_library_view_mode(
                cx,
                if index == 0 {
                    LibraryViewMode::List
                } else {
                    LibraryViewMode::Grid
                },
            );
        }

        let shelf_view_mode = *LIBRARY_VIEW_MODE.read().unwrap();
        let grid_columns = controls
            .widget(cx, ids!(book_shelf))
            .borrow::<BookShelf>()
            .map(|shelf| shelf.grid_columns())
            .unwrap_or_else(|| shelf_grid_columns_for_width(cx.display_context.screen_size.x));
        let shelf_list = controls
            .widget(cx, ids!(book_shelf))
            .shelf_list(cx, ids!(list));
        for (item_id, item) in shelf_list.items_with_actions(actions) {
            if shelf_view_mode == LibraryViewMode::Grid {
                for (column, cell_id) in [
                    id!(grid_cell_0),
                    id!(grid_cell_1),
                    id!(grid_cell_2),
                    id!(grid_cell_3),
                    id!(grid_cell_4),
                    id!(grid_cell_5),
                ]
                .into_iter()
                .enumerate()
                .take(grid_columns)
                {
                    let book = {
                        let shelf = SHELF_VISIBLE.read().unwrap();
                        shelf_grid_book_index(item_id, column, grid_columns, shelf.entries.len())
                            .and_then(|book_index| shelf.entry_for_item_id(book_index).cloned())
                    };
                    let Some(book) = book else { continue };
                    let card = item.widget(cx, &[cell_id, id!(grid_card)]);
                    self.handle_library_book_card_actions(
                        cx,
                        actions,
                        &card,
                        &book,
                        library_action_menu_was_open,
                    );
                }
            } else {
                let book = SHELF_VISIBLE
                    .read()
                    .unwrap()
                    .entry_for_item_id(item_id)
                    .cloned();
                if let Some(book) = book {
                    self.handle_library_book_card_actions(
                        cx,
                        actions,
                        &item,
                        &book,
                        library_action_menu_was_open,
                    );
                }
            }
        }
    }
}
