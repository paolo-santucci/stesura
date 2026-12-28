//! The scenes in the BOOK pane (SCR-05; mockups 77, 79 and 80): the title page, then each
//! scene with its number, its heading and its length. A row goes to its scene, and can be
//! dragged or moved with Shift+Ctrl+Up and Shift+Ctrl+Down.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};

use super::scene_name;
use super::tally::{Counted, Scene};
use crate::ui::book_pane::ROW_MIN_HEIGHT;
use crate::ui::style;

/// Lines of a heading that a row shows (mockup 77).
const HEADING_LINES: i32 = 2;
/// Space above and below the lines of a row, and between its columns.
const ROW_PADDING: i32 = 6;
const GAP: i32 = 6;
/// The group of the actions of the context menu.
const GROUP: &str = "scenes";

/// What the author asks for in the pane. Scenes are counted from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    TitlePage,
    Scene(usize),
    /// The scene `from` goes where the scene `to` is.
    Move {
        from: usize,
        to: usize,
    },
    NewScene,
}

type OnAsked = Rc<dyn Fn(Asked)>;

struct Row {
    row: gtk::ListBoxRow,
    number: gtk::Label,
    heading: gtk::Label,
    length: gtk::Label,
}

struct State {
    list: gtk::ListBox,
    rows: RefCell<Vec<Row>>,
    shown: RefCell<Vec<Scene>>,
    /// The scene of the caret, to be brought into view when it changes.
    current: Cell<Option<i32>>,
    on_asked: RefCell<Option<OnAsked>>,
}

/// The pane. It stands in the place of the chapters.
pub(super) struct ScenesPane {
    root: gtk::Box,
    state: Rc<State>,
    menu: gtk::PopoverMenu,
}

