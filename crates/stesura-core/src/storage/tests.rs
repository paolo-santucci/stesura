use super::*;
use crate::Error;

fn library() -> (tempfile::TempDir, Library) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    (root, library)
}

#[test]
fn create_save_reopen_and_identical_save() {
    let (root, library) = library();
    let mut book = library.create("Il ponte", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let prose = "Elisa arrivò.\n«Sono qui». 🌱\n";
    library.save(&mut book, prose).unwrap();
    let path = library
        .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
        .unwrap();
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    library.save(&mut book, prose).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
    let reopened = Library::open(root.path()).unwrap().load(id).unwrap();
    assert_eq!(reopened.prose().unwrap(), prose);
    assert_eq!(reopened.manifest, book.manifest);
    let listing = library.list().unwrap();
    assert_eq!(
        listing,
        LibraryListing {
            books: vec![ListedBook {
                manifest: book.manifest,
                state: BookState::Openable
            }],
            damaged: vec![],
        }
    );
}

#[test]
fn detected_external_change_is_not_overwritten() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let path = library
        .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
        .unwrap();
    fs::write(&path, "outside").unwrap();
    for _ in 0..2 {
        let result = library.save(&mut book, "local");
        assert!(matches!(result, Err(Error::ExternalChange)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "outside");
    }
}

#[test]
fn symlink_chapter_is_rejected() {
    let (root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let path = library
        .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
        .unwrap();
    let outside = root.path().join("outside");
    fs::write(&outside, "untouched").unwrap();
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&outside, &path).unwrap();
    assert!(matches!(
        library.load(book.manifest.book.id),
        Err(Error::InvalidBook)
    ));
    assert!(matches!(
        library.save(&mut book, "local"),
        Err(Error::ExternalChange)
    ));
    assert_eq!(fs::read_to_string(outside).unwrap(), "untouched");
}

#[test]
fn title_is_never_used_as_path() {
    let (_root, library) = library();
    let first = library.create("../same", "it-IT").unwrap();
    let second = library.create("../same", "it-IT").unwrap();
    assert_ne!(first.manifest.book.id, second.manifest.book.id);
    let listing = library.list().unwrap();
    assert_eq!(listing.books.len(), 2);
    assert!(listing.damaged.is_empty());
}

/// Replaces the whole-book rejection: such a chapter now loads typed, its
/// prose is protected and the legacy save refuses to flatten it.
#[test]
fn heading_chapter_loads_is_saved_unchanged_and_refuses_prose_writing() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    let path = library.chapter_path(id, chapter).unwrap();
    let source = "# Titolo\n\n*existing formatting*";
    fs::write(&path, source).unwrap();
    book = library.load(id).unwrap();
    assert!(matches!(book.prose(), Err(Error::ProtectedContent)));
    let before = snapshot(path.parent().unwrap());

    // Saving the loaded document as it is writes nothing.
    let same = book.document().clone();
    library.save_document(&mut book, &same).unwrap();
    assert_eq!(snapshot(path.parent().unwrap()), before);

    for result in [
        library.save(&mut book, "flattened"),
        library.save_chapter(&mut book, chapter, source),
    ] {
        assert!(matches!(result, Err(Error::ProtectedContent)));
    }
    assert_eq!(snapshot(path.parent().unwrap()), before);
    assert_eq!(fs::read_to_string(path).unwrap(), source);
}

#[test]
fn equal_prose_writes_nothing_and_changed_prose_writes_only_that_chapter() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    let dir = library.books.join(id.to_string());
    library.save(&mut book, "uno\ndue").unwrap();
    let before = snapshot(&dir);

    library.save(&mut book, "uno\ndue").unwrap();
    assert_eq!(snapshot(&dir), before);

    library.save(&mut book, "uno\ntre").unwrap();
    let after = snapshot(&dir);
    let changed: Vec<_> = before
        .iter()
        .zip(&after)
        .filter(|(old, new)| old != new)
        .collect();
    assert_eq!(changed.len(), 1);
    assert!(changed[0].0 .0.ends_with(format!("{chapter}.md")));
    assert_eq!(library.load(id).unwrap().prose().unwrap(), "uno\ntre");
}

