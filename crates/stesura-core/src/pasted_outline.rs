//! Reading an outline from the clipboard (OUT-09).
//!
//! Other programs give a list as HTML, whose nesting tells the levels, or as plain
//! text, where only indents and markers do. Both are read into one list of
//! [`OutlineEntry`]; what an entry becomes is the decision of the place it is
//! pasted on.
//!
//! Lines without a marker or an indent are the ambiguous case: they can be a list
//! or prose. They are read, one entry a line, and [`PastedOutline::is_list`] says
//! that nothing marks them as a list, so that a field of text can keep them as text.

/// One item of an outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineEntry {
    /// The words of the item, on one line and never empty.
    pub text: String,
    /// How many items it is under; 0 for the first entry.
    pub depth: usize,
}

/// What the clipboard holds, read as an outline.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PastedOutline {
    pub entries: Vec<OutlineEntry>,
    /// Whether its form says that it is a list: markers, levels or list elements.
    pub is_list: bool,
}

/// Columns a tab counts for in an indent.
const TAB_COLUMNS: usize = 4;
/// Numbers with more digits are years and the like, not markers.
const MARKER_DIGITS: usize = 3;
const BULLETS: [char; 11] = ['-', '*', '+', '•', '◦', '▪', '‣', '·', '○', '–', '—'];

impl PastedOutline {
    /// Reads plain text, one entry for each line that has words. Leading bullets,
    /// numbers and letters are taken off; the level comes from Markdown headings,
    /// from numbers such as 1.2, or from the indent.
    #[must_use]
    pub fn from_text(text: &str) -> Self {
        let lines: Vec<Line> = text.lines().filter_map(Line::read).collect();
        // One "A. Rossi" is a name; two such lines are a list.
        let lettered = |line: &&Line| matches!(line.marker, Marker::Letter);
        let has_letters = lines.iter().filter(lettered).count() > 1;

        let mut entries = Vec::with_capacity(lines.len());
        let mut is_list = false;
        // The indents of the entries this line is under, and the level of the last
        // heading, which everything up to the next one is under.
        let mut indents: Vec<usize> = Vec::new();
        let mut heading = 0;
        for line in &lines {
            let is_marked = match line.marker {
                Marker::None => false,
                Marker::Letter => has_letters,
                Marker::Heading(_) | Marker::Number(_) | Marker::Bullet => true,
            };
            let depth = if let Marker::Heading(level) = line.marker {
                heading = level;
                indents.clear();
                level - 1
            } else {
                while indents.last().is_some_and(|&indent| indent >= line.indent) {
                    indents.pop();
                }
                indents.push(line.indent);
                let numbered = match line.marker {
                    Marker::Number(level) => level - 1,
                    _ => 0,
                };
                heading + numbered.max(indents.len() - 1)
            };
            is_list |= is_marked || depth > 0;
            let words = if is_marked { line.words } else { line.whole };
            entries.push(OutlineEntry {
                text: words.split_whitespace().collect::<Vec<_>>().join(" "),
                depth,
            });
        }
        Self {
            entries: from_zero(entries),
            is_list,
        }
    }

    /// Reads the HTML of the clipboard, or `None` when there is no list in it: the
    /// plain text then says as much.
    ///
    /// The levels are those of nested `<ul>` and `<ol>`, or of the `mso-list` styles
    /// of Word. Text beside the lists is an entry too, with the lists under it.
    #[must_use]
    pub fn from_html(html: &str) -> Option<Self> {
        let mut reader = HtmlReader::default();
        reader.read(html);
        if !reader.has_list {
            return None;
        }
        let shift = usize::from(reader.items.iter().any(|item| item.level.is_none()));
        let entries = reader.items.into_iter().map(|item| OutlineEntry {
            text: item.text,
            depth: item.level.map_or(0, |level| level + shift),
        });
        Some(Self {
            entries: from_zero(entries.collect()),
            is_list: true,
        })
    }
}

