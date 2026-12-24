# [LP-ASSESS] storage
(Saved by the orchestrator from the code-reviewer's reply, condensed.) Static reading at 98056ac; no tests run.
Paths: src/storage.rs, src/storage/

## Findings
Sound base: stable IDs, checked paths, atomic writes, conflict detection, replayable journals with interruption tests. Models only ordered prose chapters; saving and history are synchronous and coupled.
Critical:
1. A journal conflict locks the book for good: pending intent blocks load (storage.rs:152-154; journal.rs:83), recovery refuses on conflict (journal.rs:147,585-630), no resolve API. Need resolution keeping both versions (STO-05).
2. Every recorded edit is a synchronous durable write (editing_session.rs:182-189): split "record in history" from a debounced off-thread "flush" before wiring the editor.
3. No scene model; codec escapes *, so an external *** fails to load (markdown.rs:17-25).
Important:
4. Manifest allows only novel/chapter (storage.rs:22-46,271-294); no notes, Darlings, outline, loose cards, author, Parts, library.toml. Generalise the journal (journal.rs:22-40) before adding sidecars; bump schema, no migration.
5. English io::Error strings; need typed StorageError.
6. Blocking lock without timeout (journal.rs:60-80); save cost grows with book; use a storage worker, try_lock, benchmark.
7. One invalid book hides the whole library (storage.rs:89-108).
8. Missing STO-03..07 (manifest backup, monitoring, conflict chapter, daily backup, snapshots); plan must say which gate the first user test.
Also: unused StructuralHistory; merge leaves unmarked files; merge refuses titled second chapter (journal.rs:230); history holds full manuscript clones.

## Affected files
storage.rs, storage/journal*.rs, metadata_change.rs, structural_history.rs (remove), editing_session*, manuscript.rs, markdown.rs, ui.rs.

## Risks
High: wiring editor before history/flush split; locked book after conflict; sidecars added one by one multiply crash states. Medium: EditingSession borrows Library; storage and manuscript import each other (move together). Low: external rename race.

## Tech debt order
Core crate split with typed errors; history/flush split and worker; document model and schema bump; generalised journal and conflict resolution; notes/Darlings/outline, backups, snapshots; remove StructuralHistory.
