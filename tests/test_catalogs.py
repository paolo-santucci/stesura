"""Catalog gate: template, completeness, consistency and source scan (FR-09, NFR-01).

Every rule is a function of a repository root, so it is proven on mutated copies in a
temporary directory (no gettext tools needed) and then applied to the real tree.
"""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET
from typing import NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"
TEMPLATE = "po/stesura.pot"
UPDATE_SCRIPT = "po/update-pot.sh"
CATALOGS = ("po/it.po", "po/en.po")
ITALIAN_PLURALS = "nplurals=2; plural=(n != 1);"
# The Back to Library control is an icon button since M6 (header bar, tooltip and
# accessible label only): its old mnemonic label "_Library" no longer exists.
REQUIRED_CONTEXTS = {("window subtitle", "Library")}
TEMPLATE_TOOLS = ("xgettext", "msgmerge")

# The binding module and the Italian smoke table hold literal expectations; the core
# fixture lives under crates/, outside the scanned directory.
SCAN_EXCLUDED = {"src/ui/i18n.rs", "src/ui/smoke/locale_check.rs"}
PRODUCT_NAME = "Stesura"
# Position of the msgid literals of each gettext function.
GETTEXT_ARGS = {"gettext": (0,), "ngettext": (0, 1), "pgettext": (0, 1)}
TEXT_METHODS = {
    "set_label", "set_title", "set_tooltip_text", "set_placeholder_text", "set_subtitle",
    "set_text", "with_label", "with_mnemonic", "label", "title", "subtitle",
    "tooltip_text", "placeholder_text",
}
TEXT_PATHS = {
    ("Property", "Label"), ("Property", "Description"),
    ("Label", "new"), ("WindowTitle", "new"),
}
# set_text on these receivers types author content (smoke input), not interface text.
INPUT_RECEIVERS = {"buffer", "entry"}


# --- PO files -----------------------------------------------------------------------


class Entry(NamedTuple):
    context: str | None
    msgid: str
    plural: str | None
    msgstr: tuple
    flags: frozenset
    references: tuple

    def name(self):
        prefix = f"[{self.context}] " if self.context else ""
        return f"{prefix}{self.msgid!r}"


def unquote(text):
    escapes = {"n": "\n", "t": "\t", "r": "\r"}
    body = text.strip()[1:-1]
    return re.sub(r"\\(.)", lambda m: escapes.get(m[1], m[1]), body)


def parse_po(path):
    """Return the entries of a .po or .pot file, the header included (msgid "")."""
    entries = []
    for block in re.split(r"\n[ \t]*\n", path.read_text(encoding="utf-8")):
        fields, flags, references, key = {}, set(), [], None
        for line in block.splitlines():
            if line.startswith("#,"):
                flags.update(flag.strip() for flag in line[2:].split(","))
            elif line.startswith("#:"):
                references.extend(line[2:].split())
            elif line.startswith("#"):
                continue
            elif line.startswith('"'):
                fields[key] += unquote(line)
            else:
                key, _, value = line.partition(" ")
                fields[key] = unquote(value)
        if "msgid" not in fields:
            continue
        msgstr = tuple(
            value for name, value in sorted(fields.items()) if name.startswith("msgstr")
        )
        entries.append(Entry(
            fields.get("msgctxt"), fields["msgid"], fields.get("msgid_plural"),
            msgstr, frozenset(flags), tuple(references),
        ))
    return entries


def messages(entries):
    return [entry for entry in entries if entry.msgid]


def header_of(entries):
    return next((e.msgstr[0] for e in entries if not e.msgid and e.context is None), "")


# --- Template gate ------------------------------------------------------------------


def comparable_template(text):
    return [line for line in text.splitlines() if not line.startswith('"POT-Creation-Date:')]


def missing_tool_action(environment, which):
    """What the real-tree regeneration does: "run", "skip" (host) or "fail" (CI)."""
    if all(which(tool) for tool in TEMPLATE_TOOLS):
        return "run"
    return "fail" if environment.get("CI") else "skip"


