//! Window actions for panes, regions, chapter jumps, zoom, Go to and the
//! dimmed periphery (FR-27, FR-48 to FR-51, FR-54, FR-55, FR-57, FR-58).
//!
//! The module has two layers. The decisions are pure and tested without GTK:
//! the region cycle ([step_region]), the chapter jump ([chapter_jump]), the
//! zoom ladder ([zoom_in], [zoom_out]), the excursion slot ([ExcursionSlot]),
//! the key classifier ([key_effect]) and the injected-clock periphery
//! ([Periphery]). The widget layer ([NavigationActions]) only applies them.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gtk::glib::translate::IntoGlib;
use gtk::{gdk, gio, glib};
use stesura_core::features::FeatureRegistry;
use stesura_core::manuscript::Position;
use stesura_core::page_kind::PageRole;
use uuid::Uuid;

use super::accelerators::{page_shortcuts, Scope, Section, SHORTCUTS};
use super::app_actions;
use super::before_input;
use super::book_editor::BookEditor;
use super::caret_memory::{self, CaretMemory, Fit, Snapshot};
use super::chrome_dimming::{ChromeDimming, DimPolicy, Look};
use super::go_to::{Choice, GoToPopover};
use super::go_to_place::GoToPlace;
use super::key_caps::KeyGroup;
use super::look;
use super::page_place;
use super::page_theme::{clamp_zoom, ZOOM_DEFAULT, ZOOM_MAX, ZOOM_MIN};
use super::shortcuts_dialog::{self, ExtraShortcut};
use super::smoke::keyboard::{report, Line};
use super::structure_face;
use super::structure_keys;

/// Reads the places Go to lists after the chapters.
type PlaceSource = Rc<dyn Fn() -> Vec<GoToPlace>>;

/// Zoom change of one Ctrl+plus or Ctrl+minus press: one eighth, so eight
/// presses cross the whole 100 % to 200 % range and the steps stay exact in
/// binary floating point.
pub(super) const ZOOM_STEP: f64 = 0.125;

/// The places F6 visits, in bible 6.1 order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Region {
    Page,
    CornerStatus,
    Book,
    Margin,
    HeaderBar,
}

/// The cycle of F6, first to last. After the last the cycle returns to the page.
const REGION_ORDER: [Region; 5] = [
    Region::Page,
    Region::CornerStatus,
    Region::Book,
    Region::Margin,
    Region::HeaderBar,
];

/// Which panes are open. The page, the corner status and the header bar are
/// always present.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct OpenPanes {
    pub(super) book: bool,
    pub(super) margin: bool,
}

impl OpenPanes {
    fn includes(self, region: Region) -> bool {
        match region {
            Region::Book => self.book,
            Region::Margin => self.margin,
            Region::Page | Region::CornerStatus | Region::HeaderBar => true,
        }
    }
}

/// The region after (or, with `forward` false, before) `current`, skipping
/// closed panes. The page is always open, so the walk ends within one lap.
pub(super) fn step_region(current: Region, open: OpenPanes, forward: bool) -> Region {
    let count = REGION_ORDER.len();
    let position = REGION_ORDER
        .iter()
        .position(|region| *region == current)
        .unwrap_or(0);
    for distance in 1..=count {
        let index = if forward {
            (position + distance) % count
        } else {
            (position + count - distance % count) % count
        };
        let candidate = REGION_ORDER[index];
        if open.includes(candidate) {
            return candidate;
        }
    }
    Region::Page
}

/// The way of a chapter jump.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Direction {
    Previous,
    Next,
}

/// The chapter a jump from `current` lands on, or `None` at the first or last
/// chapter (the action is insensitive there) or when `current` is unknown.
pub(super) fn chapter_jump(order: &[Uuid], current: Uuid, direction: Direction) -> Option<Uuid> {
    let position = order.iter().position(|id| *id == current)?;
    match direction {
        Direction::Previous => position.checked_sub(1).map(|index| order[index]),
        Direction::Next => order.get(position + 1).copied(),
    }
}

/// The start of the scene a jump from the character `at` lands on. `starts` are those of
/// the scenes, in reading order. From the title page the next one is the first.
fn scene_jump(starts: &[usize], at: usize, direction: Direction) -> Option<usize> {
    match direction {
        Direction::Next => starts.iter().copied().find(|start| *start > at),
        Direction::Previous => {
            let own = starts.iter().rposition(|start| *start <= at)?;
            own.checked_sub(1).map(|index| starts[index])
        }
    }
}

/// The zoom one Ctrl+plus press gives, at most 200 %.
pub(super) fn zoom_in(zoom: f64) -> f64 {
    clamp_zoom(zoom + ZOOM_STEP)
}

/// The zoom one Ctrl+minus press gives, at least 50 %.
pub(super) fn zoom_out(zoom: f64) -> f64 {
    clamp_zoom(zoom - ZOOM_STEP)
}

/// Whether `win.zoom-in` is sensitive at `zoom`.
pub(super) fn can_zoom_in(zoom: f64) -> bool {
    zoom < ZOOM_MAX
}

/// Whether `win.zoom-out` is sensitive at `zoom`.
pub(super) fn can_zoom_out(zoom: f64) -> bool {
    zoom > ZOOM_MIN
}

/// How an excursion ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Outcome {
    /// Dismissed without a choice: the caret goes back where it was.
    Dismissed,
    /// The author chose a destination: the caret stays where that put it.
    Jumped,
}

/// The state held while a popover, menu or dialog is open (FR-50). It is
/// generic over what is remembered so the rule is testable without widgets.
#[derive(Debug)]
pub(super) struct ExcursionSlot<T: Copy> {
    held: Cell<Option<T>>,
}

