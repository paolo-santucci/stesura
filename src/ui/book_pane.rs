//! BOOK side pane: the chapter list.
//!
//! The pane is a `.navigation-sidebar` list with one row per chapter (title and
//! word count), the caret's chapter selected, and a flat "New Chapter" row at
//! the bottom, whose menu adds the other kinds of page (bible 6.3). Rows reorder by drag and drop, by the "Move Up" and
//! "Move Down" entries of the row menu, and by Shift+Ctrl+Up and Shift+Ctrl+Down
//! while the list has focus (FR-31 to FR-33, FR-46). The row menu is a host
//! (see [`row_menu`]); opening it first activates the row it opens on.
//!
//! The decision logic is plain data: [`Snapshot`] to [`RowModel`],
//! [`reconcile`] for the minimal list edits, [`plan_drop`] and
//! [`step_target`] for reordering. The widget only applies those results. The
//! pane reads no other module's widgets: the window feeds it a [`Snapshot`]
//! and receives intents through [`Callbacks`].

mod row_menu;

use super::accelerators::label_of;
use super::chapter_label;
use super::hosts::menu_host::MenuHost;
use super::{page_menu, style};
use gettextrs::{gettext, ngettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use row_menu::RowMenu;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use stesura_core::page_kind::{ChapterKind, PageRole};
use uuid::Uuid;

/// Minimum row height in pixels (bible 6.3: pane rows are at least 34 px).
pub(crate) const ROW_MIN_HEIGHT: i32 = 34;

/// Lines of the short note that a row shows.
const NOTE_LINES: i32 = 2;
/// Side padding of a libadwaita button with text, the note's own indent.
const NOTE_PADDING: i32 = 17;
/// Space above and below the lines of a row.
const ROW_PADDING: i32 = 4;
/// Space above the name of a Part, which sets it apart from the chapters before.
const PART_SPACE: i32 = 12;

/// One chapter as the pane is told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chapter {
    /// Stable chapter identity.
    pub(crate) id: Uuid,
    /// What the page is in the book, with its number.
    pub(crate) role: PageRole,
    /// The stored title; empty for an untitled chapter.
    pub(crate) title: String,
    /// Words in the chapter.
    pub(crate) words: usize,
    /// The short note under the title; empty when there is none.
    pub(crate) note: String,
    /// Open placeholders in the chapter.
    pub(crate) placeholders: usize,
}

/// What the BOOK pane shows: the chapters in book order and the chapter that
/// holds the caret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    /// The chapters in book order.
    pub(crate) chapters: Vec<Chapter>,
    /// The chapter holding the caret. When no chapter has this id, no row is
    /// selected.
    pub(crate) caret: Uuid,
}

/// One list row, ready to display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// Chapter identity.
    pub(crate) id: Uuid,
    /// What the page is, which decides what the row shows ([`Shape`]).
    pub(crate) role: PageRole,
    /// The number before the title, for a chapter that has one.
    pub(crate) number: Option<usize>,
    /// Shown title, or the short name of a page without one, such as "Chapter 3".
    /// Empty for an untitled Part, whose name is over it.
    pub(crate) title: String,
    /// Words in the chapter.
    pub(crate) words: usize,
    /// The short note; empty when there is none.
    pub(crate) note: String,
    /// Open placeholders in the chapter.
    pub(crate) placeholders: usize,
}

/// How a row is laid out (bible 6.3, mockup 06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Number, title, words and note.
    Story,
    /// The name of the Part over its title.
    Part,
    /// The title alone: a page of the front or of the back of the book.
    Title,
}

impl Shape {
    fn of(kind: ChapterKind) -> Self {
        match kind {
            ChapterKind::Part => Self::Part,
            kind if kind.tells_story() => Self::Story,
            _ => Self::Title,
        }
    }
}

impl Row {
    /// The row as one line, "number title · words".
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        let number = self.number.map(|number| format!("{number} "));
        let number = number.unwrap_or_default();
        format!("{number}{} \u{b7} {}", self.title, self.words)
    }

    /// The spoken form of the row, "Chapter 3, title, N words". A page outside the
    /// story does not count its words, as on screen.
    fn accessible_label(&self) -> String {
        let plural_count = u32::try_from(self.words).unwrap_or(u32::MAX);
        let count = ngettext("{count} word", "{count} words", plural_count)
            .replace("{count}", &self.words.to_string());
        let name = chapter_label::name(self.role);
        let mut parts = vec![name.clone()];
        if !self.title.is_empty() && self.title != name {
            parts.push(self.title.clone());
        }
        if self.role.kind.tells_story() {
            parts.push(count);
        }
        if self.placeholders > 0 {
            parts.push(open_placeholders(self.placeholders));
        }
        parts.join(", ")
    }
}

