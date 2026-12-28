//! The Vim keys (requirement EDT-09): what each key means in each mode.
//!
//! [`Vim`] reads one key at a time with the text and the caret, and answers with
//! [`Command`]s that the page carries out: it never edits, and knows no widget. In
//! insert mode it takes no key but Esc, so typing, the input method and every other
//! module work as they do without it.
//!
//! A line is a paragraph, as in [`text`]. Only the plain `j`, `k` and the half page
//! follow the lines on the screen, which the page alone knows: it moves the caret and
//! says where it went with [`Vim::moved`].

mod text;

pub use text::Text;

use std::ops::Range;

/// The largest number a count can grow to, so that no key can hold the page.
const MAX_COUNT: usize = 9_999;

/// What the keys do now. The page always shows it (NAT-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Keys are commands.
    Normal,
    /// Keys are text.
    Insert,
    /// Motions select characters.
    Visual,
    /// Motions select whole lines.
    VisualLine,
}

/// A key as the author's layout gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A key that types this character. The page gives Enter, Tab and Backspace as
    /// `'\n'`, `'\t'` and `'\u{8}'`, so that none of them edits outside insert mode.
    Char(char),
    /// Ctrl and the key of this small letter.
    Ctrl(char),
    Escape,
    Left,
    Right,
    Up,
    Down,
}

/// Where the text of a paste goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PastePlace {
    /// Among the characters of the line.
    Inline,
    /// As lines of its own, after the line that ends at the place.
    Below,
    /// As lines of its own, before the line that starts at the place.
    Above,
}

/// One thing for the page to do. Places are characters of the book, and those of a
/// command count with the commands before it already done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Put the caret here, with no selection.
    Caret(usize),
    /// Select this passage. The caret is at its start when `backwards`.
    Select {
        range: Range<usize>,
        backwards: bool,
    },
    /// Move from `from` by this many lines of the screen, down when positive, then
    /// call [`Vim::moved`].
    ScreenLines { from: usize, by: isize },
    /// Move from `from` by this many half pages, down when positive, then call
    /// [`Vim::moved`].
    HalfPages { from: usize, by: isize },
    /// Keep a copy of this passage for a paste.
    Copy(Range<usize>),
    /// Delete this passage, as one step of Undo.
    Delete(Range<usize>),
    /// Type a line feed here.
    NewLine(usize),
    /// Paste the copy so many times, as one step of Undo.
    Paste {
        at: usize,
        place: PastePlace,
        times: usize,
    },
    /// Undo so many steps.
    Undo(usize),
    /// Redo so many steps.
    Redo(usize),
    /// Open the search of the book.
    Find,
    /// Go so many hits on, or back, then call [`Vim::moved`].
    FindAgain { back: bool, times: usize },
}

/// What became of a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The key is not for Vim: it goes on to the next stage of the key order.
    PassOn,
    /// The key was taken. No commands when it is a part of a longer one, or means
    /// nothing in this mode.
    Taken(Vec<Command>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    Delete,
    Copy,
    Change,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Left,
    Right,
    LineUp,
    LineDown,
    LineStart,
    FirstLetter,
    LineEnd,
    WordAfter,
    WordBefore,
    WordEnd,
    SentenceAfter,
    SentenceBefore,
    ParagraphAfter,
    ParagraphBefore,
    ChapterAfter,
    ChapterBefore,
    BookStart,
    BookEnd,
}

/// The part of a command that is already typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pending {
    /// The number before the operator, and the one after it.
    counts: [Option<usize>; 2],
    operator: Option<Operator>,
    /// The first key of `gg`, `[[` and `]]`.
    prefix: Option<char>,
}

impl Pending {
    fn count(self) -> Option<usize> {
        match self.counts {
            [None, None] => None,
            [first, second] => {
                let product = first.unwrap_or(1).saturating_mul(second.unwrap_or(1));
                Some(product.min(MAX_COUNT))
            }
        }
    }

    fn times(self) -> usize {
        self.count().unwrap_or(1)
    }

    /// Adds `digit` to the number that is being typed.
    fn add_digit(&mut self, digit: usize) {
        let count = &mut self.counts[usize::from(self.operator.is_some())];
        *count = Some((count.unwrap_or(0) * 10 + digit).min(MAX_COUNT));
    }

