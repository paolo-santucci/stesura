//! Dispatcher of the chapter-sheets spike (experiment (a)).
//!
//! Exit codes: 0 success, 1 a check failed, 64 usage error, 69 GTK or
//! libadwaita floor not met (see
//! [`stesura_chapter_sheets_spike::EXIT_FLOOR_NOT_MET`]), 70 check not
//! implemented yet.

#[cfg(feature = "gui")]
mod checks;
#[cfg(feature = "gui")]
mod smoke;
#[cfg(feature = "gui")]
mod titles;
#[cfg(feature = "gui")]
mod view;

/// Exit status for a command line that does not name a known mode.
const EXIT_USAGE: i32 = 64;

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Smoke,
    Check(String),
    /// `--check resize --width <px>`: one window width instead of the three.
    CheckWidth(i32),
    /// `--check zoom --zoom <percent>`: one zoom step instead of the six.
    CheckZoom(u32),
    Latency,
    A11yProbe,
    Manual,
}

/// Parses the arguments after the program name.
///
/// # Errors
/// A usage message for an unknown flag, a missing scenario or extra arguments.
fn parse(args: &[String]) -> Result<Command, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--smoke"] => Ok(Command::Smoke),
        ["--latency"] => Ok(Command::Latency),
        ["--a11y-probe"] => Ok(Command::A11yProbe),
        ["--manual"] => Ok(Command::Manual),
        ["--check", scenario] => Ok(Command::Check((*scenario).to_owned())),
        ["--check", "resize", "--width", pixels] => pixels
            .parse()
            .map(Command::CheckWidth)
            .map_err(|_| format!("--width needs whole pixels, got {pixels:?}")),
        ["--check", "zoom", "--zoom", percent] => percent
            .parse()
            .map(Command::CheckZoom)
            .map_err(|_| format!("--zoom needs a whole percent, got {percent:?}")),
        _ => Err(
            "usage: stesura-chapter-sheets-spike --smoke | --check <scroll|boundary|resize|zoom|empty-trailing|large|titles|ime-dead-key> \
             [--width <px> | --zoom <percent>] | --latency | --a11y-probe | --manual"
                .to_owned(),
        ),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Ok(command) => std::process::exit(dispatch(&command)),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(EXIT_USAGE);
        }
    }
}

#[cfg(not(feature = "gui"))]
fn dispatch(_command: &Command) -> i32 {
    eprintln!("built without the gui feature: nothing to run");
    1
}

#[cfg(feature = "gui")]
fn dispatch(command: &Command) -> i32 {
    use stesura_chapter_sheets_spike::{check_runtime_floor, EXIT_FLOOR_NOT_MET};

    // Without a window manager (Xvfb) GDK waits seconds for a frame to be
    // presented, which starves every frame-driven check. Repainting instantly
    // is the documented switch; an explicit GDK_DEBUG from the caller wins.
    if matches!(
        command,
        Command::Smoke | Command::Check(_) | Command::CheckWidth(_) | Command::CheckZoom(_)
    ) && std::env::var_os("GDK_DEBUG").is_none()
    {
        std::env::set_var("GDK_DEBUG", "no-vsync");
    }
    // libadwaita refuses to report its version before GTK is initialised.
    if let Err(error) = adw::init() {
        eprintln!("cannot initialise GTK: {error}");
        return 1;
    }
    if let Err(error) = check_runtime_floor() {
        eprintln!(
            "GNOME 50 floor not met: GTK {}.{} (need 4.22), libadwaita {}.{} (need 1.9)",
            error.gtk.0, error.gtk.1, error.adwaita.0, error.adwaita.1
        );
        return EXIT_FLOOR_NOT_MET;
    }
    match command {
        Command::Smoke => smoke::run(),
        Command::Check(scenario) => match scenario.as_str() {
            "scroll" => checks::scroll::run(),
            "boundary" => checks::boundary::run(),
            "resize" => checks::resize::run(),
            "zoom" => checks::zoom::run(),
            "empty-trailing" => checks::empty_trailing::run(),
            "large" => checks::large::run(),
            "titles" => checks::titles::run(),
            "ime-dead-key" => checks::ime::run(),
            other => {
                eprintln!(
                    "unknown scenario {other:?}: scroll, boundary, resize, zoom, \
                     empty-trailing, large, titles or ime-dead-key"
                );
                EXIT_USAGE
            }
        },
        Command::CheckWidth(width) => checks::resize::run_width(Some(*width)),
        Command::CheckZoom(percent) => checks::zoom::run_step(Some(*percent)),
        Command::Latency => checks::latency::run(),
        Command::A11yProbe => checks::a11y::run(),
        Command::Manual => smoke::manual(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn each_mode_flag_maps_to_its_command() {
        assert_eq!(parse(&args(&["--smoke"])), Ok(Command::Smoke));
        assert_eq!(parse(&args(&["--latency"])), Ok(Command::Latency));
        assert_eq!(parse(&args(&["--a11y-probe"])), Ok(Command::A11yProbe));
        assert_eq!(parse(&args(&["--manual"])), Ok(Command::Manual));
    }

    #[test]
    fn check_takes_a_scenario_including_ime_dead_key() {
        assert_eq!(
            parse(&args(&["--check", "scroll"])),
            Ok(Command::Check("scroll".to_owned()))
        );
        assert_eq!(
            parse(&args(&["--check", "ime-dead-key"])),
            Ok(Command::Check("ime-dead-key".to_owned()))
        );
    }

    #[test]
    fn width_and_zoom_flags_select_one_step() {
        assert_eq!(
            parse(&args(&["--check", "resize", "--width", "500"])),
            Ok(Command::CheckWidth(500))
        );
        assert_eq!(
            parse(&args(&["--check", "zoom", "--zoom", "150"])),
            Ok(Command::CheckZoom(150))
        );
        assert!(parse(&args(&["--check", "zoom", "--zoom", "big"])).is_err());
    }

    #[test]
    fn unknown_flag_missing_scenario_and_extra_arguments_are_usage_errors() {
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["--bogus"])).is_err());
        assert!(parse(&args(&["--check"])).is_err());
        assert!(parse(&args(&["--smoke", "extra"])).is_err());
    }
}
