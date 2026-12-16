use crate::app_ui_index::AppUiIndex;
use crate::chapter_image::ChapterImageAction;
use crate::reader_book_pages::BookPages;
use crate::reader_display::ParagraphCache;
use crate::reader_list::{ReaderList, ReaderListWidgetExt, ReaderListWidgetRefExt};
use crate::reader_page_turn::{DrawReaderPageTurn, PageTurn};
use crate::reader_paint::apply_widget_paint;
use crate::reader_scroll::{ScrollBoundaryTurn, ScrollbarPointer};
use crate::reader_settings_panel::{FontMenuTap, ReaderSettingsTab};
use crate::reader_touch::{DoubleTap, ListTap, TapOutcome, ToolbarTap, TrackpadScrollGuard};
use crate::reader_word::word_range_at;
use crate::ruby_word::RubyWordAction;
use crate::sample_chapter;
use crate::settings_swatch::ColorKind;
use crate::shelf_list::*;
use makepad_widgets::makepad_draw::text::geom::Point as LayoutPoint;
use makepad_widgets::makepad_draw::text::layouter::LaidoutText;
use makepad_widgets::makepad_draw::turtle::RowAlign;
use makepad_widgets::makepad_platform::event::{TouchPoint, TouchState, WindowDragQueryResponse};
use makepad_widgets::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, RwLock};
use std::time::Instant;

mod action_guards;
mod controllers;
mod domain;
mod layout_metrics;
mod palette;
mod state;
mod ui;
mod widgets;

use action_guards::*;
#[cfg(test)]
use controllers::{effective_footer_visible_pages, reader_footer_column_spec};
use controllers::{
    AiState, CustomiseState, LibraryState, NavigationState, ReaderControls, ReaderOverlayState,
    ReaderState, ThemesState, VocabState,
};
use domain::reader_prepare;
use domain::CardAction;
use domain::*;
use layout_metrics::*;
use palette::*;
pub(crate) use palette::{current_reader_image_palette, current_reader_link_color};
use state::ChatMessage;
use state::*;
use widgets::*;

// Declare `LXGWWenKaiRegular.ttf` explicitly so iOS's `FontSet::System`
// manifest still bundles the CJK typeface referenced by `palette.rs` and
// `reader_customise.rs` (desktop and Android deduplicate it automatically).
app_main!(
    App,
    font_assets: ["makepad_widgets/resources/LXGWWenKaiRegular.ttf"]
);

#[derive(Script, ScriptHook)]
pub struct App {
    #[source]
    source: ScriptObjectRef,
    #[live]
    ui: WidgetRef,
    #[rust]
    reload_count: usize,
    #[rust]
    nav: NavigationState,
    #[rust]
    library: LibraryState,
    #[rust]
    reader: ReaderState,
    #[rust]
    overlays: ReaderOverlayState,
    #[rust]
    customise: CustomiseState,
    #[rust]
    vocab: VocabState,
    #[rust]
    ai: AiState,
    #[rust]
    themes: ThemesState,
}
