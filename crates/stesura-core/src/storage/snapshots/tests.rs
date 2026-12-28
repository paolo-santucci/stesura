use super::*;
use crate::storage::journal::fault::fail_at;

/// 2026-12-26T18:04:33Z.
const NOW: i64 = 1_798_308_273;
const DAY: i64 = 86_400;

fn moment(days: i64) -> Moment {
    let seconds = NOW + days * DAY;
    let day = crate::calendar::parse_day(&utc_text(seconds)[..10]).unwrap();
    Moment { seconds, day }
}

/// A book of three chapters, "one", "two" and "three".
fn fixture() -> (tempfile::TempDir, Library, OpenedBook) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Fari", "it-IT").unwrap();
    library.save(&mut book, "one").unwrap();
    for (title, text) in [(Some("Due"), "two"), (None, "three")] {
        library.append_chapter(&mut book, title, text).unwrap();
    }
    let book = library.load(book.manifest.book.id).unwrap();
    (root, library, book)
}

fn take(library: &Library, book: &OpenedBook, kind: SnapshotKind, days: i64) -> SnapshotId {
    let taken = library.take_snapshot(book, kind, moment(days)).unwrap();
    taken.expect("a snapshot was taken").id
}

fn write(library: &Library, book: &mut OpenedBook, chapter: usize, text: &str) {
    let id = book.manifest.chapters[chapter].id;
    library.save_chapter(book, id, text).unwrap();
}

/// The texts of a snapshot in its order, `None` for one that is missing.
fn texts(library: &Library, book: &OpenedBook, id: &SnapshotId) -> Vec<Option<String>> {
    let snapshot = library.read_snapshot(book.manifest.book.id, id).unwrap();
    let text = |chapter: &Chapter| {
        let document = snapshot.chapter(chapter.id)?;
        Some(document.body().visible_text())
    };
    snapshot.chapters().iter().map(text).collect()
}

fn some(texts: &[&str]) -> Vec<Option<String>> {
    texts.iter().map(|text| Some((*text).to_owned())).collect()
}

fn folder(library: &Library, book: &OpenedBook, id: &SnapshotId) -> PathBuf {
    let book = library.books.join(book.manifest.book.id.to_string());
    book.join(HISTORY).join(&id.0)
}

fn chapter_files(folder: &Path) -> usize {
    let names = fs::read_dir(folder).unwrap();
    names
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_str().unwrap().ends_with(".md")
        })
        .count()
}

fn kinds(library: &Library, book: &OpenedBook) -> Vec<SnapshotKind> {
    let list = library.snapshots(book.manifest.book.id).unwrap();
    list.snapshots.iter().map(|info| info.kind).collect()
}

#[test]
fn a_snapshot_keeps_order_titles_and_texts_and_only_what_changed() {
    let (_root, library, mut book) = fixture();
    let first = take(&library, &book, SnapshotKind::Manual, 0);
    let third = book.manifest.chapters[2].id;
    write(&library, &mut book, 1, "due 🌱");
    library.move_chapter(&mut book, third, 0).unwrap();
    library
        .set_chapter_title(&mut book, third, Some("Tre"))
        .unwrap();
    let second = take(&library, &book, SnapshotKind::Manual, 0);

    assert_eq!(
        texts(&library, &book, &first),
        some(&["one", "two", "three"])
    );
    assert_eq!(
        texts(&library, &book, &second),
        some(&["three", "one", "due 🌱"])
    );
    let read = library
        .read_snapshot(book.manifest.book.id, &second)
        .unwrap();
    assert_eq!(read.chapters()[0].title.as_deref(), Some("Tre"));
    assert!(read.is_whole());
    assert_eq!(read.info().words, 3);
    assert_eq!(chapter_files(&folder(&library, &book, &first)), 3);
    assert_eq!(chapter_files(&folder(&library, &book, &second)), 1);
    // The history is no part of what the book is checked against.
    library.load(book.manifest.book.id).unwrap();
    write(&library, &mut book, 0, "three!");
}

