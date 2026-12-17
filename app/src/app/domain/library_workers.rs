//! Library shelf filtering, book import/metadata/delete workers, cover backfill, and DB init.

use crate::app::*;

/// Older databases may have a reading status without a recorded timestamp.
pub(in crate::app) fn recent_read_shelf_item<'a>(
    items: &'a [ShelfItem],
    current_id: Option<&str>,
) -> Option<&'a ShelfItem> {
    current_id
        .and_then(|id| items.iter().find(|book| book.id == id))
        .or_else(|| {
            items
                .iter()
                .filter(|book| book.last_read_at.is_some())
                .max_by_key(|book| book.last_read_at)
        })
        .or_else(|| items.iter().find(|book| book.status == "reading"))
}

pub(in crate::app) const WANT_TO_READ_FILTER: &str = "\0readwise:want-to-read";
pub(in crate::app) const READING_FILTER: &str = "\0readwise:reading";
pub(in crate::app) const COMPLETED_FILTER: &str = "\0readwise:completed";

pub(in crate::app) fn shelf_items_for_tag(
    items: &[ShelfItem],
    selected: Option<&str>,
) -> Vec<ShelfItem> {
    items
        .iter()
        .filter(|book| {
            selected.is_none_or(|selected| {
                if selected == WANT_TO_READ_FILTER {
                    return book.want_to_read;
                }
                if selected == READING_FILTER {
                    return book.status == "reading";
                }
                if selected == COMPLETED_FILTER {
                    return book.status == "completed";
                }
                book.tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case(selected))
            })
        })
        .cloned()
        .collect()
}

/// 书架加载结果（后台 → UI）。
#[derive(Debug)]
pub(in crate::app) enum ShelfAction {
    CoverReady {
        book_id: String,
        path: String,
    },
    Loaded {
        items: usize,
        imported: usize,
        import_error: Option<String>,
    },
    TagsSaved {
        items: usize,
    },
    Renamed {
        items: usize,
        book_id: String,
        title: String,
    },
    WantToReadChanged {
        items: usize,
        book_id: String,
        enabled: bool,
    },
    MarkedCompleted {
        items: usize,
        book_id: String,
        title: String,
    },
    Deleted {
        items: usize,
        title: String,
    },
    TagError(String),
    UpdateError(String),
    DeleteError(String),
    Error(String),
}

/// 从 DB 读书架写入静态区，返回本数（后台线程内调用）。
pub(in crate::app) fn refresh_shelf(db: &readwise_core::Db) -> Result<usize, String> {
    let items = db.get_shelf_items()?;
    let ui_items: Vec<ShelfItem> = items
        .iter()
        .map(|b| ShelfItem {
            id: b.id.clone(),
            title: b.title.clone(),
            author: b.author.clone(),
            status: b.status.clone(),
            progress_current: b.progress_current,
            progress_total: b.progress_total,
            last_read_at: b.last_read_at,
            want_to_read: b.want_to_read,
            tags: b.tags.clone(),
            cover_path: b.cover_abs_path.clone(),
            file_path: b.file_abs_path.clone(),
        })
        .collect();
    let n = ui_items.len();
    *SHELF.write().unwrap() = ui_items;
    Ok(n)
}

pub(in crate::app) fn spawn_set_book_tags(book_id: String, tags: Vec<String>) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.set_book_tags(&book_id, &tags) {
            Cx::post_action(ShelfAction::TagError(error));
            return;
        }
        match refresh_shelf(db) {
            Ok(items) => Cx::post_action(ShelfAction::TagsSaved { items }),
            Err(error) => Cx::post_action(ShelfAction::TagError(error)),
        }
    });
}

pub(in crate::app) fn spawn_rename_book(book_id: String, title: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ShelfAction::UpdateError("数据库尚未就绪".to_string()));
            return;
        };
        let title = match db.rename_book(&book_id, &title) {
            Ok(title) => title,
            Err(error) => {
                Cx::post_action(ShelfAction::UpdateError(error));
                return;
            }
        };
        match refresh_shelf(db) {
            Ok(items) => Cx::post_action(ShelfAction::Renamed {
                items,
                book_id,
                title,
            }),
            Err(error) => Cx::post_action(ShelfAction::UpdateError(error)),
        }
    });
}

