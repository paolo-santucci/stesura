//! Checks `--latency` (criterion A-LARGE-LATENCY, FR-07, NFR-01) and the
//! shared evidence and xdotool helpers of the TASK-13 checks (`ime`, `a11y`).
//!
//! Latency: a capture-phase key controller on the window stamps t0 for every
//! key press; the next `after-paint` of the frame clock resolves all pending
//! stamps as samples (t1 - t0). `xdotool type` sends 500 characters into
//! chapter 50 of the 150,000-word fixture, three runs; the second starts
//! right after a scrollbar jump to the bottom (EC-23). Release builds only:
//! a debug build exits 64 and prints nothing, so debug and release timings are
//! never compared. The result is labelled automated, Xvfb; it is not Wayland
//! evidence. Exit codes: 0 pass, 1 fail, 64 debug build.
//!
//! The caller exports `GDK_DEBUG=no-vsync` (`tools/latency_drive.sh` does):
//! without a window manager the frame clock otherwise stalls under Xvfb.
//!
//! Test hook: `STESURA_LATENCY_INJECT_MS` blocks the main loop that long on
//! every key press, to prove that the 50 ms threshold fails. The injected value
//! is part of the record.

use std::cell::RefCell;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_chapter_sheets_spike::fixture;
use stesura_chapter_sheets_spike::fixture::ChapterText;
use stesura_chapter_sheets_spike::latency_stats::{summarise, Summary};

use super::{open, pump};

/// Exit status of a mode that refuses to run (usage error, debug build).
const EXIT_USAGE: i32 = 64;
/// NFR-01: p95 input-to-render must stay below this.
const P95_LIMIT_MS: f64 = 50.0;
const RUNS: usize = 3;
const CHARS_PER_RUN: usize = 500;
/// 0-based index of chapter 50, where the typing happens.
const TYPING_CHAPTER: usize = 49;
/// The run that starts right after the scrollbar jump (0-based).
const JUMP_RUN: usize = 1;
const XDOTOOL_DELAY_MS: &str = "12";
const RUN_TIMEOUT: Duration = Duration::from_secs(60);
const EVIDENCE_DETAIL_MAX: usize = 200;

/// NFR-01: an empty run can never pass.
fn latency_passes(summary: Option<&Summary>) -> bool {
    summary.is_some_and(|summary| summary.p95_ms < P95_LIMIT_MS)
}

/// 500 plain lowercase characters and spaces, the same in every run.
fn typed_text() -> String {
    "abcdefghi ".chars().cycle().take(CHARS_PER_RUN).collect()
}

/// Scalar offset of the first character of chapter `index` in the projection:
/// every earlier chapter plus the virtual newline that follows it.
fn chapter_start_offset(chapters: &[ChapterText], index: usize) -> usize {
    chapters[..index]
        .iter()
        .map(|chapter| chapter.prose.chars().count() + 1)
        .sum()
}

/// JSON string literal of `text` (quotes, backslashes and control characters escaped).
pub(super) fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn command_line(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
}

/// libadwaita refuses to report its version before GTK is initialised, which
/// is the case in unit tests.
fn adw_version() -> String {
    if !gtk::is_initialized() {
        return "uninitialised".to_owned();
    }
    format!(
        "{}.{}.{}",
        adw::major_version(),
        adw::minor_version(),
        adw::micro_version()
    )
}

/// The `environment` object of an EvidenceRecord (spec 5.2.1).
fn environment_json() -> String {
    let wayland =
        gdk::Display::default().is_some_and(|display| display.type_().name().contains("Wayland"));
    let rustc = command_line("rustc", &["--version"]).unwrap_or_else(|| "rustc unknown".to_owned());
    let commit = std::env::var("GITHUB_SHA")
        .ok()
        .or_else(|| command_line("git", &["rev-parse", "HEAD"]))
        .unwrap_or_else(|| "unknown".to_owned());
    let runner = std::env::var("RUNNER_NAME").unwrap_or_else(|_| "local".to_owned());
    format!(
        "{{\"gtk\":{},\"adw\":{},\"rustc\":{},\"backend\":\"{}\",\"profile\":\"{}\",\"commit\":{},\"runner\":{}}}",
        json_string(&format!(
            "{}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version()
        )),
        json_string(&adw_version()),
        json_string(&rustc),
        if wayland { "wayland" } else { "x11-xvfb" },
        if cfg!(debug_assertions) { "debug" } else { "release" },
        json_string(&commit),
        json_string(&runner),
    )
}

/// One EvidenceRecord JSON line for experiment (a). `metrics` values are raw
/// JSON; `detail` is cut to 200 characters. Never has result "not tested":
/// exit 69 is recorded by hand.
pub(super) fn evidence_line(
    criterion: &str,
    passed: bool,
    metrics: &[(&str, String)],
    detail: &str,
) -> String {
    let metrics: Vec<String> = metrics
        .iter()
        .map(|(key, value)| format!("{}:{value}", json_string(key)))
        .collect();
    let detail: String = detail.chars().take(EVIDENCE_DETAIL_MAX).collect();
    format!(
        "{{\"schema\":\"stesura.m3.evidence/1\",\"experiment\":\"a\",\"criterion\":{},\"result\":\"{}\",\"kind\":\"automated\",\"environment\":{},\"metrics\":{{{}}},\"detail\":{}}}",
        json_string(criterion),
        if passed { "pass" } else { "fail" },
        environment_json(),
        metrics.join(","),
        json_string(&detail),
    )
}

