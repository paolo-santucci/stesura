//! Dispatcher for stesura-publish-probe (experiment (b)).
//!
//! Modes: net-check (criterion B-OFFLINE), export (B-EXPORT) and spell (B-SPELL). Stdout carries
//! only JSON lines (EvidenceRecord, spec 5.2.1, plus the per-word B-SPELL lines); every
//! diagnostic goes to stderr. A mode that exits 0 has printed its passing record.
//!
//! Exit codes: 0 pass, 1 check failed or other I/O error, 2-7 export failures, 10-12 spell
//! failures, 64 usage error.

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use stesura_publish_probe::net_check;
use stesura_publish_probe::spelling::{self, PersonalWords, SpellError};
use stesura_publish_probe::typst_process::{
    export_pdf, typst_version, CancelFlag, ExportError, ExportRequest,
};

const EXIT_PASS: u8 = 0;
const EXIT_FAILED: u8 = 1;
const EXIT_USAGE: u8 = 64;
const EXIT_DICTIONARY_MISSING: u8 = 10;
const EXIT_DICTIONARY_INVALID: u8 = 11;
const EXIT_TEXT_UNREADABLE: u8 = 12;

const NET_TARGET: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443);
const NET_TIMEOUT: Duration = Duration::from_millis(2000);
const DEFAULT_TYPST: &str = "/app/bin/typst";
const DEFAULT_EXPORT_TIMEOUT_MS: u64 = 60_000;
const USAGE: &str = "usage: stesura-publish-probe net-check\n       \
    stesura-publish-probe export --source <file.typ> --destination <file.pdf> [--typst <abs path>] [--font-dir <dir>]... [--timeout-ms <n>]\n       \
    stesura-publish-probe spell --text <file> --dictionary <stem> [--personal-words <file>]";

/// The lockfile pins the checker; its version is recorded as evidence.
const CARGO_LOCK: &str = include_str!("../Cargo.lock");

/// Run-environment fields of an EvidenceRecord, supplied by the workflow through
/// STESURA_PROBE_* variables because they cannot be derived reliably at run time.
struct Environment {
    rustc: String,
    backend: String,
    profile: String,
    commit: String,
    runner: String,
}

/// Everything a run needs from outside the argument list; tests replace it.
struct Settings {
    net_target: SocketAddr,
    environment: Environment,
}

impl Settings {
    fn from_process_environment() -> Self {
        let var =
            |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.to_owned());
        Self {
            net_target: NET_TARGET,
            environment: Environment {
                rustc: var("STESURA_PROBE_RUSTC", "unknown"),
                backend: var("STESURA_PROBE_BACKEND", "flatpak-sandbox"),
                profile: if cfg!(debug_assertions) {
                    "debug"
                } else {
                    "release"
                }
                .to_owned(),
                commit: var("STESURA_PROBE_COMMIT", "unknown"),
                runner: var("STESURA_PROBE_RUNNER", "local"),
            },
        }
    }
}

enum Metric {
    Text(String),
    Number(u64),
    Flag(bool),
    List(Vec<String>),
}

