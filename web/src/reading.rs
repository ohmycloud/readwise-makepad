//! Web-only annotation coordinates. Never put DOM offsets into native book_notes.
use crate::{
    library::{Location, State},
    routes::{self, chapter_no},
    settings::Preferences,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::{
    Row,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{path::Path, time::Duration};
use topcoat::{
    Result,
    context::Cx,
    openapi::{Operation, Parameter},
    router::{
        StatusCode,
        content::Json,
        error::{bad_request, not_found},
        path_param, request, route,
    },
};

path_param!(note_id);

pub async fn open_storage(directory: &Path) -> Result<sqlx::SqlitePool> {
    let pool = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(directory.join("database/app.db"))
                .create_if_missing(false)
                .busy_timeout(Duration::from_secs(5)),
        )
        .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS web_highlights (id TEXT PRIMARY KEY, book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE, chapter INTEGER NOT NULL, start_block INTEGER NOT NULL, start_offset INTEGER NOT NULL, end_block INTEGER NOT NULL, end_offset INTEGER NOT NULL, color INTEGER NOT NULL CHECK(color BETWEEN 0 AND 3))").execute(&pool).await?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS web_highlights_book ON web_highlights(book_id, chapter)",
    )
    .execute(&pool)
    .await?;
    Ok(pool)
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, JsonSchema)]
pub struct TextPoint {
    pub block: usize,
    pub offset: usize,
}
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct Annotation {
    pub id: String,
    pub start: TextPoint,
    pub end: TextPoint,
    pub color: usize,
}
#[derive(Deserialize, JsonSchema)]
struct HighlightInput {
    book_id: String,
    chapter: usize,
    start: TextPoint,
    end: TextPoint,
    color: usize,
}

async fn validate_chapter(
    state: &State,
    id: String,
    chapter: usize,
    range: Option<(TextPoint, TextPoint)>,
) -> Result<()> {
    uuid::Uuid::parse_str(&id).map_err(|_| bad_request("书籍 ID 无效"))?;
    state
        .call(move |library| {
            let book = library.book(&id)?.ok_or("书籍不存在")?;
            let content = library.content(&book)?;
            let chapter = content.chapter(chapter).ok_or("章节不存在")?;
            if let Some((start, end)) = range {
                if start >= end {
                    return Err("选区无效".into());
                }
                for point in [start, end] {
                    let text = chapter.text.get(point.block).ok_or("选区块不存在")?;
                    if point.offset > text.len() || !text.is_char_boundary(point.offset) {
                        return Err("选区偏移无效".into());
                    }
                }
            }
            Ok(())
        })
        .await
        .map_err(|e| bad_request(e.to_string()).into())
}

#[route(
    GET "/api/highlights/{book_id}/{chapter_no}",
    with(Operation::new()
        .tag("reading")
        .summary("读取章节内的全部 Web 高亮标注")
        .no_security()
        .parameter(
            Parameter::path("chapter_no")
                .schema::<usize>()
                .description("章节索引（从 0 开始）"),
        )
        .response_with::<Json<Vec<Annotation>>>(StatusCode::OK, "章节高亮列表"))
)]
async fn highlights(cx: &Cx) -> Result<Json<Vec<Annotation>>> {
    let id = routes::validated_book_id(cx)?;
    let chapter = *chapter_no(cx)?;
    let state = routes::state(cx);
    validate_chapter(&state, id.clone(), chapter, None).await?;
    let rows = sqlx::query("SELECT id,start_block,start_offset,end_block,end_offset,color FROM web_highlights WHERE book_id=? AND chapter=? ORDER BY rowid")
        .bind(id).bind(chapter as i64).fetch_all(&state.storage).await?;
    Ok(Json(rows.into_iter().map(annotation_from_row).collect()))
}

