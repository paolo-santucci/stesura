# Verdict: experiment {{EXPERIMENT}}

<!-- Instantiate with: python3 -I spikes/m3-common/verdict_lint.py --init {{EXPERIMENT}} > spikes/<exp>/VERDICT.md
     Fill every cell, then lint: verdict_lint.py VERDICT.md --experiment {{EXPERIMENT}} [--final] -->

| Field | Value |
|---|---|
| Date | {{DATE}} |
| Experiment | {{EXPERIMENT}} |
| Parent criteria | TBD (spec 6.1 phase 3, MC-0n) |
| Commit | TBD (exact SHA evaluated) |
| GTK / Libadwaita | TBD |
| Other versions | TBD (rustc; Typst; checker crate and version; dictionary path and licence) |
| Backend and renderer | TBD |
| Build profile | TBD |
| Time box | TBD (attempt budget, spec 4.3.4) |
| Stop rule | TBD |
| Stop rule hit | no |
| Outcome | PENDING |

| Criterion | FR | Kind | Result | Evidence | Notes |
|---|---|---|---|---|---|
{{CRITERIA_ROWS}}

Evidence: automated = CI run URL + artifact + criterion line, or "local: <command>" (not CI-verified);
manual = "performer: <name>; date: YYYY-MM-DD; session: <GNOME version, Wayland or X11, IM engine, Orca version>".

## Decision

MC-0n: pending because no criterion has been evaluated yet.

## Consequences

none

## History (not evidence)

Earlier results such as 2026-12-07 go here and are never cited in the Evidence column.
