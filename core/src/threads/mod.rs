pub mod models;
mod queries;

pub use queries::{delete_thread, get_thread, latest_thread, list_threads, save_thread};

pub fn new_thread_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