#[route(
    POST "/api/highlights",
    with(Operation::new()
        .tag("reading")
        .summary("新增一条正文高亮")
        .request::<Json<HighlightInput>>()
        .response_with::<Json<Annotation>>(StatusCode::OK, "新建的高亮对象"))
)]
async fn add_highlight(cx: &Cx, Json(input): Json<HighlightInput>) -> Result<Json<Annotation>> {
    if input.color > 3 {
        return Err(bad_request("高亮颜色无效").into());
    }
    let state = routes::state(cx);
    validate_chapter(
        &state,
        input.book_id.clone(),
        input.chapter,
        Some((input.start, input.end)),
    )
    .await?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO web_highlights (id,book_id,chapter,start_block,start_offset,end_block,end_offset,color) VALUES (?,?,?,?,?,?,?,?)")
        .bind(&id).bind(input.book_id).bind(input.chapter as i64).bind(input.start.block as i64).bind(input.start.offset as i64)
        .bind(input.end.block as i64).bind(input.end.offset as i64).bind(input.color as i64).execute(&state.storage).await?;
    Ok(Json(Annotation {
        id,
        start: input.start,
        end: input.end,
        color: input.color,
    }))
}

// A colour swatch applies a colour, unlike the pen's add/remove toggle. Replace
// overlaps in one transaction and retain their portions outside the selection.
#[route(
    POST "/api/highlights/apply",
    with(Operation::new()
        .tag("reading")
        .summary("按色板原子覆写选区高亮颜色并保留未重叠片段")
        .request::<Json<HighlightInput>>()
        .response_with::<Json<Vec<Annotation>>>(
            StatusCode::OK,
            "更新后的章节高亮列表",
        ))
)]
async fn apply_highlight(
    cx: &Cx,
    Json(input): Json<HighlightInput>,
) -> Result<Json<Vec<Annotation>>> {
    if input.color > 3 {
        return Err(bad_request("高亮颜色无效").into());
    }
    let state = routes::state(cx);
    validate_chapter(
        &state,
        input.book_id.clone(),
        input.chapter,
        Some((input.start, input.end)),
    )
    .await?;
    let mut tx = state.storage.begin().await?;
    let rows = sqlx::query("SELECT id,start_block,start_offset,end_block,end_offset,color FROM web_highlights WHERE book_id=? AND chapter=?")
        .bind(&input.book_id).bind(input.chapter as i64).fetch_all(&mut *tx).await?;
    let mut additions = vec![Annotation {
        id: uuid::Uuid::new_v4().to_string(),
        start: input.start,
        end: input.end,
        color: input.color,
    }];
    for old in rows.into_iter().map(annotation_from_row) {
        if old.start >= input.end || old.end <= input.start {
            continue;
        }
        sqlx::query("DELETE FROM web_highlights WHERE id=?")
            .bind(&old.id)
            .execute(&mut *tx)
            .await?;
        if old.start < input.start {
            additions.push(Annotation {
                id: uuid::Uuid::new_v4().to_string(),
                start: old.start,
                end: input.start,
                color: old.color,
            });
        }
        if old.end > input.end {
            additions.push(Annotation {
                id: uuid::Uuid::new_v4().to_string(),
                start: input.end,
                end: old.end,
                color: old.color,
            });
        }
    }
    for item in additions {
        sqlx::query("INSERT INTO web_highlights (id,book_id,chapter,start_block,start_offset,end_block,end_offset,color) VALUES (?,?,?,?,?,?,?,?)")
            .bind(item.id).bind(&input.book_id).bind(input.chapter as i64).bind(item.start.block as i64).bind(item.start.offset as i64)
            .bind(item.end.block as i64).bind(item.end.offset as i64).bind(item.color as i64).execute(&mut *tx).await?;
    }
    let rows = sqlx::query("SELECT id,start_block,start_offset,end_block,end_offset,color FROM web_highlights WHERE book_id=? AND chapter=? ORDER BY start_block,start_offset,end_block,end_offset")
        .bind(&input.book_id).bind(input.chapter as i64).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(rows.into_iter().map(annotation_from_row).collect()))
}

fn annotation_from_row(row: sqlx::sqlite::SqliteRow) -> Annotation {
    Annotation {
        id: row.get("id"),
        start: TextPoint {
            block: row.get::<i64, _>("start_block") as usize,
            offset: row.get::<i64, _>("start_offset") as usize,
        },
        end: TextPoint {
            block: row.get::<i64, _>("end_block") as usize,
            offset: row.get::<i64, _>("end_offset") as usize,
        },
        color: row.get::<i64, _>("color") as usize,
    }
}