    /// Whether a number is being typed, so that `0` is a digit of it.
    fn in_count(self) -> bool {
        self.counts[usize::from(self.operator.is_some())].is_some()
    }
}

/// The characters selected in a visual mode, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selection {
    anchor: usize,
    head: usize,
}

/// The state of the Vim keys of one page.
#[derive(Clone, Debug)]
pub struct Vim {
    mode: Mode,
    pending: Pending,
    selection: Selection,
    /// Whether the last copy was of whole lines.
    copied_lines: bool,
}

impl Default for Vim {
    fn default() -> Self {
        Self::new()
    }
}

impl Vim {
    /// Starts in normal mode, as Vim does.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mode: Mode::Normal,
            pending: Pending::default(),
            selection: Selection { anchor: 0, head: 0 },
            copied_lines: false,
        }
    }

    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Handles one key. `caret` is where the caret is; in a visual mode the end of the
    /// selection that moves is known already, and `caret` is not read.
    pub fn press(&mut self, key: Key, text: Text<'_>, caret: usize) -> Answer {
        match self.mode {
            Mode::Insert if key == Key::Escape => Answer::Taken(self.leave_insert(text, caret)),
            Mode::Insert => Answer::PassOn,
            Mode::Normal => self.press_normal(key, text, caret.min(text.len())),
            Mode::Visual | Mode::VisualLine => self.press_visual(key, text),
        }
    }

    /// The caret went to `at` by a command the page carried out, such as
    /// [`Command::ScreenLines`]. The answer puts it on a character, or selects up to
    /// there in a visual mode.
    pub fn moved(&mut self, text: Text<'_>, at: usize) -> Vec<Command> {
        match self.mode {
            Mode::Insert => Vec::new(),
            Mode::Normal => vec![Command::Caret(text.on_a_character(at))],
            Mode::Visual | Mode::VisualLine => {
                self.selection.head = text.on_a_character(at);
                vec![self.select(text)]
            }
        }
    }

    /// The author clicked, or selected with the pointer or with Shift and the arrows:
    /// a selection is visual mode, a caret alone is normal mode. Insert mode stays,
    /// because there a selection is one of the editor's own.
    pub fn pointed(&mut self, text: Text<'_>, selected: Range<usize>) -> Vec<Command> {
        if self.mode == Mode::Insert {
            return Vec::new();
        }
        self.pending = Pending::default();
        if selected.is_empty() {
            self.mode = Mode::Normal;
            return vec![Command::Caret(text.on_a_character(selected.start))];
        }
        self.mode = Mode::Visual;
        self.selection = Selection {
            anchor: selected.start,
            head: text.before(selected.end),
        };
        Vec::new()
    }

    /// Something else than these keys put text on the clipboard, so a paste goes among
    /// the characters.
    pub fn copied_elsewhere(&mut self) {
        self.copied_lines = false;
    }

    fn leave_insert(&mut self, text: Text<'_>, caret: usize) -> Vec<Command> {
        self.mode = Mode::Normal;
        self.pending = Pending::default();
        let at = if text.line(caret).start < caret {
            text.before(caret)
        } else {
            caret
        };
        vec![Command::Caret(at)]
    }

    fn press_normal(&mut self, key: Key, text: Text<'_>, caret: usize) -> Answer {
        let typed = match key {
            // With nothing to call off, Esc closes what it closes without Vim.
            Key::Escape if self.pending == Pending::default() => return Answer::PassOn,
            Key::Escape => return self.nothing(),
            Key::Ctrl(letter) => return self.press_ctrl(letter, caret),
            Key::Char(typed) => Some(typed),
            Key::Left | Key::Right | Key::Up | Key::Down => None,
        };
        if typed.is_some_and(|typed| self.take_part(typed)) {
            return Answer::Taken(Vec::new());
        }
        let pending = std::mem::take(&mut self.pending);
        if let Some(motion) = motion(key, pending.prefix) {
            return Answer::Taken(self.go(motion, pending, text, caret));
        }
        let (Some(typed), None) = (typed, pending.prefix) else {
            return self.nothing();
        };
        let commands = match pending.operator {
            Some(operator) if operator_of(typed) == Some(operator) => {
                let last = text.line_below(caret, pending.times() - 1);
                self.operate_lines(operator, text, text.line(caret).start..last.end)
            }
            Some(_) => Vec::new(),
            None => self.command(typed, pending, text, caret),
        };
        Answer::Taken(commands)
    }

    fn press_visual(&mut self, key: Key, text: Text<'_>) -> Answer {
        let head = self.selection.head;
        let typed = match key {
            Key::Escape => {
                self.pending = Pending::default();
                self.mode = Mode::Normal;
                return Answer::Taken(vec![Command::Caret(text.on_a_character(head))]);
            }
            Key::Ctrl(letter) => return self.press_ctrl(letter, head),
            Key::Char(typed) => Some(typed),
            Key::Left | Key::Right | Key::Up | Key::Down => None,
        };
        // An operator works on the selection at once, so it never waits here.
        let waits = |typed| operator_of(typed).is_none();
        if typed.is_some_and(|typed| waits(typed) && self.take_part(typed)) {
            return Answer::Taken(Vec::new());
        }
        let pending = std::mem::take(&mut self.pending);
        if let Some(motion) = motion(key, pending.prefix) {
            return Answer::Taken(self.go(motion, pending, text, head));
        }
        let (Some(typed), None) = (typed, pending.prefix) else {
            return self.nothing();
        };
        let commands = match typed {
            'v' => self.switch_visual(Mode::Visual, text),
            'V' => self.switch_visual(Mode::VisualLine, text),
            'o' => {
                let Selection { anchor, head } = self.selection;
                self.selection = Selection {
                    anchor: head,
                    head: anchor,
                };
                vec![self.select(text)]
            }
            'x' => self.operate_selection(Operator::Delete, text),
            '/' => vec![Command::Find],
            'n' | 'N' => vec![Command::FindAgain {
                back: typed == 'N',
                times: pending.times(),
            }],
            _ => match operator_of(typed) {
                Some(operator) => self.operate_selection(operator, text),
                None => Vec::new(),
            },
        };
        Answer::Taken(commands)
    }

    /// Takes a key that only waits for the next one: a digit, an operator, a prefix.
    fn take_part(&mut self, typed: char) -> bool {
        if self.pending.prefix.is_some() {
            return false;
        }
        match typed {
            '0' if !self.pending.in_count() => return false,
            '0'..='9' => self.pending.add_digit(typed as usize - '0' as usize),
            'g' | '[' | ']' => self.pending.prefix = Some(typed),
            _ => match (operator_of(typed), self.pending.operator) {
                (Some(operator), None) => self.pending.operator = Some(operator),
                _ => return false,
            },
        }
        true
    }

    /// The keys with Ctrl. Those Vim does not have stay the shortcuts of the
    /// application.
    fn press_ctrl(&mut self, letter: char, from: usize) -> Answer {
        let pending = std::mem::take(&mut self.pending);
        let times = pending.times();
        let command = match letter {
            'd' => Command::HalfPages {
                from,
                by: times as isize,
            },
            'u' => Command::HalfPages {
                from,
                by: -(times as isize),
            },
            'r' if self.mode == Mode::Normal => Command::Redo(times),
            _ => return Answer::PassOn,
        };
        Answer::Taken(vec![command])
    }

    /// Calls off what was typed of a command.
    fn nothing(&mut self) -> Answer {
        self.pending = Pending::default();
        Answer::Taken(Vec::new())
    }

    /// Moves, selects or operates over `motion`.
    fn go(
        &mut self,
        motion: Motion,
        pending: Pending,
        text: Text<'_>,
        caret: usize,
    ) -> Vec<Command> {
        if let Some(operator) = pending.operator {
            return self.operate(operator, motion, pending, text, caret);
        }
        let times = pending.times();
        match motion {
            Motion::LineDown => vec![Command::ScreenLines {
                from: caret,
                by: times as isize,
            }],
            Motion::LineUp => vec![Command::ScreenLines {
                from: caret,
                by: -(times as isize),
            }],
            _ => {
                let to = target(motion, pending.count(), text, caret);
                self.moved(text, to)
            }
        }
    }

    /// The commands of one key in normal mode that neither moves nor waits.
    fn command(
        &mut self,
        typed: char,
        pending: Pending,
        text: Text<'_>,
        caret: usize,
    ) -> Vec<Command> {
        let line = text.line(caret);
        let times = pending.times();
        let to_line_end = |motion_count| {
            let last = text.line_below(caret, motion_count);
            caret..last.end
        };
        match typed {
            'i' => self.insert(vec![Command::Caret(caret)]),
            'a' if caret < line.end => self.insert(vec![Command::Caret(text.after(caret))]),
            'a' => self.insert(vec![Command::Caret(caret)]),
            'I' => self.insert(vec![Command::Caret(text.first_letter(caret))]),
            'A' => self.insert(vec![Command::Caret(line.end)]),
            'o' => self.insert(vec![
                Command::NewLine(line.end),
                Command::Caret(line.end + 1),
            ]),
            'O' => self.insert(vec![
                Command::NewLine(line.start),
                Command::Caret(line.start),
            ]),
            'v' | 'V' => {
                self.selection = Selection {
                    anchor: caret,
                    head: caret,
                };
                self.mode = if typed == 'v' {
                    Mode::Visual
                } else {
                    Mode::VisualLine
                };
                vec![self.select(text)]
            }
            'x' => {
                let mut end = caret;
                for _ in 0..times {
                    if text.ends_line(end) {
                        break;
                    }
                    end = text.after(end);
                }
                self.operate_characters(Operator::Delete, text, caret..end)
            }
            'D' => self.operate_characters(Operator::Delete, text, to_line_end(times - 1)),
            'C' => self.operate_characters(Operator::Change, text, to_line_end(times - 1)),
            'p' | 'P' => vec![self.paste(typed == 'p', times, text, caret)],
            'u' => vec![Command::Undo(times)],
            '/' => vec![Command::Find],
            'n' | 'N' => vec![Command::FindAgain {
                back: typed == 'N',
                times,
            }],
            _ => Vec::new(),
        }
    }

    fn insert(&mut self, commands: Vec<Command>) -> Vec<Command> {
        self.mode = Mode::Insert;
        commands
    }

    fn paste(&self, after: bool, times: usize, text: Text<'_>, caret: usize) -> Command {
        let line = text.line(caret);
        let (at, place) = match (self.copied_lines, after) {
            (true, true) => (line.end, PastePlace::Below),
            (true, false) => (line.start, PastePlace::Above),
            (false, true) if caret < line.end => (text.after(caret), PastePlace::Inline),
            (false, _) => (caret, PastePlace::Inline),
        };
        Command::Paste { at, place, times }
    }

    fn switch_visual(&mut self, mode: Mode, text: Text<'_>) -> Vec<Command> {
        if self.mode == mode {
            self.mode = Mode::Normal;
            return vec![Command::Caret(text.on_a_character(self.selection.head))];
        }
        self.mode = mode;
        vec![self.select(text)]
    }

    fn selected(&self, text: Text<'_>) -> Range<usize> {
        let Selection { anchor, head } = self.selection;
        let (first, last) = (anchor.min(head), anchor.max(head));
        if self.mode == Mode::VisualLine {
            return text.line(first).start..text.line(last).end;
        }
        // An empty line has no character: its line feed is what is selected.
        first..text.after(last)
    }

    fn select(&self, text: Text<'_>) -> Command {
        Command::Select {
            range: self.selected(text),
            backwards: self.selection.head < self.selection.anchor,
        }
    }

    fn operate_selection(&mut self, operator: Operator, text: Text<'_>) -> Vec<Command> {
        let range = self.selected(text);
        let lines = self.mode == Mode::VisualLine;
        self.mode = Mode::Normal;
        if lines {
            let mut commands = self.operate_lines(operator, text, range.clone());
            if operator == Operator::Copy {
                commands.push(Command::Caret(range.start));
            }
            return commands;
        }
        self.operate_characters(operator, text, range)
    }

    fn operate(
        &mut self,
        operator: Operator,
        motion: Motion,
        pending: Pending,
        text: Text<'_>,
        caret: usize,
    ) -> Vec<Command> {
        let count = pending.count();
        let own = text.line(caret);
        let lines = match motion {
            Motion::LineDown => Some(own.start..text.line_below(caret, pending.times()).end),
            Motion::LineUp => Some(text.line_above(caret, pending.times()).start..own.end),
            Motion::BookStart | Motion::BookEnd => {
                let other = text.line(target(motion, count, text, caret));
                Some(own.start.min(other.start)..own.end.max(other.end))
            }
            _ => None,
        };
        if let Some(lines) = lines {
            return self.operate_lines(operator, text, lines);
        }
        // `cw` leaves the space after the word, unless it stands on one.
        let on_word = !text.ends_line(caret) && !text.slice(caret..caret + 1)[0].is_whitespace();
        let motion = match (operator, motion) {
            (Operator::Change, Motion::WordAfter) if on_word => {
                // The end of this word even when the caret is on its last letter.
                let mut end = caret;
                for _ in 0..pending.times() {
                    let mut own = text.word_after(end);
                    while own > end && text.slice(own - 1..own)[0].is_whitespace() {
                        own -= 1;
                    }
                    end = if own > end {
                        own
                    } else {
                        text.after(text.word_end(end))
                    };
                }
                return self.operate_characters(operator, text, caret..end);
            }
            (_, motion) => motion,
        };
        let to = target(motion, count, text, caret);
        let mut range = caret.min(to)..caret.max(to);
        match motion {
            Motion::WordEnd | Motion::LineEnd if !text.ends_line(range.end) => {
                range.end = text.after(range.end);
            }
            // The line feed before the place that was reached stays: a sentence or a
            // word at the end of a paragraph never joins the next one to it.
            _ => range.end = before_line_feeds(text, &range),
        }
        // Sentences, paragraphs and chapters that fill their lines go with the lines.
        let by_line = matches!(
            motion,
            Motion::SentenceAfter
                | Motion::SentenceBefore
                | Motion::ParagraphAfter
                | Motion::ParagraphBefore
                | Motion::ChapterAfter
                | Motion::ChapterBefore
        );
        let is_whole = text.line(range.start).start == range.start && text.ends_line(range.end);
        if by_line && is_whole && !range.is_empty() {
            return self.operate_lines(operator, text, range);
        }
        self.operate_characters(operator, text, range)
    }

    /// Copies, and deletes or changes, characters that are not whole lines.
    fn operate_characters(
        &mut self,
        operator: Operator,
        text: Text<'_>,
        range: Range<usize>,
    ) -> Vec<Command> {
        if range.is_empty() {
            return match operator {
                Operator::Change => self.insert(vec![Command::Caret(range.start)]),
                Operator::Copy | Operator::Delete => Vec::new(),
            };
        }
        self.copied_lines = false;
        let mut commands = vec![Command::Copy(range.clone())];
        if operator == Operator::Copy {
            commands.push(Command::Caret(range.start));
            return commands;
        }
        commands.push(Command::Delete(range.clone()));
        if operator == Operator::Change {
            commands.push(Command::Caret(range.start));
            return self.insert(commands);
        }
        commands.push(Command::Caret(caret_after(text, &range)));
        commands
    }

    /// Copies, and deletes or changes, the whole lines `lines`.
    fn operate_lines(
        &mut self,
        operator: Operator,
        text: Text<'_>,
        lines: Range<usize>,
    ) -> Vec<Command> {
        self.copied_lines = true;
        let mut commands = vec![Command::Copy(lines.clone())];
        match operator {
            Operator::Copy => {}
            Operator::Change => {
                if !lines.is_empty() {
                    commands.push(Command::Delete(lines.clone()));
                }
                commands.push(Command::Caret(lines.start));
                self.mode = Mode::Insert;
            }
            Operator::Delete => {
                let removed = with_line_feeds(text, &lines);
                // The line that follows takes the place of the first one; with none in
                // the chapter, the caret goes to the line before.
                let caret = if removed.start < lines.start && text.ends_chapter(lines.end) {
                    text.line(removed.start).start
                } else {
                    lines.start
                };
                if !removed.is_empty() {
                    commands.push(Command::Delete(removed));
                }
                commands.push(Command::Caret(caret));
            }
        }
        commands
    }
}

