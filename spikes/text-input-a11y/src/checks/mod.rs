//! Automated checks of experiment (c): one evidence record per criterion, JSON Lines on stdout.
//!
//! Each mode returns `Record`s; `run` adds the environment block, prints them and maps the
//! outcome to an exit code (0 all pass, 1 a failed criterion, 69 no display).

pub(crate) mod a11y;
mod dead_key;
mod preedit;
mod surrounding;

use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use gtk::glib;
use gtk::prelude::*;

const EXIT_FAILED: u8 = 1;
const EXIT_UNAVAILABLE: u8 = 69;

/// A metric value; the schema only needs booleans and counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Metric {
    Bool(bool),
    Count(u32),
}

/// One criterion outcome before the environment is attached.
#[derive(Debug, Clone)]
pub struct Record {
    pub criterion: &'static str,
    pub pass: bool,
    pub metrics: Vec<(&'static str, Metric)>,
    pub detail: String,
}

impl Record {
    /// The metric called `name`, if recorded.
    #[cfg(test)]
    pub fn metric(&self, name: &str) -> Option<&Metric> {
        self.metrics
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, m)| m)
    }

    /// Serialises as one line of `stesura.m3.evidence/1`.
    fn to_json_line(&self, environment: &str) -> String {
        let metrics: Vec<String> = self
            .metrics
            .iter()
            .map(|(name, value)| match value {
                Metric::Bool(b) => format!("\"{name}\":{b}"),
                Metric::Count(n) => format!("\"{name}\":{n}"),
            })
            .collect();
        format!(
            "{{\"schema\":\"stesura.m3.evidence/1\",\"experiment\":\"c\",\"criterion\":\"{}\",\"result\":\"{}\",\"kind\":\"automated\",\"environment\":{},\"metrics\":{{{}}},\"detail\":{}}}",
            self.criterion,
            if self.pass { "pass" } else { "fail" },
            environment,
            metrics.join(","),
            json_string(&self.detail),
        )
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                out.push('\\');
                out.push_str(&format!("u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// The `environment` object: toolchain, GTK, backend, profile, commit and runner.
fn environment_json() -> String {
    let rustc = command_output("rustc", &["--version"]).unwrap_or_else(|| "unknown".into());
    let commit = std::env::var("GITHUB_SHA")
        .ok()
        .or_else(|| command_output("git", &["rev-parse", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    let runner = std::env::var("RUNNER_NAME").unwrap_or_else(|_| "local".into());
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    format!(
        "{{\"gtk\":{},\"rustc\":{},\"backend\":\"x11-xvfb\",\"profile\":\"{profile}\",\"commit\":{},\"runner\":{}}}",
        json_string(&format!(
            "{}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version()
        )),
        json_string(&rustc),
        json_string(&commit),
        json_string(&runner),
    )
}

/// Iterates the default main context until `done` holds or `timeout` elapses.
///
/// Returns whether `done` held. Bounded by a deadline because a frame clock without a
/// window manager can stall under Xvfb.
pub(crate) fn pump_until(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if done() {
            return true;
        }
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
    done()
}

/// Initialises GTK on an X11 display, the only backend the evidence records may claim.
///
/// ‹B›GDK_BACKEND=x11‹B› is forced because a session that also exports ‹B›WAYLAND_DISPLAY‹B› would
/// otherwise open the probe on the host compositor instead of Xvfb. ‹B›no-vsync‹B› keeps the frame
/// clock from stalling without a compositor (unless the caller chose ‹B›GDK_DEBUG‹B›).
///
/// # Errors
/// GTK cannot open a display, or the display it opened is not X11.
pub(crate) fn init_x11_display() -> Result<(), String> {
    if std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
    if std::env::var_os("GDK_DEBUG").is_none() {
        std::env::set_var("GDK_DEBUG", "no-vsync");
    }
    gtk::init().map_err(|error| format!("no display: {error}"))?;
    let display = gtk::gdk::Display::default().ok_or("no default display")?;
    let backend = display.type_().name();
    if backend != "GdkX11Display" {
        return Err(format!("display backend is {backend}, not X11"));
    }
    Ok(())
}

/// Runs the records for `mode`; `None` when the mode is unknown.
pub fn records_for(mode: &str) -> Option<Vec<Record>> {
    match mode {
        "preedit" => Some(preedit::run()),
        "surrounding" => Some(surrounding::run()),
        "dead-key" => Some(dead_key::run()),
        _ => None,
    }
}

/// Entry point of `--check <mode>`: initialises GTK, prints the records, returns the exit code.
pub fn run(mode: &str) -> ExitCode {
    if mode == "dead-key" {
        dead_key::select_simple_im_module();
    }
    if let Err(error) = init_x11_display() {
        eprintln!("--check {mode} is not tested here: {error}; run under xvfb-run");
        return ExitCode::from(EXIT_UNAVAILABLE);
    }
    let Some(records) = records_for(mode) else {
        return ExitCode::from(crate::EXIT_USAGE);
    };
    let environment = environment_json();
    for record in &records {
        println!("{}", record.to_json_line(&environment));
    }
    if records.iter().all(|r| r.pass) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(records: &[Record], criterion: &str) -> Record {
        let found: Vec<_> = records
            .iter()
            .filter(|r| r.criterion == criterion)
            .collect();
        assert_eq!(
            found.len(),
            1,
            "exactly one {criterion} record: {records:?}"
        );
        found[0].clone()
    }

    fn flag(record: &Record, name: &str) -> bool {
        record.metric(name) == Some(&Metric::Bool(true))
    }

    /// GTK needs one display-owning thread, so every scenario runs from this single test.
    #[test]
    fn check_scenarios() {
        dead_key::select_simple_im_module();
        init_x11_display().expect("an X11 display is required: run under xvfb-run");

        let preedit = only(&preedit::run(), "C-PREEDIT");
        for name in [
            "preedit_drawn_at_caret",
            "attributes_applied",
            "cancel_leaves_model",
            "committed_once",
        ] {
            assert!(flag(&preedit, name), "{name} in {preedit:?}");
        }
        assert!(preedit.pass);

        let surrounding = only(&surrounding::run(), "C-SURROUNDING");
        let samples = match surrounding.metric("samples") {
            Some(Metric::Count(n)) => *n,
            other => panic!("samples metric missing: {other:?}"),
        };
        assert!(samples >= 10, "samples {samples}");
        assert_eq!(
            surrounding.metric("surrounding_matches"),
            Some(&Metric::Count(samples))
        );
        assert!(flag(&surrounding, "delete_clamped"));
        assert!(flag(&surrounding, "outside_text_unchanged"));
        assert!(surrounding.pass);

        let dead_key = only(&dead_key::run(), "C-PREEDIT");
        assert!(flag(&dead_key, "dead_key_text_is_e_grave"), "{dead_key:?}");
        assert_eq!(dead_key.metric("commit_count"), Some(&Metric::Count(1)));
        assert!(dead_key.pass);

        let line = surrounding.to_json_line("{}");
        assert!(
            line.starts_with("{\"schema\":\"stesura.m3.evidence/1\""),
            "{line}"
        );
    }

    #[test]
    fn unknown_mode_has_no_records() {
        assert!(records_for("bogus").is_none());
    }

    #[test]
    fn json_strings_escape_quotes_and_controls() {
        let expected = format!("\"a\\\"b\\\\c{}u000a\"", '\\');
        assert_eq!(json_string("a\"b\\c\n"), expected);
    }
}
