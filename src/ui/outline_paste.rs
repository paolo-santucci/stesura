//! Pasting a list on a view of the structure (OUT-09).
//!
//! The clipboard is read here and nowhere kept. A field that has the focus keeps
//! what is no list: prose pasted in a sketch stays prose, and only the command that
//! asks for cards makes one of each line.

use gtk::glib;
use gtk::prelude::*;
use stesura_core::pasted_outline::{OutlineEntry, PastedOutline};

use super::edit_bridge::sanitize_paste;

const HTML: &str = "text/html";
/// More than this is no outline, and reading it would take long.
const MOST_BYTES: usize = 4 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;

/// Reads the clipboard for a paste in `field`. A list of two items or more goes to
/// `take`; with `lines` so does any text, an item for each line. Anything else is
/// pasted in the field.
pub(super) fn paste(
    field: &impl IsA<gtk::Widget>,
    lines: bool,
    take: impl FnOnce(Vec<OutlineEntry>) + 'static,
) {
    let field = field.clone().upcast::<gtk::Widget>();
    let clipboard = field.clipboard();
    glib::spawn_future_local(async move {
        let outline = read(&clipboard).await;
        let is_taken = if lines {
            !outline.entries.is_empty()
        } else {
            outline.is_list && outline.entries.len() > 1
        };
        if is_taken {
            take(outline.entries);
        } else if !lines {
            // GTK has the paste of a text field as an action of it.
            let pasted = field.activate_action("clipboard.paste", None);
            pasted.expect("a text field can paste");
        }
    });
}

/// The clipboard as an outline: from its HTML when a list is in it, else from its
/// text. Empty when neither can be read.
async fn read(clipboard: &gtk::gdk::Clipboard) -> PastedOutline {
    if clipboard.formats().contain_mime_type(HTML) {
        let html = read_html(clipboard).await;
        let html = html.map(|html| sanitize_paste(&html).into_owned());
        let outline = html.as_deref().and_then(PastedOutline::from_html);
        if let Some(outline) = outline {
            return outline;
        }
    }
    let text = clipboard.read_text_future().await.ok().flatten();
    text.map(|text| PastedOutline::from_text(&sanitize_paste(&text)))
        .unwrap_or_default()
}

/// `None` when the program that owns the clipboard does not give it, or gives too
/// much: the plain text is asked for then.
async fn read_html(clipboard: &gtk::gdk::Clipboard) -> Option<String> {
    let priority = glib::Priority::DEFAULT;
    let (stream, _) = clipboard.read_future(&[HTML], priority).await.ok()?;
    let mut html = Vec::new();
    // To the end of the stream, which comes in pieces.
    loop {
        let bytes = stream.read_bytes_future(CHUNK, priority).await.ok()?;
        if bytes.is_empty() {
            return Some(String::from_utf8_lossy(&html).into_owned());
        }
        html.extend_from_slice(&bytes);
        if html.len() > MOST_BYTES {
            return None;
        }
    }
}