/// Prints one record on stdout and flushes, so a driver reads it at once.
pub(super) fn print_evidence(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}

/// Title of the harness window, so that xdotool can find it.
pub(super) const WINDOW_TITLE: &str = "stesura-chapter-sheets-spike";

/// Routes `xdotool` key events to `window`. Under Xvfb there is no window
/// manager, so nothing focuses the window: the pointer is moved into it (it
/// is presented at the top-left corner) and the X input focus is then set on
/// the window found by its title.
///
/// # Errors
/// A message when xdotool is missing, cannot move the pointer, or cannot find
/// and focus the window.
pub(super) fn focus_window(window: &gtk::Window) -> Result<(), String> {
    let (x, y) = (window.width() / 2, window.height() / 2);
    let moved = Command::new("xdotool")
        .args(["mousemove", &x.to_string(), &y.to_string()])
        .status()
        .map_err(|error| format!("cannot start xdotool: {error}"))?;
    if !moved.success() {
        return Err("xdotool could not move the pointer into the window".to_owned());
    }
    pump(300);
    // With the pointer already inside the window when it is mapped X sends no
    // enter event, GTK then never sees the window become active and its input
    // method context is not focused: some runs lose every key. Focus the
    // window explicitly; it is found by the title `open` gives it.
    let found = Command::new("xdotool")
        .args(["search", "--onlyvisible", "--name", WINDOW_TITLE])
        .output()
        .map_err(|error| format!("cannot start xdotool: {error}"))?;
    let found = String::from_utf8_lossy(&found.stdout);
    let id = found
        .lines()
        .last()
        .ok_or("xdotool found no visible window with the spike's title")?;
    let focused = Command::new("xdotool")
        .args(["windowfocus", id])
        .status()
        .map_err(|error| format!("cannot start xdotool: {error}"))?;
    if !focused.success() {
        return Err("xdotool could not focus the spike's window".to_owned());
    }
    pump(300);
    Ok(())
}

/// Starts `xdotool` with `args` without waiting for it.
///
/// # Errors
/// The spawn error, for example when xdotool is not installed.
pub(super) fn spawn_xdotool(args: &[&str]) -> std::io::Result<Child> {
    Command::new("xdotool")
        .args(args)
        .stdout(Stdio::null())
        .spawn()
}

/// Lets the main loop run until `child` exits or `timeout` passes; true when it
/// exited successfully. The loop must keep running: GTK delivers the typed
/// keys and paints frames only while the main context is iterated.
pub(super) fn wait_pumping(child: &mut Child, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        pump(10);
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {}
            Err(_) => return false,
        }
    }
    let _ = child.kill();
    false
}

/// Key press stamps waiting for a paint, and the finished samples of a run.
#[derive(Default)]
struct Samples {
    pending: Vec<i64>,
    done: Vec<i64>,
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, model)| model.trim().to_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned())
}

