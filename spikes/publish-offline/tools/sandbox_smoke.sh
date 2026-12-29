#!/bin/bash
# Sandbox proof for experiment (b), spec 4.3.2: build the PublishProbe Flatpak
# offline, run it with the network unshared and check the evidence on the host.
#
# usage: sandbox_smoke.sh [--self-test]
#
# Environment:
#   EVIDENCE_DIR        where raw output and evidence.jsonl go (default: new temp dir)
#   WORK_DIR            build and state directories (default: EVIDENCE_DIR/work)
#   SMOKE_SKIP_PREPARE  1 = reuse flatpak/vendor (otherwise prepare.sh runs; it is
#                       the only step besides the Typst download that uses the network)
#   SMOKE_SKIP_BUILD    1 = reuse the installed probe (self-test and re-runs)
#   FLATPAK, FLATPAK_BUILDER  override the executables
#
# Exit codes: 0 every check passed; 1 a check failed; 20 attempt 1 found no
# runtime dictionary (record it and add the checksummed dictionary module to the
# TASK-06 files through a plan section 6 entry); 64 usage error.
set -u

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
PROBE_DIR=$(dirname "$SCRIPT_DIR")
REPO_ROOT=$(cd "$PROBE_DIR/../.." && pwd)
APP_ID=io.github.paolo_santucci.Stesura.PublishProbe
MANIFEST=$PROBE_DIR/flatpak/$APP_ID.json
PRODUCTION_MANIFEST=$REPO_ROOT/flatpak/io.github.paolo_santucci.Stesura.json
FIXTURES_IN_SANDBOX=/app/share/stesura-publish-probe/fixtures
DICTIONARY_STEM=/usr/share/hunspell/it_IT
DICTIONARY_LICENCE_DIR=/usr/share/licenses/freedesktop-sdk/dictionaries/it_IT
ITALIAN_SENTENCE="Il giardino è bello, disse Marta, perché la primavera arriva e l'età resta aperta."

FLATPAK=${FLATPAK:-flatpak}
FLATPAK_BUILDER=${FLATPAK_BUILDER:-flatpak-builder}
RUN=("$FLATPAK" run --user --unshare=network)

fail() {
  echo "sandbox_smoke: FAIL: $*" >&2
  exit 1
}

step() {
  echo "sandbox_smoke: $*" | tee -a "$LOG" >&2
}

# Run a command, append its stdout and stderr to the raw log and keep its exit
# code in LAST_RC without aborting the script.
capture() {
  local out=$1
  shift
  "$@" >"$out" 2>"$out.err"
  LAST_RC=$?
  { echo "$ $*"; cat "$out" "$out.err"; echo "[exit $LAST_RC]"; } >>"$LOG"
}

# Run a probe mode in the sandbox; stdout lands in $1, the exit code in LAST_RC.
probe() {
  local out=$1
  shift
  capture "$out" "${RUN[@]}" "$APP_ID" "$@"
}

require_rc() {
  local want=$1 label=$2
  [ "$LAST_RC" -eq "$want" ] || fail "$label exited $LAST_RC, expected $want"
}

require_empty_stdout() {
  [ ! -s "$1" ] || fail "$2 printed a record on stdout although it must not pass"
}

setup_directories() {
  EVIDENCE_DIR=${EVIDENCE_DIR:-$(mktemp -d)}
  mkdir -p "$EVIDENCE_DIR"
  WORK_DIR=${WORK_DIR:-$EVIDENCE_DIR/work}
  mkdir -p "$WORK_DIR"
  LOG=$EVIDENCE_DIR/raw.log
  EVIDENCE=$EVIDENCE_DIR/evidence.jsonl
  : >"$LOG"
  : >"$EVIDENCE"
  APP_DATA=${HOME}/.var/app/$APP_ID/data
  OUT_DIR=$APP_DATA/probe-out
  IN_DIR=$APP_DATA/probe-in
  mkdir -p "$OUT_DIR" "$IN_DIR"
  # Earlier runs leave only files of this probe in its own data directory.
  find "$OUT_DIR" "$IN_DIR" -maxdepth 1 -type f -delete
  step "evidence directory: $EVIDENCE_DIR"
}

