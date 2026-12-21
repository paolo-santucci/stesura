//! Command-line dispatcher for experiment (c).
//!
//! Exit codes: 64 for an unknown flag or a mode whose implementation is still a stub.

use std::process::ExitCode;

#[cfg(feature = "gui")]
mod checks;
#[cfg(feature = "gui")]
mod scripted_im;

const EXIT_USAGE: u8 = 64;

/// Modes accepted as the value of `--check`.
const CHECK_MODES: [&str; 3] = ["preedit", "surrounding", "dead-key"];

/// Opens the probe window on the real input method for the owner's IBus session.
#[cfg(feature = "gui")]
fn run_manual() -> ExitCode {
    use adw::prelude::*;
    use stesura_text_input_a11y_spike::widget::ProbeTextWidget;

    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.TextInputProbe")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(|app| {
        let probe = ProbeTextWidget::new(gtk::IMMulticontext::new().upcast_ref());
        probe.set_margin_top(12);
        probe.set_margin_bottom(12);
        probe.set_margin_start(12);
        probe.set_margin_end(12);
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&adw::HeaderBar::new());
        toolbar.set_content(Some(&probe));
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Text input probe")
            .default_width(480)
            .default_height(240)
            .content(&toolbar)
            .build();
        window.present();
        probe.grab_focus();
    });
    // The probe's own flags must not reach GTK's option parser.
    app.run_with_args::<&str>(&[]);
    ExitCode::SUCCESS
}

#[cfg(not(feature = "gui"))]
fn run_manual() -> ExitCode {
    eprintln!("--manual needs the `gui` feature");
    ExitCode::from(EXIT_USAGE)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--manual") => return run_manual(),
        Some("--check") => match args.get(1).map(String::as_str) {
            #[cfg(feature = "gui")]
            Some(mode) if CHECK_MODES.contains(&mode) => return checks::run(mode),
            _ => eprintln!("--check expects one of: {}", CHECK_MODES.join(", ")),
        },
        #[cfg(feature = "gui")]
        Some("--a11y-probe") => return checks::a11y::run(),
        Some(other) => eprintln!("unknown argument: {other}"),
        None => eprintln!("usage: --check <mode> | --a11y-probe | --manual"),
    }
    ExitCode::from(EXIT_USAGE)
}