#[test]
fn a_manual_snapshot_of_an_unchanged_book_is_not_taken_twice() {
    let (_root, library, mut book) = fixture();
    let again = |book: &OpenedBook| {
        library
            .take_snapshot(book, SnapshotKind::Manual, moment(1))
            .unwrap()
    };
    take(&library, &book, SnapshotKind::Daily, 0);
    // The one of the day goes after a month, so it does not count.
    assert!(again(&book).is_some());
    assert!(again(&book).is_none());
    write(&library, &mut book, 0, "uno");
    assert!(again(&book).is_some());
}

#[test]
fn a_day_begins_once() {
    let (_root, library, mut book) = fixture();
    library.begin_day(&book, moment(0)).unwrap();
    write(&library, &mut book, 0, "uno");
    library.begin_day(&book, moment(0)).unwrap();
    assert_eq!(kinds(&library, &book), [SnapshotKind::Daily]);
    let list = library.snapshots(book.manifest.book.id).unwrap();
    let id = &list.snapshots[0].id;
    assert_eq!(texts(&library, &book, id), some(&["one", "two", "three"]));
    library.begin_day(&book, moment(1)).unwrap();
    assert_eq!(kinds(&library, &book), [SnapshotKind::Daily; 2]);
}

#[test]
fn after_thirty_days_only_the_manual_ones_stay_and_they_stay_whole() {
    let (_root, library, mut book) = fixture();
    library.begin_day(&book, moment(0)).unwrap();
    take(&library, &book, SnapshotKind::BeforeRestore, 0);
    write(&library, &mut book, 0, "uno");
    let manual = take(&library, &book, SnapshotKind::Manual, 1);
    assert_eq!(chapter_files(&folder(&library, &book, &manual)), 1);
    write(&library, &mut book, 1, "due");

    // Thirty days to the second is not more than thirty days.
    library.begin_day(&book, moment(30)).unwrap();
    assert_eq!(kinds(&library, &book).len(), 4);
    library.begin_day(&book, moment(31)).unwrap();
    assert_eq!(
        kinds(&library, &book),
        [
            SnapshotKind::Daily,
            SnapshotKind::Daily,
            SnapshotKind::Manual
        ]
    );
    assert_eq!(
        texts(&library, &book, &manual),
        some(&["uno", "two", "three"])
    );
}

#[test]
fn nothing_goes_while_a_folder_may_be_a_snapshot_on_its_way() {
    let (_root, library, book) = fixture();
    library.begin_day(&book, moment(0)).unwrap();
    // Another computer's snapshot, whose record the sync tool has yet to bring.
    let arriving = folder(&library, &book, &SnapshotId::new(moment(40).seconds));
    fs::create_dir(&arriving).unwrap();
    library.begin_day(&book, moment(40)).unwrap();
    assert_eq!(kinds(&library, &book).len(), 2);
    assert!(arriving.exists());
    // It is not here yet, which is no damage to tell the author of.
    assert_eq!(
        library.snapshots(book.manifest.book.id).unwrap().unreadable,
        0
    );
    // A month later it is what an interruption left, and goes with the rest.
    library.begin_day(&book, moment(71)).unwrap();
    assert_eq!(kinds(&library, &book).len(), 1);
    assert!(!arriving.exists());
}

