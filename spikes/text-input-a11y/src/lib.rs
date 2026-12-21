//! Experiment (c): text input and accessibility probe.
//!
//! `text_model` is GTK-free; `widget` (behind the `gui` feature) hosts the GTK probe.

pub mod text_model;
#[cfg(feature = "gui")]
pub mod accessible;
#[cfg(feature = "gui")]
pub mod widget;
