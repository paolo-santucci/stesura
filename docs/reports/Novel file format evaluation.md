# Keep Markdown and TOML, amend ADR-15

**Verdict: keep Markdown plus TOML, but do not approve ADR-15 as written.** None of the alternatives is better for an Italian novel in a synchronised folder: Org loses formatting next to `’` and `«»`, AsciiDoc still has no finished specification, and the author of Djot has called it experimental. Seven changes must come before approval, and these faults explain most of them. ADR-15's scene break is not valid Markdown in any standard parser tested; the first section of a chapter has no identity; bold is missing; shared index files collect avoidable sync conflicts; one unknown setting stops a book from opening; and a new attribute, such as a character mark, would freeze the marked text. No real books exist yet, so all of this is still cheap to fix. Section tags, and finding where a character is named, need nothing extra in the prose beyond one short id per section. Sync behaviour here comes from documentation, source code and a simulation: **no sync tool was run, and a live two-device test is still needed.**

Your message ended mid-sentence at "Marking character". I read it as: mark or register character names, so that you can find where a given character is cited.

Evidence labels: **[T]** tested locally on 22 December 2026, **[D]** documented by the linked source, **[I]** inference or judgement.

## Markdown wins on Italian prose and readability, not on elegance

All candidates are plain text, so sync safety depends mainly on how the book is split into files, not on the markup [I]. The formats differ in what they can express and in who else can read them.

"Pandoc Markdown" means the dialect read by `pandoc -f markdown`. ADR-15 should name that exact reader, because Pandoc's other extended dialect, `commonmark_x`, behaves differently. In my test it did not italicise `Dell’*«altro»*che`, and it read underline as a generic span [T].

| Requirement | ADR-15 today | **Pandoc Markdown, amended** | Djot | Org | AsciiDoc |
|---|---|---|---|---|---|
| Bold, italic | Partial: `*i*` only; `**b**` is read-only | **Good:** `**b**`, `*i*` | Good: `*b*`, `_i_` | Good: `*b*`, `/i/` | Good: `*b*`, `_i_` |
| Underline, strike | Good: `[u]{.underline}`, `~~s~~` | **Good:** same | Partial: `[u]{.underline}` is a generic span; `{-s-}` | Good: `_u_`, `+s+` | Good, wordy: `[.underline]#u#`, `[.line-through]#s#` |
| Italian punctuation | Good | **Good** | Good | **Poor:** `l’/amico/` and `«/parola/»` fail | Good |
| Section without a title | **Poor:** `*** {#s-…}` is not a break | **Good:** `***`, then `[]{#s-…}` | Good: `{#s-…}` above `***` | Partial: a heading with properties, or an app-specific block | Good: `[#s-…]` + `--` … `--` |
| Placeholder | Partial: id only, text elsewhere | **Good:** `[text]{#p-… .placeholder}` | Good: same | Partial: needs a macro | Good: `[#p-….placeholder]#text#` |
| Character mark, if wanted | Poor: freezes the text | **Good:** `[Elisa]{.character ref="…"}` | Good: same | Partial: a link, `[[character:…][Elisa]]` | Good: `[.character]#Elisa#` |
| Readable elsewhere | Partial: stray `***` text | **Good:** many viewers; ids show as text | Partial: `*b*` looks italic in Markdown apps | Partial: mostly task and note apps | Partial: few writing apps |
| Stability | Private dialect | **Good:** established converter | Partial | Partial: Emacs is the reference | Partial: specification still incubating |

