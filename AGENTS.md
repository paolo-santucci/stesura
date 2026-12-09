# AGENTS.md

Repository-wide instructions for human and automated contributors to Stesura.

## 1. Mission and sources of truth

Stesura is a native GNOME writing application for authors. Preserve the complete product scope and the approved architecture; do not reduce requirements to make an increment easier.

Read these sources before changing code:
- `docs/SPECIFICATION.md`: binding product baseline, requirement IDs and acceptance criteria.
- `docs/IMPLEMENTATION.md`: staged roadmap and UAT/release gates.
- `DEVELOPMENT.md`: approved ADRs, technical decisions, chronological implementation checkpoints, actual CI evidence and known gaps.
- `README.md`, `Cargo.toml`, `rust-toolchain.toml`, relevant source/tests and `.github/workflows/`: build and execution contracts.

Use the latest verified checkpoint rather than assuming older milestone descriptions reflect the current implementation. Resolve contradictions using the approved specification, ADRs, actual code and exact-commit CI evidence. If a change would alter an approved decision or requirement, obtain the owner's approval before making it.

The NEO parity reference is `paolo-santucci/neo` at the revision pinned in the implementation plan. Treat it as read-only. Follow the GNOME Human Interface Guidelines.

## 2. Engineering principles

Apply **Clean Code, SOLID, SLAP and TDD** consistently.

- Write a focused regression or acceptance test first; observe the expected failure when execution is possible, implement the smallest correct change, then refactor with passing tests. Distinguish authored tests from executed tests; never claim an unobserved red or green result.
- Prefer small cohesive modules, intention-revealing names, explicit invariants, narrow interfaces, dependency separation and one abstraction level per function. Avoid speculative abstractions, unnecessary dependencies, duplication and unrelated refactoring.
- Keep domain/storage/layout logic testable independently of GTK where feasible. Handle errors explicitly; never hide failures or silently discard data.
- Use deterministic synthetic fixtures, including Unicode, invalid input, interrupted operations and conflict cases as appropriate. Do not use real manuscripts or personal data.
- Preserve the committed Cargo.lock and pinned Rust toolchain. Do not weaken assertions, formatting, Clippy, CI or security checks to obtain a green build.

## 3. Architectural and data-safety constraints

- Rust, GTK 4, Libadwaita, native GTK/Pango/GSK editing and a separate testable pagination engine. No Electron, WebView or HTML layout engine for the editor.
- Retain the approved hybrid architecture (ADR-03/05). The shared semantic document model and Markdown are canonical. Typst is the approved publication composition engine; preview and PDF must share composition parameters. Never invoke Typst on every keystroke.
- Continuous, single-page and facing-page views must remain editable with continuous selection, caret, keyboard navigation, Undo/Redo, IME and accessibility. Prototype evidence is not production acceptance.
- Stable UUIDs, titles and ordering belong in the manifest; chapter paths must not depend on order or title. Do not duplicate canonical manuscript content in a parallel format.
- Preserve unsupported Markdown losslessly or reject edits explicitly. Protect Unicode, source mappings, chapter identity, later edits, metadata and references.
- Use atomic durable writes, validated paths, conflict detection and recoverable journals for multi-file operations. Test interruption and replay; never silently overwrite external changes or delete retained data as a cleanup shortcut. Do not expose unsafe or incomplete operations in the UI.
- Keep the Flatpak build offline after dependency preparation, sandbox permissions minimal and development data isolated. Do not expand filesystem/network access without a justified, approved requirement.
- Preserve the provisional icon status, GPL-3.0-only license and application ID. Do not announce UAT or release readiness until the applicable gates are evidenced.

## 4. Autonomous implementation protocol