/// "2 open placeholders", the words of the flag in a row.
fn open_placeholders(count: usize) -> String {
    let plural_count = u32::try_from(count).unwrap_or(u32::MAX);
    ngettext(
        "{count} open placeholder",
        "{count} open placeholders",
        plural_count,
    )
    .replace("{count}", &count.to_string())
}

/// The rows of a snapshot and which of them is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowModel {
    /// Rows in book order.
    pub(crate) rows: Vec<Row>,
    /// Index of the caret chapter's row, if it is in the list.
    pub(crate) selected: Option<usize>,
}

impl Snapshot {
    /// Builds the display rows and the selected index.
    pub(crate) fn rows(&self) -> RowModel {
        let rows = self
            .chapters
            .iter()
            .map(|chapter| {
                let (number, title) = match Shape::of(chapter.role.kind) {
                    Shape::Part => (None, chapter.title.clone()),
                    _ => chapter_label::list_columns(chapter.role, Some(&chapter.title)),
                };
                Row {
                    id: chapter.id,
                    role: chapter.role,
                    number,
                    title,
                    words: chapter.words,
                    note: chapter.note.clone(),
                    placeholders: chapter.placeholders,
                }
            })
            .collect();
        let selected = self.chapters.iter().position(|c| c.id == self.caret);
        RowModel { rows, selected }
    }
}

/// One edit to the list widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowEdit {
    /// The chapter has left the book.
    Remove(Uuid),
    /// A new chapter appears at index `at`.
    Insert {
        /// The row to build.
        row: Row,
        /// Its index in the list once inserted.
        at: usize,
    },
    /// An existing row moves to index `to`.
    Move {
        /// The chapter whose row moves.
        id: Uuid,
        /// The row's index after the move.
        to: usize,
    },
    /// An existing row shows new title or words.
    Update(Row),
}

/// The edits that turn the list showing `old` into the list showing `new`.
///
/// Rows whose chapter keeps its place and content get no edit, so the widgets
/// of unaffected rows are never rebuilt. Edits apply in the order returned;
/// each `Insert` and `Move` index refers to the list after the earlier edits.
pub(crate) fn reconcile(old: &[Row], new: &[Row]) -> Vec<RowEdit> {
    let old_by_id: HashMap<Uuid, &Row> = old.iter().map(|row| (row.id, row)).collect();
    let new_ids: std::collections::HashSet<Uuid> = new.iter().map(|row| row.id).collect();
    let mut edits = Vec::new();
    // The ids as the widget list holds them while the edits apply.
    let mut current: Vec<Uuid> = Vec::with_capacity(old.len());
    for row in old {
        if new_ids.contains(&row.id) {
            current.push(row.id);
        } else {
            edits.push(RowEdit::Remove(row.id));
        }
    }
    // Walk the target order once. At index i the list must already hold
    // new[i]: keep it, pull it forward from a later slot, or insert it.
    for (index, row) in new.iter().enumerate() {
        if current.get(index) != Some(&row.id) {
            match current.iter().position(|id| *id == row.id) {
                Some(from) => {
                    current.remove(from);
                    current.insert(index, row.id);
                    edits.push(RowEdit::Move {
                        id: row.id,
                        to: index,
                    });
                }
                None => {
                    current.insert(index, row.id);
                    edits.push(RowEdit::Insert {
                        row: row.clone(),
                        at: index,
                    });
                    continue;
                }
            }
        }
        if old_by_id
            .get(&row.id)
            .is_some_and(|previous| *previous != row)
        {
            edits.push(RowEdit::Update(row.clone()));
        }
    }
    edits
}

/// The move a drop asks for: the dragged chapter ends at the index of the row
/// it is dropped on. `None` when either row is unknown or both are the same.
pub(crate) fn plan_drop(rows: &[Row], dragged: Uuid, target: Uuid) -> Option<(Uuid, usize)> {
    if dragged == target {
        return None;
    }
    rows.iter().find(|row| row.id == dragged)?;
    let to = rows.iter().position(|row| row.id == target)?;
    Some((dragged, to))
}