pub(in crate::app) fn spawn_set_book_want_to_read(book_id: String, enabled: bool) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ShelfAction::UpdateError("数据库尚未就绪".to_string()));
            return;
        };
        if let Err(error) = db.set_book_want_to_read(&book_id, enabled) {
            Cx::post_action(ShelfAction::UpdateError(error));
            return;
        }
        match refresh_shelf(db) {
            Ok(items) => Cx::post_action(ShelfAction::WantToReadChanged {
                items,
                book_id,
                enabled,
            }),
            Err(error) => Cx::post_action(ShelfAction::UpdateError(error)),
        }
    });
}

pub(in crate::app) fn spawn_mark_book_completed(book_id: String, title: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ShelfAction::UpdateError("数据库尚未就绪".to_string()));
            return;
        };
        if let Err(error) = db.mark_book_completed(&book_id) {
            Cx::post_action(ShelfAction::UpdateError(error));
            return;
        }
        match refresh_shelf(db) {
            Ok(items) => Cx::post_action(ShelfAction::MarkedCompleted {
                items,
                book_id,
                title,
            }),
            Err(error) => Cx::post_action(ShelfAction::UpdateError(error)),
        }
    });
}

/// 后台加载书架：先扫描导入目录，再读全部书目。
pub(in crate::app) fn spawn_load_shelf() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        let imported = db.scan_import_dir().unwrap_or(0);
        match refresh_shelf(db) {
            Ok(n) => Cx::post_action(ShelfAction::Loaded {
                items: n,
                imported,
                import_error: None,
            }),
            Err(e) => Cx::post_action(ShelfAction::Error(e)),
        }
    });
}

pub(in crate::app) fn spawn_pdf_cover_backfill() {
    if PDF_COVERS_SCHEDULED.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.backfill_pdf_covers(|book_id, path| {
            Cx::post_action(ShelfAction::CoverReady { book_id, path });
        }) {
            ::log::warn!("补齐 PDF 封面失败: {error}");
        }
    });
}

pub(in crate::app) fn update_shelf_cover(
    entries: &mut [ShelfItem],
    book_id: &str,
    path: &str,
) -> bool {
    let Some(book) = entries.iter_mut().find(|book| book.id == book_id) else {
        return false;
    };
    // A missing file can be repaired at the same path; its image must retry too.
    book.cover_path = Some(path.to_owned());
    true
}

/// 后台删除书籍后刷新书架；删除失败时不再伪装成一次普通刷新。
pub(in crate::app) fn spawn_delete(id: String, title: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ShelfAction::DeleteError("数据库尚未就绪".to_string()));
            return;
        };
        if let Err(error) = db.delete_book(&id) {
            Cx::post_action(ShelfAction::DeleteError(error));
            return;
        }
        match refresh_shelf(db) {
            Ok(items) => Cx::post_action(ShelfAction::Deleted { items, title }),
            Err(error) => Cx::post_action(ShelfAction::DeleteError(error)),
        }
    });
}

pub(in crate::app) fn current_book_is_pdf() -> bool {
    CURRENT_ITEM.read().unwrap().as_ref().is_some_and(|item| {
        readwise_core::books::supported_format(std::path::Path::new(&item.file_path)) == Some("pdf")
    })
}

pub(in crate::app) fn is_book_path(path: &str) -> bool {
    readwise_core::books::supported_format(std::path::Path::new(path)).is_some()
}

/// macOS 拖放给的是 URL 百分号编码路径（中文/空格会变 %XX），解码成真实路径。
pub(in crate::app) fn percent_decode_path(s: &str) -> String {
    pub(in crate::app) fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(in crate::app) fn is_book_item(item: &DragItem) -> bool {
    matches!(item, DragItem::FilePath { path, .. } if is_book_path(path))
}

/// EPUB 文件在后台导入，完成后刷新书架。系统选择器的 import 模式会给应用一份
/// 临时私有副本，成功入库后可以清理；桌面拖放的用户原文件绝不删除。
pub(in crate::app) fn spawn_import(paths: Vec<String>, cleanup_sources: bool) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        let mut imported = 0;
        let mut errors = Vec::new();
        for p in paths {
            match db.import_book(std::path::Path::new(&p)) {
                Ok(book) => {
                    crate::reader_math::prepare_import(db, &book.id, &book.file_path);
                    imported += 1;
                    if cleanup_sources {
                        let _ = std::fs::remove_file(&p);
                    }
                }
                Err(e) => {
                    println!("导入失败 {}: {}", p, e);
                    errors.push(e);
                }
            }
        }
        match refresh_shelf(db) {
            Ok(n) => Cx::post_action(ShelfAction::Loaded {
                items: n,
                imported,
                import_error: errors.into_iter().next(),
            }),
            Err(e) => Cx::post_action(ShelfAction::Error(e)),
        }
    });
}