/// `entries` with levels that start at 0 and go down one at a time.
fn from_zero(mut entries: Vec<OutlineEntry>) -> Vec<OutlineEntry> {
    // The levels, as given, of the entries the current one is under.
    let mut above: Vec<usize> = Vec::new();
    for entry in &mut entries {
        while above.last().is_some_and(|&depth| depth >= entry.depth) {
            above.pop();
        }
        above.push(entry.depth);
        entry.depth = above.len() - 1;
    }
    entries
}

/// What stands before the words of a line.
#[derive(Clone, Copy)]
enum Marker {
    None,
    Bullet,
    /// A letter or a Roman number.
    Letter,
    /// A number, with how many parts it has: 1.2 has two.
    Number(usize),
    /// A Markdown heading of this level.
    Heading(usize),
}

struct Line<'a> {
    /// The columns before the marker.
    indent: usize,
    marker: Marker,
    /// The text after the marker.
    words: &'a str,
    /// The text with the marker.
    whole: &'a str,
}

impl<'a> Line<'a> {
    /// `None` for a line without words.
    fn read(line: &'a str) -> Option<Self> {
        let whole = line.trim_start();
        let blanks = &line[..line.len() - whole.len()];
        let width = |c| if c == '\t' { TAB_COLUMNS } else { 1 };
        let whole = whole.trim_end();
        let (marker, words) = marker_of(whole);
        (!words.is_empty()).then(|| Self {
            indent: blanks.chars().map(width).sum(),
            marker,
            words,
            whole,
        })
    }
}

/// The marker `line` starts with and what follows it.
fn marker_of(line: &str) -> (Marker, &str) {
    let (first, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
    let rest = rest.trim_start();
    let level = first.len();
    if (1..=6).contains(&level) && first.bytes().all(|b| b == b'#') {
        return (Marker::Heading(level), rest);
    }
    let mut chars = first.chars();
    if let (Some(bullet), None) = (chars.next(), chars.next()) {
        // Word writes its second bullet as the letter o before a tab.
        let is_word = bullet == 'o' && line[1..].starts_with('\t');
        if is_word || BULLETS.contains(&bullet) {
            return (Marker::Bullet, without_checkbox(rest));
        }
    }
    let label = first.strip_prefix('(').unwrap_or(first);
    let ends = label.ends_with(['.', ')']);
    let label = label.trim_end_matches(['.', ')']);
    let mut parts = label.split('.');
    let is_number = |part: &str| {
        (1..=MARKER_DIGITS).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit())
    };
    let count = label.split('.').count();
    // A number alone needs its point or bracket; 1.2 is one without.
    if parts.all(is_number) && (ends || count > 1) && !rest.is_empty() {
        return (Marker::Number(count), rest);
    }
    let is_letter = label.len() == 1 && label.bytes().all(|b| b.is_ascii_alphabetic());
    let is_roman = !label.is_empty() && label.bytes().all(|b| b"ivxIVX".contains(&b));
    if ends && (is_letter || is_roman) && !rest.is_empty() {
        return (Marker::Letter, rest);
    }
    (Marker::None, line)
}

fn without_checkbox(words: &str) -> &str {
    let boxes = ["[ ] ", "[x] ", "[X] "];
    let found = boxes.iter().find_map(|mark| words.strip_prefix(mark));
    found.unwrap_or(words).trim_start()
}

/// An item of the HTML: `level` counts the lists around it, or is `None` for text
/// beside them.
struct Item {
    level: Option<usize>,
    text: String,
}

/// The state of one pass over the tags and the text of a page.
#[derive(Default)]
struct HtmlReader {
    items: Vec<Item>,
    has_list: bool,
    /// Lists open now.
    lists: usize,
    /// The level of a Word paragraph that is in a list.
    word_level: Option<usize>,
    /// The text of the item being read.
    text: String,
}

