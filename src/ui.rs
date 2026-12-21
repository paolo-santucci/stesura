//! First application vertical slice: library, continuous editor and durable save.
//! The specialized paginated widget remains a separately tested spike.

mod editor_view;
mod error_text;
mod feature_actions;
mod i18n;
mod library_text;
mod library_view;
mod projected_action;
mod smoke;
mod style;
mod window;

pub(crate) use i18n::init;
pub(crate) use smoke::check_italian_locale;
pub use smoke::{keyboard_smoke, smoke};
pub use window::run;

const APP_ID: &str = "io.github.paolo_santucci.Stesura";
