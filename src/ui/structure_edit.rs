//! The commands of the structure view, without GTK (OUT-03 to OUT-05).
//!
//! The list and the cards show the same lines and give the same commands. A
//! [`Command`] on a [`Line`] is planned against the outline on screen into one
//! [`Edit`], and [`apply`] makes that edit one session call and so one Undo step.

use gettextrs::gettext;
use stesura_core::editing_session::{
    EditOutcome, EditingSession, HistoryStep, SessionError, SketchOf, StructuralRequest,
};
use stesura_core::manuscript::{OutlineChapter, OutlineSection, Position, SectionPlace};
use stesura_core::page_kind::ChapterKind;
use uuid::Uuid;

use super::step_render::step_of;

/// A line of the structure: a chapter or one of its sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Line {
    Chapter(Uuid),
    Section(SectionPlace),
}

impl Line {
    /// The name of its sketch for the session.
    pub(super) fn sketch(self) -> SketchOf {
        match self {
            Self::Chapter(chapter) => SketchOf::Chapter(chapter),
            Self::Section(place) => SketchOf::Section(place),
        }
    }

    /// The chapter the line is, or is in.
    pub(super) fn chapter(self) -> Uuid {
        match self {
            Self::Chapter(chapter) => chapter,
            Self::Section(place) => place.chapter,
        }
    }
}

/// What the author asks of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    NewChapter,
    NewSection,
    /// Tab: a chapter goes under the one above, a section gets one after it.
    Indent,
    ToSection,
    ToChapter,
    MoveUp,
    MoveDown,
}

/// One change of the structure, tied to the book as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edit {
    NewChapter {
        after: Uuid,
    },
    NewSection(SectionPlace),
    MoveChapter {
        chapter: Uuid,
        destination: usize,
    },
    /// The index of `to` is counted without the moved section.
    MoveSection {
        from: SectionPlace,
        to: SectionPlace,
    },
    SectionToChapter(SectionPlace),
    /// The section alone becomes the chapter after `above`.
    #[cfg_attr(
        not(feature = "cards"),
        allow(dead_code, reason = "only the Corkboard has places between chapters")
    )]
    SectionToOwnChapter {
        section: SectionPlace,
        above: Uuid,
    },
    ChapterToSection {
        chapter: Uuid,
        into: Uuid,
    },
}

impl Edit {
    /// The line whose text this edit carries somewhere else, or `None` when it
    /// only adds a line.
    pub(super) fn carried(self) -> Option<Line> {
        match self {
            Self::NewChapter { .. } | Self::NewSection(_) => None,
            Self::MoveChapter { chapter, .. } | Self::ChapterToSection { chapter, .. } => {
                Some(Line::Chapter(chapter))
            }
            Self::MoveSection { from: section, .. }
            | Self::SectionToChapter(section)
            | Self::SectionToOwnChapter { section, .. } => Some(Line::Section(section)),
        }
    }
}

/// What a command comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plan {
    Run(Edit),
    /// There is nothing to do, and nothing to tell.
    Nothing,
    /// The first chapter has none above it to go under.
    FirstChapter,
    /// The first section of a chapter is where the chapter starts.
    FirstSection,
    /// A Part and the pages at the front and at the back have no sections.
    NoSections,
}

impl Plan {
    /// Why the command does not apply, for a toast.
    pub(super) fn refusal(self) -> Option<String> {
        match self {
            Self::Run(_) | Self::Nothing => None,
            Self::FirstChapter => Some(gettext(
                "The first chapter cannot become a section: there is no chapter above it.",
            )),
            Self::FirstSection => Some(gettext("The first section already starts its chapter.")),
            Self::NoSections => Some(gettext(
                "Only a chapter, a prologue or an epilogue can hold sections.",
            )),
        }
    }
}

/// The section of `outline` at `place`.
#[cfg_attr(
    not(feature = "cards"),
    allow(dead_code, reason = "only the cards look one up")
)]
pub(super) fn section_of(
    outline: &[OutlineChapter],
    place: SectionPlace,
) -> Option<&OutlineSection> {
    let chapter = outline.iter().find(|chapter| chapter.id == place.chapter)?;
    chapter.section(place)
}

/// Whether `chapter` is a screenplay: its lines are its scenes, and it is none itself.
pub(super) fn is_script(chapter: &OutlineChapter) -> bool {
    chapter.role.kind == ChapterKind::Screenplay
}