impl HtmlReader {
    fn read(&mut self, html: &str) {
        let mut rest = html;
        // From tag to tag: the text before each belongs to the item being read.
        while let Some(start) = rest.find('<') {
            self.add_text(&rest[..start]);
            rest = &rest[start..];
            // What is not shown is skipped whole. Word puts the marker of an item
            // in a conditional block.
            let hidden = [
                ("<!--", "-->"),
                ("<![if !supportLists]>", "<![endif]>"),
                ("<style", "</style>"),
                ("<script", "</script>"),
                ("<head>", "</head>"),
                ("<title", "</title>"),
            ];
            let starts = |mark: &str| {
                let start = rest.get(..mark.len());
                start.is_some_and(|start| start.eq_ignore_ascii_case(mark))
            };
            if let Some((_, end)) = hidden.iter().find(|(mark, _)| starts(mark)) {
                let lower = rest.to_ascii_lowercase();
                let end_mark = end.to_ascii_lowercase();
                rest = lower
                    .find(&end_mark)
                    .map_or("", |at| &rest[at + end.len()..]);
                continue;
            }
            let Some(end) = rest.find('>') else {
                return self.close_item();
            };
            self.tag(&rest[1..end]);
            rest = &rest[end + 1..];
        }
        self.add_text(rest);
        self.close_item();
    }

    fn tag(&mut self, tag: &str) {
        let is_end = tag.starts_with('/');
        let body = tag.trim_start_matches('/');
        let name = body.split([' ', '\t', '\r', '\n', '/']).next();
        match name.unwrap_or_default().to_ascii_lowercase().as_str() {
            "ul" | "ol" => {
                self.close_item();
                self.has_list = true;
                self.lists = if is_end {
                    self.lists.saturating_sub(1)
                } else {
                    self.lists + 1
                };
            }
            "li" => self.close_item(),
            // A paragraph inside an item is part of it.
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" => {
                if self.lists > 0 {
                    self.text.push(' ');
                    return;
                }
                self.close_item();
                self.word_level = (!is_end).then(|| word_level(body)).flatten();
                self.has_list |= self.word_level.is_some();
            }
            "br" | "td" | "th" => self.text.push(' '),
            _ => {}
        }
    }

    fn add_text(&mut self, text: &str) {
        push_decoded(&mut self.text, text);
    }

    /// Ends the item being read; one without words is none.
    fn close_item(&mut self) {
        let text = std::mem::take(&mut self.text);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let level = self.lists.checked_sub(1).or(self.word_level.take());
        if !text.is_empty() {
            self.items.push(Item { level, text });
        }
    }
}

/// The level, from 0, that the `mso-list` style of a Word paragraph gives.
fn word_level(tag: &str) -> Option<usize> {
    let style = &tag[tag.find("mso-list:")?..];
    let level = &style[style.find("level")? + "level".len()..];
    let digits = level.bytes().take_while(u8::is_ascii_digit).count();
    let level: usize = level[..digits].parse().ok()?;
    level.checked_sub(1)
}

/// Appends `text` with its character references decoded; an unknown one stays as
/// it is written.
fn push_decoded(out: &mut String, text: &str) {
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(';').filter(|&end| end <= 10);
        let decoded = end.and_then(|end| Some((reference(&rest[1..end])?, end)));
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
}

