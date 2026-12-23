//! First application vertical slice: library, continuous editor and durable save.
//! The specialized paginated widget remains a separately tested spike.

mod accelerators;
mod book_editor;
mod book_pane;
mod buffer_render;
mod caret_memory;
mod chapter_actions;
mod chapter_heads;
mod chapter_registry;
mod chrome_dimming;
mod close_guard;
mod corner_status;
mod edit_actions;
mod edit_bridge;
mod editor_view;
mod enter_controller;
mod enter_gesture;
mod error_text;
mod failure_text;
mod feature_actions;
mod flush_pump;
mod format_tags;
mod go_to;
mod i18n;
mod library_dir;
mod library_text;
mod library_view;
mod manuscript_view;
mod margin_pane;
#[cfg(feature = "fixture")]
mod measure;
mod navigation_actions;
mod page_theme;
mod project_window;
mod projected_action;
mod rename_popover;
mod save_banner;
mod sheet_geometry;
mod shortcuts_dialog;
mod smoke;
mod style;
mod window;

pub(crate) use i18n::init;
pub(crate) use smoke::check_italian_locale;
pub use smoke::{keyboard_smoke, smoke};
pub use window::run;

const APP_ID: &str = "io.github.paolo_santucci.Stesura";