/// The lines of `chapter` in the order the faces show them: its own, then one for each
/// section.
pub(super) fn lines_of(chapter: &OutlineChapter) -> Vec<Line> {
    let own = (!is_script(chapter)).then_some(Line::Chapter(chapter.id));
    let sections = chapter.sections.iter();
    let sections = sections.map(|section| Line::Section(section.place));
    own.into_iter().chain(sections).collect()
}

/// What `command` on `line` means in the screenplay `script`, where every new line is a
/// scene; `None` for nothing. Enter on a blank scene ends the run of new ones.
fn in_script(script: &OutlineChapter, line: Line, command: Command) -> Option<Command> {
    let is_blank = |place| {
        let scene = script.section(place);
        scene.is_some_and(|scene| scene.words == 0 && scene.sketch.is_empty())
    };
    match (command, line) {
        (Command::ToSection | Command::ToChapter, _) => None,
        (Command::NewChapter, Line::Section(place)) if is_blank(place) => None,
        (Command::NewChapter, _) => Some(Command::NewSection),
        (command, _) => Some(command),
    }
}

/// Where a section added at the end of `chapter` goes.
pub(super) fn end_of(chapter: &OutlineChapter) -> SectionPlace {
    SectionPlace {
        chapter: chapter.id,
        index: chapter.parts,
    }
}

/// Where a section added before the others of `chapter` goes: after the text that
/// is the chapter's own.
fn start_of(chapter: &OutlineChapter) -> SectionPlace {
    let first = chapter.sections.first();
    first.map_or_else(|| end_of(chapter), |section| section.place)
}

/// Whether the author has put nothing in `chapter` yet.
fn is_untouched(chapter: &OutlineChapter) -> bool {
    chapter.role.kind == ChapterKind::Chapter
        && chapter.title.is_none()
        && chapter.sketch.is_empty()
        && chapter.words == 0
        && chapter.sections.is_empty()
}

/// Ties `command` on `line` to `outline`.
pub(super) fn plan(outline: &[OutlineChapter], line: Line, command: Command) -> Plan {
    let chapter = line.chapter();
    let Some(index) = outline.iter().position(|c| c.id == chapter) else {
        return Plan::Nothing;
    };
    let own = &outline[index];
    let command = if is_script(own) {
        in_script(own, line, command)
    } else {
        Some(command)
    };
    let Some(command) = command else {
        return Plan::Nothing;
    };
    match (command, line) {
        // An untouched chapter ends the run of new ones.
        (Command::NewChapter, _) if is_untouched(own) => Plan::Nothing,
        (Command::NewChapter, _) => Plan::Run(Edit::NewChapter { after: chapter }),
        (Command::NewSection | Command::Indent | Command::ToSection, _)
            if !own.role.kind.tells_story() =>
        {
            Plan::NoSections
        }
        (Command::NewSection, Line::Chapter(_)) => Plan::Run(Edit::NewSection(end_of(own))),
        (Command::NewSection | Command::Indent, Line::Section(place)) => {
            Plan::Run(Edit::NewSection(SectionPlace {
                index: place.index + 1,
                ..place
            }))
        }
        (Command::Indent | Command::ToSection, Line::Chapter(_)) => {
            let above = index.checked_sub(1).map(|above| &outline[above]);
            match above.filter(|above| above.role.kind.tells_story()) {
                Some(above) => Plan::Run(Edit::ChapterToSection {
                    chapter,
                    into: above.id,
                }),
                None => Plan::FirstChapter,
            }
        }
        (Command::ToChapter, Line::Section(place)) => match place.index {
            0 => Plan::FirstSection,
            _ => Plan::Run(Edit::SectionToChapter(place)),
        },
        (Command::ToSection, Line::Section(_)) | (Command::ToChapter, Line::Chapter(_)) => {
            Plan::Nothing
        }
        (Command::MoveUp, _) => step_up(outline, index, line),
        (Command::MoveDown, _) => step_down(outline, index, line),
    }
}

