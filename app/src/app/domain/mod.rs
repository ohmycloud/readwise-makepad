//! Domain models, pure helpers, typed async action messages, and background workers.
//!
//! Everything under `domain` runs independently of UI widget trees.

pub(in crate::app) mod ai_client;
pub(in crate::app) mod ai_workers;
pub(in crate::app) mod book;
pub(in crate::app) mod library_workers;
pub(in crate::app) mod reader_location;
#[cfg(test)]
mod reader_open_tests;
pub(in crate::app) mod reader_prepare;
pub(in crate::app) mod reader_workers;
pub(in crate::app) mod settings_workers;
pub(in crate::app) mod vocab_workers;

pub(in crate::app) use ai_client::*;
pub(in crate::app) use ai_workers::*;
pub(in crate::app) use book::*;
pub(in crate::app) use library_workers::*;
pub(in crate::app) use reader_location::*;
pub(in crate::app) use reader_workers::*;
pub(in crate::app) use settings_workers::*;
pub(in crate::app) use vocab_workers::*;
