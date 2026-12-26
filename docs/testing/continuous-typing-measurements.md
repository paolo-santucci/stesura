# Typing in the continuous editor on a long book

NFR-01 on the continuous editor, before and after the fix of 2026-12-26, by the harness of [m6-measurements.md](m6-measurements.md) and [m10-measurements.md](m10-measurements.md).

## Hardware and run

- A cloud machine, **not owner hardware**: Intel(R) Xeon(R) Processor @ 2.80GHz, 4 logical cores, 16087 MiB of RAM, no graphics processor. Xvfb, not real GNOME on Wayland. The figures of Milestone 10 come from another cloud machine (2.10GHz), so compare only the figures of this page with each other.
- Before: commit b6b5ea9. After: the same commit with the fix. Both `cargo build --locked --release -p stesura --features fixture,page-views`, no RUSTFLAGS, with `CARGO_PROFILE_RELEASE_DEBUG=1` so that the profiler can name functions.
- Fixture: the example `long_book` of the core crate (100 chapters, 150,000 words); its content hash was unchanged after every run.
- Three runs of each build, in turn, with nothing else running: `xvfb-run -a dbus-run-session -- stesura --measure-editor <fixture> <report>`.

## Result

p95 from the key to the end of the next painted frame, 60 keys at each place, limit 50 ms:

| Run | Before: start, middle, end | After: start, middle, end |
| --- | --- | --- |
| 1 | 114.450, 112.053, 113.406 ms | 17.882, 17.971, 17.696 ms |
| 2 | 110.530, 111.806, 113.937 ms | 18.268, 18.354, 17.595 ms |
| 3 | 109.708, 112.248, 113.310 ms | 17.847, 18.308, 17.617 ms |
| Verdict | FAIL | PASS |

The figure includes the wait for the next frame, which is 16.7 ms at 60 Hz, so about 17 ms is the least this harness can show. The page views did not change: at most 19.717 ms after, 19.468 ms before.

## Where the time went

`perf` (999 samples a second, call graphs, debug symbols of GTK 4.22.4) during the typing of the build before the fix:

- 84 % of the processor time of the application was `gtk_label_measure`, inside the allocation of the text view.
- The labels are the chapter heads. After every key `BookEditor::refresh_chrome` calls `ChapterHeads::set_titles`, which gave each of the 100 labels its text and its attributes again. The values were the same, but GTK then drops the measured size of the label, and the next frame measured the heads of the whole book.
- The fix leaves a head alone when it reads as before.

## The virtual display is not the cause

- Drawing (`gtk_widget_render`) was 6 % of the samples of the build before the fix, 2 % of it in the renderer.
- The build before the fix gives the same p95 with another renderer: `GSK_RENDERER=cairo` 112.266, 114.090 and 115.190 ms; `GSK_RENDERER=gl` 110.617, 112.419 and 114.718 ms.
- The page views, in the same window on the same display, were already below 20 ms.

## Report of the third run after the fix (continuous layout, verbatim without the path of the fixture)

```text
Stesura editor measurements
== Hardware ==
CPU model: Intel(R) Xeon(R) Processor @ 2.80GHz
CPU logical cores: 4
RAM: 16087 MiB
== Build ==
rustc at run time: rustc 1.100.1 (20ddd0171 2026-11-25)
profile: debug assertions off (a release profile)
flags: RUSTFLAGS=none in the build environment; features=fixture,page-views
target: x86_64 linux
== Fixture ==
path: (temporary copy)
content hash before (FNV-1a 64): 5eaf625bb87cfb03
content hash after: 5eaf625bb87cfb03
unchanged: true
== Measurements ==
book: 100 chapters, 150000 words
open time: 347.632 ms
layout: continuous
input-to-render, start of the book: p50 16.740 ms, p95 17.847 ms, samples 60
edit handler, start of the book: p50 0.287 ms, p95 0.343 ms, samples 60
sheet snapshot, start of the book: p50 0.151 ms, p95 0.323 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 16.500 ms, p95 18.308 ms, samples 60
edit handler, middle of the book: p50 0.274 ms, p95 0.333 ms, samples 60
sheet snapshot, middle of the book: p50 0.125 ms, p95 0.308 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 16.670 ms, p95 17.617 ms, samples 60
edit handler, end of the book: p50 0.136 ms, p95 0.167 ms, samples 60
sheet snapshot, end of the book: p50 0.114 ms, p95 0.242 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
```
