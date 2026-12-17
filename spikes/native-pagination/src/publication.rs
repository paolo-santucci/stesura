//! Local Typst experiment: untrusted manuscript is data, never Typst source.
use std::{fs, io, io::Write, path::Path, process::Command};

const TEMPLATE: &str = include_str!("../publication.typ");

pub fn export_pdf(manuscript: &str, output: &Path) -> io::Result<()> {
    let workspace = tempfile::tempdir()?;
    fs::write(workspace.path().join("manuscript.txt"), manuscript)?;
    fs::write(workspace.path().join("publication.typ"), TEMPLATE)?;
    let result = Command::new("typst")
        .arg("compile")
        .arg("--root")
        .arg(workspace.path())
        .arg(workspace.path().join("publication.typ"))
        .arg(workspace.path().join("publication.pdf"))
        .output()?;
    if !result.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&result.stderr).into_owned(),
        ));
    }
    let pdf = fs::read(workspace.path().join("publication.pdf"))?;
    if !pdf.starts_with(b"%PDF-") {
        return Err(io::Error::other("Typst did not produce a PDF"));
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    file.write_all(&pdf)?;
    file.sync_all()
}
