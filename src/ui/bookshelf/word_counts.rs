//! The words under the covers, counted away from the main thread: a long book on a
//! slow disk must not hold the shelf. With the goals on, the words stand beside those
//! the book should have, over a bar (GOA-01, mockup 18).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::progress::fraction;
use stesura_core::storage::{BookStamp, Library};
use uuid::Uuid;

use gettextrs::ngettext;

use crate::ui::corner_status::{grouped, words_label};

/// What was counted last, for the files as they were then.
#[derive(Clone)]
struct Counted {
    stamp: BookStamp,
    words: usize,
    /// The pages of a screenplay, which is not measured in words.
    script_pages: Option<usize>,
    /// The goal of the book. The stamp does not cover it, so it is read each time.
    goal: Option<u32>,
}

/// Where a tile shows its words. Cloning shares the widgets.
#[derive(Clone)]
pub(super) struct WordsLine {
    pub(super) label: gtk::Label,
    /// How much of the goal is written; hidden without one.
    pub(super) bar: gtk::ProgressBar,
    pub(super) is_script: bool,
}

impl WordsLine {
    fn show(&self, counted: &Counted) {
        if let Some(pages) = counted.script_pages {
            self.label.set_label(&script_length(pages));
            return;
        }
        let words = u64::try_from(counted.words).unwrap_or(u64::MAX);
        self.label.set_label(&text(words, counted.goal));
        self.bar.set_visible(counted.goal.is_some());
        let reached = counted.goal.map_or(0.0, |goal| fraction(words, goal));
        self.bar.set_fraction(reached);
    }
}

/// What shows the words of some books together, once all of them are counted.
struct Follower {
    books: Vec<Uuid>,
    /// Shows the sum; false once the widget is gone.
    show: Box<dyn Fn(u64) -> bool>,
}

/// The counts of the shelf. Cloning shares them.
#[derive(Clone, Default)]
pub(super) struct WordCounts {
    known: Rc<RefCell<HashMap<Uuid, Counted>>>,
    /// Grows with every request, so that an older one stops.
    request: Rc<Cell<u64>>,
    followers: Rc<RefCell<Vec<Follower>>>,
}

impl WordCounts {
    /// The words of book `id` as they were counted last.
    #[cfg_attr(
        not(feature = "covers"),
        allow(dead_code, reason = "only the covers module asks for it")
    )]
    pub(super) fn of(&self, id: Uuid) -> Option<usize> {
        self.known.borrow().get(&id).map(|counted| counted.words)
    }

    /// Calls `show` with the words of `books` together, now when they are known and again
    /// after each count, for as long as `widget` lives.
    pub(super) fn follow<W: IsA<glib::Object>>(
        &self,
        widget: &W,
        books: &[Uuid],
        show: impl Fn(&W, u64) + 'static,
    ) {
        let weak = widget.downgrade();
        let follower = Follower {
            books: books.to_vec(),
            show: Box::new(move |words| {
                let widget = weak.upgrade();
                widget.map(|widget| show(&widget, words)).is_some()
            }),
        };
        if self.tell(&follower) {
            self.followers.borrow_mut().push(follower);
        }
    }

    /// Gives `follower` its sum when every book is counted. False when its widget is gone.
    fn tell(&self, follower: &Follower) -> bool {
        let known = self.known.borrow();
        let words = follower.books.iter().map(|id| Some(known.get(id)?.words));
        let words: Option<usize> = words.sum();
        words.is_none_or(|words| (follower.show)(u64::try_from(words).unwrap_or(u64::MAX)))
    }

    /// Fills the line of each book: at once with the last count, then with the count
    /// of the files as they are, and with the goal of the book when `with_goals`. A
    /// book that cannot be read keeps its line.
    pub(super) fn show(&self, library: &Library, books: Vec<(Uuid, WordsLine)>, with_goals: bool) {
        for (id, line) in &books {
            if let Some(counted) = self.known.borrow().get(id) {
                line.show(&Counted {
                    goal: counted.goal.filter(|_| with_goals),
                    ..counted.clone()
                });
            }
        }
        let request = self.request.get() + 1;
        self.request.set(request);
        let (this, library) = (self.clone(), library.clone());
        glib::spawn_future_local(async move {
            // One book at a time: the disk is shared with the autosave.
            for (id, line) in books {
                let (library, before) = (library.clone(), this.known.borrow().get(&id).cloned());
                let is_script = line.is_script;
                let counted = gio::spawn_blocking(move || {
                    if is_script {
                        return count_script(&library, id, before);
                    }
                    count(&library, id, before, with_goals)
                });
                let counted = counted.await;
                if this.request.get() != request {
                    return;
                }
                if let Ok(Some(counted)) = counted {
                    line.show(&counted);
                    this.known.borrow_mut().insert(id, counted);
                    this.followers.borrow_mut().retain(|own| this.tell(own));
                }
            }
        });
    }
}

/// The words of book `id`, counted again only when its files changed, and its goal. A
/// goal that cannot be read is none: the book says why when it is opened.
fn count(
    library: &Library,
    id: Uuid,
    before: Option<Counted>,
    with_goals: bool,
) -> Option<Counted> {
    let goal = with_goals.then(|| library.book_goal(id).ok()?).flatten();
    let stamp = library.book_stamp(id).ok()?;
    let words = match before {
        Some(counted) if counted.stamp == stamp => counted.words,
        _ => library.book_words(id).ok()?,
    };
    Some(Counted {
        stamp,
        words,
        script_pages: None,
        goal,
    })
}

/// The words and the pages of the screenplay `id`, counted again only when its files
/// changed.
fn count_script(library: &Library, id: Uuid, before: Option<Counted>) -> Option<Counted> {
    let stamp = library.book_stamp(id).ok()?;
    if let Some(counted) = before.filter(|counted| counted.stamp == stamp) {
        return Some(counted);
    }
    Some(Counted {
        stamp,
        words: library.book_words(id).ok()?,
        script_pages: library.script_pages(id).ok()?,
        goal: None,
    })
}

/// `8 pages, 8 min`: a page of a screenplay plays for about a minute (GOA-04).
fn script_length(pages: usize) -> String {
    let count = u64::try_from(pages).unwrap_or(u64::MAX);
    let plural = u32::try_from(pages).unwrap_or(u32::MAX);
    ngettext(
        "{count} page, {count} min",
        "{count} pages, {count} min",
        plural,
    )
    .replace("{count}", &grouped(count))
}

/// `48,312 / 80,000 words`, or `48,312 words` without a goal.
fn text(words: u64, goal: Option<u32>) -> String {
    let Some(goal) = goal else {
        return words_label(words);
    };
    ngettext("{count} / {goal} word", "{count} / {goal} words", goal)
        .replace("{count}", &grouped(words))
        .replace("{goal}", &grouped(goal.into()))
}

#[cfg(test)]
mod tests {
    use super::{script_length, text};

    #[test]
    fn a_screenplay_is_measured_in_pages_and_minutes() {
        assert_eq!(script_length(1), "1 page, 1 min");
        assert_eq!(script_length(8), "8 pages, 8 min");
    }

    #[test]
    fn the_words_stand_beside_the_goal() {
        assert_eq!(text(48_312, None), "48,312 words");
        assert_eq!(text(48_312, Some(80_000)), "48,312 / 80,000 words");
    }
}
