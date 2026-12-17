//! Custom Makepad 2.0 widgets owned by the ReadWise app.
//!
//! Each submodule defines both its Rust `Widget` implementation and its
//! Splash `script_mod!` registration.

pub mod ai_lists;
pub mod book_shelf;
pub mod chapter_list;
pub mod indicators;
pub mod reader_panels;
pub mod vocab_list;

pub use ai_lists::*;
pub use book_shelf::*;
pub use chapter_list::*;
pub use indicators::*;
pub use reader_panels::*;
pub use vocab_list::*;

/// Registers all app-owned custom widget templates into `mod.widgets.*`.
pub fn script_mod(vm: &mut makepad_widgets::ScriptVm) {
    book_shelf::script_mod(vm);
    reader_panels::script_mod(vm);
    ai_lists::script_mod(vm);
    vocab_list::script_mod(vm);
    indicators::script_mod(vm);
    chapter_list::script_mod(vm);
}