/// Opens the short note of a chapter at a widget of the pane.
pub(crate) type OpenNote = Box<dyn Fn(Uuid, &gtk::Widget)>;

/// What the pane asks of its owner.
pub(crate) struct Callbacks {
    /// A row was activated: move the caret into this chapter.
    pub(crate) on_activate: Box<dyn Fn(Uuid)>,
    /// Move this chapter so it ends at this index (drag, menu or shortcut).
    pub(crate) on_move: Box<dyn Fn(Uuid, usize)>,
    /// The short note of this chapter was activated; the widget is its place.
    pub(crate) on_note: OpenNote,
    /// The "New chapter" row was activated.
    pub(crate) on_new_chapter: Box<dyn Fn()>,
}

/// The widgets of one row, kept so an update touches only its labels.
struct RowWidgets {
    row: gtk::ListBoxRow,
    /// The name of a Part and its title under it, on the whole row.
    part: gtk::Box,
    part_name: gtk::Label,
    part_title: gtk::Label,
    /// The other pages.
    page: gtk::Grid,
    number: gtk::Label,
    title: gtk::Label,
    words: gtk::Label,
    /// Shown while the chapter has open placeholders.
    flag: gtk::Image,
    note: gtk::Button,
    note_text: gtk::Label,
}

/// Shared pane state; every closure of the pane holds an `Rc` to it.
struct State {
    list: gtk::ListBox,
    callbacks: Callbacks,
    rows: RefCell<Vec<Row>>,
    widgets: RefCell<HashMap<Uuid, RowWidgets>>,
    /// The selected row is another one and was not brought into view yet.
    sought: Cell<bool>,
}

/// Gives `add` its menu, which stands over the pane and not over the page.
fn offer_pages(add: &adw::SplitButton, with_contents: bool) {
    add.set_menu_model(Some(&other_pages(with_contents)));
    if let Some(menu) = add.popover() {
        menu.set_halign(gtk::Align::End);
    }
}

/// Scrolls the pane to its selected row when that is `sought`, once GTK is done with
/// the layout. A row so new that it has no place yet stays sought: the scrolled
/// area reports it when it has grown.
fn bring_into_view(state: &Rc<State>) {
    let state = Rc::downgrade(state);
    glib::idle_add_local_once(move || {
        let Some(state) = state.upgrade().filter(|state| state.sought.get()) else {
            return;
        };
        let Some(row) = state.list.selected_row().filter(|row| row.height() > 0) else {
            return;
        };
        let viewport = row.ancestor(gtk::Viewport::static_type());
        if let Some(viewport) = viewport.and_downcast::<gtk::Viewport>() {
            viewport.scroll_to(&row, None);
        }
        state.sought.set(false);
    });
}

/// The BOOK pane. Cloning shares the same widgets and state.
#[derive(Clone)]
pub(crate) struct BookPane {
    root: gtk::Box,
    /// The chapters, there while nothing takes their place.
    own: gtk::Box,
    state: Rc<State>,
    row_menu: RowMenu,
    /// Adds a chapter; its menu has the other kinds of page.
    add: adw::SplitButton,
}

impl Drop for BookPane {
    fn drop(&mut self) {
        self.row_menu.leave();
    }
}

