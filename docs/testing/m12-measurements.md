# Milestone 12: a book of 200,000 words

Specification NFR-01, NFR-02; LP NFR-01, NFR-02. Synthetic data.

## Hardware and run

- A cloud machine, **not owner hardware**: Intel(R) Xeon(R) Processor @ 2.10GHz, 4 logical cores, 16087 MiB of RAM, no graphics processor. Xvfb, not real GNOME on Wayland. One clean run on 2026-12-26, with nothing else running.
- Build: `cargo build --locked --release -p stesura --features fixture,cards,page-views`, from the branch of Milestone 12 with the typing fix (846098e) in it.
- Fixture: `cargo run --release -p stesura-core --example long_book -- <directory> large`: 100 chapters, 200,000 words, 500 sections with a sketch, which are the 500 cards. It has no notes: the "thousands of notes" of specification NFR-02 were **not measured**.
- Run: `xvfb-run -a dbus-run-session -- stesura --measure-editor <fixture> <report>`. It works on a copy; the hash of the content was the same after the run.

A figure runs from the action to the end of the next painted frame. It includes the wait for that frame, 16.7 ms at 60 Hz.

## Result

| Action | p95, worst layout | Budget | Verdict |
|---|---|---|---|
| Type a character | 25.713 ms | 50 ms (LP NFR-01) | PASS |
| Open the book (one sample) | 468.787 ms | 1 s | PASS |
| Scroll | 46.287 ms | 100 ms | PASS |
| Resize the window | 49.777 ms | 100 ms | PASS |
| Zoom, continuous page | 207.760 ms | 250 ms | PASS |
| Zoom, page views | 37.774 ms | 100 ms | PASS |
| Move a chapter | 46.942 ms | 100 ms | PASS |
| Move a section in Structure | 73.684 ms | 100 ms | PASS |
| Open Structure the first time (one sample) | about 930 ms | 1.5 s | PASS |
| Open Structure again, or go back | 92.769 ms (p50) | 150 ms | PASS |
| Write the last changes on closing (one sample) | 59.270 ms | 500 ms | PASS |
| Memory after opening | 190 MiB | 300 MiB | PASS |
| Memory at the end, Undo history included | 276 MiB | 400 MiB | PASS |

Only the limit for typing comes from the specification. LP NFR-02 asks to fix the other budgets **from these first measurements**, so they pass by construction: they are there to catch a later regression, and the owner can change them.

## What an author may notice

- **Zoom of the continuous page** takes about 200 ms for each step, because the whole book is measured again. The page views take about 30 ms.
- **The first opening of Structure** takes about 0.9 s, when its cards are made. The later ones take about 0.1 s.

## Report, verbatim without the path of the fixture

```text
Stesura editor measurements
== Hardware ==
CPU model: Intel(R) Xeon(R) Processor @ 2.10GHz
CPU logical cores: 4
RAM: 16087 MiB
== Build ==
rustc at run time: rustc 1.100.1 (20ddd0171 2026-11-25)
profile: debug assertions off (a release profile)
flags: RUSTFLAGS=none in the build environment; features=cards,page-views,fixture
target: x86_64 linux
== Fixture ==
path: (synthetic fixture)
content hash before (FNV-1a 64): a04af32b21ef41a1
content hash after: a04af32b21ef41a1
unchanged: true
== Measurements ==
book: 100 chapters, 200000 words
open time: 468.787 ms
layout: continuous
input-to-render, start of the book: p50 16.769 ms, p95 17.983 ms, samples 60
edit handler, start of the book: p50 0.315 ms, p95 0.366 ms, samples 60
sheet snapshot, start of the book: p50 0.192 ms, p95 0.656 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 16.645 ms, p95 18.858 ms, samples 60
edit handler, middle of the book: p50 0.332 ms, p95 0.386 ms, samples 60
sheet snapshot, middle of the book: p50 0.190 ms, p95 0.430 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 16.594 ms, p95 18.590 ms, samples 60
edit handler, end of the book: p50 0.143 ms, p95 0.188 ms, samples 60
sheet snapshot, end of the book: p50 0.201 ms, p95 0.498 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
scroll by a twentieth of the book: p50 30.316 ms, p95 31.253 ms, samples 20, 0 without a painted frame
scroll by a tenth of the window: p50 24.823 ms, p95 29.911 ms, samples 20, 0 without a painted frame
resize the window: p50 44.744 ms, p95 49.777 ms, samples 20, 0 without a painted frame
zoom in and out: p50 200.666 ms, p95 207.760 ms, samples 20, 0 without a painted frame
layout: single-page
time to show it: 66.504 ms
input-to-render, start of the book: p50 16.749 ms, p95 19.429 ms, samples 60
edit handler, start of the book: p50 0.353 ms, p95 0.388 ms, samples 60
sheet snapshot, start of the book: p50 0.127 ms, p95 0.246 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 16.788 ms, p95 19.010 ms, samples 60
edit handler, middle of the book: p50 0.344 ms, p95 0.410 ms, samples 60
sheet snapshot, middle of the book: p50 0.180 ms, p95 0.271 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 16.823 ms, p95 17.609 ms, samples 60
edit handler, end of the book: p50 0.169 ms, p95 0.214 ms, samples 60
sheet snapshot, end of the book: p50 0.065 ms, p95 0.141 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
scroll by a twentieth of the book: p50 33.844 ms, p95 43.779 ms, samples 20, 0 without a painted frame
scroll by a tenth of the window: p50 24.668 ms, p95 33.754 ms, samples 20, 0 without a painted frame
resize the window: p50 35.458 ms, p95 48.196 ms, samples 20, 0 without a painted frame
zoom in and out: p50 25.316 ms, p95 28.446 ms, samples 20, 0 without a painted frame
layout: facing-pages
time to show it: 69.156 ms
input-to-render, start of the book: p50 14.810 ms, p95 25.713 ms, samples 60
edit handler, start of the book: p50 0.364 ms, p95 0.413 ms, samples 60
sheet snapshot, start of the book: p50 0.308 ms, p95 0.521 ms, samples 20
edits, start of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, middle of the book: p50 16.734 ms, p95 18.244 ms, samples 60
edit handler, middle of the book: p50 0.369 ms, p95 0.402 ms, samples 60
sheet snapshot, middle of the book: p50 0.387 ms, p95 0.557 ms, samples 20
edits, middle of the book: 60 attempted, 60 applied, 0 without a painted frame
input-to-render, end of the book: p50 16.636 ms, p95 17.924 ms, samples 60
edit handler, end of the book: p50 0.189 ms, p95 0.219 ms, samples 60
sheet snapshot, end of the book: p50 0.343 ms, p95 0.523 ms, samples 20
edits, end of the book: 60 attempted, 60 applied, 0 without a painted frame
scroll by a twentieth of the book: p50 37.119 ms, p95 46.287 ms, samples 20, 0 without a painted frame
scroll by a tenth of the window: p50 28.006 ms, p95 36.926 ms, samples 20, 0 without a painted frame
resize the window: p50 38.594 ms, p95 43.558 ms, samples 20, 0 without a painted frame
zoom in and out: p50 28.355 ms, p95 37.774 ms, samples 20, 0 without a painted frame
move a chapter: p50 43.216 ms, p95 46.942 ms, samples 20, 0 without a painted frame
go to Structure and back: p50 92.769 ms, p95 927.989 ms, samples 20, 0 without a painted frame
move a section in Structure: p50 69.156 ms, p95 73.684 ms, samples 20, 0 without a painted frame
closing flush: 59.270 ms
resident memory after open: 194312 KiB
resident memory at the end: 283020 KiB
```