def template_errors(root):
    """Regenerate the template in a copy of the tree and compare it with the committed one."""
    missing = [name for name in (TEMPLATE, UPDATE_SCRIPT) if not (root / name).is_file()]
    if missing:
        return [f"{name} is missing" for name in missing]
    with tempfile.TemporaryDirectory() as tmp:
        copy = pathlib.Path(tmp) / "tree"
        shutil.copytree(root, copy, ignore=shutil.ignore_patterns(
            ".*", "target", "docs", "spikes", "__pycache__"))
        run = subprocess.run(
            ["sh", UPDATE_SCRIPT], cwd=copy, capture_output=True, text=True, check=False,
        )
        if run.returncode != 0:
            return [f"{UPDATE_SCRIPT} failed: {run.stderr.strip()}"]
        regenerated = (copy / TEMPLATE).read_text(encoding="utf-8")
    committed = (root / TEMPLATE).read_text(encoding="utf-8")
    if comparable_template(regenerated) == comparable_template(committed):
        return []
    return [f"{TEMPLATE} is out of date: run {UPDATE_SCRIPT}"]


def reference_errors(root):
    """References carry file names only, so that moving a line does not stale the template."""
    path = root / TEMPLATE
    if not path.is_file():
        return [f"{TEMPLATE} is missing"]
    return [
        f"{TEMPLATE}: reference {reference} has a line number (--add-location=file)"
        for entry in parse_po(path)
        for reference in entry.references
        if re.search(r":\d+$", reference)
    ]


def extraction_errors(root):
    """Every msgid of a gettext call in the sources is in the committed template (FR-06)."""
    path = root / TEMPLATE
    if not path.is_file():
        return [f"{TEMPLATE} is missing"]
    known = {(entry.context, entry.msgid) for entry in parse_po(path)}
    errors = []
    for source, tokens in source_tokens(root):
        for index, name, arguments in calls(tokens):
            if name not in GETTEXT_ARGS or not literal_arguments(name, arguments):
                continue
            values = [arguments[p][0].value for p in GETTEXT_ARGS[name]]
            key = (values[0], values[1]) if name == "pgettext" else (None, values[0])
            if key not in known:
                errors.append(f"{source}:{tokens[index].line}: {key[1]!r} is not in {TEMPLATE}")
    return errors


# --- Completeness and consistency ---------------------------------------------------


def description_paragraphs(root):
    meta = ET.parse(root / "data" / f"{APP_ID}.metainfo.xml").getroot()
    language = "{http://www.w3.org/XML/1998/namespace}lang"
    return [
        " ".join("".join(p.itertext()).split())
        for p in meta.findall("description/p")
        if language not in p.attrib
    ]


def completeness_errors(root):
    missing = [name for name in (TEMPLATE, *CATALOGS) if not (root / name).is_file()]
    if missing:
        return [f"{name} is missing" for name in missing]
    wanted = messages(parse_po(root / TEMPLATE))
    errors = []
    for catalog in CATALOGS:
        entries = parse_po(root / catalog)
        forms = re.search(r"nplurals=(\d+)", header_of(entries))
        if catalog.endswith("it.po") and f"Plural-Forms: {ITALIAN_PLURALS}" not in header_of(entries):
            errors.append(f"{catalog}: header must declare {ITALIAN_PLURALS}")
        present = {(e.context, e.msgid) for e in messages(entries)}
        errors += [
            f"{catalog}: {e.name()} of the template is absent"
            for e in wanted if (e.context, e.msgid) not in present
        ]
        errors += [f"{catalog}: {e.name()} is fuzzy" for e in entries if "fuzzy" in e.flags]
        for entry in messages(entries):
            expected = 1 if entry.plural is None else int(forms[1]) if forms else 2
            if len(entry.msgstr) != expected:
                errors.append(f"{catalog}: {entry.name()} needs {expected} plural forms")
            elif not all(entry.msgstr):
                errors.append(f"{catalog}: {entry.name()} is untranslated")
    italian = {e.msgid: e.msgstr for e in messages(parse_po(root / "po/it.po"))}
    errors += [
        f"po/it.po: AppStream description {paragraph!r} is not translated"
        for paragraph in description_paragraphs(root)
        if italian.get(paragraph, ("",))[0] in ("", paragraph)
    ]
    return errors


