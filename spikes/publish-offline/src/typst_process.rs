//! Typst process export (experiment (b), criterion B-EXPORT).
//!
//! Typst runs as a child process with an absolute binary path, a cleared environment and no
//! system fonts. Output goes to a temporary file in the destination directory and is published
//! with a hard link, which fails if the destination already exists, so an existing file is
//! never overwritten and two concurrent exports to one destination publish exactly once.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PDF_HEADER: &[u8] = b"%PDF-";
const STDERR_TAIL_BYTES: usize = 4096;
const WAIT_POLL: Duration = Duration::from_millis(10);
/// ETXTBSY happens when another thread forks while a freshly written executable is still open
/// for writing; it clears within milliseconds.
const ETXTBSY: i32 = 26;
const SPAWN_ATTEMPTS: u32 = 10;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Parameters of one export.
pub struct ExportRequest {
    /// Absolute path of the Typst binary; never looked up on PATH.
    pub typst: PathBuf,
    /// Typst source; its parent directory is passed as --root.
    pub source: PathBuf,
    /// Extra font directories; --ignore-system-fonts is always passed.
    pub font_dirs: Vec<PathBuf>,
    pub destination: PathBuf,
    pub timeout: Duration,
}

/// Cooperative cancellation, polled while waiting for the child.
#[derive(Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[derive(Debug)]
pub struct ExportReport {
    pub destination: PathBuf,
    pub bytes: u64,
    pub elapsed: Duration,
    /// Non-empty lines Typst wrote to stderr on a successful run.
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum ExportError {
    DestinationExists(PathBuf),
    TypstNotFound(PathBuf),
    Spawn(io::Error),
    TimedOut(Duration),
    Cancelled,
    TypstFailed {
        code: Option<i32>,
        stderr_tail: String,
    },
    InvalidOutput,
    Io {
        path: PathBuf,
        source: io::Error,
    },
}

/// Removes its files on drop, so every return path leaves no temporary file behind.
struct TempFiles(Vec<PathBuf>);

impl Drop for TempFiles {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> ExportError + '_ {
    move |source| ExportError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn require_executable(typst: &Path) -> Result<(), ExportError> {
    let executable = fs::metadata(typst)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false);
    if executable {
        Ok(())
    } else {
        Err(ExportError::TypstNotFound(typst.to_path_buf()))
    }
}

/// Creates a new file next to the destination, failing if the name is taken. Typst infers the
/// output format from the extension, so the output file's suffix must be `pdf`.
fn create_sibling(destination: &Path, suffix: &str) -> Result<(PathBuf, File), ExportError> {
    let directory = match destination.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let name = destination
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = directory.join(format!(".{name}.{}.{unique}.{suffix}", std::process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(io_error(&path))?;
    Ok((path, file))
}

fn spawn_with_retry(command: &mut Command) -> io::Result<Child> {
    let mut attempt = 1;
    loop {
        match command.spawn() {
            Err(e) if e.raw_os_error() == Some(ETXTBSY) && attempt < SPAWN_ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(WAIT_POLL);
            }
            other => return other,
        }
    }
}

/// Polls the child until it exits, the timeout elapses or cancel is set; on the last two the
/// child is killed and reaped before returning.
fn wait_for_child(
    child: &mut Child,
    timeout: Duration,
    cancel: &CancelFlag,
) -> Result<std::process::ExitStatus, ExportError> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().map_err(ExportError::Spawn)? {
            return Ok(status);
        }
        let stop = if cancel.0.load(Ordering::SeqCst) {
            Some(ExportError::Cancelled)
        } else if Instant::now() >= deadline {
            Some(ExportError::TimedOut(timeout))
        } else {
            None
        };
        if let Some(reason) = stop {
            let _ = child.kill();
            let _ = child.wait();
            return Err(reason);
        }
        std::thread::sleep(WAIT_POLL);
    }
}

