//! Commands of the session for a screenplay: what its keys do and which element a
//! line is (SCR-02 to SCR-04).
//!
//! What a key means is in [`typing`](crate::screenplay::typing). Here each answer
//! becomes one closed history entry, so one Undo gives back the line as it was typed.
//! Every command answers [`EditOutcome::Unchanged`] in a book of prose, and where the
//! key has only its usual meaning.

use std::ops::Range;

use super::*;
use crate::document::model::{Block, Body, ParagraphStyle, ScriptElement, SectionMark, TitleField};
use crate::fountain::{self, is_parenthetical};
use crate::manuscript::SectionPlace;
use crate::page_kind::ChapterKind;
use crate::screenplay::suggest::{suggestion, ScriptLine, Suggestion};
use crate::screenplay::typing::{
    inferred, settled_capitals, Backspace, Enter, Inferred, Tab, Typed,
};

/// A paragraph of a screenplay and its characters in the chapter.
#[derive(Clone, Debug)]
struct Line {
    element: ScriptElement,
    text: String,
    range: Range<usize>,
}

impl Line {
    fn typed(&self, caret: Position) -> Typed<'_> {
        Typed {
            element: self.element,
            text: &self.text,
            caret: caret.offset - self.range.start,
        }
    }
}

/// A line that the session took for a name, to believe the author who takes it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TakenName {
    start: Position,
    text: String,
}

/// A chapter while a command changes it.
struct Draft {
    page: ChapterDocument,
    caret: usize,
}

impl Draft {
    /// Puts `text` in the place of `range` and moves the caret with what follows.
    fn replace(&mut self, range: Range<usize>, text: &str) -> Result<()> {
        self.page.replace(range.clone(), text)?;
        if self.caret >= range.end {
            self.caret = self.caret - range.len() + text.chars().count();
        }
        Ok(())
    }

    /// Makes the paragraphs that `range` touches `element`.
    fn restyle(&mut self, range: Range<usize>, element: ScriptElement) -> Result<()> {
        let style = ParagraphStyle::Script(element);
        if let Some((page, _)) = self.page.with_paragraph_style(range, style)? {
            self.page = page;
        }
        Ok(())
    }

    /// Makes `line` a paragraph of `element`, with the parentheses of a remark or
    /// without them.
    fn become_element(&mut self, line: &Line, element: ScriptElement) -> Result<()> {
        let is_remark = element == ScriptElement::Parenthetical;
        let had = is_parenthetical(&line.text);
        self.restyle(line.range.start..line.range.start, element)?;
        let Range { start, end } = line.range;
        if is_remark && !had {
            let caret = self.caret;
            self.replace(end..end, ")")?;
            self.replace(start..start, "(")?;
            self.caret = caret + 1;
        } else if !is_remark && line.element == ScriptElement::Parenthetical && had {
            let caret = self.caret.clamp(start + 1, end - 1);
            self.replace(end - 1..end, "")?;
            self.replace(start..start + 1, "")?;
            self.caret = caret - 1;
        }
        Ok(())
    }

    /// Writes the characters `range`, which are `text`, in capitals. Each keeps its
    /// marks.
    fn capitalise(&mut self, start: usize, text: &str) -> Result<()> {
        // From the last to the first: a capital can be two characters.
        for (at, c) in text.char_indices().rev() {
            let capital = c.to_uppercase().to_string();
            if !capital.chars().eq([c]) {
                let place = start + text[..at].chars().count();
                self.replace(place..place + 1, &capital)?;
            }
        }
        Ok(())
    }
}

impl EditingSession {
    /// The element of the line that holds `at`; `None` in a book of prose, and on what
    /// a Fountain file keeps but Stesura does not show.
    #[must_use]
    pub fn script_element(&self, at: Position) -> Option<ScriptElement> {
        self.script_line(at).map(|line| line.element)
    }