/// 数据库初始化结果（后台线程 → UI）。
#[derive(Debug)]
pub(in crate::app) enum DbAction {
    Ready {
        vocab_count: usize,
        known_count: usize,
        reader_settings: ReaderSettings,
        themes: Vec<ColorTheme>,
        active_theme_id: Option<String>,
    },
    Failed(String),
}

#[derive(Debug)]
pub(in crate::app) enum ThemeAction {
    Saved {
        themes: Vec<ColorTheme>,
        saved_id: String,
    },
    Deleted {
        themes: Vec<ColorTheme>,
    },
    FavoriteUpdated {
        themes: Vec<ColorTheme>,
    },
    Error(String),
}

pub(in crate::app) fn spawn_save_active_theme_id(theme_id: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(err) = db.save_active_theme_id(&theme_id) {
            ::log::warn!("保存当前主题失败: {}", err);
        }
    });
}

pub(in crate::app) fn spawn_save_custom_theme(theme: ColorTheme) {
    let saved_id = theme.id.clone();
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ThemeAction::Error("数据库尚未就绪".to_string()));
            return;
        };
        match db.save_custom_theme(&theme) {
            Ok(themes) => Cx::post_action(ThemeAction::Saved { themes, saved_id }),
            Err(err) => Cx::post_action(ThemeAction::Error(err)),
        }
    });
}

pub(in crate::app) fn spawn_delete_custom_theme(theme_id: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ThemeAction::Error("数据库尚未就绪".to_string()));
            return;
        };
        match db.delete_custom_theme(&theme_id) {
            Ok(themes) => Cx::post_action(ThemeAction::Deleted { themes }),
            Err(err) => Cx::post_action(ThemeAction::Error(err)),
        }
    });
}

pub(in crate::app) fn spawn_set_theme_favorite(theme_id: String, favorite: bool) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else {
            Cx::post_action(ThemeAction::Error("数据库尚未就绪".to_string()));
            return;
        };
        match db.set_theme_favorite(&theme_id, favorite) {
            Ok(themes) => Cx::post_action(ThemeAction::FavoriteUpdated { themes }),
            Err(err) => Cx::post_action(ThemeAction::Error(err)),
        }
    });
}

#[derive(Debug)]
pub(in crate::app) struct LanTransferAction {
    pub(in crate::app) session_id: String,
    pub(in crate::app) notice: crate::lan_transfer::TransferNotice,
}

pub(in crate::app) fn spawn_db_init(platform_data_dir: Option<std::path::PathBuf>) {
    std::thread::spawn(move || {
        if let Some(db) = DB.get() {
            Cx::post_action(db_ready_action(db));
            return;
        }
        let data_dir =
            readwise_core::paths::app_data_dir_from_platform(platform_data_dir.as_deref());
        match readwise_core::Db::open_in(data_dir) {
            Ok(db) => {
                let _ = DB.set(db);
                if let Some(db) = DB.get() {
                    Cx::post_action(db_ready_action(db));
                } else {
                    Cx::post_action(DbAction::Failed("数据库句柄初始化后不可用".to_string()));
                }
            }
            Err(e) => Cx::post_action(DbAction::Failed(e)),
        }
    });
}

pub(in crate::app) fn db_ready_action(db: &readwise_core::Db) -> DbAction {
    let entries = db.vocab_book_list().unwrap_or_default();
    let known = db.get_known_words().unwrap_or_default();
    let reader_settings = db.load_reader_settings().unwrap_or_default();
    let themes = db
        .load_all_themes()
        .unwrap_or_else(|_| ColorTheme::builtin_themes());
    let active_theme_id = db.load_active_theme_id().unwrap_or(None);
    if let Ok(accent) = db.get_pronunciation_accent() {
        *PRONUNCIATION_ACCENT.write().unwrap() = accent;
    }
    if let Ok(auto_speak) = db.get_vocab_auto_speak() {
        VOCAB_AUTO_SPEAK.store(auto_speak, Ordering::Relaxed);
    }
    *DB_READY_COUNTS.write().unwrap() = Some((entries.len(), known.len()));
    DbAction::Ready {
        vocab_count: entries.len(),
        known_count: known.len(),
        reader_settings,
        themes,
        active_theme_id,
    }
}

