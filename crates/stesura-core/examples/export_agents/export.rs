//! The export itself, for a build with the module More Exports.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use stesura_core::export::{
    BackPage, CancelFlag, Composition, CoverFront, Destination, ManuscriptFont, ManuscriptFormat,
    Paper, Paperback, Trim, Typst,
};

#[path = "../support/mod.rs"]
mod support;

const USAGE: &str = "usage: export_agents LIBRARY DIR";

fn export(library: &Path, directory: &Path) -> Result<usize, Box<dyn Error>> {
    let publication = support::first_book(library)?;
    let typst = Typst::find().ok_or("typst is not installed")?;
    let cancel = CancelFlag::default();
    let place = |name: &str| Destination::chosen(directory.join(name));
    let mut drawn = typst
        .render_pages(&Composition::new(&publication), 1, 1, &cancel)
        .map_err(|error| format!("{error:?}"))?;
    let page = |title: &str, line: &str| {
        Some(BackPage {
            title: Some(title.to_owned()),
            lines: vec![line.to_owned()],
        })
    };
    let paperback = Paperback {
        publication: publication.clone(),
        trim: Trim::In55x85,
        paper: Paper::Cream,
        copyright: vec!["ISBN 978-0-306-40615-7".to_owned()],
        after_story: page("Thank You", "Write a line or two."),
        last: page("Also by the Author", "Winter Orchard"),
        cover: CoverFront {
            picture: drawn.pages.remove(0),
            ground: [29, 58, 82],
        },
    };
    let pages = typst
        .export_paperback(
            &paperback,
            &place("inside.pdf"),
            &place("cover.pdf"),
            &cancel,
        )
        .map_err(|error| format!("{error:?}"))?;
    let manuscript = ManuscriptFormat {
        publication,
        contact: ["Anna Rossi", "Via del Porto 14", "anna@example.org"]
            .map(str::to_owned)
            .to_vec(),
        words: "about 48,000 words".to_owned(),
        byline: Some("by A. Rossi".to_owned()),
        header_name: Some("Rossi".to_owned()),
        font: ManuscriptFont::Courier,
        end: Some("END".to_owned()),
    };
    manuscript
        .export_word(&place("manuscript.docx"), &cancel)
        .map_err(|error| format!("{error:?}"))?;
    typst
        .export_manuscript(&manuscript, &place("manuscript.pdf"), &cancel)
        .map_err(|error| format!("{error:?}"))?;
    Ok(pages)
}

/// Runs the example with the arguments of the command line.
pub fn run() -> ExitCode {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [library, directory] = paths.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(1);
    };
    match export(library, directory) {
        Ok(pages) => {
            println!("exported {pages} pages to {}", directory.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("export_agents: {error}");
            ExitCode::from(2)
        }
    }
}
