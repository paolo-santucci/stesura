use std::{env, fs, path::Path, process::ExitCode};

use stesura_pagination_spike::{publication, sample};

#[cfg(feature = "gui")]
mod ui;
#[cfg(feature = "gui")]
mod geometry;
#[cfg(feature = "gui")]
mod line_probe;
#[cfg(feature = "gui")]
mod surface;
#[cfg(feature = "gui")]
mod line_benchmark;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [flag, input, output] if flag == "--export" => {
            publication::export_pdf(&fs::read_to_string(input)?, Path::new(output))?;
        }
        [flag, output] if flag == "--generate-large" => {
            use std::io::Write;
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(output)?
                .write_all(sample::manuscript(true).as_bytes())?;
        }
        #[cfg(feature = "gui")]
        [flag] if flag == "--smoke" => ui::smoke()?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--geometry" => geometry::probe()?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--line-probe" => line_probe::probe()?,
        #[cfg(feature = "gui")]
        [flag, report] if flag == "--surface-e2e" => surface::run_e2e(Path::new(report))?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--surface" => surface::run(false),
        #[cfg(feature = "gui")]
        [flag] if flag == "--surface-large" => surface::run(true),
        #[cfg(feature = "gui")]
        [flag] if flag == "--surface-large-smoke" => surface::large_smoke()?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--surface-smoke" => surface::smoke()?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--line-benchmark" => line_benchmark::run()?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--benchmark" => ui::benchmark()?,
        #[cfg(feature = "gui")]
        [flag] if flag == "--large" => ui::run(sample::manuscript(true)),
        #[cfg(feature = "gui")]
        [flag, input] if flag == "--file" => ui::run(fs::read_to_string(input)?),
        #[cfg(feature = "gui")]
        [] => ui::run(sample::manuscript(false)),
        _ => {
            return Err(
                "Usage: stesura-pagination-spike [--large | --file INPUT | --smoke | --geometry | --line-probe | --line-benchmark | --surface | --surface-large | --surface-large-smoke | --surface-smoke | --surface-e2e REPORT | --benchmark | --export INPUT OUTPUT | --generate-large OUTPUT]".into()
            );
        }
    }
    Ok(())
}