/// One EvidenceRecord line (spec 5.2.1); experiment is always "b" and kind "automated".
struct Record<'a> {
    criterion: &'a str,
    pass: bool,
    typst: Option<&'a str>,
    checker: Option<&'a str>,
    metrics: Vec<(&'static str, Metric)>,
    detail: &'a str,
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_metric(out: &mut String, metric: &Metric) {
    match metric {
        Metric::Text(text) => push_json_string(out, text),
        Metric::Number(number) => out.push_str(&number.to_string()),
        Metric::Flag(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Metric::List(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                push_json_string(out, item);
            }
            out.push(']');
        }
    }
}

fn render_record(record: &Record, environment: &Environment) -> String {
    let mut line =
        String::from("{\"schema\":\"stesura.m3.evidence/1\",\"experiment\":\"b\",\"criterion\":");
    push_json_string(&mut line, record.criterion);
    line.push_str(if record.pass {
        ",\"result\":\"pass\""
    } else {
        ",\"result\":\"fail\""
    });
    line.push_str(",\"kind\":\"automated\",\"environment\":{\"rustc\":");
    push_json_string(&mut line, &environment.rustc);
    for (key, value) in [("typst", record.typst), ("checker", record.checker)] {
        if let Some(value) = value {
            line.push_str(",\"");
            line.push_str(key);
            line.push_str("\":");
            push_json_string(&mut line, value);
        }
    }
    for (key, value) in [
        ("backend", &environment.backend),
        ("profile", &environment.profile),
        ("commit", &environment.commit),
        ("runner", &environment.runner),
    ] {
        line.push_str(",\"");
        line.push_str(key);
        line.push_str("\":");
        push_json_string(&mut line, value);
    }
    line.push_str("},\"metrics\":{");
    for (index, (key, metric)) in record.metrics.iter().enumerate() {
        if index > 0 {
            line.push(',');
        }
        push_json_string(&mut line, key);
        line.push(':');
        push_metric(&mut line, metric);
    }
    line.push_str("},\"detail\":");
    push_json_string(&mut line, record.detail);
    line.push('}');
    line
}

/// Flag/value pairs of one mode; every flag takes exactly one value.
struct Flags(Vec<(String, String)>);

impl Flags {
    /// # Errors
    /// A usage message for an unknown flag or a flag without a value.
    fn parse(args: &[String], known: &[&str]) -> Result<Self, String> {
        let mut pairs = Vec::new();
        let mut rest = args.iter();
        while let Some(flag) = rest.next() {
            if !known.contains(&flag.as_str()) {
                return Err(format!("unknown argument: {flag}"));
            }
            let Some(value) = rest.next() else {
                return Err(format!("{flag} needs a value"));
            };
            pairs.push((flag.clone(), value.clone()));
        }
        Ok(Self(pairs))
    }

    fn all(&self, flag: &str) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(name, _)| name == flag)
            .map(|(_, value)| value.as_str())
            .collect()
    }

    /// # Errors
    /// A usage message when the flag is repeated.
    fn optional(&self, flag: &str) -> Result<Option<&str>, String> {
        match self.all(flag).as_slice() {
            [] => Ok(None),
            [value] => Ok(Some(value)),
            _ => Err(format!("{flag} given more than once")),
        }
    }

    /// # Errors
    /// A usage message when the flag is absent or repeated.
    fn required(&self, flag: &str) -> Result<&str, String> {
        self.optional(flag)?
            .ok_or_else(|| format!("{flag} is required"))
    }
}

fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let usage = |err: &mut dyn Write, message: &str| {
        let _ = writeln!(err, "{message}\n{USAGE}");
        EXIT_USAGE
    };
    let Some((mode, rest)) = args.split_first() else {
        return usage(err, "missing mode");
    };
    let exit = match mode.as_str() {
        "net-check" => run_net_check(rest, settings, out),
        "export" => run_export(rest, settings, out, err),
        "spell" => run_spell(rest, settings, out, err),
        other => Err(format!("unknown mode: {other}")),
    };
    match exit {
        Ok(code) => code,
        Err(message) => usage(err, &message),
    }
}

/// Exit 0 only when the connection fails, so a pass proves the sandbox has no network.
fn run_net_check(args: &[String], settings: &Settings, out: &mut dyn Write) -> Result<u8, String> {
    Flags::parse(args, &[])?;
    let connected = net_check::connect_succeeds(settings.net_target, NET_TIMEOUT);
    let record = Record {
        criterion: "B-OFFLINE",
        pass: !connected,
        typst: None,
        checker: None,
        metrics: vec![
            (
                "connect_attempted",
                Metric::Text(settings.net_target.to_string()),
            ),
            ("timeout_ms", Metric::Number(NET_TIMEOUT.as_millis() as u64)),
            ("connected", Metric::Flag(connected)),
        ],
        detail: if connected {
            "connection succeeded: sandbox not offline"
        } else {
            "connection failed: sandbox offline"
        },
    };
    if writeln!(out, "{}", render_record(&record, &settings.environment)).is_err() {
        return Ok(EXIT_FAILED);
    }
    Ok(if connected { EXIT_FAILED } else { EXIT_PASS })
}

