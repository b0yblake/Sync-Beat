#![forbid(unsafe_code)]
pub mod cinema;
pub mod desk;
pub mod engine;
pub mod mix;
pub mod prefs;
pub mod share;
pub mod words;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
