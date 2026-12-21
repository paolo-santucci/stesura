//! Checks of experiment (a). One file per check so that the tasks that fill
//! them in (TASK-11, 12, 13) do not touch each other's code. This module also
//! holds the harness they share: a window with the view, the title overlays,
//! a way to let GTK run for a while, and the pixel-level alignment sampling
//! and the EvidenceRecord output of the alignment checks (TASK-12).

pub mod a11y;
pub mod boundary;
pub mod empty_trailing;
pub mod ime;
pub mod large;
pub mod latency;
pub mod resize;
pub mod scroll;
pub mod titles;
pub mod zoom;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};
use stesura_chapter_sheets_spike::fixture::ChapterText;
use stesura_chapter_sheets_spike::fixture::{self, FixtureBook};
use stesura_chapter_sheets_spike::pixel_oracle::{self, Rgba};
use stesura_chapter_sheets_spike::sheet_geometry::SheetRect;

use crate::titles::TitleOverlays;
use crate::view::ChapterSheetView;

/// Largest sheet-edge error, in pixels, that still passes (spec FR-02 to FR-06).
pub const MAX_MISALIGNMENT_PX: f64 = 1.0;
/// Seed of the fixture book every alignment check uses.
pub const FIXTURE_SEED: u64 = 1;
/// Page colours of the Paper profile (bible §4.1), as rendered bytes.
const SHEET_RGB: [u8; 3] = [0xfb, 0xfa, 0xf7];
const DESK_RGB: [u8; 3] = [0x2a, 0x29, 0x28];
const INK_RGB: [u8; 3] = [0x1c, 0x1c, 0x1c];
/// Lowest channel value of a pixel that belongs to a sheet. The shadow of a
/// sheet (black, at most 45 % alpha) also falls on the bottom rows of the sheet
/// above it, which then are no longer exactly `SHEET_RGB`; they stay far
/// brighter than the desk (0x2a) and than any shadow cast on the desk. A pixel
/// brighter than the sheet (the white of an unpainted window) is not a sheet.
const SHEET_FAMILY_MIN: u8 = 0x80;
/// A sheet edge closer than this to the viewport border is clipped, not measured.
const CLIP_MARGIN_PX: f64 = 0.5;
/// Validation counts as idle once the scroll position and the scrollable
/// height have stayed the same for this many consecutive frames. The frame
/// clock itself never goes quiet: the title overlays reposition on every tick.
pub const STABLE_FRAMES: usize = 12;
/// Resident memory above which a run is stopped instead of continued (KiB).
const MEMORY_LIMIT_KIB: u64 = 2 * 1024 * 1024;
/// Hard stop of an ordinary sampling run, in milliseconds.
pub const DEADLINE_MS: u64 = 4000;

/// A presented window with the sheet view inside a scroller.
pub struct Harness {
    pub window: gtk::Window,
    pub scroller: gtk::ScrolledWindow,
    pub view: ChapterSheetView,
    pub titles: TitleOverlays,
}

impl Harness {
    /// Destroys the window so that a run of several scenarios does not pile windows up.
    pub fn close(self) {
        self.window.destroy();
    }
}

/// Opens a window of `width` x `height` showing `chapters` with their titles.
///
/// # Errors
/// The core error when the chapters are not a valid manuscript.
pub fn open(
    chapters: Vec<ChapterText>,
    titles: &[String],
    width: i32,
    height: i32,
) -> Result<Harness, stesura_core::Error> {
    let view = ChapterSheetView::new();
    view.load(chapters)?;
    let titles = TitleOverlays::attach(&view, titles);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(&view));
    let window = gtk::Window::new();
    window.set_title(Some(latency::WINDOW_TITLE));
    window.set_default_size(width, height);
    window.set_child(Some(&scroller));
    window.present();
    Ok(Harness {
        window,
        scroller,
        view,
        titles,
    })
}

