mod app;
mod console;
pub mod docs;
pub mod http;
pub mod mcp;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod testing;

pub use app::{configure, create};
