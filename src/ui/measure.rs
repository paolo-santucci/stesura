//! `--measure-editor FIXTURE REPORT` (feature `fixture`): measures the
//! continuous editor on a long book and writes a plain-text report (FR-80,
//! NFR-01 to NFR-04).
//!
//! The harness works on a temporary copy of the fixture library, so the
//! fixture itself is only read: its content fingerprint is taken before and
//! after the run and the report records both. REPORT is created with
//! `create_new`, so an existing file is never overwritten.
//!
//! What is measured, with the real window of the application on that copy:
//!
//! * open time: `open_book` until the first frame painted after it;
//! * edit handler time: the buffer insertion call, which runs the edit bridge,
//!   the session and the registry synchronously;
//! * input-to-render: the same call until the end of the next frame the frame
//!   clock paints. It includes the wait for that frame, so it is quantised by
//!   the frame rate of the display (16.7 ms at 60 Hz);
//! * sheet snapshot time: one snapshot of the manuscript view, taken after
//!   `queue_draw` so that GTK redraws it instead of reusing its cached render
//!   node; that runs the drawing of desk and sheets and of the visible text
//!   (the text view keeps its own line layout cache, so this is the cost of a
//!   redraw, not of a first layout);
//! * the time to show each layout of the page views, where the build has them,
//!   until its first frame; the typing is then measured in it too;
//! * scrolling, resizing, zooming and reordering, in `measure_whole`;
//! * closing-flush time: the close request until the book is closed, after
//!   the typing, with the flush pump waiting for a clean session;
//! * resident memory (`VmRSS`) after open and at the end.
//!
//! Each of the first three is typed at the start, the middle and the end of the
//! book. Typing makes no disk operation and never calls `flush_and_wait`; that
//! counter is asserted by the core test `editing_session::tests::edit_path_cost`,
//! which can read the storage-call counter, and is not repeated here. Without a
//! display the report says "not measured" and gives the reason. The figures of
//! a development host are not the figures of the owner hardware.

use std::cell::Cell;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::features::FeatureRegistry;
use stesura_core::storage::Library;

use super::hosts::page_host::CONTINUOUS;
use super::measure_whole::{self, Operation};
use super::page_surface::PageSurface;
use super::smoke::scenario_window;

/// Characters typed at each place of the book.
const EDITS_PER_PLACE: usize = 60;
/// Snapshots of the sheets taken at each place.
const SNAPSHOTS_PER_PLACE: usize = 20;
/// The longest wait for one painted frame.
const FRAME_WAIT: Duration = Duration::from_secs(3);
/// The longest wait for the book to close.
const CLOSE_WAIT: Duration = Duration::from_secs(60);
/// Initial window size, in pixels: a common desktop window.
const WINDOW_SIZE: (i32, i32) = (1280, 800);

/// Where in the book the typing happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Start,
    Middle,
    End,
}

impl Place {
    const ALL: [Place; 3] = [Place::Start, Place::Middle, Place::End];

    /// The words the report uses for this place.
    fn name(self) -> &'static str {
        match self {
            Place::Start => "start of the book",
            Place::Middle => "middle of the book",
            Place::End => "end of the book",
        }
    }

    /// The buffer offset of this place in a buffer of `chars` characters.
    fn offset(self, chars: i32) -> i32 {
        match self {
            Place::Start => 0,
            Place::Middle => chars / 2,
            Place::End => chars,
        }
    }
}

/// The 50th and 95th percentile of a set of durations.
pub(super) struct Series {
    pub(super) p50: Duration,
    pub(super) p95: Duration,
    samples: usize,
}

impl Series {
    /// Sorts `samples` and takes the percentiles. An empty set gives zeros and
    /// `samples == 0`, which the report prints as it is.
    pub(super) fn of(mut samples: Vec<Duration>) -> Self {
        if samples.is_empty() {
            return Self {
                p50: Duration::ZERO,
                p95: Duration::ZERO,
                samples: 0,
            };
        }
        samples.sort();
        Self {
            p50: percentile(&samples, 50),
            p95: percentile(&samples, 95),
            samples: samples.len(),
        }
    }