#[derive(Deserialize, JsonSchema)]
struct RemoveInput {
    book_id: String,
    chapter: usize,
    ids: Vec<String>,
}
#[route(
    POST "/api/highlights/remove",
    with(Operation::new()
        .tag("reading")
        .summary("批量删除指定章节的高亮")
        .request::<Json<RemoveInput>>()
        .response_with::<Json<serde_json::Value>>(StatusCode::OK, "已删除条数"))
)]
async fn remove_highlights(
    cx: &Cx,
    Json(input): Json<RemoveInput>,
) -> Result<Json<serde_json::Value>> {
    if input.ids.len() > 1000 {
        return Err(bad_request("一次最多删除 1000 条高亮").into());
    }
    let state = routes::state(cx);
    validate_chapter(&state, input.book_id.clone(), input.chapter, None).await?;
    let mut tx = state.storage.begin().await?;
    let mut removed = 0;
    for id in input.ids {
        removed += sqlx::query("DELETE FROM web_highlights WHERE id=? AND book_id=? AND chapter=?")
            .bind(id)
            .bind(&input.book_id)
            .bind(input.chapter as i64)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    }
    tx.commit().await?;
    Ok(Json(serde_json::json!({"removed": removed})))
}

#[derive(Deserialize, JsonSchema)]
struct MarkerInput {
    slot: usize,
}
#[route(
    POST "/api/marker",
    with(Operation::new()
        .tag("preferences")
        .summary("切换默认高亮标记色槽位（4..=7）")
        .request::<Json<MarkerInput>>()
        .response_with::<Json<Preferences>>(StatusCode::OK, "更新后的偏好快照"))
)]
async fn marker(cx: &Cx, Json(input): Json<MarkerInput>) -> Result<Json<Preferences>> {
    if !(4..=7).contains(&input.slot) {
        return Err(bad_request("标记颜色无效").into());
    }
    Ok(Json(
        routes::state(cx)
            .call(move |library| {
                let mut settings = library.db.load_reader_settings()?;
                settings.highlight_color_slot = input.slot;
                library.db.save_reader_settings(&settings)?;
                Preferences::load(&library.db)
            })
            .await?,
    ))
}

#[route(
    GET "/api/preferences/desktop",
    with(Operation::new()
        .tag("preferences")
        .summary("只读载入本机桌面端阅读设置快照")
        .no_security()
        .response_with::<Json<Preferences>>(
            StatusCode::OK,
            "桌面端设置快照（不写入桌面数据库）",
        ))
)]
async fn desktop_preferences(cx: &Cx) -> Result<Json<Preferences>> {
    let _ = cx;
    let directory = std::env::var_os("READWISE_WEB_DESKTOP_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(readwise_core::paths::app_data_dir);
    Ok(Json(desktop_snapshot(&directory).await?))
}

async fn desktop_snapshot(directory: &Path) -> Result<Preferences> {
    let path = directory.join("database/app.db");
    if !path.is_file() {
        return Err(bad_request("未找到桌面设置数据库；此操作只在 Web 服务所在电脑读取").into());
    }
    // Never Db::open_in(): opening the native facade would migrate/write it.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .read_only(true)
                .create_if_missing(false)
                .busy_timeout(Duration::from_secs(2)),
        )
        .await
        .map_err(|_| bad_request("无法只读访问桌面设置"))?;
    let settings = readwise_core::Db::read_reader_settings(&pool).await;
    pool.close().await;
    Ok(Preferences::from(&settings.map_err(bad_request)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn desktop_snapshot_is_read_only_and_never_initializes_native_schema() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("database")).unwrap();
        let path = root.path().join("database/app.db");
        let pool = SqlitePoolOptions::new()
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true),
            )
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE app_settings(key TEXT PRIMARY KEY,value TEXT,updated_at INTEGER)",
        )
        .execute(&pool)
        .await
        .unwrap();
        for (key, value) in [
            ("reader.language", "en"),
            ("reader.theme", "light"),
            ("reader.background", "sage"),
            ("reader.font", "seravek"),
            ("reader.spacing", "1.85"),
            ("reader.font_size", "13"),
            ("reader.gloss_font_size", "9.5"),
            ("reader.columns", "two"),
            ("reader.turn_mode", "slide"),
        ] {
            sqlx::query("INSERT INTO app_settings VALUES (?,?,0)")
                .bind(key)
                .bind(value)
                .execute(&pool)
                .await
                .unwrap();
        }
        pool.close().await;
        let before = std::fs::read(&path).unwrap();
        let p = desktop_snapshot(root.path()).await.unwrap();
        assert_eq!(p.language, "en");
        assert_eq!(p.theme, "light");
        assert_eq!(p.background, "sage");
        assert_eq!(p.font, "seravek");
        assert_eq!(p.spacing, 1.85);
        assert_eq!(p.font_size, 26.0);
        assert!((p.gloss_size - 13.3).abs() < 0.001);
        assert_eq!(p.columns, "two");
        assert_eq!(p.turn_mode, "slide");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(
            desktop_snapshot(&root.path().join("missing"))
                .await
                .is_err()
        );
    }
}

