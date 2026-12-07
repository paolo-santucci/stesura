# Validation log — 2026-12-07

## Status

Partial experimental evidence only; SP-01 and SP-05 remain open.

| Check | Result |
| --- | --- |
| Native Pango runtime (standalone measurement probe) | PASS |
| Cold/warm measurement equivalence | PASS |
| Unicode insertion, one new measurement | PASS |
| Cached edited measurements vs full recomputation | PASS |
| Rust compilation, unit tests, GTK smoke and Rust benchmark | Not run |
| Typst export | Not run |
| GNOME Wayland, Orca, IME, Flatpak | Not run |

The execution container is Debian 13, x86_64, AMD EPYC 9V74, five visible CPUs, Pango 1.56.3, Noto Serif. It has no rustc, cargo, GTK 4/libadwaita development libraries or Typst; external network DNS failed. GitHub Actions reported zero runs for both push and pull_request for the initial prototype commit fedb69fb06f70b27316df47122af08819a37d5ae. No claim is made that CI succeeded.

## Actual Pango-only probe

One run of the standalone Python ctypes probe against libpango and libpangocairo (same font size, width, wrapping and paragraph spacing as the prototype, but outside GTK). The corpus is synthetic, intentionally repetitive with unique numeric prefixes; timings are exploratory, not a performance threshold.

| Metric | Observed |
| --- | ---: |
| Words | 150,043 |
| Logical paragraphs including blanks | 5,663 |
| Width / font | 592 px / 18 px |
| Cold unique measurements | 2,832 |
| Cold measurement pass | 501.97 ms |
| Warm measurement pass | 0.96 ms |
| Warm cache misses | 0 |
| Edited measurement pass | 11.92 ms |
| Edited cache misses | 1 |
| Full measurement after edit | 492.24 ms |
| Independent reference page count | 809 -> 810 |

The cached measurement output exactly matched the full recomputation. This establishes that paragraph measurement reuse is promising, not that GtkTextView's geometry is accurate or editing is responsive. The probe's reference paginator is independent Python code, not the Rust implementation. Timings exclude GTK tags, GTK layout, input, painting and frame latency.

Reproduce on Linux with Python 3 and the Pango/PangoCairo runtime libraries:

    python3 tools/pango_probe.py

The Rust benchmark in the workflow checks the prototype's own measurement path separately. Neither the Rust benchmark nor the GTK smoke test was executed locally.
