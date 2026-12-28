//! The Typst compiler as a controlled child process.
//!
//! Each run has a private temporary directory that holds its source, its output
//! and its messages, and that is gone when the call returns, whatever happened.
//! The child gets an absolute program path, an empty environment and that
//! directory as its root, so it reads nothing else of the author's but fonts. The
//! fonts of Stesura come first, whatever is installed on the computer.

use super::composition::Composition;
use super::destination::Destination;
use crate::fonts;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PROGRAM: &str = "typst";
const SOURCE_FILE: &str = "book.typ";
const PDF_FILE: &str = "book.pdf";
const MESSAGES_FILE: &str = "messages.txt";
const PDF_HEADER: &[u8] = b"%PDF-";
/// Resolution of the preview: twice the 72 points per inch of the page.
const PREVIEW_PPI: &str = "144";
/// The end of the compiler's messages kept for the author, in bytes.
const DETAILS_BYTES: usize = 4096;
const WAIT_POLL: Duration = Duration::from_millis(10);
/// A book of 500 pages takes seconds; a run this long is stuck.
const TIME_LIMIT: Duration = Duration::from_secs(300);

/// Asks a running export or preview to stop. Clones share the request.
#[derive(Clone, Debug, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    /// Stops the run at its next check, a few milliseconds away.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether [`CancelFlag::cancel`] was called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Why there is no file or no preview. The destination is unchanged after each.
#[derive(Debug)]
pub enum ExportError {
    /// The caller cancelled the run.
    Cancelled,
    /// The compiler did not finish within the time limit and was stopped.
    TimedOut,
    /// The compiler could not be started.
    Start(io::Error),
    /// The compiler refused the book or gave no usable output; the end of its
    /// messages.
    Compiler(String),
    /// The private working files could not be written or read.
    Working(io::Error),
    /// A file appeared at the destination after the author chose it.
    DestinationExists,
    /// The file could not be written to the destination.
    Destination(io::Error),
    /// The printer takes no book of this many `pages`, only of `least` to `most`.
    PageCount {
        pages: usize,
        least: usize,
        most: usize,
    },
}

/// Some pages of a book, drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedPages {
    /// How many pages the whole book has.
    pub total: usize,
    /// The first page of `pages`, from 1.
    pub first: usize,
    /// Consecutive pages as PNG files; fewer than asked for at the end of the
    /// book, never empty.
    pub pages: Vec<Vec<u8>>,
}

/// The installed Typst compiler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typst {
    program: PathBuf,
    /// The folder of the fonts of Stesura, if it is there.
    fonts: Option<PathBuf>,
    time_limit: Duration,
}

impl Typst {
    /// The compiler beside the running program, where the Flatpak installs it,
    /// or else the first on `PATH`. `None` where Stesura has none.
    #[must_use]
    pub fn find() -> Option<Self> {
        let beside = std::env::current_exe()
            .ok()
            .and_then(|program| program.parent().map(Path::to_path_buf));
        let path = std::env::var_os("PATH").unwrap_or_default();
        beside
            .into_iter()
            .chain(std::env::split_paths(&path))
            .filter(|directory| directory.is_absolute())
            .map(|directory| directory.join(PROGRAM))
            .find(|candidate| is_executable(candidate))
            .map(|program| Self {
                program,
                fonts: fonts::directory(),
                time_limit: TIME_LIMIT,
            })
    }

    /// Writes the PDF of `book` to `destination` and returns its size in bytes.
    /// Blocks until it is durable.
    ///
    /// # Errors
    /// Every [`ExportError`]. The destination is touched only once the PDF is
    /// complete, and never after a cancellation.
    pub fn export_pdf(
        &self,
        book: &Composition,
        destination: &Destination,
        cancel: &CancelFlag,
    ) -> Result<usize, ExportError> {
        let pdf = self.pdf(book, cancel)?;
        publish(&pdf, destination, cancel)?;
        Ok(pdf.len())
    }