fn operator_of(typed: char) -> Option<Operator> {
    match typed {
        'd' => Some(Operator::Delete),
        'y' => Some(Operator::Copy),
        'c' => Some(Operator::Change),
        _ => None,
    }
}

/// The motion of `key`, after the first key of a pair if there is one.
fn motion(key: Key, prefix: Option<char>) -> Option<Motion> {
    let typed = match key {
        Key::Char(typed) => typed,
        Key::Left => 'h',
        Key::Right => 'l',
        Key::Up => 'k',
        Key::Down => 'j',
        Key::Ctrl(_) | Key::Escape => return None,
    };
    if let Some(prefix) = prefix {
        return match (prefix, typed) {
            ('g', 'g') => Some(Motion::BookStart),
            ('[', '[') => Some(Motion::ChapterBefore),
            (']', ']') => Some(Motion::ChapterAfter),
            _ => None,
        };
    }
    Some(match typed {
        'h' | '\u{8}' => Motion::Left,
        'l' | ' ' => Motion::Right,
        'j' | '\n' => Motion::LineDown,
        'k' => Motion::LineUp,
        '0' => Motion::LineStart,
        '^' => Motion::FirstLetter,
        '$' => Motion::LineEnd,
        'w' => Motion::WordAfter,
        'b' => Motion::WordBefore,
        'e' => Motion::WordEnd,
        ')' => Motion::SentenceAfter,
        '(' => Motion::SentenceBefore,
        '}' => Motion::ParagraphAfter,
        '{' => Motion::ParagraphBefore,
        'G' => Motion::BookEnd,
        _ => return None,
    })
}