/// The character a reference names. Programs write letters as they are, or as
/// numbers; the names are those they use for marks.
fn reference(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let hex = number.strip_prefix(['x', 'X']);
        let code = match hex {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?).filter(|c| !c.is_control());
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{A0}',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "laquo" => '«',
        "raquo" => '»',
        "agrave" => 'à',
        "egrave" => 'è',
        "eacute" => 'é',
        "igrave" => 'ì',
        "ograve" => 'ò',
        "ugrave" => 'ù',
        "Egrave" => 'È',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(outline: &PastedOutline) -> Vec<(usize, &str)> {
        let entries = outline.entries.iter();
        entries.map(|e| (e.depth, e.text.as_str())).collect()
    }

    #[test]
    fn indents_and_markers_give_the_levels() {
        for text in [
            "- One\n  - Two\n  - Three\n- Four",
            "One\n\tTwo\n\tThree\nFour",
            "1. One\n1.1 Two\n1.2 Three\n2. Four",
            "1) One\n    a) Two\n    b) Three\n2) Four",
            "# One\n## Two\n## Three\n# Four",
            "# One\n- Two\n- Three\n# Four",
            "•\tOne\no\tTwo\no\tThree\n•\tFour",
            "* [ ] One\n\n   * [x]   Two\r\n   * Three  \n* Four\n",
        ] {
            let outline = PastedOutline::from_text(text);
            assert!(outline.is_list, "{text:?}");
            let expected = if text.starts_with('•') {
                // Word marks the level by the bullet alone when it writes text.
                vec![(0, "One"), (0, "Two"), (0, "Three"), (0, "Four")]
            } else {
                vec![(0, "One"), (1, "Two"), (1, "Three"), (0, "Four")]
            };
            assert_eq!(of(&outline), expected, "{text:?}");
        }
    }

    #[test]
    fn lines_without_a_mark_are_read_and_said_to_be_no_list() {
        let outline = PastedOutline::from_text("He leaves.\n\nShe stays.");
        assert_eq!(of(&outline), [(0, "He leaves."), (0, "She stays.")]);
        assert!(!outline.is_list);
        assert_eq!(PastedOutline::from_text(" \n\n"), PastedOutline::default());
    }

    #[test]
    fn words_that_only_look_like_a_marker_stay() {
        for line in [
            "A. Rossi arrives",
            "1984. A year",
            "3 men",
            "-5 degrees",
            "I. Newton",
        ] {
            let outline = PastedOutline::from_text(line);
            assert_eq!(of(&outline), [(0, line)]);
        }
        let list = PastedOutline::from_text("i. One\nii. Two");
        assert_eq!(of(&list), [(0, "One"), (0, "Two")]);
    }

    #[test]
    fn an_uneven_indent_never_skips_a_level() {
        let outline = PastedOutline::from_text("    - One\n          - Two\n      - Three\n- Four");
        assert_eq!(
            of(&outline),
            [(0, "One"), (1, "Two"), (1, "Three"), (0, "Four")]
        );
    }

    #[test]
    fn nested_lists_of_a_page_give_the_levels() {
        let nested = "<html><head><title>x</title></head><body><!--StartFragment--><ul>\
             <li><p>One &amp; <b>only</b></p><ul><li>Two&nbsp;</li><li>Th<i>ree</i></li></ul></li>\
             <li>Fo&#117;r</li></ul></body></html>";
        // As Google Docs nests them: a list beside the item and not in it.
        let beside =
            "<ol><li>One &amp; only</li><ol><li>Two</li><li>Three</li></ol><li>Four</li></ol>";
        for html in [nested, beside] {
            let outline = PastedOutline::from_html(html).unwrap();
            let expected = [(0, "One & only"), (1, "Two"), (1, "Three"), (0, "Four")];
            assert_eq!(of(&outline), expected);
        }
    }

    #[test]
    fn the_list_paragraphs_of_word_give_the_levels() {
        let html = "<style>p {}</style>\
            <p class=MsoListParagraph style='mso-list:l0 level1 lfo1'><![if !supportLists]>\
            <span>1.<span>&nbsp; </span></span><![endif]>One</p>\
            <p class=MsoListParagraph style='mso-list:l0 level2 lfo1'><![if !supportLists]>\
            <span>a.</span><![endif]>Two</p>";
        let outline = PastedOutline::from_html(html).unwrap();
        assert_eq!(of(&outline), [(0, "One"), (1, "Two")]);
    }

    #[test]
    fn text_beside_the_lists_holds_them() {
        let html = "<p>One</p><ul><li>Two</li></ul><h2>Three</h2><ul><li>Four</li></ul>";
        let outline = PastedOutline::from_html(html).unwrap();
        assert_eq!(
            of(&outline),
            [(0, "One"), (1, "Two"), (0, "Three"), (1, "Four")]
        );
    }

    #[test]
    fn a_page_without_a_list_is_none_and_a_broken_one_is_read_as_far_as_it_goes() {
        assert_eq!(PastedOutline::from_html("<p>One</p><p>Two</p>"), None);
        assert_eq!(PastedOutline::from_html(""), None);
        for broken in [
            "<ul><li>One<",
            "</ul><ul><li>One<b",
            "<ul><li>One<!-- x",
            "<ul>One &#xFFFFFFFF",
        ] {
            let outline = PastedOutline::from_html(broken).unwrap();
            assert!(outline.entries[0].text.starts_with("One"), "{broken}");
        }
    }
}