The authorized implementation branch is `feature/application` (draft PR #3). Do not merge to main, publish releases, force-push, modify NEO or bypass branch protection without explicit owner authorization.

At the start of **every** execution, manual or scheduled:

1. Discover the GitHub operations actually available for repository/file/HEAD reads, workflow runs/jobs/logs, file/blob/tree/commit writes and branch/PR updates. Read the actual repository and resolve the initial branch HEAD. Connection metadata or declared permission alone is not proof of successful writing.
2. Read the required project documents, relevant source and tests at that HEAD, and inspect exact-SHA push and PR CI runs. Inspect failed job steps and logs; check pending/cancelled/skipped states rather than inferring success.
3. If CI is red, fix the first reproducible failure before advancing dependent work. If green, immediately select the next bounded, testable increment in dependency order. If genuinely running, prepare an independent safe test or increment without interfering with concurrent work; do not repeatedly wait or bypass a gate. Recheck completed runs.
4. Implement real code/tests or a necessary concrete build correction. If the planned increment is too large, complete a meaningful compatible subset. Never substitute analysis, a status report, a promise, a dummy change or an empty commit for implementation.
5. Run relevant checks when tooling permits; otherwise record the precise limitation. Update `DEVELOPMENT.md` with requirement IDs, changes, verified evidence, assumptions, remaining gaps and next step. Do not mark new CI results as passed before observing them.
6. Re-read branch HEAD before publishing. If it changed, reconcile with concurrent changes before writing; never overwrite another contributor's work. Publish a small atomic commit including its tests and checkpoint using a guarded ref update with `expected_sha` and no force. Verify the resulting branch HEAD, commit contents and new exact-SHA CI status. Keep the existing draft PR; do not promote or merge it.
7. For transient errors, retry only in a limited safe manner after checking whether the previous action took effect. If authentication, approval or human intervention is required, stop that action and report the observed blocker. Never bypass permissions or invent success.

If a safe useful increment cannot be completed, document the precise observed reason; report zero code progress and any independent work actually completed.

## 5. Build and verification

Follow the actual workflows in `.github/workflows/application.yml` and `.github/workflows/flatpak.yml`. Core checks from the repository root:

```sh
cargo test --locked --no-default-features
cargo test --locked
xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tests/test_packaging.py
desktop-file-validate data/io.github.paolo_santucci.Stesura.desktop
appstreamcli validate --no-net data/io.github.paolo_santucci.Stesura.metainfo.xml
python3 tests/test_flatpak.py
```

Use the Flatpak workflow for locked source preparation, offline build, isolated installation, sandbox smoke and development bundle verification. Use synthetic data only. Do not install a development bundle over a real user library.

Consult CI on the exact candidate SHA. A workflow omitted by path filters is **not run**, not green. Cancelled, skipped, pending and unavailable checks are not successful checks. A GTK smoke without the accessibility bus does not establish Orca/accessibility acceptance; Xvfb does not establish real GNOME Wayland behavior. Keep the UAT gates and full release criteria separate.

## 6. Progress and mandatory execution report

For every autonomous development execution, including a blocked or zero-change run, provide a report in Italian with:
- Actual increment, requirement IDs, files/commit links, test results and outstanding gates; distinguish implemented, CI-verified and unimplemented scope.
- A chart comparing previous and current percentages using identical explicit denominators and evidence. Keep the five-operation DOC-03 storage subset and six UAT gates separate from whole-product completion. Do not infer overall progress from commit counts or invent missing baseline values.
- Next dependency-ordered increment and any owner decision needed.
- A section titled **Diagnostica GitHub** containing date/time and duration if available (otherwise N/D), known trigger type, available read/write/CI tools, actions actually invoked and their outcomes, sanitized real errors/codes, initial and final verified HEAD (N/D if unreadable), commit/CI links, approval requirements and exact reasons for zero advancement when applicable.

Distinguish verified reading, write capability not yet verified, successful writing and failed writing. If no GitHub call could be made, state the observable reason without guessing its cause. Never count the report itself as code progress.

The owner has explicitly requested a report for every execution, including scheduled runs; this reporting rule supersedes older checkpoint notes suggesting notifications only at UAT or blockers.