#[test]
fn external_edit_then_title_change_is_an_external_change() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    let path = library.chapter_path(id, chapter).unwrap();
    fs::write(&path, "outside").unwrap();
    let before = snapshot(&library.books.join(id.to_string()));

    let result = library.set_chapter_title(&mut book, chapter, Some("Nuovo"));

    assert!(matches!(result, Err(Error::ExternalChange)));
    assert_eq!(snapshot(&library.books.join(id.to_string())), before);
    assert_eq!(book.manifest.chapters[0].title, None);
}

#[test]
fn append_and_metadata_changes_keep_the_handle_usable() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let first = book.manifest.chapters[0].id;
    let second = library
        .append_chapter(&mut book, Some(" Due "), "due\ntre")
        .unwrap();
    library
        .set_chapter_title(&mut book, first, Some("Uno"))
        .unwrap();
    library.move_chapter(&mut book, second, 0).unwrap();
    library.save_chapter(&mut book, first, "uno").unwrap();

    let saved = library.load(book.manifest.book.id).unwrap();
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(saved.manifest.chapters[0].id, second);
    assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("Due"));
    assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Uno"));
    assert_eq!(saved.chapter_prose(second).unwrap(), "due\ntre");
    assert_eq!(saved.chapter_prose(first).unwrap(), "uno");
    assert_eq!(book.chapter_prose(second).unwrap(), "due\ntre");
    assert_eq!(book.document(), saved.document());
}

#[test]
fn chapters_reopen_in_order_and_keep_ids_and_file_names() {
    let (root, library) = library();
    let mut book = library.create("Il ponte", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library
        .save_chapter(&mut book, first, "Prima scena.")
        .unwrap();
    let second = library
        .append_chapter(&mut book, Some("Il ritorno"), "È l’alba. 🌱\n")
        .unwrap();
    let first_path = library.chapter_path(id, first).unwrap();
    let second_path = library.chapter_path(id, second).unwrap();
    let first_time = fs::metadata(&first_path).unwrap().modified().unwrap();
    let second_time = fs::metadata(&second_path).unwrap().modified().unwrap();
    library
        .set_chapter_title(&mut book, first, Some("Il ponte"))
        .unwrap();
    library.move_chapter(&mut book, second, 0).unwrap();
    assert_eq!(
        fs::metadata(&first_path).unwrap().modified().unwrap(),
        first_time
    );
    assert_eq!(
        fs::metadata(&second_path).unwrap().modified().unwrap(),
        second_time
    );
    let reopened = Library::open(root.path()).unwrap().load(id).unwrap();
    assert_eq!(reopened.manifest.chapters[0].id, second);
    assert_eq!(reopened.manifest.chapters[1].id, first);
    assert_eq!(
        reopened.manifest.chapters[1].title.as_deref(),
        Some("Il ponte")
    );
    assert_eq!(reopened.chapter_prose(first).unwrap(), "Prima scena.");
    assert_eq!(reopened.chapter_prose(second).unwrap(), "È l’alba. 🌱\n");
    assert!(matches!(
        reopened.prose(),
        Err(Error::MultiChapterUnsupported)
    ));
}

#[test]
fn chapter_save_does_not_rewrite_other_chapters_or_manifest() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let first = book.manifest.chapters[0].id;
    let second = library.append_chapter(&mut book, None, "Two").unwrap();
    let first_path = library.chapter_path(book.manifest.book.id, first).unwrap();
    let manifest_path = library
        .books
        .join(book.manifest.book.id.to_string())
        .join("book.toml");
    let first_time = fs::metadata(&first_path).unwrap().modified().unwrap();
    let manifest_time = fs::metadata(&manifest_path).unwrap().modified().unwrap();
    assert!(matches!(
        library.save(&mut book, "unsafe single-chapter save"),
        Err(Error::MultiChapterUnsupported)
    ));
    library.save_chapter(&mut book, second, "Updated").unwrap();
    assert_eq!(
        fs::metadata(&first_path).unwrap().modified().unwrap(),
        first_time
    );
    assert_eq!(
        fs::metadata(&manifest_path).unwrap().modified().unwrap(),
        manifest_time
    );
    assert_eq!(
        library
            .load(book.manifest.book.id)
            .unwrap()
            .chapter_prose(second)
            .unwrap(),
        "Updated"
    );
}

