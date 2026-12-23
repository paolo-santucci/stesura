//! `--measure-editor` harness (feature `fixture`).

use std::path::Path;

pub(super) fn run(_fixture: &Path, _report: &Path) -> std::process::ExitCode {
    std::process::ExitCode::SUCCESS
}
