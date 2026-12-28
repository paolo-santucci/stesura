//! The GTK-free core of the shell hosts: who registered an item, why a
//! registration is refused, and the canonical slot orders.
//!
//! A host is a small ordered registry that a window part owns (the view
//! switcher, the MARGIN sections, the menus). Modules register items into it by
//! string id and order, and remove them by owner, so that no module needs to
//! know its siblings. The widgets of each host live in their own file.

#![allow(
    dead_code,
    reason = "the host core is consumed by the host widgets and the feature modules of the following tasks of Milestone 6A"
)]

pub(super) mod aid_host;
pub(super) mod margin_host;
pub(super) mod menu_host;
pub(super) mod offer_host;
pub(super) mod ordered;
pub(super) mod page_host;
pub(super) mod slots;
pub(super) mod status_host;
pub(super) mod view_host;

use super::export_format::FormatItem;
use super::export_page::ExportPage;
use super::footnote_face::FootnoteItem;
use super::look_face::LookItem;
use super::note_pages_face::NotePagesItem;
use super::sections_face::SectionsItem;
use super::structure_face::FaceItem;
use aid_host::{AidHost, WritingAid};
use margin_host::{MarginHost, MarginSection};
use menu_host::{ChoiceRow, MenuEntry, MenuHost};
use offer_host::OfferHost;
use page_host::{PageHost, PageItem};
use slots::{
    AID_HOST, EXPORT_HOST, EXPORT_PAGE_HOST, FOOTNOTE_HOST, LOOK_HOST, MAIN_MENU_HOST, MARGIN_HOST,
    NOTE_PAGES_HOST, PAGE_HOST, ROW_MENU_HOST, SECTIONS_HOST, STATUS_HOST, STRUCTURE_HOST,
    VIEW_HOST,
};
use status_host::{StatusHost, StatusItem};
use view_host::{ViewHost, ViewItem};

/// The books an item is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum Books {
    #[default]
    Any,
    /// Every book but a screenplay.
    Prose,
    /// Screenplays alone (SCR-01).
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only the screenplay has something for them alone")
    )]
    Screenplays,
}

impl Books {
    /// Whether an item for these is there in a screenplay, or in another book.
    pub(in crate::ui) fn include(self, is_script: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Prose => !is_script,
            Self::Screenplays => is_script,
        }
    }
}

/// Who registered an item. Removing by owner is how a module turns itself off
/// without touching the items of the shell or of other modules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    /// The application shell itself; its items are never removed while the
    /// window content lives.
    Shell,
    /// An optional feature, named by its registry id.
    Feature(&'static str),
}

/// Why a registration is refused. A refused registration changes nothing.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum HostError {
    /// The slot id names no host, or no section of a menu host.
    UnknownSlot(String),
    /// The id is already registered in that host or menu section.
    DuplicateId(&'static str),
    /// The item kind does not fit the slot, for example a view sent to a menu slot.
    WrongKind {
        /// The slot id the item was sent to.
        slot: String,
    },
}

/// What a module offers to the window, before it is addressed to a host.
pub(super) enum HostItem {
    /// A view of the switcher; slot `view`.
    View(ViewItem),
    /// A layout of the text; slot `page`.
    Page(PageItem),
    /// A section of the MARGIN pane; slot `margin`.
    Margin(MarginSection),
    /// An entry of a menu; slot `main-menu.<section>` or `row-menu.<group>`.
    Menu(MenuEntry),
    /// A row of icons in a menu; slot `main-menu.<section>`.
    Choices(ChoiceRow),
    /// A way to show the structure of the book; slot `structure`.
    Face(FaceItem),
    /// A way to show the sections of a chapter in MARGIN; slot `sections`.
    Sections(SectionsItem),
    /// A way to write a footnote; slot `footnote`.
    Footnote(FootnoteItem),
    /// A format a book is exported in; slot `export`.
    Format(FormatItem),
    /// A page of the export for agents and printers; slot `export-page`.
    ExportPage(ExportPage),
    /// A look of the paragraphs with a command; slot `look`.
    Look(LookItem),
    /// A page of notes for each chapter; slot `note-pages`.
    NotePages(NotePagesItem),
    /// What accompanies the writing for as long as the book is open; slot `aid`.
    Aid(WritingAid),
    /// What comes before the words in the corner status; slot `status`.
    Status(StatusItem),
}

