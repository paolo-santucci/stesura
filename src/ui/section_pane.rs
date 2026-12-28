//! The sections of the caret's chapter in the MARGIN pane (OUT-08, mockup 01):
//! the group that a module draws beside the page, and the row that adds a section.
//!
//! What the pane shows is what the Structure view shows, and an edit here is the
//! same step of the one Undo history. The pane follows the caret (UX-17); a field
//! that takes the focus brings the caret of the manuscript to its section.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::editing_session::HistoryStep;
use stesura_core::manuscript::{NoteRole, NoteTarget, SectionPlace};
use stesura_core::page_kind::ChapterKind;

use super::book_editor::BookEditor;
use super::hosts::margin_host::MarginSection;
use super::hosts::slots::MARGIN_HOST;
use super::hosts::HostItem;
use super::sections_face::{Callbacks, ChapterSections, SectionsFace};
use super::structure_edit::{line_at, Edit, Line};
use super::structure_view::{note_line, STRUCTURE};
use super::undo_toast::UndoToast;
use super::{before_input, page_place, structure_writes, style};

/// The group on the pane, built from an offer of the host.
#[derive(Clone)]
struct Built {
    id: &'static str,
    face: Rc<dyn SectionsFace>,
}

/// The sections of one open book beside its page.
pub(super) struct SectionTools {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    add_row: gtk::Button,
    built: RefCell<Option<Built>>,
    /// What the group shows, or `None` when it is out of date.
    shown: RefCell<Option<ChapterSections>>,
}