    /// `label: p50 .. ms, p95 .. ms, samples N`.
    pub(super) fn line(&self, label: &str) -> String {
        format!(
            "{label}: p50 {} ms, p95 {} ms, samples {}",
            millis(self.p50),
            millis(self.p95),
            self.samples
        )
    }
}

/// The value at `per_cent` of an ascending, non-empty list: the sample at rank
/// `len * per_cent / 100`, capped at the last one. For five samples that is the
/// third at 50 and the fifth at 95.
pub(super) fn percentile(sorted: &[Duration], per_cent: usize) -> Duration {
    sorted[(sorted.len() * per_cent / 100).min(sorted.len() - 1)]
}

/// Milliseconds with three decimals.
fn millis(duration: Duration) -> String {
    format!("{:.3}", duration.as_secs_f64() * 1000.0)
}

/// Creates `path` and writes `text` to it.
///
/// # Errors
/// `AlreadyExists` when the path exists, as a file, a link or anything else;
/// nothing is written then. Any other I/O error of the write.
pub(super) fn write_report(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::File::options()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Every regular file below `root` as (path relative to `root`, path), in name
/// order, with the directories.
///
/// # Errors
/// `InvalidInput` for a symbolic link or a special file, which a library never
/// holds; any I/O error of the walk.
fn walk(root: &Path) -> io::Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    let mut directories = Vec::new();
    let mut files = Vec::new();
    // Each directory is read once; its subdirectories join the stack.
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in fs::read_dir(root.join(&relative))? {
            let entry = entry?;
            let child = relative.join(entry.file_name());
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(child.clone());
                directories.push(child);
            } else if kind.is_file() {
                files.push(child);
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{} is a link or a special file", child.display()),
                ));
            }
        }
    }
    directories.sort();
    files.sort();
    Ok((directories, files))
}

/// A content fingerprint of the tree below `root`: FNV-1a over every file path
/// and content in name order. It is not cryptographic; it tells whether a byte
/// changed.
///
/// # Errors
/// Those of [`walk`].
pub(super) fn fingerprint(root: &Path) -> io::Result<u64> {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(PRIME);
        }
    };
    let (_, files) = walk(root)?;
    for relative in files {
        let content = fs::read(root.join(&relative))?;
        feed(relative.to_string_lossy().as_bytes());
        feed(&[0]);
        feed(&(content.len() as u64).to_le_bytes());
        feed(&content);
    }
    Ok(hash)
}

/// Copies the tree `from` to the new directory `to`.
///
/// # Errors
/// `AlreadyExists` when `to` exists; `InvalidInput` for a link or a special
/// file in `from`; any I/O error of the copy.
pub(super) fn copy_library(from: &Path, to: &Path) -> io::Result<()> {
    let (directories, files) = walk(from)?;
    fs::create_dir(to)?;
    // Directories sort before the files they hold, so every parent exists.
    for directory in directories {
        fs::create_dir(to.join(directory))?;
    }
    for file in files {
        fs::copy(from.join(&file), to.join(file))?;
    }
    Ok(())
}

/// The measurements block of a run that could not measure.
pub(super) fn not_measured(reason: &str) -> String {
    format!("== Measurements ==\nnot measured: {reason}\n")
}

/// The figures of one layout of the book.
struct LayoutFigures {
    /// The id the page host knows it by.
    id: &'static str,
    /// From the choice to the first frame; `None` for the layout the book opens in.
    shown: Option<Duration>,
    places: Vec<PlaceFigures>,
    /// Scrolling, resizing and zooming.
    operations: Vec<Operation>,
}

/// The figures of typing at one place.
struct PlaceFigures {
    place: Place,
    attempted: usize,
    /// Edits that grew the buffer by one character.
    applied: usize,
    /// Edits after which no frame was painted within [`FRAME_WAIT`].
    missed_frames: usize,
    handler: Series,
    render: Series,
    snapshot: Series,
}