impl ScenesPane {
    /// An empty pane with `element` over the scenes.
    pub(super) fn new(element: &gtk::Widget) -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .activate_on_single_click(true)
            .build();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&gettext("Scenes"))]);
        list.set_widget_name("script-scenes");
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let new_scene = style::add_row(&pgettext("pane", "New Scene"));
        new_scene.set_widget_name("new-scene");
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .vexpand(true)
            .build();
        root.append(element);
        root.append(&style::pane_heading(&gettext("Scenes")));
        root.append(&scrolled);
        root.append(&new_scene);

        let state = Rc::new(State {
            list: list.clone(),
            rows: RefCell::new(vec![title_row()]),
            shown: RefCell::default(),
            current: Cell::new(None),
            on_asked: RefCell::new(None),
        });
        list.append(&state.rows.borrow()[0].row);
        let weak = Rc::downgrade(&state);
        new_scene.connect_clicked(move |_| ask(&weak, Asked::NewScene));
        let weak = Rc::downgrade(&state);
        list.connect_row_activated(move |_, row| ask(&weak, asked_of(row)));

        let menu = gtk::PopoverMenu::from_model(Some(&order_menu()));
        menu.set_has_arrow(false);
        menu.set_halign(gtk::Align::Start);
        menu.set_parent(&list);
        let pane = Self { root, state, menu };
        pane.connect_menu();
        pane.connect_keys();
        pane
    }

    pub(super) fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    /// Calls `on_asked` with what the author asks for.
    pub(super) fn connect_asked(&self, on_asked: impl Fn(Asked) + 'static) {
        self.state.on_asked.replace(Some(Rc::new(on_asked)));
    }

    /// Shows the scenes of `counted`. The row of the title page, or that of `scene`, is
    /// the selected one.
    pub(super) fn show(&self, counted: &Counted, on_title: bool, scene: Option<usize>) {
        let state = &self.state;
        if *state.shown.borrow() != counted.scenes {
            self.write(&counted.scenes);
            state.shown.replace(counted.scenes.clone());
        }
        let index = scene.and_then(|scene| i32::try_from(scene + 1).ok());
        let index = if on_title { Some(0) } else { index };
        if state.current.replace(index) == index
            && state.list.selected_row().map(|row| row.index()) == index
        {
            return;
        }
        let row = index.and_then(|index| state.list.row_at_index(index));
        state.list.select_row(row.as_ref());
        for (own, shown) in (0..).zip(&*state.rows.borrow()) {
            if Some(own) == index {
                shown.heading.add_css_class("heading");
            } else {
                shown.heading.remove_css_class("heading");
            }
        }
        if let Some(row) = row {
            bring_into_view(&row);
        }
    }

    /// Writes one row for each of `scenes` after that of the title page. The rows have
    /// the scenes of their places, so that a letter typed in a heading changes one label.
    fn write(&self, scenes: &[Scene]) {
        let state = &self.state;
        let mut rows = state.rows.borrow_mut();
        while rows.len() > scenes.len() + 1 {
            if let Some(gone) = rows.pop() {
                state.list.remove(&gone.row);
            }
        }
        while rows.len() < scenes.len() + 1 {
            let row = scene_row(&Rc::downgrade(state));
            state.list.append(&row.row);
            rows.push(row);
        }
        for (number, (scene, row)) in (1..).zip(scenes.iter().zip(&rows[1..])) {
            let name = scene_name(&scene.heading);
            row.number.set_label(&number.to_string());
            row.heading.set_label(&name);
            row.length.set_label(&scene.length.to_string());
            let spoken = pgettext(
                "a scene, spoken",
                "Scene {number}, {heading}, {length} pages",
            )
            .replace("{number}", &number.to_string())
            .replace("{heading}", &name)
            .replace("{length}", &scene.length.to_string());
            row.row
                .update_property(&[gtk::accessible::Property::Label(&spoken)]);
        }
    }

    /// The secondary button, a long press and the menu key open the menu on a scene.
    fn connect_menu(&self) {
        let actions = gio::SimpleActionGroup::new();
        for (name, step) in [("move-up", -1), ("move-down", 1)] {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(&self.state);
            action.connect_activate(move |_, _| {
                move_current(&weak, step);
            });
            actions.add_action(&action);
        }
        self.state.list.insert_action_group(GROUP, Some(&actions));
        let open = {
            let (weak, menu) = (Rc::downgrade(&self.state), self.menu.downgrade());
            move |x: f64, y: f64| {
                let (Some(state), Some(menu)) = (weak.upgrade(), menu.upgrade()) else {
                    return;
                };
                let row = state.list.row_at_y(y as i32);
                if let Some(row) = row.filter(|row| row.index() > 0) {
                    row.grab_focus();
                    menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
                    menu.popup();
                }
            }
        };
        let click = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .build();
        let pressed = open.clone();
        click.connect_pressed(move |_, _, x, y| pressed(x, y));
        self.state.list.add_controller(click);
        let long_press = gtk::GestureLongPress::new();
        let pressed = open.clone();
        long_press.connect_pressed(move |_, x, y| pressed(x, y));
        self.state.list.add_controller(long_press);
        let keys = gtk::ShortcutController::new();
        let weak = Rc::downgrade(&self.state);
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10"),
            Some(gtk::CallbackAction::new(move |_, _| {
                let state = weak.upgrade();
                let row = state.as_ref().and_then(|state| focused(state));
                let bounds = row.zip(state).and_then(|(row, state)| {
                    let bounds = row.compute_bounds(&state.list)?;
                    Some((bounds.x(), bounds.y() + bounds.height() / 2.0))
                });
                if let Some((x, y)) = bounds {
                    open(f64::from(x), f64::from(y));
                }
                glib::Propagation::Stop
            })),
        ));
        self.state.list.add_controller(keys);
    }

    /// Shift+Ctrl+Up and Shift+Ctrl+Down move the scene, as they move a chapter.
    fn connect_keys(&self) {
        let keys = gtk::ShortcutController::new();
        // Before the list, which has a meaning of its own for Ctrl+Up.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        for (trigger, step) in [("<Primary><Shift>Up", -1), ("<Primary><Shift>Down", 1)] {
            let weak = Rc::downgrade(&self.state);
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(trigger),
                Some(gtk::CallbackAction::new(move |_, _| {
                    move_current(&weak, step);
                    glib::Propagation::Stop
                })),
            ));
        }
        self.state.list.add_controller(keys);
    }
}

impl Drop for ScenesPane {
    fn drop(&mut self) {
        self.menu.unparent();
    }
}

fn order_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    for (label, action) in [
        (gettext("Move Up"), "move-up"),
        (gettext("Move Down"), "move-down"),
    ] {
        menu.append(Some(&label), Some(&format!("{GROUP}.{action}")));
    }
    menu
}

/// Tells the owner, with nothing of the pane borrowed.
fn ask(state: &Weak<State>, asked: Asked) {
    let listener = state
        .upgrade()
        .and_then(|state| state.on_asked.borrow().clone());
    if let Some(listener) = listener {
        listener(asked);
    }
}

