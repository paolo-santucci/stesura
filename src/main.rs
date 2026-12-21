mod ui;

use gettextrs::gettext;
use std::path::Path;

fn main() -> std::process::ExitCode {
    // Must stay first: init calls setlocale, which is unsound once threads exist.
    let binding = ui::init().map(drop);
    if let Err(error) = &binding {
        eprintln!("{error}");
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [] => ui::run(),
        [flag] if flag == "--smoke" => ui::smoke(),
        [smoke, flag, language]
            if smoke == "--smoke" && flag == "--expect-locale" && language == "it" =>
        {
            ui::smoke().and_then(|()| ui::check_italian_locale(binding))
        }
        // An existing library directory gets the usage text and is not touched.
        [flag, library, report]
            if flag == "--keyboard-smoke" && Path::new(library).symlink_metadata().is_err() =>
        {
            ui::keyboard_smoke(Path::new(library), Path::new(report))
        }
        _ => Err(gettext("Usage: stesura [--smoke [--expect-locale it] | --keyboard-smoke LIBRARY-DIR REPORT-FILE]").into()),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
