//! The TOML headers of the note, Darling, section and loose card files: which keys each
//! kind holds, how they are read and how they are written back (MR-15,
//! docs/FILE-FORMAT.md).
//!
//! | Kind | Keys |
//! |---|---|
//! | section | `schema_version`, optional `dismissed`: the identifier is the file name |
//! | note | `schema_version`, `order`, `target` (inline table: `kind` and, but for a book, `id`), optional `role` |
//! | Darling | `schema_version`, `order`, optional `kind` and `cut`, optional `[origin]` (`chapter`, `title`, `section`, `before`, `after`) |
//! | loose card | `schema_version`, `order`, `kind`, and for a chapter optional `title` and `page` |
//!
//! An optional key is written only when it says something: an absent `role` is
//! the notes page and an absent `kind` is a passage.
//!
//! A header that cannot be read is reported as an [`ItemDamage`] and the file is
//! left alone. A key this build does not know never damages a header: it is
//! counted, so the load report can say how many there are (FR-28), and it is
//! kept when the header is written back. Counts only: a key name may be an
//! author's word (NFR-09).

use super::book_file::parse_canonical_uuid;
use super::item_file;
use super::load_report::ItemDamage;
use super::manifest::SCHEMA_VERSION;
use super::toml_doc::{parse_versioned, unknown_key_count};
use crate::document::model::{AnchorId, SectionId};
use crate::document::{
    CutDate, Darling, DarlingKind, DarlingOrigin, LooseCard, LooseKind, Note, NoteRole, NoteTarget,
    SectionNote,
};
use crate::page_kind::ChapterKind;
use crate::Error;
use toml_edit::{value, Date, Datetime, DocumentMut, InlineTable, Item, Table, TableLike};
use uuid::Uuid;

const SECTION_KEYS: [&str; 2] = ["schema_version", "dismissed"];
const NOTE_KEYS: [&str; 4] = ["schema_version", "order", "target", "role"];
const TARGET_KEYS: [&str; 2] = ["kind", "id"];
const DARLING_KEYS: [&str; 5] = ["schema_version", "order", "kind", "cut", "origin"];
const LOOSE_KEYS: [&str; 5] = ["schema_version", "order", "kind", "title", "page"];
const ORIGIN_KEYS: [&str; 5] = ["chapter", "title", "section", "before", "after"];

/// The `role` of a note shown under its chapter.
const OUTLINE_ROLE: &str = "outline";
/// The `kind` of a loose card that is a section.
const SECTION_KIND: &str = "section";
/// The `kind` of a Darling that holds the text of a deleted chapter, and of a loose
/// card that is a chapter.
const CHAPTER_KIND: &str = "chapter";

/// A header value and the number of keys it did not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parsed<T> {
    /// What the header says.
    pub(super) value: T,
    /// Keys of the header, nested tables included, that this build does not know.
    pub(super) unknown_keys: usize,
}

/// What a note header holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NoteHeader {
    /// Position in the list of notes.
    pub(super) order: i64,
    /// What the note is attached to.
    pub(super) target: NoteTarget,
    /// Which note of the target it is.
    pub(super) role: NoteRole,
}

/// What a Darling header holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DarlingHeader {
    /// Position in the list of Darlings.
    pub(super) order: i64,
    /// What was set aside.
    pub(super) kind: DarlingKind,
    /// The day it was cut, when the header says.
    pub(super) cut: Option<CutDate>,
    /// Where the passage came from, when the header says.
    pub(super) origin: Option<DarlingOrigin>,
}

/// What the header of a loose card holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LooseHeader {
    /// Position in the list of loose cards.
    pub(super) order: i64,
    /// What the card holds, with the title and the page of a chapter.
    pub(super) kind: LooseKind,
}

/// Parses `header` as TOML and checks its version first, so a header of another
/// version is [`ItemDamage::UnsupportedVersion`] whatever else it holds. Text
/// that is not TOML, a duplicated key and a missing, negative or non-integer
/// version are [`ItemDamage::InvalidHeader`].
fn read_document(header: &str) -> Result<DocumentMut, ItemDamage> {
    parse_versioned(header, SCHEMA_VERSION, Error::InvalidBook).map_err(|error| match error {
        Error::UnsupportedVersion => ItemDamage::UnsupportedVersion,
        _ => ItemDamage::InvalidHeader,
    })
}