impl BookPane {
    /// Builds an empty pane. Call [`BookPane::refresh`] to fill it.
    pub(crate) fn new(callbacks: Callbacks) -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .activate_on_single_click(true)
            .build();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&gettext("Chapters"))]);

        let state = Rc::new(State {
            list: list.clone(),
            callbacks,
            rows: RefCell::new(Vec::new()),
            widgets: RefCell::new(HashMap::new()),
            sought: Cell::new(false),
        });

        let heading = style::pane_heading(&gettext("Book"));

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();

        scrolled.vadjustment().connect_changed({
            let state = Rc::downgrade(&state);
            move |_| {
                if let Some(state) = state.upgrade() {
                    if state.sought.get() {
                        bring_into_view(&state);
                    }
                }
            }
        });

        let new_chapter = style::add_split_row(
            &label_of("win.new-chapter"),
            &gettext("Add Another Kind of Page"),
        );
        new_chapter.set_widget_name("new-chapter");
        offer_pages(&new_chapter, true);

        let own = gtk::Box::new(gtk::Orientation::Vertical, 0);
        own.append(&heading);
        own.append(&scrolled);
        own.append(&new_chapter);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&own);

        let row_menu = RowMenu::new(list.upcast_ref());
        let pane = Self {
            root,
            own,
            state,
            row_menu,
            add: new_chapter.clone(),
        };
        new_chapter.connect_clicked({
            let state = Rc::downgrade(&pane.state);
            move |_| {
                if let Some(state) = state.upgrade() {
                    (state.callbacks.on_new_chapter)();
                }
            }
        });
        list.connect_row_activated({
            let state = Rc::downgrade(&pane.state);
            move |_, row| {
                if let Some(state) = state.upgrade() {
                    activate_row(&state, row);
                }
            }
        });
        pane.install_row_controls();
        pane
    }

    /// The row menu host: modules register their groups of the row menu here.
    pub(crate) fn row_menu_host(&self) -> &MenuHost {
        self.row_menu.host()
    }

    /// The widget to place in the sidebar.
    pub(crate) fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    /// Shows `widget` in place of the chapters, or the chapters again: a screenplay is
    /// one text, and the pane has its scenes.
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only a screenplay has something else to list")
    )]
    pub(crate) fn show_instead(&self, widget: Option<&gtk::Widget>) {
        if let Some(shown) = self.own.next_sibling() {
            self.root.remove(&shown);
        }
        if let Some(widget) = widget {
            self.root.append(widget);
        }
        self.own.set_visible(widget.is_none());
    }

    /// Shows `snapshot`: edits only the rows that changed and selects the
    /// caret's chapter.
    pub(crate) fn refresh(&self, snapshot: &Snapshot) {
        let model = snapshot.rows();
        let state = &self.state;
        let edits = reconcile(&state.rows.borrow(), &model.rows);
        let is_contents = |row: &Row| row.role.kind == ChapterKind::Contents;
        let had_contents = state.rows.borrow().iter().any(is_contents);
        let has_contents = model.rows.iter().any(is_contents);
        if had_contents != has_contents {
            offer_pages(&self.add, !has_contents);
        }
        for edit in edits {
            match edit {
                RowEdit::Remove(id) => {
                    if let Some(widgets) = state.widgets.borrow_mut().remove(&id) {
                        state.list.remove(&widgets.row);
                    }
                }
                RowEdit::Insert { row, at } => {
                    let widgets = build_row(&row, state);
                    state.list.insert(&widgets.row, at as i32);
                    state.widgets.borrow_mut().insert(row.id, widgets);
                }
                RowEdit::Move { id, to } => {
                    // The borrow ends here: grabbing the focus below runs signal
                    // handlers that may reach the widget map again.
                    let row = state.widgets.borrow().get(&id).map(|w| w.row.clone());
                    if let Some(row) = row {
                        // A ListBox cannot reparent a row in place: take it out
                        // and put it back at its new index. Taking it out drops
                        // the keyboard focus, so a key pressed right after a
                        // move (Shift+Ctrl+Up again) would be lost: give the
                        // focus back to the row that held it.
                        let held_focus = row.is_focus();
                        state.list.remove(&row);
                        state.list.insert(&row, to as i32);
                        if held_focus {
                            row.grab_focus();
                        }
                    }
                }
                RowEdit::Update(row) => {
                    if let Some(widgets) = state.widgets.borrow().get(&row.id) {
                        show_row(widgets, &row);
                    }
                }
            }
        }
        *state.rows.borrow_mut() = model.rows;
        match model
            .selected
            .and_then(|index| state.list.row_at_index(index as i32))
        {
            Some(row) if !row.is_selected() => {
                state.list.select_row(Some(&row));
                state.sought.set(true);
                bring_into_view(state);
            }
            Some(_) => {}
            None => state.list.unselect_all(),
        }
    }

    /// Installs the row menu gestures and the pane-scoped keyboard shortcuts.
    fn install_row_controls(&self) {
        let state = &self.state;
        // Secondary click and long press open the menu on the row under the
        // pointer; the empty area below the last row opens nothing.
        let click = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .build();
        click.connect_pressed({
            let (state, menu) = (Rc::downgrade(state), self.row_menu.clone());
            move |_, _, x, y| {
                if let Some(state) = state.upgrade() {
                    open_menu_at_pointer(&state, &menu, x, y);
                }
            }
        });
        state.list.add_controller(click);
        let long_press = gtk::GestureLongPress::new();
        long_press.connect_pressed({
            let (state, menu) = (Rc::downgrade(state), self.row_menu.clone());
            move |_, x, y| {
                if let Some(state) = state.upgrade() {
                    open_menu_at_pointer(&state, &menu, x, y);
                }
            }
        });
        state.list.add_controller(long_press);

        // Capture phase: the list's own Ctrl+Up and Ctrl+Down focus moves must
        // not win over the chapter moves while the pane has focus.
        let keys = gtk::ShortcutController::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        // The keys run the window actions of the shortcut table (M6D-21), so the key,
        // the menu entry and the command palette share one path and one sensitivity:
        // in the first chapter `win.move-chapter-up` is disabled and the key does nothing.
        for (trigger, action) in [
            ("<Primary><Shift>Up", "win.move-chapter-up"),
            ("<Primary><Shift>Down", "win.move-chapter-down"),
        ] {
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(trigger),
                Some(gtk::CallbackAction::new(move |widget, _| {
                    if let Err(error) = widget.activate_action(action, None) {
                        glib::g_warning!("stesura", "{action} is not available: {error}");
                    }
                    glib::Propagation::Stop
                })),
            ));
        }
        // Menu and Shift+F10 open the menu on the focused row, or on the
        // selected one when the focus is elsewhere in the list.
        let menu_key = gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10"),
            Some(gtk::CallbackAction::new({
                let (state, menu) = (Rc::downgrade(state), self.row_menu.clone());
                move |_, _| {
                    let Some(state) = state.upgrade() else {
                        return glib::Propagation::Proceed;
                    };
                    let row = state
                        .list
                        .focus_child()
                        .and_downcast::<gtk::ListBoxRow>()
                        .or_else(|| state.list.selected_row());
                    if let Some(row) = row {
                        open_menu_on_row(&state, &menu, &row, None);
                    }
                    glib::Propagation::Stop
                }
            })),
        );
        keys.add_shortcut(menu_key);
        state.list.add_controller(keys);
    }
}

