//! Process-lifetime shared state, typed list projections, and core UI data models.
//!
//! Consolidates the shared RwLock/Atomic state bridged between background workers,
//! Makepad widgets, and LiveEdit/ScriptReapply recovery.

use super::*;

pub(in crate::app) type AiSettings = readwise_core::ai::AiSettings;
pub(in crate::app) type AppLanguage = readwise_core::settings::AppLanguage;
pub(in crate::app) type ColorTheme = readwise_core::themes::ColorTheme;
pub(in crate::app) type EnglishLevel = readwise_core::settings::EnglishLevel;
pub(in crate::app) type LibraryViewMode = readwise_core::settings::LibraryViewMode;
pub(in crate::app) type LocalAiSettings = readwise_core::local_ai::LocalAiSettings;
pub(in crate::app) type LocalAiSession = readwise_core::local_ai::LocalAiSession;
pub(in crate::app) type PronunciationAccent = readwise_core::settings::PronunciationAccent;
pub(in crate::app) type ReaderBackground = readwise_core::settings::ReaderBackground;
pub(in crate::app) type ReaderColumns = readwise_core::settings::ReaderColumns;
pub(in crate::app) type ReaderTurnMode = readwise_core::settings::ReaderTurnMode;
pub(in crate::app) type ReaderFont = readwise_core::settings::ReaderFont;
pub(in crate::app) type ReaderSpacing = readwise_core::settings::ReaderSpacing;
pub(in crate::app) type ReaderSettings = readwise_core::settings::ReaderSettings;
pub(in crate::app) type ReaderTheme = readwise_core::settings::ReaderTheme;
pub(in crate::app) type StatisticsSnapshot = readwise_core::statistics::models::StatisticsSnapshot;
pub(in crate::app) type VocabEntry = readwise_core::vocab::models::VocabBookEntry;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum AppPage {
    #[default]
    Library,
    Reader,
    Chat,
    Skills,
    Vocab,
    Statistics,
    Settings,
    ReadingHome,
    Profile,
    Notes,
    Themes,
}

impl AppPage {
    pub(in crate::app) fn live_id(self) -> LiveId {
        match self {
            Self::Library => id!(page_library),
            Self::Reader => id!(page_reader),
            Self::Chat => id!(page_chat),
            Self::Skills => id!(page_skills),
            Self::Vocab => id!(page_vocab),
            Self::Statistics => id!(page_statistics),
            Self::Settings => id!(page_settings),
            Self::ReadingHome => id!(page_reading_home),
            Self::Profile => id!(page_profile),
            Self::Notes => id!(page_notes),
            Self::Themes => id!(page_themes),
        }
    }

    pub(in crate::app) fn from_persisted(value: usize) -> Self {
        match value {
            1 => Self::Reader,
            2 => Self::Chat,
            3 => Self::Skills,
            4 => Self::Vocab,
            5 => Self::Statistics,
            6 => Self::Settings,
            7 => Self::ReadingHome,
            8 => Self::Profile,
            9 => Self::Notes,
            10 => Self::Themes,
            _ => Self::Library,
        }
    }

    pub(in crate::app) fn persisted(self) -> usize {
        match self {
            Self::Library => 0,
            Self::Reader => 1,
            Self::Chat => 2,
            Self::Skills => 3,
            Self::Vocab => 4,
            Self::Statistics => 5,
            Self::Settings => 6,
            Self::ReadingHome => 7,
            Self::Profile => 8,
            Self::Notes => 9,
            Self::Themes => 10,
        }
    }
}

pub(in crate::app) static PARAGRAPHS: LazyLock<RwLock<Vec<String>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));
pub(in crate::app) static CODE_BLOCKS: LazyLock<RwLock<Vec<Option<String>>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

pub(in crate::app) fn replace_paragraphs(chunks: Vec<String>) {
    if *PARAGRAPHS.read().unwrap() == chunks {
        return;
    }
    READER_CONTENT_VERSION.fetch_add(1, Ordering::Relaxed);
    let code_blocks = chunks
        .iter()
        .map(|chunk| readwise_core::books::epub_meta::code_block_text(chunk))
        .collect();
    *CODE_BLOCKS.write().unwrap() = code_blocks;
    *PARAGRAPHS.write().unwrap() = chunks;
}

