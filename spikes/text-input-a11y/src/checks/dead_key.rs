//! `--check dead-key`: the real-input-method part of criterion C-PREEDIT (FR-23).
//!
//! A real `GtkIMMulticontext` is forced onto the `gtk-im-context-simple` module, and `xdotool`
//! types the dead grave accent then "e" into the focused probe widget under Xvfb. The widget must
//! receive "è" through `commit` exactly once. This proves the in-widget preedit and commit path
//! with GTK's own compose engine; it says nothing about IBus or Wayland (NFR-05).

use std::cell::Cell;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use stesura_text_input_a11y_spike::widget::ProbeTextWidget;

use super::{pump_until, Metric, Record};

const WINDOW_TITLE: &str = "Stesura dead-key probe";
/// X11 instance name (`WM_CLASS`) of the probe window; `xdotool` here cannot match GTK 4 titles.
const WINDOW_CLASSNAME: &str = "stesura-dead-key-probe";
const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// Time allowed for the compose sequence to reach the widget after `xdotool` exits.
const SETTLE_TIMEOUT: Duration = Duration::from_secs(1);

/// Must run before `gtk::init`: the module is read once, when the first context is created.
pub fn select_simple_im_module() {
    gtk::glib::set_prgname(Some(WINDOW_CLASSNAME));
    std::env::set_var("GTK_IM_MODULE", "gtk-im-context-simple");
}

/// Runs `xdotool` with `args` while the main loop keeps running; `true` when it exited 0.
fn xdotool(args: &[&str]) -> bool {
    let Ok(mut child) = Command::new("xdotool")
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let mut status = None;
    pump_until(STEP_TIMEOUT, || {
        status = child.try_wait().ok().flatten();
        status.is_some()
    });
    if status.is_none() {
        // xdotool did not finish in time: stop the process this function started.
        let _ = child.kill();
        let _ = child.wait();
    }
    status.is_some_and(|s| s.success())
}

fn failure(detail: &str) -> Vec<Record> {
    vec![Record {
        criterion: "C-PREEDIT",
        pass: false,
        metrics: vec![
            ("dead_key_text_is_e_grave", Metric::Bool(false)),
            ("commit_count", Metric::Count(0)),
        ],
        detail: detail.into(),
    }]
}

pub fn run() -> Vec<Record> {
    let im = gtk::IMMulticontext::new();
    let widget = ProbeTextWidget::new(im.upcast_ref());
    let commits = Rc::new(Cell::new(0u32));
    im.connect_commit({
        let commits = Rc::clone(&commits);
        move |_, _| commits.set(commits.get() + 1)
    });
    let window = gtk::Window::builder()
        .title(WINDOW_TITLE)
        .default_width(320)
        .default_height(120)
        .child(&widget)
        .build();
    window.present();
    widget.grab_focus();
    if !pump_until(STEP_TIMEOUT, || widget.is_mapped()) {
        window.destroy();
        return failure("probe widget was never mapped");
    }

    // Xvfb has no window manager, so the X input focus is given to the window explicitly.
    let focus_requested = xdotool(&[
        "search",
        "--onlyvisible",
        "--classname",
        WINDOW_CLASSNAME,
        "windowfocus",
    ]);
    let focused = focus_requested && pump_until(STEP_TIMEOUT, || widget.has_focus());
    let typed = focused && xdotool(&["key", "--delay", "50", "dead_grave", "e"]);
    pump_until(SETTLE_TIMEOUT, || widget.text() == "è");
    let text = widget.text();
    let commit_count = commits.get();
    window.destroy();

    let pass = typed && text == "è" && commit_count == 1;
    vec![Record {
        criterion: "C-PREEDIT",
        pass,
        metrics: vec![
            ("dead_key_text_is_e_grave", Metric::Bool(text == "è")),
            ("commit_count", Metric::Count(commit_count)),
        ],
        detail: if typed {
            "gtk-im-context-simple via xdotool under Xvfb; not IBus evidence".into()
        } else {
            "xdotool could not focus the window or type the keys".into()
        },
    }]
}