/// The menu of the pages that "New Chapter" does not add. A book has one Contents.
fn other_pages(with_contents: bool) -> gio::Menu {
    page_menu::kinds_menu("win.add-page", |kind| {
        kind != ChapterKind::Chapter && (with_contents || kind != ChapterKind::Contents)
    })
}

/// Asks the owner to move the caret into the chapter of `row`: the path of a
/// click, of Enter, and of opening the row menu.
fn activate_row(state: &State, row: &gtk::ListBoxRow) {
    let chosen = state.rows.borrow().get(row.index() as usize).map(|r| r.id);
    if let Some(id) = chosen {
        (state.callbacks.on_activate)(id);
    }
}

/// Opens the row menu on the row at list point (`x`, `y`); nothing when the
/// point is on the empty area below the last row.
fn open_menu_at_pointer(state: &State, menu: &RowMenu, x: f64, y: f64) {
    if let Some(row) = state.list.row_at_y(y as i32) {
        open_menu_on_row(state, menu, &row, Some((x as i32, y as i32)));
    }
}

/// Activates `row` first, so the chapter actions act on it, then pops the
/// menu up at `point` (list coordinates), or at the row when there is none.
fn open_menu_on_row(
    state: &State,
    menu: &RowMenu,
    row: &gtk::ListBoxRow,
    point: Option<(i32, i32)>,
) {
    state.list.select_row(Some(row));
    activate_row(state, row);
    let rect = match point {
        Some((x, y)) => gdk::Rectangle::new(x, y, 1, 1),
        None => match row.compute_bounds(&state.list) {
            Some(bounds) => gdk::Rectangle::new(
                bounds.x() as i32,
                bounds.y() as i32,
                bounds.width() as i32,
                bounds.height() as i32,
            ),
            None => return,
        },
    };
    menu.popup_at(&rect);
}