#[test]
fn external_change_in_another_chapter_blocks_mutations() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let first = book.manifest.chapters[0].id;
    let second = library.append_chapter(&mut book, None, "Two").unwrap();
    let path = library.chapter_path(book.manifest.book.id, second).unwrap();
    fs::write(&path, "outside").unwrap();
    assert!(matches!(
        library.save_chapter(&mut book, first, "local"),
        Err(Error::ExternalChange)
    ));
    assert!(library.move_chapter(&mut book, first, 1).is_err());
    assert!(library.append_chapter(&mut book, None, "Three").is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "outside");
    assert_eq!(book.chapter_prose(first).unwrap(), "");
}

#[test]
fn missing_chapter_and_duplicate_manifest_id_are_rejected() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let second = library.append_chapter(&mut book, None, "Two").unwrap();
    fs::remove_file(library.chapter_path(id, second).unwrap()).unwrap();
    assert!(matches!(library.load(id), Err(Error::Io(_))));
    assert!(matches!(
        library.set_chapter_title(&mut book, second, Some("new")),
        Err(Error::ExternalChange)
    ));
    let mut duplicate = book.manifest.clone();
    duplicate.chapters.push(duplicate.chapters[0].clone());
    fs::write(
        library.books.join(id.to_string()).join("book.toml"),
        toml::to_string_pretty(&duplicate).unwrap(),
    )
    .unwrap();
    assert!(matches!(library.manifest(id), Err(Error::InvalidBook)));
}