#[derive(Deserialize, JsonSchema)]
struct SearchInput {
    book_id: String,
    query: String,
}
#[route(
    POST "/api/book-search",
    with(Operation::new()
        .tag("reading")
        .summary("在指定书籍全文中搜索关键词（最多返回 100 条）")
        .request::<Json<SearchInput>>()
        .response_with::<Json<serde_json::Value>>(
            StatusCode::OK,
            "命中片段与章节锚点列表",
        ))
)]
async fn book_search(cx: &Cx, Json(input): Json<SearchInput>) -> Result<Json<serde_json::Value>> {
    if input.query.trim().is_empty() || input.query.len() > 400 {
        return Err(bad_request("搜索文本须在 1 至 400 字节之间").into());
    }
    let results = routes::state(cx).call(move |library| {
        let book = library.book(&input.book_id)?.ok_or("书籍不存在")?;
        let content = library.content(&book)?;
        let query = input.query.trim().to_lowercase(); let mut results = Vec::new();
        'chapters: for chapter in 0..content.chapter_count() {
            let Some(section) = content.chapter(chapter) else {
                continue;
            };
            for (block, text) in section.text.iter().enumerate() {
                if text.to_lowercase().contains(&query) {
                    results.push(serde_json::json!({"title": section.title, "text": text.chars().take(240).collect::<String>(), "href": format!("/read/{}/{chapter}#web-block-{block}", book.id)}));
                    if results.len() >= 100 { break 'chapters }
                }
            }
        }
        Ok(results)
    }).await.map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({"results": results})))
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BookmarkView {
    pub id: String,
    pub location: String,
    pub chapter: usize,
    pub block: usize,
    pub offset: usize,
    pub label: String,
    pub href: String,
    pub created_at: i64,
}

fn format_bookmarks(
    book_id: &str,
    items: Vec<readwise_core::books::Bookmark>,
) -> Vec<BookmarkView> {
    items
        .into_iter()
        .map(|item| {
            let loc = Location::decode(&item.location);
            BookmarkView {
                id: item.id,
                location: item.location,
                chapter: loc.chapter,
                block: loc.block,
                offset: loc.offset,
                label: item.label,
                href: format!("/read/{book_id}/{}#web-block-{}", loc.chapter, loc.block),
                created_at: item.created_at,
            }
        })
        .collect()
}

#[route(
    GET "/api/bookmarks/{book_id}",
    with(Operation::new()
        .tag("reading")
        .summary("获取书籍全部书签")
        .no_security()
        .response_with::<Json<Vec<BookmarkView>>>(StatusCode::OK, "书签列表"))
)]
async fn list_bookmarks(cx: &Cx) -> Result<Json<Vec<BookmarkView>>> {
    let id = routes::validated_book_id(cx)?;
    let state = routes::state(cx);
    let list = state
        .call(move |library| {
            if library.book(&id)?.is_none() {
                return Err("书籍不存在".into());
            }
            let items = library.db.get_bookmarks(&id)?;
            Ok(format_bookmarks(&id, items))
        })
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(list))
}

#[derive(Deserialize, JsonSchema)]
struct BookmarkInput {
    book_id: String,
    location: Location,
    #[serde(default)]
    label: String,
}

