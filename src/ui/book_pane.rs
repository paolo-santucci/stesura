//! BOOK side pane: the chapter list.
//!
//! The pane is a `.navigation-sidebar` list with one row per chapter (title and
//! word count), the caret's chapter selected, and a flat "New chapter" row at
//! the bottom (bible 6.3). Rows reorder by drag and drop, by the "Move up" and
//! "Move down" menu entries, and by Shift+Ctrl+Up and Shift+Ctrl+Down while
//! the list has focus (FR-31 to FR-33, FR-46).
//!
//! The decision logic is plain data: [`Snapshot`] to [`RowModel`],
//! [`reconcile`] for the minimal list edits, [`plan_drop`] and
//! [`step_target`] for reordering. The widget only applies those results. The
//! pane reads no other module's widgets: the window feeds it a [`Snapshot`]
//! and receives intents through [`Callbacks`].

use super::chapter_label;
use gettextrs::{gettext, ngettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use uuid::Uuid;

/// Minimum row height in pixels (bible 6.3: pane rows are at least 34 px).
pub(crate) const ROW_MIN_HEIGHT: i32 = 34;

/// One chapter as the pane is told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chapter {
    /// Stable chapter identity.
    pub(crate) id: Uuid,
    /// The stored title; empty for an untitled chapter.
    pub(crate) title: String,
    /// Words in the chapter.
    pub(crate) words: usize,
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
    /// Shown label: "1 - Title", or "Chapter 1" for an empty title.
    pub(crate) title: String,
    /// Words in the chapter.
    pub(crate) words: usize,
}

impl Row {
    /// The row as one line, "title · words".
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        format!("{} \u{b7} {}", self.title, self.words)
    }

    /// The spoken form of the row, "title, N words".
    fn accessible_label(&self) -> String {
        let plural_count = u32::try_from(self.words).unwrap_or(u32::MAX);
        let count = ngettext("{count} word", "{count} words", plural_count)
            .replace("{count}", &self.words.to_string());
        format!("{}, {count}", self.title)
    }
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
                title: chapter_label::list_label(index + 1, Some(&chapter.title)),
                words: chapter.words,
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

/// Direction of a one-step move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Towards the start of the book.
    Up,
    /// Towards the end of the book.
    Down,
}

/// The index a chapter at `index` of `len` reaches with one step, or `None`
/// at the first row going up and at the last row going down.
pub(crate) fn step_target(index: usize, len: usize, step: Step) -> Option<usize> {
    match step {
        Step::Up => index.checked_sub(1),
        Step::Down => Some(index + 1).filter(|next| *next < len),
    }
}

/// What the pane asks of its owner.
pub(crate) struct Callbacks {
    /// A row was activated: move the caret into this chapter.
    pub(crate) on_activate: Box<dyn Fn(Uuid)>,
    /// Move this chapter so it ends at this index (drag, menu or shortcut).
    pub(crate) on_move: Box<dyn Fn(Uuid, usize)>,
    /// The "New chapter" row was activated.
    pub(crate) on_new_chapter: Box<dyn Fn()>,
}

/// The widgets of one row, kept so an update touches only its labels.
struct RowWidgets {
    row: gtk::ListBoxRow,
    title: gtk::Label,
    words: gtk::Label,
}

/// Shared pane state; every closure of the pane holds an `Rc` to it.
struct State {
    list: gtk::ListBox,
    callbacks: Callbacks,
    rows: RefCell<Vec<Row>>,
    widgets: RefCell<HashMap<Uuid, RowWidgets>>,
    caret: Cell<Option<Uuid>>,
    move_up: gio::SimpleAction,
    move_down: gio::SimpleAction,
}

/// The BOOK pane. Cloning shares the same widgets and state.
#[derive(Clone)]
pub(crate) struct BookPane {
    root: gtk::Box,
    state: Rc<State>,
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

        let move_up = gio::SimpleAction::new("move-up", None);
        let move_down = gio::SimpleAction::new("move-down", None);
        let state = Rc::new(State {
            list: list.clone(),
            callbacks,
            rows: RefCell::new(Vec::new()),
            widgets: RefCell::new(HashMap::new()),
            caret: Cell::new(None),
            move_up: move_up.clone(),
            move_down: move_down.clone(),
        });

        let heading = gtk::Label::builder()
            .label(gettext("Book"))
            .xalign(0.0)
            .margin_start(12)
            .margin_top(18)
            .margin_bottom(6)
            .build();
        heading.add_css_class("heading");

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();