    /// The bytes of the PDF of `book`.
    ///
    /// # Errors
    /// [`ExportError`], except the variants about a destination.
    pub(super) fn pdf(
        &self,
        book: &Composition,
        cancel: &CancelFlag,
    ) -> Result<Vec<u8>, ExportError> {
        let work = tempfile::tempdir().map_err(ExportError::Working)?;
        let output = work.path().join(PDF_FILE);
        let messages = self.compile(book, work.path(), &[], &output, cancel)?;
        match fs::read(&output) {
            Ok(pdf) if pdf.starts_with(PDF_HEADER) => Ok(pdf),
            Ok(_) => Err(ExportError::Compiler(messages)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(ExportError::Compiler(messages))
            }
            Err(error) => Err(ExportError::Working(error)),
        }
    }

    /// Draws up to `count` pages of `book` from page `first` (from 1), exactly
    /// as [`Typst::export_pdf`] lays them out. Blocks until they are drawn.
    ///
    /// The whole book is laid out each time, so a caller that shows a book asks
    /// for several pages at once.
    ///
    /// # Errors
    /// [`ExportError`], except the variants about a destination. A `first` past
    /// the end of the book is [`ExportError::Compiler`].
    pub fn render_pages(
        &self,
        book: &Composition,
        first: usize,
        count: usize,
        cancel: &CancelFlag,
    ) -> Result<RenderedPages, ExportError> {
        let work = tempfile::tempdir().map_err(ExportError::Working)?;
        let last = first + count.max(1) - 1;
        let range = format!("{first}-{last}");
        // Typst puts the number of the page and the count of all pages there.
        let output = work.path().join("{p}-{t}.png");
        let options = ["--pages", &range, "--ppi", PREVIEW_PPI];
        let messages = self.compile(book, work.path(), &options, &output, cancel)?;
        let mut total = 0;
        let mut pages = Vec::new();
        for number in first..=last {
            // The total is in every name; the first page found tells it.
            if total == 0 {
                total = page_count(work.path(), number).map_err(ExportError::Working)?;
            }
            if number > total {
                break;
            }
            let path = work.path().join(format!("{number}-{total}.png"));
            pages.push(fs::read(path).map_err(ExportError::Working)?);
        }
        if pages.is_empty() {
            return Err(ExportError::Compiler(messages));
        }
        Ok(RenderedPages {
            total,
            first,
            pages,
        })
    }

    /// Runs the compiler on `book` in `work` and returns the end of its messages.
    fn compile(
        &self,
        book: &Composition,
        work: &Path,
        options: &[&str],
        output: &Path,
        cancel: &CancelFlag,
    ) -> Result<String, ExportError> {
        if cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        let source = work.join(SOURCE_FILE);
        fs::write(&source, book.source()).map_err(ExportError::Working)?;
        for (name, picture) in book.pictures() {
            fs::write(work.join(name), picture).map_err(ExportError::Working)?;
        }
        // A file and not a pipe: nobody has to empty it while the child runs.
        let messages = work.join(MESSAGES_FILE);
        let stderr = File::create(&messages).map_err(ExportError::Working)?;
        let mut command = Command::new(&self.program);
        command.arg("compile").arg("--root").arg(work);
        if let Some(fonts) = &self.fonts {
            command.arg("--font-path").arg(fonts);
        }
        if book.has_installed_font() {
            for fonts in fonts::installed_directories() {
                command.arg("--font-path").arg(fonts);
            }
        }
        let mut child = command
            .args(options)
            .arg(&source)
            .arg(output)
            .env_clear()
            .current_dir(work)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .map_err(ExportError::Start)?;
        let status = self.wait(&mut child, cancel)?;
        let messages = fs::read(&messages).map_err(ExportError::Working)?;
        let messages = tail(&messages);
        if status.success() {
            Ok(messages)
        } else {
            Err(ExportError::Compiler(messages))
        }
    }

