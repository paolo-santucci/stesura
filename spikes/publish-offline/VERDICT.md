# Verdict: experiment b

| Field | Value |
|---|---|
| Date | 2026-12-21 |
| Experiment | b |
| Parent criteria | Spec 6.1 phase 3 (b), MC-02 |
| Commit | f1b37296be6fed8a9e33eab3144d0d2f65d0ceb7 plus uncommitted probe files (no exact candidate SHA yet) |
| GTK / Libadwaita | not applicable (no GTK in the probe); runtime org.gnome.Platform//50 |
| Other versions | rustc 1.100.1 (host); Typst 0.13.1 pinned, mode process (sandbox `typst --version` pending); checker spellbook 0.3.5 from Cargo.lock (MPL-2.0); dictionary /usr/share/hunspell/it_IT, GNU GPL 3 (LibreItalia 5.1.1); aarch64 untested (OQ-10) |
| Backend and renderer | Flatpak sandbox (flatpak run --user --unshare=network); no renderer |
| Build profile | release (cargo build --frozen --release inside flatpak-builder) |
| Time box | Dictionary attempt 1 (runtime path), attempt 2 only if attempt 1 finds no file; library mode not attempted unless process mode fails a Must criterion |
| Stop rule | One dictionary fallback, one zspell attempt on a spellbook parse failure, no library-mode Typst unless process mode fails |
| Stop rule hit | no |
| Outcome | PENDING |

| Criterion | FR | Kind | Result | Evidence | Notes |
|---|---|---|---|---|---|
| B-OFFLINE | FR-14 | not tested | not tested | - | Pending sandbox run. Probe `net-check` must report connected:false inside `--unshare=network`; a missing or connected record is a fail (EC-16). |
| B-EXPORT | FR-14 | not tested | not tested | - | Pending. `tools/sandbox_smoke.sh` exports `fixtures/chapter.typ` through process mode; `check_pdf.sh` verifies 3 pages, 432 x 648 pt, Italian sentence. |
| B-FONTS | FR-15 | not tested | not tested | - | Pending. Every `pdffonts` row must be `emb = yes` and in the Typst-bundled set; `font-request.typ` must not leak a system font. |
| B-PINNED | FR-16 | not tested | not tested | - | Pending. The mutated-sha256 manifest must fail on a checksum error. Pin to verify: Typst v0.13.1 x86_64-musl, sha256 7d214bfe...5673f, same as `container/Containerfile` TYPST_SHA256. |
| B-FAILURE | FR-17 | not tested | not tested | - | Pending (Should). Exit codes 2, 3, 4 and no partial file. |
| B-SPELL-FLAG | FR-18 | not tested | not tested | - | Pending. Exactly one flagged word in `spell-mixed.txt` against the runtime `it_IT` dictionary; `words_checked` must be above 0. |
| B-SPELL-CORRECT | FR-19 | not tested | not tested | - | Pending. `spell-correct.txt` and personal-words must produce no false positives. |
| B-DICT-SOURCE | FR-20 | not tested | not tested | - | Pending (Should). Static host reading, not sandbox evidence: runtime org.gnome.Platform//50 (commit c82961ac...06a0) lists `share/hunspell/it_IT.{aff,dic}` as symlinks to `../locale/it/hunspell/`, which does not resolve here because the Locale extension is not installed. Licence text: `share/licenses/freedesktop-sdk/dictionaries/it_IT/README_it_IT.txt`, version 5.1.1, GNU GPL 3 (LibreItalia). If the symlink dangles in CI, `sandbox_smoke.sh` exits 20 and the checksummed module goes in through a plan section 6 entry. |
| B-RECORD | FR-21 | not tested | not tested | - | Pending. Values to confirm from the sandbox run: Typst mode process, `typst --version` inside the sandbox (pinned 0.13.1), spellbook 0.3.5 from `Cargo.lock` (MPL-2.0), dictionary stem `/usr/share/hunspell/it_IT`, licence GNU GPL 3. aarch64 untested (OQ-10): Typst is x86_64 only. |
| B-PERMISSIONS | FR-22 | not tested | not tested | - | Pending the installed-permissions check. Static manifest comparison: probe finish-args `--socket=wayland`, `--socket=fallback-x11`, `--share=ipc` equal the production manifest `flatpak/io.github.paolo_santucci.Stesura.json`. No `--filesystem`, no `--share=network`. A pass that needs a new permission is recorded as fail (EC-17). |

Evidence: automated = CI run URL + artifact + criterion line, or "local: <command>" (not CI-verified);
manual = "performer: <name>; date: YYYY-MM-DD; session: <GNOME version, Wayland or X11, IM engine, Orca version>".

## Decision

MC-02: pending because the sandbox smoke has not run: on 2026-12-21 `tools/sandbox_smoke.sh --self-test` passed (11 of 11 checks, stubs only), but the real run stopped at `bwrap: Can't mount proc on /newroot/proc: Operation not permitted` while flatpak-builder built the typst module, so no Typst version, export, spelling or net-check record exists; the Typst archive itself downloaded and its checksum was accepted.

Recorded facts that do not depend on the run: Typst runs as a controlled process (mode process, AD-03); the spell checker is spellbook 0.3.5 (AD-04); aarch64 is untested (OQ-10); the probe finish-args match the production manifest statically.

## Consequences

- No exact-SHA `publish-offline-spike.yml` run exists, so nothing here cites one. After the workflow runs on the committed candidate, fill every row from its `evidence.jsonl`, replace Commit with the exact SHA, set Outcome, and run `verdict_lint.py spikes/publish-offline/VERDICT.md --experiment b --final`. The workflow's lint step fails on Outcome PENDING until then, by design.
- Risk for phase 11: the runtime dictionary files are symlinks into the Locale extension (`share/locale/it/hunspell`). If the sandbox lacks the Italian locale subset, attempt 1 finds no dictionary (exit 10, smoke exit 20) and the checksummed dictionary module is needed in the production manifest.
- Risk for phase 11: the production manifest has no Typst module yet; adding the pinned archive and the `/app/bin/typst` invocation is x86_64 only, so aarch64 builds need an alternative or no PDF export.
- B-PERMISSIONS: production finish-args are wayland, fallback-x11 and ipc only; PDF output must stay inside the app data directory, never a new `--filesystem` grant.

## History (not evidence)

Nothing earlier is cited.
