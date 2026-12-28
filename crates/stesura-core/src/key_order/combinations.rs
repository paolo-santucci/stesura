//! The combinations MOD-07 names, on a real editing session: Vim with a LitRPG box,
//! Vim with a screenplay, poetry with a LitRPG box, and all with an input method.
//!
//! No screenplay exists yet, so a stand-in takes Enter and Tab on the lines that a
//! screenplay would have: those that start with `INT.`.

use super::{offer, Handler, Stage};
use crate::editing_session::{EditOutcome, EditSource, EditingSession, TextEdit};
use crate::manuscript::{BlockKind, Position};
use crate::markdown::serialise_chapter;
use crate::storage::Library;
use crate::vim::{Answer, Command, Key, Mode, Text, Vim};
use crate::Result;
use std::cell::RefCell;
use uuid::Uuid;

/// The page of one chapter, as every stage sees it.
struct Page {
    _root: tempfile::TempDir,
    session: EditingSession,
    chapter: Uuid,
    caret: usize,
    vim: Option<Vim>,
    composing: bool,
}

impl Page {
    fn new(source: &str, caret: usize) -> Self {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Libro", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let file = format!("books/{id}/manuscript/{chapter}.md");
        std::fs::write(root.path().join(file), source).unwrap();
        Self {
            session: EditingSession::open(library, id).unwrap(),
            _root: root,
            chapter,
            caret,
            vim: Some(Vim::new()),
            composing: false,
        }
    }

    fn source(&self) -> String {
        serialise_chapter(&self.session.manuscript().chapters()[0])
    }

    fn at(&self, offset: usize) -> Position {
        Position {
            chapter: self.chapter,
            offset,
        }
    }

    /// The kind and the text of the line of the caret.
    fn line(&self) -> (BlockKind, String) {
        let layout = self
            .session
            .manuscript()
            .chapter_layout(self.chapter)
            .unwrap();
        let mut lines = layout.blocks.iter();
        let line = lines.find(|line| self.caret <= line.range.end).unwrap();
        let own = layout.text.chars().skip(line.range.start);
        (line.kind, own.take(line.range.len()).collect())
    }

    fn replace(&mut self, start: usize, end: usize, text: &str) {
        let (start, end) = (self.at(start), self.at(end));
        let source = EditSource::Typing;
        self.follow(|session| {
            session.replace(TextEdit {
                start,
                end,
                text,
                source,
            })
        });
    }

    fn type_in(&mut self, text: &str) {
        self.replace(self.caret, self.caret, text);
    }

    /// Runs `edit` and puts the caret where it says. False when nothing was done.
    fn follow(&mut self, edit: impl FnOnce(&mut EditingSession) -> Result<EditOutcome>) -> bool {
        match edit(&mut self.session).unwrap() {
            EditOutcome::Applied { caret, .. } => {
                self.caret = caret.offset;
                true
            }
            _ => false,
        }
    }

    fn vim_takes(&mut self, key: Key) -> bool {
        let text = self.session.manuscript().project().text;
        let characters: Vec<char> = text.chars().collect();
        let Some(vim) = &mut self.vim else {
            return false;
        };
        let text = Text::new(&characters, &[0], "it-IT");
        let Answer::Taken(commands) = vim.press(key, text, self.caret) else {
            return false;
        };
        for command in commands {
            match command {
                Command::Caret(at) => self.caret = at,
                Command::NewLine(at) => self.replace(at, at, "\n"),
                Command::Delete(range) => self.replace(range.start, range.end, ""),
                Command::Undo(1) => {
                    let step = self.session.undo().unwrap().unwrap();
                    self.caret = step.caret.offset;
                }
                // Nothing here has a clipboard or the lines of a screen.
                Command::Copy(_) | Command::ScreenLines { .. } => {}
                other => panic!("not in these tests: {other:?}"),
            }
        }
        true
    }

