//! The keys of Vim as Keyboard Shortcuts and Preferences list them (KEY-06; mockup 46).
//!
//! The mockup shows the first two groups; the others have the same form.

use gettextrs::gettext;

use super::super::key_caps::{KeyGroup, KeyRow};

/// The groups, in the order of the list.
pub(super) fn groups() -> Vec<KeyGroup> {
    let row = |label: String, caps| KeyRow { label, caps };
    let group = |title: String, rows| KeyGroup {
        title,
        family: gettext("Vim Keys"),
        rows,
    };
    vec![
        group(
            gettext("Vim Keys: Modes"),
            vec![
                row(gettext("Insert before or after the letter"), &["i", "a"]),
                row(
                    gettext("Insert at the start or end of the line"),
                    &["I", "A"],
                ),
                row(gettext("New line below or above"), &["o", "O"]),
                row(gettext("Select letters or lines"), &["v", "V"]),
                row(gettext("Back to Normal"), &["Esc"]),
            ],
        ),
        group(
            gettext("Vim Keys: Moving"),
            vec![
                row(gettext("Left, down, up, right"), &["h", "j", "k", "l"]),
                row(gettext("Word, word back, end of word"), &["w", "b", "e"]),
                row(gettext("Start and end of the line"), &["0", "$"]),
                row(gettext("Sentence back and forward"), &["(", ")"]),
                row(gettext("Paragraph back and forward"), &["{", "}"]),
                row(gettext("Chapter back and forward"), &["[[", "]]"]),
                row(gettext("Start and end of the book"), &["gg", "G"]),
            ],
        ),
        group(
            gettext("Vim Keys: Scrolling and Finding"),
            vec![
                row(gettext("Half a page down and up"), &["Ctrl+D", "Ctrl+U"]),
                row(gettext("Find"), &["/"]),
                row(gettext("Next and previous match"), &["n", "N"]),
            ],
        ),
        group(
            gettext("Vim Keys: Editing"),
            vec![
                row(
                    gettext("Delete, copy or change up to a move"),
                    &["d", "y", "c"],
                ),
                row(
                    gettext("Delete, copy or change the line"),
                    &["dd", "yy", "cc"],
                ),
                row(
                    gettext("Delete or change up to the end of the line"),
                    &["D", "C"],
                ),
                row(gettext("Delete the letter"), &["x"]),
                row(gettext("Paste after or before"), &["p", "P"]),
                row(gettext("Undo and redo"), &["u", "Ctrl+R"]),
                row(gettext("Repeat a key, such as three words"), &["3", "w"]),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::vim::{Answer, Key, Text, Vim};

    /// The keys that write the cap `cap`.
    fn typed(cap: &str) -> Vec<Key> {
        match cap.strip_prefix("Ctrl+") {
            _ if cap == "Esc" => vec![Key::Escape],
            Some(letter) => letter
                .chars()
                .map(|letter| Key::Ctrl(letter.to_ascii_lowercase()))
                .collect(),
            None => cap.chars().map(Key::Char).collect(),
        }
    }

    #[test]
    fn every_key_of_the_list_is_one_that_vim_takes() {
        let characters: Vec<char> = "One two. Three four.\nFive six.".chars().collect();
        let text = Text::new(&characters, &[0], "en-GB");
        for row in groups().iter().flat_map(|group| &group.rows) {
            assert!(!row.label.is_empty() && !row.caps.is_empty());
            for cap in row.caps {
                let mut vim = Vim::new();
                // Back to Normal means something only from another mode.
                if *cap == "Esc" {
                    let _ = vim.press(Key::Char('i'), text, 4);
                }
                let before = format!("{vim:?}");
                for key in typed(cap) {
                    let answer = vim.press(key, text, 4);
                    let Answer::Taken(commands) = answer else {
                        panic!("{cap} goes on to the text");
                    };
                    // Either it did something or it waits for the next key.
                    let is_known = !commands.is_empty() || format!("{vim:?}") != before;
                    assert!(is_known, "{cap} does nothing");
                }
            }
        }
    }
}