/// The ids held by each host, in display order. Two reports of the same
/// hosts are equal exactly when no host changed between them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HostsReport {
    /// The view ids.
    pub(super) views: Vec<&'static str>,
    /// The ids of the page layouts of the modules.
    pub(super) pages: Vec<&'static str>,
    /// The MARGIN section ids.
    pub(super) margin: Vec<&'static str>,
    /// The linked main menu sections, each with its entry ids.
    pub(super) main_menu: Vec<(&'static str, Vec<&'static str>)>,
    /// The linked row menu groups, each with its entry ids.
    pub(super) row_menu: Vec<(&'static str, Vec<&'static str>)>,
    /// The face ids of the structure view.
    pub(super) faces: Vec<&'static str>,
    /// The ids of the ways to show the sections of a chapter in MARGIN.
    pub(super) sections: Vec<&'static str>,
    /// The ids of the ways to write a footnote.
    pub(super) footnotes: Vec<&'static str>,
    /// The ids of the formats a book is exported in.
    pub(super) formats: Vec<&'static str>,
    /// The ids of the export pages for agents and printers.
    pub(super) export_pages: Vec<&'static str>,
    /// The ids of the looks whose command a module offers.
    pub(super) looks: Vec<&'static str>,
    /// The ids of the offers of a notes page for each chapter.
    pub(super) note_pages: Vec<&'static str>,
    /// The ids of the writing aids.
    pub(super) aids: Vec<&'static str>,
    /// The ids of the tools of the corner status.
    pub(super) status: Vec<&'static str>,
}

/// The hosts of one book window, addressed by slot id. Cloning shares
/// the hosts.
///
/// This type knows the host ids and nothing else: it names no feature and no
/// module, so a module reaches the window only through a slot string.
#[derive(Clone)]
pub(super) struct BookHosts {
    /// The view switcher.
    pub(super) views: ViewHost,
    /// The layouts of the text.
    pub(super) pages: PageHost,
    /// The MARGIN pane sections.
    pub(super) margin: MarginHost,
    /// The main menu.
    pub(super) main_menu: MenuHost,
    /// The row menu of the book pane.
    pub(super) row_menu: MenuHost,
    /// The faces of the structure view.
    pub(super) faces: OfferHost<FaceItem>,
    /// The ways to show the sections of a chapter in the MARGIN pane.
    pub(super) sections: OfferHost<SectionsItem>,
    /// The ways to write a footnote; the first one is used.
    pub(super) footnotes: OfferHost<FootnoteItem>,
    /// The formats a book is exported in: those of the shell, then those of the modules.
    pub(super) formats: OfferHost<FormatItem>,
    /// The export pages for agents and printers.
    pub(super) export_pages: OfferHost<ExportPage>,
    /// The looks whose command a module offers.
    pub(super) looks: OfferHost<LookItem>,
    /// The offers of a notes page for each chapter.
    pub(super) note_pages: OfferHost<NotePagesItem>,
    /// What accompanies the writing.
    pub(super) aids: AidHost,
    /// The corner status.
    pub(super) status: StatusHost,
}

