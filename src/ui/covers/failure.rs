//! What the author reads when no cover was painted.

use gettextrs::gettext;
use stesura_core::cover_painting::PaintingError;

/// One line for a toast. The words of the service are not in it: they can quote a key.
pub(super) fn text(error: PaintingError) -> String {
    match error {
        PaintingError::Offline => {
            gettext("OpenAI cannot be reached. Check the connection and try again")
        }
        PaintingError::Key => gettext("OpenAI does not accept this key"),
        PaintingError::NotAllowed => {
            gettext("OpenAI does not let this account paint pictures. Its settings say why")
        }
        PaintingError::NoCredit => gettext("Your OpenAI account has no credit left"),
        PaintingError::Busy => gettext("OpenAI is busy. Try again in a few minutes"),
        PaintingError::Refused => gettext("OpenAI declined to paint this story"),
        PaintingError::Model | PaintingError::Service | PaintingError::Answer => {
            gettext("OpenAI could not paint the cover. Try again later")
        }
    }
}