fn export_exit_code(error: &ExportError) -> u8 {
    match error {
        ExportError::DestinationExists(_) => 2,
        ExportError::TypstNotFound(_) => 3,
        ExportError::TimedOut(_) => 4,
        ExportError::Cancelled => 5,
        ExportError::TypstFailed { .. } => 6,
        ExportError::InvalidOutput => 7,
        ExportError::Spawn(_) | ExportError::Io { .. } => EXIT_FAILED,
    }
}

fn report_export_error(error: &ExportError, err: &mut dyn Write) -> u8 {
    match error {
        ExportError::TypstFailed { code, stderr_tail } => {
            let _ = writeln!(err, "typst failed (exit {code:?}):\n{stderr_tail}");
        }
        other => {
            let _ = writeln!(err, "export failed: {other:?}");
        }
    }
    export_exit_code(error)
}

fn run_export(
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    let flags = Flags::parse(
        args,
        &[
            "--source",
            "--destination",
            "--typst",
            "--font-dir",
            "--timeout-ms",
        ],
    )?;
    let timeout_ms = match flags.optional("--timeout-ms")? {
        Some(text) => text
            .parse::<u64>()
            .map_err(|_| format!("--timeout-ms is not a number: {text}"))?,
        None => DEFAULT_EXPORT_TIMEOUT_MS,
    };
    let request = ExportRequest {
        typst: PathBuf::from(flags.optional("--typst")?.unwrap_or(DEFAULT_TYPST)),
        source: PathBuf::from(flags.required("--source")?),
        font_dirs: flags
            .all("--font-dir")
            .into_iter()
            .map(PathBuf::from)
            .collect(),
        destination: PathBuf::from(flags.required("--destination")?),
        timeout: Duration::from_millis(timeout_ms),
    };

    let report = match export_pdf(&request, &CancelFlag::default()) {
        Ok(report) => report,
        Err(error) => return Ok(report_export_error(&error, err)),
    };
    let version = match typst_version(&request.typst) {
        Ok(version) => version,
        Err(error) => return Ok(report_export_error(&error, err)),
    };
    let record = Record {
        criterion: "B-EXPORT",
        pass: true,
        typst: Some(&version),
        checker: None,
        metrics: vec![
            ("bytes", Metric::Number(report.bytes)),
            (
                "elapsed_ms",
                Metric::Number(report.elapsed.as_millis() as u64),
            ),
            ("typst_version", Metric::Text(version.clone())),
            ("warnings", Metric::List(report.warnings)),
            ("mode", Metric::Text("process".to_owned())),
        ],
        detail: "pdf published without overwriting",
    };
    if writeln!(out, "{}", render_record(&record, &settings.environment)).is_err() {
        return Ok(EXIT_FAILED);
    }
    Ok(EXIT_PASS)
}

/// "spellbook <version>" from the locked dependency graph.
fn checker_label() -> String {
    let mut lines = CARGO_LOCK.lines();
    while let Some(line) = lines.next() {
        if line == "name = \"spellbook\"" {
            let version = lines
                .next()
                .and_then(|l| l.strip_prefix("version = \""))
                .and_then(|l| l.strip_suffix('"'));
            return format!("spellbook {}", version.unwrap_or("unknown"));
        }
    }
    "spellbook unknown".to_owned()
}

/// One word per line; a curly apostrophe is normalised to the straight one.
fn personal_words(text: &str) -> PersonalWords {
    PersonalWords(
        text.lines()
            .map(|line| line.trim().replace('’', "'"))
            .filter(|word| !word.is_empty())
            .collect(),
    )
}

fn read_utf8(path: &Path, err: &mut dyn Write) -> Result<String, u8> {
    let bytes = std::fs::read(path).map_err(|source| {
        let _ = writeln!(err, "cannot read {}: {source}", path.display());
        EXIT_TEXT_UNREADABLE
    })?;
    String::from_utf8(bytes).map_err(|_| {
        let _ = writeln!(err, "not valid UTF-8: {}", path.display());
        EXIT_TEXT_UNREADABLE
    })
}