#[route(
    POST "/api/bookmarks",
    with(Operation::new()
        .tag("reading")
        .summary("添加书签（按锚点幂等去重）")
        .request::<Json<BookmarkInput>>()
        .response_with::<Json<serde_json::Value>>(
            StatusCode::OK,
            "保存后的书签列表",
        ))
)]
async fn add_bookmark(
    cx: &Cx,
    Json(input): Json<BookmarkInput>,
) -> Result<Json<serde_json::Value>> {
    uuid::Uuid::parse_str(&input.book_id).map_err(|_| bad_request("书籍 ID 无效"))?;
    if input.label.len() > 400 {
        return Err(bad_request("书签标题过长").into());
    }
    let state = routes::state(cx);
    let bookmarks = state
        .call(move |library| {
            let book = library.book(&input.book_id)?.ok_or("书籍不存在")?;
            let content = library.content(&book)?;
            let chapter_title = content
                .chapter_title(input.location.chapter)
                .ok_or("章节不存在")?;
            let encoded = input.location.encode();
            let existing = library.db.get_bookmarks(&input.book_id)?;
            if !existing.iter().any(|item| item.location == encoded) {
                let label = input.label.trim();
                let label = if label.is_empty() {
                    chapter_title
                } else {
                    label
                };
                library.db.add_bookmark(&input.book_id, &encoded, label)?;
            }
            let updated = library.db.get_bookmarks(&input.book_id)?;
            Ok(format_bookmarks(&input.book_id, updated))
        })
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({
        "saved": true,
        "bookmarks": bookmarks,
    })))
}

#[derive(Deserialize, JsonSchema)]
struct RemoveBookmarkInput {
    book_id: String,
    bookmark_id: String,
}

#[route(
    POST "/api/bookmarks/remove",
    with(Operation::new()
        .tag("reading")
        .summary("删除指定书签")
        .request::<Json<RemoveBookmarkInput>>()
        .response_with::<Json<serde_json::Value>>(
            StatusCode::OK,
            "删除后的书签列表",
        ))
)]
async fn remove_bookmark(
    cx: &Cx,
    Json(input): Json<RemoveBookmarkInput>,
) -> Result<Json<serde_json::Value>> {
    uuid::Uuid::parse_str(&input.book_id).map_err(|_| bad_request("书籍 ID 无效"))?;
    uuid::Uuid::parse_str(&input.bookmark_id).map_err(|_| bad_request("书签 ID 无效"))?;
    let state = routes::state(cx);
    let bookmarks = state
        .call(move |library| {
            if library.book(&input.book_id)?.is_none() {
                return Err("书籍不存在".into());
            }
            library
                .db
                .delete_bookmark(&input.book_id, &input.bookmark_id)?;
            let updated = library.db.get_bookmarks(&input.book_id)?;
            Ok(format_bookmarks(&input.book_id, updated))
        })
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({
        "saved": true,
        "bookmarks": bookmarks,
    })))
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct NoteView {
    pub id: String,
    pub book_id: Option<String>,
    pub book_title: Option<String>,
    pub book_author: Option<String>,
    pub title: String,
    pub content: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<readwise_core::notes::models::Note> for NoteView {
    fn from(note: readwise_core::notes::models::Note) -> Self {
        Self {
            id: note.id,
            book_id: note.book_id,
            book_title: note.book_title,
            book_author: note.book_author,
            title: note.title,
            content: note.content,
            created_at: note.created_at,
            updated_at: note.updated_at,
        }
    }
}

pub fn query_value<'a>(cx: &'a Cx, key: &str) -> Option<&'a str> {
    let query = request::uri(cx).query()?;
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k == key && !v.is_empty() {
            return Some(v);
        }
    }
    None
}

#[route(
    GET "/api/notes",
    with(Operation::new()
        .tag("notes")
        .summary("列出全部笔记或指定书籍的笔记")
        .no_security()
        .parameter(
            Parameter::query("book_id").description("可选，按书籍 UUID 筛选"),
        )
        .response_with::<Json<Vec<NoteView>>>(StatusCode::OK, "笔记列表"))
)]
async fn list_notes(cx: &Cx) -> Result<Json<Vec<NoteView>>> {
    let book_id = match query_value(cx, "book_id") {
        Some(value) => {
            uuid::Uuid::parse_str(value).map_err(|_| bad_request("书籍 ID 无效"))?;
            Some(value.to_owned())
        }
        None => None,
    };
    let notes = routes::state(cx)
        .call(move |library| {
            let items = match book_id.as_deref() {
                Some(id) => library.db.get_notes_by_book(id)?,
                None => library.db.get_all_notes()?,
            };
            Ok(items.into_iter().map(NoteView::from).collect())
        })
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(notes))
}