/// Everything one measured run produced.
struct Measured {
    chapters: usize,
    words: usize,
    open: Duration,
    open_painted: bool,
    layouts: Vec<LayoutFigures>,
    /// Reordering, after the layouts.
    structure: Vec<Operation>,
    closing: Duration,
    resident_open_kib: Option<u64>,
    resident_end_kib: Option<u64>,
}

/// The "Measurements" block of a measured run.
fn measured_block(measured: &Measured) -> String {
    let mut text = String::from("== Measurements ==\n");
    let _ = writeln!(
        text,
        "book: {} chapters, {} words",
        measured.chapters, measured.words
    );
    let _ = writeln!(
        text,
        "open time: {} ms{}",
        millis(measured.open),
        if measured.open_painted {
            ""
        } else {
            " (no frame was painted within the wait)"
        }
    );
    for layout in &measured.layouts {
        layout_block(&mut text, layout);
    }
    for operation in &measured.structure {
        let _ = writeln!(text, "{}", operation.line());
    }
    let _ = writeln!(text, "closing flush: {} ms", millis(measured.closing));
    for (label, value) in [
        ("after open", measured.resident_open_kib),
        ("at the end", measured.resident_end_kib),
    ] {
        match value {
            Some(kib) => {
                let _ = writeln!(text, "resident memory {label}: {kib} KiB");
            }
            None => {
                let _ = writeln!(text, "resident memory {label}: not measured (no /proc)");
            }
        }
    }
    text
}

/// Appends the lines of one layout to `text`.
fn layout_block(text: &mut String, layout: &LayoutFigures) {
    let _ = writeln!(text, "layout: {}", layout.id);
    if let Some(shown) = layout.shown {
        let _ = writeln!(text, "time to show it: {} ms", millis(shown));
    }
    for figures in &layout.places {
        let name = figures.place.name();
        let _ = writeln!(
            text,
            "{}",
            figures.render.line(&format!("input-to-render, {name}"))
        );
        let _ = writeln!(
            text,
            "{}",
            figures.handler.line(&format!("edit handler, {name}"))
        );
        let _ = writeln!(
            text,
            "{}",
            figures.snapshot.line(&format!("sheet snapshot, {name}"))
        );
        let _ = writeln!(
            text,
            "edits, {name}: {} attempted, {} applied, {} without a painted frame",
            figures.attempted, figures.applied, figures.missed_frames
        );
    }
    for operation in &layout.operations {
        let _ = writeln!(text, "{}", operation.line());
    }
}

/// The first value of `key` in a `/proc` style file: the text after the colon.
fn proc_value(path: &str, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let line = text.lines().find(|line| line.starts_with(key))?;
    Some(line.split_once(':')?.1.trim().to_owned())
}

/// Resident set size of this process in KiB.
fn resident_kib() -> Option<u64> {
    proc_value("/proc/self/status", "VmRSS")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// CPU model, logical cores and RAM, or "unknown" where the host does not say.
fn hardware_block() -> String {
    let cpu = proc_value("/proc/cpuinfo", "model name").unwrap_or_else(|| "unknown".to_owned());
    let cores = std::thread::available_parallelism()
        .map_or_else(|_| "unknown".to_owned(), |count| count.to_string());
    let ram = proc_value("/proc/meminfo", "MemTotal")
        .and_then(|value| value.split_whitespace().next()?.parse::<u64>().ok())
        .map_or_else(|| "unknown".to_owned(), |kib| format!("{} MiB", kib / 1024));
    format!("== Hardware ==\nCPU model: {cpu}\nCPU logical cores: {cores}\nRAM: {ram}\n")
}

/// Toolchain, profile and flags as far as the binary and the host know them.
fn build_block() -> String {
    let toolchain = match Command::new("rustc").arg("--version").output() {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }
        Ok(_) | Err(_) => "not recorded (rustc is not on the PATH)".to_owned(),
    };
    let profile = if cfg!(debug_assertions) {
        "debug assertions on (a development profile, not release)"
    } else {
        "debug assertions off (a release profile)"
    };
    let flags = option_env!("RUSTFLAGS").unwrap_or("none in the build environment");
    format!(
        "== Build ==\nrustc at run time: {toolchain}\nprofile: {profile}\nflags: RUSTFLAGS={flags}; features={}\ntarget: {} {}\n",
        FeatureRegistry::compiled()
            .descriptors()
            .iter()
            .map(|feature| feature.id)
            .collect::<Vec<_>>()
            .join(","),
        std::env::consts::ARCH,
        std::env::consts::OS
    )
}