fn injected_delay_ms() -> u64 {
    std::env::var("STESURA_LATENCY_INJECT_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// Runs the check; see the module documentation.
pub fn run() -> i32 {
    if cfg!(debug_assertions) {
        eprintln!("latency: refuses to run in a debug build (use --release)");
        return EXIT_USAGE;
    }
    let book = fixture::book(1);
    let harness = match open(book.chapters.clone(), &book.titles, 900, 700) {
        Ok(harness) => harness,
        Err(error) => {
            eprintln!("latency: fixture rejected: {error}");
            return 1;
        }
    };
    pump(1500);
    if let Err(message) = focus_window(&harness.window) {
        eprintln!("latency: {message}");
        return 1;
    }

    let samples = Rc::new(RefCell::new(Samples::default()));
    let delay_ms = injected_delay_ms();
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let on_key = Rc::clone(&samples);
    keys.connect_key_pressed(move |_, _, _, _| {
        on_key.borrow_mut().pending.push(glib::monotonic_time());
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
        glib::Propagation::Proceed
    });
    harness.window.add_controller(keys);
    let Some(clock) = harness.window.frame_clock() else {
        eprintln!("latency: the window has no frame clock");
        return 1;
    };
    let on_paint = Rc::clone(&samples);
    clock.connect_after_paint(move |_| {
        let now = glib::monotonic_time();
        let mut samples = on_paint.borrow_mut();
        let finished: Vec<i64> = samples.pending.drain(..).map(|t0| now - t0).collect();
        samples.done.extend(finished);
    });

    let buffer = harness.view.buffer();
    let start = chapter_start_offset(&book.chapters, TYPING_CHAPTER) as i32;
    buffer.place_cursor(&buffer.iter_at_offset(start));
    harness.view.grab_focus();
    pump(500);

    let text = typed_text();
    let mut per_run: Vec<Vec<i64>> = Vec::new();
    for run_index in 0..RUNS {
        if run_index == JUMP_RUN {
            // Typing starts before the layout of the jump target is validated.
            let adjustment = harness.scroller.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
        }
        samples.borrow_mut().done.clear();
        let args = [
            "type",
            "--delay",
            XDOTOOL_DELAY_MS,
            "--clearmodifiers",
            "--",
            &text,
        ];
        let Ok(mut typist) = spawn_xdotool(&args) else {
            eprintln!("latency: cannot start xdotool");
            return 1;
        };
        let typed_ok = wait_pumping(&mut typist, RUN_TIMEOUT);
        // Keys still queued behind a slow handler are resolved by later frames;
        // wait until every key of the run has a sample.
        let drain_deadline = Instant::now() + RUN_TIMEOUT;
        while samples.borrow().done.len() < CHARS_PER_RUN && Instant::now() < drain_deadline {
            pump(50);
        }
        pump(200);
        if !typed_ok {
            eprintln!("latency: xdotool did not finish run {run_index}");
            return 1;
        }
        per_run.push(samples.borrow().done.clone());
    }

    let all: Vec<i64> = per_run.iter().flatten().copied().collect();
    let summary = summarise(&all);
    let counts: Vec<usize> = per_run.iter().map(Vec::len).collect();
    let complete = counts.iter().all(|&count| count == CHARS_PER_RUN);
    let passed = complete && latency_passes(summary.as_ref());
    let (p50, p95, max) = summary.map_or((0.0, 0.0, 0.0), |s| (s.p50_ms, s.p95_ms, s.max_ms));
    let nproc = std::thread::available_parallelism().map_or(0, |n| n.get());
    let metrics = [
        ("p50_ms", format!("{p50:.3}")),
        ("p95_ms", format!("{p95:.3}")),
        ("max_ms", format!("{max:.3}")),
        ("samples", all.len().to_string()),
        ("samples_per_run", format!("{counts:?}")),
        ("runs", RUNS.to_string()),
        ("jump_run", JUMP_RUN.to_string()),
        ("profile", json_string("release")),
        ("cpu", json_string(&cpu_model())),
        ("nproc", nproc.to_string()),
        ("injected_delay_ms", delay_ms.to_string()),
        (
            "gdk_debug",
            json_string(&std::env::var("GDK_DEBUG").unwrap_or_default()),
        ),
    ];
    let detail = if !complete {
        "a run lost key samples; automated, Xvfb, not Wayland"
    } else if passed {
        "p95 below 50 ms; automated, Xvfb, not Wayland evidence"
    } else {
        "p95 at or above 50 ms; automated, Xvfb, not Wayland evidence"
    };
    print_evidence(&evidence_line("A-LARGE-LATENCY", passed, &metrics, detail));
    i32::from(!passed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_chapter_sheets_spike::latency_stats::summarise;

    fn summary_with_p95(p95_us: i64) -> stesura_chapter_sheets_spike::latency_stats::Summary {
        summarise(&[p95_us; 20]).expect("non-empty")
    }

    #[test]
    fn p95_below_50_ms_passes_and_50_ms_or_more_fails() {
        assert!(latency_passes(Some(&summary_with_p95(49_999))));
        assert!(!latency_passes(Some(&summary_with_p95(50_000))));
        assert!(!latency_passes(Some(&summary_with_p95(60_000))));
    }

    #[test]
    fn no_samples_never_pass() {
        assert!(!latency_passes(None));
    }

    #[test]
    fn evidence_line_carries_schema_criterion_result_and_escapes_detail() {
        let line = evidence_line(
            "A-LARGE-LATENCY",
            false,
            &[("p95_ms", "60.0".to_owned())],
            "a \"quoted\" detail",
        );
        assert!(line.starts_with('{') && line.ends_with('}'));
        assert!(!line.contains('\n'));
        assert!(line.contains("\"schema\":\"stesura.m3.evidence/1\""));
        assert!(line.contains("\"experiment\":\"a\""));
        assert!(line.contains("\"criterion\":\"A-LARGE-LATENCY\""));
        assert!(line.contains("\"result\":\"fail\""));
        assert!(line.contains("\"kind\":\"automated\""));
        assert!(line.contains("\"p95_ms\":60.0"));
        assert!(line.contains("a \\\"quoted\\\" detail"));
    }

    #[test]
    fn evidence_detail_is_cut_to_200_characters() {
        let line = evidence_line("A-X", true, &[], &"è".repeat(300));
        assert!(line.contains(&"è".repeat(200)));
        assert!(!line.contains(&"è".repeat(201)));
    }

    #[test]
    fn typed_text_is_500_plain_characters() {
        let text = typed_text();
        assert_eq!(text.chars().count(), 500);
        assert!(text.chars().all(|c| c.is_ascii_lowercase() || c == ' '));
    }

    #[test]
    fn chapter_50_starts_after_49_chapters_and_their_separators() {
        let chapters = fixture::book(1).chapters;
        let expected: usize = chapters[..49]
            .iter()
            .map(|c| c.prose.chars().count() + 1)
            .sum();
        assert_eq!(chapter_start_offset(&chapters, 49), expected);
    }
}
