//! The Structure view: the book from above (OUT-01 to OUT-05, mockups 15, 16).
//!
//! The view shows one of the faces its host offers: the Outline, which is always
//! there, or one a module adds. With more than one, a switch chooses.
//!
//! The view is another way to edit the manuscript, so its edits are steps of the
//! one Undo history and are saved with the text. While it is on screen the line
//! that has the focus holds the caret of the manuscript: the panes and the
//! chapter commands act on the line the author looks at.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gio;
use stesura_core::editing_session::{
    Card, EditingSession, HistoryStep, SketchOf, StructuralRequest,
};
use stesura_core::manuscript::{LooseOutline, NoteRole, NoteTarget, OutlineChapter, SectionId};
use stesura_core::screenplay::counts::Eighths;
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::card_edit::{line_of, CardEdit};
use super::hosts::slots::{order_of, STRUCTURE_HOST, VIEW_ORDER};
use super::hosts::view_host::ViewItem;
use super::hosts::{HostItem, Owner};
use super::scene_lengths::SceneLengths;
use super::structure_edit::{self, line_at, Command, Edit, Line};
use super::structure_face::{self, Callbacks, Menus, StructureFace};
use super::structure_keys::StructureKey;
use super::undo_toast::UndoToast;
use super::{before_input, outline_face, page_place, structure_writes};

/// The id of the view.
pub(super) const STRUCTURE: &str = "outline";
/// The group of the actions of the context menus.
const GROUP: &str = "structure";
/// The actions, each with the key it stands for.
const ACTIONS: [(&str, StructureKey); 7] = [
    ("open", StructureKey::Open),
    ("new-chapter", StructureKey::Run(Command::NewChapter)),
    ("new-section", StructureKey::Run(Command::NewSection)),
    ("to-section", StructureKey::Run(Command::ToSection)),
    ("to-chapter", StructureKey::Run(Command::ToChapter)),
    ("move-up", StructureKey::Run(Command::MoveUp)),
    ("move-down", StructureKey::Run(Command::MoveDown)),
];

/// Space around the switch of the faces, on the desk.
const SWITCH_MARGIN: i32 = 14;

/// A face that was built from an offer of the host.
#[derive(Clone)]
struct Built {
    id: &'static str,
    face: Rc<dyn StructureFace>,
}

/// The structure tools of one open book.
pub(super) struct StructureTools {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    /// The view. It takes the focus and hands it to the line of the caret.
    root: gtk::Overlay,
    stack: gtk::Stack,
    /// The switch of the faces, then the zoom.
    controls: gtk::Box,
    switch: adw::ToggleGroup,
    zoom: gtk::MenuButton,
    faces: RefCell<Vec<Built>>,
    /// The outline the visible face shows, or `None` when it is out of date.
    shown: RefCell<Option<Vec<OutlineChapter>>>,
    lengths: SceneLengths,
    /// The lengths of the scenes the visible face shows.
    shown_lengths: RefCell<Vec<Eighths>>,
    /// The loose cards on the MARGIN pane, or `None` when they are out of date.
    shown_loose: RefCell<Option<Vec<LooseOutline>>>,
    /// The line that last had the focus since the view was shown.
    current: Cell<Option<Line>>,
    /// True from the moment the view leaves the screen until it is back. The
    /// stack then gives the focus to the line that had it last, which is not a
    /// choice of the author: the caret of the text must not follow it.
    arriving: Cell<bool>,
}

fn is_script(editor: &BookEditor) -> bool {
    editor.session().borrow().manuscript().is_screenplay()
}

fn view_title() -> String {
    gettext("Structure")
}

/// The entries the context menu of a line adds; `own` are those of its kind.
fn line_menu(own: &[(String, &str)]) -> gio::Menu {
    let menu = gio::Menu::new();
    let section = |entries: &[(String, &str)]| {
        let section = gio::Menu::new();
        for (label, action) in entries {
            section.append(Some(label), Some(&format!("{GROUP}.{action}")));
        }
        menu.append_section(None, &section);
    };
    section(&[(pgettext("command", "Go to Text"), "open")]);
    section(own);
    section(&[
        (gettext("Move Up"), "move-up"),
        (gettext("Move Down"), "move-down"),
    ]);
    menu
}