    /// Waits for `child`, or stops it when the author cancels or the time is up.
    /// The child is gone when this returns.
    fn wait(&self, child: &mut Child, cancel: &CancelFlag) -> Result<ExitStatus, ExportError> {
        let started = Instant::now();
        let stopped = loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status),
                Ok(None) => {}
                Err(error) => break ExportError::Working(error),
            }
            if cancel.is_cancelled() {
                break ExportError::Cancelled;
            }
            if started.elapsed() >= self.time_limit {
                break ExportError::TimedOut;
            }
            std::thread::sleep(WAIT_POLL);
        };
        // Both fail only for a child that has already ended.
        let _ = child.kill();
        let _ = child.wait();
        Err(stopped)
    }
}

/// Puts the finished file `bytes` at `destination`, unless the author cancelled.
///
/// # Errors
/// [`ExportError::Cancelled`], [`ExportError::DestinationExists`] and
/// [`ExportError::Destination`]; the destination is then as it was.
pub(super) fn publish(
    bytes: &[u8],
    destination: &Destination,
    cancel: &CancelFlag,
) -> Result<(), ExportError> {
    // The last moment to stop: from here the file appears.
    if cancel.is_cancelled() {
        return Err(ExportError::Cancelled);
    }
    destination.publish(bytes).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            ExportError::DestinationExists
        } else {
            ExportError::Destination(error)
        }
    })
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
}

/// The total in the name of the file of page `number` in `directory`, or 0 when
/// that page was not drawn.
fn page_count(directory: &Path, number: usize) -> io::Result<usize> {
    let prefix = format!("{number}-");
    for entry in fs::read_dir(directory)? {
        let name = entry?.file_name();
        let total = name
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix)?.strip_suffix(".png"))
            .and_then(|total| total.parse().ok());
        if let Some(total) = total {
            return Ok(total);
        }
    }
    Ok(0)
}

