//! What a book load found and kept, in a form that cannot carry an author's
//! words or a path (NFR-09).
//!
//! Every type here holds only identifiers, counts, indexes and fieldless
//! enums. A key name, a title, a file name or a parser message never enters a
//! report, so the report can be logged and shown without leaking manuscript
//! content or the library location. The module does not know the document
//! model: the loader fills the report in.

use std::fmt;
use uuid::Uuid;

/// The folder an item file lives in, and so its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// `sections/<uuid>.md`.
    Section,
    /// `notes/<uuid>.md`.
    Note,
    /// `darlings/<uuid>.md`.
    Darling,
    /// `loose/<uuid>.md`.
    Loose,
}

impl fmt::Display for ItemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Section => f.write_str("section"),
            Self::Note => f.write_str("note"),
            Self::Darling => f.write_str("Darling"),
            Self::Loose => f.write_str("loose card"),
        }
    }
}

/// The TOML file an unknown-key count was taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TomlSource {
    /// `book.toml`.
    Manifest,
    /// The header of one item file.
    Item(ItemKind, Uuid),
}

/// Keys this build does not know in one TOML file. They are kept on rewrite;
/// only their number is reported, because a key name may be an author's word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownKeys {
    /// The file the keys are in.
    pub source: TomlSource,
    /// How many keys. Never zero in a report.
    pub count: usize,
}

/// Why an item file could not be read. The file is left as it is: never
/// opened for writing, rewritten or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemDamage {
    /// A symlink, a directory or another entry that is not a regular file.
    NotRegular,
    /// The bytes are not UTF-8.
    NotUtf8,
    /// No opening `+++` fence: an empty file, a CRLF file, plain text.
    MissingHeader,
    /// An opening fence without a closing one, or a header that is not valid
    /// TOML or does not describe the item.
    InvalidHeader,
    /// A `schema_version` other than the one this build writes.
    UnsupportedVersion,
}

impl fmt::Display for ItemDamage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRegular => f.write_str("not a regular file"),
            Self::NotUtf8 => f.write_str("not UTF-8 text"),
            Self::MissingHeader => f.write_str("no header"),
            Self::InvalidHeader => f.write_str("invalid header"),
            Self::UnsupportedVersion => f.write_str("unsupported schema version"),
        }
    }
}

/// An item file that was found and not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamagedItem {
    /// The folder the file is in.
    pub kind: ItemKind,
    /// The identifier in the file name.
    pub id: Uuid,
    /// Why it was not read.
    pub reason: ItemDamage,
}

/// A section identifier that appears in more than one place; the first
/// occurrence in manifest order keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportedDuplicate {
    /// The repeated section identifier.
    pub section: Uuid,
    /// The chapter holding the later occurrence.
    pub chapter: Uuid,
    /// The index of the section break inside that chapter.
    pub boundary: usize,
}

/// A section identifier replaced by a fresh one during a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionReassignment {
    /// The chapter whose break was changed.
    pub chapter: Uuid,
    /// The identifier it had.
    pub from: Uuid,
    /// The identifier it has now.
    pub to: Uuid,
    /// Whether `sections/<from>.md` existed and was copied to the new id.
    pub data_copied: bool,
}

/// Everything a load noticed and kept. An empty report is a clean book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// Unknown-key counts, one entry per file that has any.
    pub unknown_keys: Vec<UnknownKeys>,
    /// Item files that were found and not read.
    pub damaged_items: Vec<DamagedItem>,
    /// Item folders that are not real directories and were not listed.
    pub unreadable_folders: Vec<ItemKind>,
    /// Section identifiers repeated across or inside chapters.
    pub duplicate_sections: Vec<ReportedDuplicate>,
    /// Section files whose identifier no chapter uses.
    pub orphan_sections: Vec<Uuid>,
    /// Chapters that have a sync-conflict copy, so reassignment waits.
    pub chapters_with_sync_copy: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn copy_only<T: Copy>(_: &[T]) {}

    #[test]
    fn report_entries_hold_only_copy_data() {
        let report = LoadReport::default();
        let LoadReport {
            unknown_keys,
            damaged_items,
            unreadable_folders,
            duplicate_sections,
            orphan_sections,
            chapters_with_sync_copy,
        } = &report;
        copy_only(unknown_keys);
        copy_only(damaged_items);
        copy_only(unreadable_folders);
        copy_only(duplicate_sections);
        copy_only(orphan_sections);
        copy_only(chapters_with_sync_copy);
        copy_only::<SectionReassignment>(&[]);
        assert_eq!(report, LoadReport::default());
    }

    #[test]
    fn rendered_text_has_no_path_separator() {
        let id = Uuid::from_u128(7);
        let mut rendered = Vec::new();
        for kind in [
            ItemKind::Section,
            ItemKind::Note,
            ItemKind::Darling,
            ItemKind::Loose,
        ] {
            rendered.push(kind.to_string());
            rendered.push(format!("{:?}", TomlSource::Item(kind, id)));
            rendered.push(format!(
                "{:?}",
                UnknownKeys {
                    source: TomlSource::Item(kind, id),
                    count: 2
                }
            ));
        }
        for reason in [
            ItemDamage::NotRegular,
            ItemDamage::NotUtf8,
            ItemDamage::MissingHeader,
            ItemDamage::InvalidHeader,
            ItemDamage::UnsupportedVersion,
        ] {
            rendered.push(reason.to_string());
            rendered.push(format!(
                "{:?}",
                DamagedItem {
                    kind: ItemKind::Note,
                    id,
                    reason
                }
            ));
        }
        rendered.push(format!(
            "{:?}",
            ReportedDuplicate {
                section: id,
                chapter: id,
                boundary: 3
            }
        ));
        rendered.push(format!(
            "{:?}",
            SectionReassignment {
                chapter: id,
                from: id,
                to: id,
                data_copied: true
            }
        ));
        rendered.push(format!("{:?}", TomlSource::Manifest));
        for text in rendered {
            assert!(!text.contains('/') && !text.contains('\\'), "{text}");
            assert!(!text.is_empty());
        }
    }
}
