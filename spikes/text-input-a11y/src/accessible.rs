//! Accessible text of the probe widget (FR-25, NFR-04): `gtk::AccessibleText` over the model.
//!
//! All offsets are Unicode scalar values (what GTK calls characters), never UTF-8 bytes. The
//! contents are derived from the committed model only, so a preedit being composed is never
//! visible to assistive technologies. Every model change is published to GTK in the same call
//! that made it (see [`ProbeTextWidget::notify_accessible_text`]), before control returns to
//! the main loop.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{AccessibleTextContentChange, AccessibleTextGranularity, AccessibleTextRange};

use crate::text_model::{byte_to_scalar, TextModel};
use crate::widget::{imp, ProbeTextWidget};

/// Text, caret and selection anchor of the model, all in scalar offsets.
pub(crate) type Snapshot = (String, usize, usize);

/// A notification sent (or, in a test, recorded) for one model change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yEvent {
    /// Scalars `start..end` of the previous text were removed.
    ContentsRemoved {
        start: u32,
        end: u32,
    },
    /// Scalars `start..end` of the new text were inserted.
    ContentsInserted {
        start: u32,
        end: u32,
    },
    CaretMoved,
    SelectionBoundMoved,
}

/// What was last published to GTK, and optionally a log of the notifications sent.
#[derive(Default)]
pub(crate) struct Published {
    snapshot: Snapshot,
    log: Option<Vec<A11yEvent>>,
}

/// Granularity classes the probe distinguishes; sentence and paragraph map to a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitKind {
    Character,
    Word,
    Line,
}

impl From<AccessibleTextGranularity> for UnitKind {
    fn from(granularity: AccessibleTextGranularity) -> Self {
        match granularity {
            AccessibleTextGranularity::Character => Self::Character,
            AccessibleTextGranularity::Word => Self::Word,
            _ => Self::Line,
        }
    }
}

fn snapshot_of(model: &TextModel) -> Snapshot {
    let (text, caret_byte, anchor_byte) = model.surrounding();
    let caret = byte_to_scalar(&text, caret_byte).expect("model caret is on a boundary");
    let anchor = byte_to_scalar(&text, anchor_byte).expect("model anchor is on a boundary");
    (text, caret, anchor)
}