/// 全局数据库句柄：后台线程初始化后写入，各处只读使用。
pub(in crate::app) static DB: OnceLock<readwise_core::Db> = OnceLock::new();
/// Last database counts successfully projected to the UI. Hidden mobile
/// subtrees can be instantiated only after a rotation, so their labels need a
/// process-lifetime source of truth instead of falling back to DSL defaults.
pub(in crate::app) static DB_READY_COUNTS: LazyLock<RwLock<Option<(usize, usize)>>> =
    LazyLock::new(|| RwLock::new(None));
pub(in crate::app) static APP_STARTED_AT: OnceLock<Instant> = OnceLock::new();
pub(in crate::app) static INITIAL_LIBRARY_READY_LOGGED: AtomicBool = AtomicBool::new(false);
/// Process-lifetime navigation state. Android can rebuild Makepad's App while
/// keeping the native process alive during an OEM configuration transition.
pub(in crate::app) static ACTIVE_PAGE: AtomicUsize = AtomicUsize::new(0);
/// Active dynamic ColorTheme (built-in Chinese traditional theme or user-defined custom theme).
/// When `Some`, overrides `reader_scene_palette` across the entire app without invalidating pagination.
pub(in crate::app) static ACTIVE_THEME: LazyLock<RwLock<Option<ColorTheme>>> =
    LazyLock::new(|| RwLock::new(None));
pub(in crate::app) static ALL_THEMES: LazyLock<RwLock<Vec<ColorTheme>>> =
    LazyLock::new(|| RwLock::new(ColorTheme::builtin_themes()));
pub(in crate::app) static ACTIVE_THEME_VERSION: AtomicU64 = AtomicU64::new(0);
pub(in crate::app) static PRONUNCIATION_ACCENT: LazyLock<RwLock<PronunciationAccent>> =
    LazyLock::new(|| RwLock::new(PronunciationAccent::Us));
pub(in crate::app) static VOCAB_AUTO_SPEAK: AtomicBool = AtomicBool::new(true);

pub(in crate::app) fn startup_elapsed_ms() -> Option<u128> {
    APP_STARTED_AT
        .get()
        .map(Instant::elapsed)
        .map(|d| d.as_millis())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(in crate::app) static LOCAL_AI_MANAGER: LazyLock<
    std::sync::Mutex<readwise_core::local_ai::LocalAiManager>,
> = LazyLock::new(|| std::sync::Mutex::new(readwise_core::local_ai::LocalAiManager::default()));
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(in crate::app) static LOCAL_AI_CANCEL: AtomicBool = AtomicBool::new(false);

/// 书架数据（后台加载，UI 投影封面完成通知）。
pub(in crate::app) static SHELF: LazyLock<RwLock<Vec<ShelfItem>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));
pub(in crate::app) static PDF_COVERS_SCHEDULED: AtomicBool = AtomicBool::new(false);
pub(in crate::app) static SHELF_COVER_REVISION: AtomicUsize = AtomicUsize::new(0);

/// 书架筛选后的 PortalList 投影。筛选变化时通过 revision 切换等价模板，
/// 避免较短结果集复用上一筛选留下的卡片。
pub(in crate::app) static SHELF_VISIBLE: LazyLock<RwLock<ListProjection<ShelfItem>>> =
    LazyLock::new(|| RwLock::new(ListProjection::default()));

/// PortalList 数据投影。revision 变化时列表切换等价模板，确保 Makepad 不会把
/// 相同 item id 的旧卡片继续留在新的数据集合里。
pub(in crate::app) struct ListProjection<T> {
    pub(in crate::app) revision: usize,
    pub(in crate::app) entries: Vec<T>,
}

impl<T> Default for ListProjection<T> {
    fn default() -> Self {
        Self {
            revision: 0,
            entries: Vec::new(),
        }
    }
}

