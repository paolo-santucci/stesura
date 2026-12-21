//! `--smoke` and `--manual`: realise the view on a fixture and assert the
//! contracts of TASK-09. The GUI has no `#[test]`s (GTK needs the main thread
//! and a display); this run under Xvfb is its test.

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};
use stesura_chapter_sheets_spike::fixture;
use stesura_chapter_sheets_spike::fixture::ChapterText;
use stesura_chapter_sheets_spike::sheet_geometry::{sheet_rect, LineExtent, SheetRect};
use uuid::Uuid;

use crate::checks::{self, Harness};
use crate::view::{BODY_EM_PX, TOKENS, ZOOM_STEPS};

const WINDOW: (i32, i32) = (900, 1500);
const SHEET_PIXEL: [u8; 3] = [0xfb, 0xfa, 0xf7];
const DESK_PIXEL: [u8; 3] = [0x2a, 0x29, 0x28];
const COLOUR_TOLERANCE: i16 = 3;
const GEOMETRY_TOLERANCE_PX: f64 = 0.01;
const HOOK_OFFSET_PX: f64 = 3.0;

fn sentence(words: usize) -> String {
    [
        "la", "città", "dorme", "sotto", "una", "luna", "più", "pallida",
    ]
    .iter()
    .cycle()
    .take(words)
    .copied()
    .collect::<Vec<_>>()
    .join(" ")
}

/// Hand-built fixture: a long chapter, an empty one, a short trailing one.
fn three_chapters() -> (Vec<ChapterText>, Vec<String>) {
    let chapter = |n: u128, prose: String| ChapterText {
        id: Uuid::from_u128(n),
        prose,
    };
    let chapters = vec![
        chapter(1, format!("{}\n\n{}", sentence(80), sentence(60))),
        chapter(2, String::new()),
        chapter(3, sentence(30)),
    ];
    let titles = vec![
        "Capitolo 1: «Perché è l’età» 🌱".to_owned(),
        "Capitolo 2: «Città»".to_owned(),
        "Capitolo 3: «Libertà»".to_owned(),
    ];
    (chapters, titles)
}

/// Expected rectangle of a chapter, computed from raw extents with the pure maths.
fn expected_rect(harness: &Harness, index: usize) -> SheetRect {
    let view = &harness.view;
    let (first, last) = view.chapter_extents(index).expect("chapter exists");
    let scroll = f64::from(view.visible_rect().y());
    let shift = |e: LineExtent| LineExtent {
        top: e.top - scroll,
        bottom: e.bottom - scroll,
    };
    sheet_rect(
        shift(first),
        shift(last),
        &TOKENS,
        BODY_EM_PX,
        view.zoom(),
        f64::from(view.width()),
    )
}

fn same(a: &SheetRect, b: &SheetRect) -> bool {
    (a.x - b.x).abs() < GEOMETRY_TOLERANCE_PX
        && (a.width - b.width).abs() < GEOMETRY_TOLERANCE_PX
        && (a.top - b.top).abs() < GEOMETRY_TOLERANCE_PX
        && (a.bottom - b.bottom).abs() < GEOMETRY_TOLERANCE_PX
}

/// RGB bytes of the window content, rendered off-screen by the window's renderer.
fn render(harness: &Harness) -> Option<(Vec<u8>, usize)> {
    let (width, height) = (harness.scroller.width(), harness.scroller.height());
    let paintable = gtk::WidgetPaintable::new(Some(&harness.scroller));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
    let node = snapshot.to_node()?;
    let renderer = harness.window.native()?.renderer()?;
    let viewport = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(&node, Some(&viewport));
    let mut downloader = gdk::TextureDownloader::new(&texture);
    downloader.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (bytes, stride) = downloader.download_bytes();
    Some((bytes.to_vec(), stride))
}

fn pixel_is(pixels: &[u8], stride: usize, x: usize, y: usize, want: [u8; 3]) -> bool {
    let at = y * stride + x * 4;
    (0..3).all(|c| (i16::from(pixels[at + c]) - i16::from(want[c])).abs() <= COLOUR_TOLERANCE)
}

fn check(ok: bool, what: &str, failures: &mut Vec<String>) {
    if ok {
        println!("ok   {what}");
    } else {
        println!("FAIL {what}");
        failures.push(what.to_owned());
    }
}