impl SectionTools {
    /// Adds the row to the pane and the group once a module offers one.
    pub(super) fn install(editor: &Rc<BookEditor>, undo_toast: Rc<UndoToast>) -> Rc<Self> {
        let add_row = style::add_row(&pgettext("command", "New Section"));
        add_row.set_widget_name("new-section");
        editor.page().margin_pane.add_bottom_row(&add_row);
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            undo_toast,
            add_row,
            built: RefCell::new(None),
            shown: RefCell::new(None),
        });
        let weak = Rc::downgrade(&this);
        this.add_row.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.add_section();
            }
        });
        let refresh = |weak: Weak<Self>| {
            move || {
                if let Some(this) = weak.upgrade() {
                    this.refresh();
                }
            }
        };
        editor.connect_chrome_refreshed(refresh(Rc::downgrade(&this)));
        editor.connect_caret_moved(refresh(Rc::downgrade(&this)));
        let hosts = &editor.page().hosts;
        let on_view = refresh(Rc::downgrade(&this));
        hosts
            .views
            .stack()
            .connect_visible_child_name_notify(move |_| on_view());
        let weak = Rc::downgrade(&this);
        hosts.sections.connect_offers(move || {
            if let Some(this) = weak.upgrade() {
                this.follow_offers();
            }
        });
        this.follow_offers();
        this.refresh();
        this
    }

    /// Builds the group of the first offer, or lets go of the one whose offer is
    /// gone: the host has taken its widget out of the pane by then.
    fn follow_offers(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let hosts = &editor.page().hosts;
        let offer = hosts.sections.items().into_iter().next();
        let old = self.built.borrow().as_ref().map(|built| built.id);
        if old == offer.as_ref().map(|offer| offer.id) {
            return;
        }
        self.shown.replace(None);
        let built = offer.map(|offer| {
            let face = (offer.build)(callbacks(&Rc::downgrade(self)));
            let section = MarginSection {
                id: offer.id,
                owner: offer.owner,
                order: offer.order,
                heading: || gettext("Sections"),
                widget: face.widget(),
            };
            hosts
                .register(MARGIN_HOST, HostItem::Margin(section))
                .expect("one group is on the pane at a time");
            // A pane that is closed does no work; it catches up when it opens.
            let weak = Rc::downgrade(self);
            face.widget().connect_map(move |_| {
                if let Some(this) = weak.upgrade() {
                    this.refresh();
                }
            });
            Built { id: offer.id, face }
        });
        self.built.replace(built);
        self.refresh();
    }

    pub(super) fn face(&self) -> Option<Rc<dyn SectionsFace>> {
        self.built.borrow().as_ref().map(|built| built.face.clone())
    }

    /// Brings the group up to date. The Structure view shows the same sections, so
    /// the pane has none beside it.
    fn refresh(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        // A Part and the pages at the front and at the back have no sections.
        let has_sections = page_place::caret(&editor).is_some_and(|caret| {
            let session = editor.session().borrow();
            let role = session.manuscript().role_of(caret.chapter);
            // The scenes of a screenplay are in the BOOK pane.
            role.is_some_and(|role| role.kind.tells_story() && role.kind != ChapterKind::Screenplay)
        });
        let is_beside = has_sections && editor.page().hosts.views.visible() != STRUCTURE;
        self.add_row.set_visible(is_beside);
        let Some(face) = self.face() else {
            return;
        };
        face.widget().set_visible(is_beside);
        if !is_beside || !face.widget().is_mapped() {
            return;
        }
        let Some(now) = sections_at_caret(&editor) else {
            return;
        };
        if self.shown.borrow().as_ref() != Some(&now) {
            face.show(&now);
            self.shown.replace(Some(now));
        }
    }

    /// Adds a section after the one of the caret. The author goes on where they
    /// can say what happens in it: on its card or, without cards, on the page.
    fn add_section(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(caret) = page_place::caret(&editor) else {
            return;
        };
        let line = line_at(&editor.session().borrow(), caret);
        // The text that is the chapter's own comes before its sections.
        let index = match line {
            Line::Chapter(_) => 1,
            Line::Section(place) => place.index + 1,
        };
        let edit = Edit::NewSection(SectionPlace {
            chapter: line.chapter(),
            index,
        });
        let made = structure_writes::run_edit(&editor, &self.undo_toast, edit);
        let Some(made) = made else {
            return;
        };
        let on_card = self.face().is_some_and(|face| face.focus_line(made, None));
        if !on_card {
            self.open(made);
        }
    }

    fn open(&self, line: Line) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if let Some(place) = structure_writes::start_of(&editor, line) {
            page_place::go_to(&editor, place);
        }
    }

    fn write_sketch(&self, line: Line, text: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if !structure_writes::write_sketch(&editor, &self.undo_toast, line.sketch(), text) {
            // The field shows the sketch again: what is shown is stale.
            self.shown.replace(None);
        }
    }

    /// Whether the change of `step`, which Undo or Redo has just made, shows here:
    /// the caller then calls [`SectionTools::follow`]. The sketch of a chapter is
    /// in the BOOK pane too, so it shows here only while the author works here.
    pub(super) fn shows(&self, step: &HistoryStep) -> bool {
        let (Some(place), Some(face)) = (&step.note, self.face()) else {
            return false;
        };
        let widget = face.widget();
        let in_text = self.editor.upgrade().is_some_and(|editor| {
            let session = editor.session().borrow();
            note_line(&session, place.note.target).is_some()
        });
        let is_here = match place.note.target {
            // The sketch of a loose card is beside the Structure view.
            NoteTarget::Section(_) => in_text,
            _ => widget.focus_child().is_some(),
        };
        place.note.role == NoteRole::Outline && widget.is_mapped() && is_here
    }

    /// Puts the caret where `step` changed a sketch.
    pub(super) fn follow(self: &Rc<Self>, step: &HistoryStep) {
        let (Some(editor), Some(place)) = (self.editor.upgrade(), &step.note) else {
            return;
        };
        let line = note_line(&editor.session().borrow(), place.note.target);
        let Some(line) = line else {
            return;
        };
        let offset = place.offset;
        // After the caller has written the step into the page and the panes.
        let weak = Rc::downgrade(self);
        before_input::run(move || {
            let Some(this) = weak.upgrade() else {
                return;
            };
            if let Some(editor) = this.editor.upgrade() {
                structure_writes::enter_line(&editor, line);
                editor.refresh_chrome();
            }
            if let Some(face) = this.face() {
                face.focus_line(line, Some(offset));
            }
        });
    }
}

/// The chapter that holds the caret, as the group shows it.
fn sections_at_caret(editor: &BookEditor) -> Option<ChapterSections> {
    let caret = page_place::caret(editor)?;
    let session = editor.session().borrow();
    let manuscript = session.manuscript();
    let chapter = manuscript.outline_of(caret.chapter)?;
    let current = chapter.section_at(caret.offset);
    Some(ChapterSections {
        current: current.map(|section| section.place.index),
        chapter,
    })
}

fn callbacks(weak: &Weak<SectionTools>) -> Callbacks {
    let (sketch, line, open) = (weak.clone(), weak.clone(), weak.clone());
    Callbacks {
        on_sketch: Box::new(move |line, text| {
            if let Some(this) = sketch.upgrade() {
                this.write_sketch(line, text);
            }
        }),
        on_line: Box::new(move |entered| {
            let editor = line.upgrade().and_then(|this| this.editor.upgrade());
            if let Some(editor) = editor {
                structure_writes::enter_line(&editor, entered);
            }
        }),
        on_open: Box::new(move |line| {
            // Once the signal that asked for it has ended.
            let open = open.clone();
            before_input::run(move || {
                if let Some(this) = open.upgrade() {
                    this.open(line);
                }
            });
        }),
    }
}