/// The integer `order` of a note or Darling header.
fn read_order(document: &DocumentMut) -> Result<i64, ItemDamage> {
    document
        .get("order")
        .and_then(Item::as_integer)
        .ok_or(ItemDamage::InvalidHeader)
}

/// The identifier under `key`: `None` when the key is absent, an error when it
/// is not a string in the lowercase hyphenated form the file names use.
fn read_id(table: &dyn TableLike, key: &str) -> Result<Option<Uuid>, ItemDamage> {
    let Some(item) = table.get(key) else {
        return Ok(None);
    };
    let text = item.as_str().ok_or(ItemDamage::InvalidHeader)?;
    let id = parse_canonical_uuid(text).ok_or(ItemDamage::InvalidHeader)?;
    Ok(Some(id))
}

/// The string under `key`, empty when the key is absent.
fn read_words(table: &dyn TableLike, key: &str) -> Result<String, ItemDamage> {
    let Some(item) = table.get(key) else {
        return Ok(String::new());
    };
    let words = item.as_str().ok_or(ItemDamage::InvalidHeader)?;
    Ok(words.to_owned())
}

/// Whether the header says `key = "marked"`; an absent key says no.
///
/// Any other value is an error, not a no: this build would drop what it does not
/// understand when it writes the file back.
fn read_flag(document: &DocumentMut, key: &str, marked: &str) -> Result<bool, ItemDamage> {
    match document.get(key).map(Item::as_str) {
        None => Ok(false),
        Some(Some(text)) if text == marked => Ok(true),
        Some(_) => Err(ItemDamage::InvalidHeader),
    }
}

/// The day under `cut`: a TOML local date, without a time.
fn read_cut(document: &DocumentMut) -> Result<Option<CutDate>, ItemDamage> {
    let Some(item) = document.get("cut") else {
        return Ok(None);
    };
    let Some(Datetime {
        date: Some(Date { year, month, day }),
        time: None,
        offset: None,
    }) = item.as_datetime()
    else {
        return Err(ItemDamage::InvalidHeader);
    };
    CutDate::new(*year, *month, *day)
        .map(Some)
        .ok_or(ItemDamage::InvalidHeader)
}

/// Parses a section header: whether the author dismissed its sketch.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] or [`ItemDamage::InvalidHeader`] as for
/// every kind; an `id` key is also invalid, because the file name is the
/// identifier (FR-31), and so is a `dismissed` that is not a boolean.
pub(super) fn parse_section(header: &str) -> Result<Parsed<bool>, ItemDamage> {
    let document = read_document(header)?;
    if document.contains_key("id") {
        return Err(ItemDamage::InvalidHeader);
    }
    let dismissed = match document.get("dismissed") {
        None => false,
        Some(flag) => flag.as_bool().ok_or(ItemDamage::InvalidHeader)?,
    };
    Ok(Parsed {
        value: dismissed,
        unknown_keys: unknown_key_count(document.as_table(), &SECTION_KEYS),
    })
}

/// Parses a note header.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] for another version;
/// [`ItemDamage::InvalidHeader`] for a missing or non-integer `order`, a missing
/// `target`, an unknown `kind`, a target that lacks the `id` its kind needs or
/// has one it does not, an `id` that is not lowercase and hyphenated, and a
/// `role` other than `"outline"`.
pub(super) fn parse_note(header: &str) -> Result<Parsed<NoteHeader>, ItemDamage> {
    let document = read_document(header)?;
    let order = read_order(&document)?;
    let target = document
        .get("target")
        .and_then(Item::as_table_like)
        .ok_or(ItemDamage::InvalidHeader)?;
    let kind = target
        .get("kind")
        .and_then(Item::as_str)
        .ok_or(ItemDamage::InvalidHeader)?;
    let id = read_id(target, "id")?;
    let parsed_target = match (kind, id) {
        ("book", None) => NoteTarget::Book,
        ("chapter", Some(id)) => NoteTarget::Chapter(id),
        ("section", Some(id)) => NoteTarget::Section(SectionId::from_uuid(id)),
        ("anchor", Some(id)) => NoteTarget::Anchor(AnchorId::from_uuid(id)),
        _ => return Err(ItemDamage::InvalidHeader),
    };
    let unknown_keys = unknown_key_count(document.as_table(), &NOTE_KEYS)
        + unknown_key_count(target, &TARGET_KEYS);
    Ok(Parsed {
        value: NoteHeader {
            order,
            target: parsed_target,
            role: if read_flag(&document, "role", OUTLINE_ROLE)? {
                NoteRole::Outline
            } else {
                NoteRole::Page
            },
        },
        unknown_keys,
    })
}