/// Notifications that bring a client from `old` to `new`.
///
/// The text change is the span between the longest common prefix and suffix, reported as one
/// removal followed by one insertion; caret and anchor follow when their value changed.
fn diff_events(old: &Snapshot, new: &Snapshot) -> Vec<A11yEvent> {
    let old_chars: Vec<char> = old.0.chars().collect();
    let new_chars: Vec<char> = new.0.chars().collect();
    let prefix = old_chars
        .iter()
        .zip(&new_chars)
        .take_while(|(a, b)| a == b)
        .count();
    // The suffix may not overlap the prefix in either text, or "aa" -> "a" would shrink twice.
    let room = old_chars.len().min(new_chars.len()) - prefix;
    let suffix = old_chars
        .iter()
        .rev()
        .zip(new_chars.iter().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    let old_end = old_chars.len() - suffix;
    let new_end = new_chars.len() - suffix;

    let mut events = Vec::new();
    if old_end > prefix {
        events.push(A11yEvent::ContentsRemoved {
            start: prefix as u32,
            end: old_end as u32,
        });
    }
    if new_end > prefix {
        events.push(A11yEvent::ContentsInserted {
            start: prefix as u32,
            end: new_end as u32,
        });
    }
    if old.1 != new.1 {
        events.push(A11yEvent::CaretMoved);
    }
    if old.2 != new.2 {
        events.push(A11yEvent::SelectionBoundMoved);
    }
    events
}

/// Scalar range `(start, end)` of the unit of `kind` around `offset`.
///
/// An offset at or beyond the end yields the empty range at the end. A word is a maximal run
/// of whitespace or of non-whitespace (an approximation of UAX #29: the probe needs offsets,
/// not linguistic segmentation). A line runs from after the previous `\n` to and including
/// the next one.
fn unit_range(chars: &[char], offset: usize, kind: UnitKind) -> (usize, usize) {
    let len = chars.len();
    if offset >= len {
        return (len, len);
    }
    match kind {
        UnitKind::Character => (offset, offset + 1),
        UnitKind::Word => {
            let class = chars[offset].is_whitespace();
            // Walk outwards from `offset` while the character stays in the same class.
            let start = chars[..offset]
                .iter()
                .rposition(|c| c.is_whitespace() != class)
                .map_or(0, |i| i + 1);
            let end = chars[offset..]
                .iter()
                .position(|c| c.is_whitespace() != class)
                .map_or(len, |i| offset + i);
            (start, end)
        }
        UnitKind::Line => {
            let start = chars[..offset]
                .iter()
                .rposition(|c| *c == '\n')
                .map_or(0, |i| i + 1);
            let end = chars[offset..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(len, |i| offset + i + 1);
            (start, end)
        }
    }
}

/// UTF-8 bytes of `text` with the trailing NUL that GTK documents for accessible contents.
fn nul_terminated(text: &str) -> glib::Bytes {
    let mut data = Vec::with_capacity(text.len() + 1);
    data.extend_from_slice(text.as_bytes());
    data.push(0);
    glib::Bytes::from_owned(data)
}

impl gtk::subclass::accessible_text::AccessibleTextImpl for imp::ProbeTextWidget {
    /// `end` may be `u32::MAX` for "to the end"; an inverted or starting-beyond-the-end range is refused.
    fn contents(&self, start: u32, end: u32) -> Option<glib::Bytes> {
        let model = self.model.borrow();
        let end = (end as usize).min(model.len());
        let start = start as usize;
        if start > end {
            return None;
        }
        Some(nul_terminated(model.slice(start, end)))
    }

    fn contents_at(
        &self,
        offset: u32,
        granularity: AccessibleTextGranularity,
    ) -> Option<(u32, u32, glib::Bytes)> {
        let model = self.model.borrow();
        let offset = offset as usize;
        if offset > model.len() {
            return None;
        }
        let chars: Vec<char> = model.slice(0, model.len()).chars().collect();
        let (start, end) = unit_range(&chars, offset, granularity.into());
        Some((
            start as u32,
            end as u32,
            nul_terminated(model.slice(start, end)),
        ))
    }

    fn caret_position(&self) -> u32 {
        snapshot_of(&self.model.borrow()).1 as u32
    }

    /// One range from the lower to the higher of caret and anchor; none when they coincide.
    fn selection(&self) -> Vec<AccessibleTextRange> {
        let (_, caret, anchor) = snapshot_of(&self.model.borrow());
        if caret == anchor {
            return Vec::new();
        }
        vec![AccessibleTextRange::new(
            caret.min(anchor),
            caret.abs_diff(anchor),
        )]
    }

    /// The probe styles nothing, but must not say so with an empty list: gtk4-rs 0.11.5 then
    /// passes null name and value arrays, which GTK dereferences.
    fn default_attributes(&self) -> Vec<(glib::GString, glib::GString)> {
        vec![("style".into(), "normal".into())]
    }

    /// One run over the whole text, for the same reason as `default_attributes`.
    fn attributes(&self, _offset: u32) -> Vec<(AccessibleTextRange, glib::GString, glib::GString)> {
        let whole = AccessibleTextRange::new(0, self.model.borrow().len());
        vec![(whole, "style".into(), "normal".into())]
    }

    // The probe has no geometry and moves nothing on request. Each of these must still be
    // answered: the binding's default calls a missing parent implementation and aborts.
    fn extents(&self, _start: u32, _end: u32) -> Option<gtk::graphene::Rect> {
        None
    }

    fn offset(&self, _point: &gtk::graphene::Point) -> Option<u32> {
        None
    }

    fn set_caret_position(&self, _position: u32) -> bool {
        false
    }

    fn set_selection(&self, _selection: usize, _range: AccessibleTextRange) -> bool {
        false
    }
}

impl ProbeTextWidget {
    /// Publishes what changed since the last call to GTK's accessibility layer.
    ///
    /// Call after every model change, synchronously: the notifications are emitted before
    /// control returns to the main loop. Preedit changes alone publish nothing.
    pub(crate) fn notify_accessible_text(&self) {
        let now = snapshot_of(&self.imp().model.borrow());
        let mut published = self.imp().published.borrow_mut();
        let events = diff_events(&published.snapshot, &now);
        published.snapshot = now;
        if let Some(log) = published.log.as_mut() {
            log.extend(&events);
        }
        drop(published);
        for event in events {
            match event {
                A11yEvent::ContentsRemoved { start, end } => {
                    self.update_contents(AccessibleTextContentChange::Remove, start, end)
                }
                A11yEvent::ContentsInserted { start, end } => {
                    self.update_contents(AccessibleTextContentChange::Insert, start, end)
                }
                A11yEvent::CaretMoved => self.update_caret_position(),
                A11yEvent::SelectionBoundMoved => self.update_selection_bound(),
            }
        }
    }

    /// Starts recording every notification sent from now on (tests and the probe).
    pub fn record_accessible_events(&self) {
        self.imp().published.borrow_mut().log = Some(Vec::new());
    }

    /// The notifications recorded since the last call; empty when recording is off.
    pub fn take_accessible_events(&self) -> Vec<A11yEvent> {
        let mut published = self.imp().published.borrow_mut();
        published
            .log
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Moves caret and anchor to scalar `offset`; `false` (nothing changes) beyond the text.
    pub fn move_caret_to(&self, offset: usize) -> bool {
        let moved = self
            .imp()
            .model
            .borrow_mut()
            .set_caret(offset, false)
            .is_ok();
        self.queue_draw();
        self.notify_accessible_text();
        moved
    }

    /// Moves the caret to scalar `offset` keeping the anchor, so a selection appears.
    ///
    /// Returns `false` (nothing changes) when `offset` is beyond the text.
    pub fn extend_selection_to(&self, offset: usize) -> bool {
        let moved = self
            .imp()
            .model
            .borrow_mut()
            .set_caret(offset, true)
            .is_ok();
        self.queue_draw();
        self.notify_accessible_text();
        moved
    }

    /// Caret, in scalar offsets.
    pub fn caret_offset(&self) -> usize {
        snapshot_of(&self.imp().model.borrow()).1
    }

    /// Length of the committed text in scalar offsets; preedit excluded.
    pub fn text_length(&self) -> usize {
        self.imp().model.borrow().len()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gtk::{pango, subclass::accessible_text::AccessibleTextImpl};

    /// Input method whose preedit is scripted; it never commits anything by itself.
    mod fake {
        use super::*;
        use std::cell::RefCell;

        mod imp {
            use super::*;

            #[derive(Default)]
            pub struct PreeditIm {
                pub preedit: RefCell<String>,
            }

            #[glib::object_subclass]
            impl ObjectSubclass for PreeditIm {
                const NAME: &'static str = "StesuraProbeA11yFakeIm";
                type Type = super::PreeditIm;
                type ParentType = gtk::IMContext;
            }

            impl ObjectImpl for PreeditIm {}

            impl IMContextImpl for PreeditIm {
                fn preedit_string(&self) -> (glib::GString, pango::AttrList, i32) {
                    let text = self.preedit.borrow().clone();
                    let cursor = text.chars().count() as i32;
                    (text.into(), pango::AttrList::new(), cursor)
                }
            }
        }

        glib::wrapper! {
            pub struct PreeditIm(ObjectSubclass<imp::PreeditIm>) @extends gtk::IMContext;
        }

        impl PreeditIm {
            pub fn new() -> Self {
                glib::Object::new()
            }

            pub fn compose(&self, text: &str) {
                self.imp().preedit.replace(text.to_owned());
                self.emit_by_name::<()>("preedit-changed", &[]);
            }
        }
    }

    const FIXTURE: &str = "aè e\u{301}🌱b";
    const FIXTURE_LEN: u32 = 7;

    fn text_of(bytes: Option<glib::Bytes>) -> String {
        let bytes = bytes.expect("contents are available");
        let data: &[u8] = &bytes;
        assert_eq!(
            data.last(),
            Some(&0),
            "GTK requires NUL-terminated contents"
        );
        String::from_utf8(data[..data.len() - 1].to_vec()).expect("contents are UTF-8")
    }

    fn widget_with(text: &str, caret: usize) -> ProbeTextWidget {
        let widget = ProbeTextWidget::new(gtk::IMContextSimple::new().upcast_ref());
        widget.load(text, caret);
        widget
    }

    fn empty_model_reports_empty_text_and_caret_zero() {
        let widget = widget_with("", 0);
        assert_eq!(text_of(widget.imp().contents(0, u32::MAX)), "");
        assert_eq!(widget.imp().caret_position(), 0);
        assert!(widget.imp().selection().is_empty());
    }

    /// GTK reads the name and value arrays even when there are none, and gtk4-rs passes null
    /// for an empty list, so an empty answer crashes the application under a screen reader.
    fn attributes_are_never_empty() {
        for text in ["", FIXTURE] {
            let widget = widget_with(text, 0);
            assert!(!widget.imp().attributes(0).is_empty());
            assert!(!widget.imp().default_attributes().is_empty());
        }
    }

    /// The binding's defaults call a parent implementation that does not exist and abort.
    fn unsupported_calls_are_declined() {
        let widget = widget_with(FIXTURE, 0);
        let imp = widget.imp();
        assert!(imp.extents(0, 1).is_none());
        assert!(imp.offset(&gtk::graphene::Point::new(0.0, 0.0)).is_none());
        assert!(!imp.set_caret_position(1));
        assert!(!imp.set_selection(0, AccessibleTextRange::new(0, 1)));
    }

    fn contents_follow_character_offsets_at_twelve_ranges() {
        let widget = widget_with(FIXTURE, 0);
        let chars: Vec<char> = FIXTURE.chars().collect();
        let ranges: [(u32, u32); 12] = [
            (0, 0),
            (0, 1),
            (0, 2),
            (1, 2),
            (2, 4),
            (3, 5),
            (3, 6),
            (4, 6),
            (5, 6),
            (5, 7),
            (0, 7),
            (6, 7),
        ];
        for (start, end) in ranges {
            let want: String = chars[start as usize..end as usize].iter().collect();
            assert_eq!(
                text_of(widget.imp().contents(start, end)),
                want,
                "{start}..{end}"
            );
        }
        assert_eq!(text_of(widget.imp().contents(0, u32::MAX)), FIXTURE);
        assert_eq!(text_of(widget.imp().contents(5, 99)), "🌱b");
        assert_eq!(
            widget.imp().contents(6, 2),
            None,
            "inverted range is refused"
        );
        assert_eq!(FIXTURE.chars().count() as u32, FIXTURE_LEN);
    }

    fn caret_and_selection_are_scalar_offsets() {
        let widget = widget_with(FIXTURE, 6);
        assert_eq!(widget.imp().caret_position(), 6);
        assert!(widget.imp().selection().is_empty());
        widget.extend_selection_to(2);
        let ranges = widget.imp().selection();
        assert_eq!(ranges.len(), 1);
        assert_eq!((ranges[0].start(), ranges[0].length()), (2, 4));
    }

    fn contents_at_returns_the_unit_around_the_offset() {
        let widget = widget_with(FIXTURE, 0);
        let (start, end, bytes) = widget
            .imp()
            .contents_at(4, AccessibleTextGranularity::Character)
            .expect("character at 4");
        assert_eq!(
            (start, end, text_of(Some(bytes)).as_str()),
            (4, 5, "\u{301}")
        );
        let (start, end, bytes) = widget
            .imp()
            .contents_at(1, AccessibleTextGranularity::Word)
            .expect("word at 1");
        assert_eq!((start, end, text_of(Some(bytes)).as_str()), (0, 2, "aè"));
        let (start, end, _) = widget
            .imp()
            .contents_at(3, AccessibleTextGranularity::Line)
            .expect("line");
        assert_eq!((start, end), (0, FIXTURE_LEN));
    }

    fn preedit_never_reaches_accessible_contents() {
        let im = fake::PreeditIm::new();
        let widget = ProbeTextWidget::new(im.upcast_ref());
        widget.load("ab", 1);
        im.compose("ni");
        assert_eq!(widget.preedit().as_deref(), Some("ni"));
        assert_eq!(text_of(widget.imp().contents(0, u32::MAX)), "ab");
        assert_eq!(widget.imp().caret_position(), 1);
    }

    fn every_model_change_notifies_in_the_same_call() {
        let im = fake::PreeditIm::new();
        let widget = ProbeTextWidget::new(im.upcast_ref());
        widget.load("ab", 2);
        widget.record_accessible_events();
        im.emit_by_name::<()>("commit", &[&"ñ"]);
        assert_eq!(
            widget.take_accessible_events(),
            vec![
                A11yEvent::ContentsInserted { start: 2, end: 3 },
                A11yEvent::CaretMoved,
                A11yEvent::SelectionBoundMoved,
            ]
        );
        widget.place_caret_at_byte(0);
        assert_eq!(
            widget.take_accessible_events(),
            vec![A11yEvent::CaretMoved, A11yEvent::SelectionBoundMoved]
        );
        im.emit_by_name::<bool>("delete-surrounding", &[&0i32, &9i32]);
        assert_eq!(
            widget.take_accessible_events(),
            vec![A11yEvent::ContentsRemoved { start: 0, end: 3 }]
        );
        im.emit_by_name::<bool>("delete-surrounding", &[&0i32, &1i32]);
        assert!(
            widget.take_accessible_events().is_empty(),
            "nothing deleted, nothing notified"
        );
        im.compose("x");
        assert!(
            widget.take_accessible_events().is_empty(),
            "preedit is not accessible text"
        );
    }

    /// Runs from the single GTK test in `widget`: GTK needs one display-owning thread.
    pub(crate) fn scenarios() {
        empty_model_reports_empty_text_and_caret_zero();
        attributes_are_never_empty();
        unsupported_calls_are_declined();
        contents_follow_character_offsets_at_twelve_ranges();
        caret_and_selection_are_scalar_offsets();
        contents_at_returns_the_unit_around_the_offset();
        preedit_never_reaches_accessible_contents();
        every_model_change_notifies_in_the_same_call();
    }

    #[test]
    fn diff_reports_removed_then_inserted_ranges() {
        let old = ("aè🌱b".to_string(), 3, 3);
        assert_eq!(
            diff_events(&old, &("aè🌱b".to_string(), 3, 3)),
            Vec::<A11yEvent>::new()
        );
        assert_eq!(
            diff_events(&old, &("aèb".to_string(), 2, 2)),
            vec![
                A11yEvent::ContentsRemoved { start: 2, end: 3 },
                A11yEvent::CaretMoved,
                A11yEvent::SelectionBoundMoved,
            ]
        );
        assert_eq!(
            diff_events(&("x".to_string(), 1, 1), &("xe\u{301}".to_string(), 3, 3))[0],
            A11yEvent::ContentsInserted { start: 1, end: 3 }
        );
    }

    #[test]
    fn word_range_splits_on_whitespace_and_clamps() {
        let chars: Vec<char> = "ab cd".chars().collect();
        assert_eq!(unit_range(&chars, 4, UnitKind::Word), (3, 5));
        assert_eq!(unit_range(&chars, 2, UnitKind::Word), (2, 3));
        assert_eq!(unit_range(&chars, 9, UnitKind::Character), (5, 5));
    }
}
