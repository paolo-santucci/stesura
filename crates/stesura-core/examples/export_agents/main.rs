//! Exports one book of a library for agents and printers, for `tests/check_agents.py`.
//!
//! Usage: `cargo run -p stesura-core --features more-exports --example export_agents --
//! LIBRARY DIR`
//!
//! Writes the first listed book of `LIBRARY` into the existing directory `DIR`: the
//! paperback as `inside.pdf` and `cover.pdf`, and Manuscript Format as
//! `manuscript.docx` and `manuscript.pdf`, all through the public API that the
//! application uses. The front of the cover is the first page of the book. This is an
//! example, never part of the shipped application binary.

//!
//! Without the feature there is nothing to run. It is not a `required-features` of the
//! manifest, because the image of the development container reads the manifest without
//! the examples.

#[cfg(feature = "more-exports")]
mod export;

#[cfg(feature = "more-exports")]
fn main() -> std::process::ExitCode {
    export::run()
}

#[cfg(not(feature = "more-exports"))]
fn main() -> std::process::ExitCode {
    eprintln!("export_agents needs --features more-exports");
    std::process::ExitCode::FAILURE
}
