#!/usr/bin/env bash
# Final guards of the M3 risk experiments (spec 7.3, TASK-24).
#
# Usage: diff_guard.sh [REPO_DIR [BASE_REF]]     (defaults: current directory, main)
#
# The changed-path set is the union of the committed diff BASE...HEAD, the uncommitted
# diff against HEAD and untracked files, so the guard also sees work not yet committed.
# Exit codes: 0 all guards hold, 1 violations (one per line), 64 usage error.
set -u
REPO="${1:-.}"
BASE="${2:-main}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SELF="$(basename "${BASH_SOURCE[0]}")"

if ! git -C "$REPO" rev-parse --verify --quiet "$BASE^{commit}" >/dev/null; then
  echo "usage: diff_guard.sh [REPO_DIR [BASE_REF]]: unknown base ref '$BASE' in '$REPO'" >&2
  exit 64
fi

VIOLATIONS=()
violation() { VIOLATIONS+=("$1"); }

CHANGED="$( { git -C "$REPO" diff --name-only "$BASE...HEAD"
              git -C "$REPO" diff --name-only HEAD
              git -C "$REPO" ls-files --others --exclude-standard; } | sort -u)"
# New files under spikes/ and .github/workflows/ (the M3 deliverables): added since BASE, or
# untracked. Build outputs and vendored sources are not authored.
NEW="$( { git -C "$REPO" diff --name-only --diff-filter=A "$BASE...HEAD"
          git -C "$REPO" ls-files --others --exclude-standard; } | sort -u \
        | grep -E '^(spikes/|\.github/workflows/)' | grep -Ev '(^|/)(target|vendor)/|(^|/)Cargo\.lock$' || true)"
# The guard's own files mention curl and #[ignore] as patterns, so they are not scanned.
NEW="$(grep -Ev "(^|/)(${SELF}|test_${SELF})$" <<<"$NEW" || true)"

# 1. Production code and the core crate are untouched.
while IFS= read -r path; do
  case "$path" in
    src/*|crates/stesura-core/*) violation "production path changed: $path" ;;
  esac
done <<<"$CHANGED"

# 2. Root Cargo.toml: only the workspace exclude list may change.
if grep -qx 'Cargo.toml' <<<"$CHANGED"; then
  other="$( { git -C "$REPO" diff -U0 "$BASE" -- Cargo.toml; } | grep -E '^[+-]' | grep -Ev '^(\+\+\+|---) ' | grep -Ev '^[+-]exclude = ' || true)"
  [ -z "$other" ] || violation "root Cargo.toml changed beyond the exclude list"
fi

# 3. Root Cargo.lock and the production Flatpak contract test are untouched.
grep -qx 'Cargo.lock' <<<"$CHANGED" && violation "root Cargo.lock changed"
grep -qx 'tests/test_flatpak.py' <<<"$CHANGED" && violation "tests/test_flatpak.py changed"

# 4. No spike is a dependency of the application or the core crate.
for manifest in "$REPO/Cargo.toml" "$REPO"/crates/*/Cargo.toml; do
  [ -f "$manifest" ] || continue
  if grep -Eq 'path[[:space:]]*=[[:space:]]*"[^"]*spikes/' "$manifest"; then
    violation "spike used as a path dependency in ${manifest#"$REPO"/}"
  fi
done

# 5. New files: no ignored tests and no download without a checksum.
while IFS= read -r path; do
  [ -f "$REPO/$path" ] || continue
  grep -Iq . "$REPO/$path" || continue
  grep -Eq '#\[ignore' "$REPO/$path" && violation "#[ignore] in new file: $path"
  case "$path" in
    *.json)
      python3 -I -c '
import json, sys
def bare(node):
    if isinstance(node, dict):
        if str(node.get("url", "")).startswith(("http://", "https://")) and "sha256" not in node:
            return True
        return any(bare(v) for v in node.values())
    if isinstance(node, list):
        return any(bare(v) for v in node)
    return False
try:
    sys.exit(1 if bare(json.load(open(sys.argv[1], encoding="utf-8"))) else 0)
except ValueError:
    sys.exit(0)' "$REPO/$path" || violation "download without sha256 in new file: $path"
      ;;
    *.sh|*.yml|*.yaml|*.py|*.toml)
      grep -Eq '(^|[^[:alnum:]_])(curl|wget)[[:space:]]' "$REPO/$path" \
        && violation "download command without a pinned checksum check in new file: $path (review)"
      ;;
  esac
done <<<"$NEW"

# 6. Verdicts pass the final lint (experiment letter per spike directory).
for pair in chapter-sheets:a publish-offline:b text-input-a11y:c; do
  verdict="$REPO/spikes/${pair%%:*}/VERDICT.md"
  [ -f "$verdict" ] || continue
  if ! lint_out="$(python3 -I -B "$HERE/verdict_lint.py" "$verdict" --experiment "${pair##*:}" --final 2>&1)"; then
    violation "verdict lint failed for spikes/${pair%%:*}/VERDICT.md: $(head -n 1 <<<"$lint_out")"
  fi
done

# 7. Every EvidenceRecord line validates against evidence_schema.json.
while IFS= read -r record_file; do
  bad="$(python3 -I -B - "$HERE" "$record_file" <<'PY'
import json, sys
sys.path.insert(0, sys.argv[1])
from test_evidence_schema import SCHEMA, violations
for number, line in enumerate(open(sys.argv[2], encoding="utf-8"), 1):
    if not line.strip():
        continue
    try:
        problems = violations(json.loads(line), SCHEMA)
    except ValueError:
        problems = ["not valid JSON"]
    for problem in problems:
        print(f"line {number}: {problem}")
PY
)"
  [ -z "$bad" ] || violation "evidence record invalid in ${record_file#"$REPO"/}: $(head -n 1 <<<"$bad")"
done < <(find "$REPO/spikes" \( -name target -o -name vendor -o -name .drafts \) -prune -o -name '*.jsonl' -print 2>/dev/null)

if [ "${#VIOLATIONS[@]}" -gt 0 ]; then
  printf '%s\n' "${VIOLATIONS[@]}"
  exit 1
fi
echo "diff guard: ok"