fn asked_of(row: &gtk::ListBoxRow) -> Asked {
    match usize::try_from(row.index() - 1) {
        Ok(scene) => Asked::Scene(scene),
        Err(_) => Asked::TitlePage,
    }
}

/// The row with the focus, or the selected one.
fn focused(state: &State) -> Option<gtk::ListBoxRow> {
    let row = state.list.focus_child().and_downcast::<gtk::ListBoxRow>();
    row.or_else(|| state.list.selected_row())
}

/// The move that takes the scene `from` of `count` by `step` places; `None` past an end.
fn step_of(from: usize, step: isize, count: usize) -> Option<Asked> {
    let to = from.checked_add_signed(step).filter(|to| *to < count)?;
    Some(Asked::Move { from, to })
}

/// Moves the scene of the row with the focus, which keeps the focus.
fn move_current(weak: &Weak<State>, step: isize) {
    let Some(state) = weak.upgrade() else {
        return;
    };
    let row = focused(&state);
    let from = row.and_then(|row| usize::try_from(row.index() - 1).ok());
    let count = state.shown.borrow().len();
    let Some(asked) = from.and_then(|from| step_of(from, step, count)) else {
        return;
    };
    ask(weak, asked);
    if let Asked::Move { to, .. } = asked {
        let row = i32::try_from(to + 1).ok();
        if let Some(row) = row.and_then(|row| state.list.row_at_index(row)) {
            row.grab_focus();
        }
    }
}

/// Scrolls the pane to `row` once GTK is done with the layout.
fn bring_into_view(row: &gtk::ListBoxRow) {
    let row = row.downgrade();
    glib::idle_add_local_once(move || {
        let Some(row) = row.upgrade().filter(|row| row.height() > 0) else {
            return;
        };
        let viewport = row.ancestor(gtk::Viewport::static_type());
        if let Some(viewport) = viewport.and_downcast::<gtk::Viewport>() {
            viewport.scroll_to(&row, None);
        }
    });
}

fn empty_row() -> Row {
    let number = style::chapter_number();
    number.set_valign(gtk::Align::Start);
    let heading = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .lines(HEADING_LINES)
        .ellipsize(pango::EllipsizeMode::End)
        .build();
    let length = gtk::Label::builder().valign(gtk::Align::Start).build();
    for class in ["numeric", "caption", "dim-label"] {
        length.add_css_class(class);
    }
    let content = gtk::Box::builder()
        .spacing(GAP)
        .margin_top(ROW_PADDING)
        .margin_bottom(ROW_PADDING)
        .valign(gtk::Align::Center)
        .build();
    content.append(&number);
    content.append(&heading);
    content.append(&length);
    let row = gtk::ListBoxRow::builder()
        .child(&content)
        .height_request(ROW_MIN_HEIGHT)
        .build();
    Row {
        row,
        number,
        heading,
        length,
    }
}

/// The row of the title page, which has no number and no length and does not move.
fn title_row() -> Row {
    let row = empty_row();
    row.heading.set_label(&gettext("Title Page"));
    row
}

fn scene_row(state: &Weak<State>) -> Row {
    let row = empty_row();
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .build();
    let own = row.row.downgrade();
    source.connect_prepare(move |_, _, _| {
        let index = u32::try_from(own.upgrade()?.index() - 1).ok()?;
        Some(gdk::ContentProvider::for_value(&index.to_value()))
    });
    row.row.add_controller(source);
    let target = gtk::DropTarget::new(glib::Type::U32, gdk::DragAction::MOVE);
    let (own, weak) = (row.row.downgrade(), state.clone());
    target.connect_drop(move |_, value, _, _| {
        let to = own
            .upgrade()
            .and_then(|own| usize::try_from(own.index() - 1).ok());
        let from = value.get::<u32>().ok();
        let from = from.and_then(|from| usize::try_from(from).ok());
        match (from, to) {
            (Some(from), Some(to)) if from != to => {
                // After the drop has ended, which the change of the rows would break.
                let weak = weak.clone();
                glib::idle_add_local_once(move || ask(&weak, Asked::Move { from, to }));
                true
            }
            _ => false,
        }
    });
    row.row.add_controller(target);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_does_not_move_past_either_end() {
        assert_eq!(step_of(0, -1, 3), None);
        assert_eq!(step_of(2, 1, 3), None);
        assert_eq!(step_of(1, 1, 3), Some(Asked::Move { from: 1, to: 2 }));
        assert_eq!(step_of(1, -1, 3), Some(Asked::Move { from: 1, to: 0 }));
    }
}
