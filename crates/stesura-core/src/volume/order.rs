//! Moving a line of a volume: a page of its own, or one of its books (BND-02).
//!
//! The books stand together. A page never comes between two of them, so one that is put
//! there goes to the nearer end, and one step of the keyboard takes it past them all.

use super::{outline, Entry};

/// The lines of a volume in a new order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    /// The pages by the number they had.
    pub pages: Vec<usize>,
    /// How many of them stand before the books.
    pub before: usize,
    /// The books by the number they had.
    pub books: Vec<usize>,
}

impl Arrangement {
    /// The order of a volume with `books` books after the first `before` of `pages` pages.
    #[must_use]
    pub fn of(pages: usize, before: usize, books: usize) -> Self {
        Self {
            pages: (0..pages).collect(),
            before: before.min(pages),
            books: (0..books).collect(),
        }
    }

    /// The order once line `from` stands in front of line `to`, both counted as
    /// [`outline`] lists them; `to` is the number of lines for the end. A line that is
    /// not there changes nothing.
    #[must_use]
    pub fn moved(&self, from: usize, to: usize) -> Self {
        let mut lines = outline(self.pages.len(), self.before, self.books.len());
        if from >= lines.len() {
            return self.clone();
        }
        let line = lines.remove(from);
        let at = if to > from { to - 1 } else { to }.min(lines.len());
        let mut next = self.clone();
        match line {
            Entry::Book(book) => {
                let ahead = lines[..at].iter();
                let ahead = ahead.filter(|line| matches!(line, Entry::Book(_))).count();
                let moved = next.books.remove(book);
                next.books.insert(ahead, moved);
            }
            Entry::Page(page) => {
                let ahead = lines[..at].iter();
                let books = ahead.filter(|line| matches!(line, Entry::Book(_))).count();
                let moved = next.pages.remove(page);
                next.pages.insert(at - books, moved);
                let front = self.before - usize::from(page < self.before);
                // Among the books: the nearer end.
                let is_front = at < front || books * 2 < self.books.len();
                next.before = front + usize::from(is_front);
            }
        }
        next
    }

    /// The order once line `from` took one step; `None` where there is no step to take.
    #[must_use]
    pub fn stepped(&self, from: usize, forward: bool) -> Option<Self> {
        let lines = outline(self.pages.len(), self.before, self.books.len());
        let line = lines.get(from)?;
        let beside = if forward {
            from + 1
        } else {
            from.checked_sub(1)?
        };
        let end_of_books = self.before + self.books.len();
        let to = match (line, lines.get(beside)?) {
            (Entry::Book(_), Entry::Page(_)) => return None,
            (Entry::Page(_), Entry::Book(_)) if forward => end_of_books,
            (Entry::Page(_), Entry::Book(_)) => self.before,
            _ if forward => from + 2,
            _ => beside,
        };
        Some(self.moved(from, to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pages, three books, one page.
    fn volume() -> Arrangement {
        Arrangement::of(3, 2, 3)
    }

    fn order(pages: &[usize], before: usize, books: &[usize]) -> Arrangement {
        Arrangement {
            pages: pages.to_vec(),
            before,
            books: books.to_vec(),
        }
    }

    #[test]
    fn a_book_moves_among_the_books_only() {
        assert_eq!(volume().moved(2, 5), order(&[0, 1, 2], 2, &[1, 2, 0]));
        assert_eq!(volume().moved(4, 0), order(&[0, 1, 2], 2, &[2, 0, 1]));
        assert_eq!(volume().moved(2, 6), order(&[0, 1, 2], 2, &[1, 2, 0]));
        assert_eq!(volume().stepped(2, false), None);
        assert_eq!(
            volume().stepped(2, true),
            Some(order(&[0, 1, 2], 2, &[1, 0, 2]))
        );
        assert_eq!(volume().stepped(4, true), None);
    }

    #[test]
    fn a_page_goes_past_all_the_books() {
        assert_eq!(volume().moved(0, 2), order(&[1, 0, 2], 2, &[0, 1, 2]));
        assert_eq!(volume().moved(0, 6), order(&[1, 2, 0], 1, &[0, 1, 2]));
        assert_eq!(volume().moved(5, 0), order(&[2, 0, 1], 3, &[0, 1, 2]));
        // Between the books it goes to the nearer end.
        assert_eq!(volume().moved(5, 3), order(&[0, 1, 2], 3, &[0, 1, 2]));
        assert_eq!(volume().moved(0, 4), order(&[1, 0, 2], 1, &[0, 1, 2]));
        assert_eq!(
            volume().stepped(1, true),
            Some(order(&[0, 1, 2], 1, &[0, 1, 2]))
        );
        assert_eq!(
            volume().stepped(5, false),
            Some(order(&[0, 1, 2], 3, &[0, 1, 2]))
        );
        assert_eq!(
            volume().stepped(1, false),
            Some(order(&[1, 0, 2], 2, &[0, 1, 2]))
        );
        assert_eq!(volume().stepped(5, true), None);
        assert_eq!(volume().stepped(0, false), None);
    }

    #[test]
    fn a_line_put_where_it_is_stays() {
        for line in 0..6 {
            assert_eq!(volume().moved(line, line), volume(), "{line}");
            assert_eq!(volume().moved(line, line + 1), volume(), "{line}");
        }
        assert_eq!(volume().moved(9, 0), volume());
    }
}
