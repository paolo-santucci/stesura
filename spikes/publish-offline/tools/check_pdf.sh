#!/bin/bash
# Host-side checks of an exported PDF with poppler-utils (B-EXPORT, B-FONTS).
#
# usage: check_pdf.sh [--pages N] [--size "W x H"] [--text SENTENCE]
#                     [--forbid-font NAME]... <file.pdf>
#
# Exit 0 when every check passes, 1 on the first failed check, 64 on bad usage.
# PDFINFO, PDFFONTS and PDFTOTEXT override the poppler binaries (the smoke
# self-test substitutes stubs).
set -u

PDFINFO=${PDFINFO:-pdfinfo}
PDFFONTS=${PDFFONTS:-pdffonts}
PDFTOTEXT=${PDFTOTEXT:-pdftotext}

# Families bundled in the Typst binary; pdffonts shows them without the
# "ABCDEF+" subset prefix and without spaces.
BUNDLED_FONT_PATTERN='^(LibertinusSerif|NewCM|NewComputerModern|DejaVuSansMono)'

expected_pages=3
expected_size='432 x 648'
expected_text=
forbidden_fonts=()

usage() {
  echo 'usage: check_pdf.sh [--pages N] [--size "W x H"] [--text SENTENCE] [--forbid-font NAME]... <file.pdf>' >&2
  exit 64
}

fail() {
  echo "check_pdf: FAIL: $*" >&2
  exit 1
}

while [ $# -gt 0 ]; do
  case $1 in
    --pages) [ $# -ge 2 ] || usage; expected_pages=$2; shift 2 ;;
    --size) [ $# -ge 2 ] || usage; expected_size=$2; shift 2 ;;
    --text) [ $# -ge 2 ] || usage; expected_text=$2; shift 2 ;;
    --forbid-font) [ $# -ge 2 ] || usage; forbidden_fonts+=("$2"); shift 2 ;;
    --) shift; break ;;
    -*) usage ;;
    *) break ;;
  esac
done
[ $# -eq 1 ] || usage
pdf=$1
[ -f "$pdf" ] || fail "no such file: $pdf"

info=$("$PDFINFO" "$pdf" 2>&1) || fail "pdfinfo refused $pdf: $info"
pages=$(printf '%s\n' "$info" | sed -n 's/^Pages: *//p')
[ "$pages" = "$expected_pages" ] || fail "Pages: '$pages', expected $expected_pages"
size=$(printf '%s\n' "$info" | sed -n 's/^Page size: *//p')
case $size in
  "$expected_size pts"*) ;;
  *) fail "Page size: '$size', expected '$expected_size pts'" ;;
esac

fonts=$("$PDFFONTS" "$pdf" 2>&1) || fail "pdffonts refused $pdf: $fonts"
# The first two lines are the column header and its rule. Columns are
# name, type, encoding, emb, sub, uni, object-id; type and encoding can hold
# spaces, so emb is located as the third field from the end of the row
# before the object id: "emb sub uni ID_num ID_gen" are the last five.
rows=$(printf '%s\n' "$fonts" | tail -n +3)
[ -n "$rows" ] || fail 'pdffonts lists no font'
while IFS= read -r row; do
  name=$(printf '%s\n' "$row" | awk '{print $1}')
  emb=$(printf '%s\n' "$row" | awk '{print $(NF-4)}')
  [ "$emb" = yes ] || fail "font '$name' has emb=$emb"
  base=${name#*+}
  printf '%s\n' "$base" | grep -Eq "$BUNDLED_FONT_PATTERN" \
    || fail "font '$name' is not in the Typst-bundled set"
  for forbidden in "${forbidden_fonts[@]+"${forbidden_fonts[@]}"}"; do
    case $name in *"$forbidden"*) fail "font '$name' matches forbidden '$forbidden'" ;; esac
  done
done <<<"$rows"

if [ -n "$expected_text" ]; then
  # Join wrapped lines and fold curly apostrophes so line breaks and Typst's
  # smart quotes cannot hide the sentence.
  fold() { tr '\n' ' ' | tr -s ' ' | sed "s/’/'/g"; }
  text=$("$PDFTOTEXT" "$pdf" - 2>&1 | fold) || fail "pdftotext refused $pdf"
  wanted=$(printf '%s' "$expected_text" | fold)
  case $text in
    *"$wanted"*) ;;
    *) fail "pdftotext output lacks the sentence: $expected_text" ;;
  esac
fi

echo "check_pdf: ok: $pdf (Pages $pages, $expected_size pts, fonts embedded and bundled)"