#[cfg(test)]
mod shelf_filter_tests {
    use super::*;

    fn book(id: &str, tags: &[&str]) -> ShelfItem {
        ShelfItem {
            id: id.to_string(),
            title: id.to_string(),
            author: String::new(),
            status: "unread".to_string(),
            progress_current: 0,
            progress_total: 0,
            last_read_at: None,
            want_to_read: false,
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            cover_path: None,
            file_path: String::new(),
        }
    }

    #[test]
    fn recent_reading_uses_last_read_time_and_keeps_the_open_book() {
        let mut older = book("older", &[]);
        older.status = "reading".into();
        older.last_read_at = Some(10);
        let mut latest = book("latest", &[]);
        latest.status = "completed".into();
        latest.last_read_at = Some(20);
        let books = vec![older, latest];

        assert_eq!(recent_read_shelf_item(&books, None).unwrap().id, "latest");
        assert_eq!(
            recent_read_shelf_item(&books, Some("older")).unwrap().id,
            "older"
        );
        assert_eq!(
            recent_read_shelf_item(&books, Some("deleted")).unwrap().id,
            "latest"
        );
        assert!(recent_read_shelf_item(&[book("unread", &[])], None).is_none());
    }

    #[test]
    fn narrow_shelf_cover_measurements_reserve_text_space() {
        for width in [280.0, 320.0, 390.0, 844.0] {
            let cover = shelf_list_cover_size(1000.0, width);
            let text_width = width - 48.0 - 24.0 - 28.0 - 40.0 - cover.x;
            assert!(text_width >= 80.0);
            assert!((cover.x / cover.y - LIST_COVER_WIDTH_TO_HEIGHT).abs() < 0.001);
        }
        assert_eq!(shelf_list_cover_size(56.0, 390.0), dvec2(44.0, 56.0));
    }

    #[test]
    fn repaired_cover_keeps_projection_order_revision_and_reading_status() {
        let mut projection = ListProjection::default();
        let mut pdf = book("pdf", &["Rust"]);
        pdf.status = "reading".into();
        pdf.progress_current = 78;
        pdf.progress_total = 100;
        projection.replace(vec![book("epub", &[]), pdf]);
        let revision = projection.revision;
        assert!(update_shelf_cover(
            &mut projection.entries,
            "pdf",
            "/cover.png"
        ));
        assert_eq!(projection.revision, revision);
        assert_eq!(projection.entries[0].id, "epub");
        let pdf = &projection.entries[1];
        assert_eq!(pdf.tags, ["Rust"]);
        assert_eq!(
            (&*pdf.status, pdf.progress_current, pdf.progress_total),
            ("reading", 78, 100)
        );
        assert_eq!(pdf.cover_path.as_deref(), Some("/cover.png"));
        // Regeneration at the same path still asks the Image to retry.
        assert!(update_shelf_cover(
            &mut projection.entries,
            "pdf",
            "/cover.png"
        ));
        assert!(!update_shelf_cover(
            &mut projection.entries,
            "deleted",
            "/gone.png"
        ));
        assert_eq!(projection.entries.len(), 2);
    }

    #[test]
    fn profile_book_filters_use_reading_status_and_keep_tags_separate() {
        let mut reading = book("a", &["completed"]);
        reading.status = "reading".into();
        let mut finished = book("b", &["reading"]);
        finished.status = "completed".into();
        let items = vec![reading, finished, book("c", &[])];
        assert_eq!(shelf_items_for_tag(&items, Some(READING_FILTER))[0].id, "a");
        assert_eq!(
            shelf_items_for_tag(&items, Some(COMPLETED_FILTER))[0].id,
            "b"
        );
        assert_eq!(shelf_items_for_tag(&items, Some("reading"))[0].id, "b");
        assert_eq!(shelf_items_for_tag(&items, None).len(), 3);
    }

