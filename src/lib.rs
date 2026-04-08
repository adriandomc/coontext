//! Coontext — Screenshot-to-markdown documentation tool for AI agents.
//!
//! 100% Rust, Iced GUI, no webview.

pub mod app;
pub mod core;
pub mod i18n;
pub mod services;
pub mod utils;
pub mod views;
pub mod widgets;

pub use app::Coontext;
