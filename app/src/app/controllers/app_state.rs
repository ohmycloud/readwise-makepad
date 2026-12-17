//! Domain-grouped runtime UI state structs owned by `App`.
//!
//! Replaces 84 flat fields on `App` with 7 bounded-context state containers,
//! each implementing `Default` for Makepad's `#[derive(Script, ScriptHook)]`.

use crate::app::*;

/// Navigation, responsive breakpoints, safe-area insets, and virtual keyboard state.
#[derive(Default)]
pub(in crate::app) struct NavigationState {
    pub(in crate::app) active_page: AppPage,
    pub(in crate::app) on_reader_page: bool,
    pub(in crate::app) compact_layout: bool,
    pub(in crate::app) responsive_layout_initialized: bool,
    pub(in crate::app) responsive_window_size: DVec2,
    /// A responsive transition can recreate hidden widget subtrees during the
    /// next Draw. Project state only after that draw has instantiated them.
    pub(in crate::app) pending_ui_projection_after_draw: bool,
    pub(in crate::app) virtual_keyboard_open: bool,
    pub(in crate::app) virtual_keyboard_height: f64,
    pub(in crate::app) safe_area_insets: SafeAreaInsets,
    pub(in crate::app) app_in_foreground: bool,
    pub(in crate::app) trackpad_guard: TrackpadScrollGuard,
}

/// Bookshelf filtering, action menu overlay, modal editors, and import / LAN transfer state.
#[derive(Default)]
pub(in crate::app) struct LibraryState {
    pub(in crate::app) shelf_ready: bool,
    pub(in crate::app) pending_last_read_open: bool,
    /// 书库标签筛选与模态编辑状态只由 App 持有，卡片保持纯投影。
    pub(in crate::app) tag_filter: Option<String>,
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    pub(in crate::app) import_picker_frame: Option<NextFrame>,
    pub(in crate::app) import_dialog_open: bool,
    pub(in crate::app) lan_transfer_mode: bool,
    pub(in crate::app) lan_transfer: Option<crate::lan_transfer::LanTransfer>,
    pub(in crate::app) lan_transfer_status: String,
    pub(in crate::app) lan_import_count: usize,
    pub(in crate::app) editing_book_tags_id: Option<String>,
    pub(in crate::app) editing_book_title_id: Option<String>,
    /// 三点菜单由书库公共覆盖层持有，卡片只提供书籍 id 与按钮锚点。
    pub(in crate::app) action_book_id: Option<String>,
    pub(in crate::app) action_anchor: Option<Rect>,
    pub(in crate::app) pending_action_layout: bool,
    /// 待用户确认删除的 (book_id, title)。实际磁盘与数据库操作只在确认后开始。
    pub(in crate::app) pending_delete_book: Option<(String, String)>,
}

/// Active reading session: chapter, pagination, timers, toolbar, swipe, and side panels.
#[derive(Default)]
pub(in crate::app) struct ReaderState {
    pub(in crate::app) chapter_idx: usize,
    pub(in crate::app) pagination_content_key: u64,
    pub(in crate::app) page_span: usize,
    pub(in crate::app) pending_pagination_layout: bool,
    pub(in crate::app) footer_signature: u64,
    pub(in crate::app) toolbar_visible: bool,
    pub(in crate::app) arrow_caption_layout: Option<bool>,
    pub(in crate::app) code_refresh_frame: Option<NextFrame>,
    pub(in crate::app) swipe: ReaderSwipeGesture,
    pub(in crate::app) session_id: Option<String>,
    pub(in crate::app) session_pending: bool,
    pub(in crate::app) session_invalidated: bool,
    pub(in crate::app) checkpoint_timer: Timer,
    pub(in crate::app) progress_save_timer: Timer,
    pub(in crate::app) statistics_after_pending_session: bool,
    pub(in crate::app) toc_open: bool,
    pub(in crate::app) bookmarks_open: bool,
    pub(in crate::app) search_open: bool,
    pub(in crate::app) search_query: String,
    /// The TOC may be opened before its hidden panel has painted its first frame.
    pub(in crate::app) pending_toc_first_draw: bool,
    pub(in crate::app) note_open: bool,
    pub(in crate::app) ai_open: bool,
    pub(in crate::app) note_quote_text: String,
}

