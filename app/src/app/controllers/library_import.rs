//! Book import modal, LAN transfer session orchestration, and platform file-picker actions.

use crate::app::*;

impl App {
    pub(in crate::app) fn configure_library_import_layout(&self, cx: &mut Cx) {
        let size = self.nav.responsive_window_size;
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        let insets = self.nav.safe_area_insets;
        let available = dvec2(
            (size.x - insets.left - insets.right).max(1.0),
            (size.y - insets.top - insets.bottom).max(1.0),
        );
        // Match the chooser's 16px padding, 28px title, 44px buttons and
        // 12px gaps, so the scrolling body leaves no blank row before Close.
        let choice_count = usize::from(cfg!(any(
            target_os = "android",
            target_os = "ios",
            target_os = "macos",
            target_os = "windows",
            target_os = "linux"
        ))) + 1;
        let preferred_height = if self.library.lan_transfer_mode {
            460.0
        } else {
            116.0 + 56.0 * choice_count as f64
        };
        let card = dvec2(
            (available.x - 24.0).clamp(1.0, 480.0),
            (available.y - 24.0).clamp(1.0, preferred_height),
        );
        let content = self.ui.widget(cx, ids!(library_import_modal.content));
        if let Some(mut view) = content.borrow_mut::<View>() {
            view.walk.abs_pos = Some(dvec2(insets.left, insets.top) + (available - card) * 0.5);
            view.walk.width = Size::Fixed(card.x);
            view.walk.height = Size::Fixed(card.y);
        };
    }