/// Runs the smoke assertions; exit 0 when all hold.
pub fn run() -> i32 {
    println!(
        "GTK {}.{}.{}, libadwaita {}.{}.{}",
        gtk::major_version(),
        gtk::minor_version(),
        gtk::micro_version(),
        adw::major_version(),
        adw::minor_version(),
        adw::micro_version()
    );
    let (chapters, titles) = three_chapters();
    let projection = stesura_chapter_sheets_spike::fixture::manuscript(&chapters.clone())
        .expect("valid fixture")
        .project();
    let harness = match checks::open(chapters, &titles, WINDOW.0, WINDOW.1) {
        Ok(harness) => harness,
        Err(error) => {
            eprintln!("cannot open the fixture: {error}");
            return 1;
        }
    };
    checks::pump(600);
    let mut failures = Vec::new();

    let view = &harness.view;
    let buffer_chars = view.buffer().char_count() as usize;
    check(
        view.text() == projection.text,
        "buffer text equals Manuscript::project().text",
        &mut failures,
    );
    let title_chars_in_buffer = buffer_chars - projection.text.chars().count();
    check(
        title_chars_in_buffer == 0 && titles.iter().all(|t| !view.text().contains(t.as_str())),
        "title_chars_in_buffer = 0",
        &mut failures,
    );
    check(
        !view.buffer().enables_undo(),
        "native undo is disabled",
        &mut failures,
    );

    let drawn = view.drawn_rects();
    check(
        drawn.len() == 3,
        "three sheets drawn (empty and trailing included)",
        &mut failures,
    );
    let aligned = drawn
        .iter()
        .all(|(index, rect)| same(rect, &expected_rect(&harness, *index)));
    check(
        aligned,
        "drawn rectangles equal sheet_geometry::sheet_rect",
        &mut failures,
    );
    let ordered = drawn
        .windows(2)
        .all(|pair| pair[0].1.bottom <= pair[1].1.top);
    check(ordered, "sheets do not overlap", &mut failures);

    for zoom in ZOOM_STEPS {
        view.set_zoom(zoom);
        checks::pump(300);
        let at_zoom = view.drawn_rects();
        let follows = !at_zoom.is_empty()
            && at_zoom
                .iter()
                .all(|(index, rect)| same(rect, &expected_rect(&harness, *index)));
        if !follows {
            for (index, rect) in &at_zoom {
                println!(
                    "  zoom {zoom} chapter {index}: drawn {rect:?} expected {:?}",
                    expected_rect(&harness, *index)
                );
            }
            println!("  zoom {zoom}: {} rect(s) drawn", at_zoom.len());
        }
        check(
            follows,
            &format!("sheets follow the text at zoom {zoom}"),
            &mut failures,
        );
    }
    view.set_zoom(1.0);
    checks::pump(300);
    let drawn = view.drawn_rects();

    view.set_draw_offset(HOOK_OFFSET_PX);
    checks::pump(300);
    let shifted = view.drawn_rects();
    let moved = !shifted.is_empty()
        && shifted.iter().zip(&drawn).all(|((_, now), (_, before))| {
            (now.top - before.top - HOOK_OFFSET_PX).abs() < GEOMETRY_TOLERANCE_PX
                && (now.bottom - before.bottom - HOOK_OFFSET_PX).abs() < GEOMETRY_TOLERANCE_PX
        });
    check(
        moved,
        "3 px draw-offset hook changes the drawn rectangle by 3 px",
        &mut failures,
    );
    view.set_draw_offset(0.0);
    checks::pump(300);

    match (render(&harness), drawn.first()) {
        (Some((pixels, stride)), Some((_, rect))) => {
            let middle = ((rect.top + rect.bottom) / 2.0) as usize;
            check(
                pixel_is(&pixels, stride, rect.x as usize + 8, middle, SHEET_PIXEL),
                "pixel inside the sheet is page.sheet",
                &mut failures,
            );
            check(
                pixel_is(&pixels, stride, 8, middle, DESK_PIXEL),
                "pixel outside the sheet is page.desk",
                &mut failures,
            );
        }
        _ => check(false, "off-screen render succeeded", &mut failures),
    }

    let labels = harness.titles.labels();
    let headings = labels.len() == 3
        && labels.iter().zip(&titles).all(|(label, title)| {
            label.text() == title.as_str()
                && label.accessible_role() == gtk::AccessibleRole::Heading
        });
    check(
        headings,
        "one heading label per chapter with the title text",
        &mut failures,
    );

    if failures.is_empty() {
        println!("chapter-sheets smoke: all checks passed");
        0
    } else {
        println!("chapter-sheets smoke: {} check(s) failed", failures.len());
        1
    }
}

/// `--manual`: the 100-chapter fixture in a window, until it is closed.
pub fn manual() -> i32 {
    let book = fixture::book(1);
    let harness = match checks::open(book.chapters, &book.titles, 1000, 800) {
        Ok(harness) => harness,
        Err(error) => {
            eprintln!("cannot open the fixture: {error}");
            return 1;
        }
    };
    let main_loop = glib::MainLoop::new(None, false);
    let quit = main_loop.clone();
    harness.window.connect_close_request(move |_| {
        quit.quit();
        glib::Propagation::Proceed
    });
    main_loop.run();
    0
}
