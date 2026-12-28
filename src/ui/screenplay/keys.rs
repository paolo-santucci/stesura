//! What the keys of typing do in a screenplay (SCR-02 to SCR-04).

use gtk::gdk::{Key, ModifierType};
use stesura_core::editing_session::EditingSession;
use stesura_core::manuscript::{BlockKind, BlockLayout, ParagraphStyle, Position, ScriptElement};

use super::Script;
use crate::ui::page_keys::KeyPress;

/// Does the work of `press`; `false` leaves it to the text.
pub(super) fn takes(script: &Script, press: &KeyPress) -> bool {
    let held = press.held & gtk::accelerator_get_default_mod_mask();
    let back = press.key == Key::ISO_Left_Tab || held == ModifierType::SHIFT_MASK;
    let is_tab = matches!(press.key, Key::Tab | Key::KP_Tab | Key::ISO_Left_Tab);
    if is_tab && (held.is_empty() || back) {
        // A typed page has no tabs: the key never writes one.
        tab(script, back);
        return true;
    }
    if !held.is_empty() || script.commands.has_selection() {
        return false;
    }
    match press.key {
        Key::Return | Key::KP_Enter | Key::ISO_Enter => enter(script),
        Key::BackSpace => script.commands.edit(EditingSession::script_backspace),
        Key::Right | Key::KP_Right => script.accept_ghost(),
        Key::Escape => script.refuse_ghost(),
        _ => false,
    }
}

/// Enter takes the words in grey. After a name it goes on to the speech at once.
fn enter(script: &Script) -> bool {
    let is_name = script.element.get() == Some(ScriptElement::Character);
    if script.accept_ghost() && !is_name {
        return true;
    }
    script.commands.edit(EditingSession::script_enter)
}

fn tab(script: &Script, back: bool) {
    if script.commands.has_selection() || (!back && script.accept_ghost()) {
        return;
    }
    if script.element.get().is_some_and(ScriptElement::is_title) {
        next_field(script, back);
        return;
    }
    let step = |session: &mut EditingSession, caret| session.script_tab(caret, back);
    script.commands.edit(step);
}

/// Goes to the end of the next line of the title page, or of the one before.
fn next_field(script: &Script, back: bool) {
    let Some(caret) = script.commands.caret() else {
        return;
    };
    let layout = script
        .commands
        .read(|session| session.manuscript().chapter_layout(caret.chapter));
    let Some(Ok(layout)) = layout else {
        return;
    };
    if let Some(offset) = field_beside(&layout.blocks, caret.offset, back) {
        script.commands.go_to(Position { offset, ..caret });
    }
}

/// Where the line of the title page after the one at `offset` ends, or the one before
/// it. After the last one it is the start of the first page.
fn field_beside(blocks: &[BlockLayout], offset: usize, back: bool) -> Option<usize> {
    let is_title = |block: &BlockLayout| matches!(block.kind, BlockKind::Paragraph(ParagraphStyle::Script(element)) if element.is_title());
    let own = blocks.iter().position(|block| offset <= block.range.end)?;
    let next = if back { own.checked_sub(1)? } else { own + 1 };
    let next = blocks.get(next)?;
    Some(if is_title(next) {
        next.range.end
    } else {
        next.range.start
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;
    use stesura_core::manuscript::TitleField;

    fn block(element: ScriptElement, range: Range<usize>) -> BlockLayout {
        BlockLayout {
            kind: BlockKind::Paragraph(ParagraphStyle::Script(element)),
            range,
            opens_section: false,
        }
    }

    #[test]
    fn tab_goes_through_the_title_page_to_the_first_line() {
        let blocks = [
            block(ScriptElement::Title(TitleField::Title), 0..5),
            block(ScriptElement::Title(TitleField::Author), 6..10),
            block(ScriptElement::Action, 11..20),
        ];
        assert_eq!(field_beside(&blocks, 0, false), Some(10));
        assert_eq!(field_beside(&blocks, 10, false), Some(11));
        assert_eq!(field_beside(&blocks, 7, true), Some(5));
        assert_eq!(field_beside(&blocks, 3, true), None);
    }
}
