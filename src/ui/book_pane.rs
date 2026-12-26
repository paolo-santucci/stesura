//! BOOK side pane: the chapter list.
//!
//! The pane is a `.navigation-sidebar` list with one row per chapter (title and
//! word count), the caret's chapter selected, and a flat "New chapter" row at
//! the bottom (bible 6.3). Rows reorder by drag and drop, by the "Move Up" and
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
use super::style;
use gettextrs::{gettext, ngettext};
use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use row_menu::RowMenu;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use uuid::Uuid;

/// Minimum row height in pixels (bible 6.3: pane rows are at least 34 px).
pub(crate) const ROW_MIN_HEIGHT: i32 = 34;

/// Lines of the short note that a row shows.
const NOTE_LINES: i32 = 2;
/// Side padding of a libadwaita button with text, the note's own indent.
const NOTE_PADDING: i32 = 17;
/// Space above and below the lines of a row.
const ROW_PADDING: i32 = 4;

/// One chapter as the pane is told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chapter {
    /// Stable chapter identity.
    pub(crate) id: Uuid,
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
    /// The number of the chapter, from 1, shown in its own column.
    pub(crate) number: usize,
    /// Shown title, or "Untitled chapter" for an empty one.
    pub(crate) title: String,
    /// Words in the chapter.
    pub(crate) words: usize,
    /// The short note; empty when there is none.
    pub(crate) note: String,
    /// Open placeholders in the chapter.
    pub(crate) placeholders: usize,
}

impl Row {
    /// The row as one line, "number title · words".
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        format!("{} {} \u{b7} {}", self.number, self.title, self.words)
    }

    /// The spoken form of the row, "Chapter 3, title, N words".
    fn accessible_label(&self) -> String {
        let plural_count = u32::try_from(self.words).unwrap_or(u32::MAX);
        let count = ngettext("{count} word", "{count} words", plural_count)
            .replace("{count}", &self.words.to_string());
        let mut parts = vec![
            chapter_label::numbered(self.number),
            self.title.clone(),
            count,
        ];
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
            .enumerate()
            .map(|(index, chapter)| Row {
                id: chapter.id,
                number: index + 1,
                title: chapter_label::list_title(Some(&chapter.title)),
                words: chapter.words,
                note: chapter.note.clone(),
                placeholders: chapter.placeholders,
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
}

/// The BOOK pane. Cloning shares the same widgets and state.
#[derive(Clone)]
pub(crate) struct BookPane {
    root: gtk::Box,
    state: Rc<State>,
    row_menu: RowMenu,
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
        });

        let heading = style::pane_heading(&gettext("Book"));

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();

        let new_chapter = style::add_row(&label_of("win.new-chapter"));
        new_chapter.set_widget_name("new-chapter");

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&heading);
        root.append(&scrolled);
        root.append(&new_chapter);

        let row_menu = RowMenu::new(list.upcast_ref());
        let pane = Self {
            root,
            state,
            row_menu,
        };
        new_chapter.connect_clicked({
            let state = pane.state.clone();
            move |_| (state.callbacks.on_new_chapter)()
        });
        list.connect_row_activated({
            let state = pane.state.clone();
            move |_, row| activate_row(&state, row)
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

    /// Shows `snapshot`: edits only the rows that changed and selects the
    /// caret's chapter.
    pub(crate) fn refresh(&self, snapshot: &Snapshot) {
        let model = snapshot.rows();
        let state = &self.state;
        let edits = reconcile(&state.rows.borrow(), &model.rows);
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
            Some(row) => state.list.select_row(Some(&row)),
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
            let (state, menu) = (state.clone(), self.row_menu.clone());
            move |_, _, x, y| open_menu_at_pointer(&state, &menu, x, y)
        });
        state.list.add_controller(click);
        let long_press = gtk::GestureLongPress::new();
        long_press.connect_pressed({
            let (state, menu) = (state.clone(), self.row_menu.clone());
            move |_, x, y| open_menu_at_pointer(&state, &menu, x, y)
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
                let (state, menu) = (state.clone(), self.row_menu.clone());
                move |_, _| {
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
    widgets.number.set_label(&row.number.to_string());
    widgets.title.set_label(&row.title);
    widgets.words.set_label(&row.words.to_string());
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
    let name = chapter_label::sketch_name(&chapter_label::numbered(row.number));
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
    let list_row = gtk::ListBoxRow::builder()
        .child(&content)
        .height_request(ROW_MIN_HEIGHT)
        .build();
    let widgets = RowWidgets {
        row: list_row,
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
        let state = state.clone();
        move |_, value, _, _| {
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

    fn snapshot(ids: &[Uuid], caret: usize) -> Snapshot {
        let rows = [("Arrival", 10), ("", 0), ("Middle", 5)];
        Snapshot {
            chapters: ids
                .iter()
                .zip(rows)
                .map(|(id, (title, words))| Chapter {
                    id: *id,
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
                "2 Untitled chapter \u{b7} 0",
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
            chapters: vec![
                snapshot(&ids, 0).chapters[1].clone(),
                snapshot(&ids, 0).chapters[0].clone(),
                snapshot(&ids, 0).chapters[2].clone(),
            ],
            caret: ids[0],
        };
        let edits = reconcile(&old, &reordered.rows().rows);
        let relabelled = |id, number, title: &str, words| {
            RowEdit::Update(Row {
                id,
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
                relabelled(ids[1], 1, "Untitled chapter", 0),
                relabelled(ids[0], 2, "Arrival", 10),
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
        let edits = reconcile(&old, &next.rows().rows);
        assert_eq!(
            edits,
            [
                RowEdit::Remove(ids[1]),
                RowEdit::Update(Row {
                    id: ids[2],
                    number: 2,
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