    pub(in crate::app) fn sync_library_import_dialog(&self, cx: &mut Cx) {
        for (id, zh, en) in [
            (id!(library_import_title), "导入书籍", "Import books"),
            (id!(library_import_local), "本机文件", "Files on this device"),
            (id!(library_import_lan), "局域网传书", "Wi-Fi transfer"),
            (id!(library_import_copy), "复制网址", "Copy address"),
            (id!(library_import_background), "允许后台接收", "Allow background receiving"),
            (id!(library_import_restart), "重新开启", "Start again"),
            (id!(library_import_stop), "停止接收", "Stop receiving"),
            (id!(library_import_close), "关闭界面", "Close screen"),
            (id!(library_import_instructions),
                "两台设备连接同一 Wi-Fi，在电脑浏览器打开下方网址，选择 EPUB / PDF 上传（每本最大 200 MB）。",
                "Connect both devices to the same Wi-Fi. Open the address below in a computer browser and upload EPUB / PDF files (up to 200 MB each)."),
        ] {
            self.ui.widget(cx, &[id]).set_text(cx, localized(zh, en));
        }
        self.ui
            .widget(cx, ids!(library_import_choices))
            .set_visible(cx, !self.library.lan_transfer_mode);
        self.ui
            .widget(cx, ids!(library_import_receiver))
            .set_visible(cx, self.library.lan_transfer_mode);
        self.ui
            .widget(cx, ids!(library_import_address))
            .set_visible(cx, self.library.lan_transfer.is_some());
        self.ui
            .widget(cx, ids!(library_import_stop))
            .set_visible(cx, self.library.lan_transfer.is_some());
        self.ui
            .widget(cx, ids!(library_import_restart))
            .set_visible(
                cx,
                self.library.lan_transfer_mode && self.library.lan_transfer.is_none(),
            );
        let urls = self
            .library
            .lan_transfer
            .as_ref()
            .map(|s| s.urls.join("\n"))
            .unwrap_or_default();
        self.ui
            .text_input(cx, ids!(library_import_urls))
            .set_text(cx, &urls);
        self.ui
            .widget(cx, ids!(library_import_status))
            .set_text(cx, &self.library.lan_transfer_status);
        self.ui
            .widget(cx, ids!(library_import_status))
            .set_visible(cx, !self.library.lan_transfer_status.is_empty());
        self.configure_library_import_layout(cx);
        if self.library.import_dialog_open
            && !self.ui.modal(cx, ids!(library_import_modal)).is_open()
        {
            self.ui.modal(cx, ids!(library_import_modal)).open(cx);
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn open_library_import_dialog(&mut self, cx: &mut Cx) {
        self.close_library_action_menu(cx);
        self.ui
            .widget(cx, ids!(book_shelf))
            .shelf_list(cx, ids!(list))
            .stop_scrolling();
        self.library.import_dialog_open = true;
        self.ui
            .widget(cx, ids!(library_import_scroll))
            .set_scroll_pos(cx, DVec2::default());
        if self.library.lan_transfer.is_some() {
            self.library.lan_transfer_mode = true;
        } else {
            self.library.lan_transfer_mode = false;
            self.library.lan_transfer_status.clear();
        }
        self.sync_library_import_dialog(cx);
    }

    pub(in crate::app) fn close_library_import_dialog(&mut self, cx: &mut Cx) {
        self.library.import_dialog_open = false;
        self.ui.modal(cx, ids!(library_import_modal)).close(cx);
    }

    pub(in crate::app) fn start_lan_transfer(&mut self, cx: &mut Cx) {
        if self.library.lan_transfer.is_some() {
            return;
        }
        self.ui
            .widget(cx, ids!(library_import_scroll))
            .set_scroll_pos(cx, DVec2::default());
        let result = DB
            .get()
            .ok_or_else(|| {
                localized(
                    "书库尚未就绪，请稍后重试。",
                    "The library is not ready. Try again shortly.",
                )
                .to_string()
            })
            .and_then(|db| {
                crate::lan_transfer::LanTransfer::start(
                    db.data_dir(),
                    app_language() == AppLanguage::English,
                    |path| {
                        let db = DB.get().ok_or("Library is not ready")?;
                        let book = db.import_book(path)?;
                        crate::reader_math::prepare_import(db, &book.id, &book.file_path);
                        match refresh_shelf(db) {
                            Ok(items) => Cx::post_action(ShelfAction::Loaded {
                                items,
                                imported: 1,
                                import_error: None,
                            }),
                            Err(error) => Cx::post_action(ShelfAction::Error(error)),
                        }
                        Ok(book.title)
                    },
                    |id, notice| {
                        Cx::post_action(LanTransferAction {
                            session_id: id.into(),
                            notice,
                        })
                    },
                )
            });
        match result {
            Ok(receiver) => {
                self.library.lan_transfer = Some(receiver);
                #[cfg(target_os = "ios")]
                crate::ios_scene::set_lan_transfer_active(true);
                self.library.lan_transfer_mode = true;
                self.library.lan_import_count = 0;
                self.library.lan_transfer_status = if cfg!(target_os = "ios") {
                    localized(
                        "等待传书 · 关闭界面仍可接收；切到后台受 iOS 限制仅可短暂继续，网址 30 分钟后失效。",
                        "Waiting for books. Receiving continues when this screen is closed (briefly in background on iOS). This address expires in 30 minutes.",
                    )
                } else {
                    localized(
                        "等待传书 · 关闭界面或切到后台仍可接收，网址 30 分钟后失效。",
                        "Waiting for books. Receiving continues when this screen is closed or the app is in the background. This address expires in 30 minutes.",
                    )
                }
                .into();
            }
            Err(error) => self.library.lan_transfer_status = error,
        }
        self.sync_library_import_dialog(cx);
    }

    pub(in crate::app) fn stop_lan_transfer(&mut self, cx: &mut Cx) {
        if self.library.lan_transfer.take().is_some() {
            #[cfg(target_os = "ios")]
            crate::ios_scene::set_lan_transfer_active(false);
            self.ui
                .widget(cx, ids!(library_import_scroll))
                .set_scroll_pos(cx, DVec2::default());
            self.library.lan_transfer_status = localized(
                "传书已停止，请重新开启。",
                "Transfer stopped. Start again to receive books.",
            )
            .into();
            self.sync_library_import_dialog(cx);
        }
    }

    pub(in crate::app) fn handle_lan_transfer_action(
        &mut self,
        cx: &mut Cx,
        transfer: &LanTransferAction,
    ) {
        if self
            .library
            .lan_transfer
            .as_ref()
            .is_some_and(|s| s.id == transfer.session_id)
        {
            use crate::lan_transfer::TransferNotice;
            self.library.lan_transfer_status = match &transfer.notice {
                TransferNotice::Receiving(name) => {
                    if app_language() == AppLanguage::English {
                        format!("Receiving {name}…")
                    } else {
                        format!("正在接收：{name}…")
                    }
                }
                TransferNotice::Imported(title) => {
                    self.library.lan_import_count += 1;
                    if app_language() == AppLanguage::English {
                        format!(
                            "Added {title} · {} books received",
                            self.library.lan_import_count
                        )
                    } else {
                        format!(
                            "已加入书架：{title} · 本次已传 {} 本",
                            self.library.lan_import_count
                        )
                    }
                }
                TransferNotice::Failed(error) => error.clone(),
                TransferNotice::Stopped => {
                    self.library.lan_transfer = None;
                    #[cfg(target_os = "ios")]
                    crate::ios_scene::set_lan_transfer_active(false);
                    self.ui
                        .widget(cx, ids!(library_import_scroll))
                        .set_scroll_pos(cx, DVec2::default());
                    localized(
                        "传书已停止，请重新开启。",
                        "Transfer stopped. Start again to receive books.",
                    )
                    .into()
                }
            };
            self.sync_library_import_dialog(cx);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    pub(in crate::app) fn handle_desktop_import_action(
        &mut self,
        cx: &mut Cx,
        import_action: &crate::desktop_import::DesktopImportAction,
    ) {
        match import_action {
            crate::desktop_import::DesktopImportAction::Picked(paths) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    localized("正在导入所选书籍…", "Importing selected books…"),
                );
                spawn_import(paths.clone(), false);
            }
            crate::desktop_import::DesktopImportAction::Cancelled => {
                self.ui
                    .label(cx, ids!(library_hint))
                    .set_text(cx, localized("已取消导入", "Import cancelled"));
            }
            crate::desktop_import::DesktopImportAction::Error(error) => {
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

    #[cfg(target_os = "ios")]
    pub(in crate::app) fn handle_ios_import_action(
        &mut self,
        cx: &mut Cx,
        import_action: &crate::mobile_import::IosImportAction,
    ) {
        match import_action {
            crate::mobile_import::IosImportAction::Picked(paths) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    localized("正在导入所选书籍…", "Importing selected books…"),
                );
                spawn_import(paths.clone(), true);
            }
            crate::mobile_import::IosImportAction::Cancelled => {
                self.ui
                    .label(cx, ids!(library_hint))
                    .set_text(cx, localized("已取消导入", "Import cancelled"));
            }
            crate::mobile_import::IosImportAction::Error(error) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Import failed: {error}")
                    } else {
                        format!("导入失败：{error}")
                    },
                );
            }
        }
    }