/// Parses a Darling header.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] for another version;
/// [`ItemDamage::InvalidHeader`] for a missing or non-integer `order`, an
/// `origin` that is not a table or has no `chapter`, an identifier that is not
/// lowercase and hyphenated, a `title`, `before` or `after` that is not a string,
/// a `kind` other than `"chapter"` and a `cut` that is not a calendar day.
pub(super) fn parse_darling(header: &str) -> Result<Parsed<DarlingHeader>, ItemDamage> {
    let document = read_document(header)?;
    let order = read_order(&document)?;
    let mut unknown_keys = unknown_key_count(document.as_table(), &DARLING_KEYS);
    let mut origin = None;
    if let Some(item) = document.get("origin") {
        let table = item.as_table_like().ok_or(ItemDamage::InvalidHeader)?;
        let chapter = read_id(table, "chapter")?.ok_or(ItemDamage::InvalidHeader)?;
        origin = Some(DarlingOrigin {
            chapter,
            title: Some(read_words(table, "title")?).filter(|title| !title.is_empty()),
            section: read_id(table, "section")?.map(SectionId::from_uuid),
            before: read_words(table, "before")?,
            after: read_words(table, "after")?,
        });
        unknown_keys += unknown_key_count(table, &ORIGIN_KEYS);
    }
    Ok(Parsed {
        value: DarlingHeader {
            order,
            kind: if read_flag(&document, "kind", CHAPTER_KIND)? {
                DarlingKind::Chapter
            } else {
                DarlingKind::Passage
            },
            cut: read_cut(&document)?,
            origin,
        },
        unknown_keys,
    })
}

/// Parses the header of a loose card.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] for another version;
/// [`ItemDamage::InvalidHeader`] for a missing or non-integer `order`, a `kind`
/// other than `"section"` and `"chapter"`, a `title` that is not a string, a `page`
/// that is not a kind of page, and a section with a `title` or a `page`.
pub(super) fn parse_loose(header: &str) -> Result<Parsed<LooseHeader>, ItemDamage> {
    let document = read_document(header)?;
    let order = read_order(&document)?;
    let title = read_words(document.as_table(), "title")?;
    let page = document
        .get("page")
        .map(|item| {
            let key = item.as_str()?;
            ChapterKind::ALL.into_iter().find(|kind| kind.key() == key)
        })
        .map(|page| page.ok_or(ItemDamage::InvalidHeader))
        .transpose()?;
    let kind = match document.get("kind").and_then(Item::as_str) {
        Some(SECTION_KIND) if title.is_empty() && page.is_none() => LooseKind::Section,
        Some(CHAPTER_KIND) => LooseKind::Chapter {
            title: Some(title).filter(|title| !title.is_empty()),
            page: page.unwrap_or_default(),
        },
        _ => return Err(ItemDamage::InvalidHeader),
    };
    Ok(Parsed {
        value: LooseHeader { order, kind },
        unknown_keys: unknown_key_count(document.as_table(), &LOOSE_KEYS),
    })
}

/// The header document to edit when a file is written: the one in `previous`
/// (the whole text of the file as it was read) when it still parses, so unknown
/// keys and comments survive, else an empty one.
fn base_document(previous: Option<&str>) -> DocumentMut {
    previous
        .and_then(|text| item_file::split(text).ok())
        .and_then(|parts| parts.header.parse::<DocumentMut>().ok())
        .unwrap_or_default()
}

/// Renders the header of `section`, without its identifier, which is the file
/// name. `previous` is the text of the file being replaced, if any; its unknown
/// keys and comments are kept.
pub(super) fn render_section(section: &SectionNote, previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    if section.dismissed {
        document["dismissed"] = value(true);
    } else {
        document.remove("dismissed");
    }
    document.to_string()
}

