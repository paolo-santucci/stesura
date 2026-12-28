//! A screenplay as a Fountain file for others (SCR-06).

use super::parse::is_title_entry;
use super::write::{write, Identities};
use crate::document::model::{Block, Body, LineEnding, Paragraph, SectionMark};
use crate::document::script::{content_of, leaves, Leaf};

/// The Fountain text of `body` without what only its author reads: notes,
/// placeholders and what is commented out. The headings of parts and the synopses stay:
/// they say how the screenplay is made.
#[must_use]
pub fn published(body: &Body) -> String {
    let blocks: Vec<Block> = body.blocks().iter().filter_map(for_others).collect();
    let public = Body::new(SectionMark::Unmarked, blocks, LineEnding::Newline)
        .and_then(Body::of_script)
        // What is left of a screenplay is one.
        .unwrap_or_else(|_| body.clone());
    write(&public, Identities::Apart)
}

/// The block without private words; `None` when it had nothing else.
fn for_others(block: &Block) -> Option<Block> {
    let paragraph = match block {
        Block::Paragraph(paragraph) => paragraph,
        Block::Unknown(unknown) => {
            let raw = unknown.raw();
            let is_public = raw.starts_with(['#', '=']) || is_title_entry(raw);
            return is_public.then(|| block.clone());
        }
        _ => return Some(block.clone()),
    };
    let all = leaves(paragraph.content()).ok()?;
    let had = all.len();
    let public: Vec<_> = all
        .into_iter()
        .filter(|(_, leaf)| matches!(leaf, Leaf::Char(_)))
        .collect();
    if public.is_empty() && had > 0 {
        return None;
    }
    let content = content_of(public).ok()?;
    let paragraph = Paragraph::new(paragraph.style(), content).ok()?;
    Some(Block::Paragraph(paragraph))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain::parse;

    #[test]
    fn what_only_the_author_reads_is_left_out() {
        let source = "Title: A\nCopyright: 2026\n\n# One\n\n= It begins.\n\nINT. A - DAY\n\n\
                      He [[why?]]waits.\n\n[[ask Marta]]\n\n/* cut */\n\nELIO\nGo.\n";
        assert_eq!(
            published(&parse(source)),
            "Title: A\nCopyright: 2026\n\n# One\n\n= It begins.\n\nINT. A - DAY\n\n\
             He waits.\n\nELIO\nGo.\n"
        );
    }

    #[test]
    fn a_screenplay_with_nothing_private_is_as_it_was() {
        let source = "INT. A - DAY\n\nELIO\nGo.\n\n===\n\nCUT TO:\n";
        assert_eq!(published(&parse(source)), source);
        assert_eq!(published(&parse("")), "\n");
    }
}