/// One place towards the start: the first section of a chapter goes to the end
/// of the chapter above, over any page that has no sections.
fn step_up(outline: &[OutlineChapter], index: usize, line: Line) -> Plan {
    let mut above = outline[..index].iter();
    let above = above.rfind(|chapter| chapter.role.kind.tells_story());
    match (line, above) {
        (Line::Chapter(chapter), _) => match index.checked_sub(1) {
            Some(destination) => Plan::Run(Edit::MoveChapter {
                chapter,
                destination,
            }),
            None => Plan::Nothing,
        },
        (Line::Section(from), _) if from != start_of(&outline[index]) => {
            Plan::Run(Edit::MoveSection {
                from,
                to: SectionPlace {
                    index: from.index - 1,
                    ..from
                },
            })
        }
        (Line::Section(from), Some(above)) => Plan::Run(Edit::MoveSection {
            from,
            to: end_of(above),
        }),
        (_, None) => Plan::Nothing,
    }
}

/// One place towards the end: the last section of a chapter goes to the start of
/// the chapter below, over any page that has no sections.
fn step_down(outline: &[OutlineChapter], index: usize, line: Line) -> Plan {
    let mut below = outline[index + 1..].iter();
    let below = below.find(|chapter| chapter.role.kind.tells_story());
    match (line, below) {
        (Line::Chapter(chapter), _) if index + 1 < outline.len() => Plan::Run(Edit::MoveChapter {
            chapter,
            destination: index + 1,
        }),
        (Line::Section(from), _) if from.index + 1 < outline[index].parts => {
            Plan::Run(Edit::MoveSection {
                from,
                to: SectionPlace {
                    index: from.index + 1,
                    ..from
                },
            })
        }
        (Line::Section(from), Some(below)) => Plan::Run(Edit::MoveSection {
            from,
            to: start_of(below),
        }),
        (Line::Chapter(_), _) | (_, None) => Plan::Nothing,
    }
}

/// What an edit did: the step the page follows and the line it left.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Applied {
    pub(super) step: HistoryStep,
    pub(super) line: Line,
}

/// Runs `edit` as one history step. `None` when it changed nothing.
///
/// # Errors
/// The [`SessionError`] of the session call. A rejected edit changed nothing.
pub(super) fn apply(
    session: &mut EditingSession,
    edit: Edit,
) -> Result<Option<Applied>, SessionError> {
    let (step, line) = match edit {
        Edit::NewChapter { after } => {
            let step = session.add_page(ChapterKind::Chapter, after)?;
            let made = step.as_ref().map_or(after, |step| step.caret.chapter);
            (step, Line::Chapter(made))
        }
        Edit::NewSection(place) => {
            let (place, outcome) = session
                .insert_section(place)
                .map_err(SessionError::Rejected)?;
            (step_of(outcome), Line::Section(place))
        }
        Edit::MoveChapter {
            chapter,
            destination,
        } => {
            let step = session.execute(StructuralRequest::Reorder {
                chapter,
                destination,
            })?;
            (step, Line::Chapter(chapter))
        }
        Edit::MoveSection { from, to } => {
            let outcome = session
                .move_section(from, to)
                .map_err(SessionError::Rejected)?;
            let caret = match &outcome {
                EditOutcome::Applied { caret, .. } => Some(*caret),
                _ => None,
            };
            let line = caret.map_or(Line::Section(to), |caret| line_at(session, caret));
            (step_of(outcome), line)
        }
        Edit::SectionToChapter(place) => {
            let step = session.section_to_chapter(place)?;
            let made = step.as_ref().map_or(place.chapter, |s| s.caret.chapter);
            (step, Line::Chapter(made))
        }
        Edit::SectionToOwnChapter { section, above } => {
            let step = session.section_to_own_chapter(section, above)?;
            let made = step.as_ref().map_or(above, |s| s.caret.chapter);
            (step, Line::Chapter(made))
        }
        Edit::ChapterToSection { chapter, into } => {
            let step = session.chapter_to_section(chapter, into)?;
            let line = step
                .as_ref()
                .map_or(Line::Chapter(chapter), |step| line_at(session, step.caret));
            (step, line)
        }
    };
    Ok(step.map(|step| Applied { step, line }))
}