**The scene break is the clearest fault.** CommonMark allows [only spaces or tabs after the three asterisks](https://raw.githubusercontent.com/commonmark/commonmark-spec/master/spec.txt) [D]. Pandoc therefore prints `*** {#s-…}` as literal text in the manuscript, and of the parsers tried only one JavaScript plugin accepted it [T]. ADR-15's claim to be a ["Pandoc-compatible subset"](https://github.com/paolo-santucci/stesura/blob/63d69d2cb0a30f6e100582da98c6dc15d2e82257/DEVELOPMENT.md) is false on this point.

**Org is the best outliner and the wrong prose format.** Its rules accept [only certain ASCII characters beside an emphasis mark](https://orgmode.org/worg/org-syntax.html) [D]. A straight apostrophe (`l'/amico/`) works in Pandoc, but the typographic apostrophe and guillemets do not [T]. Your specification requires real Unicode typography. The usual workaround is an [invisible zero-width space](https://github.com/emacs-mirror/emacs/blob/master/doc/misc/org.org) at each such point [D], which conflicts with your "nothing hidden" rule.

**AsciiDoc is the strongest rival.** It attaches ids, tags and attributes to an untitled block, and it handled the Italian punctuation cases tested [T]. If sections with rich inline metadata were the only goal, it would win. Against it:

- The language project is [still incubating](https://projects.eclipse.org/projects/asciidoc.asciidoc-lang) and has [no releases](https://metrics.eclipse.org/projects/asciidoc.asciidoc-lang/) [D].
- It silently rewrites `...`, `--` and apostrophes [T].
- Pandoc 3.9 leaked text from an AsciiDoc comment block into its output; 3.14 did not [T].

**Djot has the cleanest grammar.** Its author described it as [still "in an experimental phase"](https://www.github.com/jgm/djot/issues/240) [D]; the reply is undated and probably from 2023. The nearest Rust peer, [Skribisto, does store its prose in Djot](https://github.com/jacquetc/skribisto/blob/095a8c99f2/README.md?plain=1#L183-L187), so this is a reasonable minority choice.

The others, in one line each:

- **CommonMark and GitHub Markdown:** no ids, tags or underline without HTML.
- **MyST:** capable, but it wraps prose in directives.
- **MultiMarkdown with CriticMarkup:** good review marks, no ids.
- **reStructuredText:** underline and strike need custom roles; sections must be indented.
- **Typst:** robust, but a changing programming language; better for PDF export.
- **Textile:** no multi-paragraph container.
- **Fountain:** right for screenplays; no strike or footnotes, and capitals can become dialogue cues.
- **LaTeX, HTML, flat ODT:** expressive, but hard to read raw. These three were assessed mostly from general knowledge.

There is a precedent for your direction. In 2026 novelWriter [replaced its own extension and header with `.md` files and a TOML header](https://github.com/vkbo/novelWriter/blob/9e6c7716ed/CHANGELOG.md?plain=1#L458-L459) [D].

## One marker at the start gives every section an identity

I recommend this form:

```markdown
***

[]{#s-7d21c0aa-5b1e-4f0e-8a33-0c4d9e6f1b27}

First paragraph of the section.
```

The `***` separates two sections. The marker paragraph names the section that **starts** there, so a chapter's first section has a marker and no `***`. Shuffling a card moves its marker and paragraphs, and the app keeps one `***` between neighbours. A section moved to the top keeps its identity, which ADR-15 cannot do today because the id belongs to the break.

The notes also support gluing the marker to the first paragraph, as `[]{#s-…}Text`. Both forms work in Pandoc [T]. I prefer the separate paragraph for three reasons [I]:

- It works the same before prose, verse and flush paragraphs.
- It can mark a section that has a card but no prose yet.
- Editing the first paragraph cannot damage it.

The cost is an empty paragraph when somebody exports with plain Pandoc. A short Pandoc filter removed the markers and the placeholder in my test [T]; Stesura's own exporter must do the same.

Three rules complete the grammar [I]:

1. A bare `***` is a normal section boundary. The section gets an id at the next edit of that chapter, not on opening. ADR-15 currently makes it a read-only block, although your own [specification example](https://github.com/paolo-santucci/stesura/blob/63d69d2cb0a30f6e100582da98c6dc15d2e82257/docs/SPECIFICATION.md) uses one.
2. If an id appears twice, both boundaries remain. The first copy keeps the id, and the other gets a new id and a copy of the metadata at the first edit, with a notice. Wait if a sync conflict copy of that chapter exists.
3. Metadata whose marker is missing is kept and listed, never deleted.

A fenced block (`:::` … `:::`) would show where a section ends, but losing one fence changed or destroyed the structure in tests [T].

## Every element has one place, and each item its own file

"Front matter" below means a short YAML block between `---` lines at the top of a file. An earlier version of this report used TOML between `+++` lines; Pandoc prints that as text, while it reads the `---` form as metadata [T]. The body is ordinary text in the same dialect.

| Element | Where it is stored | How it is written |
|---|---|---|
| Bold | Chapter file | `**text**` |
| Italic; both together | Chapter file | `*text*`; `***text***` |
| Underline | Chapter file | `[text]{.underline}` |
| Strikethrough | Chapter file | `~~text~~` |
| Section and its order | Chapter file | `***` between sections; `[]{#s-<uuid>}` at each start |
| Section tags, status, point of view | `sections/<uuid>.md`, front matter | `tags: ["ponte", "indizio"]` |
| Ghost text (the card's note) | `sections/<uuid>.md`, body | Plain text; shown grey while the section is empty; never copied into the chapter |
| Placeholder | Chapter file | `[Descrivere il ponte]{#p-<uuid> .placeholder}` |
| Note | `notes/<uuid>.md` | Front matter holds the target (book, chapter, section or point); body holds the note |
| Point a note refers to | Chapter file | `[]{#a-<uuid>}`, as in ADR-15 |
| Darling | `darlings/<uuid>.md` | Front matter holds origin and nearby words; body holds the cut text |
| Character | `characters/<uuid>.md` | Front matter holds name and aliases; body is the character's page |

**Why not one `sections.toml` and one `characters.toml`?** One research note preferred them because they mean fewer files. The sync evidence goes the other way. Sync tools handle whole files, so two unrelated additions to the same index conflict. In a text-merge test, two devices each appending one entry to a TOML list **conflicted every time**; the "union" option instead produced invalid TOML [T]. A simulation compared layouts:

| Layout, 5 offline operations per device | Devices in different chapters | Anywhere in the book |
|---|---|---|
| One file for the whole book | 100% | 100% |
| ADR-15: chapter files plus shared indexes | 39.9%, all in indexes | 71.4% |
| Chapter files, one file per note and Darling, placeholder text inline | **6.9%** | **56.1%** |

These figures give the chance that two devices, both offline, produce at least one conflict. **The mix of operations was assumed, not measured** (70% prose, 12% notes, 6% structure, 8% placeholders, 4% Darlings), so trust the ranking and not the percentages. Section and character files were not in the model; I extend the result to them by the same reasoning [I]. Shared indexes caused all conflicts in the first column but not in the second, where two devices editing the same chapter dominate.

One file per section would cut those prose conflicts further, from 51.8% to 13.7% in the same simulation. I still prefer chapter files: they read as chapters in any editor, text and section order cannot disagree, and fewer half-arrived states exist. A later merge that works by section id can recover much of the difference; a small prototype handled "moved here, edited there" without a conflict [T].

The cost of item files is that the app must scan folders to list notes, and that lists need a stored date or order value to sort by. Section files should exist only for sections that have something to store.

**Placeholder text should be inline.** With ADR-15, a plain editor shows only `[]{#p-1c8e…}`, and losing `annotations.toml` loses the reminder. Inline text can be read and searched everywhere, and it moves with the sentence. The risk is that a third-party export prints it; the `.placeholder` class lets a filter remove it. Your rule DAT-03 bans ghosts, highlights, computed numbers and NLP caches from the text. A placeholder is words you typed, so I read it as allowed. Ghost text stays out. Resolving a placeholder removes the mark, [as NEO does](https://github.com/hughhowey/neo/blob/bd76b79f59/app/footnotes.js#L403-L424), so `annotations.toml` can disappear.

**Darlings should leave no mark behind.** NEO once planted invisible markers at cut points, then [replaced them with remembered surrounding words](https://github.com/hughhowey/neo/blob/bd76b79f59/app/tabs.js#L190-L215) [D].

### Worked example

```text
books/<book-uuid>/
  book.toml                                          title, chapter titles and order
  manuscript/2bc0bc9d-e855-4eb6-84bf-bccbead9f9e3.md  one file per chapter
  sections/0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e.md    tags and card note
  sections/e4a7f6b0-92cd-4c1b-b7a5-58d1f0c3aa94.md
  characters/4c1e88d2-3b7a-4e19-a6f5-90b2c7d3e811.md
  characters/a93d5f17-6e02-4c8b-9b41-2f7de0c65a38.md
  notes/<uuid>.md
  darlings/<uuid>.md
```

The chapter file has three sections; the last has a card but no prose. Pandoc 3.1.3 read this file as intended, with two real rules, native underline and strikethrough, and all ids preserved [T].

```markdown
[]{#s-0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e}

Elisa arrivò al ponte. **Nessuno** la *aspettava*, e il biglietto era [umido]{.underline} ~~e illeggibile~~.

[Descrivere il ponte]{#p-1c8e4b5f-7d2e-4b63-8e8f-4a9b2d3c5e6f .placeholder}

«Sono qui», disse.

***

[]{#s-7d21c0aa-5b1e-4f0e-8a33-0c4d9e6f1b27}

Il capitano contò i passi. Dell’*«altro»*che nessuna traccia.

***

[]{#s-e4a7f6b0-92cd-4c1b-b7a5-58d1f0c3aa94}
```

The first section's own file (its id is the file name, so it is not repeated inside):

```markdown
---
tags: ["ponte", "indizio"]
status: "bozza"
pov: "4c1e88d2-3b7a-4e19-a6f5-90b2c7d3e811"
present: ["a93d5f17-6e02-4c8b-9b41-2f7de0c65a38"]
---

Elisa trova il biglietto e capisce di essere seguita.
```

Here `pov` points to Elisa's file below, and `present` to a second character who is there but never named.

The character file:

```markdown
---
name: "Elisa Conti"
aliases:
  - text: "Elisa"
  - text: "Conti"
    ambiguous: true
---

Trentadue anni, restauratrice.
```

The section file for `e4a7f6b0…` would hold only its card note, for example "Il capitano la raggiunge". The app shows those words as ghost text until you write there.

## Characters are best found by name, then corrected by you

Three methods answer different questions:

| Method | Question it answers | Weakness |
|---|---|---|
| Automatic match on names and aliases | "In which sections is Elisa **named**?" | Misses pronouns and dropped subjects; confuses names that are also words |
| Cast declared per section (`present: […]`) | "In which sections is Elisa **present**, even if unnamed?" | Manual; can go stale |
| Mark inside the prose | "Is **this exact mention** Elisa?" | Clutters the text; every mention needs an action |

Use the first by default, the second for what matching cannot see, and the third only as a possible later option. The app should show "named in" and "present in" separately. Skribisto already combines the first two because a scene in deep point of view ["may name nobody"](https://github.com/jacquetc/skribisto/blob/095a8c99f2/crates/mention_management/src/use_cases/scan_mentions_uc.rs) [D]. No application studied uses marks in the prose as its main index.

- **Aliases must be explicit.** StoryLine inferred first names, tagged the wrong "Lady" across scenes, and [removed the feature](https://github.com/PixeroJan/obsidian-storyline/blob/26f03f3567/CHANGELOG.md?plain=1#L127) [D].
- **Italian needs its own rules.** Treat `'` and `’` as word boundaries (`d’Elisa`), require capitals by default (Rosa, Conti), and let the longest name win.
- **Corrections** such as "this Rosa is not the character" belong in the section file, stored as the quoted words with some context. If the quote later matches nothing or several places, flag it.
- **No index file is needed.** Scanning 150,000 synthetic words for 100 aliases took 2 to 16 ms [T]. Keep any cache outside the book folder.

Do not expect full coverage. In a corpus of 100 English fiction works, [only 12.2% of entity mentions were proper names](https://arxiv.org/pdf/1912.01140) [D]. That counts all entity types, and most sections will probably still name a character at least once [I]. Accuracy on a real Italian novel was not measured.

**An inline mark can be added later without breaking books**, if one rule goes in now: when the app meets `[text]{…}` with attributes it does not know, it keeps the attributes byte for byte and lets you edit the text. Then `[il capitano]{.character ref="4c1e88d2-…"}` stays editable in an older version. Today the codec [turns such a span into read-only content](https://github.com/paolo-santucci/stesura/blob/63d69d2cb0a30f6e100582da98c6dc15d2e82257/crates/stesura-core/src/markdown/inline.rs) [D].

## Sync tools expose the loader more than the format

ADR-15 has several choices right: UUID file names, one file per chapter, one paragraph per line, ids in the text, and preserving unknown bytes. In merge tests, edits to different paragraphs, even adjacent ones, combined cleanly [T].

| Tool | What it does when both sides changed [D] | Consequence for Stesura |
|---|---|---|
| Syncthing | Older version becomes [`name.sync-conflict-….md`](https://docs.syncthing.net/users/syncing) | A wrong clock can pick the winner |
| Dropbox | Adds a ["conflicted copy"](https://help.dropbox.com/organize/conflicted-copy) | Detect it by the leading UUID |
| Nextcloud client (WebDAV) | Server text keeps the name; the copy [stays on the losing device](https://docs.nextcloud.com/server/stable/user_manual/en/desktop/conflicts.html) by default | Only that device can offer the fix |
| rclone bisync | By default [renames both versions](https://rclone.org/bisync/) | The original file name disappears |
| WebDAV mount (davfs2) | Puts the local version in [`lost+found`](https://man.archlinux.org/man/mount.davfs.8.en) | The app cannot see it; local history must cover it |

None of the documentation examined promises that several files arrive together. Tests on the project's current loader showed the effect [T]:

- A missing note body stops the **whole book** from opening.
- An empty chapter file opens as an empty chapter with no warning, contrary to STO-11.
- A section that arrived in its new chapter before leaving the old one appears twice, silently.

Mounted remotes are the weakest case. An [open report from late 2026](https://forum.rclone.org/t/google-drive-mount-truncates-files-after-gio-atomic-replacement-with-an-open-read-handle-linux-v1-76-0/54564.md) describes files truncated on an rclone Google Drive mount after the save-by-replacement method GNOME uses. Recommend a normal local folder that a tool synchronises, not a mount.

Extensibility has a similar problem. Unknown TOML keys are [refused everywhere today](https://github.com/paolo-santucci/stesura/blob/63d69d2cb0a30f6e100582da98c6dc15d2e82257/crates/stesura-core/src/storage/sidecar.rs), and any other format version is rejected. Updating one computer could lock you out on the other. The `toml_edit` library [preserves comments and order](https://docs.rs/crate/toml_edit/latest), and kept unknown keys in a test [T].

## Open and standard: yes for the prose, by your own promise for the rest

You asked for a standard, open format so that the author always owns the files. No novel-specific standard exists, so the honest test is how much survives without Stesura:

| Layer | How standard it is | Without Stesura |
|---|---|---|
| Prose, bold, italic, section breaks | [CommonMark](https://spec.commonmark.org/), an open specification under CC-BY-SA; Markdown has a [registered media type](https://www.rfc-editor.org/rfc/rfc7763.html). It is a community specification, not an ISO standard | Any text editor or Markdown app |
| Strikethrough | A common extension, used by GitHub and Pandoc | Most Markdown apps |
| Underline, ids, placeholders, verse | Pandoc's documented, open-source syntax | Pandoc reads them; other apps show the codes beside the words |
| Tags, characters, notes, Darlings | Open YAML in Markdown files, but **the key names are Stesura's** | Readable by eye and by any YAML parser |
| Title and chapter order | Open [TOML](https://toml.io/), with Stesura's key names | Readable by eye and by any TOML parser |

OpenDocument is the formal alternative, being an ISO standard. It is zipped XML, so text merging fails and one file holds everything: a good export, a poor working format [I].

Three additions make ownership real rather than theoretical [I]:

- **Publish the format.** Put a short, versioned specification in the repository under an open licence, with the sample files, so anybody can write another reader.
- **Explain it inside each book.** A small `README.txt` in the folder says what each part is and where the chapter order lives.
- **Make file names recognisable.** Names made only of UUIDs are open but unfriendly. Put the title in front when a chapter is created, for example `la-partenza.2bc0bc9d-….md`. The UUID stays the identity, and the app does not rename the file when the title changes, because renames complicate sync.

## Seven amendments come before approval

**Must-fix** means it changes the files, so decide it before you approve. **Should-fix** means behaviour that can follow, but before anyone keeps a real book in a synced folder.

1. **Must-fix: section marker.** Replace `*** {#s-…}` with `***` plus a marker paragraph at each section start, first section included. Adopt the bare-`***` and duplicate-id rules above. Name `pandoc -f markdown` as the reference reader.
2. **Must-fix: bold.** Add `**text**` and `***text***`. Your requirement EDT-01 asks for bold, but ADR-15's list omits it and the codec treats it as read-only.
3. **Must-fix: one file per item.** Use YAML front matter in notes, Darlings, sections and characters; always quote text values, and preserve unknown keys there too. Drop the shared indexes and the planned `outline.toml`. Allow notes to target a section.
4. **Must-fix: placeholders.** Store the text inline with the `.placeholder` class and drop `annotations.toml`.
5. **Must-fix: unknown attributes.** Preserve them and keep the inner text editable.
6. **Must-fix: versions and unknown keys.** Preserve unknown keys and warn about them. Open newer books read-only instead of refusing them. Add an optional `requires = […]` list in `book.toml` for features an old version must not edit. Remove today's strict check only together with the move to `toml_edit`; otherwise refusal becomes silent loss.
7. **Must-fix: verse.** Write the lines of a stanza as consecutive `| ` lines. Separated by blank lines, as now, Pandoc reads each one as its own block [T]. The cost: simple viewers run the lines together, and edits to neighbouring lines conflict when merged.
8. **Should-fix: tolerant loading.** Open incomplete books with a "not arrived yet" notice. Never treat an empty or missing file as deleted. List conflict copies and unlisted chapters.
9. **Should-fix: local state.** Keep the recovery journal, lock and caches outside the synced folder.
10. **Should-fix: automatic check.** Run every sample file through real Pandoc in the project's tests. This would have caught the scene break.
11. **Should-fix: merging.** Keep both versions by default. Merge automatically only by id and from a proven common ancestor; a wrongly chosen base silently lost an edit in tests [T].

12. **Should-fix: ownership.** Publish the format specification, and add a `README.txt` to each book folder.

## Seven decisions are yours

1. **Inline placeholder text:** do you agree it is manuscript content under DAT-03? I recommend yes.
2. **Resolved placeholders:** delete them, or keep a history? I recommend deletion, with Undo.
3. **Many small files:** do you accept them in exchange for fewer conflicts? I recommend yes.
4. **Section titles:** should sections have one? If so, store it in the section file, so it never becomes manuscript text by accident.
5. **Loose cards:** where should a section's prose live while it is outside the manuscript? I suggest a `loose/` folder using the chapter grammar. The notes did not test this.
6. **YAML beside TOML:** the product vision promises Markdown, Fountain and TOML. I recommend YAML front matter because Pandoc and note apps such as Obsidian read it; the cost is a second metadata syntax and a careful parser.
7. **Readable file names:** the specification says no file name depends on the title. I recommend relaxing that to "a title may appear in the name, but never identifies the file".

## What was not verified

- Syncthing, Dropbox, Nextcloud, rclone and davfs2 were not run. Before a synced release, test two devices with simultaneous edits, a section moved between chapters, partial arrival and an interrupted save.
- Dropbox's treatment of temporary files, and OneDrive's and Google Drive's exact conflict names, were not confirmed.
- Emacs was not run; Org results come from its source code and other parsers. Obsidian, Typora and iA Writer were not tested with these files.
- The amended format is a proposal. I checked the example chapter in Pandoc, but no Stesura code reads it yet.
- No field data was found on how often novelists edit on two offline devices, or how often they open these files in a plain editor.

## Conclusion

The choice of format matters less than the boundary it draws. Prose, section identity and your reminders belong in the chapter; everything you decide *about* the prose belongs beside it, one file per decision; and anything the app can compute belongs in neither. With that boundary fixed, tags, characters and later ideas become additions rather than new versions of the format.
