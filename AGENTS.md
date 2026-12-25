---
docs-root: docs
---

<!-- status-discipline-block:v3 BEGIN — managed by bootstrap-status-discipline skill; do not edit between sentinels -->

## ⭐️ Session Boot — MANDATORY

Before responding to the user's first message in any session:

1. Obtain the current state. If a `[status-inject]` section already appeared in this conversation, that **is** `./STATUS.yaml` — use it and do not read the file again. Otherwise read `./STATUS.yaml` yourself; if only the legacy `./STATUS.md` exists, read that instead — the next `/update-status` will migrate it to YAML.
2. Summarise it in **one line** before any other action: the active plan (if any), the most recent completion, and the most relevant in-progress item or blocker.
3. **If `pending-consolidation` is a non-empty array**, append a second line right after the summary: `⚠ <N> plan(s) archived with unconsolidated spec deltas — see pending-consolidation in STATUS.yaml`. This is a visibility signal, not a blocker — never refuse to proceed because of it.
4. If nothing was injected and no status file exists, ask the user for current project context before proceeding.

## ⚠️ Status Discipline — MANDATORY

Invoke the `update-status` skill (`/update-status`) **proactively**, without waiting to be asked, at every one of these:

- a completed task or logical group of changes;
- a `git commit`;
- a milestone, phase transition, or workflow handoff;
- a significant blocker;
- an explicit user signal: `"stop"`, `"checkpoint"`, `"save progress"`, `"end of session"`, `"that's it"`, `"talk to you tomorrow"`.

A `[status-freshness]` reminder in the conversation means unrecorded commits have already accumulated — act on it at the next natural break. Its **absence proves nothing**: that counter lives in the plugin process and does not survive a one-shot `opencode run`, so the triggers above hold whether or not the sidekick plugins are deployed here.

Do **not** defer to session-end. `STATUS.yaml` is the source of truth between sessions and must reflect reality at every checkpoint.

<!-- status-discipline-block:v3 END -->

# AGENTS.md

Repository-wide instructions for human and automated contributors to Stesura.

## 1. Mission and sources of truth

**Language: always use English** for every report, summary, commit message, pull request text, code comment and document written for this repository, whatever language the owner writes in. User-facing application strings stay translatable through the gettext catalogs in `po/` (the Italian translation lives in `po/it.po`).

Stesura is a native GNOME writing application for authors. Preserve the complete product scope and the approved architecture; do not reduce requirements to make an increment easier.

Read these sources before changing code:
- `docs/SPECIFICATION.md`: binding product baseline, requirement IDs and acceptance criteria.
- `docs/IMPLEMENTATION.md`: staged roadmap and UAT/release gates.
- `DEVELOPMENT.md`: approved ADRs, technical decisions, chronological implementation checkpoints, actual CI evidence and known gaps.
- `README.md`, `Cargo.toml`, `rust-toolchain.toml`, relevant source/tests and `.github/workflows/`: build and execution contracts.

Use the latest verified checkpoint rather than assuming older milestone descriptions reflect the current implementation. Resolve contradictions using the approved specification, ADRs, actual code and exact-commit CI evidence. If a change would alter an approved decision or requirement, obtain the owner's approval before making it.

The NEO parity reference is `paolo-santucci/neo` at the revision pinned in the implementation plan. Treat it as read-only. Follow the GNOME Human Interface Guidelines.

Before UX or interaction work, read the reference wiki index, `docs/references/README.md`, and only the pages it points you to. It summarises the sources behind spec §1.0 (NAT rules), holds a copy of NEO's documentation, and explains how to fetch the GNOME HIG locally. Follow its rules when you update it: never copy copyrighted text, and update a page when you learn something new about its source.