/// The menu of a chapter or a section, which `convert` changes into the other.
fn book_menu(convert: (String, &str)) -> gio::Menu {
    line_menu(&[
        (gettext("New Chapter"), "new-chapter"),
        (pgettext("command", "New Section"), "new-section"),
        convert,
    ])
}

fn scene_menu() -> gio::Menu {
    line_menu(&[(pgettext("command", "New Scene"), "new-section")])
}

/// Whether two outlines have the same chapters, titles and sections: they then
/// differ in the words and the sketches at most.
fn same_structure(one: &[OutlineChapter], other: &[OutlineChapter]) -> bool {
    let sections = |chapter: &OutlineChapter| -> Vec<Option<SectionId>> {
        chapter.sections.iter().map(|section| section.id).collect()
    };
    let same = |(one, other): (&OutlineChapter, &OutlineChapter)| {
        one.id == other.id && one.title == other.title && sections(one) == sections(other)
    };
    one.len() == other.len() && one.iter().zip(other).all(same)
}

/// The menus of the lines, those of the scenes for a screenplay.
fn menus(is_script: bool) -> Menus {
    if is_script {
        return Menus {
            chapter: scene_menu(),
            section: scene_menu(),
        };
    }
    Menus {
        chapter: book_menu((gettext("Make It a Section"), "to-section")),
        section: book_menu((gettext("Make It a Chapter"), "to-chapter")),
    }
}

fn zoom_button() -> gtk::MenuButton {
    let menu = gio::Menu::new();
    for (label, action) in [
        (gettext("Zoom In"), "win.zoom-in"),
        (gettext("Zoom Out"), "win.zoom-out"),
        (gettext("Reset Zoom"), "win.zoom-reset"),
    ] {
        menu.append(Some(&label), Some(action));
    }
    let button = gtk::MenuButton::builder()
        .menu_model(&menu)
        .tooltip_text(gettext("Zoom"))
        .build();
    for class in ["flat", "numeric"] {
        button.add_css_class(class);
    }
    button
}