impl<T> ListProjection<T> {
    pub(in crate::app) fn replace(&mut self, entries: Vec<T>) {
        self.revision = self.revision.wrapping_add(1).max(1);
        self.entries = entries;
    }

    pub(in crate::app) fn entry_for_item_id(&self, item_id: usize) -> Option<&T> {
        self.entries.get(item_id)
    }
}

/// 当前书的笔记（后台线程刷新，NoteList 展示引用并允许编辑正文）。
pub(in crate::app) static NOTES: LazyLock<
    RwLock<ListProjection<readwise_core::notes::models::Note>>,
> = LazyLock::new(|| RwLock::new(ListProjection::default()));

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum ChatRole {
    User,
    Assistant,
}

#[derive(Clone)]
pub(in crate::app) struct ChatMessage {
    pub(in crate::app) role: ChatRole,
    pub(in crate::app) text: String,
}

#[derive(Default)]
pub(in crate::app) struct ChatData {
    pub(in crate::app) messages: Vec<ChatMessage>,
    pub(in crate::app) streaming_text: String,
    pub(in crate::app) is_streaming: bool,
    /// Replacing a thread can reuse the same PortalList row IDs.
    pub(in crate::app) revision: u64,
    pub(in crate::app) streaming_revision: u64,
}

pub(in crate::app) static CHAT_DATA: LazyLock<RwLock<ChatData>> =
    LazyLock::new(|| RwLock::new(ChatData::default()));

/// AI 技能 / Prompt 模板（后台刷新，SkillList 与发送请求只读）。
pub(in crate::app) static SKILLS: LazyLock<
    RwLock<ListProjection<readwise_core::skills::models::Skill>>,
> = LazyLock::new(|| RwLock::new(ListProjection::default()));

/// 生词本当前筛选结果。与笔记、技能共享同一种有版本的列表投影。
pub(in crate::app) static VOCAB_VISIBLE: LazyLock<RwLock<ListProjection<VocabEntry>>> =
    LazyLock::new(|| RwLock::new(ListProjection::default()));

pub(in crate::app) static PROFILE_STATISTICS: LazyLock<RwLock<Option<StatisticsSnapshot>>> =
    LazyLock::new(|| RwLock::new(None));
pub(in crate::app) static ALL_NOTES: LazyLock<RwLock<Vec<readwise_core::notes::models::Note>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

#[derive(Clone)]
pub(in crate::app) struct ShelfItem {
    pub(in crate::app) id: String,
    pub(in crate::app) title: String,
    pub(in crate::app) author: String,
    pub(in crate::app) status: String,
    pub(in crate::app) progress_current: i64,
    pub(in crate::app) progress_total: i64,
    pub(in crate::app) last_read_at: Option<i64>,
    pub(in crate::app) want_to_read: bool,
    pub(in crate::app) tags: Vec<String>,
    pub(in crate::app) cover_path: Option<String>,
    pub(in crate::app) file_path: String,
}

/// Keep the open book in this process; otherwise use persisted reading time.

/// 当前打开的书（后台线程写入，UI 读）。
pub(in crate::app) static CURRENT_BOOK: LazyLock<RwLock<Option<OpenBook>>> =
    LazyLock::new(|| RwLock::new(None));
pub(in crate::app) static READER_BOOKMARKS: LazyLock<RwLock<Vec<readwise_core::books::Bookmark>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));
pub(in crate::app) static READER_SEARCH_RESULTS: LazyLock<RwLock<Vec<ReaderSearchHit>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));
pub(in crate::app) static READER_HIGHLIGHT_JUMPS: LazyLock<RwLock<Vec<ReaderSearchHit>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

#[derive(Debug, Clone)]
pub(in crate::app) struct ReaderSearchHit {
    pub(in crate::app) chapter: usize,
    pub(in crate::app) block: usize,
    pub(in crate::app) excerpt: String,
}
pub(in crate::app) static OPEN_BOOK_REQUEST_ID: AtomicU64 = AtomicU64::new(0);
pub(in crate::app) static READER_BOOK_PAGINATION_REVISION: AtomicU64 = AtomicU64::new(0);