fn read_stderr(file: &mut File) -> Result<Vec<u8>, io::Error> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Last STDERR_TAIL_BYTES bytes, starting on a scalar boundary so the result stays within the bound.
fn stderr_tail(bytes: &[u8]) -> String {
    let mut start = bytes.len().saturating_sub(STDERR_TAIL_BYTES);
    while start < bytes.len() && bytes[start] & 0b1100_0000 == 0b1000_0000 {
        start += 1;
    }
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

fn has_pdf_header(path: &Path) -> Result<bool, ExportError> {
    let mut header = [0u8; PDF_HEADER.len()];
    let mut file = File::open(path).map_err(io_error(path))?;
    match file.read_exact(&mut header) {
        Ok(()) => Ok(header == PDF_HEADER),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(ExportError::Io {
            path: path.to_path_buf(),
            source: e,
        }),
    }
}

/// Writes to a unique temporary file in the destination's directory, verifies the PDF header,
/// fsyncs, publishes with a hard link that fails if the destination exists, fsyncs the directory
/// and removes the temporary file on every path. Never overwrites.
///
/// Typst's stderr is redirected to a second temporary file rather than a pipe, so killing a
/// wrapper script cannot leave a reader blocked on a pipe held open by a grandchild.
///
/// # Errors
/// Every [ExportError] variant. On any error before publication no destination file is created
/// or changed. If only the final directory fsync fails, the destination is already published
/// and the error is still reported as Io.
pub fn export_pdf(
    request: &ExportRequest,
    cancel: &CancelFlag,
) -> Result<ExportReport, ExportError> {
    let started = Instant::now();
    if cancel.0.load(Ordering::SeqCst) {
        return Err(ExportError::Cancelled);
    }
    if request.destination.exists() {
        return Err(ExportError::DestinationExists(request.destination.clone()));
    }
    require_executable(&request.typst)?;

    let (output_path, output_file) = create_sibling(&request.destination, "pdf")?;
    let mut temp = TempFiles(vec![output_path.clone()]);
    drop(output_file);
    let (stderr_path, mut stderr_file) = create_sibling(&request.destination, "err")?;
    temp.0.push(stderr_path.clone());

    let root = request
        .source
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stderr_for_child = stderr_file.try_clone().map_err(io_error(&stderr_path))?;
    let mut command = Command::new(&request.typst);
    command
        .arg("compile")
        .arg("--ignore-system-fonts")
        .arg("--root")
        .arg(root);
    for font_dir in &request.font_dirs {
        command.arg("--font-dir").arg(font_dir);
    }
    command
        .arg(&request.source)
        .arg(&output_path)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr_for_child));
    let mut child = spawn_with_retry(&mut command).map_err(ExportError::Spawn)?;
    drop(command);

    let status = wait_for_child(&mut child, request.timeout, cancel)?;
    let stderr_bytes = read_stderr(&mut stderr_file).map_err(io_error(&stderr_path))?;
    if !status.success() {
        return Err(ExportError::TypstFailed {
            code: status.code(),
            stderr_tail: stderr_tail(&stderr_bytes),
        });
    }
    if !has_pdf_header(&output_path)? {
        return Err(ExportError::InvalidOutput);
    }

    let output = File::open(&output_path).map_err(io_error(&output_path))?;
    output.sync_all().map_err(io_error(&output_path))?;
    let bytes = output.metadata().map_err(io_error(&output_path))?.len();
    match fs::hard_link(&output_path, &request.destination) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            return Err(ExportError::DestinationExists(request.destination.clone()));
        }
        Err(e) => {
            return Err(ExportError::Io {
                path: request.destination.clone(),
                source: e,
            })
        }
    }
    let directory = request
        .destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    File::open(directory)
        .and_then(|d| d.sync_all())
        .map_err(io_error(directory))?;

    let warnings = String::from_utf8_lossy(&stderr_bytes)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect();
    Ok(ExportReport {
        destination: request.destination.clone(),
        bytes,
        elapsed: started.elapsed(),
        warnings,
    })
}

