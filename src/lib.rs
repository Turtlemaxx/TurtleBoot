pub mod app;
pub mod engine;
pub mod export;
#[cfg(debug_assertions)]
pub mod demo;
pub mod ic;
pub mod launch;
pub mod login;
pub mod overlay;
pub mod pages;
pub mod pic;
pub mod sound;
pub mod state;
pub mod sort;
pub mod store;
pub mod theme;
pub mod tray;
pub mod web;
pub mod widgets;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
pub mod win;
#[cfg(windows)]
pub mod win;

/// For the few words and places that differ.
pub const MAC: bool = cfg!(target_os = "macos");
pub const NAME: &str = "TurtleBoot";
