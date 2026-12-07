//! Realized GtkTextView experiment: verify which visual-line gaps tags can express.
use gtk::{glib, prelude::*};
use std::time::{Duration, Instant};

const GAP: i32 = 90;

pub fn probe() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    let view = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .build();
    let buffer = view.buffer();
    let text = "Una storia lungo il fiume. ".repeat(35) + "\nSecondo paragrafo.";
    buffer.set_text(&text);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&view)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    let window = gtk::Window::builder()
        .default_width(320)
        .default_height(500)
        .child(&scroller)
        .build();
    window.present();
    settle();
    assert!(view.is_mapped() && view.width() > 0);

    let baseline = coordinates(&view);
    assert!(baseline.len() > 5);
    let (middle, end) = (baseline[2].0, baseline[3].0);
    assert!(middle > 0 && end < buffer.iter_at_line(1).unwrap().offset());

    let desired: Vec<_> = baseline
        .iter()
        .enumerate()
        .map(|(i, &(offset, x, y))| (offset, x, y + if i >= 2 { GAP } else { 0 }))
        .collect();
    let trials = [
        ("above-mid", false, middle, end),
        ("above-start", false, 0, middle),
        ("inside-mid", true, middle, end),
        ("inside-start", true, 0, middle),
    ];
    let mut exact = false;
    for (name, inside, start, end) in trials {
        let tag = if inside {
            gtk::TextTag::builder().pixels_inside_wrap(GAP).build()
        } else {
            gtk::TextTag::builder().pixels_above_lines(GAP).build()
        };
        assert!(buffer.tag_table().add(&tag));
        buffer.apply_tag(&tag, &buffer.iter_at_offset(start), &buffer.iter_at_offset(end));
        settle();
        let actual = coordinates(&view);
        let matches = actual == desired;
        exact |= matches;
        println!("{name}: exact_gap={matches}; first six before={:?}; after={:?}", &baseline[..6], &actual[..actual.len().min(6)]);
        buffer.tag_table().remove(&tag);
        settle();
        assert_eq!(coordinates(&view), baseline, "geometry must restore after tag removal");
    }
    assert_eq!(buffer.text(&buffer.start_iter(), &buffer.end_iter(), true), text);
    println!("GTK4 realized visual-line gap supported by tested tags: {exact}");
    window.close();
    settle();
    Ok(())
}

fn coordinates(view: &gtk::TextView) -> Vec<(i32, i32, i32)> {
    let mut iter = view.buffer().start_iter();
    let mut result = Vec::new();
    loop {
        let rect = view.iter_location(&iter);
        result.push((iter.offset(), rect.x(), rect.y()));
        if !view.forward_display_line(&mut iter) {
            break;
        }
    }
    result
}

pub(crate) fn settle() {
    // Diagnostic only. Pump bounded main-context iterations; not production reflow.
    let context = glib::MainContext::default();
    let until = Instant::now() + Duration::from_millis(250);
    while Instant::now() < until {
        for _ in 0..100 {
            if !context.pending() {
                break;
            }
            context.iteration(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