def placeholders(text):
    return set(re.findall(r"\{[^{}]*\}", text))


def entry_errors(entry):
    """Placeholder and mnemonic agreement of one translated entry, per plural form."""
    errors = []
    for form, translation in enumerate(entry.msgstr):
        source = entry.msgid if form == 0 or entry.plural is None else entry.plural
        if not translation:
            continue
        if placeholders(translation) != placeholders(source):
            errors.append(
                f"{entry.name()} form {form}: placeholders {sorted(placeholders(translation))}"
                f" differ from {sorted(placeholders(source))}"
            )
        if source.count("_") == 1 and translation.count("_") != 1:
            errors.append(f"{entry.name()} form {form}: needs exactly one mnemonic underscore")
    return errors


def context_errors(template):
    """Msgids that differ at most by their mnemonic underscore need distinct contexts."""
    entries = messages(parse_po(template))
    errors = [
        f"{template.name}: entry [{context}] {msgid!r} is missing"
        for context, msgid in sorted(REQUIRED_CONTEXTS)
        if (context, msgid) not in {(e.context, e.msgid) for e in entries}
    ]
    roles = {}
    for entry in entries:
        roles.setdefault(entry.msgid.replace("_", ""), []).append(entry.context)
    errors += [
        f"{template.name}: {msgid!r} is used in two roles without distinct contexts"
        for msgid, contexts in roles.items()
        if len(contexts) > 1 and (None in contexts or len(set(contexts)) < len(contexts))
    ]
    return errors


def consistency_errors(root):
    missing = [name for name in (TEMPLATE, *CATALOGS) if not (root / name).is_file()]
    if missing:
        return [f"{name} is missing" for name in missing]
    errors = [
        f"{catalog}: {error}"
        for catalog in CATALOGS
        for entry in messages(parse_po(root / catalog))
        for error in entry_errors(entry)
    ]
    return errors + context_errors(root / TEMPLATE)


# --- Rust source scan ---------------------------------------------------------------


class Token(NamedTuple):
    kind: str  # "ident", "string", "raw" or "punct"
    value: str
    line: int


RUST_TOKEN = re.compile(
    r"""
    (?P<space>\s+|//[^\n]*)
    |(?P<comment>/\*)
    |(?P<raw>[bc]?r(?P<hashes>\#*)".*?"(?P=hashes))
    |(?P<string>[bc]?"(?:\\.|[^"\\])*")
    |(?P<char>b?'(?:\\[^']+|[^'\\])')
    |(?P<ident>\w+)
    |(?P<punct>::|=>|->|\+=|.)
    """,
    re.VERBOSE | re.DOTALL,
)
OPENING = {"(": ")", "[": "]", "{": "}"}


def rust_string(literal):
    body = literal[literal.index('"') + 1:-1]
    body = re.sub(r"\\\n\s*", "", body)
    escapes = {"n": "\n", "t": "\t", "r": "\r", "0": "\0"}
    return re.sub(
        r"\\(u\{([0-9a-fA-F_]+)\}|x([0-9a-fA-F]{2})|.)",
        lambda m: chr(int((m[2] or m[3]).replace("_", ""), 16)) if m[2] or m[3]
        else escapes.get(m[1], m[1]),
        body,
    )


def comment_end(text, start):
    """End of the block comment opened at start; Rust block comments nest."""
    depth = 0
    for mark in re.compile(r"/\*|\*/").finditer(text, start):
        depth += 1 if mark[0] == "/*" else -1
        if depth == 0:
            return mark.end()
    return len(text)


def tokenize(text):
    tokens, position, line = [], 0, 1
    while position < len(text):
        match = RUST_TOKEN.match(text, position)
        kind, end = match.lastgroup, match.end()
        if kind == "comment":
            end = comment_end(text, position)
        elif kind in ("ident", "punct", "raw"):
            tokens.append(Token(kind, match[0], line))
        elif kind == "string":
            tokens.append(Token(kind, rust_string(match[0]), line))
        line += text.count("\n", position, end)
        position = end
    return tokens


