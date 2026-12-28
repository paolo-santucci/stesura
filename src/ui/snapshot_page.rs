//! The page that shows a chapter as it was in a snapshot (STO-09).
//!
//! It only shows: nothing here can change the book. The text is drawn as the
//! Manuscript draws it, on the same sheet, and the words the book has lost since
//! are marked. Over the sheet stand the chapters of the snapshot and what the
//! author can do with it; [`SnapshotTools`](super::snapshot_tools) does it.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, ngettext};
use gtk::{gio, glib, pango};
use stesura_core::comparison::removed_words;
use stesura_core::manuscript::{ChapterDocument, Manuscript};
use stesura_core::page_kind::PageRole;
use stesura_core::storage::{Snapshot, SnapshotInfo};
use uuid::Uuid;

use super::buffer_render::{self, RenderTarget};
use super::chapter_label;
use super::chapter_registry::{ChapterRegistry, ChapterTally};
use super::format_tags::{apply_metrics, build_tag_table, TagMetrics};
use super::look;
use super::page_layer::PageLayer;
use super::page_theme::PageTheme;

/// The tag of a word the book no longer has (`mark.removed`).
const REMOVED: &str = "removed";
/// Space between the line under the title and the text.
const NOTE_GAP: i32 = 24;
/// Letters of a reminder that its mark shows.
const MARK_CHARS: usize = 20;
/// Letters of a chapter title that the list of chapters shows at least.
const CHAPTER_CHARS: i32 = 18;

/// The controls over the sheet that [`SnapshotTools`](super::snapshot_tools)
/// connects.
pub(super) struct Controls {
    pub(super) back: gtk::Button,
    pub(super) chapters: gtk::DropDown,
    pub(super) restore_chapter: gtk::Button,
    pub(super) restore_book: gtk::Button,
    pub(super) delete: gtk::Button,
}

/// The reading page. It keeps no snapshot; each call says what to show.
pub(super) struct SnapshotPage {
    root: adw::ToolbarView,
    layer: PageLayer,
    pub(super) controls: Controls,
    /// What was lost since, or why there is no text.
    note: gtk::Label,
    text: gtk::TextView,
    tags: gtk::TextTagTable,
    zoom: Rc<Cell<f64>>,
    /// The chapters of the list on screen, in order.
    listed: RefCell<Vec<Uuid>>,
}

impl SnapshotPage {
    pub(super) fn new() -> Self {
        let layer = PageLayer::new();
        layer.widget().set_widget_name("snapshot-page");
        let note = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .margin_bottom(NOTE_GAP)
            .build();
        for class in ["caption", "page-muted"] {
            note.add_css_class(class);
        }
        let theme = PageTheme::current();
        let tags = build_tag_table(&theme, TagMetrics::new(theme.body_px, 1.0));
        tags.add(&removed_tag());
        let zoom = Rc::new(Cell::new(1.0));
        apply_theme(&tags, zoom.get());
        let text = gtk::TextView::builder()
            .editable(false)
            .accepts_tab(false)
            .wrap_mode(gtk::WrapMode::Word)
            .justification(gtk::Justification::Fill)
            .build();
        text.add_css_class("page-text");
        let (followed, scale) = (tags.clone(), Rc::clone(&zoom));
        look::connect_changed(&text, move |_| apply_theme(&followed, scale.get()));
        let menu = gio::Menu::new();
        menu.append(Some(&gettext("Copy to Darlings")), Some(COPY_ACTION));
        text.set_extra_menu(Some(&menu));
        layer.content().append(&note);
        layer.content().append(&text);
        let (controls, bar) = controls();
        let root = adw::ToolbarView::new();
        root.add_top_bar(&bar);
        root.set_content(Some(layer.widget()));
        Self {
            root,
            layer,
            controls,
            note,
            text,
            tags,
            zoom,
            listed: RefCell::default(),
        }
    }

    pub(super) fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    /// Gives the focus to the sheet, whose keys scroll the page.
    pub(super) fn grab_focus(&self) {
        self.layer.sheet().grab_focus();
    }

