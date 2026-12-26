# M10 page view measurements

Milestone 10, NFR-01, NFR-02 and NFR-04 on the page views, by the same harness as [m6-measurements.md](m6-measurements.md).

## Hardware

A cloud machine, **not owner hardware**: Intel(R) Xeon(R) Processor @ 2.10GHz, 4 logical cores, 16087 MiB of RAM, no graphics processor. Xvfb, not real GNOME on Wayland.

## Run

- Date: 2026-12-26, on the working tree of the pull request that adds the module, before it was merged with main.
- Build: `cargo build --locked --release -p stesura --features fixture,page-views`, no RUSTFLAGS.
- Fixture: the example `long_book` of the core crate (100 chapters, 150,000 words). The harness works on a copy.
- Command: `xvfb-run -a dbus-run-session -- target/release/stesura --measure-editor <fixture> <report>`.
- The report below is the last of the runs. In an earlier run of the same day the highest p95 of a page view was 20.061 ms.

## Report (verbatim, without the path of the fixture)

```text
Stesura editor measurements
== Hardware ==
CPU model: Intel(R) Xeon(R) Processor @ 2.10GHz
CPU logical cores: 4
RAM: 16087 MiB
== Build ==
rustc at run time: rustc 1.100.1 (20ddd0171 2026-11-25)
profile: debug assertions off (a release profile)
flags: RUSTFLAGS=none in the build environment; features=fixture,page-views
target: x86_64 linux
== Fixture ==
path: (temporary copy)
content hash before (FNV-1a 64): 025d4a739d0cdb81
content hash after: 025d4a739d0cdb81
unchanged: true
== Measurements ==
book: 100 chapters, 150000 words
open time: 315.339 ms
layout: continuous
input-to-render, start of the book: p50 84.559 ms, p95 95.452 ms, samples 60
edit handler, start of the book: p50 0.372 ms, p95 0.426 ms, samples 60
sheet snapshot, start of the book: p50 0.094 ms, p95 0.456 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 84.785 ms, p95 98.768 ms, samples 60
edit handler, middle of the book: p50 0.367 ms, p95 0.441 ms, samples 60
sheet snapshot, middle of the book: p50 0.141 ms, p95 0.547 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 85.232 ms, p95 97.509 ms, samples 60
edit handler, end of the book: p50 0.213 ms, p95 0.314 ms, samples 60
sheet snapshot, end of the book: p50 0.088 ms, p95 0.365 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
layout: single-page
time to show it: 59.931 ms
input-to-render, start of the book: p50 16.746 ms, p95 19.079 ms, samples 60
edit handler, start of the book: p50 0.365 ms, p95 0.481 ms, samples 60
sheet snapshot, start of the book: p50 0.092 ms, p95 0.498 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 16.553 ms, p95 18.949 ms, samples 60
edit handler, middle of the book: p50 0.371 ms, p95 0.469 ms, samples 60
sheet snapshot, middle of the book: p50 0.145 ms, p95 0.644 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 16.747 ms, p95 17.959 ms, samples 60
edit handler, end of the book: p50 0.191 ms, p95 0.234 ms, samples 60
sheet snapshot, end of the book: p50 0.192 ms, p95 0.696 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
layout: facing-pages
time to show it: 60.672 ms
input-to-render, start of the book: p50 16.660 ms, p95 18.838 ms, samples 60
edit handler, start of the book: p50 0.375 ms, p95 0.449 ms, samples 60
sheet snapshot, start of the book: p50 0.347 ms, p95 0.994 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 16.730 ms, p95 18.306 ms, samples 60
edit handler, middle of the book: p50 0.367 ms, p95 0.471 ms, samples 60
sheet snapshot, middle of the book: p50 0.337 ms, p95 0.691 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 16.676 ms, p95 18.523 ms, samples 60
edit handler, end of the book: p50 0.212 ms, p95 0.272 ms, samples 60
sheet snapshot, end of the book: p50 0.299 ms, p95 0.807 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
closing flush: 34.103 ms
resident memory after open: 188060 KiB
resident memory at the end: 249304 KiB
```

## Comparison with the thresholds

| ID | Threshold | Single page (start, middle, end) | Facing pages (start, middle, end) | Verdict |
| --- | --- | --- | --- | --- |
| NFR-01 input-to-render | p95 below 50 ms | 19.079, 18.949, 17.959 ms | 18.838, 18.306, 18.523 ms | PASS |
| NFR-01 edit handler | p95 below 10 ms | 0.481, 0.469, 0.234 ms | 0.449, 0.471, 0.272 ms | PASS |
| NFR-02 snapshot | p95 below 8 ms | 0.498, 0.644, 0.696 ms | 0.994, 0.691, 0.807 ms | PASS |
| NFR-04 memory | at most 500 MB | 249304 KiB at the end, after every layout | the same figure | NOT MEASURED for 50 history groups (the figure is below the limit) |

## The continuous editor on this machine

The continuous editor does not meet NFR-01 here: p95 95.452, 98.768 and 97.509 ms, against a threshold of 50 ms. On the development host of Milestone 6 it was 31.636, 34.114 and 50.752 ms.

The page views did not cause it. The build of commit b5367b3, before any change of Milestone 10, was measured on the same machine on the same day: p50 between 83 and 86 ms, p95 between 96 and 138 ms.

This is an open point for the hardening of Milestone 12, not a pass. Whether it is felt on real hardware is for owner check 2.

**Closed on 2026-12-26.** The cause was found and fixed: [continuous-typing-measurements.md](continuous-typing-measurements.md).