        let new_chapter = gtk::Button::builder()
            .child(
                &adw::ButtonContent::builder()
                    .icon_name("list-add-symbolic")
                    .label(gettext("New chapter"))
                    .halign(gtk::Align::Start)
                    .build(),
            )
            .height_request(ROW_MIN_HEIGHT)
            .build();
        new_chapter.add_css_class("flat");

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&heading);
        root.append(&scrolled);
        root.append(&new_chapter);

        let pane = Self { root, state };
        new_chapter.connect_clicked({
            let state = pane.state.clone();
            move |_| (state.callbacks.on_new_chapter)()
        });
        list.connect_row_activated({
            let state = pane.state.clone();
            move |_, row| {
                let chosen = state.rows.borrow().get(row.index() as usize).map(|r| r.id);
                if let Some(id) = chosen {
                    (state.callbacks.on_activate)(id);
                }
            }
        });
        pane.install_reorder_controls(&move_up, &move_down);
        pane.set_move_sensitivity();
        pane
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
        state.caret.set(
            snapshot
                .chapters
                .get(model.selected.unwrap_or(usize::MAX))
                .map(|c| c.id),
        );
        match model
            .selected
            .and_then(|index| state.list.row_at_index(index as i32))
        {
            Some(row) => state.list.select_row(Some(&row)),
            None => state.list.unselect_all(),
        }
        self.set_move_sensitivity();
    }

    /// Enables "Move up" and "Move down" only where the caret chapter can move.
    fn set_move_sensitivity(&self) {
        let state = &self.state;
        let rows = state.rows.borrow();
        let index = state
            .caret
            .get()
            .and_then(|caret| rows.iter().position(|row| row.id == caret));
        let can = |step| {
            index
                .and_then(|i| step_target(i, rows.len(), step))
                .is_some()
        };
        state.move_up.set_enabled(can(Step::Up));
        state.move_down.set_enabled(can(Step::Down));
    }

    /// Asks the owner to move the caret chapter one step.
    fn move_caret_chapter(state: &State, step: Step) {
        let target = {
            let rows = state.rows.borrow();
            let caret = state.caret.get();
            caret
                .and_then(|id| rows.iter().position(|row| row.id == id))
                .and_then(|index| step_target(index, rows.len(), step))
                .zip(caret)
        };
        if let Some((to, id)) = target {
            (state.callbacks.on_move)(id, to);
        }
    }

    /// Installs the menu, its actions and the pane-scoped keyboard shortcuts.
    fn install_reorder_controls(&self, move_up: &gio::SimpleAction, move_down: &gio::SimpleAction) {
        let state = &self.state;
        move_up.connect_activate({
            let state = state.clone();
            move |_, _| Self::move_caret_chapter(&state, Step::Up)
        });
        move_down.connect_activate({
            let state = state.clone();
            move |_, _| Self::move_caret_chapter(&state, Step::Down)
        });
        let group = gio::SimpleActionGroup::new();
        group.add_action(move_up);
        group.add_action(move_down);
        self.root.insert_action_group("book", Some(&group));

        let menu = gio::Menu::new();
        menu.append(Some(&gettext("Move up")), Some("book.move-up"));
        menu.append(Some(&gettext("Move down")), Some("book.move-down"));
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        popover.set_parent(&self.root);
        popover.set_has_arrow(false);
        self.root.connect_destroy({
            let popover = popover.clone();
            move |_| popover.unparent()
        });

        let click = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .build();
        click.connect_pressed({
            let popover = popover.clone();
            let root = self.root.clone();
            move |_, _, x, y| {
                if let Some((px, py)) = state_point(&root, x, y) {
                    popover.set_pointing_to(Some(&gdk::Rectangle::new(px, py, 1, 1)));
                }
                popover.popup();
            }
        });
        state.list.add_controller(click);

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
        let menu_key = gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10"),
            Some(gtk::CallbackAction::new(move |_, _| {
                popover.popup();
                glib::Propagation::Stop
            })),
        );
        keys.add_shortcut(menu_key);
        state.list.add_controller(keys);
    }
}

/// Translates a point of the list into the pane root's coordinates.
fn state_point(root: &gtk::Box, x: f64, y: f64) -> Option<(i32, i32)> {
    let point = gtk::graphene::Point::new(x as f32, y as f32);
    // The click sits on the list inside the root; the pane has one child
    // scrolled window, so compute against the root through its first descendant.
    let list = root.first_child()?.next_sibling()?.first_child()?;
    let mapped = list.compute_point(root, &point)?;
    Some((mapped.x() as i32, mapped.y() as i32))
}

/// Sets the labels of a row from its model.
fn show_row(widgets: &RowWidgets, row: &Row) {
    widgets.title.set_label(&row.title);
    widgets.words.set_label(&row.words.to_string());
    widgets
        .row
        .update_property(&[gtk::accessible::Property::Label(&row.accessible_label())]);
}

/// Builds one row with its drag source and drop target.
fn build_row(row: &Row, state: &Rc<State>) -> RowWidgets {
    let title = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let words = gtk::Label::new(None);
    words.add_css_class("numeric");
    words.add_css_class("caption");
    words.add_css_class("dim-label");
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    content.append(&title);
    content.append(&words);
    let list_row = gtk::ListBoxRow::builder()
        .child(&content)
        .height_request(ROW_MIN_HEIGHT)
        .build();
    let widgets = RowWidgets {
        row: list_row,
        title,
        words,
    };
    show_row(&widgets, row);

    let id = row.id;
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
                "1 - Arrival \u{b7} 10",
                "Chapter 2 \u{b7} 0",
                "3 - Middle \u{b7} 5"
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
        let relabelled = |id, title: &str, words| {
            RowEdit::Update(Row {
                id,
                title: title.to_owned(),
                words,
            })
        };
        assert_eq!(
            edits,
            [
                RowEdit::Move { id: ids[1], to: 0 },
                relabelled(ids[1], "Chapter 1", 0),
                relabelled(ids[0], "2 - Arrival", 10),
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
        };
        next.chapters.push(fresh.clone());
        let edits = reconcile(&old, &next.rows().rows);
        assert_eq!(edits.len(), 2);
        assert!(matches!(&edits[0], RowEdit::Update(row) if row.id == ids[2] && row.words == 6));
        assert!(matches!(&edits[1], RowEdit::Insert { row, at: 3 } if row.id == fresh.id));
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
                    title: "2 - Middle".to_owned(),
                    words: 5,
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
    fn neighbour_target_stops_at_both_ends() {
        assert_eq!(step_target(0, 3, Step::Up), None);
        assert_eq!(step_target(1, 3, Step::Up), Some(0));
        assert_eq!(step_target(1, 3, Step::Down), Some(2));
        assert_eq!(step_target(2, 3, Step::Down), None);
    }

    #[test]
    fn rows_are_at_least_34_px_high() {
        const { assert!(ROW_MIN_HEIGHT >= 34) };
    }
}
