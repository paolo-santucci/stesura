# publish-offline probe (experiment b)

Throwaway spike for M3 experiment (b): can the offline Flatpak sandbox export a PDF with Typst as a controlled process and flag a misspelled Italian word with a Rust Hunspell-compatible checker. It is its own Cargo workspace and is not part of the application build.

## Layout

- `src/`: probe binary (`net-check`, `export`, `spell`)
- `fixtures/`: synthetic Typst and Italian text inputs
- `flatpak/`: probe manifest; `prepare.sh` vendors the locked crates
- `tools/sandbox_smoke.sh`: builds the probe offline, runs it with `--unshare=network`, checks the evidence on the host (`--self-test` uses stubs only)
- `tests/test_probe_manifest.py`: manifest contract test

## Verdict

[VERDICT.md](VERDICT.md) is the record. Lint it with:

```sh
python3 -I spikes/m3-common/verdict_lint.py spikes/publish-offline/VERDICT.md --experiment b          # structure
python3 -I spikes/m3-common/verdict_lint.py spikes/publish-offline/VERDICT.md --experiment b --final  # outcome gate
```

The verdict stays PENDING until `publish-offline-spike.yml` has run on a committed SHA. It needs real `flatpak` sandboxing (bubblewrap with a proc mount), which some containers refuse.