/// Lets the main loop run for `millis`, so that layout, frames and timeouts happen.
pub fn pump(millis: u64) {
    let context = glib::MainContext::default();
    let end = Instant::now() + Duration::from_millis(millis);
    // The inner loop is bounded by the deadline: with a frame clock that is
    // always ready (GDK_DEBUG=no-vsync) `iteration` never reports idle.
    while Instant::now() < end {
        while Instant::now() < end && context.iteration(false) {}
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// `open` with the renderer forced to cairo, so that pixels are reproducible
/// across hosts. The renderer actually in use is recorded in every record.
///
/// # Errors
/// As [`open`].
pub fn open_cairo(
    chapters: Vec<ChapterText>,
    titles: &[String],
    width: i32,
    height: i32,
) -> Result<Harness, stesura_core::Error> {
    // GSK reads the variable when the surface gets its renderer, which
    // happens in `present`, after this line.
    std::env::set_var("GSK_RENDERER", "cairo");
    open(chapters, titles, width, height)
}

/// The 100-chapter fixture book in a cairo-rendered window, laid out.
///
/// The title overlays reposition on every frame tick, which keeps the frame
/// clock painting without pause and starves GtkTextView's idle line
/// validation. Checks that are not about titles therefore open the book
/// without overlays (`with_titles` false); the sheet geometry reserves the
/// same head space either way.
///
/// # Errors
/// A message when the fixture is not a valid manuscript.
pub fn open_fixture(
    width: i32,
    height: i32,
    with_titles: bool,
) -> Result<(Harness, FixtureBook), String> {
    open_book(fixture::book(FIXTURE_SEED), width, height, with_titles)
}

/// As [`open_fixture`] for any book of the same shape (the tests of the
/// checks use a compact one, so that a whole run takes seconds).
///
/// # Errors
/// A message when the book is not a valid manuscript.
pub fn open_book(
    book: FixtureBook,
    width: i32,
    height: i32,
    with_titles: bool,
) -> Result<(Harness, FixtureBook), String> {
    let titles: &[String] = if with_titles { &book.titles } else { &[] };
    let harness = open_cairo(book.chapters.clone(), titles, width, height)
        .map_err(|error| format!("fixture rejected: {error}"))?;
    pump(800);
    Ok((harness, book))
}

/// Whether the buffer equals `Manuscript::project().text`, and how many
/// characters the buffer holds beyond that text (title characters, FR-08).
pub fn buffer_state(harness: &Harness, chapters: &[ChapterText]) -> (bool, u32) {
    let projection = stesura_chapter_sheets_spike::fixture::manuscript(chapters)
        .expect("fixture chapters were accepted by the view")
        .project();
    let buffer_chars = harness.view.buffer().char_count().max(0) as usize;
    let extra = buffer_chars.saturating_sub(projection.text.chars().count());
    (harness.view.text() == projection.text, extra as u32)
}

/// Name of the GSK renderer the window really uses.
pub fn renderer_name(harness: &Harness) -> String {
    harness
        .window
        .native()
        .and_then(|native| native.renderer())
        .map_or_else(|| "none".to_owned(), |r| r.type_().name().to_owned())
}

// ---------------------------------------------------------------------------
// Sampling: render the window, read the sheets back with the pixel oracle and
// compare them with the geometry computed from the text extents.
// ---------------------------------------------------------------------------

/// One measured sheet edge in one frame, window coordinates.
#[derive(Clone, Copy, Debug)]
pub struct EdgePair {
    pub chapter: usize,
    pub top: bool,
    /// Row found by `pixel_oracle`.
    pub observed: f64,
    /// Row implied by the text extents and `sheet_geometry`.
    pub expected: f64,
}

/// Everything measured in one frame.
#[derive(Clone, Debug, Default)]
pub struct FrameSample {
    pub edges: Vec<EdgePair>,
    /// Unclipped sheet edges that fall on a row holding ink.
    pub edges_in_ink_rows: u32,
    /// The frame could not be measured; this fails the check, it is not skipped.
    pub error: Option<String>,
}

impl FrameSample {
    pub fn failed(error: String) -> Self {
        Self {
            error: Some(error),
            ..Self::default()
        }
    }

    /// Largest `|observed - expected|` over the edges of this frame.
    pub fn misalignment_px(&self) -> f64 {
        self.edges
            .iter()
            .map(|edge| (edge.observed - edge.expected).abs())
            .fold(0.0, f64::max)
    }
}

/// A description of the problem when the process holds too much memory to go
/// on safely; None when it is fine to continue. (A cap on the number of laid
/// out sheets was dropped: until GtkTextView has validated the lines of the
/// chapters ahead it estimates them as one line each, so a far-off viewport
/// legitimately holds dozens of small sheets. The view paints only sheets that
/// touch the viewport, so the count is not what costs memory.)
pub fn memory_exceeded() -> Option<String> {
    if let Some(kib) = resident_kib().filter(|kib| *kib > MEMORY_LIMIT_KIB) {
        return Some(format!(
            "process memory is {} MiB, above the limit",
            kib / 1024
        ));
    }
    None
}

/// Resident set of this process in KiB, where /proc reports it.
fn resident_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// RGBA bytes, stride, width and height of the scroller as the renderer draws it.
fn render(harness: &Harness) -> Result<(Vec<u8>, usize, usize, usize), String> {
    let (width, height) = (harness.scroller.width(), harness.scroller.height());
    if width <= 0 || height <= 0 {
        return Err("the scroller has no size".to_owned());
    }
    let paintable = gtk::WidgetPaintable::new(Some(&harness.scroller));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
    let node = snapshot.to_node().ok_or("the snapshot is empty")?;
    let renderer = harness
        .window
        .native()
        .and_then(|native| native.renderer())
        .ok_or("the window has no renderer")?;
    let viewport = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(&node, Some(&viewport));
    let mut downloader = gdk::TextureDownloader::new(&texture);
    downloader.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (bytes, stride) = downloader.download_bytes();
    Ok((bytes.to_vec(), stride, width as usize, height as usize))
}

/// Measures the sheets of the current frame.
///
/// Observed rows come only from pixels. Expected rows come from the line
/// extents of the text view, so the drawing code (including the draw-offset
/// test hook) is not consulted: a hook that moves the drawing shows up as
/// misalignment.
pub fn sample(harness: &Harness) -> FrameSample {
    if let Some(error) = memory_exceeded() {
        return FrameSample::failed(error);
    }
    let (mut pixels, stride, width, height) = match render(harness) {
        Ok(image) => image,
        Err(error) => return FrameSample::failed(error),
    };
    // Read the sheet through the neighbour's shadow: shadowed sheet pixels
    // count as sheet. Only colours are classified; no geometry is consulted.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let shadowed_sheet = pixel[..3]
            .iter()
            .zip(SHEET_RGB)
            .all(|(channel, sheet)| (SHEET_FAMILY_MIN..=sheet).contains(channel));
        if shadowed_sheet {
            pixel[..3].copy_from_slice(&SHEET_RGB);
        }
    }
    let image = Rgba {
        data: &pixels,
        width,
        height,
        stride,
    };
    let observed = match pixel_oracle::observe(&image, SHEET_RGB, DESK_RGB, INK_RGB) {
        Ok(observed) => observed,
        Err(error) => return FrameSample::failed(format!("pixel oracle: {error:?}")),
    };
    let viewport_bottom = height as f64;
    let expected_all: Vec<(usize, SheetRect)> = harness
        .view
        .visible_chapters()
        .filter_map(|index| harness.view.sheet_rect_of(index).map(|rect| (index, rect)))
        .filter(|(_, rect)| rect.bottom > 1.0 && rect.top < viewport_bottom - 1.0)
        .collect();
    let expected = expected_all;
    if expected.len() != observed.len() {
        return FrameSample::failed(format!(
            "oracle saw {} sheet(s), the geometry expects {}",
            observed.len(),
            expected.len()
        ));
    }

    let mut sample = FrameSample::default();
    for ((chapter, rect), seen) in expected.iter().zip(&observed) {
        let top_clipped = rect.top < CLIP_MARGIN_PX;
        let bottom_clipped = rect.bottom > viewport_bottom - CLIP_MARGIN_PX;
        if !top_clipped {
            sample.edges.push(EdgePair {
                chapter: *chapter,
                top: true,
                observed: seen.sheet_top as f64,
                expected: rect.top,
            });
        }
        if !bottom_clipped {
            sample.edges.push(EdgePair {
                chapter: *chapter,
                top: false,
                observed: seen.sheet_bottom as f64,
                expected: rect.bottom,
            });
        }
        let has_ink = seen.first_ink < seen.last_ink;
        let ink_rows = seen.first_ink..seen.last_ink;
        if has_ink && !top_clipped && ink_rows.contains(&seen.sheet_top) {
            sample.edges_in_ink_rows += 1;
        }
        if has_ink && !bottom_clipped && ink_rows.contains(&(seen.sheet_bottom - 1)) {
            sample.edges_in_ink_rows += 1;
        }
    }
    sample
}

/// Samples every frame the window paints, until the scroll position and the
/// scrollable height stay put for `STABLE_FRAMES` frames (validation is idle)
/// or `deadline_ms` run out. `after_each` gets the index and the content of each
/// sample right after it is taken. At least one sample is returned.
pub fn sample_frames(
    harness: &Harness,
    deadline_ms: u64,
    mut after_each: impl FnMut(usize, &FrameSample),
) -> Vec<FrameSample> {
    let frames = Rc::new(Cell::new(0u32));
    let clock = harness.window.frame_clock();
    let handler = clock.as_ref().map(|clock| {
        let frames = Rc::clone(&frames);
        clock.connect_after_paint(move |_| frames.set(frames.get() + 1))
    });
    let context = glib::MainContext::default();
    let adjustment = harness.scroller.vadjustment();
    let start = Instant::now();
    let mut seen = 0;
    let mut stable = 0;
    let mut last_layout = (f64::NAN, f64::NAN);
    let mut samples = Vec::new();
    while start.elapsed() < Duration::from_millis(deadline_ms) && stable < STABLE_FRAMES {
        context.iteration(false);
        if frames.get() == seen {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        seen = frames.get();
        samples.push(sample(harness));
        after_each(samples.len() - 1, &samples[samples.len() - 1]);
        let layout = (adjustment.value(), adjustment.upper());
        stable = if layout == last_layout { stable + 1 } else { 0 };
        last_layout = layout;
    }
    if let (Some(clock), Some(handler)) = (clock, handler) {
        clock.disconnect(handler);
    }
    if samples.is_empty() {
        samples.push(sample(harness));
    }
    samples
}

/// Numbers of a run of frames.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub frames: u32,
    pub max_misalignment_px: f64,
    /// Largest difference between how far an edge moved on screen and how far
    /// its text moved, between two consecutive frames.
    pub max_edge_jump_px: f64,
    pub chapters_checked: u32,
    pub edges_in_ink_rows: u32,
    pub errors: Vec<String>,
}

/// Reduces consecutive frames to a `Summary`.
pub fn summarize(samples: &[FrameSample]) -> Summary {
    let mut summary = Summary {
        frames: samples.len() as u32,
        ..Summary::default()
    };
    let mut chapters = std::collections::BTreeSet::new();
    // Last observation of every edge, so that frames in which it was off screen
    // do not break the comparison: both screen and text positions are absolute.
    let mut previous: HashMap<(usize, bool), EdgePair> = HashMap::new();
    for frame in samples {
        if let Some(error) = &frame.error {
            summary.errors.push(error.clone());
        }
        summary.max_misalignment_px = summary.max_misalignment_px.max(frame.misalignment_px());
        summary.edges_in_ink_rows += frame.edges_in_ink_rows;
        for edge in &frame.edges {
            chapters.insert(edge.chapter);
            if let Some(before) = previous.get(&(edge.chapter, edge.top)) {
                let screen_move = edge.observed - before.observed;
                let text_move = edge.expected - before.expected;
                summary.max_edge_jump_px = summary
                    .max_edge_jump_px
                    .max((screen_move - text_move).abs());
            }
            previous.insert((edge.chapter, edge.top), *edge);
        }
    }
    summary.chapters_checked = chapters.len() as u32;
    summary
}

impl Summary {
    /// True when something was measured and every limit holds.
    pub fn passes(&self) -> bool {
        self.errors.is_empty()
            && self.frames > 0
            && self.chapters_checked > 0
            && self.max_misalignment_px <= MAX_MISALIGNMENT_PX
            && self.max_edge_jump_px <= MAX_MISALIGNMENT_PX
            && self.edges_in_ink_rows == 0
    }

    /// The metrics every alignment record carries.
    pub fn metrics(&self) -> Vec<(&'static str, Metric)> {
        vec![
            (
                "max_misalignment_px",
                Metric::Float(self.max_misalignment_px),
            ),
            ("frames", Metric::Int(u64::from(self.frames))),
            ("max_edge_jump_px", Metric::Float(self.max_edge_jump_px)),
            (
                "chapters_checked",
                Metric::Int(u64::from(self.chapters_checked)),
            ),
            (
                "edges_in_ink_rows",
                Metric::Int(u64::from(self.edges_in_ink_rows)),
            ),
        ]
    }

    /// First error of the run, or a one-line account of the numbers.
    pub fn detail(&self) -> String {
        match self.errors.first() {
            Some(error) => error.clone(),
            None => format!(
                "{} frame(s), {} chapter(s); misalignment {:.2} px, edge jump {:.2} px",
                self.frames, self.chapters_checked, self.max_misalignment_px, self.max_edge_jump_px
            ),
        }
    }
}

/// RGB of one pixel of the window as rendered, or None when it is outside it.
pub fn pixel_at(harness: &Harness, x: usize, y: usize) -> Option<[u8; 3]> {
    let (pixels, stride, width, height) = render(harness).ok()?;
    if x >= width || y >= height {
        return None;
    }
    let at = y * stride + x * 4;
    Some([pixels[at], pixels[at + 1], pixels[at + 2]])
}

/// True when two RGB values differ by at most 3 per channel (rendering rounding).
pub fn same_colour(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= 3)
}

