# M6 editor measurements (TASK-48)

## Hardware

Development host, **not owner hardware**. The figures below say nothing about the owner's machine or real GNOME on Wayland; owner check 1 repeats the feel check there (OQ-M6-21).

- CPU model: 11th Gen Intel(R) Core(TM) i7-11850H @ 2.50GHz
- CPU logical cores: 4
- RAM: 31743 MiB

## Run

- Date: 2026-12-23
- Worktree commit under test: 6ec01150703ae1bbc20fb129ed086aea0f94b6c5 (branch feature/m6-continuous-editor; the working tree held the uncommitted work of parallel tasks, which does not touch the measured sources)
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1
- Profile and flags: `cargo build --locked --release --features fixture -p stesura`, no RUSTFLAGS
- Fixture: `cargo run --locked --release -p stesura-core --example long_book -- <dir>` (100 chapters, 150000 words). `sha256sum` over the sorted per-file sha256sums of the fixture directory, before and after the run: `72833a9ad3afe98f3e8c22d096a14baf754dc2d01d7451267bfa66fdd49904bf` both times (identical). The harness works on a copy; its own FNV-1a hash is in the report.
- Command: `xvfb-run -a dbus-run-session -- target/release/stesura --measure-editor <fixture> <report>` (exit code 0, about 14 s wall time, including startup). One run only, so no run-to-run variance is known.

## Report (verbatim)

```text
Stesura editor measurements
== Hardware ==
CPU model: 11th Gen Intel(R) Core(TM) i7-11850H @ 2.50GHz
CPU logical cores: 4
RAM: 31743 MiB
== Build ==
rustc at run time: rustc 1.100.1 (20ddd0171 2026-11-25)
profile: debug assertions off (a release profile)
flags: RUSTFLAGS=none in the build environment; features=fixture
target: x86_64 linux
== Fixture ==
path: /tmp/claude-1000/s/465982509458/scratchpad/m6meas/fx
content hash before (FNV-1a 64): 0f120c0fd265aa27
content hash after: 0f120c0fd265aa27
unchanged: true
== Measurements ==
book: 100 chapters, 150000 words
open time: 162.222 ms
input-to-render, start of the book: p50 28.344 ms, p95 31.636 ms, samples 60
edit handler, start of the book: p50 0.245 ms, p95 0.293 ms, samples 60
sheet snapshot, start of the book: p50 0.056 ms, p95 0.123 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 28.102 ms, p95 34.114 ms, samples 60
edit handler, middle of the book: p50 0.281 ms, p95 0.338 ms, samples 60
sheet snapshot, middle of the book: p50 0.035 ms, p95 0.135 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 29.606 ms, p95 50.752 ms, samples 60
edit handler, end of the book: p50 0.133 ms, p95 0.236 ms, samples 60
sheet snapshot, end of the book: p50 0.032 ms, p95 0.132 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
closing flush: 30.040 ms
resident memory after open: 156308 KiB
resident memory at the end: 162148 KiB
```

## Comparison with the thresholds

Thresholds are [ASSUMED] (spec section 8, OQ-M6-21, OQ-M6-22). Xvfb on the development host, not real Wayland.

| ID | Threshold | Observed (from the report above) | Verdict |
| --- | --- | --- | --- |
| NFR-01 input-to-render | p95 below 50 ms, typing at start, middle and end | p95 31.636 ms (start), 34.114 ms (middle), 50.752 ms (end) | **FAIL** at the end of the book (50.752 ms is above 50 ms); start and middle are below |
| NFR-01 edit handler | p95 below 10 ms | p95 0.293 ms, 0.338 ms, 0.236 ms | PASS |
| NFR-01 0 disk operations and 0 `flush_and_wait` on the main thread while typing | 0 | Not in this report; asserted by the core test `editing_session::tests::edit_path_cost` | NOT MEASURED here |
| NFR-02 snapshot | p95 below 8 ms per frame at 100 chapters | p95 0.123 ms, 0.135 ms, 0.132 ms | PASS |
| NFR-02 0 permanent tick callbacks | grep over `src/` finds none | `exit=1` (no match lines before `exit=`; grep exit 1 means no match) | PASS |
| NFR-03 open time | at most 5 s | 162.222 ms | PASS |
| NFR-03 closing flush | at most 2 s at p95 with at most 20 s of unflushed typing | 30.040 ms, a single sample after the 180 typed characters of this run; no p95 and not 20 s of typing | NOT MEASURED (the condition is not met; the single figure is far below 2 s) |
| NFR-04 memory | at most 500 MB with 50 history groups | 156308 KiB after open, 162148 KiB at the end; the report does not state the number of history groups | NOT MEASURED (the figure is far below 500 MB, but the 50-group condition is not shown) |

Notes:

- The input-to-render figure includes the wait for the next painted frame and is quantised by the frame rate of the display (see the harness documentation in `src/ui/measure.rs`). The end-of-book p95 is above the threshold by 0.752 ms in a single run of 60 samples; it is recorded as a failure, not rounded away. Whether it is noise or a real cost at the end of the book needs more runs; this document does not claim either.
- Memory was read as `VmRSS` of the process.
- Nothing in this document comes from owner hardware, IBus, Orca or real GNOME.
