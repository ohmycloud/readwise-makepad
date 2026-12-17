//! Domain controllers (`impl App`, `ReaderControls`, `MatchEvent`, `AppMain`).

mod actions;
mod ai_chat;
mod app_state;
mod events;
mod library;
mod library_import;
mod navigation;
mod reader_appearance;
mod reader_customise;
mod reader_customise_sync;
mod reader_i18n;
mod reader_panels;
mod reader_scene_paint;
mod reader_selection;
mod reader_session;
mod reader_word_card;
mod themes;
mod vocab;

use crate::app::*;
pub(in crate::app) use app_state::*;
#[cfg(test)]
pub(in crate::app) use themes::ThemeFilter;
pub(in crate::app) use themes::ThemesState;
#[cfg(test)]
pub(in crate::app) use reader_session::{
    effective_footer_visible_pages, reader_footer_column_spec,
};

/// Projection-local wrapper caching `AppUiIndex` lookups across batched reader UI updates.
pub(in crate::app) struct ReaderControls<'a> {
    pub(in crate::app) app: &'a App,
    pub(in crate::app) ui: AppUiIndex,
}

impl std::ops::Deref for ReaderControls<'_> {
    type Target = App;
    fn deref(&self) -> &App {
        self.app
    }
}