build_probe() {
  if [ "${SMOKE_SKIP_PREPARE:-0}" != 1 ]; then
    step 'prepare.sh (vendors the locked crates; the only network step besides the Typst archive)'
    capture "$WORK_DIR/prepare.out" "$PROBE_DIR/flatpak/prepare.sh"
    require_rc 0 prepare.sh
  fi
  step 'flatpak-builder: offline build and user install'
  capture "$WORK_DIR/build.out" "$FLATPAK_BUILDER" --user --force-clean --install --disable-rofiles-fuse \
    --state-dir="$WORK_DIR/state" "$WORK_DIR/build" "$MANIFEST"
  require_rc 0 flatpak-builder
}

# A copy of the manifest with one flipped sha256 digit must not be buildable.
check_checksum_enforced() {
  local mutated=$WORK_DIR/mutated-sha256.json
  python3 - "$MANIFEST" "$mutated" "$PROBE_DIR" <<'PY' || fail 'cannot create the mutated manifest'
import json, pathlib, sys
source, target, probe_dir = sys.argv[1:]
manifest = json.loads(pathlib.Path(source).read_text())
flipped = False
for module in manifest["modules"]:
    for entry in module.get("sources", []):
        if entry.get("type") == "dir":
            entry["path"] = str((pathlib.Path(source).parent / entry["path"]).resolve())
        elif entry.get("type") == "file":
            entry["path"] = str((pathlib.Path(source).parent / entry["path"]).resolve())
        elif "sha256" in entry and not flipped:
            digest = entry["sha256"]
            entry["sha256"] = ("0" if digest[0] != "0" else "1") + digest[1:]
            flipped = True
if not flipped:
    sys.exit("no checksummed source to mutate")
pathlib.Path(target).write_text(json.dumps(manifest, indent=2))
PY
  step 'mutated sha256 must fail flatpak-builder --download-only'
  capture "$WORK_DIR/mutated.out" "$FLATPAK_BUILDER" --download-only --force-clean \
    --state-dir="$WORK_DIR/state" "$WORK_DIR/mutated-build" "$mutated"
  [ "$LAST_RC" -ne 0 ] || fail 'mutated-sha256 manifest was accepted (B-PINNED)'
  grep -Eqi 'sha256|checksum' "$WORK_DIR/mutated.out" "$WORK_DIR/mutated.out.err" \
    || fail 'mutated manifest failed, but not on a checksum error'
}

check_permissions() {
  step 'B-PERMISSIONS: installed permissions equal production finish-args'
  capture "$WORK_DIR/permissions.out" "$FLATPAK" info --user --show-permissions "$APP_ID"
  require_rc 0 'flatpak info --show-permissions'
  python3 -I "$SCRIPT_DIR/expected_spell.py" permissions --production "$PRODUCTION_MANIFEST" \
    --probe-manifest "$MANIFEST" --installed "$WORK_DIR/permissions.out" \
    || fail 'permissions differ from production (B-PERMISSIONS)'
}

check_offline() {
  step 'B-OFFLINE: net-check must fail to connect'
  probe "$WORK_DIR/net-check.out" net-check
  require_rc 0 net-check
  grep -q '"connected":false' "$WORK_DIR/net-check.out" || fail 'net-check did not report connected:false'
  cat "$WORK_DIR/net-check.out" >>"$EVIDENCE"
}