pub(in crate::app) fn hash_u64(
    feed: impl FnOnce(&mut std::collections::hash_map::DefaultHasher),
) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    feed(&mut hasher);
    hasher.finish()
}

pub(in crate::app) fn reader_book_content_key() -> Option<(String, u64, usize)> {
    use std::hash::Hash;
    let book = CURRENT_BOOK.read().unwrap();
    let book = book.as_ref()?;
    let request_id = OPEN_BOOK_REQUEST_ID.load(Ordering::Relaxed);
    let revision = READER_BOOK_PAGINATION_REVISION.load(Ordering::Relaxed);
    let gloss_enabled = *GLOSS_ENABLED.read().unwrap();
    let key = hash_u64(|h| {
        book.id.hash(h);
        request_id.hash(h);
        revision.hash(h);
        gloss_enabled.hash(h);
    });
    Some((book.id.clone(), key, book.chapters.len()))
}

/// Visible layout changes only when the displayed content or typography does.
/// A known-word save rebuilds book-wide page counts, but silencing an existing
/// ruby does not invalidate the active page's geometry or reading anchor.
pub(in crate::app) fn reader_page_layout_signature(
    chapter: usize,
    content_version: u64,
    layout_key: u64,
) -> u64 {
    use std::hash::Hash;
    let request_id = OPEN_BOOK_REQUEST_ID.load(Ordering::Relaxed);
    hash_u64(|h| {
        request_id.hash(h);
        chapter.hash(h);
        content_version.hash(h);
        layout_key.hash(h);
    })
}

/// 当前打开的书对应的书架项。
pub(in crate::app) static CURRENT_ITEM: LazyLock<RwLock<Option<ShelfItem>>> =
    LazyLock::new(|| RwLock::new(None));
/// Retained across LiveEdit/ScriptReapply, just like the requested book.
pub(in crate::app) static READER_OPEN_ERROR: LazyLock<RwLock<Option<String>>> =
    LazyLock::new(|| RwLock::new(None));

pub(in crate::app) fn requested_book_is_ready() -> bool {
    let requested_id = CURRENT_ITEM
        .read()
        .unwrap()
        .as_ref()
        .map(|item| item.id.clone());
    CURRENT_BOOK
        .read()
        .unwrap()
        .as_ref()
        .is_some_and(|book| requested_id.as_deref() == Some(book.id.as_str()))
}

/// 阅读字号（None = 用主题默认；A+/A- 调整后生效）。
pub(in crate::app) static READER_FONT_SIZE: LazyLock<RwLock<Option<f32>>> =
    LazyLock::new(|| RwLock::new(None));
pub(in crate::app) static READER_BOLD_TEXT: LazyLock<RwLock<bool>> =
    LazyLock::new(|| RwLock::new(false));
pub(in crate::app) static READER_CHARACTER_SPACING: LazyLock<RwLock<f32>> =
    LazyLock::new(|| RwLock::new(0.0));
pub(in crate::app) static READER_WORD_SPACING: LazyLock<RwLock<f32>> =
    LazyLock::new(|| RwLock::new(0.0));
pub(in crate::app) static READER_MARGIN: LazyLock<RwLock<f32>> = LazyLock::new(|| RwLock::new(0.0));
pub(in crate::app) static READER_JUSTIFY_TEXT: LazyLock<RwLock<bool>> =
    LazyLock::new(|| RwLock::new(false));
pub(in crate::app) static READER_TEXT_WIDTH: LazyLock<
    RwLock<readwise_core::settings::ReaderTextWidth>,
> = LazyLock::new(|| RwLock::new(Default::default()));
pub(in crate::app) static READER_INDENT_PARAGRAPHS: LazyLock<RwLock<bool>> =
    LazyLock::new(|| RwLock::new(false));
pub(in crate::app) static READER_CUSTOMISE_OPEN: AtomicBool = AtomicBool::new(false);

/// 选中文字的高亮色槽位：0=青 1=蓝 2=橙 3=黄。
pub(in crate::app) static SELECTION_SLOT: LazyLock<RwLock<usize>> =
    LazyLock::new(|| RwLock::new(0));