/// The fixture block: the fingerprints before and after the run.
fn fixture_block(path: &Path, before: u64, after: Option<u64>) -> String {
    let after = after.map_or_else(|| "not taken".to_owned(), |hash| format!("{hash:016x}"));
    format!(
        "== Fixture ==\npath: {}\ncontent hash before (FNV-1a 64): {before:016x}\ncontent hash after: {after}\nunchanged: {}\n",
        path.display(),
        after == format!("{before:016x}")
    )
}

/// Why a run stopped before it measured.
enum Stop {
    /// GTK could not start for want of a display; not a failure of the run.
    NoDisplay(String),
    /// Anything else: the fixture or the editor did not behave.
    Failed(String),
}

/// Runs the main loop until the frame clock of `widget` has painted once after
/// this call, or [`FRAME_WAIT`] passes. True when a frame was painted.
pub(super) struct PaintWatch {
    clock: gtk::gdk::FrameClock,
    handler: Option<glib::SignalHandlerId>,
    painted: Rc<Cell<bool>>,
}

impl PaintWatch {
    /// Starts watching; the widget must be realised.
    pub(super) fn start(widget: &impl IsA<gtk::Widget>) -> Option<Self> {
        let clock = widget.frame_clock()?;
        let painted = Rc::new(Cell::new(false));
        let seen = painted.clone();
        let handler = clock.connect_after_paint(move |_| seen.set(true));
        Some(Self {
            clock,
            handler: Some(handler),
            painted,
        })
    }

    /// Iterates the main loop until a frame was painted or the wait ran out.
    pub(super) fn finish(mut self) -> bool {
        let expired = Rc::new(Cell::new(false));
        let flag = expired.clone();
        glib::timeout_add_local_once(FRAME_WAIT, move || flag.set(true));
        let context = glib::MainContext::default();
        while !self.painted.get() && !expired.get() {
            context.iteration(true);
        }
        if let Some(handler) = self.handler.take() {
            self.clock.disconnect(handler);
        }
        self.painted.get()
    }
}

/// Lets pending work run and two frames paint, so the next sample starts idle.
pub(super) fn settle(widget: &impl IsA<gtk::Widget>) {
    let context = glib::MainContext::default();
    for _ in 0..2 {
        while context.iteration(false) {}
        if let Some(watch) = PaintWatch::start(widget) {
            // A window at rest paints no frame, and the wait would run out.
            widget.queue_draw();
            watch.finish();
        }
    }
}

/// One snapshot of `view`: the time it took, or `None` when the view has no
/// parent or the snapshot holds no render node.
///
/// `queue_draw` marks the view as needing a draw, which makes
/// `snapshot_child` call the view's drawing code; without it GTK would append
/// the render node of the last frame and the time would be that of a copy.
fn snapshot_time(view: &gtk::Widget) -> Option<Duration> {
    let parent = view.parent()?;
    let snapshot = gtk::Snapshot::new();
    view.queue_draw();
    let started = Instant::now();
    parent.snapshot_child(view, &snapshot);
    let elapsed = started.elapsed();
    snapshot.to_node().map(|_| elapsed)
}