#[test]
fn deleting_a_snapshot_leaves_the_others_whole() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let first = take(&library, &book, SnapshotKind::Manual, 0);
    write(&library, &mut book, 0, "uno");
    let second = take(&library, &book, SnapshotKind::Manual, 0);
    write(&library, &mut book, 0, "eins");
    let third = take(&library, &book, SnapshotKind::Manual, 0);

    // A trash that refuses keeps the snapshot.
    let refused = library.delete_snapshot(id, &first, |_| Err(io::Error::other("no trash")));
    assert!(matches!(refused, Err(Error::Io(_))));
    assert_eq!(library.snapshots(id).unwrap().snapshots.len(), 3);

    let trash = tempfile::tempdir().unwrap();
    let trashed = trash.path().join("first");
    let origin = folder(&library, &book, &first);
    library
        .delete_snapshot(id, &first, |dir| fs::rename(dir, &trashed))
        .unwrap();
    let second_texts = some(&["uno", "two", "three"]);
    assert_eq!(texts(&library, &book, &second), second_texts);
    assert_eq!(
        texts(&library, &book, &third),
        some(&["eins", "two", "three"])
    );
    assert!(matches!(
        library.read_snapshot(id, &first),
        Err(Error::InvalidLocation)
    ));
    // Put back from the trash, it is whole again.
    fs::rename(&trashed, &origin).unwrap();
    assert_eq!(
        texts(&library, &book, &first),
        some(&["one", "two", "three"])
    );
}

#[test]
fn a_damaged_text_is_reported_and_replaced_by_the_next_snapshot() {
    let (_root, library, book) = fixture();
    let first = take(&library, &book, SnapshotKind::Daily, 0);
    let chapter = book.manifest.chapters[0].id;
    let file = folder(&library, &book, &first).join(chapter_name(ChapterKind::Chapter, chapter));
    fs::write(&file, "0ne").unwrap();
    let read = library
        .read_snapshot(book.manifest.book.id, &first)
        .unwrap();
    assert!(!read.is_whole());
    assert!(read.chapter(chapter).is_none());
    // The next one does not count on the damaged file, and heals this one.
    let second = take(&library, &book, SnapshotKind::Manual, 0);
    assert_eq!(chapter_files(&folder(&library, &book, &second)), 1);
    assert_eq!(
        texts(&library, &book, &first),
        some(&["one", "two", "three"])
    );
}

#[test]
fn links_and_foreign_names_are_not_followed() {
    let (root, library, book) = fixture();
    let id = book.manifest.book.id;
    let first = take(&library, &book, SnapshotKind::Manual, 0);
    let dir = folder(&library, &book, &first);
    let copy = dir.with_file_name(format!("{} (conflicted copy)", first.0));
    fs::create_dir(&copy).unwrap();
    std::os::unix::fs::symlink(&dir, dir.with_file_name("20261226T180433Z-00000000")).unwrap();
    assert_eq!(library.snapshots(id).unwrap().snapshots.len(), 1);
    assert_eq!(library.snapshots(id).unwrap().unreadable, 0);

    let outside = root.path().join("outside");
    fs::rename(dir.parent().unwrap(), &outside).unwrap();
    std::os::unix::fs::symlink(&outside, dir.parent().unwrap()).unwrap();
    assert!(matches!(library.snapshots(id), Err(Error::InvalidSnapshot)));
    let refused = library.take_snapshot(&book, SnapshotKind::Manual, moment(0));
    assert!(matches!(refused, Err(Error::InvalidSnapshot)));
}

#[test]
fn a_snapshot_of_another_book_is_refused() {
    let (_root, library, book) = fixture();
    let other = library.create("Altro", "it-IT").unwrap();
    let taken = take(&library, &book, SnapshotKind::Manual, 0);
    let from = folder(&library, &book, &taken);
    let to = folder(&library, &other, &taken);
    fs::create_dir(to.parent().unwrap()).unwrap();
    fs::rename(from, to).unwrap();
    let read = library.read_snapshot(other.manifest.book.id, &taken);
    assert!(matches!(read, Err(Error::InvalidSnapshot)));
}