    #[cfg(target_os = "android")]
    pub(in crate::app) fn handle_android_import_action(
        &mut self,
        cx: &mut Cx,
        import_action: &crate::android_import::AndroidImportAction,
    ) {
        match import_action {
            crate::android_import::AndroidImportAction::Picked(paths) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    localized("正在导入所选书籍…", "Importing selected books…"),
                );
                spawn_import(paths.clone(), true);
            }
            crate::android_import::AndroidImportAction::Cancelled => {
                self.ui
                    .label(cx, ids!(library_hint))
                    .set_text(cx, localized("已取消导入", "Import cancelled"));
            }
            crate::android_import::AndroidImportAction::Error(error) => {
                self.ui.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Import failed: {error}")
                    } else {
                        format!("导入失败：{error}")
                    },
                );
            }
        }
    }

    pub(in crate::app) fn handle_library_import_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(import_epub_btn)).clicked(actions) {
            self.open_library_import_dialog(cx);
        }
        if controls
            .button(cx, ids!(library_import_close))
            .clicked(actions)
            || controls
                .modal(cx, ids!(library_import_modal))
                .dismissed(actions)
        {
            self.close_library_import_dialog(cx);
        }
        if controls
            .button(cx, ids!(library_import_stop))
            .clicked(actions)
        {
            self.stop_lan_transfer(cx);
        }
        if controls
            .button(cx, ids!(library_import_lan))
            .clicked(actions)
            || controls
                .button(cx, ids!(library_import_restart))
                .clicked(actions)
        {
            self.start_lan_transfer(cx);
        }
        if controls
            .button(cx, ids!(library_import_copy))
            .clicked(actions)
        {
            if let Some(receiver) = &self.library.lan_transfer {
                cx.copy_to_clipboard(&receiver.urls[0]);
                self.library.lan_transfer_status = localized(
                    "网址已复制，请在同一 Wi-Fi 下的电脑浏览器打开。",
                    "Address copied. Open it in a computer browser on the same Wi-Fi.",
                )
                .into();
                self.sync_library_import_dialog(cx);
            }
        }
        if controls
            .button(cx, ids!(library_import_background))
            .clicked(actions)
        {
            #[cfg(target_os = "android")]
            {
                self.library.lan_transfer_status = match crate::android_lan_transfer::request_background_access() {
                    Ok(()) => localized("请在系统中允许后台运行；若仍暂停接收，请将本应用的耗电管理设为允许后台高耗电。", "Allow background operation in the system dialog. If receiving still pauses, allow unrestricted battery use for ReadWise.").into(),
                    Err(error) => error,
                };
                self.sync_library_import_dialog(cx);
            }
        }
        if controls
            .button(cx, ids!(library_import_local))
            .clicked(actions)
        {
            self.close_library_import_dialog(cx);
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            if self.library.import_picker_frame.is_none() {
                // The action is delivered inside Makepad's MouseUp dispatch,
                // before it clears the pressed finger. Present the native
                // dialog after that event has fully unwound.
                self.library.import_picker_frame = Some(cx.new_next_frame());
            }
            #[cfg(target_os = "ios")]
            match crate::mobile_import::open_epub_picker() {
                Ok(()) => controls.label(cx, ids!(library_hint)).set_text(
                    cx,
                    localized(
                        "请从“文件”中选择 EPUB / PDF…",
                        "Select EPUB / PDF files in Files…",
                    ),
                ),
                Err(error) => controls.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Could not open the file picker: {error}")
                    } else {
                        format!("无法打开文件选择器：{error}")
                    },
                ),
            }
            #[cfg(target_os = "android")]
            match crate::android_import::open_epub_picker() {
                Ok(()) => controls.label(cx, ids!(library_hint)).set_text(
                    cx,
                    localized(
                        "请从系统文件选择器中选择 EPUB / PDF…",
                        "Select EPUB / PDF files in the system picker…",
                    ),
                ),
                Err(error) => controls.label(cx, ids!(library_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Could not open the file picker: {error}")
                    } else {
                        format!("无法打开文件选择器：{error}")
                    },
                ),
            }
        }
    }
}
