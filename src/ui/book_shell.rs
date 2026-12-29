//! What one open book installs on the window.
//!
//! [`BookEditor`] owns the session and the page; the modules that act on it
//! each ask to be connected: the edit bridge on the buffer, the Enter
//! controller on the page, and the edit, chapter and navigation actions on the
//! window. [`BookShell::install`] does that once per opened book and
//! [`BookShell::uninstall`] takes the actions and accelerators away again, so the
//! next book starts from a window that holds nothing of the last.
//!
//! The accelerators of the shortcut table are application accelerators and are
//! set once for the window by [`install_accelerators`]; only the navigation
//! actions clear and set their own per book.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::storage::{BookFormat, DeviceSettings, Library};

use super::accelerators::{validate, Scope, Section, ShortcutEntry, SHORTCUTS};
use super::book_commands::BookCommands;
use super::book_editor::BookEditor;
use super::caret_memory::CaretMemory;
use super::chapter_actions::ChapterActions;
#[cfg(feature = "more-exports")]
use super::chapter_import::ChapterImport;
use super::darling_tools::DarlingTools;
use super::edit_actions::{EditAction, EditActions, StepRenderer};
use super::edit_bridge;
use super::embedded_widgets;
use super::enter_controller::{self, EnterController};
use super::find_tools::FindTools;
use super::footnote_marks::FootnoteMarks;
use super::footnote_tools::FootnoteTools;
use super::hosts::aid_host::{AidContext, ShowMode};
use super::hosts::menu_host::{table_entry, MenuEntry, MenuHost};
use super::hosts::page_host::PageText;
use super::hosts::status_host::StatusBook;
use super::hosts::{BookHosts, Books};
use super::look_store::LookStore;
use super::manuscript_view::{CopyHandler, PasteHandler};
use super::navigation_actions::{Chrome, NavigationActions};
use super::note_tools::NoteTools;
use super::output_tools::OutputTools;
use super::passage_clipboard::{self, PasteAsHandler};
use super::placeholder_tools::PlaceholderTools;
use super::section_pane::SectionTools;
use super::sketch_page::SketchPage;
use super::snapshot_tools::SnapshotTools;
use super::spelling_tools::SpellingTools;
use super::structure_view::StructureTools;
use super::typed_character::TypedCharacter;
use super::undo_toast::UndoToast;
use super::{return_to_text, step_render, typing_correction};

/// The installed actions and controllers of one open book.
///
/// The values are held here because the closures of the actions only hold them
/// weakly; dropping the shell with the editor frees both.
pub(super) struct BookShell {
    edit_actions: Rc<EditActions>,
    chapter_actions: Rc<ChapterActions>,
    placeholders: Rc<PlaceholderTools>,
    notes: Rc<NoteTools>,
    structure: Rc<StructureTools>,
    sections: Rc<SectionTools>,
    sketches: Rc<SketchPage>,
    footnotes: Rc<FootnoteTools>,
    footnote_marks: Rc<FootnoteMarks>,
    darlings: Rc<DarlingTools>,
    snapshots: Rc<SnapshotTools>,
    #[cfg(feature = "more-exports")]
    chapter_import: Rc<ChapterImport>,
    spelling: Rc<SpellingTools>,
    find: Rc<FindTools>,
    navigation: Rc<NavigationActions>,
    /// Absent where Stesura has no compiler for the pages.
    output: Rc<OutputTools>,
    /// The hosts of the page, kept to take the view actions away again.
    hosts: BookHosts,
    // The bridge is kept alive by the buffer's handlers and the controller by the
    // view; the handles are kept so that the owner of the shell is visible.
    _enter: EnterController,
    _typing: TypedCharacter,
}