impl<T: Copy> Default for ExcursionSlot<T> {
    fn default() -> Self {
        ExcursionSlot {
            held: Cell::new(None),
        }
    }
}

impl<T: Copy> ExcursionSlot<T> {
    /// Remembers `state`. An excursion inside an excursion (a menu that opens a
    /// dialog) keeps the first state, the one the author left from.
    pub(super) fn begin(&self, state: T) {
        if self.held.get().is_none() {
            self.held.set(Some(state));
        }
    }

    /// Ends the excursion. Returns the state to put back when it was
    /// [Outcome::Dismissed]; a second call returns `None`.
    pub(super) fn finish(&self, outcome: Outcome) -> Option<T> {
        let held = self.held.take();
        match outcome {
            Outcome::Dismissed => held,
            Outcome::Jumped => None,
        }
    }
}

/// What a key press means for the dimmed periphery.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum KeyEffect {
    /// A character key: counts as typing.
    Typing,
    /// A shortcut or function key: restores the chrome at once.
    Shortcut,
    /// A modifier on its own: changes nothing.
    Ignored,
}

/// Classifies a key press. `command` is true when Ctrl or Alt is held.
pub(super) fn key_effect(modifier_only: bool, command: bool, function_key: bool) -> KeyEffect {
    if modifier_only {
        return KeyEffect::Ignored;
    }
    if command || function_key {
        return KeyEffect::Shortcut;
    }
    KeyEffect::Typing
}

/// The dimmed periphery with its clock injected, so the 1.5 s rule is tested
/// without waiting. The cell is borrowed inside one method at a time.
pub(super) struct Periphery {
    dimming: RefCell<ChromeDimming>,
    clock: Rc<dyn Fn() -> Duration>,
}

impl Periphery {
    /// A periphery that reads the time from `clock` (any fixed origin).
    pub(super) fn new(clock: Rc<dyn Fn() -> Duration>) -> Self {
        Periphery {
            dimming: RefCell::new(ChromeDimming::new()),
            clock,
        }
    }

    /// A typing key press: returns the look to apply under `policy`.
    pub(super) fn typed(&self, policy: DimPolicy) -> Look {
        let now = (self.clock)();
        let mut dimming = self.dimming.borrow_mut();
        dimming.typed(now);
        dimming.look(now, policy)
    }

    /// Pointer motion, chrome focus or a shortcut: the chrome returns at once.
    pub(super) fn activity(&self, policy: DimPolicy) -> Look {
        let now = (self.clock)();
        let mut dimming = self.dimming.borrow_mut();
        dimming.restore();
        dimming.look(now, policy)
    }
}

/// The widgets of the window composition that this module cannot reach through
/// the [BookEditor]: ProjectPage keeps its header bar and corner labels private.
#[derive(Clone)]
pub(super) struct Chrome {
    /// The `AdwHeaderBar` of the project window.
    pub(super) header: gtk::Widget,
    /// The button of the main menu, in the header.
    pub(super) menu_button: gtk::MenuButton,
    /// The corner status widget; it is made focusable here so F6 can land on it.
    pub(super) corner_status: gtk::Widget,
    /// The Find and Replace bar, which belongs to the region of the header.
    pub(super) find_bar: gtk::Widget,
}

/// The action names this module owns, without the `win.` prefix, in the order of
/// spec 5.1.11. Each one reports `Line::Action` when it runs.
const OWN_ACTIONS: [&str; 10] = [
    "toggle-book-pane",
    "toggle-margin-pane",
    "next-region",
    "previous-region",
    "previous-chapter",
    "next-chapter",
    "go-to",
    "zoom-in",
    "zoom-out",
    "zoom-reset",
];