/// Renders the header of `note`. `previous` is the text of the file being
/// replaced, if any; its unknown keys and comments are kept.
pub(super) fn render_note(note: &Note, previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document["order"] = value(note.order);
    match note.role {
        NoteRole::Outline => document["role"] = value(OUTLINE_ROLE),
        NoteRole::Page => {
            document.remove("role");
        }
    }
    let (kind, id) = match note.target {
        NoteTarget::Book => ("book", None),
        NoteTarget::Chapter(id) => ("chapter", Some(id)),
        NoteTarget::Section(id) => ("section", Some(id.uuid())),
        NoteTarget::Anchor(id) => ("anchor", Some(id.uuid())),
    };
    if let Some(existing) = document.get_mut("target").and_then(Item::as_table_like_mut) {
        existing.remove("kind");
        existing.remove("id");
        fill_target(existing, kind, id);
    } else {
        let mut fresh = InlineTable::new();
        fill_target(&mut fresh, kind, id);
        fresh.fmt();
        document.insert("target", value(fresh));
    }
    document.to_string()
}

fn fill_target(table: &mut dyn TableLike, kind: &str, id: Option<Uuid>) {
    table.insert("kind", value(kind));
    if let Some(id) = id {
        table.insert("id", value(id.hyphenated().to_string()));
    }
}

/// Renders the header of `darling`, like [`render_note`].
pub(super) fn render_darling(darling: &Darling, previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document["order"] = value(darling.order);
    match darling.kind {
        DarlingKind::Chapter => document["kind"] = value(CHAPTER_KIND),
        DarlingKind::Passage => {
            document.remove("kind");
        }
    }
    match darling.cut {
        Some(cut) => {
            document["cut"] = value(Datetime {
                date: Some(Date {
                    year: cut.year(),
                    month: cut.month(),
                    day: cut.day(),
                }),
                time: None,
                offset: None,
            });
        }
        None => {
            document.remove("cut");
        }
    }
    let Some(origin) = &darling.origin else {
        document.remove("origin");
        return document.to_string();
    };
    if let Some(existing) = document.get_mut("origin").and_then(Item::as_table_like_mut) {
        fill_origin(existing, origin);
    } else {
        let mut fresh = Table::new();
        fill_origin(&mut fresh, origin);
        document.insert("origin", Item::Table(fresh));
    }
    document.to_string()
}

/// Renders the header of `card`, like [`render_note`]. A missing title and the page
/// of a plain chapter are written as an absent key.
pub(super) fn render_loose(card: &LooseCard, previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document["order"] = value(card.order);
    let (kind, title, page) = match &card.kind {
        LooseKind::Section => (SECTION_KIND, None, ChapterKind::Chapter),
        LooseKind::Chapter { title, page } => (CHAPTER_KIND, title.as_deref(), *page),
    };
    document["kind"] = value(kind);
    let page = (page != ChapterKind::Chapter).then(|| page.key());
    for (key, words) in [("title", title), ("page", page)] {
        match words {
            Some(words) => document[key] = value(words),
            None => {
                document.remove(key);
            }
        }
    }
    document.to_string()
}