    /// Makes the lines that `range` of the chapter of `caret` touches `element`. The
    /// title page stays as it is. Memory only.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have, and
    /// [`Error::ProtectedContent`] for lines that hold what Stesura does not
    /// understand.
    pub fn set_script_element(
        &mut self,
        range: Range<usize>,
        caret: Position,
        element: ScriptElement,
    ) -> Result<EditOutcome> {
        let lines = self.script_lines(caret.chapter);
        let touched = |line: &&Line| line.range.start <= range.end && range.start <= line.range.end;
        let touched: Vec<Line> = lines.iter().filter(touched).cloned().collect();
        if touched.iter().any(|line| line.element.is_title()) {
            return Ok(EditOutcome::Unchanged);
        }
        self.edit_script(caret, |draft| {
            // From the last to the first, so that the places of the ones before hold.
            for line in touched.iter().rev() {
                // A heading keeps the identity of its scene.
                if !line.element.is_like(element) {
                    draft.become_element(line, element)?;
                }
            }
            Ok(())
        })
    }

    /// Writes `heading` as the heading of the scene at `place`, in capitals, on one line.
    /// What of the heading stays keeps its marks. Memory only.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a place that is no scene, and those of
    /// [`EditingSession::set_script_element`].
    pub fn write_scene_heading(
        &mut self,
        place: SectionPlace,
        heading: &str,
    ) -> Result<EditOutcome> {
        let top = Position {
            chapter: place.chapter,
            offset: 0,
        };
        let page = self.page_at(top)?;
        let starts = page.section_starts();
        let start = starts.get(place.index).ok_or(Error::InvalidLocation)?.text;
        let caret = Position {
            offset: start,
            ..top
        };
        let line = self.script_line(caret);
        let line = line.filter(|line| line.element.is_heading() && line.range.start == start);
        let line = line.ok_or(Error::InvalidLocation)?;
        let words: Vec<&str> = heading.split_whitespace().collect();
        let new: Vec<char> = words.join(" ").to_uppercase().chars().collect();
        let old: Vec<char> = line.text.chars().collect();
        let same = |pair: &(&char, &char)| pair.0 == pair.1;
        let first = old.iter().zip(&new).take_while(same).count();
        let ends = old[first..].iter().rev().zip(new[first..].iter().rev());
        let last = ends.take_while(same).count();
        self.edit_script(caret, |draft| {
            let changed: String = new[first..new.len() - last].iter().collect();
            draft.replace(start + first..start + old.len() - last, &changed)?;
            draft.caret = start;
            Ok(())
        })
    }