/// Types `EDITS_PER_PLACE` characters at `place` and takes the snapshots.
fn type_at(surface: &dyn PageSurface, buffer: &gtk::TextBuffer, place: Place) -> PlaceFigures {
    let view = &surface.text();
    buffer.place_cursor(&buffer.iter_at_offset(place.offset(buffer.char_count())));
    surface.reveal_caret();
    settle(view);

    let mut handler = Vec::with_capacity(EDITS_PER_PLACE);
    let mut render = Vec::with_capacity(EDITS_PER_PLACE);
    let mut applied = 0;
    let mut missed_frames = 0;
    for _ in 0..EDITS_PER_PLACE {
        let before = buffer.char_count();
        let watch = PaintWatch::start(view);
        let started = Instant::now();
        buffer.insert_interactive_at_cursor("x", true);
        handler.push(started.elapsed());
        let painted = watch.is_some_and(PaintWatch::finish);
        if painted {
            render.push(started.elapsed());
        } else {
            missed_frames += 1;
        }
        if buffer.char_count() == before + 1 {
            applied += 1;
        }
    }

    settle(view);
    let snapshot = (0..SNAPSHOTS_PER_PLACE)
        .filter_map(|_| snapshot_time(view))
        .collect();
    PlaceFigures {
        place,
        attempted: EDITS_PER_PLACE,
        applied,
        missed_frames,
        handler: Series::of(handler),
        render: Series::of(render),
        snapshot: Series::of(snapshot),
    }
}

/// Turns on the modules of the copy, whose layouts are measured too. The fixture
/// module has none.
fn enable_layouts(library: &Library) -> stesura_core::Result<()> {
    let registry = FeatureRegistry::compiled();
    let mut state = library.library_state()?;
    for feature in registry.descriptors() {
        if feature.id != "fixture" {
            state.features_mut().set(&registry, feature.id, true)?;
        }
    }
    library.save_library_state(&mut state)
}

/// Opens the first book of the copy, types at three places and closes it.
fn measure(copy: &Path) -> Result<Measured, Stop> {
    adw::init().map_err(|error| Stop::NoDisplay(error.to_string()))?;
    if gtk::gdk::Display::default().is_none() {
        return Err(Stop::NoDisplay("no default display".to_owned()));
    }
    let library = Library::open(copy).map_err(|error| Stop::Failed(error.to_string()))?;
    let listing = library
        .list()
        .map_err(|error| Stop::Failed(error.to_string()))?;
    let Some(book) = listing.books.first() else {
        return Err(Stop::Failed("the fixture library holds no book".to_owned()));
    };
    let (id, chapters) = (book.manifest.book.id, book.manifest.chapters.len());

    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.Measure")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .map_err(|error| Stop::Failed(error.to_string()))?;
    enable_layouts(&library).map_err(|error| Stop::Failed(error.to_string()))?;
    let (window, state) = scenario_window(&app, library);
    window.set_default_size(WINDOW_SIZE.0, WINDOW_SIZE.1);
    window.present();
    let context = glib::MainContext::default();
    let shown = Instant::now();
    while !window.is_mapped() && shown.elapsed() < FRAME_WAIT {
        context.iteration(true);
    }
    settle(&window);

    let watch = PaintWatch::start(&window);
    let started = Instant::now();
    state.open_book(id);
    let open_painted = watch.is_some_and(PaintWatch::finish);
    let open = started.elapsed();
    let Some(editor) = state.current.borrow().clone() else {
        return Err(Stop::Failed("the book did not open".to_owned()));
    };
    settle(&window);
    let resident_open_kib = resident_kib();
    let buffer = editor.view().buffer();
    let words = buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), true)
        .split_whitespace()
        .count();

    let page = editor.page();
    let mut layouts = Vec::new();
    // The layout the book opens in, and then those of the modules.
    for id in std::iter::once(CONTINUOUS).chain(page.hosts.pages.ids()) {
        let shown = (id != page.hosts.pages.shown()).then(|| {
            let watch = PaintWatch::start(&window);
            let started = Instant::now();
            page.hosts.pages.show(id);
            let _ = watch.is_some_and(PaintWatch::finish);
            started.elapsed()
        });
        let surface = page.area.surface();
        let places = Place::ALL
            .iter()
            .map(|place| type_at(surface.as_ref(), &buffer, *place))
            .collect();
        let operations = measure_whole::of_layout(&window, surface.as_ref());
        layouts.push(LayoutFigures {
            id,
            shown,
            places,
            operations,
        });
    }
    page.hosts.pages.show(CONTINUOUS);
    settle(&window);
    let structure = measure_whole::of_structure(&window, &state);
    let resident_end_kib = resident_kib();

    drop(buffer);
    drop(editor);
    let started = Instant::now();
    state.return_to_library();
    while state.current.borrow().is_some() {
        if started.elapsed() > CLOSE_WAIT {
            return Err(Stop::Failed("the book did not close in time".to_owned()));
        }
        context.iteration(true);
    }
    let closing = started.elapsed();
    window.close();
    Ok(Measured {
        chapters,
        words,
        open,
        open_painted,
        layouts,
        structure,
        closing,
        resident_open_kib,
        resident_end_kib,
    })
}

