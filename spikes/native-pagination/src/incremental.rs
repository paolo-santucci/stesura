//! Reference stable-suffix pagination. A previous plan is only reusable when
//! the page body is unchanged. This implementation scans metadata and clones
//! reused placements; it is not an interval tree or a production virtualizer.

use crate::line_pages::{Line, Placement};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub prefix: usize,
    pub recomputed: usize,
    pub suffix: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    body: i32,
    pub placements: Vec<Placement>,
    pub stats: Stats,
}

impl Plan {
    pub fn full(lines: &[Line], text_len: usize, body: i32) -> Result<Self, &'static str> {
        let placements = crate::line_pages::pack(lines, text_len, body)?;
        Ok(Self {
            body,
            stats: Stats { recomputed: placements.len(), ..Stats::default() },
            placements,
        })
    }

    pub fn reflow(&self, lines: &[Line], text_len: usize, body: i32) -> Result<Self, &'static str> {
        if self.body != body {
            return Self::full(lines, text_len, body);
        }
        validate(lines, text_len, body)?;
        let old = &self.placements;
        let prefix = old.iter().zip(lines)
            .take_while(|(a, b)| a.source == b.source && a.height == b.height)
            .count();

        let suffix = old[prefix..].iter().rev().zip(lines[prefix..].iter().rev())
            .take_while(|(a, b)| a.source.len() == b.source.len() && a.height == b.height)
            .count();
        let new_suffix = lines.len() - suffix;
        let old_suffix = old.len() - suffix;
        let mut placements = old[..prefix].to_vec();
        let mut stats = Stats { prefix, ..Stats::default() };
        let (mut page, mut y) = placements.last()
            .map_or((0, 0), |p| (p.page, p.y + p.height));

        for (i, line) in lines.iter().enumerate().skip(prefix) {
            if y > body - line.height {
                page += 1;
                y = 0;
            }

            // After alignment with an unchanged suffix, the remaining geometry
            // is invariant except for a constant page shift. Source ranges
            // come from the new document, not stale offsets.
            if i >= new_suffix {
                let j = old_suffix + i - new_suffix;
                if old[j].y == y {
                    let old_base = old[j].page;
                    for (prev, next) in old[j..].iter().zip(&lines[i..]) {
                        placements.push(Placement {
                            source: next.source.clone(),
                            page: page + prev.page - old_base,
                            y: prev.y,
                            height: next.height,
                        });
                    }
                    stats.suffix = lines.len() - i;
                    break;
                }
            }

            placements.push(Placement {
                source: line.source.clone(),
                page,
                y,
                height: line.height,
            });
            stats.recomputed += 1;
            y += line.height;
        }
        Ok(Self { body, placements, stats })
    }
}

fn validate(lines: &[Line], text_len: usize, body: i32) -> Result<(), &'static str> {
    if body <= 0 { return Err("invalid page body"); }
    let mut cursor = 0;
    for line in lines {
        if line.source.start != cursor || line.source.end < cursor || line.source.end > text_len {
            return Err("non-contiguous source ranges");
        }
        if line.height <= 0 || line.height > body {
            return Err("line does not fit on page");
        }
        cursor = line.source.end;
    }
    if cursor != text_len { return Err("uncovered source"); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line_pages::pack;

    fn lines(heights: &[i32]) -> Vec<Line> {
        heights.iter().enumerate().map(|(i, &height)| Line { source: 2*i..2*i+2, height }).collect()
    }

    #[test]
    fn unchanged_plan_reuses_everything() {
        let input = lines(&[20, 20, 20, 20]);
        let old = Plan::full(&input, 8, 40).unwrap();
        let new = old.reflow(&input, 8, 40).unwrap();
        assert_eq!(new.placements, old.placements);
        assert_eq!(new.stats, Stats { prefix: 4, recomputed: 0, suffix: 0 });
    }

    #[test]
    fn insertion_of_one_page_rebases_the_suffix() {
        let old_lines = lines(&[20,20,20,20,20,20,20,20]);
        let old = Plan::full(&old_lines, 16, 40).unwrap();
        // Insert two 20px lines before the old suffix and shift byte ranges.
        let mut new_lines = old_lines[..2].to_vec();
        new_lines.push(Line { source: 4..7, height: 20 });
        new_lines.push(Line { source: 7..10, height: 20 });
        new_lines.extend(old_lines[2..].iter().map(|line| Line {
            source: (line.source.start+6)..(line.source.end+6), height: line.height,
        }));
        let new = old.reflow(&new_lines, 22, 40).unwrap();
        assert_eq!(new.placements, pack(&new_lines, 22, 40).unwrap());
        assert_eq!(new.stats, Stats { prefix: 2, recomputed: 2, suffix: 6 });
        assert_eq!(new.placements[4].page, 2);
    }

    #[test]
    fn changes_at_first_middle_last_and_deletion_match_full_layout() {
        let original = lines(&[7,19,15,20,12,8,13,16,19,10]);
        let old = Plan::full(&original, 20, 40).unwrap();
        for index in 0..original.len() {
            for height in 1..=40 {
                let mut changed = original.clone();
                changed[index].height = height;
                let new = old.reflow(&changed, 20, 40).unwrap();
                assert_eq!(new.placements, pack(&changed, 20, 40).unwrap());
                assert_eq!(new.stats.prefix + new.stats.recomputed + new.stats.suffix, changed.len());
            }
            let mut removed = original.clone();
            removed.remove(index);
            for (i, line) in removed.iter_mut().enumerate() { line.source = 2*i..2*i+2; }
            assert_eq!(old.reflow(&removed, 18, 40).unwrap().placements, pack(&removed, 18, 40).unwrap());
        }
    }

    #[test]
    fn changed_body_rejects_reuse() {
        let input = lines(&[20,20,20]);
        let old = Plan::full(&input, 6, 40).unwrap();
        let new = old.reflow(&input, 6, 20).unwrap();
        assert_eq!(new.stats.recomputed, 3);
        assert_eq!(new.placements, pack(&input, 6, 20).unwrap());
    }
}