impl BookHosts {
    /// Registers `item` in the host that `slot` names: `view`, `page`, `margin`, `structure`,
    /// `sections`, `footnote`, `export`, `export-page`, `look`, `note-pages`, `status`, `aid`, `main-menu.<section>` or `row-menu.<group>`.
    ///
    /// The slot is parsed first, then the kind of the item is checked against
    /// it, then the host registers the item. A menu section that the slot
    /// table lacks is reported by the menu host, after the kind check.
    ///
    /// # Errors
    ///
    /// `HostError::UnknownSlot` when `slot` names no host, or a menu slot has
    /// no section part; `HostError::WrongKind` when the item kind does not fit
    /// the host; `HostError::DuplicateId` when the host holds that id. No host
    /// changes on error.
    pub(super) fn register(&self, slot: &str, item: HostItem) -> Result<(), HostError> {
        let wrong_kind = || HostError::WrongKind {
            slot: slot.to_owned(),
        };
        let (host, section) = match slot.split_once('.') {
            Some((host, section)) if !section.is_empty() => (host, Some(section)),
            Some(_) => return Err(HostError::UnknownSlot(slot.to_owned())),
            None => (slot, None),
        };
        match (host, section, item) {
            (VIEW_HOST, None, HostItem::View(view)) => self.views.add(view),
            (PAGE_HOST, None, HostItem::Page(page)) => self.pages.add(page),
            (MARGIN_HOST, None, HostItem::Margin(section)) => self.margin.add(section),
            (STRUCTURE_HOST, None, HostItem::Face(face)) => self.faces.add(face),
            (SECTIONS_HOST, None, HostItem::Sections(item)) => self.sections.add(item),
            (FOOTNOTE_HOST, None, HostItem::Footnote(item)) => self.footnotes.add(item),
            (EXPORT_HOST, None, HostItem::Format(item)) => self.formats.add(item),
            (EXPORT_PAGE_HOST, None, HostItem::ExportPage(item)) => self.export_pages.add(item),
            (LOOK_HOST, None, HostItem::Look(item)) => self.looks.add(item),
            (NOTE_PAGES_HOST, None, HostItem::NotePages(item)) => self.note_pages.add(item),
            (AID_HOST, None, HostItem::Aid(aid)) => self.aids.add(aid),
            (STATUS_HOST, None, HostItem::Status(item)) => self.status.add(item),
            (MAIN_MENU_HOST, Some(section), HostItem::Menu(entry)) => self
                .main_menu
                .add(section, entry)
                .map_err(|error| Self::full_slot(error, slot)),
            (MAIN_MENU_HOST, Some(section), HostItem::Choices(row)) => self
                .main_menu
                .add_row(section, row)
                .map_err(|error| Self::full_slot(error, slot)),
            (ROW_MENU_HOST, Some(section), HostItem::Menu(entry)) => self
                .row_menu
                .add(section, entry)
                .map_err(|error| Self::full_slot(error, slot)),
            (
                VIEW_HOST | PAGE_HOST | MARGIN_HOST | STRUCTURE_HOST | SECTIONS_HOST | STATUS_HOST
                | FOOTNOTE_HOST | EXPORT_HOST | EXPORT_PAGE_HOST | LOOK_HOST | NOTE_PAGES_HOST
                | AID_HOST,
                None,
                _,
            ) => Err(wrong_kind()),
            (MAIN_MENU_HOST | ROW_MENU_HOST, Some(_), _) => Err(wrong_kind()),
            _ => Err(HostError::UnknownSlot(slot.to_owned())),
        }
    }

    /// Removes every item of `owner` from the hosts and returns how many
    /// were removed in total.
    pub(super) fn remove_owner(&self, owner: Owner) -> usize {
        self.views.remove_owner(owner)
            + self.pages.remove_owner(owner)
            + self.margin.remove_owner(owner)
            + self.main_menu.remove_owner(owner)
            + self.row_menu.remove_owner(owner)
            + self.faces.remove_owner(owner)
            + self.sections.remove_owner(owner)
            + self.footnotes.remove_owner(owner)
            + self.formats.remove_owner(owner)
            + self.export_pages.remove_owner(owner)
            + self.looks.remove_owner(owner)
            + self.note_pages.remove_owner(owner)
            + self.aids.remove_owner(owner)
            + self.status.remove_owner(owner)
    }

    /// The ids each host holds now, in display order.
    pub(super) fn describe(&self) -> HostsReport {
        HostsReport {
            views: self.views.ids(),
            pages: self.pages.ids(),
            margin: self.margin.ids(),
            main_menu: self.main_menu.sections(),
            row_menu: self.row_menu.sections(),
            faces: self.faces.ids(),
            sections: self.sections.ids(),
            footnotes: self.footnotes.ids(),
            formats: self.formats.ids(),
            export_pages: self.export_pages.ids(),
            looks: self.looks.ids(),
            note_pages: self.note_pages.ids(),
            aids: self.aids.ids(),
            status: self.status.ids(),
        }
    }

    /// A menu host names only its section in `UnknownSlot`; the caller of
    /// `register` addressed the full slot id, so that is what it is told.
    fn full_slot(error: HostError, slot: &str) -> HostError {
        match error {
            HostError::UnknownSlot(_) => HostError::UnknownSlot(slot.to_owned()),
            other => other,
        }
    }
}