**Check the interface against the mockups.** `design/mockups/` holds the owner-approved renders of the screens, with an index in its `README.md` (what each shows, its requirements, the milestone that delivers it). Before interface work, read the mockups of the screens you touch. Before calling it done, capture each delivered screen from a real run of the build, at the mockup's window size and in its state, compare it with its mockup, and record one result per mockup in the `DEVELOPMENT.md` checkpoint: matches, deviation fixed, `CANON GAP` with its decision, or not delivered yet. Say how you captured it; a comparison you did not make is recorded as not made, never as a pass. The mockups decide composition (regions and order, controls, labels and capitalisation, menu items and grouping, pane sections, states), not pixels: the specification decides behaviour and `docs/canon/ui-design-bible.md` decides tokens. An element that a later milestone delivers stays absent, never disabled or faked. Change a mockup only with the owner's approval. The full rule is `docs/specs/lp-20261217-stesura-1-0-spec.md` §5.4; the open differences and their milestones are the gap map in `docs/plans/lp-20261217-stesura-1-0-plan.md` §6.

## 2. Engineering principles

Apply **Clean Code, SOLID, SLAP and TDD** consistently.

- Write a focused regression or acceptance test first; observe the expected failure when execution is possible, implement the smallest correct change, then refactor with passing tests. Distinguish authored tests from executed tests; never claim an unobserved red or green result.
- Prefer small cohesive modules, intention-revealing names, explicit invariants, narrow interfaces, dependency separation and one abstraction level per function. Avoid speculative abstractions, unnecessary dependencies, duplication and unrelated refactoring.
- Keep domain/storage/layout logic testable independently of GTK where feasible. Handle errors explicitly; never hide failures or silently discard data.
- Use deterministic synthetic fixtures, including Unicode, invalid input, interrupted operations and conflict cases as appropriate. Do not use real manuscripts or personal data.
- Preserve the committed Cargo.lock and pinned Rust toolchain. Do not weaken assertions, formatting, Clippy, CI or security checks to obtain a green build.

### 2.1 Explicit control flow and documentation

Prefer explicit code at the call site over helper indirection when the code controls behavior, ownership, borrowing, resource lifetime or synchronization. Use ordinary Rust control-flow constructs and the standard library directly where they express the intent clearly.

Document public APIs with Rustdoc (`///` for items, `//!` for module/crate documentation). Explain design choices, invariants, ownership and borrowing expectations, side effects, and relevant error, panic or safety contracts using conventional Rustdoc sections such as `# Errors`, `# Panics` and `# Safety` where applicable. Document non-obvious internal decisions as well. For non-trivial loops, explain what is being traversed, what is being sought or accumulated, and why the traversal or termination condition matters. Do not narrate obvious syntax.

The Markdown design documents in `docs/` and approved ADRs in `DEVELOPMENT.md` preserve the original design intent even when implementation details lag behind the code. Consult them when APIs disagree or the implementation is ambiguous; update an affected design or decomposition plan in the same commit when its implementation changes, without silently changing approved intent.

### 2.2 Modularity and responsibility ownership

Features belong to cohesive, self-contained Rust modules with narrow interfaces. A feature module should not know the application core, its callers, or sibling feature implementations. The core/application composition layer owns orchestration and communication between features. Shared domain types and explicitly defined lower-level contracts are allowed; avoid direct peer-to-peer feature coupling, circular dependencies and upward dependencies on orchestration or UI code.

**A new job gets a new module.** When a change introduces a distinct capability (directory enumeration, background scheduling, cache coordination, and similar work), ask whose responsibility it is before choosing where to put the code. If no existing module owns it, create a dedicated Rust module with its own source file and minimal interface. Do not attach a new responsibility to the first file that needs it.

Watch for two warning signs:
- The module's dependency list grows to include unrelated subsystems or new kinds of resources.
- Different parts of a source file no longer share meaningful state, invariants or dependencies.

Apply the second-caller test: if another consumer would have to copy the implementation rather than ask the module for its result, the capability probably lacks a proper owner. Search for existing callers and hand-rolled duplicates before creating a new implementation. Reuse or extend the existing owning API where appropriate.