impl StructureTools {
    /// Adds the view to the hosts of the book.
    pub(super) fn install(editor: &Rc<BookEditor>, undo_toast: Rc<UndoToast>) -> Rc<Self> {
        let stack = gtk::Stack::new();
        let switch = adw::ToggleGroup::builder().name("structure-faces").build();
        let zoom = zoom_button();
        let controls = gtk::Box::builder()
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .margin_top(SWITCH_MARGIN)
            .margin_end(SWITCH_MARGIN)
            .build();
        // The desk is dark in the light scheme too: the controls bring their ground.
        controls.add_css_class("card");
        controls.append(&switch);
        controls.append(&zoom);
        let root = gtk::Overlay::builder()
            .child(&stack)
            .focusable(true)
            .name("structure-page")
            .build();
        root.update_property(&[gtk::accessible::Property::Label(&view_title())]);
        root.add_overlay(&controls);
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            undo_toast,
            root,
            stack,
            controls,
            switch,
            zoom,
            faces: RefCell::new(Vec::new()),
            shown: RefCell::new(None),
            lengths: SceneLengths::default(),
            shown_lengths: RefCell::new(Vec::new()),
            shown_loose: RefCell::new(None),
            current: Cell::new(None),
            arriving: Cell::new(true),
        });
        this.connect(editor);
        this.register(editor);
        this.offer_faces(editor);
        this
    }

    /// Adds the Outline to the offers and follows the offers of the modules.
    fn offer_faces(self: &Rc<Self>, editor: &BookEditor) {
        let hosts = &editor.page().hosts;
        hosts
            .register(STRUCTURE_HOST, HostItem::Face(outline_face::item()))
            .expect("the list is registered once per book");
        let weak = Rc::downgrade(self);
        hosts.faces.connect_offers(move || {
            if let Some(this) = weak.upgrade() {
                this.follow_offers();
            }
        });
        self.follow_offers();
        let weak = Rc::downgrade(self);
        self.switch.connect_active_name_notify(move |switch| {
            if let (Some(this), Some(id)) = (weak.upgrade(), switch.active_name()) {
                this.show_face(&id);
            }
        });
        if let Some(id) = self.switch.active_name() {
            self.show_face(&id);
        }
    }

    /// Builds a face for each new offer and drops those whose offer is gone. The
    /// face on screen stays while it is offered.
    fn follow_offers(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let is_script = is_script(&editor);
        let offers = structure_face::for_book(editor.page().hosts.faces.items(), is_script);
        // A title that is typed on a face that goes away is still the author's.
        self.commit_fields();
        let visible = self.switch.active_name();
        let old = self.faces.take();
        let mut faces = Vec::with_capacity(offers.len());
        for offer in &offers {
            let kept = old.iter().find(|built| built.id == offer.id).cloned();
            let built = kept.unwrap_or_else(|| {
                let face = (offer.build)(callbacks(&Rc::downgrade(self)), menus(is_script));
                self.stack.add_named(&face.widget(), Some(offer.id));
                Built { id: offer.id, face }
            });
            faces.push(built);
        }
        self.faces.replace(faces);
        self.switch.remove_all();
        for offer in &offers {
            let toggle = adw::Toggle::builder()
                .name(offer.id)
                .label((offer.title)())
                .build();
            self.switch.add(toggle);
        }
        let stays = offers
            .iter()
            .find(|offer| Some(offer.id) == visible.as_deref());
        let next = stays.or(offers.first()).map(|offer| offer.id);
        self.switch.set_active_name(next);
        for built in old {
            if !offers.iter().any(|offer| offer.id == built.id) {
                self.stack.remove(&built.face.widget());
            }
        }
        self.switch.set_visible(offers.len() > 1);
        self.follow_controls();
        self.shown_loose.replace(None);
        self.refresh_beside(&editor);
    }

    /// Puts the loose cards on the MARGIN pane while the view is on screen, and
    /// brings them up to date. A face that is not shown can have them too: they
    /// stand beside the Outline as well.
    fn refresh_beside(&self, editor: &BookEditor) {
        let is_shown = self.is_shown(editor);
        let faces = self.faces.borrow();
        let mut beside = faces
            .iter()
            .filter_map(|built| Some((&built.face, built.face.beside()?)));
        let found = beside.next().filter(|_| is_shown);
        let widget = found.as_ref().map(|(_, widget)| widget);
        editor.page().margin_pane.set_beside(widget);
        let Some((face, _)) = found else {
            return;
        };
        let loose = editor.session().borrow().manuscript().loose_outline();
        if self.shown_loose.borrow().as_ref() != Some(&loose) {
            face.show_loose(&loose);
            self.shown_loose.replace(Some(loose));
        }
    }

    fn face(&self) -> Option<Rc<dyn StructureFace>> {
        let id = self.stack.visible_child_name()?;
        let faces = self.faces.borrow();
        let mut same = faces.iter().filter(|built| built.id == id);
        same.next().map(|built| built.face.clone())
    }

    fn show_face(&self, id: &str) {
        if self.stack.visible_child_name().as_deref() == Some(id) && self.shown.borrow().is_some() {
            return;
        }
        self.commit_fields();
        self.stack.set_visible_child_name(id);
        self.shown.replace(None);
        self.follow_controls();
        self.refresh();
    }

    /// Shows the controls that have something to control.
    fn follow_controls(&self) {
        let zooms = self.face().is_some_and(|face| face.offers_zoom());
        self.zoom.set_visible(zooms);
        self.controls
            .set_visible(zooms || self.faces.borrow().len() > 1);
    }

    fn connect(self: &Rc<Self>, editor: &BookEditor) {
        let weak = Rc::downgrade(self);
        editor.connect_chrome_refreshed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
        let weak = Rc::downgrade(self);
        let views = editor.page().hosts.views.stack().clone();
        views.connect_visible_child_name_notify(move |_| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            if let Some(editor) = this.editor.upgrade() {
                this.refresh_beside(&editor);
            }
        });
        // The view gets the focus when it is shown, when the BOOK pane goes to a
        // chapter and when F6 comes back: the caret then goes to its line. Coming
        // from a line, backwards, it keeps the focus, so that the next step leaves.
        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(self);
        focus.connect_enter(move |_| {
            let weak = weak.clone();
            before_input::run(move || {
                if let Some(this) = weak.upgrade().filter(|this| this.root.has_focus()) {
                    this.refresh();
                    this.focus_caret_line();
                }
            });
        });
        self.root.add_controller(focus);
        let weak = Rc::downgrade(self);
        self.root.connect_unmap(move |_| {
            if let Some(this) = weak.upgrade() {
                this.current.set(None);
                this.arriving.set(true);
            }
        });
        let weak = Rc::downgrade(self);
        self.root.connect_map(move |_| {
            // Once the stack has shown the view, and before the author can act.
            let weak = weak.clone();
            before_input::run(move || {
                if let Some(this) = weak.upgrade() {
                    this.arriving.set(false);
                }
            });
        });
        let group = gio::SimpleActionGroup::new();
        for (name, key) in ACTIONS {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(this) = weak.upgrade() {
                    if let Some(line) = this.current.get() {
                        this.dispatch(line, key);
                    }
                }
            });
            group.add_action(&action);
        }
        self.root.insert_action_group(GROUP, Some(&group));
    }

    fn register(&self, editor: &BookEditor) {
        let view = ViewItem {
            id: STRUCTURE,
            owner: Owner::Shell,
            order: order_of(VIEW_ORDER, STRUCTURE),
            title: view_title,
            icon: "view-grid-symbolic",
            widget: self.root.clone().upcast(),
            focus: Some(self.root.clone().upcast()),
            follows_caret: true,
        };
        editor
            .page()
            .hosts
            .register("view", HostItem::View(view))
            .expect("the structure is registered once per book");
    }

    fn is_shown(&self, editor: &BookEditor) -> bool {
        editor.page().hosts.views.visible() == STRUCTURE
    }

    /// Brings the face up to date while the view is on screen.
    fn refresh(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if !self.is_shown(&editor) {
            return;
        }
        self.refresh_beside(&editor);
        let Some(face) = self.face() else {
            return;
        };
        let zoom = editor.zoom().of(STRUCTURE);
        face.set_zoom(zoom);
        let percent = format!("{:.0}", zoom * 100.0);
        let label = pgettext("zoom", "{percent} %").replace("{percent}", &percent);
        self.zoom.set_label(&label);
        let outline = editor.session().borrow().manuscript().outline();
        let lengths = self.lengths.of(editor.session().borrow().manuscript());
        let is_new = self.shown.borrow().as_ref() != Some(&outline);
        if is_new || *self.shown_lengths.borrow() != lengths {
            face.show(&outline, &lengths);
            self.shown.replace(Some(outline));
            self.shown_lengths.replace(lengths);
        }
    }

    /// Gives the focus to the line of the caret: the one that had it, or the one
    /// that holds the place in the text the author comes from.
    fn focus_caret_line(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(caret) = page_place::caret(&editor) else {
            return;
        };
        let at = line_at(&editor.session().borrow(), caret);
        let current = self.current.get();
        let line = match current {
            Some(line) if line == at || line == Line::Chapter(caret.chapter) => line,
            // A jump to a chapter goes to its first letter.
            _ if caret.offset == 0 => Line::Chapter(caret.chapter),
            _ => at,
        };
        self.focus_line(line, None);
    }

    /// Puts the caret in `line`. A screenplay has no line for what precedes its scenes: its
    /// first scene stands for it.
    fn focus_line(&self, line: Line, offset: Option<usize>) {
        let Some(face) = self.face() else {
            return;
        };
        if face.focus_line(line, offset) {
            return;
        }
        let first = {
            let shown = self.shown.borrow();
            let script = shown.as_deref().and_then(<[_]>::first);
            let script = script.filter(|chapter| structure_edit::is_script(chapter));
            script.and_then(|script| structure_edit::lines_of(script).first().copied())
        };
        if let Some(first) = first.filter(|_| matches!(line, Line::Chapter(_))) {
            face.focus_line(first, None);
        }
    }

    /// The focus entered `line`: the caret of the manuscript follows.
    fn line_entered(&self, line: Line) {
        if self.arriving.get() {
            return;
        }
        self.current.set(Some(line));
        if let Some(editor) = self.editor.upgrade() {
            structure_writes::enter_line(&editor, line);
        }
    }

    /// Runs `key` on `line` once the signal that asked for it has ended.
    fn dispatch(self: &Rc<Self>, line: Line, key: StructureKey) {
        let weak = Rc::downgrade(self);
        before_input::run(move || {
            let Some(this) = weak.upgrade() else {
                return;
            };
            this.commit_fields();
            match key {
                StructureKey::Open => this.open(line),
                StructureKey::Run(command) => this.run(line, command),
            }
        });
    }

    fn open(&self, line: Line) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if let Some(place) = structure_writes::start_of(&editor, line) {
            page_place::go_to(&editor, place);
        }
    }

    /// Runs `command` on `line` and leaves the caret in the line it changed.
    fn run(&self, line: Line, command: Command) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if let Some(line) = structure_writes::run(&editor, &self.undo_toast, line, command) {
            self.focus_line(line, None);
        }
    }

    /// Makes `edit` and leaves the caret in the line it changed.
    fn run_edit(&self, edit: Edit) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if let Some(line) = structure_writes::run_edit(&editor, &self.undo_toast, edit) {
            self.focus_line(line, None);
        }
    }

    /// Makes `edit` and leaves the caret in the first card it moved or added.
    fn run_cards(&self, edit: &CardEdit) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(first) = structure_writes::run_cards(&editor, &self.undo_toast, edit) else {
            return;
        };
        self.refresh();
        match first {
            // The pane of the loose cards can be closed.
            Some(Card::Loose(card)) if self.focus_loose(card, None) => {}
            Some(Card::Loose(_)) | None => self.focus_caret_line(),
            Some(card) => {
                if let Some(line) = line_of(card) {
                    let face = self.face();
                    // The text a chapter starts with is no line of its own.
                    if !face.is_some_and(|face| face.focus_line(line, None)) {
                        self.focus_line(Line::Chapter(line.chapter()), None);
                    }
                }
            }
        }
    }

    /// Puts the caret in a loose card; `false` when none is on screen.
    fn focus_loose(&self, card: Uuid, offset: Option<usize>) -> bool {
        let faces: Vec<_> = self.faces.borrow().iter().map(|b| b.face.clone()).collect();
        faces.iter().any(|face| face.focus_loose(card, offset))
    }

    /// Gives a chapter the title, or a scene the heading, typed in its line.
    fn rename(&self, line: Line, title: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let chapter = match line {
            Line::Chapter(chapter) => chapter,
            Line::Section(scene) => {
                return structure_writes::write_heading(&editor, &self.undo_toast, scene, title);
            }
        };
        self.undo_toast.dismiss();
        let request = StructuralRequest::Rename {
            chapter,
            title: (!title.is_empty()).then(|| title.to_owned()),
        };
        let result = editor.session().borrow_mut().execute(request);
        match result {
            Ok(Some(_)) => {
                editor.pump().rearm();
                editor.queue_chrome();
            }
            Ok(None) => {}
            Err(error) => structure_writes::show_failure(&editor, &error),
        }
    }

    /// Writes the sketch the author is typing.
    fn write_sketch(&self, of: SketchOf, text: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if !structure_writes::write_sketch(&editor, &self.undo_toast, of, text) {
            // The field shows the sketch again: what is shown is stale.
            self.shown.replace(None);
            self.shown_loose.replace(None);
        }
    }

    /// Writes a title that is still being typed into the book.
    pub(super) fn commit_fields(&self) {
        if let Some(face) = self.face() {
            face.commit_title();
        }
    }

    /// Whether the change of `step`, which Undo or Redo has just made, shows here:
    /// the caller then leaves the view on screen and calls
    /// [`StructureTools::follow`].
    ///
    /// A change of the words alone shows in the text, where the author reads it.
    pub(super) fn shows(&self, step: &HistoryStep) -> bool {
        let Some(editor) = self.editor.upgrade() else {
            return false;
        };
        let is_section = |note: &stesura_core::editing_session::NotePlace| {
            matches!(note.note.target, NoteTarget::Section(_))
        };
        if let Some(place) = &step.note {
            // The BOOK pane shows the sketch of a chapter in every other view.
            let is_loose = loose_target(&editor.session().borrow(), place.note.target);
            let here = self.is_shown(&editor) || is_section(place) || is_loose.is_some();
            return place.note.role == NoteRole::Outline && here;
        }
        let outline = editor.session().borrow().manuscript().outline();
        self.is_shown(&editor) && {
            let shown = self.shown.borrow();
            !same_structure(&outline, shown.as_deref().unwrap_or_default())
        }
    }

    /// Shows the view with the caret where `step` changed something.
    pub(super) fn follow(self: &Rc<Self>, step: &HistoryStep) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let (line, offset, loose) = {
            let session = editor.session().borrow();
            match &step.note {
                Some(place) => {
                    let target = place.note.target;
                    let loose = loose_target(&session, target);
                    let line = note_line(&session, target).filter(|_| loose.is_none());
                    (line, Some(place.offset), loose)
                }
                None if step.report.structure_changed => {
                    (Some(Line::Chapter(step.caret.chapter)), None, None)
                }
                None => (Some(line_at(&session, step.caret)), None, None),
            }
        };
        editor.page().hosts.views.show(STRUCTURE);
        // After the caller has written the step into the page and the panes, and
        // after the idle that follows the focus of the sheet.
        let weak = Rc::downgrade(self);
        before_input::run(move || {
            let Some(this) = weak.upgrade() else {
                return;
            };
            this.refresh();
            if let Some(card) = loose {
                // With the pane closed the sketch is written, out of sight.
                this.focus_loose(card, offset);
            } else if let Some(line) = line {
                this.focus_line(line, offset);
            }
        });
    }

    /// The face on screen, for the smoke.
    pub(super) fn visible_face(&self) -> Option<Rc<dyn StructureFace>> {
        self.face()
    }
}