/// Where `motion` goes from `caret`. The result can be the end of a line, which is no
/// place for the caret in normal mode.
fn target(motion: Motion, count: Option<usize>, text: Text<'_>, caret: usize) -> usize {
    let line = text.line(caret);
    let step = |at: usize| match motion {
        Motion::Left if at > line.start => text.before(at),
        Motion::Right if at < line.end => text.after(at),
        Motion::WordAfter => text.word_after(at),
        Motion::WordBefore => text.word_before(at),
        Motion::WordEnd => text.word_end(at),
        Motion::SentenceAfter => text.sentence_after(at),
        Motion::SentenceBefore => text.sentence_before(at),
        Motion::ParagraphAfter => text.paragraph_after(at),
        Motion::ParagraphBefore => text.paragraph_before(at),
        Motion::ChapterAfter => text.chapter_after(at),
        Motion::ChapterBefore => text.chapter_before(at),
        _ => at,
    };
    match (motion, count) {
        (Motion::LineStart, _) => line.start,
        (Motion::FirstLetter, _) => text.first_letter(caret),
        (Motion::LineEnd, _) => text.line_below(caret, count.unwrap_or(1) - 1).end,
        // A count is the number of a line of the book.
        (Motion::BookStart, None) => text.first_letter(0),
        (Motion::BookEnd, None) => text.first_letter(text.len()),
        (Motion::BookStart | Motion::BookEnd, Some(number)) => {
            text.first_letter(text.line_below(0, number - 1).start)
        }
        _ => {
            let mut at = caret;
            for _ in 0..count.unwrap_or(1) {
                let next = step(at);
                // Nowhere to go: the edge of the line or of the book.
                if next == at {
                    break;
                }
                at = next;
            }
            at
        }
    }
}