/// Sets the labels of a row from its model.
fn show_row(widgets: &RowWidgets, row: &Row) {
    let shape = Shape::of(row.role.kind);
    widgets.part.set_visible(shape == Shape::Part);
    widgets.page.set_visible(shape != Shape::Part);
    widgets.part_name.set_label(&chapter_label::name(row.role));
    widgets.part_title.set_label(&row.title);
    widgets.part_title.set_visible(!row.title.is_empty());
    let number = row.number.map(|number| number.to_string());
    widgets.number.set_label(&number.unwrap_or_default());
    widgets.title.set_label(&row.title);
    widgets.words.set_label(&row.words.to_string());
    widgets.words.set_visible(shape == Shape::Story);
    widgets.note.set_visible(shape == Shape::Story);
    widgets.flag.set_visible(row.placeholders > 0);
    let flagged = open_placeholders(row.placeholders);
    widgets.flag.set_tooltip_text(Some(&flagged));
    show_note(widgets, row);
    widgets
        .row
        .update_property(&[gtk::accessible::Property::Label(&row.accessible_label())]);
}

/// Shows the short note of a row, or the prompt for one, which is in italics so
/// that it is not read as a note.
fn show_note(widgets: &RowWidgets, row: &Row) {
    let empty = row.note.is_empty();
    let prompt = gettext("What happens here…");
    let look = pango::AttrList::new();
    look.insert(pango::AttrInt::new_weight(pango::Weight::Normal));
    if empty {
        look.insert(pango::AttrInt::new_style(pango::Style::Italic));
    }
    let text = if empty { &prompt } else { &row.note };
    widgets.note_text.set_attributes(Some(&look));
    widgets.note_text.set_label(&text.replace('\n', " "));
    let name = chapter_label::sketch_name(&chapter_label::name(row.role));
    widgets.note.update_property(&[
        gtk::accessible::Property::Label(&name),
        gtk::accessible::Property::Description(text),
    ]);
}

/// The control under the title of a row that shows its short note and opens it.
fn note_button() -> (gtk::Button, gtk::Label) {
    let text = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .lines(NOTE_LINES)
        .ellipsize(pango::EllipsizeMode::End)
        .build();
    text.add_css_class("caption");
    text.add_css_class("dim-label");
    let button = gtk::Button::builder().child(&text).build();
    button.add_css_class("flat");
    (button, text)
}

/// The title of a Part, set like a title in a book (mockup 06).
fn part_title_look() -> pango::AttrList {
    let look = pango::AttrList::new();
    look.insert(pango::AttrString::new_family("Serif"));
    look.insert(pango::AttrInt::new_style(pango::Style::Italic));
    look.insert(pango::AttrInt::new_weight(pango::Weight::Normal));
    look
}

/// The two lines of the row of a Part.
fn part_lines() -> (gtk::Box, gtk::Label, gtk::Label) {
    let name = style::pane_heading("");
    // The heading of a pane has space around it; a row has its own.
    style::margin(&name, 0);
    let title = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::End)
        .build();
    title.set_attributes(Some(&part_title_look()));
    let lines = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .margin_top(PART_SPACE)
        .margin_bottom(ROW_PADDING)
        .build();
    lines.append(&name);
    lines.append(&title);
    (lines, name, title)
}

