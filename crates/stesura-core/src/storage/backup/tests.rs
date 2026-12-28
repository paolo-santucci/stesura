use super::*;
use crate::storage::journal::fault::fail_at;
use crate::storage::{BookState, VolumeName};
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicUsize, Ordering};

const DEVICE: DeviceId = DeviceId(0x0a1b_2c3d);
const LIMITS: Limits = Limits {
    each: Duration::from_millis(300),
    all: Duration::from_secs(60),
};

fn day(number: u8) -> CutDate {
    CutDate::new(2026, 12, number).unwrap()
}

/// A library with a book of two chapters.
fn fixture() -> (tempfile::TempDir, Library, Uuid) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Fari", "it-IT").unwrap();
    library.save(&mut book, "Perché no?").unwrap();
    library
        .append_chapter(&mut book, Some("Due"), "two")
        .unwrap();
    (root, library, book.manifest.book.id)
}

fn written(outcome: BackupOutcome) -> (PathBuf, Vec<PathBuf>) {
    match outcome {
        BackupOutcome::Written {
            archive,
            unavailable,
        } => (archive, unavailable),
        other => panic!("no backup was written: {other:?}"),
    }
}

fn back_up(library: &Library, number: u8) -> PathBuf {
    let (archive, unavailable) = written(library.back_up(None, DEVICE, day(number)).unwrap());
    assert!(unavailable.is_empty(), "{unavailable:?}");
    archive
}

fn unpack(archive: &Path) -> (tempfile::TempDir, Library) {
    let folder = tempfile::tempdir().unwrap();
    let mut archive = ZipArchive::new(File::open(archive).unwrap()).unwrap();
    archive.extract(folder.path()).unwrap();
    let library = Library::open(folder.path()).unwrap();
    (folder, library)
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn entries(archive: &Path) -> Vec<String> {
    let archive = ZipArchive::new(File::open(archive).unwrap()).unwrap();
    let mut names: Vec<_> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    names.sort();
    names
}

fn touch(folder: &Path, name: ArchiveName) {
    fs::write(folder.join(name.file_name()), "x").unwrap();
}

#[test]
fn an_unpacked_backup_is_the_library_it_came_from() {
    let (root, library, id) = fixture();
    let other = library.create("Altro", "it-IT").unwrap();
    fs::write(root.path().join("library.toml"), "schema_version = 1\n").unwrap();
    // What an import kept, of the library and of a book.
    let kept = [
        Path::new("imported/neo-a/x.png").to_path_buf(),
        Path::new(BOOKS).join(id.to_string()).join("imported/neo/a"),
    ];
    for file in &kept {
        let file = root.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "x").unwrap();
    }
    let name = VolumeName {
        title: "Fari",
        author: None,
        language: "it-IT",
    };
    let volume = library.bind_shelf(id, name).unwrap();
    let archive = back_up(&library, 26);
    assert_eq!(
        archive.file_name().unwrap(),
        "stesura-backup-2026-12-26-0a1b2c3d.zip"
    );

    let (restored_root, restored) = unpack(&archive);
    for file in &kept {
        assert!(restored_root.path().join(file).is_file(), "{file:?}");
    }
    for id in [id, other.manifest.book.id] {
        let (before, after) = (library.load(id).unwrap(), restored.load(id).unwrap());
        assert_eq!(after.manifest, before.manifest);
        assert!(after.document().chapters().eq(before.document().chapters()));
        assert!(after.load_report() == before.load_report());
    }
    assert_eq!(restored.volumes().unwrap(), [volume]);
    restored.volume_pages().load(volume.id).unwrap();
    assert!(restored_root.path().join("library.toml").is_file());
    // It can be written to, like any library.
    let mut book = restored.load(id).unwrap();
    restored.append_chapter(&mut book, None, "three").unwrap();
}

#[test]
fn an_interrupted_save_in_a_backup_can_be_replayed() {
    let (_root, library, id) = fixture();
    let mut book = library.load(id).unwrap();
    // The intent is durable, no file is written.
    fail_at(2);
    assert!(library.append_chapter(&mut book, None, "three").is_err());
    let (_restored_root, restored) = unpack(&back_up(&library, 26));
    assert_eq!(
        restored.list().unwrap().books[0].state,
        BookState::RecoveryPending
    );
    restored.recover_pending(id).unwrap();
    assert_eq!(restored.load(id).unwrap().manifest.chapters.len(), 3);
}