/// Sets the origin keys; an empty `before` or `after`, a missing title and a
/// missing section are written as an absent key.
fn fill_origin(table: &mut dyn TableLike, origin: &DarlingOrigin) {
    table.insert("chapter", value(origin.chapter.hyphenated().to_string()));
    match origin.section {
        Some(section) => table.insert("section", value(section.uuid().hyphenated().to_string())),
        None => table.remove("section"),
    };
    let title = origin.title.as_deref().unwrap_or_default();
    for (key, words) in [
        ("title", title),
        ("before", origin.before.as_str()),
        ("after", origin.after.as_str()),
    ] {
        if words.is_empty() {
            table.remove(key);
        } else {
            table.insert(key, value(words));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECTION: Uuid = Uuid::from_u128(0x5ec7);
    const CHAPTER: Uuid = Uuid::from_u128(0xc4a7);

    fn header(extra: &str) -> String {
        format!("schema_version = 2\n{extra}")
    }

    #[test]
    fn section_header_accepts_the_version_alone_and_counts_other_keys() {
        let read = |header: &str| parse_section(header).map(|read| (read.value, read.unknown_keys));
        assert_eq!(read("schema_version = 2\n"), Ok((false, 0)));
        assert_eq!(read(&header("tags = [\"a\"]\nmood = 1\n")), Ok((false, 2)));
        assert_eq!(read(&header("dismissed = true\n")), Ok((true, 0)));
        assert_eq!(
            read(&header("dismissed = \"yes\"\n")),
            Err(ItemDamage::InvalidHeader)
        );
    }

    #[test]
    fn a_section_header_keeps_unknown_keys_and_says_dismissed_only_when_it_is() {
        let mut section = SectionNote {
            id: SectionId::from_uuid(SECTION),
            card: crate::markdown::parse_item_body("x"),
            dismissed: true,
        };
        let previous = format!("+++\n{}+++\n\nx\n", header("mood = 1\n"));
        let closed = render_section(&section, Some(&previous));
        assert_eq!(closed, header("mood = 1\ndismissed = true\n"));
        section.dismissed = false;
        let open = render_section(&section, Some(&format!("+++\n{closed}+++\n\nx\n")));
        assert_eq!(open, header("mood = 1\n"));
    }

    #[test]
    fn a_loose_header_reads_back_as_it_was_written_and_refuses_the_rest() {
        let mut card = LooseCard {
            id: CHAPTER,
            kind: LooseKind::Section,
            order: 3,
            body: crate::markdown::parse_item_body("x"),
        };
        for kind in [
            LooseKind::Section,
            LooseKind::Chapter {
                title: None,
                page: ChapterKind::Chapter,
            },
            LooseKind::Chapter {
                title: Some("Il \"molo\"".to_owned()),
                page: ChapterKind::Part,
            },
        ] {
            card.kind = kind.clone();
            let read = parse_loose(&render_loose(&card, None)).unwrap();
            assert_eq!((read.value.order, read.value.kind), (3, kind));
            assert_eq!(read.unknown_keys, 0);
        }
        // Back to a section: what only a chapter has goes, the rest stays.
        let was = "order = 1\nkind = \"chapter\"\ntitle = \"a\"\npage = \"part\"\nmood = 1\n";
        let previous = format!("+++\n{}+++\n\nx\n", header(was));
        card.kind = LooseKind::Section;
        assert_eq!(
            render_loose(&card, Some(&previous)),
            header("order = 3\nkind = \"section\"\nmood = 1\n")
        );
        for damaged in [
            "kind = \"section\"\n",
            "order = 1\n",
            "order = 1\nkind = \"idea\"\n",
            "order = 1\nkind = \"section\"\ntitle = \"a\"\n",
            "order = 1\nkind = \"section\"\npage = \"part\"\n",
            "order = 1\nkind = \"chapter\"\npage = \"index\"\n",
            "order = 1\nkind = \"chapter\"\npage = 1\n",
        ] {
            assert_eq!(
                parse_loose(&header(damaged)).map(drop),
                Err(ItemDamage::InvalidHeader),
                "{damaged}"
            );
        }
    }

    #[test]
    fn section_header_never_repeats_the_identifier() {
        let source = header(&format!("id = \"{SECTION}\"\n"));
        assert_eq!(
            parse_section(&source).map(drop),
            Err(ItemDamage::InvalidHeader)
        );
    }

    #[test]
    fn version_failures_are_typed_for_every_kind() {
        // One result per kind of file, for the same header text.
        let outcomes = |text: &str| {
            [
                parse_section(text).map(drop),
                parse_note(text).map(drop),
                parse_darling(text).map(drop),
            ]
        };
        for outcome in outcomes("schema_version = 3\norder = 1\ntarget = { kind = \"book\" }\n") {
            assert_eq!(outcome, Err(ItemDamage::UnsupportedVersion));
        }
        for source in [
            "",
            "order = 1\n",
            "schema_version = -1\n",
            "schema_version = \"2\"\n",
            "schema_version = 2.0\n",
            "schema_version = 2\nschema_version = 2\n",
            "not toml [",
        ] {
            for outcome in outcomes(source) {
                assert_eq!(outcome, Err(ItemDamage::InvalidHeader), "{source:?}");
            }
        }
    }

    #[test]
    fn note_header_reads_every_target_kind() {
        let cases = [
            ("{ kind = \"book\" }", NoteTarget::Book),
            (
                &format!("{{ kind = \"chapter\", id = \"{CHAPTER}\" }}"),
                NoteTarget::Chapter(CHAPTER),
            ),
            (
                &format!("{{ kind = \"section\", id = \"{SECTION}\" }}"),
                NoteTarget::Section(SectionId::from_uuid(SECTION)),
            ),
            (
                &format!("{{ kind = \"anchor\", id = \"{SECTION}\" }}"),
                NoteTarget::Anchor(AnchorId::from_uuid(SECTION)),
            ),
        ];
        for (target, expected) in cases {
            let parsed = parse_note(&header(&format!("order = -3\ntarget = {target}\n"))).unwrap();
            assert_eq!(
                parsed.value,
                NoteHeader {
                    order: -3,
                    target: expected,
                    role: NoteRole::Page,
                }
            );
            assert_eq!(parsed.unknown_keys, 0);
        }
    }

    #[test]
    fn note_header_accepts_a_target_written_as_a_table() {
        let source = header(&format!(
            "order = 1\n[target]\nkind = \"chapter\"\nid = \"{CHAPTER}\"\n"
        ));
        assert_eq!(
            parse_note(&source).unwrap().value.target,
            NoteTarget::Chapter(CHAPTER)
        );
    }

    #[test]
    fn note_header_failures_are_invalid_header() {
        let upper = CHAPTER.to_string().to_uppercase();
        let bad_targets = [
            "{ kind = \"folder\" }".to_owned(),
            "{ kind = \"chapter\" }".to_owned(),
            "{ kind = \"book\", id = \"x\" }".to_owned(),
            format!("{{ kind = \"book\", id = \"{CHAPTER}\" }}"),
            format!("{{ kind = \"chapter\", id = \"{upper}\" }}"),
            "{ kind = \"chapter\", id = \"not-a-uuid\" }".to_owned(),
            "{ id = \"x\" }".to_owned(),
            "\"book\"".to_owned(),
            "3".to_owned(),
        ];
        for target in bad_targets {
            let source = header(&format!("order = 1\ntarget = {target}\n"));
            assert_eq!(
                parse_note(&source),
                Err(ItemDamage::InvalidHeader),
                "{target}"
            );
        }
        for source in [
            header("order = \"1\"\ntarget = { kind = \"book\" }\n"),
            header("order = 1.5\ntarget = { kind = \"book\" }\n"),
            header("target = { kind = \"book\" }\n"),
            header("order = 1\n"),
        ] {
            assert_eq!(
                parse_note(&source),
                Err(ItemDamage::InvalidHeader),
                "{source:?}"
            );
        }
    }

    #[test]
    fn note_header_counts_unknown_keys_at_both_levels() {
        let source =
            header("order = 1\nextra = true\ntarget = { kind = \"book\", note = \"x\" }\n");
        assert_eq!(parse_note(&source).unwrap().unknown_keys, 2);
    }

    #[test]
    fn darling_header_reads_the_optional_origin() {
        let bare = parse_darling(&header("order = 4\n")).unwrap();
        assert_eq!(
            bare.value,
            DarlingHeader {
                order: 4,
                kind: DarlingKind::Passage,
                cut: None,
                origin: None
            }
        );
        let source = header(&format!(
            "order = 4\n[origin]\nchapter = \"{CHAPTER}\"\nsection = \"{SECTION}\"\nbefore = \"a \\\"b\\\"\"\nafter = \"è\"\n"
        ));
        let full = parse_darling(&source).unwrap();
        assert_eq!(
            full.value.origin,
            Some(DarlingOrigin {
                title: None,
                chapter: CHAPTER,
                section: Some(SectionId::from_uuid(SECTION)),
                before: "a \"b\"".to_owned(),
                after: "è".to_owned(),
            })
        );
        let minimal = parse_darling(&header(&format!(
            "order = 0\n[origin]\nchapter = \"{CHAPTER}\"\n"
        )))
        .unwrap();
        let origin = minimal.value.origin.unwrap();
        assert_eq!(
            (
                origin.section,
                origin.before.as_str(),
                origin.after.as_str()
            ),
            (None, "", "")
        );
    }

    #[test]
    fn darling_header_failures_are_invalid_header() {
        for extra in [
            "order = 1\norigin = 3\n".to_owned(),
            "order = 1\n[origin]\nsection = \"x\"\n".to_owned(),
            format!(
                "order = 1\n[origin]\nchapter = \"{}\"\n",
                CHAPTER.to_string().to_uppercase()
            ),
            format!("order = 1\n[origin]\nchapter = \"{CHAPTER}\"\nbefore = 5\n"),
            format!("order = 1\n[origin]\nchapter = \"{CHAPTER}\"\nsection = \"nope\"\n"),
            "[origin]\nchapter = \"x\"\n".to_owned(),
        ] {
            assert_eq!(
                parse_darling(&header(&extra)),
                Err(ItemDamage::InvalidHeader),
                "{extra:?}"
            );
        }
    }

    fn note(order: i64, target: NoteTarget) -> Note {
        use crate::document::model::NoteId;
        Note {
            role: NoteRole::Page,
            id: NoteId::from_uuid(Uuid::from_u128(1)),
            target,
            order,
            body: crate::markdown::parse_item_body(""),
        }
    }

    #[test]
    fn rendered_note_headers_read_back() {
        for (target, role) in [
            (NoteTarget::Book, NoteRole::Page),
            (NoteTarget::Chapter(CHAPTER), NoteRole::Outline),
            (
                NoteTarget::Section(SectionId::from_uuid(SECTION)),
                NoteRole::Page,
            ),
            (
                NoteTarget::Anchor(AnchorId::from_uuid(SECTION)),
                NoteRole::Page,
            ),
        ] {
            let text = render_note(
                &Note {
                    role,
                    ..note(7, target)
                },
                None,
            );
            assert_eq!(text.contains("role"), role == NoteRole::Outline, "{text}");
            let parsed = parse_note(&text).unwrap();
            let expected = NoteHeader {
                order: 7,
                target,
                role,
            };
            assert_eq!(parsed.value, expected);
            assert_eq!(parsed.unknown_keys, 0);
        }
    }

    #[test]
    fn an_optional_key_with_an_unknown_value_damages_the_header() {
        let note = |extra: &str| {
            parse_note(&header(&format!(
                "order = 1\n{extra}target = {{ kind = \"book\" }}\n"
            )))
        };
        assert!(note("role = \"outline\"\n").is_ok());
        for extra in ["role = \"page\"\n", "role = 1\n"] {
            assert_eq!(note(extra), Err(ItemDamage::InvalidHeader), "{extra}");
        }
        for extra in [
            "kind = \"passage\"\n",
            "cut = \"2026-12-22\"\n",
            "cut = 2026-12-22T10:00:00\n",
        ] {
            assert_eq!(
                parse_darling(&header(&format!("order = 1\n{extra}"))),
                Err(ItemDamage::InvalidHeader),
                "{extra}"
            );
        }
    }

    #[test]
    fn rewriting_a_header_keeps_the_keys_it_does_not_know() {
        let previous = "+++\nschema_version = 2\n# mine\nmood = \"calm\"\norder = 1\ntarget = { kind = \"book\" }\n+++\n\nbody\n";
        let text = render_note(&note(9, NoteTarget::Chapter(CHAPTER)), Some(previous));
        assert!(text.contains("# mine"), "{text}");
        assert!(text.contains("mood = \"calm\""), "{text}");
        let parsed = parse_note(&text).unwrap();
        assert_eq!(parsed.unknown_keys, 1);
        assert_eq!(
            parsed.value,
            NoteHeader {
                order: 9,
                target: NoteTarget::Chapter(CHAPTER),
                role: NoteRole::Page,
            }
        );
    }

    #[test]
    fn rendered_darling_headers_read_back_with_escaped_words() {
        use crate::document::model::DarlingId;
        let origin = DarlingOrigin {
            title: Some("Il \"traghetto\"".to_owned()),
            chapter: CHAPTER,
            section: Some(SectionId::from_uuid(SECTION)),
            before: "line \"one\"\nline two \\".to_owned(),
            after: String::new(),
        };
        let day = CutDate::new(2026, 12, 22);
        for (origin, kind, cut) in [
            (None, DarlingKind::Passage, None),
            (Some(origin), DarlingKind::Chapter, day),
        ] {
            let darling = Darling {
                kind,
                cut,
                id: DarlingId::from_uuid(Uuid::from_u128(2)),
                origin: origin.clone(),
                order: 2,
                body: crate::markdown::parse_item_body(""),
            };
            let text = render_darling(&darling, None);
            let expected = DarlingHeader {
                order: 2,
                kind,
                cut,
                origin,
            };
            assert_eq!(parse_darling(&text).unwrap().value, expected);
            assert_eq!(parse_darling(&text).unwrap().unknown_keys, 0);
            // Going back to the defaults drops the keys instead of keeping them.
            let file = item_file::join(&text, "body\n");
            let plain = Darling {
                kind: DarlingKind::Passage,
                cut: None,
                ..darling
            };
            let text = render_darling(&plain, Some(&file));
            assert!(!text.contains("kind") && !text.contains("cut"), "{text}");
        }
    }
}
