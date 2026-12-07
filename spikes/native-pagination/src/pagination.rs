//! First feasibility experiment: page breaks between paragraphs.
//! Offsets are Unicode scalar positions, not UTF-8 bytes.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Paragraph {
    pub start: i32,
    pub end: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageBreak {
    pub start: i32,
    pub end: i32,
    pub padding: i32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub breaks: Vec<PageBreak>,
    pub pages: usize,
    pub oversized: usize,
}

pub fn paginate(paragraphs: &[Paragraph], body: i32, gap: i32) -> Plan {
    assert!(body > 0 && gap >= 0);
    let mut plan = Plan {
        pages: 1,
        ..Plan::default()
    };
    let mut used: i32 = 0;
    for paragraph in paragraphs {
        let height = paragraph.height.max(1);
        if height > body {
            plan.oversized += 1;
        }
        if used > 0 && used.saturating_add(height) > body && paragraph.start < paragraph.end {
            plan.breaks.push(PageBreak {
                start: paragraph.start,
                end: paragraph.end,
                padding: (body - used).max(0).saturating_add(gap),
            });
            plan.pages += 1;
            used = 0;
        }
        used = used.saturating_add(height);
    }
    plan
}

pub fn paragraphs(text: &str) -> impl Iterator<Item = (i32, i32, &str)> {
    let mut offset = 0;
    text.split_inclusive('\n')
        .chain((text.is_empty() || text.ends_with('\n')).then_some(""))
        .map(move |part| {
            let start = offset;
            offset += i32::try_from(part.chars().count()).expect("document exceeds GTK offsets");
            (start, offset, part.strip_suffix('\n').unwrap_or(part))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights(values: &[i32]) -> Vec<Paragraph> {
        values
            .iter()
            .enumerate()
            .map(|(i, &height)| Paragraph {
                start: i as i32 * 2,
                end: i as i32 * 2 + 2,
                height,
            })
            .collect()
    }

    #[test]
    fn exact_fit() {
        let plan = paginate(&heights(&[40, 60]), 100, 20);
        assert_eq!(plan.pages, 1);
        assert!(plan.breaks.is_empty());
    }

    #[test]
    fn break_padding() {
        let plan = paginate(&heights(&[40, 40, 40, 60, 5]), 100, 20);
        assert_eq!(plan.pages, 3);
        assert_eq!(
            plan.breaks,
            vec![
                PageBreak {
                    start: 4,
                    end: 6,
                    padding: 40,
                },
                PageBreak {
                    start: 8,
                    end: 10,
                    padding: 20,
                },
            ]
        );
    }

    #[test]
    fn edits_move_breaks_in_both_directions() {
        let original = paginate(&heights(&[40, 40, 20, 40]), 100, 20);
        let edited = paginate(&heights(&[40, 45, 20, 40]), 100, 20);
        assert_eq!(original.breaks[0].start, 6);
        assert_eq!(edited.breaks[0].start, 4);
        assert_eq!(paginate(&heights(&[40, 40, 20, 40]), 100, 20), original);
    }

    #[test]
    fn oversized_paragraph_is_reported() {
        let plan = paginate(&heights(&[150, 20]), 100, 20);
        assert_eq!(plan.oversized, 1);
        assert_eq!(plan.breaks[0].padding, 20);
    }

    #[test]
    fn unicode_offsets() {
        assert_eq!(
            paragraphs("È 🌱\nà\n").collect::<Vec<_>>(),
            vec![(0, 4, "È 🌱"), (4, 6, "à"), (6, 6, "")]
        );
    }

    #[test]
    fn empty_buffer_has_one_page() {
        assert_eq!(paragraphs("").collect::<Vec<_>>(), vec![(0, 0, "")]);
        assert_eq!(paginate(&[], 100, 20).pages, 1);
    }
}
