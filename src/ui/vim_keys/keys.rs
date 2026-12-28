//! Which keys of the keyboard are keys of Vim.

use gtk::gdk::{Key as Pressed, ModifierType};
use gtk::glib::translate::IntoGlib;
use stesura_core::vim::Key;

use super::super::page_keys::KeyPress;

/// The accents that wait for a letter on many keyboards, and the character that Vim
/// knows them by: in Normal mode there is no letter to wait for.
const DEAD_KEYS: [(Pressed, char); 5] = [
    (Pressed::dead_circumflex, '^'),
    (Pressed::dead_grave, '`'),
    (Pressed::dead_acute, '\''),
    (Pressed::dead_tilde, '~'),
    (Pressed::dead_diaeresis, '"'),
];

/// The key of Vim that `press` is; `None` for one that keeps its meaning in the
/// application: shortcuts, the selection with Shift and the arrows, Home and End.
pub(super) fn key_of(press: &KeyPress) -> Option<Key> {
    let elsewhere = ModifierType::ALT_MASK
        | ModifierType::SUPER_MASK
        | ModifierType::META_MASK
        | ModifierType::HYPER_MASK;
    if press.held.intersects(elsewhere) {
        return None;
    }
    let has_shift = press.held.contains(ModifierType::SHIFT_MASK);
    if press.held.contains(ModifierType::CONTROL_MASK) {
        return press
            .key
            .to_unicode()
            .map(|letter| letter.to_ascii_lowercase())
            .filter(|letter| !has_shift && matches!(letter, 'd' | 'u' | 'r'))
            .map(Key::Ctrl);
    }
    let arrow = |key| (!has_shift).then_some(key);
    match press.key {
        Pressed::Escape => Some(Key::Escape),
        Pressed::Left | Pressed::KP_Left => arrow(Key::Left),
        Pressed::Right | Pressed::KP_Right => arrow(Key::Right),
        Pressed::Up | Pressed::KP_Up => arrow(Key::Up),
        Pressed::Down | Pressed::KP_Down => arrow(Key::Down),
        Pressed::Return | Pressed::KP_Enter => Some(Key::Char('\n')),
        Pressed::BackSpace => Some(Key::Char('\u{8}')),
        Pressed::Delete | Pressed::KP_Delete => Some(Key::Char('x')),
        // No command of Vim, and in Normal mode it must not write one either.
        Pressed::Tab => Some(Key::Char('\t')),
        key => character(key).map(Key::Char),
    }
}

fn character(key: Pressed) -> Option<char> {
    let dead = DEAD_KEYS.iter().find(|(dead, _)| *dead == key);
    if let Some((_, character)) = dead {
        return Some(*character);
    }
    // Compose starts a character of the input method.
    let is_modifier = (0xfe00..=0xfeff).contains(&key.into_glib());
    key.to_unicode()
        .filter(|character| !character.is_control() && !is_modifier)
}

/// Whether `press` is a key of Vim that the window could take first for a shortcut.
pub(super) fn is_for_the_window(press: &KeyPress) -> bool {
    matches!(key_of(press), Some(Key::Ctrl(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Pressed, held: ModifierType) -> Option<Key> {
        key_of(&KeyPress { key, held })
    }

    const NONE: ModifierType = ModifierType::empty();

    #[test]
    fn letters_and_signs_are_the_characters_they_write() {
        assert_eq!(key(Pressed::w, NONE), Some(Key::Char('w')));
        let shift = ModifierType::SHIFT_MASK;
        assert_eq!(key(Pressed::G, shift), Some(Key::Char('G')));
        // AltGr gives the brackets of an Italian keyboard.
        assert_eq!(key(Pressed::bracketleft, NONE), Some(Key::Char('[')));
        assert_eq!(key(Pressed::dead_circumflex, NONE), Some(Key::Char('^')));
        assert_eq!(key(Pressed::KP_Enter, NONE), Some(Key::Char('\n')));
        assert_eq!(key(Pressed::Delete, NONE), Some(Key::Char('x')));
    }

    #[test]
    fn only_three_keys_with_ctrl_are_vims() {
        let ctrl = ModifierType::CONTROL_MASK;
        for (pressed, letter) in [(Pressed::d, 'd'), (Pressed::u, 'u'), (Pressed::R, 'r')] {
            assert_eq!(key(pressed, ctrl), Some(Key::Ctrl(letter)));
        }
        assert_eq!(key(Pressed::s, ctrl), None);
        assert_eq!(key(Pressed::u, ctrl | ModifierType::SHIFT_MASK), None);
        assert_eq!(key(Pressed::u, ctrl | ModifierType::ALT_MASK), None);
    }

    #[test]
    fn keys_that_select_or_scroll_stay_those_of_the_text() {
        assert_eq!(key(Pressed::Left, NONE), Some(Key::Left));
        assert_eq!(key(Pressed::Left, ModifierType::SHIFT_MASK), None);
        for other in [
            Pressed::Home,
            Pressed::Page_Down,
            Pressed::F6,
            Pressed::Shift_L,
            Pressed::Control_L,
            Pressed::Multi_key,
        ] {
            assert_eq!(key(other, NONE), None);
        }
        assert_eq!(key(Pressed::w, ModifierType::ALT_MASK), None);
    }
}
