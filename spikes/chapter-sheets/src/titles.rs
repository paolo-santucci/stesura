//! `TitleOverlays`: one level-1 heading label per chapter, positioned in the
//! chapter's head space. The labels are overlay children of the text view, so
//! no title character ever enters the buffer (FR-08). Accessibility role
//! Heading with level 1 and the title as name (bible §8).

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::view::{ChapterSheetView, BODY_EM_PX, TOKENS};

/// `type.chapter-head`: 1.6 em, `page.ink-muted`, centred (bible §4.3).
const TITLE_CSS: &str = "label.chapter-title { font-size: 1.6em; color: #6a665e; }";

/// The labels of one view, in chapter order.
pub struct TitleOverlays {
    labels: Vec<gtk::Label>,
}

impl TitleOverlays {
    /// Adds one heading overlay per title to `view` and keeps them in place
    /// on every frame. Only the visible chapters are repositioned.
    pub fn attach(view: &ChapterSheetView, titles: &[String]) -> Self {
        if let Some(display) = gdk::Display::default() {
            let provider = gtk::CssProvider::new();
            provider.load_from_string(TITLE_CSS);
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        let labels: Vec<gtk::Label> = titles
            .iter()
            .map(|title| {
                let label: gtk::Label = glib::Object::builder()
                    .property("accessible-role", gtk::AccessibleRole::Heading)
                    .property("label", title)
                    .build();
                label.update_property(&[gtk::accessible::Property::Level(1)]);
                label.add_css_class("chapter-title");
                label.set_xalign(0.5);
                label.set_justify(gtk::Justification::Center);
                label.set_wrap(true);
                view.add_overlay(&label, 0, 0);
                label
            })
            .collect();
        let tracked = labels.clone();
        view.add_tick_callback(move |widget, _clock| {
            if let Ok(view) = widget.clone().downcast::<ChapterSheetView>() {
                position(&view, &tracked);
            }
            glib::ControlFlow::Continue
        });
        Self { labels }
    }

    pub fn labels(&self) -> &[gtk::Label] {
        &self.labels
    }
}

/// Places the visible chapters' titles: centred in the text column, bottom
/// edge `head_below_em` above the first line of the chapter.
///
/// <!-- CANON GAP: the 4 em above the title and `page.pad-top` are both
///      reserved by the sheet geometry; the title position inside that space is
///      this spike's reading (see view.rs, TASK-20). -->
fn position(view: &ChapterSheetView, labels: &[gtk::Label]) {
    let zoom = view.zoom();
    let width = f64::from(view.width());
    let column = (width - f64::from(view.left_margin()) - f64::from(view.right_margin())).max(1.0);
    if column <= 1.0 {
        return;
    }
    for index in view.visible_chapters() {
        let (Some(label), Some((first, _last))) = (labels.get(index), view.chapter_extents(index))
        else {
            continue;
        };
        if label.width_request() != column as i32 {
            label.set_width_request(column as i32);
        }
        let (_, natural, _, _) = label.measure(gtk::Orientation::Vertical, column as i32);
        let y = first.top - TOKENS.head_below_em * BODY_EM_PX * zoom - f64::from(natural);
        view.move_overlay(label, view.left_margin(), y.round() as i32);
    }
}