check_export() {
  step 'B-EXPORT, B-FONTS: chapter.typ to probe-out/manuscript.pdf'
  probe "$WORK_DIR/export.out" export --source "$FIXTURES_IN_SANDBOX/chapter.typ" \
    --destination "$OUT_DIR/manuscript.pdf"
  require_rc 0 export
  cat "$WORK_DIR/export.out" >>"$EVIDENCE"
  grep -q '"mode":"process"' "$WORK_DIR/export.out" || fail 'export record lacks mode "process"'
  "$SCRIPT_DIR/check_pdf.sh" --text "$ITALIAN_SENTENCE" "$OUT_DIR/manuscript.pdf" \
    || fail 'chapter PDF failed the host checks'
  step "typst: $(sed -n 's/.*"typst_version":"\([^"]*\)".*/\1/p' "$WORK_DIR/export.out")"
}

check_font_request() {
  step 'B-FONTS: a runtime font that Typst does not bundle must not reach the PDF'
  probe "$WORK_DIR/font.out" export --source "$FIXTURES_IN_SANDBOX/font-request.typ" \
    --destination "$OUT_DIR/font-request.pdf"
  require_rc 0 'font-request export'
  cat "$WORK_DIR/font.out" >>"$EVIDENCE"
  grep -qi 'unknown font family' "$WORK_DIR/font.out" "$WORK_DIR/font.out.err" \
    || fail 'no "unknown font family" warning for the unbundled font'
  "$SCRIPT_DIR/check_pdf.sh" --pages 1 --forbid-font Adwaita "$OUT_DIR/font-request.pdf" \
    || fail 'font-request PDF names a system font'
}

check_failure_paths() {
  step 'B-FAILURE: overwrite refused, missing typst, timeout'
  local before after
  before=$(sha256sum "$OUT_DIR/manuscript.pdf" | cut -d' ' -f1)
  probe "$WORK_DIR/again.out" export --source "$FIXTURES_IN_SANDBOX/chapter.typ" \
    --destination "$OUT_DIR/manuscript.pdf"
  require_rc 2 'second export'
  require_empty_stdout "$WORK_DIR/again.out" 'second export'
  after=$(sha256sum "$OUT_DIR/manuscript.pdf" | cut -d' ' -f1)
  [ "$before" = "$after" ] || fail 'second export changed manuscript.pdf'

  probe "$WORK_DIR/missing.out" export --source "$FIXTURES_IN_SANDBOX/chapter.typ" \
    --destination "$OUT_DIR/missing-typst.pdf" --typst /app/bin/typst-missing
  require_rc 3 'export with missing typst'
  require_empty_stdout "$WORK_DIR/missing.out" 'missing typst'
  [ -s "$WORK_DIR/missing.out.err" ] || fail 'missing typst printed no message'

  probe "$WORK_DIR/slow.out" export --source "$FIXTURES_IN_SANDBOX/slow.typ" \
    --destination "$OUT_DIR/slow.pdf" --timeout-ms 500
  require_rc 4 'slow export'
  require_empty_stdout "$WORK_DIR/slow.out" 'slow export'
  [ ! -e "$OUT_DIR/slow.pdf" ] || fail 'timeout left a destination file'
  [ ! -e "$OUT_DIR/missing-typst.pdf" ] || fail 'missing typst left a destination file'
  [ -z "$(find "$OUT_DIR" -name '*.partial*' -o -name '*.tmp*' | head -n1)" ] \
    || fail 'a partial file remains in probe-out'
}

run_spell() {
  local out=$1
  shift
  probe "$out" spell --dictionary "$DICTIONARY_STEM" "$@"
  if [ "$LAST_RC" -eq 10 ]; then
    echo "sandbox_smoke: spelling attempt 1 found no dictionary at $DICTIONARY_STEM.it_IT .aff/.dic" >&2
    echo 'sandbox_smoke: record it; add the checksummed dictionary module in TASK-06 files via a plan section 6 Plan Changes entry (the single permitted next step)' >&2
    exit 20
  fi
  require_rc 0 'spell'
  cat "$out" >>"$EVIDENCE"
}

check_spelling() {
  step 'B-SPELL-FLAG, B-SPELL-CORRECT, personal word, against the runtime dictionary'
  local expected=$PROBE_DIR/fixtures/spell-expected.json
  run_spell "$WORK_DIR/spell-mixed.out" --text "$FIXTURES_IN_SANDBOX/spell-mixed.txt"
  python3 -I "$SCRIPT_DIR/expected_spell.py" flagged --evidence "$WORK_DIR/spell-mixed.out" \
    --expected-json "$expected" --fixture spell-mixed.txt || fail 'spell-mixed flagged list'
  run_spell "$WORK_DIR/spell-correct.out" --text "$FIXTURES_IN_SANDBOX/spell-correct.txt"
  python3 -I "$SCRIPT_DIR/expected_spell.py" flagged --evidence "$WORK_DIR/spell-correct.out" \
    --expected-json "$expected" --fixture spell-correct.txt || fail 'spell-correct flagged list'

  printf 'Zefirolda e d'"'"'Aragona sono nomi propri.\n' >"$IN_DIR/personal.txt"
  run_spell "$WORK_DIR/spell-personal-off.out" --text "$IN_DIR/personal.txt"
  python3 -I "$SCRIPT_DIR/expected_spell.py" flagged --evidence "$WORK_DIR/spell-personal-off.out" \
    --present Zefirolda || fail 'control: without the personal list Zefirolda must be flagged'
  run_spell "$WORK_DIR/spell-personal-on.out" --text "$IN_DIR/personal.txt" \
    --personal-words "$FIXTURES_IN_SANDBOX/personal-words.txt"
  python3 -I "$SCRIPT_DIR/expected_spell.py" flagged --evidence "$WORK_DIR/spell-personal-on.out" \
    --absent Zefirolda --absent Aragona --absent "d'Aragona" || fail 'personal words were flagged'
}

record_dictionary_source() {
  step 'B-DICT-SOURCE: dictionary files and licence as the runtime ships them'
  capture "$WORK_DIR/dictionary.out" "${RUN[@]}" --command=ls "$APP_ID" -l \
    "$DICTIONARY_STEM.aff" "$DICTIONARY_STEM.dic" "$DICTIONARY_LICENCE_DIR"
  [ "$LAST_RC" -eq 0 ] || echo 'sandbox_smoke: note: dictionary or licence listing failed (B-DICT-SOURCE is Should)' >&2
  capture "$WORK_DIR/runtime.out" "$FLATPAK" info --user --show-runtime "$APP_ID"
}

smoke() {
  setup_directories
  [ "${SMOKE_SKIP_BUILD:-0}" = 1 ] || { build_probe; check_checksum_enforced; }
  check_permissions
  check_offline
  check_export
  check_font_request
  check_failure_paths
  check_spelling
  record_dictionary_source
  step "PASS: evidence in $EVIDENCE_DIR (raw.log, evidence.jsonl)"
}

# --- self-test: stubs stand in for flatpak and the poppler tools -------------

SELF_FAILURES=0

self_expect() {
  local name=$1 want=$2 pattern=$3
  shift 3
  local err rc
  err=$("$@" 2>&1 >/dev/null)
  rc=$?
  if [ "$rc" -eq "$want" ] && { [ -z "$pattern" ] || printf '%s' "$err" | grep -q "$pattern"; }; then
    echo "ok   $name"
  else
    echo "FAIL $name (exit $rc, want $want; stderr: $err)"
    SELF_FAILURES=$((SELF_FAILURES + 1))
  fi
}

write_stub() {
  printf '#!/bin/sh\n%s\n' "$2" >"$1"
  chmod +x "$1"
}

self_test_check_pdf() {
  local dir=$1
  local pdf=$dir/fake.pdf
  printf '%%PDF-1.7\n' >"$pdf"
  local good_info='Pages:           3\nPage size:       432 x 648 pts\n'
  local good_fonts='name type encoding emb sub uni object ID\n---\nAAAAAA+LibertinusSerif-Regular CID Type 0C Identity-H yes yes yes 6 0\n'
  write_stub "$dir/info-good" "printf '$good_info'"
  write_stub "$dir/info-pages2" "printf 'Pages:           2\\nPage size:       432 x 648 pts\\n'"
  write_stub "$dir/info-size" "printf 'Pages:           3\\nPage size:       595 x 842 pts\\n'"
  write_stub "$dir/fonts-good" "printf '$good_fonts'"
  write_stub "$dir/fonts-noemb" "printf 'name type encoding emb sub uni object ID\\n---\\nAAAAAA+LibertinusSerif-Regular CID Type 0C Identity-H no yes yes 6 0\\n'"
  write_stub "$dir/fonts-system" "printf 'name type encoding emb sub uni object ID\\n---\\nAAAAAA+AdwaitaSans-Regular CID Type 0C Identity-H yes yes yes 6 0\\n'"
  write_stub "$dir/fonts-none" "printf 'name type encoding emb sub uni object ID\\n---\\n'"
  write_stub "$dir/text-good" "printf 'Il giardino è bello, disse Marta,\\nperché la primavera arriva e l’età resta aperta.\\n'"
  write_stub "$dir/text-bad" "printf 'altro testo\\n'"
  local base=(env PDFINFO="$dir/info-good" PDFFONTS="$dir/fonts-good" PDFTOTEXT="$dir/text-good")
  self_expect 'check_pdf accepts a good PDF' 0 '' "${base[@]}" "$SCRIPT_DIR/check_pdf.sh" --text "$ITALIAN_SENTENCE" "$pdf"
  self_expect 'check_pdf rejects emb=no' 1 'emb=no' env PDFFONTS="$dir/fonts-noemb" PDFINFO="$dir/info-good" "$SCRIPT_DIR/check_pdf.sh" "$pdf"
  self_expect 'check_pdf rejects Pages != 3' 1 'Pages' env PDFINFO="$dir/info-pages2" PDFFONTS="$dir/fonts-good" "$SCRIPT_DIR/check_pdf.sh" "$pdf"
  self_expect 'check_pdf rejects a wrong page size' 1 'Page size' env PDFINFO="$dir/info-size" PDFFONTS="$dir/fonts-good" "$SCRIPT_DIR/check_pdf.sh" "$pdf"
  self_expect 'check_pdf rejects a non-bundled font' 1 'not in the Typst-bundled set' env PDFINFO="$dir/info-good" PDFFONTS="$dir/fonts-system" "$SCRIPT_DIR/check_pdf.sh" "$pdf"
  self_expect 'check_pdf rejects an empty font list' 1 'no font' env PDFINFO="$dir/info-good" PDFFONTS="$dir/fonts-none" "$SCRIPT_DIR/check_pdf.sh" "$pdf"
  self_expect 'check_pdf rejects missing sentence' 1 'lacks the sentence' env PDFINFO="$dir/info-good" PDFFONTS="$dir/fonts-good" PDFTOTEXT="$dir/text-bad" "$SCRIPT_DIR/check_pdf.sh" --text "$ITALIAN_SENTENCE" "$pdf"
  printf 'not a pdf\n' >"$dir/broken.pdf"
  self_expect 'check_pdf rejects a broken fake PDF with the real poppler tools' 1 '' "$SCRIPT_DIR/check_pdf.sh" "$dir/broken.pdf"
}

# The flatpak stub prints the scenario's canned answers; it never builds.
write_flatpak_stub() {
  cat >"$1" <<'STUB'
#!/bin/sh
case "$*" in
  *--show-permissions*)
    printf '[Context]\nshared=ipc;\nsockets=wayland;fallback-x11;\nfilesystems=xdg-documents/Stesura:create;\n'
    [ "$STUB_SCENARIO" = extra-permission ] && printf 'filesystems=home;\n'
    exit 0 ;;
  *net-check*)
    if [ "$STUB_SCENARIO" = net-connects ]; then
      echo '{"criterion":"B-OFFLINE","metrics":{"connected":true}}'; exit 1
    fi
    echo '{"criterion":"B-OFFLINE","metrics":{"connected":false}}'; exit 0 ;;
  *) exit 0 ;;
