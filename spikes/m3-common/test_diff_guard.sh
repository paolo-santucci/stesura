#!/usr/bin/env bash
# Tests for diff_guard.sh (spec 7.3, TASK-24). Each case builds a throwaway git repository.
# Usage: bash test_diff_guard.sh   (exit 0 when every case passes)
set -u
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GUARD="$HERE/diff_guard.sh"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
PASSED=0
FAILED=0

new_repo() {
  local repo="$WORK/$1"
  mkdir -p "$repo/src" "$repo/crates/stesura-core" "$repo/tests" "$repo/spikes"
  git -C "$repo" init -q -b main
  git -C "$repo" config user.email test@example.invalid
  git -C "$repo" config user.name test
  printf '[workspace]\nmembers = ["crates/stesura-core"]\nexclude = ["spikes/native-pagination"]\n' >"$repo/Cargo.toml"
  printf 'lock\n' >"$repo/Cargo.lock"
  printf 'fn main() {}\n' >"$repo/src/main.rs"
  printf '[package]\nname = "stesura-core"\n' >"$repo/crates/stesura-core/Cargo.toml"
  printf 'print(1)\n' >"$repo/tests/test_flatpak.py"
  git -C "$repo" add -A
  git -C "$repo" commit -q -m base
  git -C "$repo" checkout -q -b m3
  echo "$repo"
}

commit_all() { git -C "$1" add -A && git -C "$1" commit -q -m change; }

# expect NAME REPO EXIT_CODE [OUTPUT_PATTERN]
expect() {
  local name="$1" repo="$2" want="$3" pattern="${4:-}" out got
  out="$(bash "$GUARD" "$repo" main 2>&1)"
  got=$?
  if [ "$got" -eq "$want" ] && { [ -z "$pattern" ] || grep -q -- "$pattern" <<<"$out"; }; then
    PASSED=$((PASSED + 1))
  else
    FAILED=$((FAILED + 1))
    printf 'FAIL %s: exit %s (want %s), pattern %q\n%s\n' "$name" "$got" "$want" "$pattern" "$out"
  fi
}

r=$(new_repo spike_only); mkdir -p "$r/spikes/x"; echo ok >"$r/spikes/x/README.md"; commit_all "$r"
expect should_pass_when_only_spike_files_change "$r" 0

r=$(new_repo src_change); echo '// edit' >>"$r/src/main.rs"; commit_all "$r"
expect should_fail_when_a_committed_change_touches_src "$r" 1 'src/main.rs'

r=$(new_repo src_dirty); echo '// edit' >>"$r/src/main.rs"
expect should_fail_when_an_uncommitted_change_touches_src "$r" 1 'src/main.rs'

r=$(new_repo core_change); echo '# x' >>"$r/crates/stesura-core/Cargo.toml"; commit_all "$r"
expect should_fail_when_stesura_core_changes "$r" 1 'crates/stesura-core'

r=$(new_repo exclude_only)
sed -i 's|^exclude = .*|exclude = ["spikes/native-pagination", "spikes/x"]|' "$r/Cargo.toml"; commit_all "$r"
expect should_pass_when_root_change_is_the_exclude_list_only "$r" 0

r=$(new_repo root_other); sed -i 's|members = .*|members = []|' "$r/Cargo.toml"; commit_all "$r"
expect should_fail_when_root_change_is_not_the_exclude_list "$r" 1 'Cargo.toml'

r=$(new_repo lock_change); echo more >>"$r/Cargo.lock"; commit_all "$r"
expect should_fail_when_root_cargo_lock_changes "$r" 1 'Cargo.lock'

r=$(new_repo flatpak_test); echo '# x' >>"$r/tests/test_flatpak.py"; commit_all "$r"
expect should_fail_when_test_flatpak_is_touched "$r" 1 'test_flatpak.py'

r=$(new_repo spike_dep); printf 'x = { path = "../../spikes/x" }\n' >>"$r/crates/stesura-core/Cargo.toml"
expect should_fail_when_core_depends_on_a_spike "$r" 1 'path dependency'

r=$(new_repo ignore_attr); mkdir -p "$r/spikes/x"; printf '#[ignore]\n#[test]\nfn t() {}\n' >"$r/spikes/x/lib.rs"; commit_all "$r"
expect should_fail_when_a_new_file_has_an_ignored_test "$r" 1 'ignore'

r=$(new_repo bad_url); mkdir -p "$r/spikes/x"; printf '{"sources":[{"type":"archive","url":"https://example.invalid/a.tar"}]}\n' >"$r/spikes/x/m.json"
expect should_fail_when_a_manifest_download_has_no_sha256 "$r" 1 'sha256'

r=$(new_repo good_url); mkdir -p "$r/spikes/x"; printf '{"sources":[{"type":"archive","url":"https://example.invalid/a.tar","sha256":"ab"}]}\n' >"$r/spikes/x/m.json"
expect should_pass_when_a_manifest_download_has_sha256 "$r" 0

r=$(new_repo curl_new); mkdir -p "$r/spikes/x"; printf 'curl -O https://example.invalid/a\n' >"$r/spikes/x/get.sh"
expect should_fail_when_a_new_script_downloads_without_a_checksum "$r" 1 'download'

r=$(new_repo pending_verdict); mkdir -p "$r/spikes/chapter-sheets"
python3 -I "$HERE/verdict_lint.py" --init a >"$r/spikes/chapter-sheets/VERDICT.md"
expect should_fail_when_a_final_verdict_is_still_pending "$r" 1 'chapter-sheets'

r=$(new_repo bad_evidence); mkdir -p "$r/spikes/x"; echo '{"schema":"nope"}' >"$r/spikes/x/evidence.jsonl"
expect should_fail_when_an_evidence_record_violates_the_schema "$r" 1 'evidence.jsonl'

r=$(new_repo good_evidence); mkdir -p "$r/spikes/x"
echo '{"schema":"stesura.m3.evidence/1","experiment":"a","criterion":"A-BUILD","result":"pass","kind":"automated","environment":{"rustc":"1.0","backend":"x11-xvfb","profile":"debug","commit":"abc","runner":"ci"},"metrics":{},"detail":"ok"}' >"$r/spikes/x/evidence.jsonl"
expect should_pass_when_every_evidence_record_is_valid "$r" 0

r=$(new_repo bad_base)
out="$(bash "$GUARD" "$r" no-such-ref 2>&1)"; got=$?
if [ "$got" -eq 64 ]; then PASSED=$((PASSED + 1)); else FAILED=$((FAILED + 1)); echo "FAIL should_exit_64_when_base_ref_is_unknown: exit $got"; fi

printf 'diff_guard tests: %s passed, %s failed\n' "$PASSED" "$FAILED"
[ "$FAILED" -eq 0 ]
