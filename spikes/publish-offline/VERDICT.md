# Verdict: experiment b

| Field | Value |
|---|---|
| Date | 2026-12-21 |
| Experiment | b |
| Parent criteria | Spec 6.1 phase 3 (b), MC-02 |
| Commit | eba5c14ec4f5b0cbf259bf55f44fc639c84d6bcd (PR #14 head; the pull_request runs check out its merge ref, so records carry that SHA) |
| GTK / Libadwaita | not applicable (no GTK in the probe); runtime org.gnome.Platform//50 |
| Other versions | Typst 0.13.1 (8ace67d9) as a controlled process, inside the sandbox; checker spellbook 0.3.5 (MPL-2.0); dictionary /usr/share/hunspell/it_IT from org.gnome.Platform//50, GNU GPL 3 (LibreItalia 5.1.1); aarch64 untested (OQ-10) |
| Backend and renderer | Flatpak sandbox on ubuntu-24.04 (flatpak run --user --unshare=network); no renderer |
| Build profile | release (cargo build --frozen --release inside flatpak-builder) |
| Time box | Dictionary attempt 1 (runtime path), attempt 2 only if attempt 1 finds no file; library mode not attempted unless process mode fails a Must criterion |
| Stop rule | One dictionary fallback, one zspell attempt on a spellbook parse failure, no library-mode Typst unless process mode fails |
| Stop rule hit | no |
| Outcome | PASS |

| Criterion | FR | Kind | Result | Evidence | Notes |
|---|---|---|---|---|---|
| B-OFFLINE | FR-14 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-OFFLINE pass, connect to 1.1.1.1:443 attempted, connected false | Inside --unshare=network |
| B-EXPORT | FR-14 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-EXPORT pass, 13024-byte PDF from fixtures/chapter.typ; sandbox_smoke.sh PASS (check_pdf.sh checks pages, size and text) | Process mode |
| B-FONTS | FR-15 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-FONTS step of sandbox_smoke.sh passed (check_pdf.sh with pdffonts); font-request.typ warns unknown font family adwaita sans | Every listed font embedded and from the Typst-bundled set; the requested system font did not reach the PDF |
| B-PINNED | FR-16 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: raw.log, mutated sha256 manifest rejected with Wrong sha256 checksum for typst-x86_64-unknown-linux-musl.tar.xz | Pinned Typst 0.13.1 x86_64-musl, same sha256 as container/Containerfile |
| B-FAILURE | FR-17 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-FAILURE step passed (overwrite refused, missing typst, timeout) | Cancellation is covered by unit tests, not by this sandbox step |
| B-SPELL-FLAG | FR-18 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-SPELL-SUMMARY flagged 1 of 15 words (cancelo) | Runtime it_IT dictionary |
| B-SPELL-CORRECT | FR-19 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-SPELL-SUMMARY flagged 0 of 9 words; personal-word case flags Zefirolda without the list and nothing with it | The control word was changed from Stesura, which the runtime dictionary accepts as an Italian noun |
| B-DICT-SOURCE | FR-20 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: raw.log, it_IT.aff and it_IT.dic are links into ../locale/it/hunspell and resolve in the sandbox; licence files under /usr/share/licenses/freedesktop-sdk/dictionaries/it_IT | README_it_IT.txt: version 5.1.1, GNU GPL 3 (LibreItalia). No bundled dictionary module needed on this runner |
| B-RECORD | FR-21 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: evidence.jsonl records typst 0.13.1 (8ace67d9) mode process and spellbook 0.3.5 with dictionary it_IT | Licences as in the header. aarch64 untested |
| B-PERMISSIONS | FR-22 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423227, artifact publish-offline-evidence: B-PERMISSIONS step passed, installed permissions equal production finish-args | wayland, fallback-x11, ipc. flatpak info reports fallback-x11 as x11 plus fallback-x11; the comparison now treats that x11 as implied, with self-test cases in both directions |

Evidence: automated = CI run URL + artifact + criterion line, or "local: <command>" (not CI-verified);
manual = "performer: <name>; date: YYYY-MM-DD; session: <GNOME version, Wayland or X11, IM engine, Orca version>".

## Decision

MC-02: pass. The probe Flatpak exports a PDF with embedded fonts and flags a misspelled Italian word with the network unshared. Recorded choices (OQ-14): Typst as a controlled process (AD-03) and spellbook 0.3.5 (AD-04) with the runtime it_IT dictionary. aarch64 is untested (OQ-10).

## Consequences

- Phase 11: the production manifest has no Typst module yet; the pinned archive is x86_64 only, so aarch64 needs an alternative or no PDF export.
- The runtime dictionary files are links into the Locale extension; a system without the Italian locale subset would have no dictionary. The CI runner had it; other locale setups are untested.
- PDF output stays inside the app data directory; no new --filesystem grant.

## History (not evidence)

Nothing earlier is cited.