esac
STUB
  chmod +x "$1"
}

self_test_smoke_flow() {
  local dir=$1
  write_flatpak_stub "$dir/flatpak"
  local base=(env HOME="$dir/home" FLATPAK="$dir/flatpak" SMOKE_SKIP_BUILD=1 EVIDENCE_DIR="$dir/evidence")
  mkdir -p "$dir/home"
  self_expect 'smoke fails when the net-check connects' 1 'net-check exited 1' "${base[@]}" STUB_SCENARIO=net-connects "$0"
  self_expect 'smoke fails when a permission is added' 1 'permissions differ' "${base[@]}" STUB_SCENARIO=extra-permission "$0"
}

self_test() {
  local dir
  dir=$(mktemp -d)
  self_test_check_pdf "$dir"
  self_test_smoke_flow "$dir"
  if python3 -I "$SCRIPT_DIR/expected_spell.py" --self-test >/dev/null 2>&1; then
    echo 'ok   expected_spell self-test'
  else
    echo 'FAIL expected_spell self-test'
    SELF_FAILURES=$((SELF_FAILURES + 1))
  fi
  echo "self-test failures: $SELF_FAILURES"
  [ "$SELF_FAILURES" -eq 0 ]
}

case ${1:-} in
  --self-test) self_test ;;
  '') smoke ;;
  *) echo 'usage: sandbox_smoke.sh [--self-test]' >&2; exit 64 ;;
esac