fn run_spell(
    args: &[String],
    settings: &Settings,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    let flags = Flags::parse(args, &["--text", "--dictionary", "--personal-words"])?;
    let text_path = Path::new(flags.required("--text")?);
    let stem = Path::new(flags.required("--dictionary")?);
    let personal_path = flags.optional("--personal-words")?.map(Path::new);

    let text = match read_utf8(text_path, err) {
        Ok(text) => text,
        Err(code) => return Ok(code),
    };
    let personal = match personal_path {
        Some(path) => match read_utf8(path, err) {
            Ok(words) => personal_words(&words),
            Err(code) => return Ok(code),
        },
        None => PersonalWords::default(),
    };
    let dictionary = match spelling::load_dictionary(stem) {
        Ok(dictionary) => dictionary,
        Err(SpellError::DictionaryMissing(path)) => {
            let _ = writeln!(err, "dictionary file missing: {}", path.display());
            return Ok(EXIT_DICTIONARY_MISSING);
        }
        Err(SpellError::DictionaryInvalid { path, reason }) => {
            let _ = writeln!(err, "dictionary refused: {}: {reason}", path.display());
            return Ok(EXIT_DICTIONARY_INVALID);
        }
        Err(SpellError::Io { path, source }) => {
            let _ = writeln!(err, "dictionary I/O error: {}: {source}", path.display());
            return Ok(EXIT_FAILED);
        }
    };

    let (misspellings, words_checked) = spelling::check(&text, &dictionary, &personal);
    let mut output = String::new();
    for found in &misspellings {
        output.push_str("{\"criterion\":\"B-SPELL\",\"word\":");
        push_json_string(&mut output, &found.word);
        output.push_str(&format!(
            ",\"start\":{},\"end\":{}}}\n",
            found.start, found.end
        ));
    }
    let checker = checker_label();
    let summary = Record {
        criterion: "B-SPELL-SUMMARY",
        pass: true,
        typst: None,
        checker: Some(&checker),
        metrics: vec![
            ("flagged", Metric::Number(misspellings.len() as u64)),
            ("words_checked", Metric::Number(words_checked as u64)),
            (
                "dictionary",
                Metric::Text(
                    stem.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                ),
            ),
            ("checker", Metric::Text(checker.clone())),
        ],
        detail: "spell check ran; flagged words are compared by the workflow",
    };
    output.push_str(&render_record(&summary, &settings.environment));
    output.push('\n');
    if out.write_all(output.as_bytes()).is_err() {
        return Ok(EXIT_FAILED);
    }
    Ok(EXIT_PASS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let settings = Settings::from_process_environment();
    let code = run(
        &args,
        &settings,
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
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

        fn fake_typst(&self) -> PathBuf {
            let path = self.path("typst");
            let script = "#!/bin/sh\n\
                case \"$1\" in --version) echo 'typst 0.0.0-test'; exit 0;; esac\n\
                for a; do out=$a; done\n\
                printf '%s' '%PDF-1.7 body' > \"$out\"\n";
            fs::write(&path, script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        fn export_args(&self, typst: &Path) -> Vec<String> {
            let source = self.path("book.typ");
            fs::write(&source, "= Title").unwrap();
            args(&[
                "export",
                "--source",
                source.to_str().unwrap(),
                "--destination",
                self.path("book.pdf").to_str().unwrap(),
                "--typst",
                typst.to_str().unwrap(),
            ])
        }

        fn dictionary_stem(&self) -> PathBuf {
            let stem = self.path("synthetic");
            fs::write(stem.with_extension("aff"), "SET UTF-8\n").unwrap();
            fs::write(stem.with_extension("dic"), "2\ncasa\nbella\n").unwrap();
            stem
        }
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    fn settings(net_target: SocketAddr) -> Settings {
        Settings {
            net_target,
            environment: Environment {
                rustc: "rustc-test".into(),
                backend: "x11-xvfb".into(),
                profile: "debug".into(),
                commit: "0000000".into(),
                runner: "unit-test".into(),
            },
        }
    }

    fn closed_port() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    }

    fn run_cli(list: &[String], net_target: SocketAddr) -> (u8, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run(list, &settings(net_target), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn assert_evidence_line(line: &str, criterion: &str) {
        assert!(line.starts_with("{\"schema\":\"stesura.m3.evidence/1\",\"experiment\":\"b\""));
        assert!(line.contains(&format!("\"criterion\":\"{criterion}\"")));
        for key in [
            "\"result\":",
            "\"kind\":\"automated\"",
            "\"environment\":{",
            "\"metrics\":{",
            "\"detail\":",
        ] {
            assert!(line.contains(key), "{key} missing in {line}");
        }
        assert!(line.ends_with('}'));
    }

    #[test]
    fn net_check_with_reachable_target_exits_1_and_prints_record() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let (code, out, _) = run_cli(&args(&["net-check"]), listener.local_addr().unwrap());
        assert_eq!(code, 1);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 1);
        assert_evidence_line(lines[0], "B-OFFLINE");
        assert!(lines[0].contains("\"connected\":true"));
        assert!(lines[0].contains("\"result\":\"fail\""));
    }

    #[test]
    fn net_check_with_closed_port_exits_0_and_prints_record() {
        let (code, out, _) = run_cli(&args(&["net-check"]), closed_port());
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 1);
        assert_evidence_line(lines[0], "B-OFFLINE");
        assert!(lines[0].contains("\"connected\":false"));
        assert!(lines[0].contains("\"timeout_ms\":2000"));
        assert!(lines[0].contains("\"result\":\"pass\""));
    }

    #[test]
    fn export_success_prints_one_record_and_second_export_exits_2() {
        let fx = Fixture::new();
        let typst = fx.fake_typst();
        let list = fx.export_args(&typst);
        let (code, out, _) = run_cli(&list, closed_port());
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 1);
        assert_evidence_line(lines[0], "B-EXPORT");
        assert!(lines[0].contains("\"mode\":\"process\""));
        assert!(lines[0].contains("\"typst_version\":\"typst 0.0.0-test\""));
        assert!(lines[0].contains("\"typst\":\"typst 0.0.0-test\""));

        let (code, out, err) = run_cli(&list, closed_port());
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert!(!err.is_empty());
    }

    #[test]
    fn export_with_missing_typst_exits_3() {
        let fx = Fixture::new();
        let list = fx.export_args(&fx.path("no-such-typst"));
        let (code, out, _) = run_cli(&list, closed_port());
        assert_eq!(code, 3);
        assert_eq!(out, "");
    }

    #[test]
    fn export_failure_modes_map_to_their_exit_codes() {
        let fx = Fixture::new();
        let failing = fx.path("typst");
        fs::write(&failing, "#!/bin/sh\necho boom >&2\nexit 9\n").unwrap();
        fs::set_permissions(&failing, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(run_cli(&fx.export_args(&failing), closed_port()).0, 6);

        fs::write(
            &failing,
            "#!/bin/sh\nfor a; do out=$a; done\necho junk > \"$out\"\n",
        )
        .unwrap();
        assert_eq!(run_cli(&fx.export_args(&failing), closed_port()).0, 7);

        fs::write(&failing, "#!/bin/sh\nsleep 5\n").unwrap();
        let mut list = fx.export_args(&failing);
        list.extend(args(&["--timeout-ms", "100"]));
        assert_eq!(run_cli(&list, closed_port()).0, 4);
    }

    #[test]
    fn usage_errors_exit_64_with_empty_stdout() {
        let fx = Fixture::new();
        let mut unknown_flag = fx.export_args(&fx.fake_typst());
        unknown_flag.push("--bogus".into());
        let cases = [
            unknown_flag,
            args(&["export", "--destination", "a.pdf"]),
            args(&["export", "--source"]),
            args(&["net-check", "--extra"]),
            args(&["spell", "--text", "t.txt"]),
            args(&["frobnicate"]),
            args(&[]),
        ];
        for case in cases {
            let (code, out, err) = run_cli(&case, closed_port());
            assert_eq!(code, 64, "{case:?}");
            assert_eq!(out, "");
            assert!(!err.is_empty());
        }
    }

    fn spell_args(text: &Path, stem: &Path) -> Vec<String> {
        args(&[
            "spell",
            "--text",
            text.to_str().unwrap(),
            "--dictionary",
            stem.to_str().unwrap(),
        ])
    }

    #[test]
    fn spell_prints_one_flagged_line_then_summary() {
        let fx = Fixture::new();
        let stem = fx.dictionary_stem();
        let text = fx.path("t.txt");
        fs::write(&text, "casa zorbax bella").unwrap();
        let (code, out, _) = run_cli(&spell_args(&text, &stem), closed_port());
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2, "{out}");
        assert_eq!(
            lines[0],
            "{\"criterion\":\"B-SPELL\",\"word\":\"zorbax\",\"start\":5,\"end\":11}"
        );
        assert_evidence_line(lines[1], "B-SPELL-SUMMARY");
        assert!(lines[1].contains("\"flagged\":1"));
        assert!(lines[1].contains("\"words_checked\":3"));
        assert!(lines[1].contains("\"dictionary\":\"synthetic\""));
        assert!(lines[1].contains("\"checker\":\"spellbook "));
    }

    #[test]
    fn spell_personal_words_suppress_flags() {
        let fx = Fixture::new();
        let stem = fx.dictionary_stem();
        let text = fx.path("t.txt");
        fs::write(&text, "casa zorbax").unwrap();
        let personal = fx.path("personal.txt");
        fs::write(&personal, "zorbax\n").unwrap();
        let mut list = spell_args(&text, &stem);
        list.extend(args(&["--personal-words", personal.to_str().unwrap()]));
        let (code, out, _) = run_cli(&list, closed_port());
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 1);
        assert!(out.contains("\"flagged\":0"));
    }

    #[test]
    fn spell_error_exit_codes() {
        let fx = Fixture::new();
        let text = fx.path("t.txt");
        fs::write(&text, "casa").unwrap();

        let missing = fx.path("absent");
        assert_eq!(run_cli(&spell_args(&text, &missing), closed_port()).0, 10);

        let invalid = fx.path("invalid");
        fs::write(invalid.with_extension("aff"), "SET UTF-8\n").unwrap();
        fs::write(invalid.with_extension("dic"), "five\ncasa\n").unwrap();
        assert_eq!(run_cli(&spell_args(&text, &invalid), closed_port()).0, 11);

        let stem = fx.dictionary_stem();
        fs::write(&text, [0x63, 0xff, 0xfe]).unwrap();
        let (code, out, _) = run_cli(&spell_args(&text, &stem), closed_port());
        assert_eq!(code, 12);
        assert_eq!(out, "");
        let absent_text = fx.path("absent.txt");
        assert_eq!(
            run_cli(&spell_args(&absent_text, &stem), closed_port()).0,
            12
        );
    }

    #[test]
    fn json_strings_are_escaped() {
        let mut text = String::new();
        let control = char::from(1);
        push_json_string(&mut text, &format!("a\"b\\c\n{control}é"));
        let expected = format!("\"a\\\"b\\\\c\\n{}u0001é\"", '\\');
        assert_eq!(text, expected);
    }

    #[test]
    fn fixtures_use_no_packages_and_chapter_has_book_geometry() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "typ") {
                let source = fs::read_to_string(&path).unwrap();
                assert!(!source.contains("@preview"), "{}", path.display());
            }
        }
        let chapter = fs::read_to_string(dir.join("chapter.typ")).unwrap();
        assert!(chapter.contains("width: 432pt") && chapter.contains("height: 648pt"));
        assert_eq!(chapter.matches("#pagebreak()").count(), 2);
        for name in ["slow.typ", "font-request.typ"] {
            assert!(dir.join(name).is_file());
        }
    }
}