#[test]
fn an_interrupted_snapshot_is_no_snapshot_and_harms_none() {
    let mut points = 0;
    for k in 1.. {
        let (_root, library, mut book) = fixture();
        let first = take(&library, &book, SnapshotKind::Manual, 0);
        write(&library, &mut book, 0, "uno");
        let book_dir = library.books.join(book.manifest.book.id.to_string());
        let history = History::read(&book_dir).unwrap();
        let record = record_of(&book, SnapshotKind::Manual, moment(0)).unwrap();
        let dir = history.dir.join(&SnapshotId::new(NOW).0);
        // Written directly: a process that dies cleans nothing up.
        fail_at(k);
        let finished = write_snapshot(&history, &book, &record, &dir).is_ok();
        fail_at(usize::MAX);
        let list = library.snapshots(book.manifest.book.id).unwrap();
        // Listed once its record is there, and never as a damaged one.
        let recorded = usize::from(dir.join(RECORD).exists());
        assert_eq!(list.snapshots.len(), 1 + recorded, "point {k}");
        assert_eq!(list.unreadable, 0, "point {k}");
        assert_eq!(
            texts(&library, &book, &first),
            some(&["one", "two", "three"])
        );
        let next = library
            .take_snapshot(&book, SnapshotKind::BeforeRestore, moment(0))
            .unwrap()
            .unwrap();
        assert_eq!(
            texts(&library, &book, &next.id),
            some(&["uno", "two", "three"])
        );
        if finished {
            points = k - 1;
            break;
        }
    }
    assert_eq!(points, 3);
}

#[test]
fn an_interrupted_thinning_loses_no_text_and_finishes_later() {
    for k in 1.. {
        let (_root, library, mut book) = fixture();
        library.begin_day(&book, moment(0)).unwrap();
        write(&library, &mut book, 0, "uno");
        library.begin_day(&book, moment(1)).unwrap();
        write(&library, &mut book, 1, "due");
        let manual = take(&library, &book, SnapshotKind::Manual, 2);
        let whole = some(&["uno", "due", "three"]);
        let book_dir = library.books.join(book.manifest.book.id.to_string());

        fail_at(k);
        let finished = History::read(&book_dir)
            .unwrap()
            .thin(moment(60).seconds)
            .is_ok();
        fail_at(usize::MAX);
        assert_eq!(texts(&library, &book, &manual), whole, "point {k}");
        // What is left of the others is whole too.
        for info in library.snapshots(book.manifest.book.id).unwrap().snapshots {
            let read = library
                .read_snapshot(book.manifest.book.id, &info.id)
                .unwrap();
            assert!(read.is_whole(), "point {k}");
        }

        History::read(&book_dir)
            .unwrap()
            .thin(moment(60).seconds)
            .unwrap();
        assert_eq!(texts(&library, &book, &manual), whole, "point {k}");
        assert_eq!(fs::read_dir(book_dir.join(HISTORY)).unwrap().count(), 1);
        if finished {
            assert!(k > 5, "the run reached only {k} points");
            break;
        }
    }
}

#[test]
fn names_say_when_and_never_repeat() {
    let (one, two) = (SnapshotId::new(NOW), SnapshotId::new(NOW));
    assert_ne!(one, two);
    assert!(one.0.starts_with("20261226T180433Z-"));
    assert_eq!(one.stamp(), Some(NOW));
    assert_eq!(SnapshotId::parse(&one.0), Some(one));
    for name in [
        "",
        "x",
        "20261226T180433Z",
        "20261226T180433Z-XYZ",
        "é-12345678",
    ] {
        assert_eq!(SnapshotId::parse(name), None, "{name}");
    }
}

/// The list takes no lock, so a snapshot can go to the trash between the look at its
/// record and the reading of it.
#[test]
fn the_list_can_be_read_while_a_snapshot_goes() {
    let (root, library, book) = fixture();
    let id = book.manifest.book.id;
    let folder = folder(
        &library,
        &book,
        &take(&library, &book, SnapshotKind::Manual, 0),
    );
    let trash = root.path().join("trash");
    std::thread::scope(|scope| {
        // Leaves and comes back many times, so that the reader meets every moment of it.
        let moving = scope.spawn(|| {
            for _ in 0..20_000 {
                fs::rename(&folder, &trash).unwrap();
                fs::rename(&trash, &folder).unwrap();
            }
        });
        while !moving.is_finished() {
            let list = library.snapshots(id).unwrap();
            assert_eq!(list.unreadable, 0);
        }
    });
    assert_eq!(library.snapshots(id).unwrap().snapshots.len(), 1);
}
