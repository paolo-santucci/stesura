//! Check `a11y-probe` (criterion A-ORCA-ATSPI, FR-10, NFR-04, EC-20).
//!
//! The probe places the caret stepwise at every scalar boundary of a small
//! text (accent, combining sequence, astral emoji, chapter separators) and
//! speaks the protocol of `spikes/m3-common/atspi_readback.py` on stdout:
//!
//! ```text
//! ready step <k> <expected-caret> <text-length>
//! ```
//!
//! then waits for `next` on stdin while keeping the GTK main loop running, so
//! that AT-SPI requests are answered. Offsets and lengths are in scalar values,
//! which is what AT-SPI counts as characters. Before the last line the probe
//! checks that every title overlay reports role heading and the title as its
//! name. The final line is an EvidenceRecord; `atspi_readback.py` ignores it.
//! The record only says that the probe ran to the end and the titles are
//! headings; the readback verdict is the driver's exit status.
//!
//! No accessibility bus (plain Xvfb, no `at-spi-bus-launcher`): exit 69 and
//! nothing on stdout; the criterion is then "not tested", never a pass.
//! Exit codes: 0 pass, 1 fail or no driver answered, 69 no accessibility bus.

use std::io::BufRead;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_chapter_sheets_spike::fixture::ChapterText;
use uuid::Uuid;

use super::latency::{evidence_line, print_evidence};
use super::{open, pump};

/// Program and application name the readback driver looks for (`--app-name`).
const APP_NAME: &str = "stesura-chapter-sheets-spike";
/// Exit status when the accessibility bus is unreachable.
const EXIT_NO_BUS: i32 = 69;
const BUS_CALL_TIMEOUT_MS: i32 = 2000;
/// How long the probe waits for the driver's `next` at each step.
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
const SETTLE_MS: u64 = 150;

/// The projection text: an accent, a combining sequence and an astral emoji in
/// the first chapter, guillemets in the second, an emoji at the end of the last.
fn probe_text() -> String {
    probe_chapters()
        .iter()
        .map(|chapter| chapter.prose.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn probe_chapters() -> Vec<ChapterText> {
    let chapter = |n: u128, prose: &str| ChapterText {
        id: Uuid::from_u128(n),
        prose: prose.to_owned(),
    };
    vec![
        chapter(1, "aè e\u{301}🌱b"),
        chapter(2, "«città» più"),
        chapter(3, "fine🌱"),
    ]
}

fn probe_titles() -> Vec<String> {
    vec![
        "Capitolo 1: «Perché è l’età» 🌱".to_owned(),
        "Capitolo 2: «Città»".to_owned(),
        "Capitolo 3: «Libertà»".to_owned(),
    ]
}

/// Every scalar boundary of `text`, 0 up to its character count.
fn probe_offsets(text: &str) -> Vec<usize> {
    (0..=text.chars().count()).collect()
}

fn protocol_line(step: usize, caret: usize, text_len: usize) -> String {
    format!("ready step {step} {caret} {text_len}")
}

/// True when the session bus answers `org.a11y.Bus.GetAddress`, which is how
/// GTK finds the accessibility bus.
fn accessibility_bus_available() -> bool {
    let Ok(session) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    session
        .call_sync(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            "org.a11y.Bus",
            "GetAddress",
            None,
            Some(glib::VariantTy::new("(s)").expect("constant type string")),
            gio::DBusCallFlags::NONE,
            BUS_CALL_TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .is_ok()
}

/// Number of title overlays that report role heading and their title as name.
fn headings_reporting_title(labels: &[gtk::Label], titles: &[String]) -> usize {
    labels
        .iter()
        .zip(titles)
        .filter(|(label, title)| {
            label.accessible_role() == gtk::AccessibleRole::Heading && label.label() == **title
        })
        .count()
}

/// Waits for the driver's next line without blocking GTK; false on timeout or
/// when the driver closed stdin.
fn wait_for_next(lines: &mpsc::Receiver<()>) -> bool {
    let deadline = Instant::now() + STEP_TIMEOUT;
    while Instant::now() < deadline {
        pump(10);
        match lines.try_recv() {
            Ok(()) => return true,
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => return false,
        }
    }
    false
}

/// Runs the check; see the module documentation.
pub fn run() -> i32 {
    if !accessibility_bus_available() {
        eprintln!("a11y-probe: no accessibility bus (exit 69; the criterion is not tested)");
        return EXIT_NO_BUS;
    }
    // The readback driver finds this process by its accessible application
    // name, which GTK reports as "Unnamed" unless it is set explicitly.
    gtk::glib::set_prgname(Some(APP_NAME));
    gtk::glib::set_application_name(APP_NAME);
    let titles = probe_titles();
    let harness = match open(probe_chapters(), &titles, 700, 500) {
        Ok(harness) => harness,
        Err(error) => {
            eprintln!("a11y-probe: manuscript rejected: {error}");
            return 1;
        }
    };
    pump(1000);
    harness.view.grab_focus();

    // A thread reads stdin so that the main thread never blocks on it.
    let (sender, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line.trim() == "next" && sender.send(()).is_err() {
                break;
            }
        }
    });

    let buffer = harness.view.buffer();
    let text_len = probe_text().chars().count();
    let offsets = probe_offsets(&probe_text());
    let mut answered = 0;
    for (step, offset) in offsets.iter().enumerate() {
        buffer.place_cursor(&buffer.iter_at_offset(*offset as i32));
        pump(SETTLE_MS);
        println!("{}", protocol_line(step, *offset, text_len));
        let _ = std::io::Write::flush(&mut std::io::stdout());
        if !wait_for_next(&lines) {
            break;
        }
        answered += 1;
    }
    let headings = headings_reporting_title(harness.titles.labels(), &titles);
    let passed = answered == offsets.len() && headings == titles.len();
    let metrics = [
        ("steps", offsets.len().to_string()),
        ("steps_answered", answered.to_string()),
        ("titles", titles.len().to_string()),
        ("titles_heading_with_name", headings.to_string()),
        ("readback_driver", "\"atspi_readback.py\"".to_owned()),
    ];
    let detail = "automated AT-SPI, Xvfb, no Orca; readback verdict is the driver's exit status";
    print_evidence(&evidence_line("A-ORCA-ATSPI", passed, &metrics, detail));
    i32::from(!passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_offsets_cover_every_scalar_boundary_with_at_least_10_steps() {
        let text = probe_text();
        let offsets = probe_offsets(&text);
        assert!(offsets.len() >= 10);
        assert_eq!(offsets[0], 0);
        assert_eq!(*offsets.last().unwrap(), text.chars().count());
        assert!(offsets.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }

    #[test]
    fn probe_text_has_accent_combining_sequence_and_astral_emoji() {
        let text = probe_text();
        assert!(text.contains('è'));
        assert!(text.contains('\u{301}'));
        assert!(text.contains('🌱'));
    }

    #[test]
    fn protocol_line_is_the_one_atspi_readback_expects() {
        assert_eq!(protocol_line(3, 5, 40), "ready step 3 5 40");
    }
}