/// The line that holds `position`: its section or, in a chapter that lists none,
/// the chapter.
pub(super) fn line_at(session: &EditingSession, position: Position) -> Line {
    let outline = session.manuscript().outline_of(position.chapter);
    let section = outline
        .as_ref()
        .and_then(|chapter| chapter.section_at(position.offset));
    section.map_or(Line::Chapter(position.chapter), |section| {
        Line::Section(section.place)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::{EditSource, TextEdit};
    use stesura_core::storage::Library;

    /// Three chapters: one text, then two sections, then nothing.
    fn session() -> (tempfile::TempDir, EditingSession, [Uuid; 3]) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "en-US").unwrap();
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library, book.manifest.book.id).unwrap();
        let _ = apply(&mut session, Edit::NewChapter { after: first }).unwrap();
        let second = session.manuscript().chapters()[1].id();
        let _ = apply(&mut session, Edit::NewChapter { after: second }).unwrap();
        let third = session.manuscript().chapters()[2].id();
        for (chapter, text) in [(first, "Tide"), (second, "Lamp")] {
            let place = Position { chapter, offset: 0 };
            let edit = TextEdit {
                start: place,
                end: place,
                text,
                source: EditSource::Typing,
            };
            let _ = session.replace(edit).unwrap();
        }
        let end = SectionPlace {
            chapter: second,
            index: 1,
        };
        let made = apply(&mut session, Edit::NewSection(end)).unwrap().unwrap();
        assert_eq!(made.line, Line::Section(end));
        (root, session, [first, second, third])
    }

    fn at(chapter: Uuid, index: usize) -> SectionPlace {
        SectionPlace { chapter, index }
    }

    #[test]
    fn every_new_line_of_a_screenplay_is_a_scene() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let body = stesura_core::fountain::parse("INT. A - DAY\n\nDark.\n\nEXT. B - DAY\n");
        let book = library
            .create_screenplay(&body, "Tide", None, "en")
            .unwrap();
        let mut session = EditingSession::open(library, book).unwrap();
        let outline = session.manuscript().outline();
        let script = outline[0].id;
        let line = |index| Line::Section(at(script, index));
        assert_eq!(lines_of(&outline[0]), [line(1), line(2)]);
        let first = |command| plan(&outline, line(1), command);
        let added = Plan::Run(Edit::NewSection(at(script, 2)));
        assert_eq!(first(Command::NewChapter), added);
        assert_eq!(first(Command::NewSection), added);
        assert_eq!(first(Command::ToChapter), Plan::Nothing);
        assert_eq!(first(Command::MoveUp), Plan::Nothing);
        assert!(matches!(first(Command::MoveDown), Plan::Run(_)));
        let made = apply(&mut session, Edit::NewSection(at(script, 2))).unwrap();
        let outline = session.manuscript().outline();
        // Enter ends the run on the scene that is still blank.
        let blank = made.unwrap().line;
        assert_eq!(plan(&outline, blank, Command::NewChapter), Plan::Nothing);
    }

    #[test]
    fn enter_makes_one_chapter_and_stops_on_an_untouched_one() {
        let (_root, mut session, [first, second, third]) = session();
        let outline = session.manuscript().outline();
        assert_eq!(
            plan(&outline, Line::Section(at(second, 0)), Command::NewChapter),
            Plan::Run(Edit::NewChapter { after: second })
        );
        assert_eq!(
            plan(&outline, Line::Chapter(third), Command::NewChapter),
            Plan::Nothing
        );
        let made = apply(&mut session, Edit::NewChapter { after: first })
            .unwrap()
            .unwrap();
        assert_eq!(
            made.line,
            Line::Chapter(session.manuscript().chapters()[1].id())
        );
    }

    #[test]
    fn tab_tucks_a_chapter_under_the_one_above_and_adds_a_section_after_a_section() {
        let (_root, session, [first, second, _]) = session();
        let outline = session.manuscript().outline();
        let indent = |line| plan(&outline, line, Command::Indent);
        assert_eq!(indent(Line::Chapter(first)), Plan::FirstChapter);
        assert_eq!(
            indent(Line::Chapter(second)),
            Plan::Run(Edit::ChapterToSection {
                chapter: second,
                into: first
            })
        );
        assert_eq!(
            indent(Line::Section(at(second, 0))),
            Plan::Run(Edit::NewSection(at(second, 1)))
        );
    }

    #[test]
    fn a_part_has_no_sections_and_the_ones_around_it_step_over_it() {
        let (_root, mut session, [first, second, third]) = session();
        let part = session.add_page(ChapterKind::Part, second).unwrap();
        let part = part.unwrap().caret.chapter;
        let outline = session.manuscript().outline();
        let order: Vec<Uuid> = outline.iter().map(|page| page.id).collect();
        assert_eq!(order, [first, part, second, third]);
        for command in [Command::NewSection, Command::Indent, Command::ToSection] {
            let refused = plan(&outline, Line::Chapter(part), command);
            assert_eq!(refused, Plan::NoSections);
            assert!(refused.refusal().is_some());
        }
        // The chapter under it is the first of its Part.
        assert_eq!(
            plan(&outline, Line::Chapter(second), Command::Indent),
            Plan::FirstChapter
        );
        assert_eq!(
            plan(&outline, Line::Chapter(part), Command::NewChapter),
            Plan::Run(Edit::NewChapter { after: part })
        );
        let up = plan(&outline, Line::Section(at(second, 1)), Command::MoveUp);
        assert!(
            matches!(up, Plan::Run(Edit::MoveSection { to, .. }) if to.chapter == first),
            "{up:?}"
        );
    }

    #[test]
    fn shift_tab_opens_a_chapter_except_where_one_starts_already() {
        let (_root, mut session, [_, second, _]) = session();
        let outline = session.manuscript().outline();
        let promote = |line| plan(&outline, line, Command::ToChapter);
        assert_eq!(promote(Line::Section(at(second, 0))), Plan::FirstSection);
        assert!(promote(Line::Section(at(second, 0))).refusal().is_some());
        assert_eq!(promote(Line::Chapter(second)), Plan::Nothing);
        let edit = Edit::SectionToChapter(at(second, 1));
        assert_eq!(promote(Line::Section(at(second, 1))), Plan::Run(edit));
        let made = apply(&mut session, edit).unwrap().unwrap();
        assert_eq!(
            made.line,
            Line::Chapter(session.manuscript().chapters()[2].id())
        );
    }

    #[test]
    fn moving_goes_through_the_sections_and_across_chapters() {
        let (_root, mut session, [first, second, third]) = session();
        let outline = session.manuscript().outline();
        let run = |line, command| plan(&outline, line, command);
        assert_eq!(run(Line::Chapter(first), Command::MoveUp), Plan::Nothing);
        assert_eq!(run(Line::Chapter(third), Command::MoveDown), Plan::Nothing);
        assert_eq!(
            run(Line::Section(at(second, 1)), Command::MoveUp),
            Plan::Run(Edit::MoveSection {
                from: at(second, 1),
                to: at(first, 1)
            }),
            "past the text of its own chapter, to the end of the one above"
        );
        let mut two = outline.clone();
        two[1].parts = 3;
        let other = OutlineSection {
            place: at(second, 2),
            ordinal: 1,
            ..two[1].sections[0].clone()
        };
        two[1].sections.push(other);
        assert_eq!(
            plan(&two, Line::Section(at(second, 2)), Command::MoveUp),
            Plan::Run(Edit::MoveSection {
                from: at(second, 2),
                to: at(second, 1)
            })
        );
        assert_eq!(
            plan(&two, Line::Section(at(second, 1)), Command::MoveDown),
            Plan::Run(Edit::MoveSection {
                from: at(second, 1),
                to: at(second, 2)
            })
        );
        let up = Edit::MoveSection {
            from: at(second, 1),
            to: at(first, 1),
        };
        assert_eq!(
            run(Line::Section(at(second, 1)), Command::MoveDown),
            Plan::Run(Edit::MoveSection {
                from: at(second, 1),
                to: at(third, 1)
            })
        );
        let moved = apply(&mut session, up).unwrap().unwrap();
        assert_eq!(moved.line, Line::Section(at(first, 1)));
        let outline = session.manuscript().outline();
        assert_eq!((outline[0].sections.len(), outline[0].parts), (1, 2));
    }

    #[test]
    fn a_chapter_that_becomes_a_section_is_found_by_its_line() {
        let (_root, mut session, [first, second, _]) = session();
        let sketch = SketchOf::Chapter(second);
        assert!(session.write_sketch(sketch, "The lamp").unwrap());
        let edit = Edit::ChapterToSection {
            chapter: second,
            into: first,
        };
        let made = apply(&mut session, edit).unwrap().unwrap();
        assert_eq!(made.line, Line::Section(at(first, 1)));
        let outline = session.manuscript().outline();
        // Its text is one section; the section it had already comes after it.
        assert_eq!((outline[0].sections.len(), outline[0].parts), (2, 3));
        let section = section_of(&outline, at(first, 1)).unwrap();
        assert_eq!(section.sketch, "The lamp");
        let back = plan(&outline, made.line, Command::ToChapter);
        assert_eq!(back, Plan::Run(Edit::SectionToChapter(at(first, 1))));
    }
}