Split responsibilities when they first appear, not after a file becomes unwieldy. Keep module boundaries aligned with the documented decomposition. This rule allows independent algorithms and data-structure utilities; it does not justify wrappers that merely conceal control flow or lifetimes. The criterion is a distinct, nameable responsibility, not line count or reuse alone.

Use Rust's module system, private-by-default items, structs, enums, inherent `impl` blocks and traits for encapsulation and abstract contracts. Prefer composition to simulated class inheritance. Introduce generics, trait objects or callbacks only when the abstraction has a genuine purpose. Avoid macros that merely emulate object-oriented C or obscure normal Rust interfaces.

### 2.3 Helper and editing policy

Do not introduce or retain helpers whose main effect is to conceal:
- Fallback selection or buffer/source selection.
- Lock acquisition, release or read/write transitions.
- Ownership transfer, cloning, borrowing or resource lifetime.
- Cleanup ordering.
- Early returns or failure routing.

Prefer a small amount of local duplication to indirection that hides these decisions. Do not wrap an API call in a function that does nothing else. Prefer editing existing code over adding another abstraction layer; minimize symbols and cross-file entry points. Inline trivial private forwarding or presence-check helpers where doing so does not break an established public contract.

Helpers are appropriate for reusable math and geometry, format conversions, data-structure utilities, self-contained algorithms without hidden resource lifetimes, substantially reused code and complex logic whose extraction makes control flow clearer. Avoid single-use helpers by default; an independently meaningful module responsibility, testable algorithm or substantial complexity reduction is a legitimate exception. Do not create helpers solely to satisfy numerical complexity targets.

Avoid unnecessary duplication of substantive algorithms and business rules. Use the existing API or extend its owning module when needed. Prefer the least code, fewest types and smallest interface that correctly express domain invariants. Do not sacrifice type safety or data safety merely to shorten code.

### 2.4 Ownership, locking and resource lifetime

Use Rust ownership, borrowing and RAII. Keep the scope of lock guards and other resource owners apparent in the function that uses the resource.

- Acquire `Mutex`/`RwLock` guards or equivalent synchronization guards in the function that begins accessing protected state whenever possible.
- Release guards at the end of a clearly bounded lexical scope, with explicit `drop(guard)` when earlier release is needed, or along a clearly paired teardown path. Do not manually reproduce RAII cleanup.
- Do not return or transfer a held guard from a helper unless the owner explicitly requests that contract. Keep read/write transitions and lock ordering visible. Do not hold synchronous guards across asynchronous suspension, GUI callbacks, blocking I/O or unrelated work unless the protected invariant specifically requires it and the design is documented.
- Respect GTK main-thread affinity; keep GUI objects on their permitted thread and use explicit interfaces for worker communication. Preserve `Send`/`Sync` constraints.
- Let the compiler and Clippy enforce ownership and thread-safety constraints. Do not silence diagnostics, introduce unchecked thread-safety implementations, or use `unsafe` to avoid a design that can be expressed safely. Any necessary unsafe code must have a narrowly documented safety invariant and a justified boundary.
- Prefer owned Rust values and their standard destruction semantics. At C/GLib FFI boundaries, use the binding's ownership conventions or the exact allocator/deallocator pair required by the foreign API. Never manually free memory still owned by Rust or mix incompatible allocators.

### 2.5 Error handling and contracts

Assume validated internal contracts hold. Do not repeat checks for preconditions guaranteed by types, constructors or upstream callers. Encode required inputs as non-optional references or validated types; represent legitimate absence with `Option<T>`, not nullable pointers. Resolve optional required inputs at the highest appropriate calling boundary and prevent dependent functions from running without them.

Validate untrusted input, filesystem state, serialized documents, FFI pointers and other external boundaries; do not remove safety-critical checks, transaction revalidation or conflict detection under the pretext of avoiding defensive programming. Internal contracts do not establish that external state is still valid.

