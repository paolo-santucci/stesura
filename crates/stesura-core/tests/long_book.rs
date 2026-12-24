//! Acceptance test of the `long_book` example (FR-74, NFR-01): it runs the
//! generator through its command line and reads the result back through the
//! public `Library` API only.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use stesura_core::storage::Library;

const CHAPTERS: usize = 100;
const TARGET_WORDS: usize = 150_000;
const MIDDLE_CHAPTER: usize = 50;

/// Path of the example binary, which `cargo test` builds into
/// `target/<profile>/examples/`. The test binary may sit in `deps/` or, with a
/// separate build directory, several levels below the profile directory, so the
/// search walks up from the test binary to the first ancestor that holds the
/// example.
fn example_path() -> PathBuf {
    let test_binary = std::env::current_exe().expect("test binary path");
    for ancestor in test_binary.ancestors().skip(1) {
        let candidate = ancestor.join("examples").join("long_book");
        if candidate.is_file() {
            return candidate;
        }
    }
    panic!("the long_book example was not built next to {test_binary:?}");
}

fn generate(dir: &Path) -> std::process::Output {
    Command::new(example_path())
        .arg(dir)
        .output()
        .expect("run the long_book example")
}

/// FNV-1a over the book's titles and prose in manifest order. Chapter and
/// book UUIDs are random per run (`Library` assigns them), so the stable
/// content hash covers what the generator decides: order, titles and text.
fn content_hash(dir: &Path) -> (u64, Vec<(Option<String>, String)>) {
    let library = Library::open(dir).expect("open library");
    let listing = library.list().expect("list library");
    assert_eq!(listing.books.len(), 1);
    let opened = library
        .load(listing.books[0].manifest.book.id)
        .expect("load book");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut chapters = Vec::new();
    for chapter in &opened.manifest.chapters {
        let prose = opened.chapter_prose(chapter.id).expect("plain prose");
        let title = chapter.title.clone();
        let mut feed = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        };
        feed(title.as_deref().unwrap_or("\u{0}untitled").as_bytes());
        feed(&[0xff]);
        feed(prose.as_bytes());
        feed(&[0xfe]);
        chapters.push((title, prose));
    }
    (hash, chapters)
}

#[test]
fn long_book_is_deterministic_and_has_the_required_shape() {
    let parent = tempfile::tempdir().expect("temp dir");
    let first = parent.path().join("first");
    let second = parent.path().join("second");
    assert!(generate(&first).status.success());
    assert!(generate(&second).status.success());

    let (first_hash, chapters) = content_hash(&first);
    let (second_hash, _) = content_hash(&second);
    assert_eq!(first_hash, second_hash);

    assert_eq!(chapters.len(), CHAPTERS);
    let words: usize = chapters
        .iter()
        .map(|(_, prose)| prose.split_whitespace().count())
        .sum();
    assert!(
        words.abs_diff(TARGET_WORDS) * 100 <= TARGET_WORDS,
        "word count {words} is not within 1 % of {TARGET_WORDS}"
    );
    assert!(chapters[MIDDLE_CHAPTER].1.is_empty());
    assert!(chapters[CHAPTERS - 1].1.is_empty());
    assert_eq!(
        chapters.iter().filter(|(title, _)| title.is_none()).count(),
        1
    );
    let text: String = chapters.iter().map(|(_, prose)| prose.as_str()).collect();
    assert!(text.contains("È🌱"));
    assert!(text.contains("漢é"));
}

#[test]
fn long_book_refuses_an_existing_directory_and_writes_nothing() {
    let existing = tempfile::tempdir().expect("temp dir");
    let output = generate(existing.path());
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage"), "stderr was: {stderr}");
    assert_eq!(fs::read_dir(existing.path()).expect("read dir").count(), 0);
}

#[test]
fn long_book_refuses_a_missing_parent() {
    let parent = tempfile::tempdir().expect("temp dir");
    let output = generate(&parent.path().join("absent").join("book"));
    assert_eq!(output.status.code(), Some(1));
    assert!(!parent.path().join("absent").exists());
}
