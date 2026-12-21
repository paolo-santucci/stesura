//! `--check preedit`: criterion C-PREEDIT (FR-23) through the scripted input method.
//!
//! The widget under test is the production-shaped `ProbeTextWidget`. "Drawn at the caret" is read
//! from the widget's render node tree, not from the widget's own geometry: the preedit run, which
//! carries a scripted foreground colour, must sit between the committed text before and after the
//! caret. This is evidence about the widget's signal handling only, never about IBus (NFR-05).

use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, gsk, pango};
use stesura_text_input_a11y_spike::widget::ProbeTextWidget;

use super::{pump_until, Metric, Record};
use crate::scripted_im::ScriptedImContext;

const REALIZE_TIMEOUT: Duration = Duration::from_secs(3);

/// One text run of the rendered widget: its colour and left edge in widget coordinates.
struct Run {
    color: gdk::RGBA,
    x: f32,
}

fn collect_runs(node: &gsk::RenderNode, out: &mut Vec<Run>) {
    if let Some(text) = node.downcast_ref::<gsk::TextNode>() {
        out.push(Run {
            color: text.color(),
            x: node.bounds().x(),
        });
    } else if let Some(container) = node.downcast_ref::<gsk::ContainerNode>() {
        for index in 0..container.n_children() {
            collect_runs(&container.child(index), out);
        }
    } else if let Some(transform) = node.downcast_ref::<gsk::TransformNode>() {
        collect_runs(&transform.child(), out);
    } else if let Some(clip) = node.downcast_ref::<gsk::ClipNode>() {
        collect_runs(&clip.child(), out);
    }
}

/// Text runs the widget currently draws, left to right; empty when nothing was rendered.
fn rendered_runs(widget: &ProbeTextWidget) -> Vec<Run> {
    let paintable = gtk::WidgetPaintable::new(Some(widget));
    let snapshot = gtk::Snapshot::new();
    let (width, height) = (f64::from(widget.width()), f64::from(widget.height()));
    paintable.snapshot(&snapshot, width, height);
    let mut runs = Vec::new();
    if let Some(node) = snapshot.to_node() {
        collect_runs(&node, &mut runs);
    }
    runs.sort_by(|a, b| a.x.total_cmp(&b.x));
    runs
}

fn is_scripted_red(color: &gdk::RGBA) -> bool {
    color.red() > 0.9 && color.green() < 0.1 && color.blue() < 0.1
}

fn red_foreground() -> pango::AttrList {
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrColor::new_foreground(u16::MAX, 0, 0));
    attrs
}

/// Preedit "X" between committed "a" and "b": coloured, and drawn between them.
fn preedit_is_drawn_with_attributes(
    widget: &ProbeTextWidget,
    im: &ScriptedImContext,
) -> (bool, bool) {
    widget.load("ab", 1);
    im.change_preedit("X", Some(red_foreground()));
    pump_until(REALIZE_TIMEOUT, || rendered_runs(widget).len() >= 3);
    let runs = rendered_runs(widget);
    let red = runs.iter().find(|run| is_scripted_red(&run.color));
    let at_caret = red.is_some_and(|red| {
        runs.iter()
            .any(|run| run.x < red.x && !is_scripted_red(&run.color))
            && runs
                .iter()
                .any(|run| run.x > red.x && !is_scripted_red(&run.color))
    }) && widget.preedit().as_deref() == Some("X")
        && widget.text() == "ab";
    (at_caret, red.is_some())
}

fn cancel_leaves_model(widget: &ProbeTextWidget, im: &ScriptedImContext) -> bool {
    widget.load("ab", 1);
    im.change_preedit("x", None);
    im.end();
    widget.text() == "ab" && widget.preedit().is_none()
}

/// A commit followed by a second `preedit-end` must insert the text exactly once.
fn committed_once(widget: &ProbeTextWidget, im: &ScriptedImContext) -> bool {
    widget.load("ab", 1);
    im.change_preedit("e", None);
    im.commit("è");
    im.end();
    im.end();
    widget.text() == "aèb" && widget.preedit().is_none()
}

pub fn run() -> Vec<Record> {
    let im = ScriptedImContext::new();
    let widget = ProbeTextWidget::new(im.upcast_ref());
    let window = gtk::Window::builder()
        .default_width(320)
        .default_height(120)
        .child(&widget)
        .build();
    window.present();
    widget.grab_focus();
    pump_until(REALIZE_TIMEOUT, || {
        widget.width() > 0 && widget.height() > 0
    });

    let (drawn_at_caret, attributes_applied) = preedit_is_drawn_with_attributes(&widget, &im);
    let cancel = cancel_leaves_model(&widget, &im);
    let once = committed_once(&widget, &im);
    window.destroy();

    let pass = drawn_at_caret && attributes_applied && cancel && once;
    vec![Record {
        criterion: "C-PREEDIT",
        pass,
        metrics: vec![
            ("preedit_drawn_at_caret", Metric::Bool(drawn_at_caret)),
            ("attributes_applied", Metric::Bool(attributes_applied)),
            ("cancel_leaves_model", Metric::Bool(cancel)),
            ("committed_once", Metric::Bool(once)),
        ],
        detail: "scripted input method; render-node runs; not IBus evidence".into(),
    }]
}