fn callbacks(weak: &Weak<StructureTools>) -> Callbacks {
    let (title, sketch, key, line) = (weak.clone(), weak.clone(), weak.clone(), weak.clone());
    let (edit, cards, loose) = (weak.clone(), weak.clone(), weak.clone());
    Callbacks {
        on_title: Box::new(move |line, text| {
            if let Some(this) = title.upgrade() {
                this.rename(line, text);
            }
        }),
        on_sketch: Box::new(move |line, text| {
            if let Some(this) = sketch.upgrade() {
                this.write_sketch(line.sketch(), text);
            }
        }),
        on_key: Box::new(move |line, pressed| {
            if let Some(this) = key.upgrade() {
                this.dispatch(line, pressed);
            }
        }),
        on_edit: Box::new(move |dropped| {
            // After the drop has ended, which the change of the lines would break.
            let edit = edit.clone();
            before_input::run(move || {
                if let Some(this) = edit.upgrade() {
                    this.commit_fields();
                    this.run_edit(dropped);
                }
            });
        }),
        on_cards: Box::new(move |asked| {
            // As for a drop.
            let cards = cards.clone();
            before_input::run(move || {
                if let Some(this) = cards.upgrade() {
                    this.commit_fields();
                    this.run_cards(&asked);
                }
            });
        }),
        on_loose_sketch: Box::new(move |card, text| {
            if let Some(this) = loose.upgrade() {
                this.write_sketch(SketchOf::Loose(card), text);
            }
        }),
        on_line: Box::new(move |entered| {
            if let Some(this) = line.upgrade() {
                this.line_entered(entered);
            }
        }),
    }
}

/// The loose card whose sketch is the note on `target`.
fn loose_target(session: &EditingSession, target: NoteTarget) -> Option<Uuid> {
    let id = match target {
        NoteTarget::Chapter(id) => id,
        NoteTarget::Section(id) => id.uuid(),
        NoteTarget::Book | NoteTarget::Anchor(_) => return None,
    };
    let mut loose = session.manuscript().items().loose().iter();
    loose.find(|card| card.id == id).map(|card| card.id)
}

/// The line whose sketch is the note on `target`.
pub(super) fn note_line(session: &EditingSession, target: NoteTarget) -> Option<Line> {
    match target {
        NoteTarget::Chapter(chapter) => Some(Line::Chapter(chapter)),
        NoteTarget::Section(id) => {
            let start = session.manuscript().section_start(id)?;
            Some(line_at(session, start))
        }
        NoteTarget::Book | NoteTarget::Anchor(_) => None,
    }
}
