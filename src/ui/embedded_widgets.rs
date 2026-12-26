//! The widgets that stand in the text, and the deletion of the text they stand in.
//!
//! GTK takes such a widget off the page in the middle of a deletion. When the
//! pointer is over it, the state of the page changes at that moment, and the page
//! asks the buffer for its selection while the buffer is half changed: the
//! application crashes. Here the widgets leave before the deletion starts.

use gtk::prelude::*;

/// U+FFFC, which the buffer has in the place of each widget.
const WIDGET_CHARACTER: char = '\u{FFFC}';

/// Takes the widgets out of every range that `view`'s buffer is about to delete.
///
/// Connect it after the handlers that can refuse a deletion: a deletion they stop
/// never gets here, so its widgets stay.
pub(super) fn leave_before_deletion(view: &impl IsA<gtk::TextView>) {
    let weak = view.upcast_ref::<gtk::TextView>().downgrade();
    view.buffer()
        .connect_delete_range(move |buffer, start, end| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            let text = buffer.slice(start, end, true);
            for (offset, _) in (start.offset()..)
                .zip(text.chars())
                .filter(|(_, character)| *character == WIDGET_CHARACTER)
            {
                let anchor = buffer.iter_at_offset(offset).child_anchor();
                for widget in anchor.iter().flat_map(|anchor| anchor.widgets()) {
                    view.remove(&widget);
                }
            }
        });
}