/// The record of an alignment scenario: the frame numbers, the buffer and
/// title invariants (FR-08), and the scenario's own metrics and verdict.
pub fn alignment_record(
    criterion: &'static str,
    harness: &Harness,
    chapters: &[ChapterText],
    summary: &Summary,
    own: Vec<(&'static str, Metric)>,
    own_pass: bool,
) -> EvidenceRecord {
    let (equals, title_chars) = buffer_state(harness, chapters);
    let mut metrics = summary.metrics();
    metrics.push(("buffer_equals_projection", Metric::Bool(equals)));
    metrics.push(("title_chars_in_buffer", Metric::Int(u64::from(title_chars))));
    metrics.extend(own);
    EvidenceRecord {
        criterion,
        pass: summary.passes() && equals && title_chars == 0 && own_pass,
        renderer: renderer_name(harness),
        metrics,
        detail: summary.detail(),
    }
}

// ---------------------------------------------------------------------------
// EvidenceRecord output (spec §5.2.1, `spikes/m3-common/evidence_schema.json`).
// ---------------------------------------------------------------------------

/// A value in the `metrics` object.
#[derive(Clone, Debug, PartialEq)]
pub enum Metric {
    Float(f64),
    Int(u64),
    Bool(bool),
}

/// One JSON line of evidence for experiment (a).
#[derive(Clone, Debug)]
pub struct EvidenceRecord {
    pub criterion: &'static str,
    pub pass: bool,
    pub renderer: String,
    pub metrics: Vec<(&'static str, Metric)>,
    pub detail: String,
}

impl EvidenceRecord {
    /// A record for a run that could not even start; it always fails.
    pub fn failed(criterion: &'static str, detail: impl Into<String>) -> Self {
        Self {
            criterion,
            pass: false,
            renderer: "none".to_owned(),
            metrics: Vec::new(),
            detail: detail.into(),
        }
    }

    /// Numeric value of a metric, for assertions.
    #[cfg(test)]
    pub fn number(&self, name: &str) -> Option<f64> {
        self.metrics
            .iter()
            .find_map(|(key, value)| match (*key == name, value) {
                (true, Metric::Float(x)) => Some(*x),
                (true, Metric::Int(x)) => Some(*x as f64),
                (true, Metric::Bool(x)) => Some(f64::from(u8::from(*x))),
                _ => None,
            })
    }

    /// The record as one JSON line, without the trailing newline.
    pub fn to_json(&self) -> String {
        let environment = environment_json(&self.renderer);
        let metrics: Vec<String> = self
            .metrics
            .iter()
            .map(|(key, value)| format!("{}:{}", json_string(key), metric_json(value)))
            .collect();
        let detail: String = self.detail.chars().take(200).collect();
        format!(
            "{{\"schema\":\"stesura.m3.evidence/1\",\"experiment\":\"a\",\"criterion\":{},\
             \"result\":\"{}\",\"kind\":\"automated\",\"environment\":{},\"metrics\":{{{}}},\
             \"detail\":{}}}",
            json_string(self.criterion),
            if self.pass { "pass" } else { "fail" },
            environment,
            metrics.join(","),
            json_string(&detail)
        )
    }
}

/// Prints the record on stdout and returns the exit status it implies.
pub fn finish(records: &[EvidenceRecord]) -> i32 {
    for record in records {
        println!("{}", record.to_json());
    }
    if !records.is_empty() && records.iter().all(|record| record.pass) {
        0
    } else {
        1
    }
}

fn metric_json(metric: &Metric) -> String {
    match metric {
        Metric::Float(x) if x.is_finite() => format!("{x}"),
        Metric::Float(_) => "null".to_owned(),
        Metric::Int(x) => x.to_string(),
        Metric::Bool(x) => x.to_string(),
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn environment_json(renderer: &str) -> String {
    static RUSTC: OnceLock<String> = OnceLock::new();
    let rustc = RUSTC.get_or_init(|| {
        std::process::Command::new("rustc")
            .arg("--version")
            .output()
            .ok()
            .and_then(|out| String::from_utf8(out.stdout).ok())
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "unknown".to_owned())
    });
    let backend = if std::path::Path::new("/.flatpak-info").exists() {
        "flatpak-sandbox"
    } else if gdk::Display::default().is_some_and(|d| d.type_().name().contains("Wayland")) {
        "wayland"
    } else {
        "x11-xvfb"
    };
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let env_or = |name: &str, fallback: &str| {
        std::env::var(name)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| fallback.to_owned())
    };
    format!(
        "{{\"gtk\":{},\"adw\":{},\"rustc\":{},\"backend\":\"{}\",\"renderer\":{},\
         \"profile\":\"{}\",\"commit\":{},\"runner\":{}}}",
        json_string(&format!(
            "{}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version()
        )),
        json_string(&format!(
            "{}.{}.{}",
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
        )),
        json_string(rustc),
        backend,
        json_string(renderer),
        profile,
        json_string(&env_or("GITHUB_SHA", "unknown")),
        json_string(&env_or("RUNNER_NAME", "local")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::scroll::Fault;

    /// The fixture's 100 chapters cut to 40 words each (37 and 100 stay empty):
    /// the same shape, a run of seconds instead of minutes.
    fn compact_book() -> FixtureBook {
        let mut book = fixture::book(FIXTURE_SEED);
        for chapter in &mut book.chapters {
            let words: Vec<&str> = chapter.prose.split_whitespace().take(40).collect();
            chapter.prose = words.join(" ");
        }
        book
    }

    const CHILD: &str = "STESURA_SPIKE_ALIGNMENT_CHILD";
    const TEST_PATH: &str =
        "checks::tests::alignment_scenarios_hold_on_the_fixture_and_fail_on_injected_faults";

    /// GTK must stay on one display-owning thread, and the other unit tests of
    /// this binary must not see an initialised GTK, so the scenarios run in a
    /// child process of the test binary that executes only this test. Run it
    /// under `xvfb-run`; without a display the child reports that it did not run.
    #[test]
    fn alignment_scenarios_hold_on_the_fixture_and_fail_on_injected_faults() {
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().expect("test binary"))
                .args(["--exact", TEST_PATH, "--nocapture", "--test-threads=1"])
                .env(CHILD, "1")
                // X11 only (Xvfb in CI): never open windows on a Wayland session.
                .env("GDK_BACKEND", "x11")
                .env_remove("WAYLAND_DISPLAY")
                .status()
                .expect("the child test process starts");
            assert!(
                status.success(),
                "the alignment scenarios failed: {status:?} (see above)"
            );
            return;
        }
        if std::env::var_os("DISPLAY").is_none() {
            eprintln!("NOT RUN: no display; use xvfb-run");
            return;
        }
        if std::env::var_os("GDK_DEBUG").is_none() {
            std::env::set_var("GDK_DEBUG", "no-vsync");
        }
        adw::init().expect("GTK initialises under a display");

        // Every scenario runs and prints its record even when an earlier one
        // fails, so that one run shows the whole picture; the test fails at the end.
        let mut failures: Vec<String> = Vec::new();
        let mut expect = |ok: bool, what: String| {
            if !ok {
                failures.push(what);
            }
        };
        let show = |record: &EvidenceRecord| println!("{}", record.to_json());

        let compact = compact_book();
        let scroll_compact = scroll::evaluate_book(Fault::None, compact.clone());
        show(&scroll_compact);
        expect(
            scroll_compact.pass,
            format!("scroll on the compact book: {}", scroll_compact.detail),
        );
        expect(
            scroll_compact
                .number("chapters_checked")
                .is_some_and(|n| n >= 5.0),
            "the compact scroll must measure the sheets of at least 5 chapters".to_owned(),
        );
        let scroll = scroll::evaluate(Fault::None);
        show(&scroll);
        expect(
            scroll.pass,
            format!("scroll on the fixture: {}", scroll.detail),
        );

        let offset = scroll::evaluate_book(Fault::DrawOffset(3.0), compact.clone());
        show(&offset);
        expect(!offset.pass, "a 3 px draw offset must fail".to_owned());
        expect(
            offset
                .number("max_misalignment_px")
                .is_some_and(|px| px > 1.0),
            "the 3 px offset must be measured".to_owned(),
        );
        expect(
            finish(&[offset]) == 1,
            "the offset run must exit 1".to_owned(),
        );

        let stale = scroll::evaluate_book(
            Fault::StaleAfterJump {
                px: 40.0,
                frames: 2,
            },
            compact.clone(),
        );
        show(&stale);
        expect(!stale.pass, "stale geometry must fail".to_owned());
        expect(
            stale.number("max_edge_jump_px").is_some_and(|px| px > 1.0),
            "stale geometry must report an edge jump above 1 px".to_owned(),
        );

        let resize = resize::evaluate(&[1200, 800, 500]);
        resize.iter().for_each(show);
        expect(
            resize.len() == 3,
            "resize gives one record per width".to_owned(),
        );
        for record in &resize {
            expect(record.pass, format!("resize: {}", record.detail));
        }
        if let Some(narrow) = resize.get(2) {
            expect(
                narrow.number("width_px") == Some(500.0),
                "narrow width is 500".to_owned(),
            );
            expect(
                narrow.number("pad_x_px") == Some(24.0),
                "pad-x is 24 at 500 px".to_owned(),
            );
            expect(
                narrow.number("edges_in_ink_rows") == Some(0.0),
                "no sheet edge inside an ink row at 500 px".to_owned(),
            );
        }

        let zoom = zoom::evaluate(&[50, 75, 100, 125, 150, 200]);
        zoom.iter().for_each(show);
        expect(zoom.len() == 6, "zoom gives one record per step".to_owned());
        for record in &zoom {
            expect(record.pass, format!("zoom: {}", record.detail));
        }
        expect(
            zoom.iter().any(|r| r.number("rewrapped") == Some(1.0)),
            "at least one zoom step must rewrap the paragraphs".to_owned(),
        );

        let empty_compact = empty_trailing::evaluate_book(compact);
        show(&empty_compact);
        expect(
            empty_compact.pass,
            format!(
                "empty-trailing on the compact book: {}",
                empty_compact.detail
            ),
        );
        let empty = empty_trailing::evaluate();
        show(&empty);
        expect(empty.pass, format!("empty-trailing: {}", empty.detail));
        expect(
            empty.number("letters_typed") == Some(2.0),
            "two letters typed".to_owned(),
        );

        let titles = titles::evaluate();
        show(&titles);
        expect(titles.pass, format!("titles: {}", titles.detail));
        expect(
            titles.number("title_chars_in_buffer") == Some(0.0),
            "no title characters".to_owned(),
        );
        expect(
            titles.number("headings") == Some(100.0),
            "one heading per chapter".to_owned(),
        );

        let large = large::evaluate();
        show(&large);
        expect(large.pass, format!("large: {}", large.detail));
        expect(
            large.number("words") == Some(150_000.0),
            "150,000 words".to_owned(),
        );

        assert!(failures.is_empty(), "{failures:#?}");
    }
}
