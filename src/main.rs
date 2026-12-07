#[cfg(feature = "gui")]
mod ui;

#[cfg(feature = "gui")]
fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [] => ui::run(),
        [flag] if flag == "--smoke" => ui::smoke(),
        _ => Err("Usage: stesura [--smoke]".into()),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "gui"))]
fn main() {
    eprintln!("Stesura requires the GUI feature to run.");
}