/// 生词注音总开关（关闭 = 原样显示文章）。
pub(in crate::app) static GLOSS_ENABLED: LazyLock<RwLock<bool>> =
    LazyLock::new(|| RwLock::new(true));

/// 当前 Makepad 明暗偏好。“跟随主题”背景直接使用它，其余阅读背景会选择
/// 对应的场景主题，并保留相同的控件明暗语义。
pub(in crate::app) static READER_THEME: LazyLock<RwLock<ReaderTheme>> =
    LazyLock::new(|| RwLock::new(ReaderTheme::Dark));

/// 书库投影方式。作为本地偏好与其他界面设置一起保存，并在旋转重建后恢复。
pub(in crate::app) static LIBRARY_VIEW_MODE: LazyLock<RwLock<LibraryViewMode>> =
    LazyLock::new(|| RwLock::new(LibraryViewMode::List));

/// 全应用场景背景：正文、导航、窗口标题栏和其余功能页共享同一纸张配色。
pub(in crate::app) static READER_BACKGROUND: LazyLock<RwLock<ReaderBackground>> =
    LazyLock::new(|| RwLock::new(ReaderBackground::Paper));
pub(in crate::app) static READER_COLUMNS: LazyLock<RwLock<ReaderColumns>> =
    LazyLock::new(|| RwLock::new(ReaderColumns::Auto));
pub(in crate::app) static READER_TURN_MODE: LazyLock<RwLock<ReaderTurnMode>> =
    LazyLock::new(|| RwLock::new(ReaderTurnMode::Curl));
pub(in crate::app) static READER_CONTENT_VERSION: AtomicU64 = AtomicU64::new(0);

/// 应用界面语言；正文内容与书籍元数据保持原文。
pub(in crate::app) static APP_LANGUAGE: LazyLock<RwLock<AppLanguage>> =
    LazyLock::new(|| RwLock::new(AppLanguage::Chinese));

pub(in crate::app) static ENGLISH_LEVEL: LazyLock<RwLock<EnglishLevel>> =
    LazyLock::new(|| RwLock::new(EnglishLevel::default()));

pub(in crate::app) fn english_level_labels(language: AppLanguage) -> Vec<String> {
    [
        "english_level_a1",
        "english_level_a2",
        "english_level_b1",
        "english_level_b2",
        "english_level_c1",
        "english_level_c2",
        "english_level_c3",
    ]
    .map(|key| crate::i18n::text(language, key).to_string())
    .to_vec()
}

pub(in crate::app) fn english_level_menu_width(size: DVec2, safe: SafeAreaInsets) -> f64 {
    if size.x > 0.0 {
        (size.x - safe.left - safe.right - 48.0).clamp(1.0, 180.0)
    } else {
        180.0
    }
}

pub(in crate::app) fn app_language() -> AppLanguage {
    *APP_LANGUAGE.read().unwrap()
}

pub(in crate::app) fn tr(key: &'static str) -> &'static str {
    crate::i18n::text(app_language(), key)
}

pub(in crate::app) fn localized(chinese: &'static str, english: &'static str) -> &'static str {
    if app_language() == AppLanguage::English {
        english
    } else {
        chinese
    }
}

/// EPUB 正文字体；应用 UI 与注音释义不跟随此设置。
pub(in crate::app) static READER_FONT: LazyLock<RwLock<ReaderFont>> =
    LazyLock::new(|| RwLock::new(ReaderFont::Original));

/// EPUB 正文行距；带注音段落始终比普通段落保留更多垂直空间。
pub(in crate::app) static READER_SPACING: LazyLock<RwLock<ReaderSpacing>> =
    LazyLock::new(|| RwLock::new(ReaderSpacing::Default));

pub(in crate::app) static READER_SETTINGS_SAVE_VERSION: AtomicU64 = AtomicU64::new(0);
pub(in crate::app) static READER_SETTINGS_SAVE_LOCK: LazyLock<Mutex<()>> =
    LazyLock::new(|| Mutex::new(()));