- Return `Result<T, E>` (including `Result<(), E>` for success/failure only) for fallible operations, with meaningful error types or the established subsystem error type. Use `Option<T>` for expected absence, not to discard error information. Use enums for domain outcomes when appropriate; do not imitate C integer status codes in Rust.
- Propagate failures promptly with `?`, explicit `match` or early returns; preserve useful context and underlying causes. Do not continue a dependent operation after a failure, silently swallow an error, or replace a recoverable failure with `unwrap()`/`expect()`/panic in production. Panic is reserved for genuine programmer invariants where justified and documented, not normal I/O or user failures.
- Keep checks for locally owned failures, such as I/O errors, unavailable GUI state, cache misses, resource acquisition failures and optional accelerator failures. Consolidate equivalent fallback paths near the start of the function when practical. Recover only through an explicit, valid fallback.
- At FFI boundaries check critical raw pointers with `is_null()` before dereference or conversion to references/ownership. Prefer safe binding abstractions and `NonNull<T>` when appropriate, rather than redundant downstream null checks. Do not suppress legitimate programmer errors through repeated presence checks.

### 2.6 Rust coding style and complexity

- Use standard Rust naming conventions and rustfmt. Prefer flat control flow, guard clauses, early returns, exhaustive `match` and straightforward iterator combinators or loops over deeply nested cumulative conditions.
- Aim for no more than two or three `if` expressions per function where practical. Do not nest conditional branching (`if`, `match` or equivalent) more than three levels; refactor around actual responsibilities or simpler control flow instead of hiding branches in wrappers.
- The aggregate cyclomatic complexity of a single source file must not exceed 500. When it approaches the limit, split cohesive responsibilities into submodules/source files and update the design documentation as needed. Use a consistent metric when tooling is available; disclose unmeasured complexity rather than claiming compliance without evidence.
- For functions with many related inputs, prefer a meaningful typed parameter/configuration struct or domain object. Do not create a bag of unrelated fields merely to shorten a signature.
- For structural equality, prefer derived or explicitly implemented `PartialEq`/`Eq`, and standard slice/array equality. Use byte comparison for genuine byte sequences only. Never emulate C `memcmp` over arbitrary Rust structs: padding, representation and semantic equality may differ.
- Keep items private by default; use `pub(super)`, `pub(crate)` or `pub` only as required. Expose minimal stable interfaces and keep implementation details encapsulated.
- Remove genuinely unused parameters from private APIs where appropriate. If a trait, public contract or GTK callback requires an unused parameter, use `_name` or `_`; do not add dummy expressions such as `let _ = arg;` merely to silence warnings.
- If SQL is ever required by an approved subsystem, encapsulate queries in the owning persistence module behind reusable typed APIs and parameterized queries. Never embed SQL in GUI or unrelated feature modules. This does not authorize replacing Markdown persistence or adding a database.
- Use Rust's typed formatting (`format!`, `write!`, `Display`, etc.) for integers, sizes and offsets. Keep native types such as `usize`, `isize`, `u64` and `i64` accurate; avoid arbitrary casts just to satisfy formatting. If a C variadic formatting boundary is unavoidable, use the foreign API's exact ABI types and portable format specifiers, not guessed length modifiers. This does not expand Stesura's supported platform scope.

### 2.7 Parallelism, SIMD and performance

Parallelize independent, sufficiently expensive iterations when measurement shows that parallel execution outweighs scheduling and synchronization overhead. Do not parallelize inherently sequential work, main-thread GTK operations or tiny loops indiscriminately. Prefer disjoint mutable slices/chunks, safe scoped threads or an approved existing parallel iterator library (such as Rayon if already available or separately approved). Avoid false sharing, unnecessary contention, shared mutable state and nondeterministic results. Maintain a correct sequential path for configurations without parallel execution support. Do not add a dependency merely to parallelize a loop.