impl BookShell {
    /// Connects the book's page and installs its actions on `window`.
    ///
    /// * `library`: where the spelling settings are.
    /// * `looks`: where the settings of the page are.
    /// * `memory`: the caret memory of the whole run, shared by every book.
    /// * `show_toast`: presents a toast in the window's overlay.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
        library: Library,
        looks: LookStore,
        memory: Rc<CaretMemory>,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Self {
        // The renderer holds the editor weakly: the actions it is given are
        // owned by the shell, which the editor never owns.
        let weak = Rc::downgrade(editor);
        let render: StepRenderer = Rc::new(move |step| {
            weak.upgrade()
                .is_some_and(|editor| step_render::render(&editor, step))
        });

        let undo_toast = UndoToast::new(show_toast.clone());
        let selection_menu = selection_menu();
        let cutting = Rc::new(Cell::new(false));
        // Before the bridge: the deletion of a footnote is not one of text.
        let footnotes = FootnoteTools::install(
            editor,
            window,
            &selection_menu,
            undo_toast.clone(),
            cutting.clone(),
        );
        let bridge = edit_bridge::connect(editor, &editor.view().buffer());
        let typing = typing_correction::connect(editor);
        // After the bridge, which refuses deletions.
        embedded_widgets::leave_before_deletion(editor.view());
        let (copy, paste, paste_as) = passage_clipboard::connect(editor, bridge, cutting);
        let enter = enter_controller::connect(editor, render.clone());
        let placeholders = PlaceholderTools::install(editor, window, undo_toast.clone());
        let notes = NoteTools::install(editor, undo_toast.clone());
        let structure = StructureTools::install(editor, undo_toast.clone());
        let sections = SectionTools::install(editor, undo_toast.clone());
        let sketches = SketchPage::install(editor, window, undo_toast.clone());
        let footnote_marks = FootnoteMarks::install(editor);
        let darlings = DarlingTools::install(editor, window, undo_toast.clone());
        let context_menu = gio::Menu::new();
        let spelling = SpellingTools::install(
            editor,
            library.clone(),
            window,
            &context_menu,
            Rc::clone(&show_toast),
        );
        let find = FindTools::install(editor, window, undo_toast.clone());
        context_menu.append_section(None, &selection_menu);
        editor.view().set_extra_menu(Some(&context_menu));

        // Undo and Redo run from any view, so they go where the change is.
        let replay: StepRenderer = {
            let (editor, notes) = (Rc::downgrade(editor), Rc::downgrade(&notes));
            let structure = Rc::downgrade(&structure);
            let sections = Rc::downgrade(&sections);
            let render = render.clone();
            Rc::new(move |step| {
                let (Some(editor), Some(notes)) = (editor.upgrade(), notes.upgrade()) else {
                    return false;
                };
                // A change of the Darlings alone shows wherever the author is.
                let report = &step.report;
                let text = report.structure_changed || !report.chapters.is_empty();
                if step.note.is_none() && !text {
                    editor.refresh_chrome();
                    return true;
                }
                // Beside the page first: the author stays where the change shows.
                if let Some(sections) = sections.upgrade().filter(|pane| pane.shows(step)) {
                    sections.follow(step);
                    return render(step);
                }
                let structure = structure.upgrade().filter(|view| view.shows(step));
                match (structure, &step.note) {
                    (Some(structure), _) => structure.follow(step),
                    (None, Some(place)) => {
                        editor.refresh_chrome();
                        notes.reveal(place);
                    }
                    (None, None) => editor.show_manuscript(),
                }
                render(step)
            })
        };
        let commit_fields: Rc<dyn Fn()> = {
            let structure = Rc::downgrade(&structure);
            Rc::new(move || {
                if let Some(structure) = structure.upgrade() {
                    structure.commit_fields();
                }
            })
        };
        #[cfg(feature = "more-exports")]
        let chapter_import = ChapterImport::install(
            editor,
            window,
            undo_toast.clone(),
            Rc::clone(&commit_fields),
        );
        let snapshots = SnapshotTools::install(
            editor,
            window,
            library.clone(),
            &darlings,
            undo_toast.clone(),
            Rc::clone(&commit_fields),
        );
        let edit_actions = {
            let footnotes = Rc::downgrade(&footnotes);
            let field_takes = Rc::new(move |action| {
                let footnotes = footnotes.upgrade();
                footnotes.is_some_and(|footnotes| footnotes.take(action))
            });
            EditActions::install(editor, window, replay, commit_fields, field_takes)
        };
        let chapter_actions = ChapterActions::install(window, editor, undo_toast.clone(), render);
        let project = &editor.page().project;
        let chrome = Chrome {
            header: project.header().clone().upcast(),
            menu_button: project.menu_button().clone(),
            corner_status: project.corner_status().clone().upcast(),
            find_bar: find.bar().bar.clone().upcast(),
        };
        let navigation = NavigationActions::new(editor, chrome, memory);
        navigation.install(window, app);
        navigation.set_places({
            let (placeholders, notes) = (placeholders.clone(), notes.clone());
            move || {
                let mut places = placeholders.places();
                places.extend(notes.places());
                places
            }
        });
        return_to_text::install(editor);
        let hosts = editor.page().hosts.clone();
        hosts.views.install_actions(window, app);
        let text = page_text(editor, &sketches, (copy, paste, paste_as), context_menu);
        hosts.main_menu.set_script(text.is_script);
        hosts.pages.set_text(text.clone());
        hosts.pages.install_action(window);
        let status = status_book(
            editor,
            &navigation,
            library.clone(),
            looks.device().clone(),
            show_toast.clone(),
        );
        hosts.status.connect(status, window, app);
        let chosen = Rc::downgrade(editor);
        editor.page().project.connect_status_chosen(move || {
            let editor = chosen.upgrade();
            editor.is_some_and(|editor| editor.page().hosts.status.open())
        });
        let device = looks.device().clone();
        hosts.aids.open(AidContext {
            text,
            commands: BookCommands::new(editor, undo_toast),
            window: window.clone(),
            looks,
            show_toast: Rc::clone(&show_toast),
            desk: editor.page().project.desk().clone(),
            show_mode: show_mode(editor),
        });
        register_menu_section(&hosts.main_menu, "format", Section::Format);
        register_menu_section(&hosts.main_menu, "chapter", Section::Chapters);
        let output = OutputTools::install(editor, window, app, (library, device), show_toast);

        Self {
            edit_actions,
            chapter_actions,
            placeholders,
            notes,
            structure,
            sections,
            sketches,
            footnotes,
            footnote_marks,
            darlings,
            snapshots,
            #[cfg(feature = "more-exports")]
            chapter_import,
            spelling,
            find,
            navigation,
            output,
            hosts,
            _enter: enter,
            _typing: typing,
        }
    }

