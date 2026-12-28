//! Smoke scenario of Email Draft to Myself (EXP-07), with a portal of its own on the bus:
//! nothing leaves the test.
//!
//! Inside the Flatpak the bus lets nobody take the name of the portal, so only the dialog
//! is checked there. Nothing is printed: a failed check panics.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};

use super::continuous_editor::{
    act, action_enabled, assert_no_toolkit_warnings, settle, wait_until, Rig,
};
use super::export_pages::fill;
use super::output::{found, output};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const OBJECT: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = r#"<node><interface name="org.freedesktop.portal.Email">
<method name="ComposeEmail"><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/>
<arg type="o" direction="out"/></method></interface></node>"#;

/// Runs the scenario.
///
/// # Panics
/// On the first failed check, when GTK logged a warning, and without a compiler.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeEmailDraft")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    a_message_opens(&app);
    assert_no_toolkit_warnings();
}

/// What the portal was asked.
#[derive(Clone, Default)]
struct Asked {
    address: String,
    subject: String,
    body: String,
    attachment: PathBuf,
}

/// A portal that answers every request with the code in `answer`.
fn portal(answer: Rc<Cell<u32>>) -> Rc<RefCell<Vec<Asked>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>);
    let bus = bus.expect("the bus of the test");
    let node = gio::DBusNodeInfo::for_xml(INTERFACE).expect("the interface");
    let interface = node.lookup_interface("org.freedesktop.portal.Email");
    let interface = interface.expect("the interface");
    let own = Rc::clone(&asked);
    let object = bus.register_object(OBJECT, &interface);
    let object = object.method_call(move |bus, sender, _, _, _, arguments, invocation| {
        let options = glib::VariantDict::new(Some(&arguments.child_value(1)));
        let text = |key: &str| {
            options
                .lookup::<String>(key)
                .ok()
                .flatten()
                .unwrap_or_default()
        };
        let files = invocation.message().unix_fd_list().expect("the attachment");
        let file = files.peek_fds().first().copied().expect("the attachment");
        let attachment = fs::read_link(format!("/proc/self/fd/{file}")).expect("its path");
        own.borrow_mut().push(Asked {
            address: text("address"),
            subject: text("subject"),
            body: text("body"),
            attachment,
        });
        let sender = sender.expect("who asks");
        let name = sender.trim_start_matches(':').replace('.', "_");
        let path = format!("{OBJECT}/request/{name}/{}", text("handle_token"));
        let handle = glib::variant::ObjectPath::try_from(path.clone()).expect("a path");
        invocation.return_value(Some(&(handle,).to_variant()));
        let results = HashMap::<String, glib::Variant>::new();
        bus.emit_signal(
            Some(sender),
            &path,
            "org.freedesktop.portal.Request",
            "Response",
            Some(&(answer.get(), results).to_variant()),
        )
        .expect("the answer");
    });
    object.build().expect("the portal of the test");
    let is_ours = Rc::new(Cell::new(false));
    let found = Rc::clone(&is_ours);
    gio::bus_own_name_on_connection(
        &bus,
        PORTAL,
        gio::BusNameOwnerFlags::REPLACE,
        move |_, _| found.set(true),
        |_, _| {},
    );
    wait_until("the name of the portal", || is_ours.get());
    asked
}

/// The dialog says what the message has, remembers the address, and the message has the
/// PDF and the whole fingerprint. A desktop that cannot attach a file is no dead end.
fn a_message_opens(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let tools = output(&rig);
    let email = tools.email().expect("a compiler, and so the draft").clone();
    let open = || {
        act(&rig.window, "email-draft");
        settle();
        email.dialog().expect("the dialog")
    };
    let button = |dialog: &adw::Dialog| {
        let button = dialog.default_widget().and_downcast::<gtk::Button>();
        button.expect("Open Message")
    };

    let dialog = open();
    let address = found::<adw::EntryRow>(&dialog).remove(0);
    fill(&address, "anna");
    assert!(address.has_css_class("error") && !button(&dialog).is_sensitive());
    fill(&address, "anna@example.org");
    assert!(!address.has_css_class("error") && button(&dialog).is_sensitive());
    dialog.close();
    settle();
    assert!(email.dialog().is_none());
    let kept = || rig.state.library.publishing().expect("settings").draft_to;
    assert_eq!(kept(), None, "Cancel keeps nothing");
    if !Path::new("/.flatpak-info").exists() {
        let answer = Rc::new(Cell::new(0));
        let asked = portal(Rc::clone(&answer));
        let send = || {
            let dialog = open();
            fill(&found::<adw::EntryRow>(&dialog)[0], "anna@example.org");
            let count = asked.borrow().len();
            button(&dialog).emit_clicked();
            assert!(!action_enabled(&rig.window, "email-draft"), "one at a time");
            wait_until("the message", || asked.borrow().len() > count);
        };
        send();
        assert_eq!(kept().as_deref(), Some("anna@example.org"));
        let message = asked.borrow()[0].clone();
        assert_eq!(message.address, "anna@example.org");
        assert!(message.subject.starts_with("Il ponte, "));
        let longest = message.body.split_whitespace().map(str::len).max();
        assert_eq!(longest, Some(64), "the whole fingerprint: {}", message.body);
        let pdf = fs::read(&message.attachment).expect("the attachment stays");
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(!tools.export().parts().1.is_revealed());

        // The path that asks where to put the PDF belongs to the desktop, so only the
        // answer is looked at: the action is there again, and no failure is shown.
        answer.set(1);
        send();
        settle();
        assert!(action_enabled(&rig.window, "email-draft"));
    }
    assert!(found::<adw::ActionRow>(&open())
        .iter()
        .any(|row| row.title() == gettext("Fingerprint of the text (SHA-256)")));
    super::return_to_library(&rig.state);
    assert!(email.dialog().is_none(), "gone with the book");
    drop(editor);
    rig.finish();
}