/// The last [`DETAILS_BYTES`] of `messages`, from the start of a character.
fn tail(messages: &[u8]) -> String {
    let mut start = messages.len().saturating_sub(DETAILS_BYTES);
    while messages.get(start).is_some_and(|byte| byte & 0xC0 == 0x80) {
        start += 1;
    }
    String::from_utf8_lossy(&messages[start..])
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::super::composition::tests::{compose, compose_kinds};
    use super::*;
    use crate::page_kind::ChapterKind;
    use crate::page_style::PageSettings;
    use std::io::Write;

    /// A compiler that is a shell script: `$out` is the output path.
    fn fake(directory: &Path, script: &str) -> Typst {
        let program = directory.join("typst");
        // Another process writes the script. A test that forks at the same time
        // would otherwise inherit the open file, and the kernel refuses to run a
        // program that is open for writing.
        let mut writer = Command::new("/bin/sh")
            .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
            .arg(&program)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let text = format!("#!/bin/sh\nfor out; do :; done\n{script}\n");
        writer
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        assert!(writer.wait().unwrap().success());
        Typst {
            program,
            fonts: Some(PathBuf::from("/fonts")),
            time_limit: Duration::from_secs(20),
        }
    }

    fn book() -> Composition {
        compose("Libro", "it-IT", &["Uno.", "Due."])
    }

    fn export(typst: &Typst, path: &Path, cancel: &CancelFlag) -> Result<usize, ExportError> {
        typst.export_pdf(&book(), &Destination::chosen(path.to_path_buf()), cancel)
    }

    const WRITE_PDF: &str = "printf '%%PDF-1.7' > \"$out\"";

    #[test]
    fn the_compiler_runs_alone_in_its_directory() {
        let root = tempfile::tempdir().unwrap();
        let seen = root.path().join("seen");
        let script = format!(
            "{{ echo \"$@\"; pwd; /usr/bin/env; }} > '{}'\n{WRITE_PDF}",
            seen.display()
        );
        let pdf = root.path().join("libro.pdf");
        let size = export(&fake(root.path(), &script), &pdf, &CancelFlag::default()).unwrap();
        assert_eq!((size, fs::read(&pdf).unwrap()), (8, b"%PDF-1.7".to_vec()));

        let seen = fs::read_to_string(seen).unwrap();
        let mut lines = seen.lines();
        let (arguments, work) = (lines.next().unwrap(), lines.next().unwrap());
        assert_eq!(
            arguments,
            format!("compile --root {work} --font-path /fonts {work}/book.typ {work}/book.pdf")
        );
        assert!(!Path::new(work).exists(), "the working directory is gone");
        assert!(!seen.contains("HOME="), "{seen}");
    }

    #[test]
    fn a_refused_book_reports_the_messages_and_writes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let typst = fake(
            root.path(),
            &format!("{WRITE_PDF}\necho perché >&2; exit 1"),
        );
        let pdf = root.path().join("libro.pdf");
        let result = export(&typst, &pdf, &CancelFlag::default());
        assert!(
            matches!(&result, Err(ExportError::Compiler(why)) if why == "perché"),
            "{result:?}"
        );
        assert!(!pdf.exists());
    }

    #[test]
    fn an_output_that_is_no_pdf_is_never_published() {
        let root = tempfile::tempdir().unwrap();
        let pdf = root.path().join("libro.pdf");
        fs::write(&pdf, b"old").unwrap();
        for script in ["echo no > \"$out\"", "true"] {
            let result = export(&fake(root.path(), script), &pdf, &CancelFlag::default());
            assert!(
                matches!(result, Err(ExportError::Compiler(_))),
                "{result:?}"
            );
        }
        assert_eq!(fs::read(&pdf).unwrap(), b"old");
    }

    #[test]
    fn a_cancelled_run_stops_the_compiler_and_writes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let started = root.path().join("started");
        let typst = fake(
            root.path(),
            &format!("echo $$ > '{}'\nexec sleep 60", started.display()),
        );
        let pdf = root.path().join("libro.pdf");
        let cancel = CancelFlag::default();
        let worker = std::thread::spawn({
            let (pdf, cancel) = (pdf.clone(), cancel.clone());
            move || export(&typst, &pdf, &cancel)
        });
        let pid = loop {
            match fs::read_to_string(&started) {
                Ok(pid) if pid.ends_with('\n') => break pid.trim().to_owned(),
                _ => std::thread::sleep(WAIT_POLL),
            }
        };
        cancel.cancel();
        let result = worker.join().unwrap();
        assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
        assert!(!pdf.exists());
        assert!(!Path::new("/proc").join(pid).exists(), "the child is gone");
    }

    #[test]
    fn a_run_cancelled_before_it_starts_does_not_start() {
        let root = tempfile::tempdir().unwrap();
        let ran = root.path().join("ran");
        let typst = fake(root.path(), &format!("echo > '{}'", ran.display()));
        let cancel = CancelFlag::default();
        cancel.cancel();
        let result = export(&typst, &root.path().join("libro.pdf"), &cancel);
        assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
        assert!(!ran.exists());
    }

    #[test]
    fn a_run_that_hangs_is_stopped() {
        let root = tempfile::tempdir().unwrap();
        let typst = Typst {
            fonts: None,
            time_limit: Duration::from_millis(50),
            ..fake(root.path(), "exec sleep 60")
        };
        let result = export(
            &typst,
            &root.path().join("libro.pdf"),
            &CancelFlag::default(),
        );
        assert!(matches!(result, Err(ExportError::TimedOut)), "{result:?}");
    }

    #[test]
    fn a_file_that_appears_during_the_run_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let pdf = root.path().join("libro.pdf");
        let typst = fake(
            root.path(),
            &format!("echo mine > '{}'\n{WRITE_PDF}", pdf.display()),
        );
        let result = export(&typst, &pdf, &CancelFlag::default());
        assert!(
            matches!(result, Err(ExportError::DestinationExists)),
            "{result:?}"
        );
        assert_eq!(fs::read(&pdf).unwrap(), b"mine\n");
    }

    #[test]
    fn a_missing_program_is_told_apart() {
        let typst = Typst {
            program: "/nonexistent/typst".into(),
            fonts: None,
            time_limit: TIME_LIMIT,
        };
        let root = tempfile::tempdir().unwrap();
        let result = export(&typst, &root.path().join("a.pdf"), &CancelFlag::default());
        assert!(matches!(result, Err(ExportError::Start(_))), "{result:?}");
    }

    #[test]
    fn long_messages_keep_their_end_in_whole_characters() {
        let long = "è".repeat(DETAILS_BYTES) + "z";
        let kept = tail(long.as_bytes());
        assert!(kept.len() <= DETAILS_BYTES && kept.ends_with("èz"));
        assert!(!kept.contains('\u{FFFD}'));
    }

    /// The real compiler. CI must have it; elsewhere a missing one is told and
    /// passes, as with the Pandoc oracle.
    fn real() -> Option<Typst> {
        let found = Typst::find();
        let required = std::env::var_os("CI").is_some_and(|value| !value.is_empty());
        assert!(found.is_some() || !required, "CI has no typst on PATH");
        if found.is_none() {
            println!("typst not found: the real compiler was not tried");
        }
        found
    }

    /// How many pages a PDF of the pinned compiler has.
    fn pdf_pages(pdf: &[u8]) -> usize {
        let text = String::from_utf8_lossy(pdf);
        text.matches("/Type /Page\n").count()
    }

    #[test]
    fn preview_and_pdf_have_the_same_pages() {
        let Some(typst) = real() else { return };
        let long = "Il ponte attraversava l'acqua nera della laguna. ".repeat(120);
        let id = uuid::Uuid::new_v4();
        let chapters = [
            long.as_str(),
            "Un *corsivo*, un **grassetto**, `#eval(1)` e \\$x\\$.\n\n***\n\n| Un verso\n| e un altro\n",
            "",
            &format!("#set page(width: 1pt) \\\"[nota]{{#p-{id} .placeholder}}\n\n> citato\n"),
        ];
        let book = compose("Il \"ponte\" #1 \\", "it-IT", &chapters);
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.pdf");
        let cancel = CancelFlag::default();
        typst
            .export_pdf(&book, &Destination::chosen(path.clone()), &cancel)
            .unwrap();
        let all = typst.render_pages(&book, 1, 50, &cancel).unwrap();
        assert!(all.total > 5, "{}", all.total);
        assert_eq!(all.pages.len(), all.total);
        assert_eq!(pdf_pages(&fs::read(&path).unwrap()), all.total);
        for page in &all.pages {
            assert!(page.starts_with(b"\x89PNG"));
        }

        // A part of the book is the same pages.
        let part = typst.render_pages(&book, 3, 2, &cancel).unwrap();
        assert_eq!((part.total, part.first), (all.total, 3));
        assert_eq!(part.pages, all.pages[2..4]);
        let past = typst.render_pages(&book, all.total + 1, 2, &cancel);
        assert!(matches!(past, Err(ExportError::Compiler(_))), "{past:?}");
    }

    #[test]
    fn a_book_with_every_kind_of_page_has_one_page_for_each() {
        let Some(typst) = real() else { return };
        // At the front, inside the story and at the back.
        let mut kinds = vec![ChapterKind::Contents];
        kinds.extend(ChapterKind::ALL);
        let book = compose_kinds(&kinds, &PageSettings::default());
        let drawn = typst
            .render_pages(&book, 1, 50, &CancelFlag::default())
            .unwrap();
        // The title page comes first.
        assert_eq!(drawn.total, kinds.len() + 1);
    }
}