    #[test]
    fn shelf_tag_filter_is_case_insensitive_and_allows_empty_results() {
        let mut wanted = book("b", &["Reference"]);
        wanted.want_to_read = true;
        let items = vec![book("a", &["Fiction"]), wanted];
        assert_eq!(shelf_items_for_tag(&items, None).len(), 2);
        assert_eq!(shelf_items_for_tag(&items, Some("fiction"))[0].id, "a");
        assert!(shelf_items_for_tag(&items, Some("missing")).is_empty());
        assert_eq!(
            shelf_items_for_tag(&items, Some(WANT_TO_READ_FILTER))[0].id,
            "b"
        );
    }

    #[test]
    fn shelf_grid_uses_responsive_columns_and_complete_rows() {
        assert_eq!(shelf_grid_columns_for_width(390.0), 2);
        assert_eq!(shelf_grid_columns_for_width(900.0), 4);
        assert_eq!(shelf_grid_columns_for_width(1200.0), 5);
        assert_eq!(shelf_grid_columns_for_width(1600.0), 6);
        assert_eq!(shelf_grid_row_count(0, 3), 0);
        assert_eq!(shelf_grid_row_count(7, 3), 3);
        assert_eq!(shelf_grid_book_index(2, 0, 3, 7), Some(6));
        assert_eq!(shelf_grid_book_index(2, 1, 3, 7), None);
    }

    #[test]
    fn filtered_shelf_projection_has_no_entries_after_the_matching_books() {
        let all = vec![
            book("rust-1", &["Rust"]),
            book("other-1", &["Design"]),
            book("rust-2", &["rust"]),
            book("other-2", &["Fiction"]),
            book("other-3", &["History"]),
        ];
        let mut projection = ListProjection::default();
        projection.replace(shelf_items_for_tag(&all, Some("Rust")));

        assert_eq!(projection.entries.len(), 2);
        assert_eq!(
            projection.entry_for_item_id(0).map(|book| &*book.id),
            Some("rust-1")
        );
        assert_eq!(
            projection.entry_for_item_id(1).map(|book| &*book.id),
            Some("rust-2")
        );
        for stale_item_id in 2..5 {
            assert!(projection.entry_for_item_id(stale_item_id).is_none());
        }
    }

    #[test]
    fn cover_cache_is_scoped_to_the_portal_card_instance() {
        let cover = Some("/covers/rust.png".to_string());
        let first_card = WidgetUid(7);
        let replacement_card = WidgetUid(8);
        let mut loaded = HashMap::new();
        loaded.insert(first_card, cover.clone());

        assert!(!shelf_cover_needs_load(&loaded, first_card, &cover));
        assert!(shelf_cover_needs_load(&loaded, replacement_card, &cover));
        assert!(shelf_cover_needs_load(
            &loaded,
            first_card,
            &Some("/covers/other.png".to_string())
        ));
    }

    #[test]
    fn post_aligned_shelf_rows_rebuild_nested_batches_without_global_redraw() {
        let mut cx = Cx::new(Box::new(|_, _| {}));
        let mut card = DrawList2d::new(&mut cx);
        let mut placeholder = DrawList2d::new(&mut cx);
        let event = DrawEvent::default();
        let mut draw = CxDraw::new(&mut cx, &event);
        let mut cx = Cx2d::new(&mut draw);
        cx.begin_root_turtle(dvec2(400.0, 600.0), Layout::flow_down());
        let walk = Walk::fixed(300.0, 120.0);

        // An upward probe uses the same temporary walk on successive frames,
        // even though ShelfList will align it to a different final position.
        assert!(cx.will_redraw(&mut card, walk));
        assert!(cx.will_redraw(&mut placeholder, walk));
        assert!(!cx.will_redraw(&mut card, walk));
        assert!(!cx.will_redraw(&mut placeholder, walk));
        cx.with_force_redraw(|cx| {
            assert!(cx.will_redraw(&mut card, walk));
            cx.with_force_redraw(|cx| {
                assert!(cx.will_redraw(&mut placeholder, walk));
            });
            assert!(cx.will_redraw(&mut card, walk));
        });
        // Other surfaces still use their draw caches in this very frame.
        assert!(!cx.will_redraw(&mut card, walk));
        assert!(!cx.will_redraw(&mut placeholder, walk));
        assert!(!cx.draw_event.redraw_all);
        assert!(!cx.new_draw_event.redraw_all);
        cx.end_turtle();
    }
}