/// Measures `fixture` and writes `report`.
///
/// Exit status: success when the report was written, also when it says "not
/// measured" for want of a display; failure for a refused REPORT, an unreadable
/// fixture, a fixture that changed, or a book that did not behave.
pub(super) fn run(fixture: &Path, report: &Path) -> ExitCode {
    if fs::symlink_metadata(report).is_ok() {
        eprintln!("{}: the report already exists", report.display());
        return ExitCode::FAILURE;
    }
    let before = match fingerprint(fixture) {
        Ok(hash) => hash,
        Err(error) => {
            eprintln!("{}: {error}", fixture.display());
            return ExitCode::FAILURE;
        }
    };
    let staging = match tempfile::tempdir() {
        Ok(directory) => directory,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let copy = staging.path().join("library");
    if let Err(error) = copy_library(fixture, &copy) {
        eprintln!("{}: {error}", fixture.display());
        return ExitCode::FAILURE;
    }

    let outcome = measure(&copy);
    let after = fingerprint(fixture).ok();
    let (block, status) = match outcome {
        Ok(measured) => (measured_block(&measured), ExitCode::SUCCESS),
        Err(Stop::NoDisplay(reason)) => (not_measured(&reason), ExitCode::SUCCESS),
        Err(Stop::Failed(reason)) => (not_measured(&reason), ExitCode::FAILURE),
    };
    let unchanged = after == Some(before);
    let text = format!(
        "Stesura editor measurements\n{}{}{}{block}",
        hardware_block(),
        build_block(),
        fixture_block(fixture, before, after)
    );
    if let Err(error) = write_report(report, &text) {
        eprintln!("{}: {error}", report.display());
        return ExitCode::FAILURE;
    }
    if unchanged {
        status
    } else {
        eprintln!("the fixture changed during the run");
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn millis(values: &[u64]) -> Vec<Duration> {
        values.iter().copied().map(Duration::from_millis).collect()
    }

    #[test]
    fn percentiles_of_one_two_three_four_hundred_are_three_and_hundred() {
        let sorted = millis(&[1, 2, 3, 4, 100]);
        assert_eq!(
            (percentile(&sorted, 50), percentile(&sorted, 95)),
            (Duration::from_millis(3), Duration::from_millis(100))
        );
    }

    #[test]
    fn percentiles_ignore_the_order_of_the_samples() {
        let series = Series::of(millis(&[100, 3, 1, 4, 2]));
        assert_eq!(
            (series.p50, series.p95),
            (Duration::from_millis(3), Duration::from_millis(100))
        );
    }

    #[test]
    fn a_report_is_not_written_over_an_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("report.txt");
        fs::write(&path, "first").unwrap();

        let error = write_report(&path, "second").unwrap_err();

        assert_eq!(
            (error.kind(), fs::read_to_string(&path).unwrap()),
            (std::io::ErrorKind::AlreadyExists, "first".to_owned())
        );
    }

    #[test]
    fn a_new_report_is_written_whole() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("report.txt");
        write_report(&path, "text\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "text\n");
    }

    fn sample_library(root: &Path) {
        fs::create_dir_all(root.join("books/a/manuscript")).unwrap();
        fs::write(root.join("books/a/book.toml"), "title = \"A\"\n").unwrap();
        fs::write(root.join("books/a/manuscript/c.md"), "È🌱 text\n").unwrap();
    }

    #[test]
    fn the_fingerprint_follows_content_and_names() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("lib");
        sample_library(&root);
        let before = fingerprint(&root).unwrap();
        assert_eq!(fingerprint(&root).unwrap(), before, "stable between reads");

        fs::write(root.join("books/a/manuscript/c.md"), "È🌱 texT\n").unwrap();
        assert_ne!(fingerprint(&root).unwrap(), before, "a changed byte");
    }

    #[test]
    fn a_copy_has_the_fingerprint_of_the_original_and_leaves_it_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("lib");
        let copy = directory.path().join("copy");
        sample_library(&original);
        let before = fingerprint(&original).unwrap();

        copy_library(&original, &copy).unwrap();
        fs::write(copy.join("books/a/manuscript/c.md"), "changed").unwrap();

        assert_eq!(fingerprint(&original).unwrap(), before);
    }

    #[test]
    fn a_copy_equals_the_original_before_it_is_changed() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("lib");
        let copy = directory.path().join("copy");
        sample_library(&original);

        copy_library(&original, &copy).unwrap();

        assert_eq!(fingerprint(&copy).unwrap(), fingerprint(&original).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_in_the_fixture_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("lib");
        sample_library(&original);
        std::os::unix::fs::symlink("/etc/hostname", original.join("link")).unwrap();

        let error = copy_library(&original, &directory.path().join("copy")).unwrap_err();

        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }

    #[test]
    fn a_series_prints_milliseconds_with_three_decimals() {
        let series = Series::of(millis(&[1, 2, 3, 4, 100]));
        assert_eq!(
            series.line("input-to-render"),
            "input-to-render: p50 3.000 ms, p95 100.000 ms, samples 5"
        );
    }

    #[test]
    fn a_missing_display_is_reported_as_not_measured_with_the_reason() {
        let text = not_measured("cannot open display");
        assert!(text.contains("not measured: cannot open display"), "{text}");
    }

    #[test]
    fn the_report_names_every_figure_the_task_requires() {
        let measured = Measured {
            chapters: 100,
            words: 150_000,
            open: Duration::from_millis(900),
            open_painted: true,
            layouts: vec![LayoutFigures {
                id: "single-page",
                shown: Some(Duration::from_millis(70)),
                places: Place::ALL
                    .iter()
                    .map(|place| PlaceFigures {
                        place: *place,
                        attempted: 3,
                        applied: 3,
                        missed_frames: 0,
                        handler: Series::of(millis(&[1, 2, 3])),
                        render: Series::of(millis(&[10, 20, 30])),
                        snapshot: Series::of(millis(&[4, 5, 6])),
                    })
                    .collect(),
                operations: Vec::new(),
            }],
            structure: Vec::new(),
            closing: Duration::from_millis(40),
            resident_open_kib: Some(1_000),
            resident_end_kib: Some(2_000),
        };

        let text = measured_block(&measured);

        for needle in [
            "open time: 900.000 ms",
            "layout: single-page\ntime to show it: 70.000 ms",
            "input-to-render, start of the book: p50 20.000 ms",
            "edit handler, middle of the book: p50 2.000 ms",
            "sheet snapshot, end of the book: p50 5.000 ms",
            "closing flush: 40.000 ms",
            "resident memory after open: 1000 KiB",
            "resident memory at the end: 2000 KiB",
        ] {
            assert!(text.contains(needle), "{needle} missing from\n{text}");
        }
    }
}
