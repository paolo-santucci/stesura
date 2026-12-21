mod ui;

use gettextrs::gettext;

fn main() -> std::process::ExitCode {
    // Must stay first: init calls setlocale, which is unsound once threads exist.
    if let Err(error) = ui::init() {
        eprintln!("{error}");
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [] => ui::run(),
        [flag] if flag == "--smoke" => ui::smoke(),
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
