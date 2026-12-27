//! The identifiers of imported things.
//!
//! They follow from the names NEO gave them, so importing the same library twice
//! gives the same identifiers: a book that is already there is recognised, and a
//! chapter has one identity in the book and in its snapshots.

use sha2::{Digest, Sha256};
use std::collections::HashSet;
use uuid::{Builder, Uuid};

/// The identifiers of one book.
#[derive(Clone, Debug)]
pub(super) struct Identities {
    /// The name of the folder of the book, which is what NEO knows it by.
    book: String,
    taken: HashSet<Uuid>,
}

impl Identities {
    pub(super) fn new(book: &str) -> Self {
        Self {
            book: book.to_owned(),
            taken: HashSet::new(),
        }
    }

    /// The same book, for a text that stands apart from the others, such as a
    /// snapshot: what it names has the identity it has in the book.
    pub(super) fn apart(&self) -> Self {
        Self::new(&self.book)
    }

    pub(super) fn book(&self) -> Uuid {
        derived(&["book", &self.book])
    }

    /// The identifier of the thing NEO calls `name` among those of `kind`.
    pub(super) fn of(&self, kind: &str, name: &str) -> Uuid {
        derived(&[kind, &self.book, name])
    }

    /// As [`Identities::of`], for a thing that is written now: a copy that carries
    /// the name of another one gets an identifier of its own.
    pub(super) fn claim(&mut self, kind: &str, name: &str) -> Uuid {
        let mut id = self.of(kind, name);
        let mut copy = 1;
        while !self.taken.insert(id) {
            copy += 1;
            id = derived(&[kind, &self.book, name, &copy.to_string()]);
        }
        id
    }
}

/// A version 8 UUID from the hash of `parts`, each closed by a NUL.
fn derived(parts: &[&str]) -> Uuid {
    let mut hash = Sha256::new();
    hash.update(b"stesura import from neo\0");
    for part in parts {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    Builder::from_custom_bytes(bytes).into_uuid()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_the_same_identifier_and_a_copy_another_one() {
        let mut ids = Identities::new("book-il-ponte-1a");
        let first = ids.claim("section", "sec-1");
        assert_eq!(
            first,
            Identities::new("book-il-ponte-1a").of("section", "sec-1")
        );
        assert_ne!(first, ids.claim("section", "sec-1"));
        assert_ne!(first, ids.of("chapter", "sec-1"));
        assert_ne!(first, Identities::new("book-altro").of("section", "sec-1"));
    }

    /// The identifiers are on disk in every imported library: they never change.
    #[test]
    fn the_identifiers_are_stable() {
        let id = Identities::new("book-a").of("chapter", "ch-1");
        assert_eq!(id.get_version_num(), 8);
        assert_eq!(id.to_string(), "ae9b7bed-9aab-83fc-9780-ec5677edda60");
    }
}