/// First line of `typst --version`, run with a cleared environment.
///
/// # Errors
/// `TypstNotFound` when the path is not an executable file, `Spawn` when it cannot run, and
/// `TypstFailed` when it exits non-zero.
pub fn typst_version(typst: &Path) -> Result<String, ExportError> {
    require_executable(typst)?;
    let output = Command::new(typst)
        .arg("--version")
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .map_err(ExportError::Spawn)?;
    if !output.status.success() {
        return Err(ExportError::TypstFailed {
            code: output.status.code(),
            stderr_tail: stderr_tail(&output.stderr),
        });
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.lines().next().unwrap_or_default().trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Barrier};
    use std::time::Instant;
    use tempfile::TempDir;

    struct Fixture {
        dir: TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().join(name)
        }

        /// Writes an executable shell script; the last argument of the call is the output path.
        fn fake_typst(&self, body: &str) -> PathBuf {
            let path = self.path("typst");
            fs::write(
                &path,
                format!("#!/bin/sh\nfor a; do out=$a; done\n{body}\n"),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        fn request(&self, typst: PathBuf) -> ExportRequest {
            let source = self.path("book.typ");
            fs::write(&source, "= Title").unwrap();
            fs::create_dir_all(self.path("out")).unwrap();
            ExportRequest {
                typst,
                source,
                font_dirs: Vec::new(),
                destination: self.path("out/book.pdf"),
                timeout: Duration::from_secs(10),
            }
        }

        fn leftovers(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.path("out"))
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n != "book.pdf")
                .collect();
            names.sort();
            names
        }
    }

    const WRITE_PDF: &str = "printf '%s' '%PDF-1.7 body' > \"$out\"";

    #[test]
    fn successful_export_publishes_pdf_and_leaves_no_temp() {
        let fx = Fixture::new();
        let request = fx.request(fx.fake_typst(WRITE_PDF));
        let report = export_pdf(&request, &CancelFlag::default()).unwrap();
        assert!(report.bytes > 0);
        assert_eq!(report.destination, request.destination);
        assert!(fs::read(&request.destination)
            .unwrap()
            .starts_with(b"%PDF-"));
        assert_eq!(fx.leftovers(), Vec::<String>::new());
    }

    #[test]
    fn typst_receives_isolation_arguments_and_empty_environment() {
        let fx = Fixture::new();
        let argv = fx.path("argv.txt");
        let env = fx.path("env.txt");
        let typst = fx.fake_typst(&format!(
            "printf '%s\\n' \"$@\" > '{}'\nexport -p > '{}'\n{WRITE_PDF}",
            argv.display(),
            env.display()
        ));
        let mut request = fx.request(typst);
        request.font_dirs = vec![fx.path("fonts-a"), fx.path("fonts-b")];
        export_pdf(&request, &CancelFlag::default()).unwrap();

        let args: Vec<String> = fs::read_to_string(&argv)
            .unwrap()
            .lines()
            .map(String::from)
            .collect();
        assert!(args.contains(&"--ignore-system-fonts".to_string()));
        let root_at = args.iter().position(|a| a == "--root").unwrap();
        assert_eq!(args[root_at + 1], fx.dir.path().to_string_lossy());
        let font_dirs: Vec<&String> = args
            .iter()
            .enumerate()
            .filter(|(_, a)| *a == "--font-dir")
            .map(|(i, _)| &args[i + 1])
            .collect();
        assert_eq!(font_dirs.len(), 2);
        let env_text = fs::read_to_string(&env).unwrap();
        for inherited in ["HOME=", "PATH=", "USER="] {
            assert!(
                !env_text.contains(inherited),
                "leaked {inherited}: {env_text}"
            );
        }
    }

    #[test]
    fn existing_destination_is_untouched_and_typst_is_not_spawned() {
        let fx = Fixture::new();
        let marker = fx.path("spawned");
        let typst = fx.fake_typst(&format!(": > '{}'\n{WRITE_PDF}", marker.display()));
        let request = fx.request(typst);
        fs::write(&request.destination, b"precious").unwrap();
        let err = export_pdf(&request, &CancelFlag::default()).unwrap_err();
        assert!(matches!(err, ExportError::DestinationExists(ref p) if *p == request.destination));
        assert!(!marker.exists());
        assert_eq!(fs::read(&request.destination).unwrap(), b"precious");
    }

    #[test]
    fn missing_or_non_executable_typst_is_typst_not_found() {
        let fx = Fixture::new();
        let missing = fx.request(fx.path("no-such-typst"));
        let err = export_pdf(&missing, &CancelFlag::default()).unwrap_err();
        assert!(matches!(err, ExportError::TypstNotFound(_)));

        let plain = fx.path("plain");
        fs::write(&plain, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
        let err = export_pdf(&fx.request(plain), &CancelFlag::default()).unwrap_err();
        assert!(matches!(err, ExportError::TypstNotFound(_)));
        assert!(!fx.path("out/book.pdf").exists());
    }

    #[test]
    fn failing_typst_reports_code_and_bounded_stderr_tail() {
        let fx = Fixture::new();
        let typst = fx.fake_typst(
            "i=0\nwhile [ $i -lt 10 ]; do printf '%01024d' 0 >&2; i=$((i+1)); done\nprintf 'LAST-BYTES' >&2\nexit 1",
        );
        let err = export_pdf(&fx.request(typst), &CancelFlag::default()).unwrap_err();
        match err {
            ExportError::TypstFailed { code, stderr_tail } => {
                assert_eq!(code, Some(1));
                assert!(stderr_tail.len() <= 4096);
                assert!(stderr_tail.ends_with("LAST-BYTES"));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(fx.leftovers(), Vec::<String>::new());
        assert!(!fx.path("out/book.pdf").exists());
    }

    #[test]
    fn output_without_pdf_header_is_invalid_output() {
        let fx = Fixture::new();
        let typst = fx.fake_typst("printf 'not a pdf' > \"$out\"");
        let err = export_pdf(&fx.request(typst), &CancelFlag::default()).unwrap_err();
        assert!(matches!(err, ExportError::InvalidOutput));
        assert_eq!(fx.leftovers(), Vec::<String>::new());
        assert!(!fx.path("out/book.pdf").exists());
    }

    #[test]
    fn timeout_kills_child_and_returns_promptly() {
        let fx = Fixture::new();
        let typst = fx.fake_typst("/bin/sleep 30");
        let mut request = fx.request(typst);
        request.timeout = Duration::from_millis(200);
        let started = Instant::now();
        let err = export_pdf(&request, &CancelFlag::default()).unwrap_err();
        assert!(matches!(err, ExportError::TimedOut(_)));
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(fx.leftovers(), Vec::<String>::new());
    }

    #[test]
    fn cancel_during_export_returns_cancelled() {
        let fx = Fixture::new();
        let request = fx.request(fx.fake_typst("/bin/sleep 30"));
        let cancel = CancelFlag::default();
        let remote = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            remote.cancel();
        });
        let started = Instant::now();
        let err = export_pdf(&request, &cancel).unwrap_err();
        canceller.join().unwrap();
        assert!(matches!(err, ExportError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(fx.leftovers(), Vec::<String>::new());
    }

    #[test]
    fn pre_set_cancel_does_not_spawn() {
        let fx = Fixture::new();
        let marker = fx.path("spawned");
        let request =
            fx.request(fx.fake_typst(&format!(": > '{}'\n{WRITE_PDF}", marker.display())));
        let cancel = CancelFlag::default();
        cancel.cancel();
        let err = export_pdf(&request, &cancel).unwrap_err();
        assert!(matches!(err, ExportError::Cancelled));
        assert!(!marker.exists());
    }

    #[test]
    fn concurrent_exports_to_one_destination_publish_exactly_once() {
        for _ in 0..20 {
            let fx = Fixture::new();
            let request = Arc::new(fx.request(fx.fake_typst(WRITE_PDF)));
            let barrier = Arc::new(Barrier::new(2));
            let handles: Vec<_> = (0..2)
                .map(|_| {
                    let (request, barrier) = (Arc::clone(&request), Arc::clone(&barrier));
                    std::thread::spawn(move || {
                        barrier.wait();
                        export_pdf(&request, &CancelFlag::default())
                    })
                })
                .collect();
            let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
            let ok = results.iter().filter(|r| r.is_ok()).count();
            let exists = results
                .iter()
                .filter(|r| matches!(r, Err(ExportError::DestinationExists(_))))
                .count();
            assert_eq!((ok, exists), (1, 1), "{results:?}");
            assert!(fs::read(&request.destination)
                .unwrap()
                .starts_with(b"%PDF-"));
            assert_eq!(fx.leftovers(), Vec::<String>::new());
        }
    }

    #[test]
    fn read_only_destination_directory_is_io_error_with_path() {
        let fx = Fixture::new();
        let request = fx.request(fx.fake_typst(WRITE_PDF));
        let out = fx.path("out");
        fs::set_permissions(&out, fs::Permissions::from_mode(0o555)).unwrap();
        let writable_anyway = fs::File::create(out.join("probe")).is_ok();
        if writable_anyway {
            fs::remove_file(out.join("probe")).unwrap();
        } else {
            let err = export_pdf(&request, &CancelFlag::default()).unwrap_err();
            assert!(
                matches!(err, ExportError::Io { ref path, .. } if path.starts_with(&out)),
                "{err:?}"
            );
        }
        fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).unwrap();
    }

    const REAL_TYPST: &str = "/usr/local/bin/typst";

    #[test]
    fn real_typst_binary_exports_a_pdf() {
        let typst = PathBuf::from(REAL_TYPST);
        if !typst.exists() {
            eprintln!("SKIP real_typst_binary_exports_a_pdf: {REAL_TYPST} is absent");
            return;
        }
        let fx = Fixture::new();
        let request = fx.request(typst);
        export_pdf(&request, &CancelFlag::default()).unwrap();
        assert!(fs::read(&request.destination)
            .unwrap()
            .starts_with(b"%PDF-"));
        assert_eq!(fx.leftovers(), Vec::<String>::new());
    }

    #[test]
    fn typst_version_returns_first_line_of_version_output() {
        let fx = Fixture::new();
        let typst = fx.fake_typst("printf 'typst 0.13.1 (abc123)\\n'");
        assert_eq!(typst_version(&typst).unwrap(), "typst 0.13.1 (abc123)");
        let err = typst_version(&fx.path("absent")).unwrap_err();
        assert!(matches!(err, ExportError::TypstNotFound(_)));
    }
}
