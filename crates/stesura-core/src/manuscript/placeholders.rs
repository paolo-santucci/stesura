//! The placeholders of the whole book, in reading order.

use super::{Manuscript, Position};
use crate::document::model::PlaceholderId;

/// A reminder the author left at a point of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placeholder {
    /// Identity, stable while the text around it moves.
    pub id: PlaceholderId,
    /// Where its one scalar stands.
    pub at: Position,
    /// The reminder; empty when the author left none.
    pub reminder: String,
}

impl Manuscript {
    /// Every placeholder of the book, in reading order.
    #[must_use]
    pub fn placeholders(&self) -> Vec<Placeholder> {
        self.chapters()
            .iter()
            .flat_map(|chapter| {
                chapter.placeholders().into_iter().map(|mark| Placeholder {
                    id: mark.id,
                    at: Position {
                        chapter: chapter.id(),
                        offset: mark.offset,
                    },
                    reminder: mark.reminder.into(),
                })
            })
            .collect()
    }

    /// The first placeholder after `from`, or the first of the book when none
    /// follows; `None` in a book without placeholders.
    #[must_use]
    pub fn placeholder_after(&self, from: Position) -> Option<Placeholder> {
        let from = self.rank(from);
        let all = self.placeholders();
        let next = all.iter().find(|mark| self.rank(mark.at) > from);
        next.or(all.first()).cloned()
    }

    /// The last placeholder before `from`, or the last of the book when none
    /// precedes; `None` in a book without placeholders.
    #[must_use]
    pub fn placeholder_before(&self, from: Position) -> Option<Placeholder> {
        let from = self.rank(from);
        let all = self.placeholders();
        let previous = all.iter().rev().find(|mark| self.rank(mark.at) < from);
        previous.or(all.last()).cloned()
    }

    /// A position as (chapter index, offset), which orders positions as they are
    /// read. An unknown chapter ranks after every other.
    fn rank(&self, position: Position) -> (usize, usize) {
        let index = self
            .chapters()
            .iter()
            .position(|chapter| chapter.id() == position.chapter)
            .unwrap_or(self.chapters().len());
        (index, position.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_chapter;
    use uuid::Uuid;

    #[test]
    fn placeholders_are_walked_in_reading_order_and_wrap_around() {
        let mark = |n: u8, reminder: &str| {
            format!("[{reminder}]{{#p-00000000-0000-4000-8000-00000000000{n} .placeholder}}")
        };
        let ids = [Uuid::from_u128(9), Uuid::from_u128(1)];
        let book = Manuscript::new(vec![
            parse_chapter(
                ids[0],
                None,
                &format!("a {} b {}", mark(1, "uno"), mark(2, "due")),
            ),
            parse_chapter(ids[1], None, &format!("{} c", mark(3, "tre"))),
        ])
        .unwrap();
        let all = book.placeholders();
        let seen: Vec<_> = all.iter().map(|p| (p.at.offset, &*p.reminder)).collect();
        assert_eq!(seen, [(2, "uno"), (6, "due"), (0, "tre")]);
        let from = |chapter, offset| Position { chapter, offset };
        let after = |at| book.placeholder_after(at).unwrap().reminder;
        let before = |at| book.placeholder_before(at).unwrap().reminder;
        assert_eq!(after(from(ids[0], 0)), "uno");
        assert_eq!(after(from(ids[0], 2)), "due");
        assert_eq!(after(from(ids[0], 6)), "tre");
        assert_eq!(after(from(ids[1], 0)), "uno");
        assert_eq!(before(from(ids[0], 2)), "tre");
        assert_eq!(before(from(ids[1], 0)), "due");
        let none = Manuscript::new(vec![parse_chapter(ids[0], None, "a")]).unwrap();
        assert_eq!(none.placeholder_after(from(ids[0], 0)), None);
        assert_eq!(none.placeholder_before(from(ids[0], 0)), None);
    }
}