#[derive(Deserialize, JsonSchema)]
struct UpdateNoteInput {
    content: String,
}

#[route(
    POST "/api/notes/{note_id}",
    with(Operation::new()
        .tag("notes")
        .summary("更新指定笔记内容")
        .request::<Json<UpdateNoteInput>>()
        .response_with::<Json<NoteView>>(StatusCode::OK, "更新后的笔记"))
)]
async fn update_note(
    cx: &Cx,
    Json(input): Json<UpdateNoteInput>,
) -> Result<Json<NoteView>> {
    let id = note_id(cx).to_owned();
    uuid::Uuid::parse_str(&id).map_err(|_| not_found())?;
    if input.content.trim().is_empty() || input.content.len() > 36_000 {
        return Err(bad_request("笔记内容不能为空，且不能超过 36000 字节").into());
    }
    let updated = routes::state(cx)
        .call(move |library| library.db.update_note(&id, &input.content))
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(NoteView::from(updated)))
}

#[route(
    POST "/api/notes/{note_id}/delete",
    with(Operation::new()
        .tag("notes")
        .summary("删除指定笔记")
        .response_with::<Json<serde_json::Value>>(StatusCode::OK, "删除确认"))
)]
async fn delete_note(cx: &Cx) -> Result<Json<serde_json::Value>> {
    let id = note_id(cx).to_owned();
    uuid::Uuid::parse_str(&id).map_err(|_| not_found())?;
    routes::state(cx)
        .call(move |library| library.db.delete_note(&id))
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({"deleted": true})))
}

#[derive(Deserialize, JsonSchema)]
struct StartSessionInput {
    book_id: String,
}

#[route(
    POST "/api/reading-session/start",
    with(Operation::new()
        .tag("reading")
        .summary("开始阅读计时会话")
        .request::<Json<StartSessionInput>>()
        .response_with::<Json<serde_json::Value>>(StatusCode::OK, "新会话 ID"))
)]
async fn start_reading_session(
    cx: &Cx,
    Json(input): Json<StartSessionInput>,
) -> Result<Json<serde_json::Value>> {
    uuid::Uuid::parse_str(&input.book_id).map_err(|_| bad_request("书籍 ID 无效"))?;
    let id = routes::state(cx)
        .call(move |library| {
            if library.book(&input.book_id)?.is_none() {
                return Err("书籍不存在".into());
            }
            library.db.start_reading_session(&input.book_id)
        })
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({"id": id})))
}

#[derive(Deserialize, JsonSchema)]
struct SessionIdInput {
    id: String,
}

#[route(
    POST "/api/reading-session/checkpoint",
    with(Operation::new()
        .tag("reading")
        .summary("上报阅读会话心跳检查点")
        .request::<Json<SessionIdInput>>()
        .response_with::<Json<serde_json::Value>>(StatusCode::OK, "上报成功"))
)]
async fn checkpoint_reading_session(
    cx: &Cx,
    Json(input): Json<SessionIdInput>,
) -> Result<Json<serde_json::Value>> {
    uuid::Uuid::parse_str(&input.id).map_err(|_| bad_request("会话 ID 无效"))?;
    routes::state(cx)
        .call(move |library| library.db.checkpoint_reading_session(&input.id))
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({"saved": true})))
}

#[route(
    POST "/api/reading-session/finish",
    with(Operation::new()
        .tag("reading")
        .summary("结束阅读计时会话")
        .request::<Json<SessionIdInput>>()
        .response_with::<Json<serde_json::Value>>(StatusCode::OK, "结束成功"))
)]
async fn finish_reading_session(
    cx: &Cx,
    Json(input): Json<SessionIdInput>,
) -> Result<Json<serde_json::Value>> {
    uuid::Uuid::parse_str(&input.id).map_err(|_| bad_request("会话 ID 无效"))?;
    routes::state(cx)
        .call(move |library| library.db.finish_reading_session(&input.id))
        .await
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(serde_json::json!({"saved": true})))
}