    /// Removes the actions and the accelerators of the navigation module from
    /// `window`, so that nothing of this book stays installed.
    pub(super) fn uninstall(&self, window: &adw::ApplicationWindow, app: &adw::Application) {
        self.edit_actions.uninstall(window);
        self.chapter_actions.uninstall(window);
        self.placeholders.uninstall(window);
        self.sketches.uninstall(window);
        self.footnotes.uninstall();
        self.darlings.uninstall(window);
        self.snapshots.uninstall(window);
        #[cfg(feature = "more-exports")]
        self.chapter_import.uninstall(window);
        self.spelling.uninstall(window);
        self.find.uninstall(window);
        self.navigation.uninstall(window, app);
        self.output.uninstall(window);
        self.hosts.views.uninstall_actions(window, app);
        self.hosts.pages.uninstall_action();
        self.hosts.aids.close();
        self.hosts.status.disconnect();
    }

    /// The chapter actions, which the BOOK pane dispatches to.
    pub(super) fn chapter_actions(&self) -> &Rc<ChapterActions> {
        &self.chapter_actions
    }

    /// The notes tools, whose short notes the BOOK pane opens.
    pub(super) fn notes(&self) -> &Rc<NoteTools> {
        &self.notes
    }

    /// The structure tools, which hold a title until it is written.
    pub(super) fn structure(&self) -> &Rc<StructureTools> {
        &self.structure
    }

    /// The spelling tools, which follow the language chosen in Preferences.
    pub(super) fn spelling(&self) -> &Rc<SpellingTools> {
        &self.spelling
    }