    /// The keys of a LitRPG box.
    fn box_takes(&mut self, key: Key) -> bool {
        let caret = self.at(self.caret);
        let in_box = matches!(self.line().0, BlockKind::BoxLine { .. });
        match key {
            Key::Char('\n') if in_box => {
                if !self.follow(|session| session.leave_box(caret)) {
                    self.type_in("\n");
                }
                true
            }
            Key::Char('\u{8}') => self.follow(|session| session.unbox_first_line(caret)),
            Key::Char('[') if !in_box => {
                self.type_in("[");
                let caret = self.at(self.caret);
                self.follow(|session| session.open_box(caret));
                true
            }
            _ => false,
        }
    }

    fn screenplay_takes(&mut self, key: Key) -> bool {
        let is_mine = self.line().1.starts_with("INT.");
        let is_own_key = matches!(key, Key::Char('\n' | '\t'));
        if is_mine && is_own_key {
            self.type_in(" (scena)");
        }
        is_mine && is_own_key
    }

    /// Enter at the end of a line of verse ends the stanza.
    fn poetry_takes(&mut self, key: Key) -> bool {
        let caret = self.at(self.caret);
        let in_verse = matches!(self.line().0, BlockKind::StanzaLine { .. });
        key == Key::Char('\n') && in_verse && self.follow(|session| session.end_stanza(caret))
    }
}

/// Presses `key` as the page does; what no stage takes is typed.
fn press(page: &RefCell<Page>, key: Key) -> Option<Stage> {
    fn stage<'a>(
        page: &'a RefCell<Page>,
        takes: impl Fn(&mut Page, Key) -> bool + 'a,
    ) -> Handler<'a, Key, ()> {
        Box::new(move |key| takes(&mut page.borrow_mut(), *key).then_some(()))
    }
    let handlers = vec![
        (
            Stage::Enter,
            stage(page, |page, key| {
                let is_enter = key == Key::Char('\n');
                if is_enter {
                    page.type_in("\n");
                }
                is_enter
            }),
        ),
        (Stage::ParagraphStyle, stage(page, Page::poetry_takes)),
        (Stage::Block, stage(page, Page::box_takes)),
        (Stage::Block, stage(page, Page::screenplay_takes)),
        (Stage::Vim, stage(page, Page::vim_takes)),
        (Stage::InputMethod, stage(page, |page, _| page.composing)),
    ];
    let taken = offer(&key, handlers).map(|(stage, ())| stage);
    if let (None, Key::Char(typed)) = (taken, key) {
        page.borrow_mut().type_in(&typed.to_string());
    }
    taken
}

/// Presses the characters of `keys`, and says which stage took the last one.
fn keys(page: &RefCell<Page>, keys: &str) -> Option<Stage> {
    let mut last = None;
    for key in keys.chars() {
        last = press(page, Key::Char(key));
    }
    last
}

fn mode(page: &RefCell<Page>) -> Option<Mode> {
    page.borrow().vim.as_ref().map(Vim::mode)
}

#[test]
fn vim_opens_writes_and_leaves_a_box() {
    let page = RefCell::new(Page::new("Uno\n\nDue", 0));
    // In normal mode a bracket is half of a motion, never the start of a box.
    assert_eq!(keys(&page, "["), Some(Stage::Vim));
    assert_eq!(press(&page, Key::Escape), Some(Stage::Vim));
    assert_eq!(page.borrow().source(), "Uno\n\nDue");
    // In insert mode Vim lets them go to the box.
    assert_eq!(keys(&page, "o[["), Some(Stage::Block));
    assert_eq!(keys(&page, "HP: *10*"), None);
    assert_eq!(keys(&page, "\n"), Some(Stage::Block));
    let boxed = "Uno\n\n``` litrpg\nHP: *10*\n\n```\n\nDue";
    assert_eq!(page.borrow().source(), boxed);
    assert_eq!(keys(&page, "\n"), Some(Stage::Block));
    assert_eq!(
        page.borrow().source(),
        "Uno\n\n``` litrpg\nHP: *10*\n```\n\n\n\nDue"
    );
    // Outside the box Enter is Enter again.
    assert_eq!(keys(&page, "\n"), Some(Stage::Enter));
}

