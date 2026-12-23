//! The text frame of the note, Darling and section files: a TOML header between
//! `+++` fences, then a Markdown body (ADR-15, docs/FILE-FORMAT.md).
//!
//! ```text
//! "+++" LF  header  "+++" LF  [ LF  body ]
//! ```
//!
//! The module only cuts and joins text. It does not parse the header and does
//! not know the document model, so a header it hands back is as untrusted as
//! the file it came from. Fences are LF only: a CRLF file has no opening fence
//! and is reported damaged, and the caller leaves its bytes untouched (OQ-28).

use crate::storage::load_report::ItemDamage;

/// The fence line, without its line feed.
const FENCE: &str = "+++";

/// The two halves of an item file, borrowed from the text that was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ItemParts<'a> {
    /// The text between the fences, each line ending in LF. Empty for a file
    /// whose fences are adjacent.
    pub(super) header: &'a str,
    /// Everything after the closing fence and the one separating blank line.
    /// Empty when the file ends right after the fence or after that blank line.
    pub(super) body: &'a str,
}

/// Cuts `source` into header and body.
///
/// The first line that is exactly `+++` and ends in LF closes the header; a
/// later `+++` line is body text. One LF directly after the closing fence is
/// the canonical blank line and is not part of the body; text that follows the
/// fence without it is accepted as the body unchanged.
///
/// # Errors
///
/// [`ItemDamage::MissingHeader`] when `source` does not start with `+++` LF
/// (an empty file, a CRLF file, a file without a header);
/// [`ItemDamage::InvalidHeader`] when the opening fence has no closing fence.
pub(super) fn split(source: &str) -> Result<ItemParts<'_>, ItemDamage> {
    let opening = format!("{FENCE}\n");
    let Some(after_opening) = source.strip_prefix(opening.as_str()) else {
        return Err(ItemDamage::MissingHeader);
    };

    // Walk the lines after the opening fence, tracking where each one starts,
    // looking for the first complete fence line. A last line without LF is not
    // one, so a file cut off mid-fence stays damaged.
    let mut line_start = 0;
    for line in after_opening.split_inclusive('\n') {
        if line == opening {
            let header = &after_opening[..line_start];
            let rest = &after_opening[line_start + line.len()..];
            let body = rest.strip_prefix('\n').unwrap_or(rest);
            return Ok(ItemParts { header, body });
        }
        line_start += line.len();
    }
    Err(ItemDamage::InvalidHeader)
}

/// Writes the canonical form: fences, then exactly one blank line, then
/// `body`. A header that does not end in LF gets one, so the closing fence is
/// always on its own line. An empty body leaves the file ending after the blank
/// line.
pub(super) fn join(header: &str, body: &str) -> String {
    let mut text = String::with_capacity(header.len() + body.len() + 16);
    text.push_str(FENCE);
    text.push('\n');
    text.push_str(header);
    if !header.is_empty() && !header.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(FENCE);
    text.push_str("\n\n");
    text.push_str(body);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::load_report::ItemDamage;

    #[test]
    fn split_table() {
        let cases: [(&str, &str, &str); 6] = [
            (
                "+++\nschema_version = 2\n+++\n\nBody text\n",
                "schema_version = 2\n",
                "Body text\n",
            ),
            (
                "+++\nschema_version = 2\n+++\n\n",
                "schema_version = 2\n",
                "",
            ),
            ("+++\nschema_version = 2\n+++\n", "schema_version = 2\n", ""),
            ("+++\n+++\n\nbody", "", "body"),
            (
                "+++\nk = 1\n+++\n\nfirst\n+++\nlast\n",
                "k = 1\n",
                "first\n+++\nlast\n",
            ),
            (
                "+++\nk = 1\n+++\n\n\nindented by a blank line",
                "k = 1\n",
                "\nindented by a blank line",
            ),
        ];
        for (source, header, body) in cases {
            let parts = split(source).unwrap_or_else(|damage| panic!("{source:?}: {damage}"));
            assert_eq!(parts.header, header, "{source:?}");
            assert_eq!(parts.body, body, "{source:?}");
        }
    }

    #[test]
    fn join_writes_exactly_one_blank_line_before_the_body() {
        assert_eq!(join("k = 1\n", "text\n"), "+++\nk = 1\n+++\n\ntext\n");
        assert_eq!(join("k = 1\n", ""), "+++\nk = 1\n+++\n\n");
        assert_eq!(join("k = 1", "x"), "+++\nk = 1\n+++\n\nx");
        assert_eq!(join("", "x"), "+++\n+++\n\nx");
    }

    #[test]
    fn canonical_text_round_trips() {
        for (header, body) in [
            ("k = 1\n", "text\n"),
            ("k = 1\n", ""),
            ("", "\nleading blank\n+++\n"),
        ] {
            let written = join(header, body);
            let parts = split(&written).expect("canonical text splits");
            assert_eq!((parts.header, parts.body), (header, body));
            assert_eq!(join(parts.header, parts.body), written);
        }
    }

    #[test]
    fn missing_opening_fence_is_missing_header() {
        for source in [
            "",
            "+++\r\nk = 1\r\n+++\r\n",
            "k = 1\n+++\n",
            "+++",
            " +++\nk = 1\n+++\n",
            "++++\nk = 1\n+++\n",
        ] {
            assert_eq!(
                split(source).err(),
                Some(ItemDamage::MissingHeader),
                "{source:?}"
            );
        }
    }

    #[test]
    fn missing_closing_fence_is_invalid_header() {
        for source in [
            "+++\n",
            "+++\nk = 1\n",
            "+++\nk = 1\n+++",
            "+++\nk = 1\n+++\r\n\nbody",
            "+++\nk = 1\n ++++\n",
        ] {
            assert_eq!(
                split(source).err(),
                Some(ItemDamage::InvalidHeader),
                "{source:?}"
            );
        }
    }
}
