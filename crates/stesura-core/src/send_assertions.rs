//! Compile-time proof that the types the off-thread flush will move are `Send`.
//!
//! The flush worker takes ownership of an `OpenedBook`, a `Manuscript` and a
//! `Library`; if one of them stops being `Send`, the build fails here and
//! names the type. The helper is checked by a doctest that must be rejected for
//! a non-`Send` type.
//!
//! ```compile_fail
//! fn assert_send<T: Send>() {}
//! assert_send::<std::rc::Rc<()>>();
//! ```

use crate::manuscript::Manuscript;
use crate::storage::{Library, OpenedBook};

const fn assert_send<T: Send>() {}

const _: () = {
    assert_send::<OpenedBook>();
    assert_send::<Manuscript>();
    assert_send::<Library>();
};