    pub(super) fn set_zoom(&self, zoom: f64) {
        self.layer.set_zoom(zoom);
        self.zoom.set(zoom);
        apply_theme(&self.tags, zoom);
    }

    /// Lists the chapters of `snapshot` and selects `chapter`, or the first when it
    /// has no such chapter. The caller then shows the selected one: the selection
    /// may be the same as before.
    pub(super) fn list_chapters(&self, snapshot: &Snapshot, chapter: Uuid) {
        let chapters = snapshot.chapters();
        let names: Vec<String> = chapters
            .iter()
            .zip(snapshot.page_roles())
            .map(|(page, role)| listed_name(role, page.title.as_deref()))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let selected = chapters.iter().position(|listed| listed.id == chapter);
        self.listed
            .replace(chapters.iter().map(|chapter| chapter.id).collect());
        let list = &self.controls.chapters;
        list.set_model(Some(&gtk::StringList::new(&names)));
        list.set_selected(u32::try_from(selected.unwrap_or(0)).unwrap_or(0));
        self.controls
            .restore_book
            .set_sensitive(snapshot.is_whole());
    }

    /// The chapter selected in the list; `None` while the list is filled.
    pub(super) fn selected_chapter(&self) -> Option<Uuid> {
        let index = usize::try_from(self.controls.chapters.selected()).ok()?;
        self.listed.borrow().get(index).copied()
    }

    /// Shows the selected chapter of `snapshot` with what `now` has lost of it.
    pub(super) fn show(&self, snapshot: &Snapshot, now: &Manuscript) {
        let Some(id) = self.selected_chapter() else {
            return;
        };
        let mut pages = snapshot.chapters().iter().zip(snapshot.page_roles());
        let Some((entry, role)) = pages.find(|(entry, _)| entry.id == id) else {
            return;
        };
        // A page without a heading in the book needs a name here.
        let heading = chapter_label::heading(role, entry.title.as_deref());
        let heading = match heading.is_empty() {
            true => chapter_label::name(role),
            false => heading.spoken(),
        };
        let kicker = gettext("Snapshot · {time}").replace("{time}", &taken(snapshot.info()));
        self.layer.set_heading(&kicker, &heading);
        self.text
            .update_property(&[gtk::accessible::Property::Label(&heading)]);
        // A buffer of its own for every chapter: no mark or widget of the last stays.
        self.text
            .set_buffer(Some(&gtk::TextBuffer::new(Some(&self.tags))));
        let chapter = snapshot.chapter(id);
        self.controls
            .restore_chapter
            .set_sensitive(chapter.is_some());
        let note = match chapter {
            Some(chapter) => self.fill(chapter, now),
            None => Some(gettext("The text of this chapter is missing or damaged.")),
        };
        self.note.set_visible(note.is_some());
        self.note.set_label(&note.unwrap_or_default());
        self.layer.widget().vadjustment().set_value(0.0);
        self.follow_cursor();
    }

    /// Writes `chapter` into the empty buffer, marks its lost words and says how
    /// many they are.
    fn fill(&self, chapter: ChapterDocument, now: &Manuscript) -> Option<String> {
        let id = chapter.id();
        // One chapter is always a manuscript, and has a layout there.
        let alone = Manuscript::new(vec![chapter])
            .ok()?
            .aligned(now.alignment());
        let layout = alone.chapter_layout(id).ok()?;
        let registry = RefCell::new(ChapterRegistry::new(ChapterTally::from_manuscript(&alone)));
        let target = RenderTarget {
            view: &self.text,
            applying: &Cell::new(false),
            registry: &registry,
        };
        buffer_render::fill(&target, std::slice::from_ref(&layout));
        self.quiet_marks();

        let texts: Vec<(Uuid, String)> = now
            .chapters()
            .iter()
            .map(|chapter| (chapter.id(), chapter.body().visible_text()))
            .collect();
        let same = texts.iter().find(|(chapter, _)| *chapter == id);
        let elsewhere: HashSet<&str> = texts
            .iter()
            .filter(|(chapter, _)| *chapter != id)
            .flat_map(|(_, text)| text.split('\n'))
            .collect();
        let removed = removed_words(
            &layout.text,
            same.map_or("", |(_, text)| text.as_str()),
            &elsewhere,
        );
        let buffer = self.text.buffer();
        let at = |offset: usize| buffer.iter_at_offset(i32::try_from(offset).unwrap_or(i32::MAX));
        for range in &removed {
            buffer.apply_tag_by_name(REMOVED, &at(range.start), &at(range.end));
        }
        buffer.place_cursor(&buffer.start_iter());
        let scalars: Vec<char> = layout.text.chars().collect();
        let count: usize = removed
            .into_iter()
            .map(|range| scalars[range].iter().collect::<String>())
            .map(|words| stesura_core::manuscript::count_words(&words))
            .sum();
        (count > 0).then(|| {
            ngettext(
                "{count} word is no longer in the book, and is marked.",
                "{count} words are no longer in the book, and are marked.",
                u32::try_from(count).unwrap_or(u32::MAX),
            )
            .replace("{count}", &count.to_string())
        })
    }

