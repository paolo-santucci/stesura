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
use gtk::{gio, glib};
use stesura_core::editing_session::StructuralRequest;
use stesura_core::editing_session::{EditingSession, HistoryStep, SessionError, SketchOf};
use stesura_core::manuscript::{NoteRole, NoteTarget, OutlineChapter, Position, SectionId};
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::edit_bridge::sanitize_paste;
use super::hosts::slots::{order_of, STRUCTURE_HOST, VIEW_ORDER};
use super::hosts::view_host::ViewItem;
use super::hosts::{HostItem, Owner};
use super::structure_edit::{apply, line_at, plan, section_of, Command, Edit, Line, Plan};
use super::structure_face::{Callbacks, Menus, StructureFace};
use super::structure_keys::StructureKey;
use super::undo_toast::UndoToast;
use super::{error_text, failure_text, outline_face, page_place, step_render};

/// The id of the view.
const STRUCTURE: &str = "outline";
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
    /// The line that last had the focus since the view was shown.
    current: Cell<Option<Line>>,
}

fn view_title() -> String {
    gettext("Structure")
}

/// The entries the context menu of a line adds, for the kind of line that
/// `convert` changes into the other.
fn line_menu(convert: (&str, &str)) -> gio::Menu {
    let menu = gio::Menu::new();
    let section = |entries: &[(String, &str)]| {
        let section = gio::Menu::new();
        for (label, action) in entries {
            section.append(Some(label), Some(&format!("{GROUP}.{action}")));
        }
        menu.append_section(None, &section);
    };
    section(&[(gettext("Go to Text"), "open")]);
    section(&[
        (gettext("New Chapter"), "new-chapter"),
        (gettext("New Section"), "new-section"),
        (convert.0.to_owned(), convert.1),
    ]);
    section(&[
        (gettext("Move Up"), "move-up"),
        (gettext("Move Down"), "move-down"),
    ]);
    menu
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

fn menus() -> Menus {
    Menus {
        chapter: line_menu((&gettext("Make It a Section"), "to-section")),
        section: line_menu((&gettext("Make It a Chapter"), "to-chapter")),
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
            current: Cell::new(None),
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
        let offers = editor.page().hosts.faces.items();
        // A title that is typed on a face that goes away is still the author's.
        self.commit_fields();
        let visible = self.switch.active_name();
        let old = self.faces.take();
        let mut faces = Vec::with_capacity(offers.len());
        for offer in &offers {
            let kept = old.iter().find(|built| built.id == offer.id).cloned();
            let built = kept.unwrap_or_else(|| {
                let face = (offer.build)(callbacks(&Rc::downgrade(self)), menus());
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
        // The view gets the focus when it is shown, when the BOOK pane goes to a
        // chapter and when F6 comes back: the caret then goes to its line. Coming
        // from a line, backwards, it keeps the focus, so that the next step leaves.
        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(self);
        focus.connect_enter(move |_| {
            let weak = weak.clone();
            glib::idle_add_local_once(move || {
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
            }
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
        let Some(face) = self.face() else {
            return;
        };
        let zoom = editor.view().zoom();
        face.set_zoom(zoom);
        let percent = format!("{:.0}", zoom * 100.0);
        let label = pgettext("zoom", "{percent} %").replace("{percent}", &percent);
        self.zoom.set_label(&label);
        let outline = editor.session().borrow().manuscript().outline();
        if self.shown.borrow().as_ref() != Some(&outline) {
            face.show(&outline);
            self.shown.replace(Some(outline));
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

    fn focus_line(&self, line: Line, offset: Option<usize>) {
        if let Some(face) = self.face() {
            face.focus_line(line, offset);
        }
    }

    /// The focus entered `line`: the caret of the manuscript goes there, unless it
    /// is in the text of the line already.
    fn line_entered(&self, line: Line) {
        self.current.set(Some(line));
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(caret) = page_place::caret(&editor) else {
            return;
        };
        let is_there = match line {
            Line::Chapter(chapter) => chapter == caret.chapter,
            Line::Section(_) => line_at(&editor.session().borrow(), caret) == line,
        };
        if is_there {
            return;
        }
        if let Some(place) = self.start_of(line) {
            page_place::put_caret(&editor, place);
        }
    }

    /// The first letter of `line`.
    fn start_of(&self, line: Line) -> Option<Position> {
        let (chapter, offset) = match line {
            Line::Chapter(chapter) => (chapter, 0),
            Line::Section(place) => {
                let shown = self.shown.borrow();
                (place.chapter, section_of(shown.as_ref()?, place)?.start)
            }
        };
        Some(Position { chapter, offset })
    }

    /// Runs `key` on `line` once the signal that asked for it has ended.
    fn dispatch(self: &Rc<Self>, line: Line, key: StructureKey) {
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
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
        if let (Some(editor), Some(place)) = (self.editor.upgrade(), self.start_of(line)) {
            page_place::go_to(&editor, place);
        }
    }

    /// Runs `command` on `line`, or tells why it does not apply.
    fn run(&self, line: Line, command: Command) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let outline = editor.session().borrow().manuscript().outline();
        let plan = plan(&outline, line, command);
        if let Some(reason) = plan.refusal() {
            (editor.page().toast)(&reason);
        }
        if let Plan::Run(edit) = plan {
            self.run_edit(edit);
        }
    }

    /// Makes `edit` and leaves the caret in the line it changed.
    fn run_edit(&self, edit: Edit) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        let result = apply(&mut editor.session().borrow_mut(), edit);
        match result {
            Ok(Some(applied)) => {
                step_render::present_behind(&editor, &applied.step);
                self.focus_line(applied.line, None);
            }
            Ok(None) => {}
            Err(error) => show_failure(&editor, &error),
        }
    }

    /// Gives a chapter the title typed in its line.
    fn rename(&self, chapter: Uuid, title: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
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
            Err(error) => show_failure(&editor, &error),
        }
    }

    /// Writes the sketch the author is typing.
    fn write_sketch(&self, line: Line, text: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        let of = match line {
            Line::Chapter(chapter) => SketchOf::Chapter(chapter),
            Line::Section(place) => SketchOf::Section(place),
        };
        let result = {
            let mut session = editor.session().borrow_mut();
            session.write_sketch(of, sanitize_paste(text).as_ref())
        };
        match result {
            Ok(true) => {
                editor.pump().rearm();
                editor.queue_chrome();
            }
            Ok(false) => {}
            Err(error) => {
                (editor.page().toast)(&error_text::message(&error));
                // The field shows the sketch again: what is shown is stale.
                self.shown.replace(None);
                editor.queue_chrome();
            }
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
            let here = self.is_shown(&editor) || is_section(place);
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
        let (line, offset) = {
            let session = editor.session().borrow();
            match &step.note {
                Some(place) => (note_line(&session, place.note.target), Some(place.offset)),
                None if step.report.structure_changed => {
                    (Some(Line::Chapter(step.caret.chapter)), None)
                }
                None => (Some(line_at(&session, step.caret)), None),
            }
        };
        editor.page().hosts.views.show(STRUCTURE);
        // After the caller has written the step into the page and the panes, and
        // after the idle that follows the focus of the sheet.
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let (Some(this), Some(line)) = (weak.upgrade(), line) {
                this.refresh();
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
    let edit = weak.clone();
    Callbacks {
        on_title: Box::new(move |chapter, text| {
            if let Some(this) = title.upgrade() {
                this.rename(chapter, text);
            }
        }),
        on_sketch: Box::new(move |line, text| {
            if let Some(this) = sketch.upgrade() {
                this.write_sketch(line, text);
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
            glib::idle_add_local_once(move || {
                if let Some(this) = edit.upgrade() {
                    this.commit_fields();
                    this.run_edit(dropped);
                }
            });
        }),
        on_line: Box::new(move |entered| {
            if let Some(this) = line.upgrade() {
                this.line_entered(entered);
            }
        }),
    }
}

/// The line whose sketch is the note on `target`.
fn note_line(session: &EditingSession, target: NoteTarget) -> Option<Line> {
    match target {
        NoteTarget::Chapter(chapter) => Some(Line::Chapter(chapter)),
        NoteTarget::Section(id) => {
            let start = session.manuscript().section_start(id)?;
            Some(line_at(session, start))
        }
        NoteTarget::Book | NoteTarget::Anchor(_) => None,
    }
}

/// Tells a failed session call: a rejection as a toast, a storage failure through
/// the banner. The page is compared with the session either way, because a failed
/// write can have moved the text.
fn show_failure(editor: &BookEditor, error: &SessionError) {
    if matches!(error, SessionError::Rejected(_)) {
        (editor.page().toast)(&failure_text::session_error(error));
    }
    editor.verify_full();
    editor.refresh_chrome();
    editor.pump().rearm();
}
