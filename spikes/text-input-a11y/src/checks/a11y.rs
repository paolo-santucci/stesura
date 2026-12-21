//! `--a11y-probe`: criterion C-ATEXT (FR-25, NFR-04) for `atspi_readback.py`.
//!
//! The probe drives one `ProbeTextWidget` through a fixed script of model changes. After each
//! change it prints `ready step <k> <caret> <length>` (scalar offsets, preedit excluded) on
//! stdout and waits for `next` on stdin, so the Python client can read the same widget over
//! AT-SPI while it is still. The main loop keeps running between lines: GTK answers AT-SPI
//! requests from it, so a blocking read would deadlock the client.
//!
//! Exit codes: 0 script finished, 1 the client stopped answering, 69 no accessibility bus
//! (the criterion is then "not tested", never a pass).

use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use gtk::gio;
use gtk::prelude::*;
use stesura_text_input_a11y_spike::widget::ProbeTextWidget;

use super::{pump_until, EXIT_FAILED, EXIT_UNAVAILABLE};

/// Name AT-SPI shows for this process; pass it to `atspi_readback.py --app-name`.
const APP_NAME: &str = "text-input-a11y-probe";
/// Accented letter, combining sequence (e + U+0301) and astral emoji, 7 scalars in 9 UTF-16 units.
const FIXTURE: &str = "aè e\u{301}🌱b";
const BUS_CALL_TIMEOUT_MS: i32 = 2000;
const SETTLE: Duration = Duration::from_millis(60);
const CLIENT_TIMEOUT: Duration = Duration::from_secs(30);

/// One model change of the script.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Load(&'static str, usize),
    MoveCaret(usize),
    ExtendSelectionTo(usize),
    Commit(&'static str),
    DeleteBeforeCaret(i32),
}

/// The fixed script: an empty widget, every caret offset of the fixture, a selection, a
/// commit with an astral emoji and a deletion across it. Always at least 10 steps.
fn probe_steps() -> Vec<Step> {
    let mut steps = vec![Step::Load("", 0), Step::Load(FIXTURE, 0)];
    steps.extend((1..=FIXTURE.chars().count()).map(Step::MoveCaret));
    steps.extend([
        Step::ExtendSelectionTo(2),
        Step::MoveCaret(3),
        Step::Commit("ñ🌱"),
        Step::DeleteBeforeCaret(2),
    ]);
    steps
}

fn apply(step: &Step, widget: &ProbeTextWidget, im: &gtk::IMContext) {
    match step {
        Step::Load(text, caret) => widget.load(text, *caret),
        Step::MoveCaret(offset) => assert!(widget.move_caret_to(*offset), "offset {offset}"),
        Step::ExtendSelectionTo(offset) => {
            assert!(widget.extend_selection_to(*offset), "offset {offset}")
        }
        Step::Commit(text) => im.emit_by_name::<()>("commit", &[text]),
        Step::DeleteBeforeCaret(count) => {
            im.emit_by_name::<bool>("delete-surrounding", &[&-count, count]);
        }
    }
}

/// The protocol line for step `index` that `atspi_readback.py` parses.
fn ready_line(index: usize, caret: usize, length: usize) -> String {
    format!("ready step {index} {caret} {length}")
}

/// Whether the AT-SPI bus can be reached: `org.a11y.Bus.GetAddress` on the session bus.
fn accessibility_bus_reachable() -> Result<(), String> {
    let session = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|error| format!("no session bus: {error}"))?;
    session
        .call_sync(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            "org.a11y.Bus",
            "GetAddress",
            None,
            None,
            gio::DBusCallFlags::NONE,
            BUS_CALL_TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .map(|_| ())
        .map_err(|error| format!("no accessibility bus: {error}"))
}

/// Entry point of `--a11y-probe`.
pub fn run() -> ExitCode {
    if let Err(reason) = accessibility_bus_reachable() {
        eprintln!("C-ATEXT not tested: {reason}");
        return ExitCode::from(EXIT_UNAVAILABLE);
    }
    // Without vsync the frame clock cannot stall waiting for a compositor that Xvfb lacks.
    if std::env::var_os("GDK_DEBUG").is_none() {
        std::env::set_var("GDK_DEBUG", "no-vsync");
    }
    if let Err(error) = gtk::init() {
        eprintln!("C-ATEXT not tested: no display: {error}; run under xvfb-run");
        return ExitCode::from(EXIT_UNAVAILABLE);
    }
    gtk::glib::set_prgname(Some(APP_NAME));
    gtk::glib::set_application_name(APP_NAME);

    let im = gtk::IMContextSimple::new();
    let widget = ProbeTextWidget::new(im.upcast_ref());
    widget.record_accessible_events();
    let window = gtk::Window::builder()
        .title(APP_NAME)
        .default_width(400)
        .default_height(120)
        .child(&widget)
        .build();
    window.present();
    widget.grab_focus();
    // Let the window map and register on the accessibility bus before the first sample.
    pump_until(Duration::from_millis(300), || false);

    // The client's answers arrive on a thread so the main loop never blocks on stdin.
    let (answers, from_client) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if answers.send(line).is_err() {
                break;
            }
        }
    });

    let steps = probe_steps();
    for (index, step) in steps.iter().enumerate() {
        apply(step, &widget, im.upcast_ref());
        // The notifications were sent inside `apply`; settling lets GTK flush them to the bus.
        pump_until(SETTLE, || false);
        eprintln!(
            "step {index} {step:?}: {:?}",
            widget.take_accessible_events()
        );
        println!(
            "{}",
            ready_line(index, widget.caret_offset(), widget.text_length())
        );
        if std::io::stdout().flush().is_err() {
            return ExitCode::from(EXIT_FAILED);
        }
        let mut answered = false;
        pump_until(CLIENT_TIMEOUT, || {
            answered = answered
                || from_client
                    .try_recv()
                    .is_ok_and(|line| line.trim() == "next");
            answered
        });
        if !answered {
            eprintln!("step {index}: the AT-SPI client did not answer 'next'");
            return ExitCode::from(EXIT_FAILED);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_has_at_least_ten_steps_and_starts_empty() {
        let steps = probe_steps();
        assert!(steps.len() >= 10, "{} steps", steps.len());
        assert_eq!(steps[0], Step::Load("", 0));
    }

    #[test]
    fn script_reaches_every_fixture_offset_and_an_emoji_commit() {
        let steps = probe_steps();
        for offset in 1..=7 {
            assert!(steps.contains(&Step::MoveCaret(offset)), "offset {offset}");
        }
        assert!(steps
            .iter()
            .any(|s| matches!(s, Step::Commit(t) if t.contains('🌱'))));
    }

    #[test]
    fn protocol_line_matches_the_reader() {
        assert_eq!(ready_line(3, 2, 7), "ready step 3 2 7");
    }
}
