//! The part of `--measure-editor` about the book as a whole (NFR-02): scrolling,
//! resizing, zooming and reordering, each until the first frame painted after it.
//!
//! Work that the application leaves for later, such as counting the pages that
//! are not on screen, is not in the figure of the operation that caused it.

use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;

use super::hosts::slots::MANUSCRIPT_VIEW;
use super::measure::{settle, PaintWatch, Series};
use super::page_surface::PageSurface;
use super::structure_view::STRUCTURE;
use super::window::Workspace;

/// Repetitions of each operation.
const TIMES: usize = 20;
/// The widths the window goes through, in pixels.
const WIDTHS: [i32; 2] = [1000, 1280];
const HEIGHT: i32 = 800;

/// One operation: its name in the report and the times of its repetitions.
pub(super) struct Operation {
    name: &'static str,
    series: Series,
    /// Repetitions after which no frame was painted within the wait.
    missed: usize,
}

impl Operation {
    /// Runs `step` [`TIMES`] times, each from a window at rest.
    fn measure(
        name: &'static str,
        window: &adw::ApplicationWindow,
        mut step: impl FnMut(usize),
    ) -> Self {
        let mut samples: Vec<Duration> = Vec::with_capacity(TIMES);
        for turn in 0..TIMES {
            settle(window);
            let watch = PaintWatch::start(window);
            let started = Instant::now();
            step(turn);
            if watch.is_some_and(PaintWatch::finish) {
                samples.push(started.elapsed());
            }
        }
        Self {
            name,
            missed: TIMES - samples.len(),
            series: Series::of(samples),
        }
    }

    /// The line of the report.
    pub(super) fn line(&self) -> String {
        let line = self.series.line(self.name);
        format!("{line}, {} without a painted frame", self.missed)
    }
}

fn activate(window: &adw::ApplicationWindow, action: &str, target: Option<&glib::Variant>) {
    // An action that is off changes nothing: the frame it misses is reported.
    if let Some(action) = window.lookup_action(action) {
        action.activate(target);
    }
}

/// Scrolling from the start to the end, resizing and zooming the layout on screen.
pub(super) fn of_layout(
    window: &adw::ApplicationWindow,
    surface: &dyn PageSurface,
) -> Vec<Operation> {
    let scroll = surface.scroll();
    let end = scroll.upper() - scroll.page_size();
    vec![
        Operation::measure("scroll by a twentieth of the book", window, |turn| {
            scroll.set_value(end * (turn + 1) as f64 / TIMES as f64);
        }),
        Operation::measure("scroll by a tenth of the window", window, |turn| {
            scroll.set_value(end / 2.0 + scroll.page_size() * turn as f64 / 10.0);
        }),
        Operation::measure("resize the window", window, |turn| {
            window.set_default_size(WIDTHS[turn % WIDTHS.len()], HEIGHT);
        }),
        Operation::measure("zoom in and out", window, |turn| {
            let action = if turn % 2 == 0 { "zoom-in" } else { "zoom-out" };
            activate(window, action, None);
        }),
    ]
}

/// Reordering on the page and in the Structure view, and going to that view.
pub(super) fn of_structure(window: &adw::ApplicationWindow, state: &Workspace) -> Vec<Operation> {
    let mut operations = vec![
        Operation::measure("move a chapter", window, |turn| {
            let down = turn % 2 == 0;
            let action = if down {
                "move-chapter-down"
            } else {
                "move-chapter-up"
            };
            activate(window, action, None);
        }),
        Operation::measure("go to Structure and back", window, |turn| {
            let view = if turn % 2 == 0 {
                STRUCTURE
            } else {
                MANUSCRIPT_VIEW
            };
            activate(window, "show-view", Some(&view.to_variant()));
        }),
    ];
    activate(window, "show-view", Some(&STRUCTURE.to_variant()));
    settle(window);
    let face = state
        .shell
        .borrow()
        .as_ref()
        .and_then(|shell| shell.structure().visible_face());
    if let Some(face) = face {
        // The second line is the first section of the first chapter.
        if let Some((_, _, sketch)) = face.fields().into_iter().nth(1) {
            sketch.grab_focus();
        }
        operations.push(Operation::measure(
            "move a section in Structure",
            window,
            |turn| {
                let action = if turn % 2 == 0 {
                    "structure.move-down"
                } else {
                    "structure.move-up"
                };
                if let Some(focused) = gtk::prelude::GtkWindowExt::focus(window) {
                    let _ = focused.activate_action(action, None::<&glib::Variant>);
                }
            },
        ));
    }
    activate(window, "show-view", Some(&MANUSCRIPT_VIEW.to_variant()));
    settle(window);
    operations
}