def closing(tokens, start):
    """Index of the bracket that closes the one at start."""
    depth = 0
    for index in range(start, len(tokens)):
        if tokens[index].kind == "punct":
            depth += (tokens[index].value in OPENING) - (tokens[index].value in OPENING.values())
        if depth == 0:
            return index
    return len(tokens) - 1


def without_test_items(tokens):
    """Drop every item annotated #[cfg(test)] or #[cfg(all(test, ...))]."""
    kept, index = [], 0
    while index < len(tokens):
        head = [t.value for t in tokens[index:index + 7]]
        if not (head[:4] == ["#", "[", "cfg", "("]
                and (head[4:5] == ["test"] or head[4:7] == ["all", "(", "test"])):
            kept.append(tokens[index])
            index += 1
            continue
        index = closing(tokens, index + 1) + 1
        # The item ends at its first ";" or at the brace block that is its body.
        while index < len(tokens) and tokens[index].value not in (";", "{"):
            index = closing(tokens, index) + 1 if tokens[index].value in OPENING else index + 1
        if index < len(tokens):
            index = closing(tokens, index) + 1
    return kept


def source_tokens(root):
    for path in sorted((root / "src").rglob("*.rs")):
        relative = path.relative_to(root).as_posix()
        if relative not in SCAN_EXCLUDED:
            yield relative, without_test_items(tokenize(path.read_text(encoding="utf-8")))


def split_arguments(tokens, opening):
    """Top-level comma-separated arguments of the parenthesis at index opening."""
    end = closing(tokens, opening)
    arguments, current, index = [], [], opening + 1
    while index < end:
        punctuation = tokens[index].kind == "punct"
        stop = closing(tokens, index) if punctuation and tokens[index].value in OPENING else index
        if punctuation and tokens[index].value == ",":
            arguments.append(current)
            current = []
        else:
            current.extend(tokens[index:stop + 1])
        index = stop + 1
    return arguments + [current] if current else arguments


def calls(tokens):
    """Yield (index, name, arguments) for every call "name(...)" that is not a definition."""
    for index in range(len(tokens) - 1):
        token = tokens[index]
        if token.kind != "ident" or tokens[index - 1].value == "fn":
            continue
        opening = index + 1
        if tokens[opening].value == "!":
            opening += 1
        if opening < len(tokens) and tokens[opening].value == "(":
            yield index, token.value, split_arguments(tokens, opening)


def literal_arguments(name, arguments):
    """True when every msgid position of a gettext call is one plain string literal."""
    return all(
        position < len(arguments)
        and len(arguments[position]) == 1
        and arguments[position][0].kind == "string"
        for position in GETTEXT_ARGS[name]
    )


def untranslated_literals(argument):
    """String literals with words in them that reach a widget without a gettext lookup."""
    found, index = [], 0
    while index < len(argument):
        token = argument[index]
        following = argument[index + 1].value if index + 1 < len(argument) else ""
        # A gettext msgid and a replaced placeholder are not text shown as written.
        if following == "(" and token.value in (*GETTEXT_ARGS, "replace"):
            index = closing(argument, index + 1) + 1
            continue
        if token.kind in ("string", "raw"):
            words = re.sub(r"\{[^{}]*\}", "", token.value)
            if token.value != PRODUCT_NAME and re.search(r"[^\W\d_]", words):
                found.append(token.value)
        index += 1
    return found


def is_text_sink(tokens, index, name):
    previous = tokens[index - 1].value if index else ""
    if previous == "::" and (tokens[index - 2].value, name) in TEXT_PATHS:
        return True
    if name not in TEXT_METHODS or previous not in (".", "::"):
        return False
    return not (name == "set_text" and tokens[index - 2].value in INPUT_RECEIVERS)


def paired_fields(tokens, index):
    """True when "Type {" at index builds a value with an "english" field."""
    if tokens[index + 1].value != "{" or tokens[index - 1].value in ("struct", "->", "impl"):
        return False
    end = closing(tokens, index + 1)
    position = index + 2
    while position < end:
        if tokens[position].value == "english" and tokens[position + 1].value in (":", ",", "}"):
            return True
        nested = tokens[position].value in OPENING
        position = closing(tokens, position) + 1 if nested else position + 1
    return False


