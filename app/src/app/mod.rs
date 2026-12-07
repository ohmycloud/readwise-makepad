use crate::app_ui_index::AppUiIndex;
use crate::chapter_image::ChapterImageAction;
use crate::reader_book_pages::BookPages;
use crate::reader_display::ParagraphCache;
use crate::reader_list::{ReaderList, ReaderListWidgetExt, ReaderListWidgetRefExt};
use crate::reader_page_turn::{DrawReaderPageTurn, PageTurn};
use crate::reader_paint::apply_widget_paint;
use crate::reader_scroll::{ScrollBoundaryTurn, ScrollbarPointer};
use crate::reader_settings_panel::{FontMenuTap, ReaderSettingsTab};
use crate::reader_touch::{DoubleTap, ListTap, TapOutcome, ToolbarTap};
use crate::reader_word::word_range_at;
use crate::ruby_word::RubyWordAction;
use crate::sample_chapter;
use crate::settings_swatch::ColorKind;
use crate::shelf_list::*;
use makepad_ai::{
    AiBackend, AiEvent, AiRequest, BackendConfig, Message, OpenAiBackend, RequestId, StreamDelta,
};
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
    ReaderState, VocabState,
};
use domain::reader_prepare;
use domain::*;
use layout_metrics::*;
use palette::*;
pub(crate) use palette::{current_reader_image_palette, current_reader_link_color};
use state::*;
use widgets::*;

app_main!(App);

#[cfg(target_os = "ios")]
pub fn app_main_ios() {
    Cx::init_log();
    if Cx::pre_start() {
        return;
    }
    let mut inner = makepad_widgets::makepad_platform::_app_main_event_closure!(App);
    let mut started = false;
    let cx = std::rc::Rc::new(std::cell::RefCell::new(Cx::new(Box::new(
        move |cx: &mut Cx, event: &Event| {
            // Makepad's iOS backend fires `IosEvent::Init` (which dispatches `Event::Startup`)
            // on every `apply_new_window_geom` call until `draw_in_rect` clears `first_draw`.
            // Under iOS 27's UIScene lifecycle, `viewSafeAreaInsetsDidChange` fires before the
            // first Metal draw, causing a second `Event::Startup` that constructs a new `App`
            // while the first `App`'s `WindowId(0)` is still alive — shifting `main_window` to
            // `WindowId(1)` while all iOS touch events hardcode `WindowId(0)`.
            if matches!(event, Event::Startup) {
                if started {
                    return;
                }
                started = true;
                crate::ios_scene::install_keyboard_workarounds();
            }
            inner(cx, event);
        },
    ))));
    let studio_http = makepad_widgets::makepad_platform::resolve_studio_http();
    cx.borrow_mut().init_websockets(&studio_http);
    if makepad_widgets::makepad_platform::should_run_stdin_loop_from_env() {
        cx.borrow_mut().in_makepad_studio = true;
    }
    cx.borrow_mut().init_cx_os();
    Cx::event_loop(cx);
}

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
}