    /// The marks of the placeholders open those of the book as it is now, so here
    /// they only show their words, and fewer of them: the padding of this sheet does
    /// not shrink with the window, and a mark cannot break over two lines.
    fn quiet_marks(&self) {
        let mut child = self.text.first_child();
        while let Some(widget) = child {
            widget.set_can_target(false);
            widget.set_focusable(false);
            if let Some(mark) = widget.downcast_ref::<gtk::Button>() {
                let words = mark.label().unwrap_or_default();
                mark.set_label(&buffer_render::shortened(&words, MARK_CHARS));
            }
            child = widget.next_sibling();
        }
    }

    /// Keeps the cursor of the text on screen: the page scrolls, not the text view.
    fn follow_cursor(&self) {
        let (text, scroller) = (self.text.downgrade(), self.layer.widget().downgrade());
        self.text
            .buffer()
            .connect_cursor_position_notify(move |buffer| {
                let (Some(text), Some(scroller)) = (text.upgrade(), scroller.upgrade()) else {
                    return;
                };
                let line = text.iter_location(&buffer.iter_at_offset(buffer.cursor_position()));
                let (x, y) =
                    text.buffer_to_window_coords(gtk::TextWindowType::Widget, line.x(), line.y());
                let point = gtk::graphene::Point::new(x as f32, y as f32);
                let Some(point) = text.compute_point(&scroller, &point) else {
                    return;
                };
                let scroll = scroller.vadjustment();
                let top = scroll.value() + f64::from(point.y());
                scroll.clamp_page(top, top + f64::from(line.height()));
            });
    }

    /// The selected text as a range of the chapter, when there is one.
    pub(super) fn selection(&self) -> Option<std::ops::Range<usize>> {
        let (start, end) = self.text.buffer().selection_bounds()?;
        Some(usize::try_from(start.offset()).ok()?..usize::try_from(end.offset()).ok()?)
    }

    /// The text of the chapter, for the state of the copy command and the smoke.
    pub(super) fn text(&self) -> &gtk::TextView {
        &self.text
    }

    /// The words that are marked, for the smoke.
    pub(super) fn marked(&self) -> Vec<String> {
        let buffer = self.text.buffer();
        let Some(tag) = self.tags.lookup(REMOVED) else {
            return Vec::new();
        };
        let mut marked = Vec::new();
        let mut at = buffer.start_iter();
        // From one toggle of the tag to the next: every second one ends a range.
        while at.starts_tag(Some(&tag)) || at.forward_to_tag_toggle(Some(&tag)) {
            let start = at;
            if !at.forward_to_tag_toggle(Some(&tag)) {
                break;
            }
            marked.push(buffer.text(&start, &at, true).into());
        }
        marked
    }
}

/// A page in the list of a snapshot: `3 · The Ferry`, `Chapter 3`, `Prologue`.
fn listed_name(role: PageRole, title: Option<&str>) -> String {
    let title = title.filter(|title| !title.trim().is_empty());
    match (chapter_label::list_number(role), title) {
        (Some(number), Some(title)) => format!("{number} · {title}"),
        (Some(_), None) => chapter_label::name(role),
        (None, title) => chapter_label::list_title(role, title),
    }
}