def concatenations(tokens):
    """Lines where "+" joins two gettext results at the same bracket level."""
    frames, found = [[0, False]], []
    for token in tokens:
        value = token.value if token.kind in ("punct", "ident") else ""
        if value in OPENING:
            frames.append([0, False])
            continue
        if value in (";", ",", "=>") or value in OPENING.values():
            count, plus = frames[-1]
            if count > 1 and plus:
                found.append(token.line)
            frames[-1] = [0, False]
            if value in OPENING.values() and len(frames) > 1:
                frames.pop()
        elif value == "+":
            frames[-1][1] = True
        elif value in GETTEXT_ARGS:
            frames[-1][0] += 1
    return found


def file_errors(tokens):
    """(line, message) for every author-visible string that bypasses the catalogs."""
    errors = []
    for index, name, arguments in calls(tokens):
        line = tokens[index].line
        if name == "tr":
            errors.append((line, "tr() pair"))
        elif name == "italian":
            errors.append((line, "italian() call"))
        elif name == "format":
            joined = sum(t.value in GETTEXT_ARGS for a in arguments for t in a if t.kind == "ident")
            if joined > 1:
                errors.append((line, "format! joins two gettext results"))
        elif name in GETTEXT_ARGS and not literal_arguments(name, arguments):
            errors.append((line, f"{name}() needs plain string literals"))
        if is_text_sink(tokens, index, name):
            errors += [
                (line, f"literal {literal!r} passed to {name}")
                for argument in arguments for literal in untranslated_literals(argument)
            ]
    for index, token in enumerate(tokens[:-1]):
        if token.value in ("Message", "Text") and paired_fields(tokens, index):
            errors.append((token.line, f"{token.value} {{ english, italian }} pair"))
    errors += [(line, "+ joins two gettext results") for line in concatenations(tokens)]
    return errors


def scan_errors(root):
    sources = list(source_tokens(root))
    if not sources:
        return [f"no Rust sources under {root / 'src'}"]
    return [
        f"{source}:{line}: {message}"
        for source, tokens in sources
        for line, message in sorted(file_errors(tokens))
    ]


# --- Proofs on mutated fixtures -----------------------------------------------------

PO_HEADER = '''msgid ""
msgstr ""
"Content-Type: text/plain; charset=UTF-8\\n"
"Plural-Forms: nplurals=2; plural=(n != 1);\\n"
'''
PARAGRAPH = "Stesura is a writing application."
TRANSLATED = (
    (None, "_New book", None, ("_Nuovo libro",)),
    ("window subtitle", "Library", None, ("Libreria",)),
    ("button", "_Library", None, ("_Libreria",)),
    (None, "Book {id} cannot be opened.", None, ("Il libro {id} non si apre.",)),
    (None, "{count} word", "{count} words", ("{count} parola", "{count} parole")),
    (None, PARAGRAPH, None, ("Stesura è un'applicazione di scrittura.",)),
)


