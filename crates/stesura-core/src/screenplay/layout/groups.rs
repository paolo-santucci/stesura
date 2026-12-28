//! What stays together on a page.

use std::ops::Range;

use super::{group_end, Broken, PAGE_LINES};
use crate::document::model::ScriptElement;

/// The fewest lines of a paragraph that stand alone on a page.
const FEWEST: usize = 2;

/// One line of a group.
#[derive(Clone, Copy, Debug)]
pub(super) struct GroupRow {
    pub(super) paragraph: usize,
    pub(super) line: usize,
    is_dialogue: bool,
}

/// The lines of the paragraphs `group`.
pub(super) fn rows(all: &[Broken<'_>], group: Range<usize>) -> Vec<GroupRow> {
    let mut rows = Vec::new();
    for paragraph in group {
        let is_dialogue = all[paragraph].element == ScriptElement::Dialogue;
        rows.extend((0..all[paragraph].lines.len()).map(|line| GroupRow {
            paragraph,
            line,
            is_dialogue,
        }));
    }
    rows
}

/// The lines that have to be on the page of the end of a group which ends before
/// `next`: those of a transition, which does not open a page.
pub(super) fn tail(all: &[Broken<'_>], next: usize) -> usize {
    match all.get(next) {
        Some(next) if next.element == ScriptElement::Transition => 1 + next.lines.len(),
        _ => 0,
    }
}

/// The fewest lines of the page that `group` needs to begin there, up to a page.
pub(super) fn opening(all: &[Broken<'_>], mut group: Range<usize>) -> usize {
    let mut needed = 0;
    // Goes on through what announces the text after it, such as a heading.
    loop {
        let rows = rows(all, group.clone());
        let announces = matches!(
            all[group.start].element,
            ScriptElement::SceneHeading(_) | ScriptElement::Shot
        );
        let next = all.get(group.end);
        let goes_on = next.is_some_and(|next| next.element != ScriptElement::PageBreak);
        if !(announces && goes_on) || needed > PAGE_LINES {
            let whole = rows.len() + tail(all, group.end);
            let is_speech = all[group.start].element == ScriptElement::Character;
            let part = (1..rows.len()).find(|cut| can_cut(&rows, *cut, is_speech));
            let part = part.map_or(whole, |cut| cut + usize::from(is_speech));
            return (needed + whole.min(part)).min(PAGE_LINES);
        }
        // Nothing that follows a heading joins it.
        needed += rows.len() + 1;
        group = group.end..group_end(all, group.end);
    }
}

/// Whether `rows` can go on over the page after the first `cut`.
fn can_cut(rows: &[GroupRow], cut: usize, is_speech: bool) -> bool {
    if cut < FEWEST || rows.len() - cut < FEWEST {
        return false;
    }
    !is_speech || rows[cut - FEWEST..cut].iter().all(|row| row.is_dialogue)
}

/// How many of `rows`, which are too many for the page, stay on it where `room` lines
/// are left. None when it is better to begin on the next page, which `is_fresh` rules
/// out: this one is empty.
pub(super) fn rows_kept(rows: &[GroupRow], room: usize, is_speech: bool, is_fresh: bool) -> usize {
    // The foot of a speech that goes on says so.
    let room = room.saturating_sub(usize::from(is_speech));
    let most = room.min(rows.len());
    let cut = (1..=most).rev().find(|cut| can_cut(rows, *cut, is_speech));
    cut.unwrap_or(if is_fresh { most.max(1) } else { 0 })
}