/// The end of `range` without the line feeds, and the spaces among them, that it ends
/// with.
fn before_line_feeds(text: Text<'_>, range: &Range<usize>) -> usize {
    let blank = text.slice(range.clone()).iter().rev();
    let blank = range.end - blank.take_while(|c| c.is_whitespace()).count();
    let feed = text.slice(blank..range.end).iter().position(|c| *c == '\n');
    feed.map_or(range.end, |feed| blank + feed)
}

/// Where the caret stands once `range` is deleted.
fn caret_after(text: Text<'_>, range: &Range<usize>) -> usize {
    // The line feed between two chapters is never deleted, so the line ends there.
    let crosses = text.chapter_after(range.start) <= range.end && range.end < text.len();
    let is_end = text.ends_line(range.end) || crosses;
    if is_end && text.line(range.start).start < range.start {
        text.before(range.start)
    } else {
        range.start
    }
}

/// What goes away with the whole lines `lines`: one line feed too, unless they are all
/// that a chapter holds. The feed between two chapters is not text and stays.
fn with_line_feeds(text: Text<'_>, lines: &Range<usize>) -> Range<usize> {
    let first = text.starts_chapter(lines.start);
    let last = text.ends_chapter(lines.end);
    let one_chapter = text.chapter_after(lines.start) > lines.end;
    match (first, last) {
        (true, true) => lines.clone(),
        (_, false) if one_chapter => lines.start..lines.end + 1,
        (false, true) => lines.start - 1..lines.end,
        (true, false) => lines.start..lines.end + 1,
        (false, false) => lines.start - 1..lines.end + 1,
    }
}

#[cfg(test)]
mod tests;