For relevant raster, color or other numeric hot paths, prefer suitable typed vectors and compiler auto-vectorization; use explicit SIMD only where supported, justified by measurements and compatible with the project's portability requirements. The original C image-processing pixel types are not applicable to Stesura. Where an aligned SIMD load or FFI call is necessary, establish alignment by a suitable type/layout (for example `#[repr(align(N))]` on a dedicated representation) and verify the actual address and relevant offset/stride constraints. Otherwise use safe unaligned operations. Never assert alignment that is not proven; do not cast an ordinary array or slice to an aligned pointer merely because it happens to be aligned in one run.

When optimizing:
- Establish a representative baseline and measure runtime, allocations or memory use as appropriate; retain correctness and regression tests.
- Examine optimized assembly for the affected hot path, for example `cargo rustc --release --lib -- --emit=asm` (with the appropriate feature/target selection). Compare generated code and performance for portable package settings and local native settings (for example a separate `-C target-cpu=native` experiment), where meaningful. Do not silently make host-specific flags the distribution default.
- Record the toolchain, hardware, inputs, relevant build flags and observed results. If a compiler or profiler is unavailable, state that limitation rather than inventing performance or assembly evidence.

### 2.8 Focused validation

After any non-trivial code change, run the narrowest relevant build or test target that exercises the edited behavior, followed by the applicable broader gates in section 5. For a regression, demonstrate failure before the fix and success afterward when execution is possible. Never omit mandatory exact-candidate CI or acceptance gates merely because a focused test passed.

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

