mod process_end;
mod ui;

use ui::LaunchOptions;

fn main() {
    // `run` has dropped all it opened, so every book is written by now.
    process_end::end(run())
}

/// Does what the command line asks for, and answers whether it was done.
fn run() -> bool {
    // Must stay first: init calls setlocale, which is unsound once threads exist.
    let binding = ui::init().map(drop);
    if let Err(error) = &binding {
        eprintln!("{error}");
    }
    // A command line that is not accepted gets the usage text, and nothing is
    // created, read or written (FR-73).
    let args: Vec<String> = std::env::args().collect();
    let Ok(options) = ui::parse_launch(&args) else {
        eprintln!("{}", ui::usage_text());
        return false;
    };
    let result = match options {
        LaunchOptions::Default => ui::run(None),
        LaunchOptions::LibraryDir(directory) => ui::run(Some(directory)),
        LaunchOptions::Smoke {
            expect_italian: false,
        } => ui::smoke(),
        LaunchOptions::Smoke {
            expect_italian: true,
        } => ui::smoke().and_then(|()| ui::check_italian_locale(binding)),
        LaunchOptions::CheckLibraryFolder(folder) => ui::check_library_folder(&folder),
        LaunchOptions::KeyboardSmoke { library, report } => ui::keyboard_smoke(&library, &report),
        #[cfg(feature = "fixture")]
        LaunchOptions::MeasureEditor { fixture, report } => {
            return ui::measure_editor(&fixture, &report) == std::process::ExitCode::SUCCESS;
        }
    };
    if let Err(error) = &result {
        eprintln!("{error}");
    }
    result.is_ok()
}