#[test]
fn snapshots_backups_locks_scraps_and_links_stay_out() {
    let (root, library, id) = fixture();
    let book = Path::new(BOOKS).join(id.to_string());
    let elsewhere = tempfile::tempdir().unwrap();
    fs::write(elsewhere.path().join("secret.toml"), "x").unwrap();
    fs::create_dir_all(root.path().join(&book).join("history/one")).unwrap();
    fs::write(root.path().join(&book).join("history/one/book.toml"), "x").unwrap();
    fs::write(root.path().join(&book).join(".tmpA"), "x").unwrap();
    fs::write(root.path().join(&book).join("notes.sync-conflict"), "x").unwrap();
    fs::write(root.path().join("novel.odt"), "x").unwrap();
    symlink(elsewhere.path(), root.path().join(&book).join("link")).unwrap();
    symlink(
        elsewhere.path().join("secret.toml"),
        root.path().join("link.toml"),
    )
    .unwrap();
    back_up(&library, 25);

    let entries = entries(&back_up(&library, 26));
    let book = book.to_str().unwrap();
    assert!(entries.contains(&format!("{book}/book.toml")));
    assert!(entries.contains(&format!("{book}/notes.sync-conflict")));
    for left_out in ["history", ".tmp", "lock", "link", ".zip", ".odt"] {
        assert!(
            !entries.iter().any(|name| name.contains(left_out)),
            "{left_out}: {entries:?}"
        );
    }
}

#[test]
fn a_day_has_one_backup() {
    let (_root, library, _) = fixture();
    assert_eq!(library.last_backup(None, DEVICE).unwrap(), None);
    back_up(&library, 26);
    let again = library.back_up(None, DEVICE, day(26)).unwrap();
    assert_eq!(again, BackupOutcome::AlreadyDone);
    // Another computer on the same folder makes its own.
    let (other, _) = written(library.back_up(None, DeviceId(7), day(26)).unwrap());
    assert!(other.ends_with("stesura-backup-2026-12-26-00000007.zip"));
    assert_eq!(library.last_backup(None, DEVICE).unwrap(), Some(day(26)));
}

#[test]
fn a_library_without_books_makes_no_backup_and_removes_none() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let outcome = library.back_up(None, DEVICE, day(26)).unwrap();
    assert_eq!(outcome, BackupOutcome::NothingToKeep);
    assert!(!library.backup_folder().exists());
}

#[test]
fn fourteen_backups_of_this_device_stay() {
    let (_root, library, _) = fixture();
    for number in 1..=16 {
        back_up(&library, number);
    }
    let folder = library.backup_folder();
    let foreign = ArchiveName {
        day: day(1),
        device: DeviceId(7),
        complete: true,
    };
    touch(&folder, foreign);
    fs::write(folder.join("stesura-backup-mine.zip"), "x").unwrap();
    back_up(&library, 17);

    let names = names(&folder);
    assert!(names.contains(&foreign.file_name()));
    assert!(names.contains(&"stesura-backup-mine.zip".to_owned()));
    let mut days: Vec<_> = archives(&folder, DEVICE).unwrap();
    days.sort_by_key(|name| name.day);
    assert_eq!(days.len(), KEPT);
    assert_eq!(days[0].day, day(4));
}