/// An action name and what it does.
type Handler = (&'static str, fn(&Rc<NavigationActions>));

/// The 10 actions, kept so their sensitivity can follow the caret and the zoom.
struct Actions {
    previous_chapter: gio::SimpleAction,
    next_chapter: gio::SimpleAction,
    zoom_in: gio::SimpleAction,
    zoom_out: gio::SimpleAction,
    all: Vec<gio::SimpleAction>,
}

/// The pane, region, chapter, zoom, Go to and dimming behaviour of one open
/// book's window.
///
/// One value exists per open book. It holds the editor weakly: the editor
/// owns the page widgets, this value only drives them. The caret memory is
/// shared across books so a library return can restore within one run.
pub(super) struct NavigationActions {
    editor: Weak<BookEditor>,
    chrome: Chrome,
    memory: Rc<CaretMemory>,
    excursion: ExcursionSlot<Snapshot>,
    periphery: Periphery,
    actions: Actions,
    go_to: Rc<GoToPopover>,
    /// Lists the places of the other modules for Go to.
    places: RefCell<Option<PlaceSource>>,
    window: RefCell<Option<glib::WeakRef<gtk::Window>>>,
    /// Shortcuts added to the page's capture controller, removed on uninstall.
    capture: RefCell<Vec<gtk::Shortcut>>,
    /// Controllers added to widgets, removed on uninstall.
    controllers: RefCell<Vec<(gtk::Widget, gtk::EventController)>>,
    /// Signal handlers on objects this value does not own.
    connections: RefCell<Vec<(glib::Object, glib::SignalHandlerId)>>,
    last_pointer: Cell<(f64, f64)>,
    applied_opacity: Cell<f64>,
    fade: RefCell<Option<adw::TimedAnimation>>,
}

/// The dimming policy the system settings give now.
fn current_policy() -> DimPolicy {
    DimPolicy {
        high_contrast: adw::StyleManager::default().is_high_contrast(),
        animations: gtk::Settings::default()
            .is_none_or(|settings| settings.is_gtk_enable_animations()),
        brighter: look::current().device.brighter_writing,
    }
}

/// True when `widget` is `root` or inside it.
fn within(widget: &gtk::Widget, root: &gtk::Widget) -> bool {
    widget == root || widget.is_ancestor(root)
}

/// Whether the split view that holds `pane` shows its sidebar.
fn pane_shown(pane: &gtk::Widget) -> bool {
    pane.ancestor(adw::OverlaySplitView::static_type())
        .and_downcast::<adw::OverlaySplitView>()
        .is_some_and(|split| split.shows_sidebar())
}

impl NavigationActions {
    /// Builds the actions for `editor`. Nothing is installed on a window yet.
    ///
    /// The corner status becomes focusable here. `memory` is the caret memory of
    /// the whole run.
    pub(super) fn new(
        editor: &Rc<BookEditor>,
        chrome: Chrome,
        memory: Rc<CaretMemory>,
    ) -> Rc<Self> {
        chrome.corner_status.set_focusable(true);
        Rc::new_cyclic(|weak: &Weak<NavigationActions>| {
            let on_chosen = weak.clone();
            let go_to = GoToPopover::new(move |choice| {
                if let Some(this) = on_chosen.upgrade() {
                    this.excursion.finish(Outcome::Jumped);
                    match choice {
                        Choice::Chapter(id) => this.jump_to_chapter(id),
                        Choice::Place(place) => (place.open)(),
                    }
                }
            });
            let clock: Rc<dyn Fn() -> Duration> = Rc::new(|| {
                Duration::from_micros(u64::try_from(glib::monotonic_time()).unwrap_or(0))
            });
            let actions = Self::build_actions(weak);
            NavigationActions {
                editor: Rc::downgrade(editor),
                chrome,
                memory,
                excursion: ExcursionSlot::default(),
                periphery: Periphery::new(clock),
                actions,
                go_to,
                places: RefCell::new(None),
                window: RefCell::new(None),
                capture: RefCell::new(Vec::new()),
                controllers: RefCell::new(Vec::new()),
                connections: RefCell::new(Vec::new()),
                last_pointer: Cell::new((f64::NAN, f64::NAN)),
                applied_opacity: Cell::new(1.0),
                fade: RefCell::new(None),
            }
        })
    }

    /// Sets what Go to lists after the chapters.
    pub(super) fn set_places(&self, places: impl Fn() -> Vec<GoToPlace> + 'static) {
        self.places.replace(Some(Rc::new(places)));
    }

    /// Creates the 11 actions. Each activation reports its name to the
    /// keyboard smoke after the handler ran, so a report line proves the effect.
    fn build_actions(weak: &Weak<NavigationActions>) -> Actions {
        let handlers: [Handler; 10] = [
            ("toggle-book-pane", |this| this.toggle_pane(true)),
            ("toggle-margin-pane", |this| this.toggle_pane(false)),
            ("next-region", |this| this.move_region(true)),
            ("previous-region", |this| this.move_region(false)),
            ("previous-chapter", |this| this.jump(Direction::Previous)),
            ("next-chapter", |this| this.jump(Direction::Next)),
            ("go-to", |this| this.open_go_to()),
            ("zoom-in", |this| this.change_zoom(zoom_in)),
            ("zoom-out", |this| this.change_zoom(zoom_out)),
            ("zoom-reset", |this| this.change_zoom(|_| ZOOM_DEFAULT)),
        ];
        let mut all = Vec::with_capacity(handlers.len());
        for (name, handler) in handlers {
            let action = gio::SimpleAction::new(name, None);
            let weak = weak.clone();
            action.connect_activate(move |_, _| {
                let Some(this) = weak.upgrade() else {
                    return;
                };
                handler(&this);
                report(Line::Action(name));
            });
            all.push(action);
        }
        let named = |name: &str| {
            all.iter()
                .find(|action| action.name() == name)
                .cloned()
                .expect("every name of OWN_ACTIONS was built above")
        };
        Actions {
            previous_chapter: named("previous-chapter"),
            next_chapter: named("next-chapter"),
            zoom_in: named("zoom-in"),
            zoom_out: named("zoom-out"),
            all,
        }
    }

    /// Adds the actions and accelerators to `window` and `app`, binds Ctrl+Page
    /// Up and Down in the capture phase of the page, parents the Go to popover
    /// under the project page and starts feeding the dimmed periphery.
    ///
    /// Call once per value; [Self::uninstall] undoes it.
    pub(super) fn install(
        self: &Rc<Self>,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
    ) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.window
            .replace(Some(window.upcast_ref::<gtk::Window>().downgrade()));
        for action in &self.actions.all {
            window.add_action(action);
        }
        for entry in SHORTCUTS.iter().filter(|entry| {
            entry
                .action
                .strip_prefix("win.")
                .is_some_and(|name| OWN_ACTIONS.contains(&name))
        }) {
            app.set_accels_for_action(entry.action, entry.accelerators);
            if entry.scope != Scope::PageCaptureAndWindow {
                continue;
            }
            for shortcut in page_shortcuts(entry.action) {
                editor
                    .page()
                    .area
                    .capture_shortcuts()
                    .add_shortcut(shortcut.clone());
                self.capture.borrow_mut().push(shortcut);
            }
        }

        // The popover points at its parent's lower edge: on the header it opens
        // under the header centre (bible 6.1). On the whole page it would open
        // below the window, off the screen of a maximised one.
        self.go_to.popover().set_parent(&self.chrome.header);
        self.watch_popover(self.go_to.popover());
        if let Some(menu) = self.chrome.menu_button.popover() {
            self.focus_text_after(&menu);
        }

        self.connect_periphery(window, &editor);
        self.refresh_sensitivity();
    }

    /// Removes everything [Self::install] added. The actions and accelerators
    /// go, the controllers and handlers are disconnected and the popover is
    /// unparented, so the page can be dropped.
    pub(super) fn uninstall(&self, window: &adw::ApplicationWindow, app: &adw::Application) {
        for name in OWN_ACTIONS {
            window.remove_action(name);
            app.set_accels_for_action(&format!("win.{name}"), &[]);
        }
        if let Some(editor) = self.editor.upgrade() {
            for shortcut in self.capture.take() {
                editor
                    .page()
                    .area
                    .capture_shortcuts()
                    .remove_shortcut(&shortcut);
            }
        }
        for (widget, controller) in self.controllers.take() {
            widget.remove_controller(&controller);
        }
        for (object, handler) in self.connections.take() {
            object.disconnect(handler);
        }
        self.go_to.popover().unparent();
        self.window.replace(None);
    }

    /// Connects the pointer, focus and key controllers that feed the periphery,
    /// and the caret handler that keeps the chapter actions' sensitivity.
    fn connect_periphery(
        self: &Rc<Self>,
        window: &adw::ApplicationWindow,
        editor: &Rc<BookEditor>,
    ) {
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(self);
        motion.connect_motion(move |_, x, y| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            // GTK repeats the last pointer position when the layout moves under
            // it; only a real move restores the chrome.
            if this.last_pointer.replace((x, y)) == (x, y) {
                return;
            }
            this.restore_chrome();
        });
        window.add_controller(motion.clone());
        self.controllers
            .borrow_mut()
            .push((window.clone().upcast(), motion.upcast()));

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, keyval, _, state| {
            if let Some(this) = weak.upgrade() {
                this.feed_key(keyval, state);
            }
            glib::Propagation::Proceed
        });
        let area = &editor.page().area;
        area.add_controller(keys.clone());
        self.controllers
            .borrow_mut()
            .push((area.clone().upcast(), keys.upcast()));

        // Another layout has its own zoom, which the other views follow.
        let weak = Rc::downgrade(self);
        area.connect_shown(move || {
            if let Some(this) = weak.upgrade() {
                this.follow_zoom();
            }
        });

        // So does another view.
        let weak = Rc::downgrade(self);
        let views = editor.page().hosts.views.stack();
        views.connect_visible_child_notify(move |_| {
            if let Some(this) = weak.upgrade() {
                this.refresh_sensitivity();
            }
        });

        let weak = Rc::downgrade(self);
        let focus = window.connect_focus_widget_notify(move |window| {
            let (Some(this), Some(focused)) = (weak.upgrade(), GtkWindowExt::focus(window)) else {
                return;
            };
            if this
                .chrome_widgets()
                .iter()
                .any(|widget| within(&focused, widget))
            {
                this.restore_chrome();
            }
        });
        self.connections
            .borrow_mut()
            .push((window.clone().upcast(), focus));

        let weak = Rc::downgrade(self);
        let buffer = editor.view().buffer();
        let caret = buffer.connect_cursor_position_notify(move |_| {
            if let Some(this) = weak.upgrade() {
                this.refresh_sensitivity();
            }
        });
        self.connections.borrow_mut().push((buffer.upcast(), caret));
    }

    /// Remembers the caret, selection and scroll when `popover` opens and puts
    /// them back when it closes without a choice (FR-50). Use it for the
    /// primary menu and for any popover opened from the window.
    pub(super) fn watch_popover(self: &Rc<Self>, popover: &gtk::Popover) {
        let weak = Rc::downgrade(self);
        popover.connect_show(move |_| {
            if let Some(this) = weak.upgrade() {
                this.begin_excursion();
            }
        });
        let weak = Rc::downgrade(self);
        popover.connect_closed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.end_excursion(Outcome::Dismissed);
            }
        });
        self.focus_text_after(popover);
    }

    /// Gives the focus back to the text once `popover` has closed (NAT-04).
    ///
    /// GTK leaves it on the button that opened a menu. The command of an entry may
    /// have opened a dialog or a popover of its own, which keeps the focus.
    fn focus_text_after(self: &Rc<Self>, popover: &gtk::Popover) {
        let weak = Rc::downgrade(self);
        popover.connect_closed(move |popover| {
            let (weak, opener) = (weak.clone(), popover.parent());
            before_input::run(move || {
                let on_opener = opener.is_some_and(|opener| {
                    let focus = opener.root().and_then(|root| root.focus());
                    focus.is_some_and(|focus| focus == opener || focus.is_ancestor(&opener))
                });
                let editor = weak.upgrade().and_then(|this| this.editor.upgrade());
                if let (true, Some(editor)) = (on_opener, editor) {
                    editor.page().hosts.views.focus_visible();
                }
            });
        });
    }

    /// The same as [Self::watch_popover] for an `AdwDialog`.
    pub(super) fn watch_dialog(self: &Rc<Self>, dialog: &adw::Dialog) {
        let weak = Rc::downgrade(self);
        dialog.connect_map(move |_| {
            if let Some(this) = weak.upgrade() {
                this.begin_excursion();
            }
        });
        let weak = Rc::downgrade(self);
        dialog.connect_closed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.end_excursion(Outcome::Dismissed);
            }
        });
    }

    /// The caret, the selection and the scroll of the layout on screen.
    fn capture(editor: &BookEditor) -> Snapshot {
        let layout = editor.page().hosts.pages.shown();
        caret_memory::capture(&editor.view().buffer(), &editor.surface().scroll(), layout)
    }

    /// Puts `snapshot` back. A scroll value of another layout means nothing in
    /// this one, which shows the caret instead.
    fn restore(editor: &BookEditor, snapshot: Snapshot) -> Fit {
        let surface = editor.surface();
        let fit = caret_memory::restore(snapshot, &editor.view().buffer(), &surface.scroll());
        if snapshot.layout != editor.page().hosts.pages.shown() {
            surface.reveal_caret();
        }
        fit
    }

    fn begin_excursion(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let snapshot = Self::capture(&editor);
        self.excursion.begin(snapshot);
    }

    fn end_excursion(&self, outcome: Outcome) {
        let Some(snapshot) = self.excursion.finish(outcome) else {
            return;
        };
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        editor.page().hosts.views.focus_visible();
        Self::restore(&editor, snapshot);
    }

    /// Remembers the caret for the library return (FR-57). Call before the
    /// editor is closed.
    pub(super) fn leave_book(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let snapshot = Self::capture(&editor);
        self.memory.remember(&editor.id.to_string(), snapshot);
    }

    /// Puts the caret and scroll back where [Self::leave_book] left them in
    /// this run. Returns `None` when the book was not left before.
    pub(super) fn restore_remembered(&self) -> Option<Fit> {
        let editor = self.editor.upgrade()?;
        let snapshot = self.memory.recall(&editor.id.to_string())?;
        editor.page().area.grab_focus();
        Some(Self::restore(&editor, snapshot))
    }

    /// The widgets of the periphery: the ones that dim and, for focus, the
    /// ones that count as chrome. The save banner is never in it, so it is
    /// never dimmed (FR-55).
    pub(super) fn chrome_widgets(&self) -> Vec<gtk::Widget> {
        let mut widgets = vec![
            self.chrome.find_bar.clone(),
            self.chrome.corner_status.clone(),
        ];
        let editor = self.editor.upgrade();
        let tells_mode = |editor: &Rc<BookEditor>| editor.page().project.has_mode_in_header();
        if !editor.as_ref().is_some_and(tells_mode) {
            widgets.push(self.chrome.header.clone());
        }
        if let Some(editor) = editor {
            widgets.push(editor.page().book_pane.widget().clone());
            widgets.push(editor.page().margin_pane.widget().clone());
            widgets.push(editor.page().project.left_status().clone().upcast());
            for footer in editor.page().project.pane_footers() {
                widgets.push(footer.clone().upcast());
            }
        }
        widgets
    }

    fn feed_key(&self, keyval: gdk::Key, state: gdk::ModifierType) {
        let raw: u32 = keyval.into_glib();
        // Shift_L..Hyper_R and ISO_Level3_Shift are modifiers; F1..F35 are
        // function keys (X11 keysym ranges).
        let modifier_only = (0xffe1..=0xffee).contains(&raw) || raw == 0xfe03;
        let function_key = (0xffbe..=0xffe0).contains(&raw);
        let command =
            state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK);
        let look = match key_effect(modifier_only, command, function_key) {
            KeyEffect::Ignored => return,
            KeyEffect::Typing => self.periphery.typed(current_policy()),
            KeyEffect::Shortcut => self.periphery.activity(current_policy()),
        };
        self.apply_look(look);
    }

    fn restore_chrome(&self) {
        self.apply_look(self.periphery.activity(current_policy()));
    }

    /// Applies `look` to the dimmable chrome: an instant change when the fade is
    /// zero, otherwise a `motion.dim` timed animation from the opacity shown now.
    fn apply_look(&self, look: Look) {
        if (look.opacity - self.applied_opacity.get()).abs() < f64::EPSILON {
            return;
        }
        let from = self.applied_opacity.replace(look.opacity);
        if let Some(running) = self.fade.take() {
            running.skip();
        }
        let widgets = self.chrome_widgets();
        if look.fade.is_zero() {
            for widget in &widgets {
                widget.set_opacity(look.opacity);
            }
            return;
        }
        let target = adw::CallbackAnimationTarget::new(move |value| {
            for widget in &widgets {
                widget.set_opacity(value);
            }
        });
        let millis = u32::try_from(look.fade.as_millis()).unwrap_or(u32::MAX);
        let animation =
            adw::TimedAnimation::new(&self.chrome.header, from, look.opacity, millis, target);
        animation.play();
        self.fade.replace(Some(animation));
    }

    fn window(&self) -> Option<gtk::Window> {
        self.window
            .borrow()
            .as_ref()
            .and_then(|weak| weak.upgrade())
    }

    /// The region that holds the keyboard focus; the page when none does.
    fn current_region(&self, editor: &BookEditor) -> Region {
        let Some(focused) = self
            .window()
            .and_then(|window| GtkWindowExt::focus(&window))
        else {
            return Region::Page;
        };
        let page = editor.page();
        let status: gtk::Widget = page.project.visible_status().map_or_else(
            || self.chrome.corner_status.clone(),
            |label| label.clone().upcast(),
        );
        let candidates = [
            (Region::CornerStatus, &status),
            (Region::HeaderBar, &self.chrome.header),
            (Region::HeaderBar, &self.chrome.find_bar),
            (Region::Book, page.book_pane.widget()),
            (Region::Margin, page.margin_pane.widget()),
        ];
        for (region, widget) in candidates {
            if within(&focused, widget) {
                return region;
            }
        }
        Region::Page
    }

    fn open_panes(editor: &BookEditor) -> OpenPanes {
        OpenPanes {
            book: pane_shown(editor.page().book_pane.widget()),
            margin: pane_shown(editor.page().margin_pane.widget()),
        }
    }

    fn focus_region(&self, editor: &BookEditor, region: Region) {
        let page = editor.page();
        let widget: gtk::Widget = match region {
            Region::Page => return page.hosts.views.focus_visible(),
            Region::CornerStatus => match page.project.visible_status() {
                Some(label) => label.clone().upcast(),
                None => return,
            },
            Region::Book => page.book_pane.widget().clone(),
            Region::Margin => page.margin_pane.widget().clone(),
            Region::HeaderBar => self.chrome.header.clone(),
        };
        if widget.grab_focus() {
            return;
        }
        // A pane is a container: focus goes to its first focusable child.
        widget.child_focus(gtk::DirectionType::TabForward);
    }

    /// F6 and Shift+F6 (FR-49).
    fn move_region(&self, forward: bool) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let current = self.current_region(&editor);
        let panes = Self::open_panes(&editor);
        let mut next = step_region(current, panes, forward);
        // The status has nothing to focus while it sits in the header subtitle.
        if next == Region::CornerStatus && editor.page().project.visible_status().is_none() {
            next = step_region(next, panes, forward);
        }
        self.focus_region(&editor, next);
        self.restore_chrome();
    }

    /// F9 and Shift+F9 (FR-48). A pane that closes while it holds the focus
    /// hands it back to the page, so the caret stays where the author left it.
    fn toggle_pane(&self, book: bool) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let project = &editor.page().project;
        if book {
            project.toggle_book();
        } else {
            project.toggle_margin();
        }
        let toggled = if book { Region::Book } else { Region::Margin };
        let closed = !Self::open_panes(&editor).includes(toggled);
        if closed && self.current_region(&editor) == toggled {
            self.focus_region(&editor, Region::Page);
        }
        self.restore_chrome();
    }

    /// The chapters in book order and the chapter that holds the caret.
    fn order_and_current(editor: &BookEditor) -> Option<(Vec<Uuid>, Uuid)> {
        let offset = usize::try_from(editor.view().buffer().cursor_position()).unwrap_or(0);
        let registry = editor.registry().borrow();
        let spans = registry.tally().spans();
        let order: Vec<Uuid> = spans.chapters().map(|(id, _)| id).collect();
        let current = match spans.position(offset) {
            Ok(position) => position.chapter,
            Err(_) => *order.first()?,
        };
        Some((order, current))
    }

    /// Ctrl+Page Up and Down (FR-51). A screenplay is one chapter: there they go from
    /// scene to scene.
    fn jump(&self, direction: Direction) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if editor.session().borrow().manuscript().is_screenplay() {
            self.jump_to_scene(&editor, direction);
            return;
        }
        let Some((order, current)) = Self::order_and_current(&editor) else {
            return;
        };
        if let Some(target) = chapter_jump(&order, current, direction) {
            self.jump_to_chapter(target);
        }
    }

    fn jump_to_scene(&self, editor: &Rc<BookEditor>, direction: Direction) {
        let Some(caret) = page_place::caret(editor) else {
            return;
        };
        let starts: Vec<usize> = {
            let session = editor.session().borrow();
            let outline = session.manuscript().outline_of(caret.chapter);
            let sections = outline.map(|own| own.sections).unwrap_or_default();
            sections.iter().map(|scene| scene.start).collect()
        };
        let Some(offset) = scene_jump(&starts, caret.offset, direction) else {
            return;
        };
        if page_place::put_caret(editor, Position { offset, ..caret }) {
            editor.surface().reveal_page();
            editor.page().hosts.views.follow_jump();
        }
        self.restore_chrome();
    }

    /// Goes to `chapter`: in the Manuscript, or in a view that follows the caret.
    /// The text is not touched, so no history entry and no flush follow.
    pub(super) fn jump_to_chapter(&self, chapter: Uuid) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        editor.place_in_chapter(chapter);
        editor.page().hosts.views.follow_jump();
        self.restore_chrome();
    }

    /// Ctrl+L (FR-54).
    fn open_go_to(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let chapters: Vec<(Uuid, PageRole, String)> = {
            let session = editor.session().borrow();
            let pages = session.manifest().chapters.iter();
            pages
                .zip(session.manuscript().page_roles())
                .map(|(page, role)| (page.id, role, page.title.clone().unwrap_or_default()))
                .collect()
        };
        // The borrow ends before the places are read: they are the callers' own.
        let source = self.places.borrow().clone();
        let places = source.map(|places| places()).unwrap_or_default();
        self.go_to.set_entries(chapters, places);
        self.go_to.popup();
        self.restore_chrome();
    }

    /// Ctrl+plus, Ctrl+minus and Ctrl+0 (FR-27). Zoom is a view setting: it
    /// creates no history entry and no flush.
    fn change_zoom(&self, next: impl Fn(f64) -> f64) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        editor.zoom().set_shown(next(editor.zoom().shown()));
        self.follow_zoom();
        self.restore_chrome();
    }

    /// Brings the views and the zoom actions to the zoom of the view on screen.
    pub(super) fn follow_zoom(&self) {
        if let Some(editor) = self.editor.upgrade() {
            editor.refresh_chrome();
        }
        self.refresh_sensitivity();
    }

    /// Ctrl+question (FR-58): the shortcuts dialog, built from the table. The
    /// dialog is an excursion: the caret and scroll return when it closes (FR-50).
    /// Lists the shortcuts of the open book and of the features it has on.
    pub(super) fn show_shortcuts(self: &Rc<Self>) {
        // A row is listed only for an action the window or the application
        // has, so a feature or page that is not built adds no dead key.
        let window = self.window();
        let is_present = |name: &str| {
            window
                .as_ref()
                .and_then(|window| window.downcast_ref::<adw::ApplicationWindow>())
                .is_some_and(|window| app_actions::is_offered(window, name))
        };
        let extras = self.extra_shortcuts();
        match shortcuts_dialog::build(SHORTCUTS, &extras, self.key_groups(), &is_present) {
            Ok(dialog) => {
                self.watch_dialog(dialog.upcast_ref());
                dialog.present(self.window().as_ref());
            }
            // The table is checked by its tests; a fault here is a build error.
            Err(fault) => eprintln!("shortcuts dialog: {fault:?}"),
        }
    }

    /// The keys of the modules of the open book that are no shortcuts.
    pub(super) fn key_groups(&self) -> Vec<KeyGroup> {
        let editor = self.editor.upgrade();
        editor.map_or_else(Vec::new, |editor| editor.page().hosts.aids.key_groups())
    }

    /// The rows the dialog adds to the table: one per offered feature action,
    /// then one per view while the view host offers a switcher.
    ///
    /// The registry offers an action only while its feature is on, which is
    /// exactly when `win.<name>` exists, so the presence of the action selects
    /// the feature rows. The view rows come from the view host of the page.
    pub(super) fn extra_shortcuts(&self) -> Vec<ExtraShortcut> {
        let window = self.window();
        let is_present = |name: &str| {
            window
                .as_ref()
                .and_then(|window| window.downcast_ref::<adw::ApplicationWindow>())
                .is_some_and(|window| app_actions::is_offered(window, name))
        };
        let mut extras: Vec<ExtraShortcut> = FeatureRegistry::compiled()
            .descriptors()
            .iter()
            .flat_map(|feature| feature.actions)
            .filter(|action| is_present(&format!("win.{}", action.name)))
            .map(|action| ExtraShortcut {
                // The descriptor label is used as is: the catalog gate allows
                // gettext only on literals, and a module translates its own
                // labels through a literal table of its own.
                label: action.label.to_owned(),
                accelerator: action.accelerator.to_owned(),
                section: Section::General,
            })
            .collect();
        if let Some(editor) = self.editor.upgrade() {
            let hosts = &editor.page().hosts;
            extras.extend(hosts.views.shortcuts());
            let is_script = editor.session().borrow().manuscript().is_screenplay();
            extras.extend(structure_keys::shortcuts(is_script));
            let faces = structure_face::for_book(hosts.faces.items(), is_script);
            extras.extend(faces.iter().flat_map(|face| (face.shortcuts)()));
            extras.extend(hosts.status.shortcut());
        }
        extras
    }

    /// Updates which chapter and zoom actions are enabled.
    fn refresh_sensitivity(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if editor.session().borrow().manuscript().is_screenplay() {
            // The scenes are not counted at each key: at an end the jump does nothing.
            self.actions.previous_chapter.set_enabled(true);
            self.actions.next_chapter.set_enabled(true);
        } else if let Some((order, current)) = Self::order_and_current(&editor) {
            self.actions
                .previous_chapter
                .set_enabled(chapter_jump(&order, current, Direction::Previous).is_some());
            self.actions
                .next_chapter
                .set_enabled(chapter_jump(&order, current, Direction::Next).is_some());
        }
        let zoom = editor.zoom().shown();
        self.actions.zoom_in.set_enabled(can_zoom_in(zoom));
        self.actions.zoom_out.set_enabled(can_zoom_out(zoom));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK_CLOSED: OpenPanes = OpenPanes {
        book: false,
        margin: true,
    };
    const BOTH_OPEN: OpenPanes = OpenPanes {
        book: true,
        margin: true,
    };

    fn ids(count: usize) -> Vec<Uuid> {
        (0..count).map(|_| Uuid::new_v4()).collect()
    }

    #[test]
    fn the_region_order_is_page_status_book_margin_header() {
        // A MARGIN section is reached by Tab from the pane root, so the cycle
        // never lists it: registering sections leaves this order as it is.
        assert_eq!(
            REGION_ORDER,
            [
                Region::Page,
                Region::CornerStatus,
                Region::Book,
                Region::Margin,
                Region::HeaderBar,
            ]
        );
    }

    #[test]
    fn f6_from_book_reaches_margin_then_the_header_bar() {
        assert_eq!(step_region(Region::Book, BOTH_OPEN, true), Region::Margin);
        assert_eq!(
            step_region(Region::Margin, BOTH_OPEN, true),
            Region::HeaderBar
        );
    }

    #[test]
    fn f6_with_book_closed_skips_it_and_returns_to_the_page() {
        let mut region = Region::Page;
        let mut visited = Vec::new();
        for _ in 0..4 {
            region = step_region(region, BOOK_CLOSED, true);
            visited.push(region);
        }
        assert_eq!(
            visited,
            [
                Region::CornerStatus,
                Region::Margin,
                Region::HeaderBar,
                Region::Page
            ]
        );
    }

    #[test]
    fn shift_f6_reverses_the_cycle() {
        let mut region = Region::Page;
        let mut visited = Vec::new();
        for _ in 0..4 {
            region = step_region(region, BOOK_CLOSED, false);
            visited.push(region);
        }
        assert_eq!(
            visited,
            [
                Region::HeaderBar,
                Region::Margin,
                Region::CornerStatus,
                Region::Page
            ]
        );
    }

    #[test]
    fn f6_with_both_panes_open_visits_five_regions_in_bible_order() {
        let mut region = Region::Page;
        let mut visited = Vec::new();
        for _ in 0..5 {
            region = step_region(region, BOTH_OPEN, true);
            visited.push(region);
        }
        assert_eq!(
            visited,
            [
                Region::CornerStatus,
                Region::Book,
                Region::Margin,
                Region::HeaderBar,
                Region::Page
            ]
        );
    }

    #[test]
    fn f6_from_a_pane_that_just_closed_still_moves_on() {
        let none = OpenPanes {
            book: false,
            margin: false,
        };
        assert_eq!(step_region(Region::Book, none, true), Region::HeaderBar);
        assert_eq!(
            step_region(Region::Margin, none, false),
            Region::CornerStatus
        );
    }

    #[test]
    fn previous_chapter_from_the_third_goes_to_the_second() {
        let order = ids(4);
        assert_eq!(
            chapter_jump(&order, order[2], Direction::Previous),
            Some(order[1])
        );
    }

    #[test]
    fn chapter_jumps_have_no_target_at_the_ends() {
        let order = ids(3);
        assert_eq!(chapter_jump(&order, order[0], Direction::Previous), None);
        assert_eq!(chapter_jump(&order, order[2], Direction::Next), None);
        assert_eq!(chapter_jump(&order, Uuid::new_v4(), Direction::Next), None);
    }

    #[test]
    fn a_one_chapter_book_has_no_chapter_jump() {
        let order = ids(1);
        assert_eq!(chapter_jump(&order, order[0], Direction::Next), None);
        assert_eq!(chapter_jump(&order, order[0], Direction::Previous), None);
    }

    #[test]
    fn a_scene_jump_goes_to_a_heading_and_stops_at_the_ends() {
        let starts = [20, 50, 90];
        assert_eq!(scene_jump(&starts, 0, Direction::Next), Some(20));
        assert_eq!(scene_jump(&starts, 0, Direction::Previous), None);
        assert_eq!(scene_jump(&starts, 60, Direction::Next), Some(90));
        assert_eq!(scene_jump(&starts, 60, Direction::Previous), Some(20));
        assert_eq!(scene_jump(&starts, 95, Direction::Next), None);
        assert_eq!(scene_jump(&[], 5, Direction::Next), None);
    }

    #[test]
    fn eight_zoom_in_presses_clamp_at_200_percent() {
        let mut zoom = ZOOM_DEFAULT;
        for _ in 0..8 {
            zoom = zoom_in(zoom);
        }
        assert_eq!(zoom, 2.0);
        assert_eq!(zoom_in(zoom), 2.0);
        assert!(!can_zoom_in(zoom));
        assert!(can_zoom_out(zoom));
    }

    #[test]
    fn zoom_out_stops_at_50_percent() {
        let mut zoom = ZOOM_DEFAULT;
        for _ in 0..8 {
            zoom = zoom_out(zoom);
        }
        assert_eq!(zoom, 0.5);
        assert!(!can_zoom_out(zoom));
        assert!(can_zoom_in(zoom));
    }

    #[test]
    fn dismissing_an_excursion_returns_the_state_once() {
        let slot = ExcursionSlot::default();
        slot.begin(7);
        assert_eq!(slot.finish(Outcome::Dismissed), Some(7));
        assert_eq!(slot.finish(Outcome::Dismissed), None);
    }

    #[test]
    fn choosing_a_destination_leaves_the_caret_where_it_went() {
        let slot = ExcursionSlot::default();
        slot.begin(7);
        assert_eq!(slot.finish(Outcome::Jumped), None);
        assert_eq!(slot.finish(Outcome::Dismissed), None);
    }

    #[test]
    fn a_nested_excursion_keeps_the_first_state() {
        let slot = ExcursionSlot::default();
        slot.begin(1);
        slot.begin(2);
        assert_eq!(slot.finish(Outcome::Dismissed), Some(1));
    }

    #[test]
    fn keys_are_classified_for_the_periphery() {
        assert_eq!(key_effect(false, false, false), KeyEffect::Typing);
        assert_eq!(key_effect(false, true, false), KeyEffect::Shortcut);
        assert_eq!(key_effect(false, false, true), KeyEffect::Shortcut);
        assert_eq!(key_effect(true, true, false), KeyEffect::Ignored);
    }

    fn periphery_with_clock() -> (Periphery, Rc<Cell<u64>>) {
        let millis = Rc::new(Cell::new(0));
        let clock_millis = millis.clone();
        let periphery = Periphery::new(Rc::new(move || Duration::from_millis(clock_millis.get())));
        (periphery, millis)
    }

    #[test]
    fn typing_for_1500_ms_dims_and_a_pointer_move_restores_at_once() {
        let (periphery, millis) = periphery_with_clock();
        let policy = DimPolicy::default();
        let mut look = periphery.typed(policy);
        for step in 1..=16 {
            millis.set(step * 100);
            look = periphery.typed(policy);
        }
        assert_eq!(look.opacity, 0.55);
        let restored = periphery.activity(policy);
        assert_eq!(restored.opacity, 1.0);
        assert_eq!(restored.fade, Duration::ZERO);
    }

    #[test]
    fn short_typing_does_not_dim() {
        let (periphery, millis) = periphery_with_clock();
        let policy = DimPolicy::default();
        periphery.typed(policy);
        millis.set(1_000);
        assert_eq!(periphery.typed(policy).opacity, 1.0);
    }

    #[test]
    fn high_contrast_never_dims() {
        let (periphery, millis) = periphery_with_clock();
        let policy = DimPolicy {
            high_contrast: true,
            ..DimPolicy::default()
        };
        for step in 0..=16 {
            millis.set(step * 100);
            assert_eq!(periphery.typed(policy).opacity, 1.0);
        }
    }
}
