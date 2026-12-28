//! What a key means in a screenplay (SCR-02, SCR-04).
//!
//! The rules are pure: they look at the line of the caret and say what follows.
//! [`EditingSession`](crate::editing_session::EditingSession) applies each of them as a
//! history entry of its own, so one Undo gives back what was typed.

use super::suggest::{parted_open, DASH};
use crate::document::model::{ScriptElement, SectionMark};
use crate::fountain::{is_capitals, is_heading, is_transition, place_in};
use ScriptElement::{
    Action, ActionLine, Centered, Character, Dialogue, PageBreak, Parenthetical, SceneHeading,
    Shot, Title, Transition,
};

const HEADING: ScriptElement = SceneHeading(SectionMark::Unmarked);

/// Characters of the longest name that a line in capitals is taken for.
const LONGEST_NAME: usize = 38;

/// The line of the caret.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Typed<'a> {
    pub(crate) element: ScriptElement,
    pub(crate) text: &'a str,
    /// The caret, in characters from the start of the line.
    pub(crate) caret: usize,
}

impl Typed<'_> {
    fn is_at_end(&self) -> bool {
        self.caret == self.text.chars().count()
    }

    /// Whether the author has written nothing in it.
    fn is_blank(&self) -> bool {
        self.text.is_empty() || self.element == Parenthetical && self.text == "()"
    }
}

/// What Enter does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Enter {
    /// The empty line becomes another element.
    Become(ScriptElement),
    /// The line ends at the caret, or at its end for `whole`. The first element is
    /// that of the line, the second that of the one after it.
    Break {
        own: ScriptElement,
        next: ScriptElement,
        whole: bool,
    },
}

impl Enter {
    /// What Enter does in `line`. `may_be_name` says that the author did not refuse to
    /// have this line taken for a name.
    pub(crate) fn in_line(line: Typed<'_>, may_be_name: bool) -> Self {
        let element = line.element;
        let split = |own, next| Self::Break {
            own,
            next,
            whole: false,
        };
        if element == PageBreak || element.is_title() {
            let next = if element == PageBreak {
                Action
            } else {
                element
            };
            return split(element, next);
        }
        if line.is_blank() {
            // Enter again after a speech asks for the next name.
            return Self::Become(match element {
                Action | ActionLine => Character,
                _ => Action,
            });
        }
        if line.caret == 0 {
            return split(Action, element);
        }
        let is_last = line.is_at_end();
        match element {
            Action | ActionLine if is_last && may_be_name && looks_like_name(line.text) => {
                split(Character, Dialogue)
            }
            Dialogue if !is_last => split(Dialogue, Dialogue),
            Centered if !is_last => split(Centered, Centered),
            Character => split(Character, Dialogue),
            Parenthetical => Self::Break {
                own: Parenthetical,
                next: Dialogue,
                // The closing parenthesis stays with the words.
                whole: line.caret + 1 >= line.text.chars().count(),
            },
            own => split(own, Action),
        }
    }
}

/// Whether a line of action looks like the name of who speaks next.
fn looks_like_name(line: &str) -> bool {
    is_capitals(line)
        && line.chars().count() <= LONGEST_NAME
        && !line.ends_with(['.', '!', '?', ':', ',', ';'])
}

/// What a character just typed before the caret turns the line into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inferred {
    Element(ScriptElement),
    /// The parenthesis opens a remark on how the speech is said, and gets its pair.
    Remark,
    /// The parenthesis closes one that has its pair already.
    Closed,
}

/// What the line is, now that the author typed the character before the caret.
/// `None` when it stays what it is.
///
/// It is asked at one character only, so a line that the author turned back stays so.
pub(crate) fn inferred(line: Typed<'_>) -> Option<Inferred> {
    let typed = line.text.chars().nth(line.caret.checked_sub(1)?)?;
    match (line.element, typed) {
        (Action, '.' | ' ') => {
            let start: String = line.text.chars().take(line.caret).collect();
            let place = &start[..start.len() - 1];
            let is_shouted = typed == '.' || is_capitals(place);
            // One character later the line would have been one already.
            let opens = is_heading(&start) && !is_heading(place);
            (opens && is_shouted).then_some(Inferred::Element(HEADING))
        }
        (Action, ':') if line.is_at_end() && is_transition(line.text) => {
            Some(Inferred::Element(Transition))
        }
        (Dialogue, '(') if line.text == "(" => Some(Inferred::Remark),
        (Parenthetical, ')') if line.caret + 1 == line.text.chars().count() => {
            line.text.ends_with("))").then_some(Inferred::Closed)
        }
        _ => None,
    }
}

/// What Tab does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    /// Writes this at the end of a heading, which the line is from now on.
    Heading(&'static str),
    Become(ScriptElement),
    /// There is nothing to step to.
    Nothing,
}

impl Tab {
    /// What Tab does in `line`, or Shift+Tab with `back`.
    pub(crate) fn in_line(line: Typed<'_>, back: bool) -> Self {
        if line.is_at_end() && !back {
            if matches!(line.element, Action | ActionLine) && is_heading(&format!("{}.", line.text))
            {
                return Self::Heading(". ");
            }
            if let (SceneHeading(_), Some(place)) = (line.element, place_in(line.text)) {
                let place = if place.is_empty() && !line.text.ends_with(' ') {
                    " "
                } else if place.is_empty() || parted_open(place).is_some() {
                    ""
                } else {
                    DASH
                };
                return match place {
                    "" => Self::Nothing,
                    added => Self::Heading(added),
                };
            }
        }
        let own = match line.element {
            Title(_) | PageBreak | Centered => return Self::Nothing,
            ActionLine => Action,
            element => element,
        };
        let choices = ScriptElement::CHOICES;
        let at = choices.iter().position(|choice| choice.is_like(own));
        let step = if back { choices.len() - 1 } else { 1 };
        at.map_or(Self::Nothing, |at| {
            Self::Become(choices[(at + step) % choices.len()])
        })
    }
}

/// What Backspace does before the caret deletes a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Backspace {
    /// The name over the empty speech was not one: it is action again.
    NoName,
    /// The empty line is action again, or a line of the speech when it is a remark.
    Become(ScriptElement),
}

impl Backspace {
    /// What Backspace does in `line` under a line that is `before`; `None` when it
    /// only deletes.
    pub(crate) fn in_line(line: Typed<'_>, before: Option<ScriptElement>) -> Option<Self> {
        match line.element {
            _ if !line.is_blank() || line.caret > 1 => None,
            Parenthetical if line.text == "()" => {
                (line.caret == 1).then_some(Self::Become(Dialogue))
            }
            Dialogue | Parenthetical if before == Some(Character) => Some(Self::NoName),
            Action | ActionLine | PageBreak | Title(_) => None,
            _ => Some(Self::Become(Action)),
        }
    }
}

/// The capitals that `text` takes when the author leaves the line: a heading, a shot
/// and a transition always, and a name that has none of its own but the first letters.
/// `McCOY` stays.
pub(crate) fn settled_capitals(element: ScriptElement, text: &str) -> bool {
    match element {
        SceneHeading(_) | Transition | Shot => true,
        Character => {
            let mut before = ' ';
            text.chars().all(|c| {
                let is_first = !before.is_alphabetic();
                before = c;
                is_first || !c.is_uppercase()
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