#[test]
fn an_incomplete_backup_never_replaces_a_complete_one() {
    let (_root, library, _) = fixture();
    for number in 1..=14 {
        back_up(&library, number);
    }
    fn refuse_chapters(path: &Path) -> io::Result<Vec<u8>> {
        if path.extension().is_some_and(|extension| extension == "md") {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fs::read(path)
    }
    let partial = |number| {
        let reader = Reader::with(&library.root, LIMITS, refuse_chapters);
        written(
            library
                .back_up_with(None, DEVICE, day(number), reader)
                .unwrap(),
        )
    };
    let count = |complete| {
        let all = archives(&library.backup_folder(), DEVICE).unwrap();
        all.iter().filter(|name| name.complete == complete).count()
    };
    for number in 15..=30 {
        let (archive, unavailable) = partial(number);
        assert_eq!(unavailable.len(), 2);
        assert!(archive.to_str().unwrap().ends_with("-incomplete.zip"));
        assert!(entries(&archive)
            .iter()
            .any(|name| name.ends_with("book.toml")));
    }
    assert_eq!((count(true), count(false)), (14, 14));
    // The day is tried again, and a complete one takes the place.
    back_up(&library, 30);
    assert_eq!((count(true), count(false)), (14, 13));
}

#[test]
fn a_file_that_does_not_answer_does_not_hold_up_the_rest() {
    let (_root, library, _) = fixture();
    fn hang_on_manifest(path: &Path) -> io::Result<Vec<u8>> {
        if path.ends_with("book.toml") {
            thread::sleep(Duration::from_secs(5));
        }
        fs::read(path)
    }
    let start = Instant::now();
    let reader = Reader::with(&library.root, LIMITS, hang_on_manifest);
    let outcome = library.back_up_with(None, DEVICE, day(26), reader).unwrap();
    let (archive, unavailable) = written(outcome);
    assert!(start.elapsed() < Duration::from_secs(4));
    assert_eq!(unavailable.len(), 1);
    assert!(unavailable[0].ends_with("book.toml"));
    assert_eq!(entries(&archive).len(), 2);
}

#[test]
fn a_book_written_while_it_is_read_is_read_again() {
    static READS: AtomicUsize = AtomicUsize::new(0);
    fn change_once(path: &Path) -> io::Result<Vec<u8>> {
        let data = fs::read(path)?;
        if READS.fetch_add(1, Ordering::SeqCst) == 0 {
            let book = path.parent().unwrap();
            fs::write(book.join("extra.md"), "new")?;
        }
        Ok(data)
    }
    let (_root, library, _) = fixture();
    let reader = Reader::with(&library.root, LIMITS, change_once);
    let outcome = library.back_up_with(None, DEVICE, day(26), reader).unwrap();
    let (archive, unavailable) = written(outcome);
    assert!(unavailable.is_empty());
    assert!(entries(&archive).iter().any(|n| n.ends_with("extra.md")));
}

#[test]
fn a_book_that_never_rests_makes_the_backup_incomplete() {
    fn change_always(path: &Path) -> io::Result<Vec<u8>> {
        let data = fs::read(path)?;
        fs::write(path, [&data[..], b" "].concat())?;
        Ok(data)
    }
    let (_root, library, id) = fixture();
    let reader = Reader::with(&library.root, LIMITS, change_always);
    let outcome = library.back_up_with(None, DEVICE, day(26), reader).unwrap();
    let (_, unavailable) = written(outcome);
    assert_eq!(unavailable, [Path::new(BOOKS).join(id.to_string())]);
}

#[test]
fn a_chosen_folder_must_be_there() {
    let (_root, library, _) = fixture();
    let chosen = tempfile::tempdir().unwrap();
    let missing = chosen.path().join("disk");
    assert!(matches!(
        library.back_up(Some(&missing), DEVICE, day(26)),
        Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound
    ));
    assert!(!missing.exists());
    let (archive, _) = written(
        library
            .back_up(Some(chosen.path()), DEVICE, day(26))
            .unwrap(),
    );
    assert!(archive.starts_with(chosen.path()));
    assert!(!library.backup_folder().exists());
}

#[test]
fn an_interrupted_backup_leaves_the_earlier_ones_and_can_be_made_again() {
    let (_root, library, _) = fixture();
    for number in 1..=14 {
        back_up(&library, number);
    }
    let folder = library.backup_folder();
    let before = names(&folder);
    // Written but without a name yet.
    fail_at(1);
    assert!(library.back_up(None, DEVICE, day(15)).is_err());
    assert_eq!(names(&folder), before);
    // A crash leaves the file behind; the next backup clears it.
    fs::write(folder.join(".stesura-backup-0a1b2c3d-x"), "half").unwrap();
    fs::write(folder.join(".stesura-backup-00000007-x"), "half").unwrap();
    // With its name, and nothing removed yet.
    fail_at(2);
    assert!(library.back_up(None, DEVICE, day(15)).is_err());
    assert_eq!(archives(&folder, DEVICE).unwrap().len(), 15);
    assert!(!folder.join(".stesura-backup-0a1b2c3d-x").exists());
    assert!(folder.join(".stesura-backup-00000007-x").exists());
    back_up(&library, 16);
    assert_eq!(archives(&folder, DEVICE).unwrap().len(), KEPT);
}

#[test]
fn a_damaged_archive_is_not_a_backup() {
    let (_root, library, _) = fixture();
    let archive = back_up(&library, 26);
    let count = entries(&archive).len();
    read_back(&archive, count).unwrap();
    assert!(read_back(&archive, count + 1).is_err());
    let mut data = fs::read(&archive).unwrap();
    // In the content of the first entry, past the 30 bytes of its header.
    let content = 30 + entries(&archive)[0].len();
    data[content + 8] ^= 0xff;
    fs::write(&archive, data).unwrap();
    assert!(read_back(&archive, count).is_err());
}

#[test]
fn only_names_a_backup_writes_are_read() {
    for name in [
        "stesura-backup-2026-12-26-0a1b2c3d.zip",
        "stesura-backup-2026-12-26-0a1b2c3d-incomplete.zip",
    ] {
        assert_eq!(ArchiveName::parse(name).unwrap().file_name(), name);
    }
    for name in [
        "stesura-backup-2026-12-26.zip",
        "stesura-backup-2026-12-26-0A1B2C3D.zip",
        "stesura-backup-2026-13-26-0a1b2c3d.zip",
        "stesura-backup-2026-12-26-0a1b2c3d (1).zip",
    ] {
        assert_eq!(ArchiveName::parse(name), None, "{name}");
    }
    let device = DeviceId::random();
    assert_eq!(DeviceId::parse(&device.to_string()), Some(device));
}