pub(in crate::app) static READER_PROGRESS_SAVE_VERSION: AtomicU64 = AtomicU64::new(0);
pub(in crate::app) static READER_PROGRESS_SAVE_LOCK: LazyLock<Mutex<()>> =
    LazyLock::new(|| Mutex::new(()));

pub(in crate::app) const READER_FONT_DEFAULT: f32 = 11.0;
pub(in crate::app) const READER_FONT_MIN: f32 = 8.0;
pub(in crate::app) const READER_FONT_MAX: f32 = 20.0;

/// 当前选区（块 + TextFlow UTF-8 字节区间，ChapterList 写入，App 读）。
pub(in crate::app) type TextPoint = (usize, usize);
pub(in crate::app) type TextRange = (TextPoint, TextPoint);
pub(in crate::app) static SEL_RANGE: LazyLock<RwLock<Option<TextRange>>> =
    LazyLock::new(|| RwLock::new(None));

/// 原生 PortalList 选区导出的纯文本（添加笔记时作为引用）。
pub(in crate::app) static SELECTED_TEXT: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new(String::new()));

/// 选区菜单覆盖在 ChapterList 上方；菜单按下到抬起期间阻止指针事件继续穿透正文。
pub(in crate::app) static SELECTION_POPUP_POINTER: AtomicBool = AtomicBool::new(false);
/// A visible reader information card owns pointer and scroll input above the page.
pub(in crate::app) static READER_INFO_POPUP_OPEN: AtomicBool = AtomicBool::new(false);

/// 当前章下标（App 写、TocList 读，做高亮）。
pub(in crate::app) static CURRENT_CHAPTER: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
/// First visible paragraph, used only to restore an Android same-process App rebuild.
pub(in crate::app) static CURRENT_READER_BLOCK: AtomicUsize = AtomicUsize::new(0);
/// Exact offset inside the first visible paragraph, stored as `f64::to_bits()`.
pub(in crate::app) static CURRENT_READER_SCROLL_BITS: AtomicU64 = AtomicU64::new(0.0_f64.to_bits());
pub(in crate::app) static CURRENT_READER_SOURCE: AtomicUsize = AtomicUsize::new(usize::MAX);

pub(in crate::app) fn shelf_status(
    language: AppLanguage,
    status: &str,
    cur: i64,
    total: i64,
) -> String {
    let name = match (language, status) {
        (AppLanguage::English, "reading") => "Reading",
        (AppLanguage::English, "completed") => "Finished",
        (AppLanguage::English, _) => "Unread",
        (_, "reading") => "在读",
        (_, "completed") => "读完",
        _ => "未读",
    };
    if total > 0 {
        format!("{} · {}%", name, (cur * 100 / total).min(100))
    } else {
        name.to_string()
    }
}

pub(in crate::app) fn preview_text(text: &str, max_chars: usize) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = compact.chars();
    let preview: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", preview)
    } else {
        preview
    }
}

#[cfg(test)]
mod list_projection_tests {
    use super::*;

    #[test]
    fn empty_projection_has_no_renderable_item() {
        let projection = ListProjection::<&str>::default();

        assert!(projection.entries.is_empty());
        assert_eq!(projection.entry_for_item_id(0), None);
    }

    #[test]
    fn replacing_and_shrinking_invalidates_stale_item_ids() {
        let mut projection = ListProjection::default();
        projection.replace(vec!["first", "second", "third"]);
        let first_revision = projection.revision;

        projection.replace(vec!["replacement"]);

        assert!(projection.revision > first_revision);
        assert_eq!(projection.entry_for_item_id(0), Some(&"replacement"));
        assert_eq!(projection.entry_for_item_id(1), None);
        assert_eq!(projection.entry_for_item_id(2), None);
    }

    #[test]
    fn replacing_with_empty_never_creates_a_placeholder_entry() {
        let mut projection = ListProjection::default();
        projection.replace(vec!["note"]);
        let populated_revision = projection.revision;

        projection.replace(Vec::new());

        assert!(projection.revision > populated_revision);
        assert!(projection.entries.is_empty());
        assert_eq!(projection.entry_for_item_id(0), None);
    }
}