#[test]
fn vim_commands_work_in_a_box_and_enter_does_not_leave_it() {
    let source = "``` litrpg\nHP\nMP\n\n```\n\nfine";
    let page = RefCell::new(Page::new(source, 0));
    // `o` opens a line of the box.
    keys(&page, "oXP");
    press(&page, Key::Escape);
    assert_eq!(
        page.borrow().source(),
        "``` litrpg\nHP\nXP\nMP\n\n```\n\nfine"
    );
    keys(&page, "dd");
    assert_eq!(page.borrow().source(), source);
    // On the blank last line Enter is a motion in normal mode, not the way out.
    page.borrow_mut().caret = 6;
    assert_eq!(keys(&page, "\n"), Some(Stage::Vim));
    assert_eq!(keys(&page, "\u{8}"), Some(Stage::Vim));
    assert_eq!(page.borrow().source(), source);
}

#[test]
fn vim_goes_before_a_screenplay_and_stands_aside_in_insert_mode() {
    let page = RefCell::new(Page::new("INT. CASA\n\nProsa", 0));
    assert_eq!(keys(&page, "\t"), Some(Stage::Vim));
    assert_eq!(keys(&page, "A"), Some(Stage::Vim));
    assert_eq!(keys(&page, "\t"), Some(Stage::Block));
    assert_eq!(keys(&page, "\n"), Some(Stage::Block));
    assert_eq!(page.borrow().source(), "INT. CASA (scena) (scena)\n\nProsa");
    assert_eq!(press(&page, Key::Escape), Some(Stage::Vim));
    assert_eq!(mode(&page), Some(Mode::Normal));
    // On the prose neither the box nor the screenplay takes Enter.
    let end = page.borrow().session.manuscript().project().text.len();
    page.borrow_mut().caret = end;
    keys(&page, "a");
    assert_eq!(keys(&page, "\n"), Some(Stage::Enter));
}

#[test]
fn a_box_between_two_stanzas_has_its_own_enter() {
    let page = RefCell::new(Page::new("| uno\n\n``` litrpg\nHP\n```\n\n| due", 3));
    page.borrow_mut().vim = None;
    assert_eq!(keys(&page, "\n"), Some(Stage::ParagraphStyle));
    page.borrow_mut().caret = 7;
    assert_eq!(page.borrow().line().1, "HP");
    assert_eq!(keys(&page, "\n"), Some(Stage::Block));
    assert_eq!(
        page.borrow().source(),
        "| uno\n\n\n\n``` litrpg\nHP\n\n```\n\n| due"
    );
    // The blank line of the box leaves it, before the stanza can see the key.
    assert_eq!(keys(&page, "\n"), Some(Stage::Block));
    assert_eq!(
        page.borrow().source(),
        "| uno\n\n\n\n``` litrpg\nHP\n```\n\n\n\n| due"
    );
}

#[test]
fn a_composition_takes_every_key_before_all_of_them() {
    for source in ["``` litrpg\n\n```", "INT. CASA", "| uno", "Prosa"] {
        for insert in [false, true] {
            let page = RefCell::new(Page::new(source, 0));
            if insert {
                keys(&page, "A");
            }
            let (before, caret) = (page.borrow().source(), page.borrow().caret);
            let was = mode(&page);
            page.borrow_mut().composing = true;
            for key in [
                Key::Char('\n'),
                Key::Char('['),
                Key::Char('d'),
                Key::Char('\t'),
                Key::Char('\u{8}'),
                Key::Escape,
            ] {
                assert_eq!(press(&page, key), Some(Stage::InputMethod), "{source:?}");
            }
            assert_eq!(page.borrow().source(), before);
            assert_eq!((page.borrow().caret, mode(&page)), (caret, was));
            // The composition ends: the same key goes on its way again.
            page.borrow_mut().composing = false;
            let enter = press(&page, Key::Char('\n'));
            assert_ne!(enter, Some(Stage::InputMethod));
            assert_eq!(enter == Some(Stage::Vim), !insert);
        }
    }
}

#[test]
fn without_vim_every_key_goes_on() {
    let page = RefCell::new(Page::new("", 0));
    page.borrow_mut().vim = None;
    assert_eq!(keys(&page, "dd gg"), None);
    assert_eq!(press(&page, Key::Escape), None);
    assert_eq!(page.borrow().source(), "dd gg");
}