/// Every file below `dir` with its bytes, except the lock that readers create.
pub(super) fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    // Depth-first walk; the result is sorted so that two snapshots compare.
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if !path.ends_with(".write-lock") {
                files.push((path.clone(), fs::read(path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn broken_manifest_is_invalid_and_its_text_is_not_reported() {
    let (_root, library) = library();
    let id = library.create("Book", "en").unwrap().manifest.book.id;
    let dir = library.books.join(id.to_string());
    fs::write(dir.join("book.toml"), "title = SEGRETO-7f3a [").unwrap();
    let before = snapshot(&dir);
    let listing = library.list().unwrap();
    assert!(listing.books.is_empty());
    assert_eq!(
        listing.damaged,
        vec![DamagedBook {
            id,
            reason: DamageReason::InvalidManifest
        }]
    );
    assert!(!format!("{listing:?}").contains("SEGRETO-7f3a"));
    let error = library.load(id).err().unwrap();
    assert!(matches!(error, Error::InvalidBook), "{error:?}");
    assert!(!format!("{error} {error:?}").contains("SEGRETO-7f3a"));
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn unreadable_books_are_classified_and_left_unchanged() {
    let (_root, library) = library();
    let book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let dir = library.books.join(id.to_string());

    let mut mismatched = book.manifest.clone();
    mismatched.book.id = Uuid::new_v4();
    let mut duplicate = book.manifest.clone();
    duplicate.chapters.push(duplicate.chapters[0].clone());
    let mut control = book.manifest.clone();
    control.chapters[0].title = Some("a\u{7}b".into());
    for manifest in [mismatched, duplicate, control] {
        let source = toml::to_string_pretty(&manifest).unwrap();
        fs::write(dir.join("book.toml"), source).unwrap();
        let before = snapshot(&dir);
        assert!(matches!(library.load(id), Err(Error::InvalidBook)));
        assert_eq!(
            library.list().unwrap(),
            LibraryListing {
                books: vec![],
                damaged: vec![DamagedBook {
                    id,
                    reason: DamageReason::InvalidManifest
                }],
            }
        );
        assert_eq!(snapshot(&dir), before);
    }
}

#[test]
fn created_book_has_schema_version_2() {
    let (_root, library) = library();
    let book = library.create("Book", "en").unwrap();
    let dir = library.books.join(book.manifest.book.id.to_string());
    assert_eq!(book.manifest.schema_version, 2);
    let source = fs::read_to_string(dir.join("book.toml")).unwrap();
    assert!(source.starts_with("schema_version = 2\n"), "{source}");
}

/// Replaces the stored golden (version 1) assertion: such a book is now
/// refused as unsupported and left byte for byte as it was (D-08, NFR-06).
#[test]
fn load_refuses_version_1_without_modifying_files() {
    let (_root, library) = library();
    let book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let dir = library.books.join(id.to_string());
    let path = dir.join("book.toml");
    let source = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        source.replacen("schema_version = 2", "schema_version = 1", 1),
    )
    .unwrap();
    let before = snapshot(&dir);

    assert!(matches!(library.load(id), Err(Error::UnsupportedVersion)));
    assert_eq!(
        library.list().unwrap(),
        LibraryListing {
            books: vec![],
            damaged: vec![DamagedBook {
                id,
                reason: DamageReason::UnsupportedVersion
            }],
        }
    );
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn rejected_titles_create_nothing() {
    let (_root, library) = library();
    for title in ["", "   ", "a\u{7}b"] {
        let result = library.create(title, "en");
        assert!(matches!(result, Err(Error::InvalidTitle)), "{title:?}");
    }
    assert_eq!(fs::read_dir(&library.books).unwrap().count(), 0);
    assert_eq!(
        library.list().unwrap(),
        LibraryListing {
            books: vec![],
            damaged: vec![],
        }
    );
}

#[test]
fn refused_saves_report_their_cause_and_write_nothing() {
    let (_root, library) = library();
    let mut book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let dir = library.books.join(id.to_string());
    let before = snapshot(&dir);
    for prose in ["a\r\nb", "a\0b", "a\u{FFFC}b"] {
        let result = library.save(&mut book, prose);
        assert!(matches!(result, Err(Error::UnsupportedText)), "{prose:?}");
    }
    assert_eq!(snapshot(&dir), before);

    let path = library
        .chapter_path(id, book.manifest.chapters[0].id)
        .unwrap();
    fs::remove_file(&path).unwrap();
    let error = library.save(&mut book, "local").unwrap_err();
    assert!(matches!(error, Error::ExternalChange), "{error:?}");
    assert!(!path.exists());
}

#[test]
fn root_that_is_not_a_directory_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("file");
    fs::write(&file, "").unwrap();
    assert!(matches!(Library::open(&file), Err(Error::Io(_))));

    let target = root.path().join("target");
    fs::create_dir(&target).unwrap();
    let linked = root.path().join("linked");
    fs::create_dir(&linked).unwrap();
    std::os::unix::fs::symlink(&target, linked.join("books")).unwrap();
    assert!(matches!(Library::open(&linked), Err(Error::InvalidBook)));
}

fn book_dir(library: &Library, id: Uuid) -> PathBuf {
    library.books.join(id.to_string())
}

/// A book of `count` chapters: an empty first one, then chapters holding `"x"`.
fn book_with(library: &Library, count: usize) -> OpenedBook {
    let mut book = library.create("Book", "en").unwrap();
    for _ in 1..count {
        library.append_chapter(&mut book, None, "x").unwrap();
    }
    book
}

fn put(dir: &Path, relative: &str, bytes: &[u8]) {
    let path = dir.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// Loads a book that must be refused, checks the files stayed byte for byte
/// as they were, and returns the error.
fn refused(library: &Library, id: Uuid) -> Error {
    let before = snapshot(&book_dir(library, id));
    let error = library.load(id).err().expect("load must fail");
    assert_eq!(snapshot(&book_dir(library, id)), before, "{error:?}");
    error
}

#[test]
fn golden_sources_load_typed_and_serialise_back_unchanged() {
    for source in [
        "# Titolo",
        "- uno\n- due",
        "| a | b |\n|---|---|\n| 1 | 2 |",
        "[x](https://example.org)",
        "riga\r\nriga",
        "*enfasi*",
    ] {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        put(
            &book_dir(&library, id),
            &chapter_file(chapter),
            source.as_bytes(),
        );

        let loaded = library.load(id).unwrap();

        let typed = loaded.document().chapters().next().unwrap();
        assert_eq!(crate::markdown::serialise_chapter(typed), source);
        assert!(
            matches!(loaded.prose(), Err(Error::ProtectedContent)),
            "{source:?}"
        );
        assert!(matches!(
            loaded.chapter_prose(chapter),
            Err(Error::ProtectedContent)
        ));
    }
}

#[test]
fn mixed_book_loads_with_only_the_structured_chapter_protected() {
    let (_root, library) = library();
    let book = book_with(&library, 3);
    let id = book.manifest.book.id;
    let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
    let source = "# Titolo\n\n| a | b |\n|---|---|\n| 1 | 2 |";
    put(
        &book_dir(&library, id),
        &chapter_file(ids[1]),
        source.as_bytes(),
    );

    let loaded = library.load(id).unwrap();

    assert_eq!(loaded.document().chapters().count(), 3);
    assert_eq!(loaded.chapter_prose(ids[0]).unwrap(), "");
    assert!(matches!(
        loaded.chapter_prose(ids[1]),
        Err(Error::ProtectedContent)
    ));
    assert_eq!(loaded.chapter_prose(ids[2]).unwrap(), "x");
    let middle = loaded.document().chapters().nth(1).unwrap();
    assert_eq!(crate::markdown::serialise_chapter(middle), source);
}

#[test]
fn non_utf8_files_are_invalid_encoding_and_change_nothing() {
    let notes_index = |note: Uuid| {
        format!("schema_version = 2\n[[notes]]\nid = \"{note}\"\ntarget = {{ kind = \"book\" }}\n")
    };
    for case in ["chapter", "note body", "sidecar"] {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let dir = book_dir(&library, id);
        let note = Uuid::new_v4();
        match case {
            "chapter" => put(
                &dir,
                &chapter_file(book.manifest.chapters[0].id),
                &[0xff, 0xfe],
            ),
            "note body" => {
                put(&dir, "notes/index.toml", notes_index(note).as_bytes());
                put(&dir, &format!("notes/{note}.md"), &[0xc3, 0x28]);
            }
            _ => put(&dir, "notes/index.toml", &[0xff]),
        }
        assert!(
            matches!(refused(&library, id), Error::InvalidEncoding),
            "{case}"
        );
    }
}

#[test]
fn missing_chapter_and_missing_listed_body_are_not_found() {
    let (_root, library) = library();
    let book = book_with(&library, 2);
    let id = book.manifest.book.id;
    let dir = book_dir(&library, id);
    fs::remove_file(dir.join(chapter_file(book.manifest.chapters[1].id))).unwrap();
    let error = refused(&library, id);
    assert!(
        matches!(&error, Error::Io(source) if source.kind() == io::ErrorKind::NotFound),
        "{error:?}"
    );

    let (_other_root, other) = super::tests::library();
    let book = other.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let darling = Uuid::new_v4();
    let index = format!("schema_version = 2\n[[darlings]]\nid = \"{darling}\"\n");
    put(
        &book_dir(&other, id),
        "darlings/index.toml",
        index.as_bytes(),
    );
    let error = refused(&other, id);
    assert!(
        matches!(&error, Error::Io(source) if source.kind() == io::ErrorKind::NotFound),
        "{error:?}"
    );
}

#[test]
fn sidecar_of_another_version_is_unsupported_and_change_nothing() {
    for file in ["notes/index.toml", "darlings/index.toml"] {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        put(
            &book_dir(&library, id),
            file,
            b"schema_version = 3\nfuture = true\n",
        );
        assert!(
            matches!(refused(&library, id), Error::UnsupportedVersion),
            "{file}"
        );
    }
}

#[test]
fn malformed_or_duplicate_sidecars_are_invalid_sidecar() {
    let twice = |table: &str, entry: &str| {
        format!("schema_version = 2\n[[{table}]]\n{entry}\n[[{table}]]\n{entry}\n")
    };
    let id = Uuid::new_v4();
    let cases = [
        ("notes/index.toml", "not toml [".to_owned()),
        ("darlings/index.toml", String::new()),
        (
            "notes/index.toml",
            twice(
                "notes",
                &format!("id = \"{id}\"\ntarget = {{ kind = \"book\" }}"),
            ),
        ),
        (
            "darlings/index.toml",
            twice("darlings", &format!("id = \"{id}\"")),
        ),
    ];
    for (file, text) in cases {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let book_id = book.manifest.book.id;
        put(&book_dir(&library, book_id), file, text.as_bytes());
        assert!(
            matches!(refused(&library, book_id), Error::InvalidSidecar),
            "{file}: {text}"
        );
    }
}

#[test]
fn pending_intent_is_recovery_required_and_change_nothing() {
    let (_root, library) = library();
    let book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    put(
        &book_dir(&library, id),
        ".pending-save.toml",
        b"version = 1\n",
    );
    assert!(matches!(refused(&library, id), Error::RecoveryRequired));
}

#[test]
fn sidecars_and_listed_bodies_load_and_unlisted_bodies_are_ignored() {
    let (_root, library) = library();
    let book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    let dir = book_dir(&library, id);
    let (note, darling, stray) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    put(
        &dir,
        "notes/index.toml",
        format!(
            "schema_version = 2\n[[notes]]\nid = \"{note}\"\ntarget = {{ kind = \"chapter\", id = \"{chapter}\" }}\n"
        )
        .as_bytes(),
    );
    put(&dir, &format!("notes/{note}.md"), b"# Nota");
    put(
        &dir,
        "darlings/index.toml",
        format!("schema_version = 2\n[[darlings]]\nid = \"{darling}\"\n").as_bytes(),
    );
    put(&dir, &format!("darlings/{darling}.md"), "È 🌱".as_bytes());
    put(&dir, &format!("notes/{stray}.md"), &[0xff]);
    let before = snapshot(&dir);

    let loaded = library.load(id).unwrap();

    let document = loaded.document();
    assert_eq!(document.notes().len(), 1);
    assert_eq!(document.notes()[0].id.uuid(), note);
    assert_eq!(
        crate::markdown::serialise_body(&document.notes()[0].body),
        "# Nota"
    );
    assert_eq!(document.darlings().len(), 1);
    assert_eq!(document.darlings()[0].body.visible_text(), "È 🌱");
    assert_eq!(snapshot(&dir), before);
    library.verify_baseline(&loaded).unwrap();
}

#[test]
fn baseline_reports_external_change_to_any_recorded_file() {
    let (_root, library) = library();
    let book = library.create("Book", "en").unwrap();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, id);
    let loaded = library.load(id).unwrap();
    library.verify_baseline(&loaded).unwrap();

    // The sidecar was absent at load; creating it is a change.
    put(&dir, "notes/index.toml", b"schema_version = 2\n");
    assert!(matches!(
        library.verify_baseline(&loaded),
        Err(Error::ExternalChange)
    ));
    fs::remove_file(dir.join("notes/index.toml")).unwrap();
    library.verify_baseline(&loaded).unwrap();

    put(
        &dir,
        &chapter_file(loaded.manifest.chapters[0].id),
        b"outside",
    );
    assert!(matches!(
        library.verify_baseline(&loaded),
        Err(Error::ExternalChange)
    ));
    put(&dir, ".pending-save.toml", b"version = 1\n");
    assert!(matches!(
        library.verify_baseline(&loaded),
        Err(Error::RecoveryRequired)
    ));
}

#[test]
fn load_reads_each_chapter_exactly_once() {
    let (_root, library) = library();
    let book = book_with(&library, 3);
    CHAPTER_READS.with(|reads| reads.set(0));

    library.load(book.manifest.book.id).unwrap();

    assert_eq!(CHAPTER_READS.with(std::cell::Cell::get), 3);
}

#[test]
fn version_2_book_loads_without_rewriting_any_byte() {
    let (_root, library) = library();
    let id = "6f1c2a9e-3b7d-4c51-9a0e-2d4f8b6c1e35";
    let first = "0b9d7e42-5a18-4f63-8c2b-71a4e3d905f8";
    let second = "c4e8a1f7-92d6-4b0a-bd35-6e1f70c2a984";
    let dir = library.books.join(id);
    fs::create_dir_all(dir.join("manuscript")).unwrap();
    let manifest = format!(
        "schema_version = 2\n\n[book]\nid = \"{id}\"\ntitle = \"Il ponte\"\n\
         language = \"it-IT\"\nformat = \"novel\"\nrestart_numbering_by_part = false\n\n\
         [[chapters]]\nid = \"{first}\"\nkind = \"chapter\"\n\
         file = \"manuscript/{first}.md\"\n\n\
         [[chapters]]\nid = \"{second}\"\nkind = \"chapter\"\ntitle = \"Il ritorno\"\n\
         file = \"manuscript/{second}.md\"\n"
    );
    fs::write(dir.join("book.toml"), manifest).unwrap();
    fs::write(dir.join(format!("manuscript/{first}.md")), "È l’alba\\. 🌱").unwrap();
    fs::write(dir.join(format!("manuscript/{second}.md")), "漢字\n\n«Sì»").unwrap();
    let before = snapshot(&dir);

    let book = library.load(Uuid::parse_str(id).unwrap()).unwrap();

    let second = Uuid::parse_str(second).unwrap();
    assert_eq!(book.chapter_prose(second).unwrap(), "漢字\n«Sì»");
    assert!(matches!(book.prose(), Err(Error::MultiChapterUnsupported)));
    assert!(matches!(
        book.chapter_prose(Uuid::new_v4()),
        Err(Error::InvalidLocation)
    ));
    assert_eq!(snapshot(&dir), before);
}
