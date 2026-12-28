//! A message for the mail application of the desktop, through its portal (EXP-07).
//!
//! The portal opens the message in the application that the author uses, with the file
//! attached. It never sends anything: that is up to the author, there. Outside the
//! portal nothing can attach a file, so there is only an address with a subject and a
//! text ([`mailto`]).

use std::cell::Cell;
use std::error::Error;
use std::fs::{File, OpenOptions};
use std::future::Future;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::rc::Rc;

use gtk::glib::variant::Handle;
use gtk::prelude::*;
use gtk::{gio, glib};

const BUS_NAME: &str = "org.freedesktop.portal.Desktop";
const OBJECT: &str = "/org/freedesktop/portal/desktop";
const EMAIL: &str = "org.freedesktop.portal.Email";
const REQUEST: &str = "org.freedesktop.portal.Request";
/// The portal answers when the message is open, for which an application may have to start.
const NO_TIMEOUT: i32 = i32::MAX;

/// A message as it opens, for the author to read and send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Message {
    pub(super) to: String,
    pub(super) subject: String,
    pub(super) body: String,
}

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opened {
    /// The message is open, or the author chose not to open it.
    Yes,
    /// The desktop has no portal for it, or no mail application that takes a file.
    No,
}

/// Opens `message` with `attachment` in the mail application.
pub(super) async fn compose(message: &Message, attachment: &Path) -> Opened {
    match request(message, attachment).await {
        // 0 is done, 1 is that the author closed the choice of the application.
        Ok(0 | 1) => Opened::Yes,
        Ok(_) => Opened::No,
        Err(error) => {
            // The words of the system, which hold nothing of the book.
            eprintln!("The portal for email: {error}");
            Opened::No
        }
    }
}

/// Asks the portal and waits for its answer.
async fn request(message: &Message, attachment: &Path) -> Result<u32, Box<dyn Error>> {
    let bus = gio::bus_get_future(gio::BusType::Session).await?;
    let files = gio::UnixFDList::new();
    let handle = files.append(path_only(attachment)?)?;

    // The path of the answer is known before the question, so none can be missed.
    let token = format!("stesura{}", glib::random_int());
    let sender = bus.unique_name().ok_or("no name on the bus")?;
    let sender = sender.trim_start_matches(':').replace('.', "_");
    let answer = format!("{OBJECT}/request/{sender}/{token}");

    let options = glib::VariantDict::new(None);
    options.insert("handle_token", token.as_str());
    options.insert("address", message.to.as_str());
    options.insert("subject", message.subject.as_str());
    options.insert("body", message.body.as_str());
    options.insert_value("attachment_fds", &[Handle(handle)].to_variant());
    // No window is named: the portal places its own.
    let arguments = glib::Variant::tuple_from_iter(["".to_variant(), options.end()]);
    Ok(ask(&bus, &answer, &arguments, &files).await?)
}

/// Calls the portal, and ends with the code that it signals at the path `answer`.
fn ask(
    bus: &gio::DBusConnection,
    answer: &str,
    arguments: &glib::Variant,
    files: &gio::UnixFDList,
) -> impl Future<Output = Result<u32, glib::Error>> {
    let (answer, arguments, files) = (answer.to_owned(), arguments.clone(), files.clone());
    gio::GioFuture::new(bus, move |bus, cancellable, send| {
        // Taken by the first of the two that ends the wait: the signal, or a call that
        // fails. The subscription goes with it.
        let waiting = Rc::new(Cell::new(None));
        let signalled = Rc::clone(&waiting);
        let subscription = bus.subscribe_to_signal(
            Some(BUS_NAME),
            Some(REQUEST),
            Some("Response"),
            Some(&answer),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                let code = signal.parameters.try_child_value(0);
                let code = code.and_then(|code| code.get::<u32>());
                end(&signalled, Ok(code.unwrap_or(u32::MAX)));
            },
        );
        waiting.set(Some((send, subscription)));
        bus.call_with_unix_fd_list(
            Some(BUS_NAME),
            OBJECT,
            EMAIL,
            "ComposeEmail",
            Some(&arguments),
            None,
            gio::DBusCallFlags::NONE,
            NO_TIMEOUT,
            Some(&files),
            Some(cancellable),
            move |called| {
                if let Err(error) = called {
                    end(&waiting, Err(error));
                }
            },
        );
    })
}

/// What waits for the portal: where its answer goes, and the signal that brings it.
type Waiting = Cell<
    Option<(
        gio::GioFutureResult<Result<u32, glib::Error>>,
        gio::SignalSubscription,
    )>,
>;

fn end(waiting: &Waiting, result: Result<u32, glib::Error>) {
    if let Some((send, _subscription)) = waiting.take() {
        send.resolve(result);
    }
}

/// `path` as the portal takes it: a file that is named and not open for reading.
fn path_only(path: &Path) -> io::Result<OwnedFd> {
    let file: File = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_CLOEXEC)
        .open(path)?;
    Ok(file.into())
}

/// `message` as an address that a mail application opens, without its attachment.
pub(super) fn mailto(message: &Message) -> String {
    let escape = |text: &str| glib::Uri::escape_string(text, None::<&str>, false);
    format!(
        "mailto:{}?subject={}&body={}",
        glib::Uri::escape_string(&message.to, Some("@"), false),
        escape(&message.subject),
        // The standard wants both characters at the end of a line.
        escape(&message.body.replace('\n', "\r\n")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_holds_every_character_of_the_message() {
        let message = Message {
            to: "anna+libri@example.org".to_owned(),
            subject: "Il ponte & l'acqua?".to_owned(),
            body: "Città\n100 %".to_owned(),
        };
        assert_eq!(
            mailto(&message),
            "mailto:anna%2Blibri@example.org?subject=Il%20ponte%20%26%20l%27acqua%3F&\
             body=Citt%C3%A0%0D%0A100%20%25"
        );
    }
}
