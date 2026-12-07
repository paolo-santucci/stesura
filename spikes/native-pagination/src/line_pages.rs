//! Page placement of already-shaped visual lines. No widget or text mutations.
//! UTF-8 byte ranges refer to the unchanged manuscript, including delimiters.

use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub source: Range<usize>,
    pub height: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub source: Range<usize>,
    pub page: usize,
    pub y: i32,
    pub height: i32,
}

/// Errors on invalid input instead of silently clipping or dropping text.
pub fn pack(lines: &[Line], text_len: usize, body: i32) -> Result<Vec<Placement>, &'static str> {
    if body <= 0 {
        return Err("invalid page body");
    }
    let mut out = Vec::with_capacity(lines.len());
    let (mut cursor, mut page, mut y) = (0, 0, 0);
    for line in lines {
        if line.source.start != cursor || line.source.end < cursor || line.source.end > text_len {
            return Err("non-contiguous source ranges");
        }
        if line.height <= 0 || line.height > body {
            return Err("line does not fit on page");
        }
        if y > body - line.height {
            page += 1;
            y = 0;
        }
        out.push(Placement {
            source: line.source.clone(),
            page,
            y,
            height: line.height,
        });
        y += line.height;
        cursor = line.source.end;
    }
    if cursor != text_len {
        return Err("uncovered source");
    }
    Ok(out)
}

/// A zero-based page index, with page zero shown alone on the right.
/// The coordinates are a projection, never part of the manuscript.
pub fn facing_position(page: usize) -> (usize, usize) {
    (page.div_ceil(2), usize::from(page.is_multiple_of(2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_one_long_paragraph_without_inserting_characters() {
        let text = "È uno 🌱 due tre";
        let cuts = [0, "È uno ".len(), "È uno 🌱 due ".len(), text.len()];
        let lines: Vec<_> = cuts
            .windows(2)
            .map(|w| Line {
                source: w[0]..w[1],
                height: 20,
            })
            .collect();
        let pages = pack(&lines, text.len(), 40).unwrap();
        assert_eq!(pages.iter().map(|p| p.page).collect::<Vec<_>>(), [0, 0, 1]);
        assert_eq!(pages[2].y, 0);
        let reconstructed: String = pages.iter().map(|p| &text[p.source.clone()]).collect();
        assert_eq!(reconstructed, text);
    }

    #[test]
    fn empty_final_line_retains_a_place_for_caret() {
        let lines = [
            Line { source: 0..2, height: 20 },
            Line { source: 2..2, height: 20 },
        ];
        let result = pack(&lines, 2, 20).unwrap();
        assert_eq!(result[1].page, 1);
        assert_eq!(result[1].source, 2..2);
    }

    #[test]
    fn refuses_oversized_lines_and_source_gaps() {
        assert!(pack(&[Line { source: 0..2, height: 41 }], 2, 40).is_err());
        assert!(pack(&[Line { source: 1..2, height: 20 }], 2, 40).is_err());
        assert!(pack(&[], 2, 40).is_err());
    }

    #[test]
    fn facing_pages_follow_book_order() {
        assert_eq!(facing_position(0), (0, 1));
        assert_eq!(facing_position(1), (1, 0));
        assert_eq!(facing_position(2), (1, 1));
        assert_eq!(facing_position(3), (2, 0));
    }
}