def quoted(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def po_text(translated=True):
    blocks = [PO_HEADER]
    for context, msgid, plural, msgstr in TRANSLATED:
        lines = ["#: src/ui.rs"]
        if context:
            lines.append(f"msgctxt {quoted(context)}")
        lines.append(f"msgid {quoted(msgid)}")
        if plural:
            lines.append(f"msgid_plural {quoted(plural)}")
        for form, value in enumerate(msgstr):
            index = f"[{form}]" if plural else ""
            lines.append(f"msgstr{index} {quoted(value if translated else '')}")
        blocks.append("\n".join(lines) + "\n")
    return "\n".join(blocks)


CLEAN_SOURCE = r'''
// tr("a", "b") in a comment, /* gettext("a") + gettext("b") */ in another.
fn build(label: &gtk::Label, entry: &gtk::Entry, title: &adw::WindowTitle, n: u32) {
    label.set_label(&gettext("Saved"));
    label.set_label("");
    title.set_title("Stesura");
    title.set_subtitle(&pgettext("window subtitle", "Library"));
    let words = ngettext("{count} word", "{count} words", n).replace("{count}", &n.to_string());
    label.set_text(&format!("{words} · {}", gettext("Saved")));
    label.set_tooltip_text(Some(&gettext("A \"long\" \
        sentence")));
    entry.set_text("synthetic input");
    let _row = Row::Label(String::new());
}

#[cfg(test)]
mod tests {
    fn text() {
        assert_eq!(tr("a", "b"), "a");
        label.set_label("test only");
    }
}
'''


class FixtureCase(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)

    def put(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def assert_error(self, errors, *fragments):
        self.assertTrue(
            any(all(f in error for f in fragments) for error in errors),
            f"no error containing {fragments} in {errors}",
        )


class CatalogProofs(FixtureCase):
    def setUp(self):
        super().setUp()
        self.put(TEMPLATE, po_text(translated=False))
        for catalog in CATALOGS:
            self.put(catalog, po_text())
        self.put(
            f"data/{APP_ID}.metainfo.xml",
            f"<component><description><p>{PARAGRAPH}</p></description></component>",
        )

    def mutate(self, old, new, name="po/it.po"):
        text = (self.root / name).read_text(encoding="utf-8")
        self.assertIn(old, text)
        self.put(name, text.replace(old, new, 1))

    def test_complete_catalogs_pass(self):
        self.assertEqual(completeness_errors(self.root), [])

    def test_consistent_catalogs_pass(self):
        self.assertEqual(consistency_errors(self.root), [])

    def test_untranslated_entry_fails_naming_it(self):
        self.mutate('msgstr "_Nuovo libro"', 'msgstr ""')
        self.assert_error(completeness_errors(self.root), "_New book", "untranslated")

    def test_untranslated_english_entry_fails(self):
        self.mutate('msgstr "_Nuovo libro"', 'msgstr ""', "po/en.po")
        self.assert_error(completeness_errors(self.root), "po/en.po", "_New book")

    def test_fuzzy_entry_fails_naming_it(self):
        self.mutate('msgid "_New book"', '#, fuzzy\nmsgid "_New book"')
        self.assert_error(completeness_errors(self.root), "_New book", "fuzzy")

    def test_entry_absent_from_catalog_fails(self):
        self.mutate('msgid "_New book"', 'msgid "_Old book"')
        self.assert_error(completeness_errors(self.root), "_New book", "absent")

    def test_wrong_italian_plural_header_fails(self):
        self.mutate("nplurals=2; plural=(n != 1);", "nplurals=1; plural=0;")
        self.assert_error(completeness_errors(self.root), "header must declare")

    def test_missing_plural_form_fails(self):
        self.mutate('msgstr[1] "{count} parole"\n', "")
        self.assert_error(completeness_errors(self.root), "{count} word", "plural forms")

    def test_untranslated_description_fails(self):
        self.mutate('msgstr "Stesura è un\'applicazione di scrittura."', 'msgstr ""')
        self.assert_error(completeness_errors(self.root), "AppStream description")

    def test_dropped_count_placeholder_fails(self):
        self.mutate('msgstr[1] "{count} parole"', 'msgstr[1] "parole"')
        self.assert_error(consistency_errors(self.root), "form 1", "placeholders")

    def test_dropped_id_placeholder_fails(self):
        self.mutate("Il libro {id} non", "Il libro non")
        self.assert_error(consistency_errors(self.root), "{id}", "placeholders")

    def test_renamed_placeholder_fails(self):
        self.mutate("Il libro {id} non", "Il libro {nome} non")
        self.assert_error(consistency_errors(self.root), "{nome}")

    def test_added_placeholder_fails(self):
        self.mutate('msgstr "Libreria"', 'msgstr "Libreria {count}"')
        self.assert_error(consistency_errors(self.root), "Library", "placeholders")

    def test_dropped_mnemonic_fails(self):
        self.mutate('msgstr "_Libreria"', 'msgstr "Libreria"')
        self.assert_error(consistency_errors(self.root), "_Library", "underscore")

    def test_doubled_mnemonic_fails(self):
        self.mutate('msgstr "_Libreria"', 'msgstr "_Lib_reria"')
        self.assert_error(consistency_errors(self.root), "_Library", "underscore")

    def test_missing_library_context_fails(self):
        self.mutate('msgctxt "window subtitle"\n', "", TEMPLATE)
        self.assert_error(consistency_errors(self.root), "[window subtitle]", "missing")

    def test_two_roles_without_context_fails(self):
        self.mutate('msgid "_New book"', 'msgid "Libra_ry"', TEMPLATE)
        self.assert_error(consistency_errors(self.root), "Library", "two roles")


class TemplateProofs(FixtureCase):
    def setUp(self):
        super().setUp()
        header = 'msgid ""\nmsgstr ""\n"POT-Creation-Date: 2026-01-01\\n"\n'
        self.put(TEMPLATE, header + '\nmsgid "Old text"\nmsgstr ""\n')

    def script(self, body):
        self.put(UPDATE_SCRIPT, body)

    def test_regeneration_differing_only_in_creation_date_passes(self):
        self.script(f"sed -i 's/2026-01-01/2027-02-02/' {TEMPLATE}\n")
        self.assertEqual(template_errors(self.root), [])

    def test_new_source_message_fails_as_out_of_date(self):
        self.script(f"printf '\\nmsgid \"New text\"\\nmsgstr \"\"\\n' >> {TEMPLATE}\n")
        self.assert_error(template_errors(self.root), "out of date")

    def test_regeneration_leaves_the_tree_untouched(self):
        before = (self.root / TEMPLATE).read_bytes()
        self.script(f"echo changed > {TEMPLATE}\n")
        template_errors(self.root)
        self.assertEqual((self.root / TEMPLATE).read_bytes(), before)

    def test_failing_script_fails_with_its_message(self):
        self.script("echo 'xgettext is missing' >&2\nexit 1\n")
        self.assert_error(template_errors(self.root), "xgettext is missing")

    def test_missing_script_fails(self):
        self.assert_error(template_errors(self.root), UPDATE_SCRIPT, "missing")

    def test_missing_tool_skips_on_a_host_and_fails_on_ci(self):
        absent = lambda tool: None
        self.assertEqual(missing_tool_action({}, absent), "skip")
        self.assertEqual(missing_tool_action({"CI": "true"}, absent), "fail")
        self.assertEqual(missing_tool_action({"CI": "true"}, lambda tool: tool), "run")

    def test_file_references_pass(self):
        self.put(TEMPLATE, '#: src/ui.rs\nmsgid "a"\nmsgstr ""\n')
        self.assertEqual(reference_errors(self.root), [])

    def test_line_number_reference_fails(self):
        self.put(TEMPLATE, '#: src/ui.rs:12\nmsgid "a"\nmsgstr ""\n')
        self.assert_error(reference_errors(self.root), "src/ui.rs:12")

    def test_extracted_source_message_passes(self):
        self.put(TEMPLATE, 'msgctxt "button"\nmsgid "_Library"\nmsgstr ""\n')
        self.put("src/a.rs", 'fn f() { pgettext("button", "_Library"); }')
        self.assertEqual(extraction_errors(self.root), [])

    def test_source_message_absent_from_template_fails(self):
        self.put("src/a.rs", 'fn f() { gettext("Error text"); }')
        self.assert_error(extraction_errors(self.root), "Error text")


class ScanProofs(FixtureCase):
    def scan(self, source, name="src/ui/view.rs"):
        self.put(name, source)
        return scan_errors(self.root)

    def rejects(self, statement, fragment):
        self.assert_error(self.scan(f"fn f() {{ {statement} }}"), "src/ui/view.rs:1", fragment)

    def test_translated_source_passes(self):
        self.assertEqual(self.scan(CLEAN_SOURCE), [])

    def test_comma_string_literal_is_not_an_argument_separator(self):
        # A "," msgid (the thousands separator) is one literal, not the comma between arguments.
        self.assertEqual(self.scan('fn f() { pgettext("thousands separator", ","); }'), [])

    def test_excluded_modules_are_not_scanned(self):
        self.put("src/ui/view.rs", "")
        for name in SCAN_EXCLUDED:
            self.put(name, 'fn f() { gettext(msgid); label.set_label("Ciao"); }')
        self.assertEqual(scan_errors(self.root), [])

    def test_tree_without_sources_fails(self):
        self.assert_error(scan_errors(self.root), "no Rust sources")

    def test_tr_call_is_rejected(self):
        self.rejects('tr("a", "b");', "tr() pair")

    def test_italian_call_is_rejected(self):
        self.rejects("if italian() {}", "italian() call")

    def test_message_pair_is_rejected(self):
        self.rejects('Message { english: "a", italian: "b" };', "Message { english")

    def test_text_pair_is_rejected(self):
        self.rejects("Text { english, italian };", "Text { english")

    def test_literal_setters_are_rejected(self):
        for setter in ("set_label", "set_title", "set_tooltip_text",
                       "set_placeholder_text", "set_subtitle", "set_text"):
            with self.subTest(setter=setter):
                self.rejects(f'w.{setter}("Hello");', f"'Hello' passed to {setter}")

    def test_literal_widget_constructors_are_rejected(self):
        for call, name in (
            ('gtk::Button::with_mnemonic("_Hi")', "with_mnemonic"),
            ('gtk::Label::new(Some("Hi"))', "new"),
            ('adw::WindowTitle::new("Stesura", "Hi")', "new"),
            ('adw::ApplicationWindow::builder().title("Hi")', "title"),
        ):
            with self.subTest(call=call):
                self.rejects(f"{call};", f"passed to {name}")

    def test_literal_accessible_label_is_rejected(self):
        self.rejects('w.update_property(&[gtk::accessible::Property::Label("Hi")]);', "'Hi'")

    def test_literal_formatted_into_a_setter_is_rejected(self):
        self.rejects('w.set_label(&format!("{n} words"));', "words")

    def test_non_literal_gettext_arguments_are_rejected(self):
        for call in (
            'gettext(r"a")', 'gettext(r#"a"#)', 'gettext(concat!("a", "b"))',
            "gettext(msgid)", 'gettext(&format!("a"))', 'pgettext(context, "a")',
            'ngettext("one", many, n)',
        ):
            with self.subTest(call=call):
                self.rejects(f"{call};", "needs plain string literals")

    def test_added_gettext_results_are_rejected(self):
        for expression in (
            'gettext("a") + gettext("b")',
            'gettext("a") + " " + &gettext("b")',
            'ngettext("a", "as", n).replace("x", "y") + &pgettext("c", "b")',
        ):
            with self.subTest(expression=expression):
                self.rejects(f"let s = {expression};", "+ joins")

    def test_formatted_gettext_results_are_rejected(self):
        self.rejects('format!("{} {}", gettext("a"), gettext("b"));', "format! joins")

    def test_code_after_a_test_item_is_still_scanned(self):
        source = '#[cfg(test)]\nmod tests { fn f() { "}"; } }\nfn g() { tr("a", "b"); }'
        self.assert_error(self.scan(source), ":3", "tr() pair")


# --- The real tree ------------------------------------------------------------------


class RealTree(unittest.TestCase):
    def check(self, errors):
        self.assertFalse(errors, f"{len(errors)} error(s):\n" + "\n".join(errors))

    def test_template_is_up_to_date(self):
        missing = [n for n in (TEMPLATE, UPDATE_SCRIPT) if not (ROOT / n).is_file()]
        action = missing_tool_action(os.environ, shutil.which)
        if not missing and action == "skip":
            message = f"TEMPLATE GATE NOT RUN: {' or '.join(TEMPLATE_TOOLS)} is not installed"
            print(f"\n*** {message} ***")
            self.skipTest(message)
        if not missing and action == "fail":
            self.fail(f"{' and '.join(TEMPLATE_TOOLS)} are required on CI")
        self.check(template_errors(ROOT))

    def test_template_references_are_file_names(self):
        self.check(reference_errors(ROOT))

    def test_source_messages_are_in_the_template(self):
        self.check(extraction_errors(ROOT))

    def test_catalogs_are_complete(self):
        self.check(completeness_errors(ROOT))

    def test_catalogs_are_consistent(self):
        self.check(consistency_errors(ROOT))

    def test_sources_have_no_hardcoded_text(self):
        self.check(scan_errors(ROOT))


if __name__ == "__main__":
    unittest.main()