Development is based on main: implement on a short-lived branch from main and open a draft pull request into main. The former stack (PRs #2, #3, #6 and #7) was merged into main on 2026-12-17 with the owner's authorization, and `feature/application` is retired. Do not merge to main, publish releases, force-push, modify NEO or bypass branch protection without explicit owner authorization.

At the start of **every** execution, manual or scheduled:

1. Discover the GitHub operations actually available for repository/file/HEAD reads, workflow runs/jobs/logs, file/blob/tree/commit writes and branch/PR updates. Read the actual repository and resolve the initial branch HEAD. Connection metadata or declared permission alone is not proof of successful writing.
2. Read the required project documents, relevant source and tests at that HEAD, and inspect exact-SHA push and PR CI runs. Inspect failed job steps and logs; check pending/cancelled/skipped states rather than inferring success.
3. If CI is red, fix the first reproducible failure before advancing dependent work. If green, immediately select the next bounded, testable increment in dependency order. If genuinely running, prepare an independent safe test or increment without interfering with concurrent work; do not repeatedly wait or bypass a gate. Recheck completed runs.
4. Implement real code/tests or a necessary concrete build correction. If the planned increment is too large, complete a meaningful compatible subset. Never substitute analysis, a status report, a promise, a dummy change or an empty commit for implementation.
5. Run relevant checks when tooling permits; otherwise record the precise limitation. Update `DEVELOPMENT.md` with requirement IDs, changes, verified evidence, assumptions, remaining gaps and next step. Do not mark new CI results as passed before observing them.
6. Re-read branch HEAD before publishing. If it changed, reconcile with concurrent changes before writing; never overwrite another contributor's work. Publish a small atomic commit including its tests and checkpoint using a guarded ref update with `expected_sha` and no force. Verify the resulting branch HEAD, commit contents and new exact-SHA CI status. Keep the work's draft pull request into main, or open one if none is open; do not promote or merge it.
7. For transient errors, retry only in a limited safe manner after checking whether the previous action took effect. If authentication, approval or human intervention is required, stop that action and report the observed blocker. Never bypass permissions or invent success.

If a safe useful increment cannot be completed, document the precise observed reason; report zero code progress and any independent work actually completed.

## 5. Build and verification

Follow the actual workflows in `.github/workflows/application.yml` and `.github/workflows/flatpak.yml`. Core checks from the repository root:

```sh
cargo test --locked -p stesura-core
cargo test --locked --workspace
xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tests/test_packaging.py
desktop-file-validate data/io.github.paolosantucci.Stesura.desktop
appstreamcli validate --no-net data/io.github.paolosantucci.Stesura.metainfo.xml
python3 tests/test_flatpak.py
```

Use the Flatpak workflow for locked source preparation, offline build, isolated installation, sandbox smoke and development bundle verification. Use synthetic data only. Do not install a development bundle over a real user library.

Consult CI on the exact candidate SHA. A workflow omitted by path filters is **not run**, not green. Cancelled, skipped, pending and unavailable checks are not successful checks. A GTK smoke without the accessibility bus does not establish Orca/accessibility acceptance; Xvfb does not establish real GNOME Wayland behavior. Keep the UAT gates and full release criteria separate.

### Testing the Flatpak

Do not build or smoke-test a Flatpak on the development host (`flatpak-builder` fails there: no `/dev/fuse`, `bwrap: Can't mount proc`). To test one: dispatch the build as a CI action on the exact SHA (`gh workflow run flatpak.yml --ref <branch>`), wait with `gh run watch <run-id> --exit-status`, download the artifact (`gh run download <run-id> -n stesura-development-flatpak -D <new-empty-dir>`) and install it with `flatpak install --user --bundle`. Pushing and dispatching need the owner's authorization. Details in CLAUDE.md, "Testing the Flatpak".

### Development container


The development environment is the image `ghcr.io/paolo-santucci/stesura`
(`container/`, guide `CONTAINER.md`), built by the rules in
`container/common/RULES.md`. When you work inside it:

- Run `stesura-bootstrap` once per container (idempotent; it never needs
  root) and `stesura-smoke-test` when the environment seems broken. Use
  `--project` to include the checkout, `--full` for what CI runs.
- There is **no sudo**. Never try to obtain root, add packages at run time or
  disable SELinux; if a package or tool is missing, change
  `container/Containerfile` and say so.
- Never accept a licence on the user's behalf (`--accept-…` flags): ask.
- Never store tokens, keys or personal data in the repository, the image or
  logs.

In a cloud session (Claude Code on the web) you start outside the container.
Before the first build, test or check, run the setup block in `CONTAINER.md`,
section "Cloud", without asking, then run the gates with
`docker exec stesura bash -lc '...'`. Edit files, commit and push outside the
container. A task that only reads or edits documents does not need it.

When you change the container:

- Follow `container/common/RULES.md`: names, layout, required packages,
  what goes in the image and what in the bootstrap.
- **Never edit `container/common/`**: it is a submodule. Common changes go to
  `paolo-santucci/common-container`, then the submodule is updated.
- Keep `CONTAINER.md` in sync in the same commit (sections and tables listed
  in `RULES.md`, section 12) and `README.md`'s container section.
- Before committing: `shellcheck container/*.sh`, `bash -n` on every
  changed script, and parse `.github/workflows/container.yml` as YAML.
- The `Container image` workflow is the proof: an image change is done when
  it is green on the pull request. Report the run; do not claim checks you
  did not run.

## 6. Progress and mandatory execution report

For every autonomous development execution, including a blocked or zero-change run, provide a report in English with:
- Actual increment, requirement IDs, files/commit links, test results and outstanding gates; distinguish implemented, CI-verified and unimplemented scope.
- A chart comparing previous and current percentages using identical explicit denominators and evidence. Keep the five-operation DOC-03 storage subset and six UAT gates separate from whole-product completion. Do not infer overall progress from commit counts or invent missing baseline values.
- Next dependency-ordered increment and any owner decision needed.
- A section titled **Diagnostica GitHub** containing date/time and duration if available (otherwise N/D), known trigger type, available read/write/CI tools, actions actually invoked and their outcomes, sanitized real errors/codes, initial and final verified HEAD (N/D if unreadable), commit/CI links, approval requirements and exact reasons for zero advancement when applicable.

Distinguish verified reading, write capability not yet verified, successful writing and failed writing. If no GitHub call could be made, state the observable reason without guessing its cause. Never count the report itself as code progress.

The owner has explicitly requested a report for every execution, including scheduled runs; this reporting rule supersedes older checkpoint notes suggesting notifications only at UAT or blockers.
