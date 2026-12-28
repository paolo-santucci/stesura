use super::*;
use crate::document::model::ChapterDocument;
use crate::manuscript::Manuscript;
use crate::markdown::parse_body;
use uuid::Uuid;

/// A page that carries the commands out on a real book, without a widget. A line of
/// the screen is a paragraph here, and half a page two of them.
struct Page {
    book: Manuscript,
    vim: Vim,
    caret: usize,
    selected: Range<usize>,
    copy: String,
    /// What the page only passes on: Undo, Redo, search.
    asked: Vec<Command>,
}

impl Page {
    /// A book of these chapters, one paragraph per line, with the caret at `|`.
    fn new(chapters: &[&str]) -> Self {
        let text = chapters.join("\n");
        let caret = text.chars().position(|c| c == '|').expect("a caret");
        let chapters = chapters.iter().map(|text| {
            let body = parse_body("");
            let mut chapter = ChapterDocument::new(Uuid::new_v4(), None, body);
            chapter.replace(0..0, &text.replace('|', "")).unwrap();
            chapter
        });
        Self {
            book: Manuscript::new(chapters.collect()).unwrap(),
            vim: Vim::new(),
            caret,
            selected: caret..caret,
            copy: String::new(),
            asked: Vec::new(),
        }
    }

    fn with<T>(&mut self, run: impl FnOnce(&mut Vim, Text<'_>, usize) -> T) -> T {
        let shown = self.book.project();
        let characters: Vec<char> = shown.text.chars().collect();
        let chapters: Vec<usize> = shown.spans.iter().map(|s| s.characters.start).collect();
        let text = Text::new(&characters, &chapters, "it");
        run(&mut self.vim, text, self.caret)
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        let shown = self.book.project();
        let place = |at| shown.position(at).unwrap();
        self.book
            .replace(place(range.start), place(range.end), text)
            .unwrap();
    }

    fn carry_out(&mut self, command: Command) {
        match command {
            Command::Caret(at) => {
                self.caret = at;
                self.selected = at..at;
            }
            Command::Select { range, backwards } => {
                self.caret = if backwards { range.start } else { range.end };
                self.selected = range;
            }
            Command::ScreenLines { from, by } => self.lines(from, by),
            Command::HalfPages { from, by } => self.lines(from, 2 * by),
            Command::Copy(range) => {
                let text = self.book.project().text;
                self.copy = text.chars().skip(range.start).take(range.len()).collect();
            }
            Command::Delete(range) => self.replace(range, ""),
            Command::NewLine(at) => self.replace(at..at, "\n"),
            Command::Paste { at, place, times } => {
                let copy = match place {
                    PastePlace::Inline => self.copy.clone(),
                    PastePlace::Below => format!("\n{}", self.copy),
                    PastePlace::Above => format!("{}\n", self.copy),
                };
                self.replace(at..at, &copy.repeat(times));
            }
            other => self.asked.push(other),
        }
    }

    fn lines(&mut self, from: usize, by: isize) {
        let to = self.with(|_, text, _| {
            let column = from - text.line(from).start;
            let line = if by < 0 {
                text.line_above(from, by.unsigned_abs())
            } else {
                text.line_below(from, by.unsigned_abs())
            };
            line.end.min(line.start + column)
        });
        for command in self.with(|vim, text, _| vim.moved(text, to)) {
            self.carry_out(command);
        }
    }

    /// Presses `key`; a key Vim does not take is typed when it is a character.
    fn press(&mut self, key: Key) -> bool {
        match self.with(|vim, text, caret| vim.press(key, text, caret)) {
            Answer::Taken(commands) => {
                for command in commands {
                    self.carry_out(command);
                }
                true
            }
            Answer::PassOn => {
                if let Key::Char(typed) = key {
                    self.replace(self.caret..self.caret, &typed.to_string());
                    self.caret += 1;
                }
                false
            }
        }
    }

    /// Presses the keys of `keys`; `⎋` is Esc.
    fn keys(&mut self, keys: &str) -> &mut Self {
        for key in keys.chars() {
            self.press(if key == '⎋' {
                Key::Escape
            } else {
                Key::Char(key)
            });
        }
        self
    }

    /// The text with `|` at the caret, or with `‹` and `›` around the selection.
    fn shown(&self) -> String {
        let mut text: Vec<char> = self.book.project().text.chars().collect();
        if self.selected.is_empty() {
            text.insert(self.caret, '|');
        } else {
            text.insert(self.selected.end, '›');
            text.insert(self.selected.start, '‹');
        }
        text.into_iter().collect()
    }
}

/// What `keys` make of `text`, a book of one chapter.
fn after(text: &str, keys: &str) -> String {
    Page::new(&[text]).keys(keys).shown()
}

#[test]
fn motions_go_where_vim_goes() {
    for (text, keys, expected) in [
        // Characters stay in their line, and on a character.
        ("ab|c\nd", "l", "ab|c\nd"),
        ("|abc\nd", "5l", "ab|c\nd"),
        ("ab|c", "2h", "|abc"),
        ("a\n|b", "h", "a\n|b"),
        ("e\u{301}|x", "h", "|e\u{301}x"),
        ("|👩\u{200D}👧x", "l", "👩\u{200D}👧|x"),
        // Lines.
        ("un|o\ndue\ntre", "j", "uno\ndu|e\ntre"),
        ("uno\ndue\ntr|e", "2k", "un|o\ndue\ntre"),
        ("uno\ndu|e", "j", "uno\ndu|e"),
        ("un|o\n\ntre", "j", "uno\n|\ntre"),
        ("  uno d|ue", "0", "|  uno due"),
        ("  uno d|ue", "^", "  |uno due"),
        ("|uno due", "$", "uno du|e"),
        ("|uno\ndue", "2$", "uno\ndu|e"),
        // Words: letters, marks, and an empty line.
        ("|l'amico, qui", "w", "l|'amico, qui"),
        ("|l'amico, qui", "3w", "l'amico|, qui"),
        ("l'amico|, qui", "w", "l'amico, |qui"),
        ("un|o\ndue", "w", "uno\n|due"),
        ("|uno\n\ndue", "w", "uno\n|\ndue"),
        ("uno\n|\ndue", "w", "uno\n\n|due"),
        ("uno |due", "w", "uno du|e"),
        ("uno du|e", "b", "uno |due"),
        ("uno |due", "b", "|uno due"),
        ("uno\n\n|due", "b", "uno\n|\ndue"),
        ("|uno due", "e", "un|o due"),
        ("un|o due", "e", "uno du|e"),
        ("|perche\u{301} no", "e", "perch|e\u{301} no"),
        // Sentences, with the rules of the language.
        (
            "|Il sig. Rossi va. Torna.",
            ")",
            "Il sig. Rossi va. |Torna.",
        ),
        ("Uno. D|ue.\nTre.", ")", "Uno. Due.\n|Tre."),
        ("Uno. Du|e.", "(", "Uno. |Due."),
        ("Uno. |Due.", "(", "|Uno. Due."),
        ("Uno. Due.\n\n|Tre.", "(", "Uno. |Due.\n\nTre."),
        // Paragraphs.
        ("u|no\n\ndue", "}", "uno\n\n|due"),
        ("uno\n\ndu|e", "{", "uno\n\n|due"),
        ("uno\n\n|due", "{", "|uno\n\ndue"),
        ("uno\nd|ue", "}", "uno\ndu|e"),
        // The book, and a line by its number.
        ("uno\ndu|e\ntre", "gg", "|uno\ndue\ntre"),
        ("un|o\ndue\ntre", "G", "uno\ndue\n|tre"),
        ("|uno\ndue\ntre", "2G", "uno\n|due\ntre"),
        ("|uno\ndue\ntre", "99gg", "uno\ndue\n|tre"),
        // A count of ten and more has a zero in it.
        ("|abcdefghijklm", "10l", "abcdefghij|klm"),
    ] {
        assert_eq!(after(text, keys), expected, "{keys} on {text:?}");
    }
}

#[test]
fn chapters_are_one_key_pair_away() {
    let chapters = ["uno\nun|o", "", "tre\ntre"];
    for (keys, expected) in [
        ("]]", "uno\nuno\n|\ntre\ntre"),
        ("2]]", "uno\nuno\n\n|tre\ntre"),
        ("[[", "|uno\nuno\n\ntre\ntre"),
        ("G[[", "uno\nuno\n\n|tre\ntre"),
        ("G2[[", "uno\nuno\n|\ntre\ntre"),
    ] {
        assert_eq!(Page::new(&chapters).keys(keys).shown(), expected, "{keys}");
    }
}

#[test]
fn half_a_page_goes_with_ctrl() {
    let mut page = Page::new(&["|a\nb\nc\nd\ne\nf"]);
    assert!(page.press(Key::Ctrl('d')));
    assert_eq!(page.shown(), "a\nb\n|c\nd\ne\nf");
    page.keys("2");
    assert!(page.press(Key::Ctrl('d')));
    assert_eq!(page.shown(), "a\nb\nc\nd\ne\n|f");
    assert!(page.press(Key::Ctrl('u')));
    assert_eq!(page.shown(), "a\nb\nc\n|d\ne\nf");
    // Any other key with Ctrl is a shortcut of the application.
    assert!(!page.press(Key::Ctrl('f')));
}

#[test]
fn insert_mode_starts_where_its_key_says_and_esc_ends_it() {
    for (text, keys, expected) in [
        ("a|b", "iX", "aX|b"),
        ("a|b", "aX", "abX|"),
        ("|", "aX", "X|"),
        ("  a|b", "IX", "  X|ab"),
        ("|ab\nc", "AX", "abX|\nc"),
        ("a|b\nc", "oX", "ab\nX|\nc"),
        ("a|b\nc", "OX", "X|\nab\nc"),
        ("a|b", "iX⎋", "a|Xb"),
        ("|ab", "i⎋", "|ab"),
        // Every key is text there, those of the commands too.
        ("a|b", "idd 0gg", "add 0gg|b"),
    ] {
        assert_eq!(after(text, keys), expected, "{keys} on {text:?}");
    }
}

#[test]
fn insert_mode_takes_esc_alone() {
    let mut vim = Vim::new();
    let text = ['a'];
    let text = Text::new(&text, &[0], "it");
    vim.press(Key::Char('i'), text, 0);
    assert_eq!(vim.mode(), Mode::Insert);
    let keys = ['a', '\n', '\t', '\u{8}', '[', '/'].map(Key::Char);
    let others = [Key::Ctrl('d'), Key::Ctrl('r'), Key::Left, Key::Down];
    for key in keys.into_iter().chain(others) {
        assert_eq!(vim.press(key, text, 0), Answer::PassOn, "{key:?}");
    }
    assert!(vim.moved(text, 0).is_empty() && vim.pointed(text, 0..1).is_empty());
    assert_eq!(vim.mode(), Mode::Insert);
}

#[test]
fn deleting_takes_what_the_motion_passes() {
    for (text, keys, expected) in [
        ("|uno due tre", "dw", "|due tre"),
        ("|uno due tre", "2dw", "|tre"),
        ("|uno due tre qua", "d2w", "|tre qua"),
        // The last word of a line does not join the next one.
        ("uno |due\ntre", "dw", "uno| \ntre"),
        ("uno due| tre", "db", "uno | tre"),
        ("|uno due", "de", "| due"),
        ("uno |due\ntre", "d$", "uno| \ntre"),
        ("uno |due\ntre", "D", "uno| \ntre"),
        ("uno |due", "d0", "|due"),
        ("a|bcd", "x", "a|cd"),
        ("a|bcd\ne", "9x", "|a\ne"),
        ("|e\u{301}a", "x", "|a"),
        ("|\na", "x", "|\na"),
        ("Uno. |Due. Tre.", "d)", "Uno. |Tre."),
        // Whole lines, with their line feed.
        ("uno\nd|ue\ntre", "dd", "uno\n|tre"),
        ("uno\ntr|e", "dd", "|uno"),
        ("un|o\ndue\ntre", "2dd", "|tre"),
        ("un|o", "dd", "|"),
        ("un|o\ndue\ntre", "dj", "|tre"),
        ("uno\ndu|e\ntre", "dk", "|tre"),
        ("uno\ndu|e\ntre", "dG", "|uno"),
        ("uno\ndu|e\ntre", "dgg", "|tre"),
        ("|uno\ndue", "d}", "|due"),
        ("u|no\ndue", "d}", "|u\ndue"),
        ("uno\n|due", "d{", "|due"),
        // An operator, a prefix or a count can be called off, or make no sense.
        ("|uno", "d⎋w", "un|o"),
        ("|uno due", "2⎋w", "uno |due"),
        ("|uno", "dy", "|uno"),
        ("|uno", "gx", "|uno"),
        ("|uno", "dgd", "|uno"),
    ] {
        assert_eq!(after(text, keys), expected, "{keys} on {text:?}");
    }
}

#[test]
fn changing_deletes_and_starts_to_type() {
    for (text, keys, expected) in [
        ("|uno due", "cwX", "X| due"),
        ("un|o due", "cwX", "unX| due"),
        ("|uno due tre", "2cwX", "X| tre"),
        ("uno\nd|ue\ntre", "ccX", "uno\nX|\ntre"),
        ("uno |due\ntre", "CX", "uno X|\ntre"),
        ("|\ntre", "ccX", "X|\ntre"),
        ("|\ntre", "c$X", "X|\ntre"),
    ] {
        assert_eq!(after(text, keys), expected, "{keys} on {text:?}");
    }
}

#[test]
fn a_copy_comes_back_as_what_it_was() {
    for (text, keys, expected) in [
        ("|uno due", "ywP", "|uno uno due"),
        ("|ab", "xp", "|ba"),
        ("un|o\ndue", "yyp", "un|o\nuno\ndue"),
        ("un|o\ndue", "yyjP", "uno\nun|o\ndue"),
        ("|uno\ndue", "ddp", "|due\nuno"),
        ("|ab", "yl3p", "|aaaab"),
        ("|", "p", "|"),
    ] {
        // Where the caret goes after a paste is for the page, so it stays here.
        let mut page = Page::new(&[text]);
        assert_eq!(page.keys(keys).shown(), expected, "{keys} on {text:?}");
    }
    let mut page = Page::new(&["un|o"]);
    page.keys("yy");
    page.vim.copied_elsewhere();
    page.copy = "X".to_owned();
    assert_eq!(page.keys("P").shown(), "un|Xo");
}

#[test]
fn visual_mode_selects_both_ends() {
    for (text, keys, expected) in [
        ("a|bcd", "v", "a‹b›cd"),
        ("a|bcd", "vl", "a‹bc›d"),
        ("ab|cd", "vh", "a‹bc›d"),
        ("a|bcd", "vlohh", "‹abc›d"),
        ("|uno due", "ve", "‹uno› due"),
        ("un|o\ndue\ntre", "V", "‹uno›\ndue\ntre"),
        ("un|o\ndue\ntre", "Vj", "‹uno\ndue›\ntre"),
        ("uno\nd|ue", "Vk", "‹uno\ndue›"),
        ("un|o\ndue", "vV", "‹uno›\ndue"),
        ("un|o\ndue", "vjv", "uno\ndu|e"),
        ("a|bcd", "vl⎋", "ab|cd"),
        ("a|bcd", "vld", "a|d"),
        ("a|bcd", "vlx", "a|d"),
        ("a|bcd", "vlcX", "aX|d"),
        ("a|bcd", "vly", "a|bcd"),
        ("uno\nd|ue\ntre", "Vd", "uno\n|tre"),
        ("un|o\ndue\ntre", "Vjy", "|uno\ndue\ntre"),
        ("un|o\ndue\ntre", "VjcX", "X|\ntre"),
        // The keys that only normal mode has do nothing.
        ("a|bcd", "viP", "a‹b›cd"),
    ] {
        assert_eq!(after(text, keys), expected, "{keys} on {text:?}");
    }
}

#[test]
fn the_pointer_sets_the_mode() {
    let mut page = Page::new(&["|abc"]);
    let point =
        |page: &mut Page, range: Range<usize>| page.with(|vim, text, _| vim.pointed(text, range));
    assert!(point(&mut page, 1..3).is_empty());
    assert_eq!(page.vim.mode(), Mode::Visual);
    assert_eq!(page.keys("d").shown(), "|a");
    page.keys("v");
    assert_eq!(point(&mut page, 1..1), [Command::Caret(0)]);
    assert_eq!(page.vim.mode(), Mode::Normal);
}

#[test]
fn chapters_stay_when_their_lines_go() {
    for (chapters, keys, expected) in [
        (["un|o", "due"], "dd", vec!["", "due"]),
        (["un|o\nuno", "due"], "2dd", vec!["", "due"]),
        (["uno\nun|o", "due\ndue"], "dj", vec!["uno", "due"]),
        (["un|o", "due"], "dG", vec!["", ""]),
        (["un|o", "due"], "d]]", vec!["un", "due"]),
        (["uno\nun|o", "due"], "vjd", vec!["uno\nun", ""]),
    ] {
        let mut page = Page::new(&chapters);
        page.keys(keys);
        let left: Vec<String> = page
            .book
            .chapters()
            .iter()
            .map(|chapter| chapter.body().visible_text())
            .collect();
        assert_eq!(left, expected, "{keys} on {chapters:?}");
        let at = page.caret;
        assert_eq!(
            page.with(|_, text, _| text.on_a_character(at)),
            at,
            "{keys}"
        );
    }
}

#[test]
fn undo_and_search_are_for_the_page() {
    let mut page = Page::new(&["|uno"]);
    page.keys("u3u/n2N");
    page.press(Key::Ctrl('r'));
    let again = |back, times| Command::FindAgain { back, times };
    assert_eq!(
        page.asked,
        [
            Command::Undo(1),
            Command::Undo(3),
            Command::Find,
            again(false, 1),
            again(true, 2),
            Command::Redo(1),
        ]
    );
}

/// No key does more than its own job outside insert mode, and a huge count ends.
#[test]
fn keys_without_a_meaning_do_nothing_and_counts_have_a_limit() {
    let text = "Uno due.\n\nT|re.";
    for key in ('!'..='~').chain(['\t', 'è', '«', '\u{FFFC}']) {
        if "iaIAoOxDCpP".contains(key) {
            continue;
        }
        let mut page = Page::new(&[text]);
        assert!(page.press(Key::Char(key)), "{key}");
        assert_eq!(page.book.project().text, text.replace('|', ""), "{key}");
    }
    assert_eq!(after(text, "99999999999999999999w"), "Uno due.\n\nTre|.");
    assert_eq!(after(text, "99999d99999h"), "Uno due.\n\n|re.");
}

/// Every pair of keys on every place of a text with all kinds of lines keeps the
/// caret in the text and on a character, and the chapters in the book.
#[test]
fn no_two_keys_leave_the_book() {
    let chapters = ["|A b. C!\n\n  d e\u{301}", "", "\nf", "g"];
    let whole = chapters.join("\n").chars().count() - 1;
    let keys = "hjklwbe0^$(){}gG[]xdycpPvVuoDC";
    for at in 0..=whole {
        for first in keys.chars() {
            for second in keys.chars() {
                let mut page = Page::new(&chapters);
                page.caret = at;
                page.caret = page.with(|_, text, at| text.on_a_character(at));
                page.selected = page.caret..page.caret;
                page.keys(&format!("{first}{second}"));
                let len = page.book.project().text.chars().count();
                assert!(page.caret <= len, "{first}{second} at {at}");
                assert_eq!(page.book.chapters().len(), chapters.len());
                if page.vim.mode() == Mode::Normal && !"pPgg".contains(second) {
                    let caret = page.caret;
                    let settled = page.with(|_, text, _| text.on_a_character(caret));
                    assert_eq!(settled, caret, "{first}{second} at {at}");
                }
            }
        }
    }
}