    /// Enter at `caret`: ends the line, says what the next one is, and takes a line in
    /// capitals for a name. Memory only.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn script_enter(&mut self, caret: Position) -> Result<EditOutcome> {
        let Some(line) = self.script_line(caret) else {
            return Ok(EditOutcome::Unchanged);
        };
        let taken = TakenName {
            start: Position {
                offset: line.range.start,
                ..caret
            },
            text: line.text.clone(),
        };
        let may_be_name = self.taken_name.as_ref() != Some(&taken);
        let (own, next, whole) = match Enter::in_line(line.typed(caret), may_be_name) {
            Enter::Become(element) => {
                return self.edit_script(caret, |draft| draft.become_element(&line, element));
            }
            Enter::Break { own, next, whole } => (own, next, whole),
        };
        if own == ScriptElement::Character && own != line.element {
            self.taken_name = Some(taken);
        }
        self.edit_script(caret, |draft| {
            if whole {
                draft.caret = line.range.end;
            }
            let start = line.range.start;
            let ends = draft.caret;
            let leaves = ends > start && settled_capitals(own, &line.text);
            draft.replace(ends..ends, "\n")?;
            draft.restyle(draft.caret..draft.caret, next)?;
            if own != line.element || own == ScriptElement::PageBreak {
                draft.restyle(start..start, own)?;
            }
            if leaves {
                let written: String = line.text.chars().take(ends - start).collect();
                draft.capitalise(start, &written)?;
            }
            Ok(())
        })
    }

    /// Tab at `caret`, or Shift+Tab with `back`: goes on in a heading, and elsewhere
    /// makes the line the next element. Memory only.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn script_tab(&mut self, caret: Position, back: bool) -> Result<EditOutcome> {
        let Some(line) = self.script_line(caret) else {
            return Ok(EditOutcome::Unchanged);
        };
        match Tab::in_line(line.typed(caret), back) {
            Tab::Nothing => Ok(EditOutcome::Unchanged),
            Tab::Become(element) => {
                self.edit_script(caret, |draft| draft.become_element(&line, element))
            }
            Tab::Heading(added) => self.edit_script(caret, |draft| {
                if !line.element.is_heading() {
                    let heading = ScriptElement::SceneHeading(SectionMark::Unmarked);
                    draft.restyle(line.range.start..line.range.start, heading)?;
                }
                draft.replace(caret.offset..caret.offset, added)
            }),
        }
    }

    /// Backspace at `caret`, before it deletes: takes back a guess of Stesura.
    /// [`EditOutcome::Unchanged`] when there is none, and the key deletes. Memory only.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn script_backspace(&mut self, caret: Position) -> Result<EditOutcome> {
        let lines = self.script_lines(caret.chapter);
        let Some(at) = lines
            .iter()
            .position(|line| (line.range.start..=line.range.end).contains(&caret.offset))
        else {
            return Ok(EditOutcome::Unchanged);
        };
        let line = &lines[at];
        let above = at.checked_sub(1).map(|above| &lines[above]);
        let before = above.map(|line| line.element);
        match Backspace::in_line(line.typed(caret), before) {
            None => Ok(EditOutcome::Unchanged),
            Some(Backspace::Become(element)) => {
                self.edit_script(caret, |draft| draft.become_element(line, element))
            }
            Some(Backspace::NoName) => {
                // The rule names the line above.
                let Some(above) = above else {
                    return Ok(EditOutcome::Unchanged);
                };
                self.taken_name = Some(TakenName {
                    start: Position {
                        offset: above.range.start,
                        ..caret
                    },
                    text: above.text.clone(),
                });
                self.edit_script(caret, |draft| {
                    draft.replace(above.range.end..line.range.end, "")?;
                    draft.restyle(above.range.start..above.range.start, ScriptElement::Action)
                })
            }
        }
    }

    /// Says what the line of `caret` is, now that the character before it was typed:
    /// `INT.` opens a scene, `TO:` ends a transition and a parenthesis opens a remark.
    /// Memory only. Call it after typing, never after a paste, an Undo or a Redo.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn script_typed(&mut self, caret: Position) -> Result<EditOutcome> {
        let Some(line) = self.script_line(caret) else {
            return Ok(EditOutcome::Unchanged);
        };
        match inferred(line.typed(caret)) {
            None => Ok(EditOutcome::Unchanged),
            Some(Inferred::Element(element)) => self.edit_script(caret, |draft| {
                draft.restyle(line.range.start..line.range.start, element)
            }),
            Some(Inferred::Remark) => self.edit_script(caret, |draft| {
                let end = caret.offset;
                let remark = ScriptElement::Parenthetical;
                draft.restyle(line.range.start..line.range.start, remark)?;
                draft.replace(end..end, ")")?;
                draft.caret = end;
                Ok(())
            }),
            Some(Inferred::Closed) => self.edit_script(caret, |draft| {
                draft.replace(caret.offset..caret.offset + 1, "")?;
                draft.caret = caret.offset;
                Ok(())
            }),
        }
    }

    /// How the line that ends at `caret` may go on, from what the screenplay already
    /// says; `None` in the middle of a line. It is no part of the text.
    #[must_use]
    pub fn script_suggestion(&self, caret: Position) -> Option<Suggestion> {
        let lines = self.script_lines(caret.chapter);
        let at = lines
            .iter()
            .position(|line| line.range.end == caret.offset)?;
        let lines: Vec<ScriptLine<'_>> = lines
            .iter()
            .map(|line| (line.element, line.text.as_str()))
            .collect();
        suggestion(&lines, at, &self.manifest.book.language)
    }

    /// Writes the suggestion for `caret` in its line. Memory only.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn accept_script_suggestion(&mut self, caret: Position) -> Result<EditOutcome> {
        let (Some(line), Some(found)) = (self.script_line(caret), self.script_suggestion(caret))
        else {
            return Ok(EditOutcome::Unchanged);
        };
        self.edit_script(caret, |draft| {
            draft.replace(caret.offset..caret.offset, &found.rest)?;
            // What was typed takes the spelling the screenplay has.
            let spelled = found.line.chars().zip(line.text.chars()).enumerate();
            for (at, (spelled, _)) in spelled.filter(|(_, (spelled, typed))| spelled != typed) {
                let place = line.range.start + at;
                draft.replace(place..place + 1, &spelled.to_string())?;
            }
            Ok(())
        })
    }

    /// Puts `text`, which comes from another application, in the place of what is between
    /// two positions (SCR-06). Lines written as Fountain, the text most screenwriting
    /// applications save, become the elements they stand for. A title page is one only in a
    /// screenplay that has nothing written; elsewhere its lines are action. Memory only.
    ///
    /// Answers `None` when `text` has one line, or the book is prose: it is then pasted as
    /// any text is.
    ///
    /// # Errors
    /// As [`EditingSession::replace`]; nothing changes on error.
    pub fn paste_script(
        &mut self,
        start: Position,
        end: Position,
        text: &str,
        pasting: Pasting,
    ) -> Result<Option<EditOutcome>> {
        let lines = self.script_lines(start.chapter);
        if lines.is_empty() || !text.trim().contains(['\n', '\r']) {
            return Ok(None);
        }
        let body = fountain::parse(text);
        let is_written = |line: &Line| !line.element.is_title() && !line.text.trim().is_empty();
        let begins = |body: &Body| {
            let first = body.blocks().first().and_then(Block::element);
            first.is_some_and(ScriptElement::is_title)
        };
        if begins(&body) && !lines.iter().any(is_written) {
            // The whole of a screenplay: it takes the place of the empty one.
            let (first, last) = (0, lines.last().map_or(0, |line| line.range.end));
            let at = |offset| Position { offset, ..start };
            let passage = Passage::of_body(body);
            let pasted =
                self.paste_passage(at(first), at(last), &passage, false, Pasting::PLAIN)?;
            return Ok(Some(pasted));
        }
        let passage = Passage::of_body(without_title_page(&body)?);
        let pasted = self.paste_passage(start, end, &passage, false, pasting)?;
        Ok(Some(pasted))
    }

    /// Starts a new page at `caret`: before its line at the start of it, and after it
    /// elsewhere. [`EditOutcome::Unchanged`] beside a page break and on the title page.
    /// Memory only.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn insert_page_break(&mut self, caret: Position) -> Result<EditOutcome> {
        let lines = self.script_lines(caret.chapter);
        let holds = |line: &Line| (line.range.start..=line.range.end).contains(&caret.offset);
        let Some(at) = lines.iter().position(holds) else {
            return Ok(EditOutcome::Unchanged);
        };
        let line = &lines[at];
        let is_break = |index: usize| {
            let line = lines.get(index);
            line.is_some_and(|line| line.element == ScriptElement::PageBreak)
        };
        let is_first = caret.offset == line.range.start;
        let beside = if is_first {
            at.checked_sub(1).is_some_and(is_break)
        } else {
            is_break(at + 1)
        };
        if line.element.is_title() || is_break(at) || beside {
            return Ok(EditOutcome::Unchanged);
        }
        let follows = lines.get(at + 1).is_some();
        self.edit_script(caret, |draft| {
            let place = caret.offset;
            if is_first {
                draft.replace(place..place, "\n")?;
                return draft.restyle(place..place, ScriptElement::PageBreak);
            }
            let is_last = place == line.range.end;
            if is_last && follows {
                draft.replace(place..place, "\n")?;
                draft.restyle(place + 1..place + 1, ScriptElement::PageBreak)?;
                // The caret goes to the first line of the new page.
                draft.caret += 1;
                return Ok(());
            }
            draft.replace(place..place, "\n\n")?;
            let next = match line.element {
                ScriptElement::Dialogue if !is_last => ScriptElement::Dialogue,
                _ => ScriptElement::Action,
            };
            draft.restyle(place + 2..place + 2, next)?;
            draft.restyle(place + 1..place + 1, ScriptElement::PageBreak)
        })
    }

    /// The lines of the title page that stand for `field`, or a new empty one, with the
    /// caret at the end. Memory only.
    ///
    /// # Errors
    /// As [`EditingSession::set_script_element`].
    pub fn open_title_page(&mut self, chapter: Uuid) -> Result<EditOutcome> {
        let lines = self.script_lines(chapter);
        let caret = Position { chapter, offset: 0 };
        let missing: Vec<TitleField> = TitleField::ALL
            .into_iter()
            // A script on nothing else has no such line until its author writes one.
            .filter(|field| *field != TitleField::Source)
            .filter(|field| {
                let own = ScriptElement::Title(*field);
                !lines.iter().any(|line| line.element == own)
            })
            .collect();
        if lines.is_empty() || missing.is_empty() {
            return Ok(EditOutcome::Unchanged);
        }
        let title = lines.iter().take_while(|line| line.element.is_title());
        let title: Vec<Line> = title.cloned().collect();
        self.edit_script(caret, |draft| {
            // From the last field to the first, each before the line of a later field.
            for field in missing.iter().rev() {
                let order = |field: TitleField| {
                    let mut all = TitleField::ALL.iter();
                    all.position(|own| *own == field)
                };
                let later = title.iter().find(|line| {
                    matches!(line.element, ScriptElement::Title(own) if order(own) > order(*field))
                });
                let after_title = title.last().map_or(0, |last| last.range.end + 1);
                let place = later.map_or(after_title, |line| line.range.start);
                draft.replace(place..place, "\n")?;
                draft.restyle(place..place, ScriptElement::Title(*field))?;
            }
            draft.caret = 0;
            Ok(())
        })
    }

    fn script_line(&self, at: Position) -> Option<Line> {
        let lines = self.script_lines(at.chapter);
        lines
            .into_iter()
            .find(|line| (line.range.start..=line.range.end).contains(&at.offset))
    }

    /// The lines of the screenplay `chapter`; none when it is prose.
    fn script_lines(&self, chapter: Uuid) -> Vec<Line> {
        let mut chapters = self.live.chapters().iter();
        let page = chapters.find(|page| page.id() == chapter);
        let Some(page) = page.filter(|page| page.kind() == ChapterKind::Screenplay) else {
            return Vec::new();
        };
        // One separator stands between two blocks.
        let mut end = None;
        let mut lines = Vec::new();
        for block in page.body().blocks() {
            let start = end.map_or(0, |end| end + 1);
            let text = match block {
                Block::Paragraph(paragraph) => paragraph.visible_text(),
                _ => String::from('\u{fffc}'),
            };
            let range = start..start + text.chars().count();
            end = Some(range.end);
            lines.extend(block.element().map(|element| Line {
                element,
                text,
                range,
            }));
        }
        lines
    }

    /// Runs `change` on the chapter of `caret` and records what came out as one closed
    /// entry; `Unchanged` when nothing did.
    fn edit_script(
        &mut self,
        caret: Position,
        change: impl FnOnce(&mut Draft) -> Result<()>,
    ) -> Result<EditOutcome> {
        let page = self.page_at(caret)?;
        let mut draft = Draft {
            page: ChapterDocument::clone(page),
            caret: caret.offset,
        };
        change(&mut draft)?;
        if draft.page == **page {
            return Ok(EditOutcome::Unchanged);
        }
        let change = changed_blocks(page, &draft.page);
        let after = Position {
            offset: draft.caret,
            ..caret
        };
        self.record_page(draft.page, caret, after, change)
    }
}