    /// Find and Replace, for the smoke.
    pub(super) fn find(&self) -> &Rc<FindTools> {
        &self.find
    }

    /// The sections of the MARGIN pane, for the smoke.
    pub(super) fn sections(&self) -> &Rc<SectionTools> {
        &self.sections
    }

    /// The sketches on the page, for the smoke.
    pub(super) fn sketches(&self) -> &Rc<SketchPage> {
        &self.sketches
    }

    /// Import Chapters…, for the smoke.
    #[cfg(feature = "more-exports")]
    pub(super) fn chapter_import(&self) -> &Rc<ChapterImport> {
        &self.chapter_import
    }

    /// The snapshots, for the smoke.
    pub(super) fn snapshots(&self) -> &Rc<SnapshotTools> {
        &self.snapshots
    }

    /// The placeholder tools, for the smoke.
    pub(super) fn placeholders(&self) -> &Rc<PlaceholderTools> {
        &self.placeholders
    }

    /// The footnote commands, for the smoke.
    #[cfg(feature = "footnotes")]
    pub(super) fn footnotes(&self) -> &Rc<FootnoteTools> {
        &self.footnotes
    }

    /// The footnotes on the page, for the smoke.
    pub(super) fn footnote_marks(&self) -> &Rc<FootnoteMarks> {
        &self.footnote_marks
    }

    /// Preview and Export…, for the smoke.
    pub(super) fn output(&self) -> &Rc<OutputTools> {
        &self.output
    }

    /// The navigation actions: pane jumps and the caret memory of the library return.
    pub(super) fn navigation(&self) -> &Rc<NavigationActions> {
        &self.navigation
    }
}

/// The text of `editor` as the layouts of the modules need it. It holds the editor
/// and `sketches` weakly.
fn page_text(
    editor: &Rc<BookEditor>,
    sketches: &Rc<SketchPage>,
    (copy, paste, paste_as): (CopyHandler, PasteHandler, PasteAsHandler),
    menu: gio::Menu,
) -> PageText {
    let (book, rename) = (Rc::downgrade(editor), Rc::downgrade(editor));
    let sketches = Rc::downgrade(sketches);
    PageText {
        buffer: editor.view().buffer(),
        language: editor.session().borrow().manifest().book.language.clone(),
        is_script: editor.session().borrow().manifest().book.format == BookFormat::Screenplay,
        // The session is borrowed while it changes the text; a layout that asks
        // then has to ask again later.
        book: Rc::new(move || {
            let editor = book.upgrade()?;
            let session = editor.session().try_borrow().ok()?;
            Some(session.manuscript().clone())
        }),
        copy,
        paste,
        paste_as,
        rename: Rc::new(move |chapter, area| {
            if let Some(editor) = rename.upgrade() {
                editor.head_clicked(chapter, area);
            }
        }),
        dismiss_sketch: Rc::new(move |section| {
            if let Some(sketches) = sketches.upgrade() {
                sketches.close(section);
            }
        }),
        menu,
        area: editor.page().area.downgrade(),
    }
}

