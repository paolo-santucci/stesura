//! `--measure-editor` harness (feature `fixture`).

use std::path::Path;

// Wired in by the measurement task; unused until then.
#[allow(dead_code)]
pub(super) fn run(_fixture: &Path, _report: &Path) -> std::process::ExitCode {
    std::process::ExitCode::SUCCESS
}