/// `body` with the lines of its title page as action.
fn without_title_page(body: &Body) -> Result<Body> {
    let plain = |block: &Block| match block {
        Block::Paragraph(own) if own.element().is_some_and(ScriptElement::is_title) => {
            Block::Paragraph(own.restyled(ParagraphStyle::Script(ScriptElement::Action)))
        }
        other => other.clone(),
    };
    let blocks = body.blocks().iter().map(plain).collect();
    Body::new(body.first_section(), blocks, body.ending())
}

/// What of `old` is not in `new`, in whole blocks: the element of a line has no
/// character of its own.
fn changed_blocks(old: &ChapterDocument, new: &ChapterDocument) -> ChapterChange {
    let (before, after) = (old.body().blocks(), new.body().blocks());
    let same = |pair: &(&Block, &Block)| pair.0 == pair.1;
    let mut first = before.iter().zip(after).take_while(same).count();
    let mut last = before[first..]
        .iter()
        .rev()
        .zip(after[first..].iter().rev())
        .take_while(same)
        .count();
    // A block that was only added or taken away has the separator beside it too: the
    // change takes in a neighbour.
    if first + last == before.len().min(after.len()) {
        if first > 0 {
            first -= 1;
        } else {
            last = last.saturating_sub(1);
        }
    }
    let len = |blocks: &[Block]| -> usize { blocks.iter().map(|own| own.scalars() + 1).sum() };
    let start = len(&before[..first]);
    let changed = |blocks: &[Block]| len(&blocks[first..blocks.len() - last]).saturating_sub(1);
    ChapterChange {
        chapter: old.id(),
        old: start..start + changed(before),
        new_len: changed(after),
    }
}