/// `editor` as the tools of the corner status need it. It holds the editor and the
/// navigation weakly.
fn status_book(
    editor: &Rc<BookEditor>,
    navigation: &Rc<NavigationActions>,
    library: Library,
    device: DeviceSettings,
    show_toast: Rc<dyn Fn(&adw::Toast)>,
) -> StatusBook {
    let (opener, refreshed) = (Rc::downgrade(editor), Rc::downgrade(editor));
    let (popovers, dialogs) = (Rc::downgrade(navigation), Rc::downgrade(navigation));
    let window = editor.page().project.widget().downgrade();
    StatusBook {
        id: editor.id,
        library,
        device,
        show_popover: Rc::new(move |popover| {
            let (Some(editor), Some(navigation)) = (opener.upgrade(), popovers.upgrade()) else {
                return;
            };
            let project = &editor.page().project;
            // A narrow window has the status in the title: the menu is at hand there.
            let anchor: gtk::Widget = match project.visible_status() {
                Some(label) => label.clone().upcast(),
                None => project.menu_button().clone().upcast(),
            };
            popover.set_parent(&anchor);
            navigation.watch_popover(popover);
            // A book that closes takes the anchor away before the idle below runs.
            let gone = anchor.connect_destroy({
                let popover = popover.downgrade();
                move |_| {
                    if let Some(popover) = popover.upgrade() {
                        popover.unparent();
                    }
                }
            });
            let (anchor, gone) = (anchor.downgrade(), Cell::new(Some(gone)));
            popover.connect_closed(move |popover| {
                let (popover, anchor, gone) = (popover.clone(), anchor.clone(), gone.take());
                glib::idle_add_local_once(move || {
                    if let Some((anchor, gone)) = anchor.upgrade().zip(gone) {
                        anchor.disconnect(gone);
                    }
                    popover.unparent();
                });
            });
            popover.popup();
        }),
        show_dialog: Rc::new(move |dialog| {
            if let Some(navigation) = dialogs.upgrade() {
                navigation.watch_dialog(dialog);
            }
            dialog.present(window.upgrade().as_ref());
        }),
        show_toast,
        refresh: Rc::new(move || {
            if let Some(editor) = refreshed.upgrade() {
                editor.refresh_status();
            }
        }),
    }
}

/// What the context menu of the text adds to the entries of the text view.
fn selection_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append(Some(&gettext("New Placeholder")), Some("win.placeholder"));
    let darlings = gettext("Move to Darlings");
    menu.append(Some(&darlings), Some("win.move-to-darlings"));
    menu
}

/// Sets the application accelerators of every window action of the table.
///
/// Entries scoped to the BOOK pane are left out: the pane handles those keys
/// itself, and an application accelerator would take them from the page.
pub(super) fn install_accelerators(app: &adw::Application) {
    // FR-59: a clash or a duplicate in the table is a programming error, found
    // by every debug run and by the table's own test.
    debug_assert_eq!(
        validate(SHORTCUTS),
        Ok(()),
        "the shortcut table is inconsistent"
    );
    for entry in SHORTCUTS
        .iter()
        .filter(|entry| entry.scope != Scope::BookPane)
    {
        app.set_accels_for_action(entry.action, entry.accelerators);
    }
}

/// What shows the mode of the keys in the window of `editor` and announces it.
fn show_mode(editor: &Rc<BookEditor>) -> ShowMode {
    let weak = Rc::downgrade(editor);
    Rc::new(move |name| {
        let Some(editor) = weak.upgrade() else {
            return;
        };
        let project = &editor.page().project;
        project.set_mode(name);
        if let Some(name) = name {
            project.announce(name);
        }
    })
}

/// The books whose main menu has `entry` of the Format or the Chapter menu: a
/// screenplay has no chapters, and of the looks only what a typed page can show.
fn books_of(entry: &ShortcutEntry) -> Books {
    use EditAction::{Bold, Italic, Underline};
    match EditAction::from_full_name(entry.action) {
        Some(Bold | Italic | Underline) => Books::Any,
        _ => Books::Prose,
    }
}

/// Registers the entries of `section` into the main-menu section `slot`,
/// labelled from the shortcut table and in table order.
///
/// # Panics
///
/// When the host refuses an entry: the slot id is a constant of the main-menu
/// table and the actions of the shortcut table are unique, so a refusal is a
/// programmer error found by every run.
fn register_menu_section(host: &MenuHost, slot: &str, section: Section) {
    // Walks the table once; the running order keeps the table order, with room between
    // two entries for those of a module.
    let entries = SHORTCUTS.iter().filter(|entry| entry.section == section);
    for (order, entry) in (0..).zip(entries) {
        // The module of the look adds this one, at the number it has here.
        if EditAction::from_full_name(entry.action).is_some_and(EditAction::is_of_a_module) {
            continue;
        }
        host.add(
            slot,
            MenuEntry {
                books: books_of(entry),
                ..table_entry(SHORTCUTS, entry.action, 10 * order, false)
            },
        )
        .expect("the main-menu slot exists and the table actions are unique");
    }
}