/// Builds one row with its drag source and drop target.
fn build_row(row: &Row, state: &Rc<State>) -> RowWidgets {
    let title = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let number = style::chapter_number();
    let words = gtk::Label::new(None);
    words.add_css_class("numeric");
    words.add_css_class("caption");
    words.add_css_class("dim-label");
    let flag = gtk::Image::from_icon_name("emoji-flags-symbolic");
    flag.add_css_class("warning");
    flag.set_margin_end(6);
    let (note, note_text) = note_button();
    // The start of the title lines up with the text of the note button under it.
    title.set_margin_start(NOTE_PADDING);
    let content = gtk::Grid::builder()
        .margin_top(ROW_PADDING)
        .margin_bottom(ROW_PADDING)
        .build();
    content.attach(&number, 0, 0, 1, 1);
    content.attach(&title, 1, 0, 1, 1);
    content.attach(&flag, 2, 0, 1, 1);
    content.attach(&words, 3, 0, 1, 1);
    content.attach(&note, 1, 1, 3, 1);
    let (part, part_name, part_title) = part_lines();
    let shapes = gtk::Box::new(gtk::Orientation::Vertical, 0);
    shapes.set_valign(gtk::Align::Center);
    shapes.append(&part);
    shapes.append(&content);
    let list_row = gtk::ListBoxRow::builder()
        .child(&shapes)
        .height_request(ROW_MIN_HEIGHT)
        .build();
    let widgets = RowWidgets {
        row: list_row,
        part,
        part_name,
        part_title,
        page: content,
        number,
        title,
        words,
        flag,
        note,
        note_text,
    };
    show_row(&widgets, row);

    let id = row.id;
    widgets.note.connect_clicked({
        let state = Rc::downgrade(state);
        move |note| {
            if let Some(state) = state.upgrade() {
                (state.callbacks.on_note)(id, note.upcast_ref());
            }
        }
    });
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .build();
    source.connect_prepare(move |_, _, _| {
        Some(gdk::ContentProvider::for_value(&id.to_string().to_value()))
    });
    widgets.row.add_controller(source);

    let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
    target.connect_drop({
        let state = Rc::downgrade(state);
        move |_, value, _, _| {
            let Some(state) = state.upgrade() else {
                return false;
            };
            let Ok(text) = value.get::<String>() else {
                return false;
            };
            let Ok(dragged) = Uuid::parse_str(&text) else {
                return false;
            };
            let plan = plan_drop(&state.rows.borrow(), dragged, id);
            match plan {
                Some((chapter, to)) => {
                    (state.callbacks.on_move)(chapter, to);
                    true
                }
                None => false,
            }
        }
    });
    widgets.row.add_controller(target);
    widgets
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_kind::page_roles;

    fn chapter(number: usize) -> PageRole {
        PageRole {
            kind: ChapterKind::Chapter,
            number: Some(number),
            is_alone: false,
        }
    }

    /// The chapters with the numbers of their places.
    fn numbered(mut chapters: Vec<Chapter>) -> Vec<Chapter> {
        for (index, page) in chapters.iter_mut().enumerate() {
            page.role = chapter(index + 1);
        }
        chapters
    }

    #[test]
    fn each_kind_of_page_has_the_row_it_needs() {
        let ids = ids();
        let mut book = snapshot(&ids, 0);
        let kinds = [
            ChapterKind::Dedication,
            ChapterKind::Part,
            ChapterKind::Prologue,
        ];
        for (page, role) in book.chapters.iter_mut().zip(page_roles(kinds, false)) {
            page.role = role;
            page.title.clear();
        }
        let rows = book.rows().rows;
        let titles: Vec<_> = rows.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(titles, ["Dedication", "", "Prologue"]);
        let spoken: Vec<_> = rows.iter().map(Row::accessible_label).collect();
        assert_eq!(spoken, ["Dedication", "Part I", "Prologue, 5 words"]);
    }

    fn snapshot(ids: &[Uuid], caret: usize) -> Snapshot {
        let rows = [("Arrival", 10), ("", 0), ("Middle", 5)];
        Snapshot {
            chapters: ids
                .iter()
                .zip(1..)
                .zip(rows)
                .map(|((id, number), (title, words))| Chapter {
                    id: *id,
                    role: chapter(number),
                    title: title.to_owned(),
                    words,
                    note: String::new(),
                    placeholders: 0,
                })
                .collect(),
            caret: ids[caret],
        }
    }

    fn ids() -> [Uuid; 3] {
        [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()]
    }

    #[test]
    fn rows_show_title_and_words_with_the_caret_chapter_selected() {
        let ids = ids();
        let model = snapshot(&ids, 1).rows();
        let texts: Vec<_> = model.rows.iter().map(Row::text).collect();
        assert_eq!(
            texts,
            [
                "1 Arrival \u{b7} 10",
                "Chapter 2 \u{b7} 0",
                "3 Middle \u{b7} 5"
            ]
        );
        assert_eq!(model.selected, Some(1));
    }

    #[test]
    fn reorder_moves_the_row_and_renumbers_the_rows_whose_number_changed() {
        let ids = ids();
        let old = snapshot(&ids, 0).rows().rows;
        let reordered = Snapshot {
            chapters: numbered(vec![
                snapshot(&ids, 0).chapters[1].clone(),
                snapshot(&ids, 0).chapters[0].clone(),
                snapshot(&ids, 0).chapters[2].clone(),
            ]),
            caret: ids[0],
        };
        let edits = reconcile(&old, &reordered.rows().rows);
        let relabelled = |id, place, number, title: &str, words| {
            RowEdit::Update(Row {
                id,
                role: chapter(place),
                number,
                title: title.to_owned(),
                words,
                note: String::new(),
                placeholders: 0,
            })
        };
        assert_eq!(
            edits,
            [
                RowEdit::Move { id: ids[1], to: 0 },
                relabelled(ids[1], 1, None, "Chapter 1", 0),
                relabelled(ids[0], 2, Some(2), "Arrival", 10),
            ]
        );
    }

    #[test]
    fn unchanged_snapshot_has_no_edits() {
        let ids = ids();
        let rows = snapshot(&ids, 0).rows().rows;
        assert!(reconcile(&rows, &rows).is_empty());
    }

    #[test]
    fn changed_words_update_one_row_and_new_chapter_inserts() {
        let ids = ids();
        let old = snapshot(&ids, 0).rows().rows;
        let mut next = snapshot(&ids, 0);
        next.chapters[2].words = 6;
        let fresh = Chapter {
            id: Uuid::new_v4(),
            role: chapter(4),
            title: "New".into(),
            words: 0,
            note: String::new(),
            placeholders: 0,
        };
        next.chapters.push(fresh.clone());
        let edits = reconcile(&old, &next.rows().rows);
        assert_eq!(edits.len(), 2);
        assert!(matches!(&edits[0], RowEdit::Update(row) if row.id == ids[2] && row.words == 6));
        assert!(matches!(&edits[1], RowEdit::Insert { row, at: 3 } if row.id == fresh.id));
    }

    #[test]
    fn a_changed_note_updates_its_row_alone() {
        let ids = ids();
        let old = snapshot(&ids, 0).rows().rows;
        let mut next = snapshot(&ids, 0);
        next.chapters[1].note = "Marta with the lantern.".to_owned();
        let edits = reconcile(&old, &next.rows().rows);
        assert_eq!(edits.len(), 1);
        assert!(matches!(&edits[0], RowEdit::Update(row) if row.id == ids[1]
            && row.note == "Marta with the lantern."));
    }

    #[test]
    fn a_row_says_how_many_placeholders_are_open() {
        let ids = ids();
        let mut book = snapshot(&ids, 0);
        assert_eq!(
            book.rows().rows[0].accessible_label(),
            "Chapter 1, Arrival, 10 words"
        );
        book.chapters[0].placeholders = 2;
        assert_eq!(
            book.rows().rows[0].accessible_label(),
            "Chapter 1, Arrival, 10 words, 2 open placeholders"
        );
    }

    #[test]
    fn removed_chapter_is_removed_and_the_rows_after_it_are_renumbered() {
        let ids = ids();
        let old = snapshot(&ids, 0).rows().rows;
        let mut next = snapshot(&ids, 0);
        next.chapters.remove(1);
        next.chapters = numbered(next.chapters);
        let edits = reconcile(&old, &next.rows().rows);
        assert_eq!(
            edits,
            [
                RowEdit::Remove(ids[1]),
                RowEdit::Update(Row {
                    id: ids[2],
                    role: chapter(2),
                    number: Some(2),
                    title: "Middle".to_owned(),
                    words: 5,
                    note: String::new(),
                    placeholders: 0,
                }),
            ]
        );
    }

    #[test]
    fn dragging_row_zero_onto_row_two_moves_to_index_two() {
        let ids = ids();
        let rows = snapshot(&ids, 0).rows().rows;
        assert_eq!(plan_drop(&rows, ids[0], ids[2]), Some((ids[0], 2)));
        assert_eq!(plan_drop(&rows, ids[2], ids[0]), Some((ids[2], 0)));
    }

    #[test]
    fn dropping_a_row_on_itself_or_an_unknown_row_does_nothing() {
        let ids = ids();
        let rows = snapshot(&ids, 0).rows().rows;
        assert_eq!(plan_drop(&rows, ids[1], ids[1]), None);
        assert_eq!(plan_drop(&rows, ids[1], Uuid::new_v4()), None);
        assert_eq!(plan_drop(&rows, Uuid::new_v4(), ids[1]), None);
    }

    #[test]
    fn rows_are_at_least_34_px_high() {
        const { assert!(ROW_MIN_HEIGHT >= 34) };
    }
}
