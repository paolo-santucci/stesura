//! Which part of Stesura a key goes to first (requirement MOD-07).
//!
//! The order is written here once, so that no module has to know another one: a
//! module takes a key or lets it go on, and never asks who comes next.

/// The parts a key passes through, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// A composition of the input method takes every key until it ends.
    InputMethod,
    /// Esc, while a voice reads the text aloud.
    ReadAloud,
    /// The Vim keys, which take every key but in insert mode.
    Vim,
    /// The block of the caret: a LitRPG box, a line of a screenplay.
    Block,
    /// The style of the paragraph: poetry, flush.
    ParagraphStyle,
    /// Enter once, twice and three times.
    Enter,
}

/// A part that may take a key. `None` lets the key go on.
pub type Handler<'a, K, T> = Box<dyn FnMut(&K) -> Option<T> + 'a>;

/// Offers `key` to `handlers` in the order of their stages, and returns the first
/// answer with the stage that gave it. `None` when all let it go: it is typing.
///
/// The handlers can come in any order. Those of one stage are asked in the order
/// given; they stand for blocks a caret is never in at the same time. A feature that
/// is off gives no handler.
pub fn offer<K, T>(key: &K, mut handlers: Vec<(Stage, Handler<'_, K, T>)>) -> Option<(Stage, T)> {
    handlers.sort_by_key(|(stage, _)| *stage);
    handlers
        .iter_mut()
        .find_map(|(stage, handler)| Some((*stage, handler(key)?)))
}

#[cfg(all(test, feature = "vim-keys"))]
mod combinations;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_key_goes_through_the_stages_in_order_until_one_takes_it() {
        use Stage::*;
        let asked = RefCell::new(Vec::new());
        let taker = |stage, takes: bool| {
            let asked = &asked;
            let handler: Handler<'_, char, char> = Box::new(move |key| {
                asked.borrow_mut().push(stage);
                takes.then_some(*key)
            });
            (stage, handler)
        };
        let all = |taking| {
            let stages = [Enter, Block, InputMethod, ParagraphStyle, Vim];
            stages.map(|stage| taker(stage, stage == taking)).into()
        };
        assert_eq!(
            offer(&'k', all(ParagraphStyle)),
            Some((ParagraphStyle, 'k'))
        );
        assert_eq!(asked.take(), [InputMethod, Vim, Block, ParagraphStyle]);
        assert_eq!(offer(&'k', all(InputMethod)), Some((InputMethod, 'k')));
        assert_eq!(asked.take(), [InputMethod]);
        assert_eq!(
            offer(&'k', vec![taker(Enter, false), taker(Vim, false)]),
            None
        );
        assert_eq!(asked.take(), [Vim, Enter]);
    }
}
