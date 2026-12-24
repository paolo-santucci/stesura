# [LP-ASSESS] domain-core
(Saved by the orchestrator from the code-reviewer's reply, condensed.) Static reading; no tests run.
Paths: src/lib.rs, markdown.rs, manuscript.rs, editing_session.rs, editing_session/

## Findings
Small, GTK-free, explicit about invariants; a sound base for one history per book. A plain-prose engine that saves on every edit, not yet an editor backend.
Solid: scalar offsets, virtual separators never persisted (manuscript.rs:101-154); stale projections rejected (editing_session.rs:95-113); ProjectedGroup stages without I/O (projected_group.rs:49-78); shared 50-action history dropped with session (editing_session.rs:44-50,267-274); codec refuses what it cannot round-trip (markdown.rs:32-59).
Gaps:
1. Each commit is one action and one synchronous journaled save (editing_session.rs:182-190), cap 50; per-keystroke wiring gives ~50 keystrokes of Undo. Coalescing belongs in core (PORT-03).
2. No autosave boundary; history and durable write are inseparable (NFR-01 risk).
3. Plain strings only: no formatting, scene breaks, notes, Darlings (DAT-01).
4. Undo/Redo return bool (:214,230): no caret or affected chapters.
5. No change/revision contract for views; whole-book reprojection.
6. Chapter-boundary editing undefined (manuscript.rs:140-149; ui/projected_action.rs:1-3,137).
7. No composite text+structure action (editing_session.rs:15-21).
8. Commands are Metadata, Delete, Split, Merge; no append; merge refuses titled second chapter (journal.rs:230-234).
9. EditingSession<'a> borrows Library (:44-45), awkward for UI state.
10. English io::Error strings shown raw in UI; catalogs need typed errors.
11. No feature registry or library.toml (MOD-01..07).
Cost (inferred, unmeasured): decode/encode and verify of every chapter per edit plus fsyncs; up to 100 book copies in history.

## Affected files
All module files, src/storage*, src/ui*, Cargo.toml, application.yml, container/*.sh, flatpak/, AGENTS.md.

## Risks
High: building the editor on String prose then adding formatting/scenes reworks offsets, history, journal (freeze content model first). High: 50-keystroke Undo or fsync latency. High: undefined boundary behaviour. High: crate split falls outside CI path filters and lacks --workspace.
Medium: container scripts grep name = "stesura"; any structural error invalidates the session; one external change fails the whole book. Low: lock_book blocks without timeout.

## Tech debt
Unused TextHistory and StructuralHistory duplicate EditingSession; stringly errors; whole-book re-encode; interim replacement policy comment; missing Rustdoc; single-chapter Library::save/prose to retire.

## Suggested order and gates
Crate split with CI fix and duplicate removal; typed errors, catalogs, registry; content model and boundary rules; session (owned handle, coalescing, save/flush split, composite actions, change report); editor after sheet experiment.
Gates: core tests in CI without GTK; defined Undo groups, >=50 (STO-10); Undo returns caret; GTK-free boundary-key tests; latency and memory on 100k-word fixture.