/// The action that copies the selection of the page to the Darlings.
pub(super) const COPY_ACTION: &str = "win.snapshot-to-darlings";

/// The row of controls over the sheet, which wraps where the window is narrow.
fn controls() -> (Controls, adw::WrapBox) {
    let icon = |name: &str, label: &str| {
        let button = gtk::Button::from_icon_name(name);
        button.set_tooltip_text(Some(label));
        button.update_property(&[gtk::accessible::Property::Label(label)]);
        button.add_css_class("flat");
        button
    };
    let text = |label: &str| {
        let button = gtk::Button::with_label(label);
        button.add_css_class("flat");
        button
    };
    let controls = Controls {
        back: icon("go-previous-symbolic", &gettext("Back to the Darlings")),
        chapters: gtk::DropDown::from_strings(&[]),
        restore_chapter: text(&gettext("Restore This Chapter")),
        restore_book: text(&gettext("Restore Whole Book")),
        delete: icon("user-trash-symbolic", &gettext("Delete Snapshot")),
    };
    controls
        .chapters
        .set_factory(Some(&chapter_factory(Some(CHAPTER_CHARS))));
    controls
        .chapters
        .set_list_factory(Some(&chapter_factory(None)));
    controls
        .chapters
        .update_property(&[gtk::accessible::Property::Label(&gettext(
            "Chapter of the Snapshot",
        ))]);
    let copy = text(&gettext("Copy to Darlings"));
    copy.set_action_name(Some(COPY_ACTION));
    let bar = adw::WrapBox::builder()
        .child_spacing(6)
        .line_spacing(6)
        .build();
    bar.add_css_class("toolbar");
    bar.append(&controls.back);
    bar.append(&controls.chapters);
    bar.append(&controls.restore_chapter);
    bar.append(&controls.restore_book);
    bar.append(&copy);
    bar.append(&controls.delete);
    (controls, bar)
}

/// Rows of the list of chapters: one line, shortened to `width` letters in the
/// button and whole in the list.
fn chapter_factory(width: Option<i32>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::builder().xalign(0.0).build();
        if let Some(width) = width {
            label.set_ellipsize(pango::EllipsizeMode::End);
            label.set_width_chars(width);
            label.set_max_width_chars(width);
        }
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let name = item.item().and_downcast::<gtk::StringObject>();
        let label = item.child().and_downcast::<gtk::Label>();
        if let (Some(name), Some(label)) = (name, label) {
            label.set_label(&name.string());
        }
    });
    factory
}

/// The look of a lost word: a tint and a double line, both of `page.ornament`, so
/// that neither colour nor the author's own underline has to tell it.
fn removed_tag() -> gtk::TextTag {
    gtk::TextTag::builder()
        .name(REMOVED)
        .underline(pango::Underline::Double)
        .build()
}

/// Gives the tags the colours and the sizes of the page in use at `zoom`.
fn apply_theme(tags: &gtk::TextTagTable, zoom: f64) {
    let theme = PageTheme::current();
    apply_metrics(tags, &theme, TagMetrics::new(theme.body_px, zoom));
    if let Some(removed) = tags.lookup(REMOVED) {
        let ornament = theme.ornament.rgba();
        removed.set_background_rgba(Some(&ornament.with_alpha(0.2)));
        removed.set_underline_rgba(Some(&ornament));
    }
}

/// When a snapshot was taken, in the time zone and the words of the author, such
/// as `26 December, 18:04`. The year shows when it is another one.
pub(super) fn taken(info: &SnapshotInfo) -> String {
    let Ok(time) = glib::DateTime::from_unix_local(info.taken) else {
        return String::new();
    };
    let this_year = glib::DateTime::now_local().is_ok_and(|now| now.year() == time.year());
    let pattern = if this_year { "%-d %B" } else { "%-d %B %Y" };
    let part = |pattern: &str| time.format(pattern).unwrap_or_default();
    gettext("{date}, {time}")
        .replace("{date}", &part(pattern))
        .replace("{time}", &part("%H:%M"))
}