/// Floating reader overlays owned at window/page level: selection toolbar and offline word card.
#[derive(Default)]
pub(in crate::app) struct ReaderOverlayState {
    /// 选区工具条由 App 这一覆盖层所有者定位；锚点是选区手势结束的屏幕坐标。
    pub(in crate::app) selection_popup_anchor: Option<DVec2>,
    pub(in crate::app) selection_popup_layout_frame: Option<NextFrame>,
    pub(in crate::app) pending_selection_popup_layout: bool,
    pub(in crate::app) selection_ai_open: bool,
    pub(in crate::app) selection_more_open: bool,
    pub(in crate::app) selection_highlight_pending: bool,
    pub(in crate::app) selection_ai_draft: String,
    pub(in crate::app) selection_ai_focus_pending: bool,
    /// 缓存最近一次已应用到划词工具条的 (width_bits, is_english)，减少重复 script_apply_eval。
    pub(in crate::app) selection_action_style_key: Option<(u64, bool)>,
    /// 生词释义卡片由阅读器覆盖层定位，避免参与纵向正文布局。
    pub(in crate::app) word_card_anchor: Option<WordCardAnchor>,
    pub(in crate::app) word_card_context: String,
    pub(in crate::app) word_card_copied: bool,
    pub(in crate::app) pending_word_card_layout: bool,
    /// 释义卡片当前展示的 (word, lemma, gloss)。
    pub(in crate::app) card: Option<(String, String, String)>,
    /// 缓存当前词卡的词典解析结果，避免打开与定位时重复查询词典。
    pub(in crate::app) word_card_content: Option<crate::reader_word_card::Content>,
    /// 缓存最近一次已应用到词卡 4 个按钮的 (width_bits, is_english)，减少重复 script_apply_eval。
    pub(in crate::app) word_card_action_style_key: Option<(u64, bool)>,
}

/// Reader customise (aA) popover draft, active tab, font preview, and open dropdown state.
#[derive(Default)]
pub(in crate::app) struct CustomiseState {
    pub(in crate::app) draft: Option<ReaderSettings>,
    pub(in crate::app) tab: ReaderSettingsTab,
    pub(in crate::app) open_dropdown: Option<LiveId>,
    pub(in crate::app) font_tap: FontMenuTap,
    pub(in crate::app) active_font_applied: Option<ReaderFont>,
    pub(in crate::app) preview_font_applied: Option<ReaderFont>,
    pub(in crate::app) pending_preview_after_draw: bool,
}

/// Vocabulary book filter, search query, and FSRS flashcard review queue.
#[derive(Default)]
pub(in crate::app) struct VocabState {
    pub(in crate::app) entries: Vec<VocabEntry>,
    pub(in crate::app) filter: VocabFilter,
    pub(in crate::app) search: String,
    pub(in crate::app) review_queue: Vec<String>,
    pub(in crate::app) review_index: usize,
    pub(in crate::app) review_round_size: usize,
    pub(in crate::app) review_round_completed: usize,
    pub(in crate::app) review_round_mastered: usize,
    pub(in crate::app) review_round_done: bool,
    pub(in crate::app) review_revealed: bool,
    pub(in crate::app) review_pending: bool,
}

impl VocabState {
    pub(in crate::app) fn is_review_stage_open(&self) -> bool {
        !self.review_queue.is_empty() || self.review_round_done
    }
}

/// Remote AI chat streaming, local AI server session, and custom skill editing state.
#[derive(Default)]
pub(in crate::app) struct AiState {
    pub(in crate::app) backend: Option<OpenAiClient>,
    pub(in crate::app) request: Option<RequestId>,
    pub(in crate::app) stream: AiSseDecoder,
    pub(in crate::app) timeout: Timer,
    pub(in crate::app) settings: AiSettings,
    pub(in crate::app) local_settings: LocalAiSettings,
    pub(in crate::app) local_session: Option<LocalAiSession>,
    pub(in crate::app) local_poll_timer: Timer,
    pub(in crate::app) chat_thread_id: Option<String>,
    pub(in crate::app) editing_skill_id: Option<String>,
    /// 仅应用到下一条用户消息的自定义技能。
    pub(in crate::app) pending_skill_id: Option<String>,
}
