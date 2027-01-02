# Stesura UI design bible

Status: proposal, 15 December 2026; layout revised 16 December 2026 (spec UX-14…16). Derived from `docs/SPECIFICATION.md` v0.5 and `docs/canon/product-vision.md`. Where this file and the specification disagree, the specification wins until this file is updated.

## 1. Principles

The design system serves the north star: the author stays in the sentence, and every tool they switched on is at hand without extra navigation (§1.0, NAT-01…10). Four rules follow from it.

1. **Two layers, two owners.** The *chrome* (header bar, panes, dialogs, preferences, library) belongs to GNOME: it is built only from Libadwaita widgets, style classes and named colours, and it follows the system theme, accent colour, high contrast and text scaling. The *page* (the manuscript surface and everything printed on it) belongs to the book: it has its own typography and colour profiles, as NEO does. No token crosses the boundary in either direction.
2. **The page is quiet.** The writing surface shows only text and the marks the author put there. Status, counts and saving live in the bottom corners, never over the text, and the whole chrome dims while the author types (NAT-01, NAT-06, UX-15, UX-16).
3. **No custom chrome.** No hardcoded colours, custom header styles or branded widgets in the chrome (UX-05, UX-14). If Libadwaita has a widget for it, use that widget unchanged.
4. **Never colour alone.** Every state that colour shows is also shown by shape, position, text or an icon (UX-09, ROW-02).

Out of scope: the cover designer's templates (they are content, not UI) and exported documents (Typst templates, governed by EXP and PAG-04).

## 2. Platform baseline

| Item | Rule |
|---|---|
| Toolkit | GTK 4 + Libadwaita, current GNOME runtime. Use Libadwaita CSS variables (`var(--window-bg-color)`, `var(--accent-bg-color)`, …) in any app CSS, never literal colours in the chrome. |
| Colour scheme | `AdwStyleManager`: System (default), Light, Dark (UX-05). |
| Accent | The system accent colour. Stesura never sets its own accent. |
| Chrome typeface | The system UI font (Adwaita Sans on GNOME). Never overridden. |
| Icons | Symbolic icons from the Adwaita icon theme; app-specific symbolic icons drawn on the 16 px GNOME grid and shipped as resources. |
| Contrast settings | Respect `prefers-contrast: more` (GNOME high contrast) in both layers; see §4.4. |
| Motion settings | Respect `gtk-enable-animations` / reduced motion; see §7. |
| Text scaling | Chrome follows the system text scale, times the Interface Size of Preferences (OPT-02). The page follows both, with its own size and zoom (EDT-06) on top. Its sheet and margins grow with the type, so the lines break in the same places while the window has room. |

## 3. Brand

| Token | Value | Use |
|---|---|---|
| `brand.name` | Stesura | Window title, About, AppStream. |
| `brand.tagline` | Stay in the sentence. | AppStream summary, About comments, website. Never inside the running UI. |
| `brand.beige` | `#c3b497` | App icon body; AppStream `<branding>` primary colour, light scheme. |
| `brand.keys` | `#3d3a40` | App icon keys; AppStream `<branding>` primary colour, dark scheme. |
| `brand.red` | `#e01b24` | The single red key of the app icon (GNOME palette Red 3). Icon only. |

The brand colours appear only in the icon, the AppStream metadata and the store listing. They never appear in the chrome or on the page. The icon follows the GNOME app icon guidelines (`design/icons/stesura.svg`, symbolic variant `design/icons/stesura-symbolic.svg`). It shows an open book rising from the slot of a portable typewriter: a curved beige body with a 4 px front edge, dark round keys with one red key, a black roller, and a book whose pages use `page.sheet`, `page.ink` and `page.ornament`. It is drawn on the 2 px grid and scaled by 1.16 around the baseline point, so it sits on the template baseline (y 116) and spans about 111 × 100 px, matching the visual weight of other GNOME app icons (the unscaled drawing looked too small in the dock, owner feedback of 22 December), uses gradients only on curved surfaces (roller, knobs, pages) and has no outer shadow. The drop cap S is an outline, not live text. The artwork remains provisional until the release gate (ADR-01). A fallback in GNOME palette colours only (`design/icons/stesura-palette-grey.svg`: light greys for the body, the rest unchanged) is kept, not installed, in case a reviewer asks for strict palette compliance; switching means pointing `data/install.sh` at it.

Voice (from the product narrative): calm, precise, warm. UI copy uses sentence case, no exclamation marks, no promotional text (UX-08), and names actions by their result ("Restore", "Move to Darlings"), not by the mechanism.

## 4. Page tokens

These tokens apply only to the manuscript surface (`.page-surface` and its children) and to page-like views (Notes pages, Darlings text, editorial pages). The "desk" is the area around the sheet inside the scroller.

### 4.1 Page profiles (UX-05, from NEO)

| Token | Paper | Night | Light |
|---|---|---|---|
| `page.desk` | `var(--view-bg-color)` in dark scheme, `#2a2928` otherwise | `#191919` | `#efede8` |
| `page.desk-ink` (a message on the desk where there is no sheet) | `page.sheet` | `page.ink` | `page.ink` |
| `page.sheet` | `#fbfaf7` | `#232221` | `#fbfaf7` |
| `page.ink` | `#1c1c1c` (16.3:1) | `#d6d2c6` (10.5:1) | `#1c1c1c` (16.3:1) |
| `page.ink-muted` (chapter heads, scene marks, captions) | `#6a665e` (5.5:1) | `#918b7d` (4.7:1) | `#6a665e` (5.5:1) |
| `page.ink-dim` (focus mode) | `#8c8b8a` (3.3:1) | `#7c7a74` (3.7:1) | `#8c8b8a` (3.3:1) |
| `page.ornament` (drop cap tint off, scene-break glyph, card marks) | `#7c5d26` (5.8:1) | `#c9a86a` (7.0:1) | `#7c5d26` (5.8:1) |
| `page.sheet-edge` | shadow `0 4px 30px rgb(0 0 0 / .45)` | shadow `0 4px 30px rgb(0 0 0 / .7)` + 1 px `#2e2d2b` | shadow `0 4px 30px rgb(0 0 0 / .12)` + 1 px `#e2dfd8` (owner request, 2026-12-30) |
| `page.selection` | system selection colour | system selection colour | system selection colour |

Ratios are text on `page.sheet`, WCAG 2.x. Paper keeps a light sheet on a dark desk even when the chrome is dark; Light is the same sheet in a light room; Night is a dark sheet. The profile is a per-device preference (OPT-04). Until the author chooses one, the page follows the system style: Night with the dark style, Light with the light one. A chosen profile, Paper included, is independent of the chrome's colour scheme (owner decision of 26 December 2026).

### 4.2 Marks on the page

| Token | Value | Rule |
|---|---|---|
| `mark.placeholder.bg` | `#f6e3b8` | Placeholder (NOT-02). Text on it uses `#1c1c1c` in every profile (13.5:1). |
| `mark.placeholder.edge` | 2 px bottom border, `#c0392b` | Shape cue, so the mark reads without colour. |
| `mark.placeholder.radius` | 2 px | |
| `mark.unresolved` | `#c0392b` (5.2:1 on Paper) | Left edge of unresolved stickies in lists; always with the word or icon for "unresolved". |
| `mark.footnote` | superscript numeral, `page.ornament`, 0.68 × body size, raised by 0.4 em | Arabic, through the whole book. It never makes its line higher, and stays on the line of the word before it. |
| `mark.box` | fill `page.ink` at 4 %, 1 px edge of `page.ink-muted` at 60 %, radius 2 px, 16 px and 12 px inside, 1.1 × `type.box` over and under | The frame of a LitRPG box. High contrast: no fill, the edge in the whole ink. |
| `mark.mode` | 1 px outline in the colour of the text, radius 6 px, 1 px and 8 px inside, bold caption | The mode of the Vim keys in the corner. Never dims. |
| `mark.block-caret` | `page.ink` over the character, the letter in the colour of the sheet | Normal and the visual modes of the Vim keys. As high as the line; the selection keeps its own colour beside it. |
| `mark.nb-space` | `page.ink` at 15 % (22 % in Night) | Behind a non-breaking space or hyphen, as wide as the character; a 1 px tick where a soft hyphen or a very narrow space is. Only when the option is on (OPT-02), never in a file or an export. |
| `mark.search-hit` | system selection colour at 40 %, current hit at 100 % with white letters | In titles too. On a drop cap the mark is as high as the large letter. High contrast: ink and sheet change places, on the current hit alone; the others keep the 40 %. |
| `mark.removed` | `page.ornament` at 20 % behind the word, and a double underline in `page.ornament` | A word of a snapshot that the book no longer has (STO-09, 6.7). The double line tells it without colour, and apart from the underline and strikethrough of the author. Values assumed, 26 December 2026. |
| `mark.spelling` | Pango error underline, libadwaita error colour for the sheet's lightness: `#c30000` on Paper, `#ff938c` in Night | On request only (spellcheck is on demand). Never under the word being typed. |

### 4.3 Typography (EDT-04, EDT-06, "Immediate typography")

Bundled fonts are OFL or GUST-licensed and listed in the SEC-02 audit. Defaults are NEO's, with Linux substitutes where NEO relies on Windows or macOS fonts.

| Token | Value |
|---|---|
| `type.body.default` | Gelasio (metric-compatible with Georgia, NEO's default) |
| `type.body.choices` | Gelasio, TeX Gyre Pagella (Palatino), Libre Baskerville, Source Serif, Jost, iA Writer Quattro (owner decision of 26 December 2026). Any other installed font needs the feature Alignment and Other Fonts |
| `type.body.size` | 17 px default, 8–22 px range (NEO), step 1 px |
| `type.body.line-height` | 1.75 |
| `type.body.indent` | 2 em; 0 for the first paragraph of a chapter or scene and for flush paragraphs |
| `type.body.align` | Justified with language hyphenation; left-aligned when the author turns justification off |
| `type.poetry.inset` | 2.5 em each side, no indent |
| `type.dropcap.literary` | Libre Bodoni |
| `type.dropcap.fantasy` | TeX Gyre Chorus |
| `type.dropcap.scifi` | Jost |
| `type.dropcap.lines` | 3 lines, first paragraph of prose only, never on boxes or verse |
| `type.chapter-head` | body font, 1.6 em, `page.ink-muted`, centred, 4 em above, 2 em below |
| `type.scene-break` | three asterisks on one line, `* * *`, centred, in `page.ornament`, 1.5 em above and below |
| `type.screenplay` | Courier Prime 12 pt equivalent, industry layout (SCR) |
| `type.mono` | IBM Plex Mono (LitRPG boxes, code-like inserts) |
| `type.box` | `type.mono` at 0.82 × body size, lines of 1.6 em, no indent, left-aligned, never hyphenated |
| `type.footnote` | body font, 0.8 × body size, lines of 1.2 em of the body (the words of a footnote under the text) |
| `type.note` | body font, italic, 0.82 × body size (notes and sticky text on the page) |

iA Writer Quattro is shipped under the name Stesura Quattro and listed as "Quattro": two of its files declare a wrong weight and were corrected, and a changed file may not keep the reserved name (OFL).

The drop cap stands on the text of the page views, the preview and the PDF. The continuous view does not draw it.

`type.body.align` in the continuous editor: justification is on (`GtkJustification::Fill`); hyphenation is not rendered, because `GtkTextView` offers no guarantee of it. Lines may therefore show wider word gaps than the paginated page will. The values of the token do not change.

The page views hyphenate with the patterns of the book's language, in words of five letters or more; a language without patterns is justified without hyphens. The hyphen hangs past the margin by about its own width.

<!-- CANON GAP (OQ-M6-09, FR-82): `type.body.align` asks for language hyphenation and `GtkTextView` gives justification without a hyphenation guarantee. Decision: 2026-12-23, the continuous editor keeps justification on and renders no hyphenation; hyphenation is left to the paginated widget and the Typst export. Closed for the page views on 2026-12-26 (Milestone 10); the continuous editor stays as decided. -->

### 4.4 Page geometry

| Token | Regular | Wide | Wider |
|---|---|---|---|
| `page.width` | 720 px logical | 900 px | 1080 px |
| `page.pad-x` | 72 px | 56 px | 40 px |
| `page.pad-top` / `pad-bottom` | 70 px / 90 px | same | same |
| `page.gap` | 44 px | same | same |
| `page.desk-top` | 28 px | same | same |
| `page.min-height` | window height − 2 × `page.desk-top` | same | same |

`page.gap` is the desk between the sheets of two chapters in the continuous view, × zoom. Owner decision of 25 December 2026: as in NEO, whose gap measures 44 px next to 17 px body text. No mockup shows it.

`page.desk-top` is the desk above the first sheet of the book, and above the sheet of a chapter the author jumps to, × zoom. Owner decision of 25 December 2026; the size is that of mockups 01 and 03.

`page.min-height` is the least height of a sheet in the continuous view, for the height of the text area: a chapter with little text still fills the window, with `page.desk-top` of desk showing below it as above it. The blank is below the text. The same desk ends the book. Owner decision of 25 December 2026, as in NEO.

The scene break mark is an owner decision of 25 December 2026, as in NEO; it replaces the `⁂` that the mockups draw.

The background of selected text is the system selection colour (the accent at 30 %, the ink at 10 % without focus) and is as tall as its line: it never covers the chapter head, the blank paper or the desk between sheets.

Page views (off by default, decision of 15 December): sheet ratio `1.5926` (13.5 × 21.5 cm, the default) or `1.5` (6 × 9 in), margins 12 % of the sheet width, gap between sheets 28 px × zoom, single or facing pages. Zoom scales the whole page layer, 50–200 %, per view (EDT-06). In the continuous page, below `page.width + 2 × 24 px` of window width the sheet fills the window with `page.pad-x` reduced to 24 px.

The author chooses the size in Preferences, Page (6.9); the preview and the PDF have the same. Owner decision of 26 December 2026: the shape of a printed novel, in place of A4. US Letter is only for screenplays (SCR-01).

| Page view | Rule |
|---|---|
| Sheet at zoom 100 % | as wide as `page.width`, whatever the size of the page; the height follows the ratio |
| Window narrower than the sheets and 24 px on each side | the sheets shrink to fit, down to half their size; below that the desk scrolls sideways |
| Line breaks | those of zoom 100 %, whatever the zoom or the window: drawing is scaled, the text is not laid out again |
| Facing pages | page 1 is alone on the right, as in a book |
| Chapter | starts on a new page, with its head as in 6.4 |
| Page number | centred in the bottom margin, 0.75 em, `page.ink-muted`; absent until the pages before it are counted, never provisional |
| Sketch of a section | as in 6.4, but cut after 10 lines with "…"; its lines end before "Dismiss" |
| Misspelled word | `mark.spelling`, drawn by the page itself |
| Choice of the layout | main menu, section Layout: Continuous, Single Page, Facing Pages; there only while the module is on. The next book opens in the last one |

<!-- CANON GAP (M10, PAG-01, PAG-02): no mockup shows the page views. Decision: 2026-12-26, assumed: the table above. The layouts have no shortcut of their own: the HIG names none for them, and the menu is reached with F10. -->

### 4.5 Contrast variants

- **Brighter Interface** (UX-06), one switch for writing and the library and one for Structure, Notes, Darlings and the panes: `page.ink-muted` becomes `#5f5a4f` (Paper/Light, 6.6:1) and `#a39d8f` (Night, 5.9:1); chrome secondary labels use `.dim-label` replaced by full opacity.
- **High contrast** (system): the sheet becomes `#ffffff` / ink `#000000` (Paper, Light) or `#000000` / `#ffffff` (Night); muted ink equals ink; focus-mode dimming is replaced by a 3 px margin bar beside the active paragraph or sentence; placeholder marks get a 1 px full border in the ink colour.

## 5. Chrome tokens

The chrome adds almost nothing to Libadwaita. These are the only Stesura values.

| Token | Value | Notes |
|---|---|---|
| `space.unit` | 6 px | Libadwaita rhythm. Allowed steps: 3, 6, 12, 18, 24, 36, 48. |
| `radius.card` | 12 px | Outline cards, bookshelf covers (Libadwaita `.card` radius). |
| `radius.small` | 6 px | Chips, the zoom entry, list highlights (Libadwaita button radius). |
| `pane.width` | 260 px default, 200–360 px, remembered | BOOK, MARGIN, LOOSE CARDS. |
| `breakpoint.narrow` | 720 sp | Below it, panes overlay the page (`AdwOverlaySplitView` collapsed). |
| `breakpoint.compact` | 600 sp | Below it, the view switcher moves to an `AdwViewSwitcherBar` at the bottom and the corner status moves to the header subtitle (UX-14, UX-16). |
| `type.pane-heading` | `.caption-heading`, uppercase label | BOOK, MARGIN, LOOSE CARDS and their section headings. |
| `type.stats` | `.numeric`, `.caption`, colour `page.ink-muted` on the desk | Corner status (UX-16). |
| `chrome.dimmed-opacity` | 0.55 | Chrome while typing (UX-15). Keeps primary labels and icons ≥ 3:1 in both schemes (dark 0.35 and light 0.55 are the minimums); `.dim-label` text switches to the full foreground colour while dimmed so it stays ≥ 3:1. |

Colours in the chrome come only from Libadwaita named colours and style classes (`.accent`, `.success`, `.warning`, `.error`, `.dim-label`, `.card`, `.boxed-list`, `.navigation-sidebar`).

## 6. Components

Libadwaita widgets are used as shipped. The components below are the ones specific to Stesura; each lists anatomy, states and accessibility.

### 6.1 Project window (UX-01, UX-14)

Anatomy, top to bottom: `AdwHeaderBar` → `AdwOverlaySplitView` (start pane BOOK, content, end pane MARGIN or LOOSE CARDS) → content with the corner status. No bottom bar on wide windows.

| Header zone | Content | Widget |
|---|---|---|
| Start | Back to Library, BOOK pane toggle | Flat icon buttons with tooltips |
| Centre | Manuscript, Notes, Structure, Darlings | `AdwViewSwitcher` (icon + label); Ctrl+1…4 |
| End | Search, MARGIN pane toggle, primary menu | Flat icon buttons, `open-menu-symbolic` |

- Below `breakpoint.compact` the switcher moves to an `AdwViewSwitcherBar` at the bottom, and the header centre shows the book title with chapter and word count as subtitle.
- **One view only.** While Manuscript is the only built view, the header centre shows the book title (`AdwWindowTitle`) and no `AdwViewSwitcher`: no control is shown for a view that does not exist. The switcher appears when a second view exists.

The main menu has these sections: Page (Follow System, Paper, Night, Light), Layout while the page views are on, then Focus Mode and Typewriter Scrolling while their module is on, Fullscreen and Check Spelling with the submenus Format and Chapter, then Preview and Export…, then Preferences, Keyboard Shortcuts and About Stesura.

<!-- CANON GAP (mockup 12): it has no Follow System, no Preview, no Check Spelling and no entries for the text and the chapters. Decision: 2026-12-26, assumed: Follow System is the way back from a chosen profile; Format and Chapter, which were sections, are submenus, so that the whole menu fits a window 768 px high. Focus Mode (Shift+Ctrl+F) and Typewriter Scrolling are switches with a check mark. -->

The third view is the Outline of the specification; its name in the interface is Structure (owner decision of 26 December 2026; mockups 01, 14 to 17 still write "Outline"). Until M8 the build had three views and Darlings was Ctrl+3.

<!-- CANON GAP (M7): the switcher uses stock symbolic icons of the platform (pencil, sheet, star), not the glyphs of the mockups. Decision: 2026-12-25, assumed; own icons need artwork. -->

- F9 toggles BOOK and Shift+F9 toggles MARGIN. F9 is the HIG's standard side-pane key; Shift+F9 is Stesura's convention for the second pane. Each pane remembers its state per view.
- F6 / Shift+F6 cycle regions: page → corner status → BOOK → MARGIN → header bar (KEY-02).
- Esc from any pane or popover returns the caret to where it was (NAT-04).
  <!-- CANON GAP (M12, BEN-18): "any pane" also covers the header, the corner status and the other views of the switcher. A popover, a field, an input method or a drag that uses Esc keeps it. Closing the main menu gives the keyboard back to the text too. The shortcuts window does not list Esc. Decision: 2026-12-26, assumed. -->
- Ctrl+W closes the window and Ctrl+Q ends the application, both through the close guard (FR-68). Under a dialog neither acts, as in every libadwaita application: Esc closes the dialog.
- Ctrl+? opens the standard shortcuts window (`AdwShortcutsDialog`), filtered by active features (OPT-05).
- Panes mirror the caret: BOOK highlights the caret's chapter, MARGIN shows the caret's chapter and marks the caret's section among its cards. They have no selection of their own; navigation commands move the caret and the panes follow, open or closed (UX-17).
- Ctrl+Page Up/Down: previous/next chapter. Ctrl+J / Shift+Ctrl+J: next/previous open placeholder. Ctrl+L: the Go to popover (below).
- **Go to popover** (`GtkPopover` under the header centre, `GtkSearchEntry` + `GtkListView`): matches chapter titles, scene titles and notes as you type; each row shows the chapter number (a chapter without a title is "Chapter 3", without the number before it), the match with the typed letters in bold, and its kind (scene, note) as a `.caption .dim-label` suffix. Enter jumps; Esc closes and returns the caret.
- **Find and Replace** (FIND-01, mockup 10; a `GtkSearchBar` under the header, over the panes and the page): two centred rows, 6 px apart. First: the field "Find" with the number of the hit ("2 of 7", "No results") at its end, Find Previous, Find Next, and the menu Search Options with Match Case and Whole Words. Second: the field "Replace with", Replace and Replace All, which go on a line of their own in a narrow window. The search button of the header (not there below `breakpoint.compact`, mockup 27), Ctrl+F and Ctrl+H (which goes to the second field when there are words to find) open it; it takes a short selection as the words to find.
  - Each letter goes to the first hit from where the author was; Enter and Ctrl+G go to the next one, Shift+Enter and Shift+Ctrl+G to the previous one, around the ends of the book. Esc closes the bar and gives back the caret, the selection and the scroll. An author who goes on in the text, with the bar open, finds the hit selected and stays there when the bar closes.
  - The hits are those of the whole manuscript. A hit in a title is shown and counted but not replaced. No hit crosses a chapter.
  - A replacement takes the look of the first character it stands in for. Replace All is one Undo step, and a toast says how many it replaced, with Undo.
  - For F6 the bar belongs to the region of the header, and it dims with it (6.2). It opens without a slide: letters typed at once must not get lost.

  <!-- CANON GAP (M13, mockup 10): the mockup has no place for Match Case and Whole Words. Decision: 2026-12-26, assumed: a menu after the arrows. -->

### 6.2 Corner status and dimmed periphery (UX-15, UX-16)

| Corner | Content | Behaviour |
|---|---|---|
| Bottom left of the window | Chapter and position ("Ch. 3 · 42 %") | Click or Enter opens the chapter menu |
| Bottom right of the window | Words today, total, save state ("1,240 today · 48,312 words · Saved") | Click or Enter opens goals and sprints (GOA) |

- Each label sits on the desk when the pane on its side is closed, and in that pane's footer (above a 1 px separator) when it is open, so it never overlaps the sheet. When the desk margin is narrower than the right label (for example 1440 px wide with only BOOK open), the label drops the book total and shows "1,240 today · Saved"; the total stays in the goals popover (decision of 24 December 2026). On the desk it uses `page.ink-muted`; in a pane, `.numeric .caption` with the chrome's colours.
- Below `breakpoint.compact` both move into the header subtitle.
- They form a polite live region: Orca hears save errors at once and counts only on request.
- **Dimming.** After 1.5 s of typing, the header bar, panes and corner status go to `chrome.dimmed-opacity` over `motion.dim`. Pointer motion, keyboard focus outside the page, F6, or any shortcut that opens chrome restores full opacity at once. Off with high contrast; instant with animations disabled; Brighter Interface raises the dimmed opacity to 0.75.
- Save errors never dim: they use the banner in 6.8.
- **Goals and Sprints (GOA-01, GOA-02; mockup 13).** With the feature on, the words of today lead the right label, and a click, Enter or Shift+Ctrl+O opens a `GtkPopover` over it. In a narrow window the popover hangs from the main menu button, whose menu has the same entry.
  - Goals: Today and Book, each with its count in `.heading .numeric` and, when it has a goal, a `GtkProgressBar` in the accent of the system. Then "Start a Sprint…" and a flat "Goals and Progress".
  - "Start a Sprint…" turns the popover to a second page: Words or Time (`AdwToggleGroup`), one number, and "Start" as the suggested action. Enter in the number starts, and the caret is back in the text, so a sprint takes four steps (BEN-16). The page offers what the last sprint was, while the book stays open.
  - While a sprint runs, it takes the place of the words of today in the corner ("312 / 500 sprint", "14 min left"), and the popover has it above the goals with "End Sprint". It ends by itself at its number of words or minutes. A toast says "Sprint finished: 512 words in 21 minutes" and never takes the focus.
  - "Goals and Progress" is an `AdwDialog` with a boxed list for the two goals (`AdwSpinRow`, zero means none) and a card with the last 30 days: one bar for each day in the accent of the system, a dashed line at the goal of a day, no legend, the figures in the tooltip of each bar, and the whole in words for assistive technologies.
  <!-- CANON GAP (M14, GOA-01): no source names a key for the goals. Decision: 2026-12-27, assumed: Shift+Ctrl+O. It was Shift+Ctrl+T until the owner gave that key to New Chapter. -->
  Mockups 30 to 34, approved by the owner on 2026-12-27, show the popover with "Goals and Progress", the page of the sprint, the running sprint, the dialog and the toast. 30 takes the place of 13.

### 6.3 Side panes

- Heading: `type.pane-heading`, 12 px start padding, 18 px top.
- **BOOK** (left, structure): `.navigation-sidebar` list of the book's pages in order: editorial pages (title only), parts ("PART I" as `type.pane-heading` with the part's title under it) and chapters. A chapter row shows its number, title, word count and, under them, its outline note; an empty note shows the prompt "What happens here…" in `.dim-label` italics. A chapter without a title is "Chapter 3" in the place of the title, with nothing in the number column. No screen says that a title is missing (owner decision, 2026-12-30). The pane lists chapters only, never their sections (decision of 24 December 2026, as in NEO's Chapters pane).
- **MARGIN** (right, marginalia of the current chapter): the heading "Margin · Chapter 3", the title, which is left out when the chapter has none, and the words; then the sections "Sections" (only with the Cards feature on; mockup 01 draws the older heading "Cards": the chapter's card and its section cards, the caret's section outlined in the system accent; OUT-08, NEO's cards beside the page), "Placeholders" (open ones first, with "Open" icon and label; a chapter without any shows one dim line with the shortcut, as in NEO), and "Darlings" (cut from this chapter, each with Restore). It has no link to the notes page: everything in the pane is read or edited there, as in NEO, and the view switcher opens the notes (owner decision of 26 December 2026; mockup 01 still draws the link). In the Outline it shows LOOSE CARDS instead.
- Add actions sit at the bottom of each list as a flat row ("New Chapter", "New Loose Card"), never in the header bar (UX-14). "New Chapter" is also on Shift+Ctrl+T. MARGIN has no "New Placeholder" row, although mockup 01 draws it: a placeholder goes where the caret is, from Shift+Ctrl+X or the context menu of the text (owner decision of 26 December 2026). Its bottom row is "New Section", which adds an empty section after the caret's, with or without the Cards feature. The author goes on in its sketch in the pane or, without cards, on the page. The row is not shown beside the Structure view, which has its own commands.
- **Names of the structure views and of the section cards** (approved by the owner on 25 and 26 December 2026; the word "scheda" is not used in the interface):

  | Where | English | Italian |
  |---|---|---|
  | View in the switcher, which holds the next two | Structure | Struttura |
  | The list (6.5.1) | Outline | Scaletta |
  | The cards (6.5) | Corkboard | Bacheca |
  | Heading in MARGIN | Sections | Sezioni |
  | Row at the bottom of MARGIN | New Section | Nuova sezione |
  | The note of a chapter or of a section, in every view (OUT-02, OUT-08) | Sketch | Traccia |
  | Prompt of an empty sketch | What happens in this section? | Che cosa succede in questa sezione? |

  The sketch of a section is also shown in grey on the page (6.4); that of a chapter is not.
- **Cards in MARGIN**: `.card` with 12 px padding on every side, 12 px apart (owner request, 2026-12-30; mockup 01 draws them closer); a card grows with its words, which never reach its edge; the name (`.heading`: number and title of the chapter, or "Chapter 3" without a title, "Section A" for a section) and the sketch under it, edited in place; a section without a sketch shows the first words of its text there, in quotes, on three lines at most, and an empty one the question of the table above. The caret's section and the card with the focus have a 2 px outline in the system accent. A click on the name, and Ctrl+Enter in the sketch, go to the text. A card that takes the focus brings the caret to its section. The group is hidden beside the Structure view.

<!-- CANON GAP (M8, mockup 01): the mockup gives sections a title; the format has none. Owner request, 2026-12-30, with NEO as the model: "Section B", with the letter it has in the Structure view. The cards stay with the Corkboard switch (owner decision, 2026-12-30). -->
- Labels of buttons and menu items use header capitalisation, as the HIG asks ("New Chapter", "Move Up"); decision of 24 December 2026. The build still says "New chapter", "Move up" and "Move down" and is aligned when those widgets are next touched.
- **Adding other pages (DOC-04).** The "New Chapter" row is an `AdwSplitButton` with the `.flat` style: the button adds a chapter after the caret's chapter, and its arrow opens a `GtkPopoverMenu` with the other ten kinds in three groups. Story pages, with no heading: Unnumbered Chapter, Part, Prologue, Epilogue. "Front of the Book": Copyright, Dedication, Epigraph, Contents. "Back of the Book": Acknowledgments, About the Author. Every item has an access key. Contents is left out of the menu while the book has one (one per book, and NAT-07 forbids items that do not apply).
- **Where a new page goes.** The app picks the place, so the author does not aim at a gap: Copyright, Dedication, Epigraph and Contents go to the front in that order; a prologue before the first chapter; an epilogue after the last chapter; Acknowledgments and About the Author at the end; an unnumbered chapter after the caret's chapter; a part before the caret's chapter, which becomes its first chapter. The new row is scrolled into view with the caret on its page. Adding is one history step, so Undo removes it; when the app placed the page away from the caret's chapter (front, back, prologue, epilogue) an `AdwToast` names it and offers Undo (6.8), and a plain new chapter shows no toast. The author can then move the page anywhere (next rule): the order is proposed, never enforced.
- **Row menu** (secondary click, long press, Menu key or Shift+F10): Rename, Page Kind…, Move Up, Move Down, Export Chapter… (story pages with text), Move to Darlings. "Page Kind…" opens the same grouped list of kinds as the add menu, with the current kind checked (DOC-04); NEO's eleven radio items in the row menu would exceed the HIG's menu size. A kind that would hide existing text is left out (Contents on a page with words). Decision of 24 December 2026.

<!-- CANON GAP (M13-D, DOC-04): the bible does not say where the list of kinds of "Page Kind…" opens, and the row is gone from sight once the command runs from another view. Decision: 2026-12-26, assumed: a menu with radio items at the heading of the page on the manuscript, like the rename popover. -->

<!-- CANON GAP (M13-D, DOC-05): no place for the choice to number the chapters from 1 in each Part. Decision: 2026-12-26, assumed: "Restart Chapter Numbers in Each Part", a check item under "Page Kind…" in the menu of the row of a Part and absent elsewhere (NAT-07). It is a setting of the book and one history step. -->

<!-- CANON GAP (M13-D, DOC-04): mockup 07 has the look of an empty Dedication only. Decision: 2026-12-26, assumed: a Dedication starts with the prompt "For…"; Dedication and Epigraph have no heading and their text is centred, as in the PDF; the Contents show the titles after the front of the book, those under a Part a step to the right, in `page.ink-muted` as they are not typed, without page numbers, which only the preview and the PDF know. In the page views the list stops at the end of the page. -->
- NEO offers the same eleven kinds from a "+" that appears on hover between two rows. Stesura does not copy it: the HIG says pointer hover must not be the only way to reveal an action, the target is small and hidden (Fitts), it cannot be reached by keyboard or touch (KEY-01), and its flat list puts the most frequent kind seventh (Hick, NAT-07). The reasoning and the step counts are in the mockup set of 24 December 2026.

<!-- CANON GAP (OQ-M6-QA-14, FR-82): the bible names no accelerator for "New chapter". Decision: owner, 2026-12-27, Shift+Ctrl+T, because Shift+Ctrl+N is a new footnote, as in NEO; it was Shift+Ctrl+N since 2026-12-23. -->

- Drag-and-drop reorders; every reorder also has a keyboard path (Shift+Ctrl+↑/↓; Alt shortcuts are reserved by the HIG) and menu entries "Move up/down" (UX-09). Shift+Ctrl+↑/↓ act only while the BOOK pane has focus; on the page they keep the text view's paragraph selection.

<!-- CANON GAP (M6D-21, FR-32, FR-82): Shift+Ctrl+Up/Down are bound to reorder, yet on the page they extend the selection by paragraph. Decision: 2026-12-23, scoped to the BOOK pane; the "Move up" and "Move down" menu entries work from anywhere. -->

<!-- CANON GAP (M12, NAT-04, BEN-14): the caret inside a section or chapter that moves goes with its text and keeps its place among the letters. Decision: 2026-12-26, assumed. -->

- Current chapter: selected row state of the BOOK list.

### 6.4 Manuscript page

Anatomy: desk → sheet → chapter head → paragraphs (with drop cap on the first) → scene breaks → marks.

| State | Visual |
|---|---|
| Default | Sheet on the desk, caret in `page.ink`. |
| Focus mode Paragraph / Sentence (EDT-08) | Text outside the active unit uses `page.ink-dim`, scene breaks included; the text is not coloured again but covered by half of `page.sheet`, so nothing is laid out again. A sentence belongs to its closing quotation mark. Transition 150 ms, none after an edit. Reminders keep their colour. High contrast: a 3 px bar in the margin beside the unit instead. |
| Typewriter scrolling | Active line held at 45 % of the viewport height, also at the end of the book, after an edit and after a key; the first lines of the book stand higher, where the page starts. A click and the wheel do not move the page to it; the next key does. |
| Fullscreen (UX-07) | F11 or the main menu, in and out. The header stays, with a button that leaves full screen; caret and scroll keep their place. |
| Read-only content (unsupported inline elements, §14.2) | Shown as an inline block with `page.ink-muted` label "Kept as in the file" and a dashed 1 px edge; focusable, announced as read-only. |
| Empty chapter | Chapter head (`type.chapter-head`), `page.pad-top`, one empty line, `pad-bottom` (the bottom half of the `page.pad-top` / `pad-bottom` row). The caret sits on the empty line. |
| Empty section with a sketch (OUT-08) | The sketch stands on the empty line: body font italic, `page.ink-muted`, `type.body.line-height`; the caret is in front of it. Hidden while an input method composes there. |
| Section being written from its sketch (OUT-08) | The sketch goes 0.5 em under the last paragraph of the section and moves down with it. "Dismiss" at the end of its first line, 0.8 em in `page.ink-muted`, or Shift+Ctrl+K, takes it off the page; it stays in the other views. |
| New chapter | Whichever command made it, its page comes to the middle of the window with the caret on its first line and the focus in the text. In the continuous view the sheet has `page.desk-top` of desk above it and below it. A page taller than the window shows its top. The window glides there with `motion.page`. Owner decisions of 26 December 2026. |
| Saving error | Never on the page; see 6.8. |

<!-- CANON GAP (M8, OUT-08): no mockup shows the sketch on the page. Decision: 2026-12-26, assumed: the two states above; a sketch written for a section that already has text does not appear on the page; dismissing is saved with the book and is one Undo step; it does not depend on the Cards feature. -->

Chapter title (TIT-02): a click or a tap on the chapter head opens the rename popover under it, the same as F2, and leaves the caret where it is. The head shows the pointer cursor and the tooltip "Rename chapter".
<!-- CANON GAP (TIT-02): no mockup shows how the page offers the chapter title. Decision: 2026-12-25, assumed: the head itself is the control. -->

Top spacing: the sheet starts with `page.pad-top`, and the 4 em above of `type.chapter-head` follows it. The two add up; the first chapter head is not pulled up into the padding.

Drop cap (EDT-04): the first letter of the first paragraph of prose of a page of the story (chapter, unnumbered chapter, prologue, epilogue; not a Part nor the pages at the front and the back, assumed 2026-12-27), with an opening quotation mark before it, three lines high. Single pages, facing pages, the preview and the PDF draw it; it stays one letter for the caret, the selection and Orca. When its paragraph is shorter than three lines, the next paragraphs of prose go on beside it, each on the next line and with its own indent; the text returns to the margin under the third line. A scene break, verse, a box, or a paragraph in the middle or at the right starts under the initial (owner's report, 2026-12-30).

Placeholders (4.2): the page draws a placeholder as a mark with its reminder text in `mark.placeholder.*`, cut at a word after 32 characters and deletable as a whole. A click, Enter on it, or Shift+Ctrl+X beside it opens the popover of 6.7.

Footnotes (NOT-03, mockup 35): the number of 4.2 stands in the text, and the footnotes of a chapter are listed under its last line, in every view, after a rule 30 % of the text wide in `page.ornament` at 60 %. The number has a column of its own, 1.6 em, at the start of the text. In the page views the list follows the last line and goes on over pages of its own when it is long; the preview and the PDF set each footnote at the foot of the page of its number. A click or a tap on the number, a click on its line in the list, or the key beside the number opens the popover of 6.7. The book shows its footnotes in every build; without the module Footnotes they cannot be opened.
<!-- CANON GAP (M14, NOT-03): the page views do not put a footnote at the foot of its own page. Decision: owner, 2026-12-27: the list stays at the end of the chapter while the author writes, as in the continuous page, so that a line never moves to another page because of its footnote; preview and PDF show the final place. -->

Spelling (LNG-03): "Check Spelling" is a check item of the main menu, on Ctrl+; and F7, off whenever a book opens. F7 is there because the semicolon needs Shift on the Italian layout; Insert Emoji keeps Ctrl+. At a misspelled word the context menu of the text (right click, Shift+F10, Menu) lists up to five suggestions, then "Add to Personal Words"; at a personal word, "Remove From Personal Words". Both changes of the personal words show a toast with Undo. The language is that of the book unless one is chosen in Preferences, General. <!-- CANON GAP: no mockup shows spelling; the owner has not approved one. -->

<!-- CANON GAP (M12, BEN-09, NAT-09): opened by a key at a misspelled word, the menu has the focus on the first suggestion, or on Add to Personal Dictionary without one; a toolkit menu starts from its first entry, and the correction then took five keys against a limit of three. Decision: 2026-12-26, assumed. The pointer opens the menu as before. -->

<!-- CANON GAP (M7, mockup 11): the mockup marks words of the text ("a lantern"); the format of ADR-15 has a placeholder at one point, with a reminder and no covered words. Decision: 2026-12-25, assumed: the mark shows the reminder. -->

<!-- CANON GAP (FR-82, T-3): the continuous view does not draw the drop cap, which mockups 04, 05 and 12 show there. `GtkTextView` has no text that flows around an initial. Decision: 2026-12-26, foreseen in the clarification of Milestone 13 (T-3): page views, preview and PDF only, and Preferences says so under the row. -->

Typing help (EDT-01, EDT-02): as the author types, `*word*` becomes italic and `**word**` bold, and quotation marks, apostrophes, dashes, ellipses and the capital after a full stop follow the language of the book. The marks a book already uses win over the language. Each correction is one Undo step, which gives back what was typed. Imported and pasted text keeps its characters.
<!-- CANON GAP (EDT-02): mockup 22 has no switch for smart typography. Decision: 2026-12-26, assumed: "Smart Typography" in the group Typing, on by default. A language without known rules keeps straight quotation marks. -->

Accessibility: the page is one text region exposed to Orca with paragraph, heading and list-like roles from the semantic model; placeholders are announced as "placeholder: ⟨note text⟩"; footnote markers as "footnote ⟨n⟩".

### 6.5 The Corkboard (cards; OUT, ROW)

One of the two faces of the Structure view, there while the Cards feature is on. With both faces the view has, over its top right corner, a switch Corkboard / Outline and, on the Corkboard, a menu with the zoom.

| Part | Token |
|---|---|
| Card surface | `#f4f1e8` on Paper/Light, `#2b2a28` on Night; ink `#1c1c1c` / `#d6d2c6` |
| Chapter card | `page.sheet`. The head has the number and, at its end, the words, over a rule of 1 px (`#e3b4ae`, `#6b4a45` on Night, the ink in high contrast); no words, no count |
| Chapter title | Under the rule, body font 1.05 em bold, on the lines it needs. A chapter without a title has nothing there, and an open card has a field with the word Title |
| Section letter | interface font 0.82 em semibold, the colour of the chapter mark, alone in the head, with no band behind it |
| Secondary text | `#6f6a5e` (4.8:1) / `#a39d8f` |
| Chapter mark | Drop-cap font of the book, `#7a6538` / `page.ornament` |
| Radius / padding | `radius.card` / 12 px |
| Card width | 220 px × card zoom (50–150 %) |
| Grid gap | 12 px; 30 px between chapters and beside the board |
| Open card | 2 cards wide, at least 1.6 times as high, text 1.15 times as large; shadow `0 24px 48px rgb(0 0 0 / .55)` and the 2 px outline of the focus |
| Dragged card | The card at 70 %, leaning by 2°, with a shadow |
| Place to drop | A solid line of the system accent in the middle of the space beside the cards, a third of the grid gap thick (4 px), so it touches none: upright between sections, lying between chapters. 4 px all round the card when the drop goes into the chapter |

Layout: chapter card first in its row, scene cards to its right, wrapping only inside the group; continuation rows are indented under the first scene and the chapter column stays empty (decision of 15 December, ROW-02). States: default, hover (the ink at 6 %; `var(--card-shade-color)` made a paper card too dark in the dark scheme), open (below), keyboard focus (Libadwaita focus ring), selected (2 px inset outline in the system accent plus checked icon), dragging (lifted shadow, origin slot shows a dashed outline). Each card is a group announced as "Chapter ⟨n⟩, ⟨k⟩ sections · ⟨w⟩ words" or "Section ⟨letter⟩ of Chapter ⟨n⟩, ⟨w⟩ words"; its title and its sketch are fields.

**Open and at rest** (owner request, 2026-12-26: as in NEO). At rest a card is one thing: a click anywhere on it opens it and any part of it can be dragged. The card that is written on is open: it lies over its neighbours, which do not move, and opens to the left where the board has no room on the right. It has two buttons, Go to Text and New Section: standard Libadwaita buttons in the ink of the card, of one width, 34 px high, with the access keys Alt+T and Alt+N. They are not stops of Tab, which goes to the next card. A click, the first letter typed on the card with the focus, and Enter or Alt+Enter for a new card open it; from there each card that takes the focus opens. A click beside the cards, a drag and leaving the view put it at rest. Entering the view opens none.

Keys: those of 6.5.1, except that Tab goes to the next card and Enter on a section opens the next section, until one is left blank (OUT-03). Ctrl+] makes a chapter a section and Ctrl+[ a section a chapter, in both faces. The arrow keys go from the edge of a field to the card on that side.

Drop: a section beside a section goes there, on a chapter card to the end of that chapter, between two chapters it becomes a chapter. A chapter on the middle half of another chapter card becomes a section of it, and elsewhere goes before or after it. The only section of a chapter takes the chapter along.

<!-- CANON GAP (M8, mockup 15): the mockup gives sections a title; the format has none. Owner decision, 2026-12-26: the head of a section card shows a letter in place of a name, as NEO does. The sketch is in the body; without one, the first words of the text in quotes stand there, on three lines at most. -->

**Section letters** (both faces). The sections of a chapter are A, B, C… by their place, counted again in every chapter and after every move; nothing is stored. The text before the first break is the chapter's own, not a section, so a chapter that goes under one without sections is its section A; the line or card of the chapter shows the first words of that text while it has no sketch. That text is section A only when it has a sketch of its own, or was made as a section and is still empty (as in NEO; owner report, 2026-12-26). After Z come AA, AB. <!-- CANON GAP: NEO starts again from A after Z, so two sections of a chapter share a letter. Decision: 2026-12-26, assumed: letters do not repeat. -->

<!-- CANON GAP (M8, mockup 15): the mockup draws the title beside the number, a band behind each head and "2 scenes · 3,410 words" in the foot of a chapter. Owner decision, 2026-12-26: the heads are those of NEO, and "Untitled chapter" is not written on a card. The number of sections is still spoken. -->

<!-- CANON GAP (M8, mockup 15): the mockup shows no open card, no dragged card and no place to drop. Owner request, 2026-12-26, with NEO as the model and a line that stands clear of the cards. Assumed: the dragged card is smaller than in NEO, because it lies over the line; between chapters the line lies, because they are rows (ROW-01). -->

<!-- CANON GAP (M8, mockup 15): Go to Text (OUT-02) is a button of the open card, as in NEO, and in the context menu of every card. Decision: 2026-12-26, assumed. The buttons do not have the outlined pill of NEO: the HIG keeps the pill for the primary action of a view and gives neighbours one width. Decision: 2026-12-26, assumed, pending the owner's review. -->

<!-- CANON GAP (M8, mockup 15): the zoom of the cards is that of the Structure view, held between 50 and 150 %. Manuscript (each page layout), Notes, Structure and Darlings each keep their own zoom, and Ctrl++, Ctrl+- and Ctrl+0 act on the view on screen (EDT-06). Decision: 2026-12-26, assumed. -->

**Selection** (OUT-06). Ctrl+click takes a card in or out, Shift+click takes those from the last chosen card to this one, and a rectangle drawn on the empty board takes the cards it touches; with Ctrl or Shift it adds them. A plain click, a click beside the cards, typing, Escape and every change of the structure end the selection. A drag of a selected card moves them all, in the order of the book, and each command below acts on them all: one Undo step. The rectangle has a 1 px border in the system accent, filled with it at 20 %; a finger on the empty board scrolls instead.

| Key | On a card |
|---|---|
| Ctrl+Space | Selects the card, or no longer |
| Shift+Ctrl+Space | Selects from the last chosen card to this one |
| Delete, Backspace | Deletes the selected cards; without a selection they are for the text |
| Shift+Ctrl+L | Moves to the loose cards, or from there after the last card of the book that had the focus |
| Shift+Ctrl+↑/↓ | Moves the selected cards, or a loose card, by one place |
| Ctrl+V | A list of two items or more becomes cards; any other text is pasted in the field |

The context menu of a card adds Move to Loose Cards (or Move to Manuscript), Paste as Cards and Delete Card. Deleting, pasting and leaving the manuscript show a toast with Undo.

**A pasted list** (OUT-09). Between chapters the first level makes chapters and the deeper ones their sections; on a section or a loose card every item makes one card. The items go after the card, or take its place while it is empty. Their text is the sketch, and no text of the manuscript is written. Paste as Cards makes a card of each line of any text. Ctrl+V does the same with a list in the Outline.

**Several cards dragged** (OUT-06, mockup 42). The picture under the pointer is the card that was taken, without the outline of the selection. A second one shows under it, 7 px to the right and below and 10 % darker, and a pill at the top end corner says how many cards move: white bold figures at the small size of the window font on the system accent, 24 px high.

<!-- CANON GAP (M14, OUT-06, OUT-09): the owner approved mockups 40 to 45 on 2026-12-27 for the selection, its rectangle and the entries of the menus. They do not show the keys. Decision: 2026-12-27, assumed: the keys of a GTK grid for the selection, Shift+Ctrl+L because it was free. A chapter among the selected cards goes only between chapters, and the sections with it become chapters. -->

### 6.5.1 Outline list (OUT-04, mockup 16)

One sheet of the page layer without its small line and title; the lines are written in place.

The list asks for one thing, what happens there (owner decision, 2026-12-30). A chapter without a title has its sketch on the line of its number, and no words stand for the missing title. A chapter that has a title shows it above the sketch, to be read: Rename, in the menu of the line and with F2, gives it, changes it or takes it away. A page without a number, such as a Prologue, shows its name there. The scenes of a screenplay keep the field of their heading.

| Part | Token |
|---|---|
| Chapter number | `page.ornament`, body font 1.6 em, right-aligned in 30 px, drawn up 0.55 em to stand on the first line |
| Section letter | `page.ornament`, body font 0.88 em, right-aligned in a 24 px column that starts under the titles, on the line of the sketch; mockup 16 draws a bullet (owner decision, 2026-12-26) |
| Title | `page.ink`, body font 1.05 em; only where there is one, never a field |
| Sketch | `page.ink`, body font 0.88 em italic; the words in place of an empty one in `page.ink-muted` |
| Word counts | caption, numeric, `page.ink-muted`; "words" only for a chapter |
| Line with the focus | accent at 15 %, `radius.small` |
| Space | 12 px above a chapter, 4 px and 10 px inside a line |

The number and the letter are buttons that go to the text. The keys act on the line with the focus: Enter, Alt+Enter, Tab, Shift+Tab, Shift+Ctrl+↑/↓, Ctrl+Enter; ↑ and ↓ go from field to field; Ctrl+Tab leaves the list. The context menu of a line has the same commands, and the shortcuts window lists the keys under Structure. The caret of the manuscript follows the line, so the panes do too. Undo stays in the view for a change the view shows.

<!-- CANON GAP (M8, mockup 16): the mockup gives sections a title; the format has none (docs/FILE-FORMAT.md). Decision: 2026-12-26, assumed: a section line is its sketch or, without one, the first words of its text in quotes. -->

<!-- CANON GAP (M8, OUT-03): the HIG keeps Alt for the system and mnemonics, and OUT-03 names Alt+Enter. Decision: 2026-12-26, assumed: the approved requirement wins; the key acts only in the structure view and the menu has the command. -->

### 6.5.2 Loose cards (OUT-07, mockup 15)

While the Structure view is on screen and the Corkboard is on, the MARGIN pane shows the loose cards in place of what it says of the page, beside both faces: the heading Loose Cards, the cards one under the other 10 px apart, and the row "New Loose Card" at the bottom.

| Part | Token |
|---|---|
| Card | Surface, ink, radius, padding, hover, focus, selected and dragged as on the board; the same size at every zoom |
| Sketch | Body font 1.05 em; the first words of the text in quotes, or "What happens here…", in its place while it is empty |
| Caption | Body font 0.82 em italic, secondary text: "Idea", "Section · ⟨w⟩ words · out of the manuscript", or the title of a chapter in place of "Section" |
| Place to drop | The line of the board, lying between two cards |

A loose card opens, rests and is dragged as one of the board. Enter opens a new one after it, until one is left blank; ↑ and ↓ go to the next card. Loose cards are in no count and in no output. A page that does not tell the story, such as a Dedication, cannot leave the book.

<!-- CANON GAP (M14, mockup 15): the mockup says "Scene"; the word of the application is Section. The order of the cards is that of the author. Decision: 2026-12-27, assumed. -->

<!-- CANON GAP (M14, MOD-05): with the Corkboard off the loose cards are not shown anywhere and stay in the files of the book; turned on again, it shows them. Decision: 2026-12-27, assumed. -->

### 6.6 Bookshelf (LIB-02)

Covers are 2:3, 140 px wide (zoomable), with `radius.small` corners so they read as books rather than cards. Labelled shelves use `.title-4` headings. A book without a cover shows a generated one: abstract art as in NEO, in seven graphic styles and seven type layouts (below), with title and author as real text (COV-01; owner decision of 26 December 2026). Goal progress is a `GtkProgressBar` as wide as the cover, under "48,312 / 80,000 words"; only a book with a goal has it, and only with Goals and Sprints on. New book and New screenplay are the first two tiles of the first shelf. A deleted book leaves the shelf at once with an Undo toast; when the toast ends, its folder goes to the system trash. No alert asks first.

Generated covers (COV-01; mockup 29, approved by the owner on 26 December 2026). They follow `covers.js` of NEO at the pinned commit, which has seven of each kind where its documentation says six. The picture and the type layout come from a seed: the same seed gives the same cover, and a new title sets only the text again.

| Part | Choices |
|---|---|
| Graphic style | Orbs, Horizon, Ring, Bands, Shards, Waves, Solitary form |
| Type layout | Tall from the top (Anton), Rule and title (Oswald), Tall centred (Bebas Neue), Serif centred (Playfair Display), Serif at the foot (Abril Fatface), Framed capitals (Cinzel), Title on a band (Josefin Sans) |
| Author line | Josefin Sans in capitals; a plate behind it where the picture is busy |
| Colours | One base hue from the seed, a neighbour or its opposite, one accent; about seven covers in ten are dark, as in NEO. These colours belong to the picture and are not page or chrome tokens |
| Ink | White on a dark picture, near-black on a light one; a veil where the picture is busy |

Two differences from NEO: the picture is 2:3, and the framed layout keeps its title clear of the frame. A screenplay has a typed cover on card stock with two brass brads (SCR-01). The cover fonts are in the bundle with their licences (`data/fonts/README.md`).

<!-- CANON GAP (LIB-03, mockups 18 and 19): the mockups do not show how to command a shelf. Decision: 2026-12-26, assumed: the heading of a shelf is a flat menu button with a small arrow (Rename, Move Up, Move Down, Remove Shelf). A book has the same commands in its context menu and on keys as by drag. -->
<!-- CANON GAP (LIB-06, 6.6): the covers are zoomable, with no sizes given. Decision: 2026-12-26, assumed: 75, 100, 125, 150, 175 and 200 % of 140 px, on the zoom keys of the page and in the main menu; titles and word counts keep their size. -->
When the system trash does not take a deleted book, the book is back on the shelf and a toast says why (LIB-04; owner decision, 2026-12-27).

<!-- CANON GAP (LIB-06): no mockup shows a missing library folder or a library in the hidden folder of the sandbox. Decision: 2026-12-26, assumed: an `AdwStatusPage` with Try Again and Choose Folder…; an `AdwBanner` with Choose Folder…. -->

<!-- CANON GAP (PKG-07): no mockup shows the notice that Stesura is becoming Tajpilo. Decision: 2027-01-02, assumed from the words the owner approved: an `AdwBanner` over the shelves with Got It, shown at each start until the author closes it, then never again on that computer. It goes away with the new name. -->

<!-- CANON GAP (IMP-04, 6.6, 6.8): no mockup shows the import from NEO, and 6.8 puts the progress of an import in the corner status, which the bookshelf does not have. Decision: 2026-12-27, assumed. "Import From NEO…" is in the New menu, in a section of its own. The folder chooser is followed by an `AdwAlertDialog` with the number of books, then by an `AdwDialog` with the title of the book of now, a progress bar and Stop, which ends after that book. The report is an `AdwDialog` with one `AdwExpanderRow` for each book: counts at the end of the rows, remarks as subtitles, a warning icon and an open row where something needs a look. Its header has Copy Report. -->

### 6.7 Notes, placeholders and Darlings

- Placeholder on the page: see 4.2. Clicking or Enter on it opens an inline popover anchored to the mark (not a dialog); Esc returns to the caret (BEN-05).
- Footnote (NOT-03): the same popover with "Move to Darlings" in the place of Resolve. Shift+Ctrl+N, or New Footnote in the context menu of the text, puts a number at the caret and opens it; beside a number it opens that footnote. The words take bold, italic, underline and strikethrough by the usual keys, and Undo inside the popover is that of the words. A new footnote left empty is not kept; one that loses its words, or whose number is deleted alone, goes to the Darlings with a toast and Undo.
- MARGIN pane: see 6.3. The Notes view is different: free-form notes pages for the book and for each chapter (NOT-01), set in the page layer. While the module Chapter Notes Pages is off, only a chapter that has notes keeps its page; elsewhere the view shows the notes of the book, without the button that goes to the chapter.
- Darlings view: a single page in the page layer, entries separated by a thin rule and their origin in `page.ink-muted`; "Restore" is a flat button per entry, in the light accent, because the paper does not follow the dark scheme of the chrome. When the place of a passage cannot be told any more, an alert offers the cursor or the end of its chapter.
- A chapter with open placeholders has a flag in its BOOK row, with the count in its tooltip and in the name of the row.
- The short note of a chapter (BOOK row) is edited in the same popover as a placeholder, without Resolve.

- **Snapshots (STO-07 to STO-09, NOT-06).** The list is a MARGIN section, "Snapshots", after "Darlings from this chapter". It shows only beside the Darlings view. A row has the day and time, then who took it ("Taken by you", "Start of the day", "Before a restore") and the words of the book. Under the list, "Take Snapshot" is an add row. "Snapshots…" in the main menu (mockup 12) opens the view, the pane and the list; Ctrl+S takes one from anywhere.
- **Reading a snapshot.** Its page takes the place of the Darlings on the same sheet: "Snapshot · 26 December, 18:04" over the title of the chapter, one chapter at a time, read-only. A line under the title counts the words the book has lost, drawn with `mark.removed` (4.2); a word that only moved to another chapter is not marked when its whole paragraph did. The row over the sheet has Back, the list of the chapters, Restore This Chapter, Restore Whole Book, Copy to Darlings (for a selection) and Delete; it wraps in a narrow window. Esc goes back to the list.
- A restore shows the text in the Manuscript view with a toast and Undo. A deleted snapshot goes to the trash of the system; where there is none, an alert asks before it is deleted for good.

<!-- CANON GAP (M13, STO-07 to STO-09, NOT-06): mockup 12 has the menu entry only; no mockup shows the list, the reading page or the lost words. Decision: 2026-12-26, assumed: the three points above. -->

<!-- CANON GAP (M7, mockup 14): headings and lists on a notes page are not in the format; notes are plain prose. Decision: 2026-12-25, assumed. -->

<!-- CANON GAP (M7, NOT-01): no mockup shows how to reach the notes of the book. Decision: 2026-12-25, assumed: a flat button under the title goes from chapter notes to book notes and back. -->

<!-- CANON GAP (M14, mockup 14, OPT-03): no mockup shows the Notes view while Chapter Notes Pages is off. Decision: 2026-12-27, assumed: the sentence on the Notes view above. The short sketch of a chapter row is not part of the module. -->

<!-- CANON GAP (M7, mockup 11): resolved placeholders stay in the mockup's list; the format keeps none, so Resolve removes the mark and offers Undo. Decision: 2026-12-25, assumed. -->

### 6.8 Feedback

| Case | Pattern |
|---|---|
| Reversible result (moved, deleted, restored) | `AdwToast` with Undo, 5 s; never a confirmation (NAT-03). |
| Irreversible action | `AdwAlertDialog`, destructive response styled `.destructive-action`, default response is Cancel. |
| Save or I/O error | `AdwBanner` at the top of the content area, persistent until resolved, with a "Show details" action; never a success toast (UX-08). |
| Long operation (export, import) | Progress in the bottom-right corner status with Cancel; the page stays editable. |
| Refused action (merge into a titled chapter, edit of kept content, poetry on an empty paragraph) | Short `AdwToast` without Undo (nothing changed, so nothing to undo), with wording that names the reason, announced politely; focus stays in the text. |
| Save error with several choices | The first action is the `AdwBanner` button; the others sit in a `GtkMenuButton` beside it, "Show details" always among them. |
| Release notes, donation | Only in `AdwAboutDialog` (UX-10); the donation is the link "Donate on Ko-fi" in its Details, after Website. No "What's new" pop-up. |

<!-- CANON GAP (FR-29, FR-30, Milestone 11): the bible has no preview and does not say where the progress sits beside the save state. Decision: 2026-12-26, assumed. The preview is an `AdwDialog` titled "Preview": one page on the desk with the sheet shadow, a page number field between Previous page and Next page at the bottom, Export… at the start of the header. The progress is an `.osd.toolbar` box right above the corner status, with a spinner, "Exporting…" and Cancel. An export failure is an `AdwBanner` with "Show Details", gone once the details are read or another export starts. A finished export is a toast with Open. -->
<!-- CANON GAP (EXP-01, EXP-02, EXP-08, Milestone 15-C): mockups 55 and 56 show the choice of the format and not what is around it. Decision: 2026-12-28, assumed: the focus starts on Export…, so Enter alone goes on with the last format; the file chooser has the title of the dialog, proposes "Book – Chapter 3 – Title" for a chapter and opens in the folder of the last export; both are kept on this computer (`export.toml`). The file of one chapter has no title page and the chapter keeps the number it has in the book. Export Chapter… is absent on a page without text, on a page that is not of the story, and while an export runs. The banner says "The book was not exported" or "The chapter was not exported". -->
<!-- CANON GAP (FR-29, Milestone 11): the bible had no colour for a message on the desk, such as the wait for the preview; the chrome's colour is dark on dark in the light scheme. Decision: 2026-12-26, assumed. `page.desk-ink` (4.1) takes the value of a token that the profile already has. -->
<!-- Closed on 2026-12-26 (Milestone 13): the PDF and the preview use the body font and the drop cap of 4.3. -->
<!-- CANON GAP (OQ-M6-14, FR-35, FR-82): 6.8 has no pattern for a refused action. Decision: 2026-12-23, short AdwToast without Undo, announced politely, wording per refusal. -->
<!-- CANON GAP (OQ-M6-QA-14, FR-63, FR-82): 6.8 gives AdwBanner one "Show details" action, and the failure classes need up to three (Keep my text, Load the file and reapply my edits, Show details). Decision: 2026-12-23, first action as the banner button, the others in a menu button beside it. -->

### 6.9 Preferences and onboarding

`AdwPreferencesDialog` with pages General, Page, Features, Shortcuts. Features lists the 15 optional features (OPT-01) as `AdwSwitchRow`s in NEO's groups, each with a one-line subtitle. Onboarding (LIB-01) is an `AdwNavigationView` of at most four pages; the font and drop-cap page shows a live page preview using the page tokens.

Poetry and Chapter Notes Pages were in every book before they had a switch: they start on in a library that was in use before, and off in a new one (OPT-01). While Poetry is off, the Format menu has no Poetry entry; verse already written stays verse.

<!-- CANON GAP (M14, mockup 21): the mockup has the rows in groups (Planning, Writing, …) and All Features above them. The page has one group until every feature exists, as decided for the first module (OQ-09). -->

The General page has Books (Library Folder, Begin New Books in the Outline), Spelling (Language), Backups and Interface (Interface Size, an `AdwComboRow`: 90, 100, 110, 125 and 150 % of the text size of the system).

The Page page has these groups, in this order. Every choice takes effect at once, with the caret kept in sight; one that cannot be saved goes back, with a toast.

- Page: Profile, Body Font, Drop Cap, Text Size and Page Width, as `AdwComboRow`s; while the module Focus Mode is on, also Focus Mode (Off, Paragraph, Sentence), and Typewriter Scrolling as an `AdwSwitchRow`.
- Page Size: "For single and facing pages, the preview and the PDF", with one `AdwActionRow` for each size, a radio button before its title and the size in the other unit as subtitle. Radio buttons, because the HIG keeps drop-downs for three choices or more.
- Brighter Interface: Writing and Library; Structure, Notes and Darlings.
- Typing: Markdown Emphasis, Smart Typography, Show Non-Breaking Marks.
- Preview and Export: Chapter Titles Only, which leaves the number out where a chapter has a title.

Body font, drop cap, page size and headings belong to the library (`page.toml`), because the PDF uses them. The others belong to the computer (`page-look.toml`), like the panes, the page layout and the zoom of each layout and view (`window.toml`), which the next book opens with.

The Shortcuts page lists the keys of what is on screen, from the table of the shortcuts window. It changes nothing.

<!-- CANON GAP (OPT-02): no mockup shows the General page or a size of the interface. Decision: 2026-12-26, assumed: five sizes, kept on the computer; the page grows with the interface, as it does with the text size of the system. -->
<!-- CANON GAP (EDT-06, PAG-04): mockup 22 has no page size. Decision: 2026-12-26: the owner asked for the choice between the two sizes in Preferences; its place and look are assumed. -->
<!-- CANON GAP (mockup 22): it writes "Libre Bodoni" for the drop cap and has no Page Width, Brighter Interface, Preview and Export or Smart Typography. Decision: 2026-12-26, assumed: the drop cap has the names of EDT-04 (Literary, Fantasy, Sci-Fi, Off), the others are rows and groups of the same kind. -->
<!-- CANON GAP (EDT-08): no mockup shows where the author chooses between paragraph and sentence. Decision: 2026-12-27, assumed: a row Focus Mode above Typewriter Scrolling. The menu turns Focus Mode on with the last choice. -->
<!-- CANON GAP (mockups 21, 22): they show the page Shortcuts in the switcher and not what it holds. Decision: 2026-12-26, assumed: the list of the keys that work now, to read. -->

<!-- CANON GAP (LIB-01, mockup 20): the mockup shows one of the four pages. Decision: 2026-12-26, assumed: name, first view, look of the page and folder, in this order, each with Continue and the dots; the fonts are the six of Preferences cut to three, and the last page has Choose Later in the sandbox only. -->
<!-- CANON GAP (LIB-01, LIB-06, mockup 21): the rows of the first start in Preferences. Decision: 2026-12-26, assumed: General has the group Books with Library Folder and Begin New Books in the Outline. -->

The General page has the group Backups after Spelling (STO-06). Its description says that a copy on the same disk is lost with that disk (owner decision of 26 December 2026). "Backup Folder" has the folder as subtitle, a button "Choose…" and, once another folder is chosen, a flat icon button "Use the Library Folder". "Last Backup" has the day as subtitle. The author hears of a backup only when it fails or is incomplete, with a toast, once a day.

<!-- CANON GAP (M13, STO-06): mockup 22 has no backups. Decision: 2026-12-26, assumed: the group above. -->

### 6.10 Screens approved on 28 December 2026 (mockups 36 to 39 and 46 to 84)

These rules come from the mockups and from the talks with the lanes that build them. Tokens are those of sections 4 and 5. A feature that is not built yet stays absent.

- **LitRPG (EDT-10; 36, 37).** "LitRPG Box" is a check item of Format, after Poetry.
- **Vim keys (EDT-09; 38, 39, 46, 47).** The mode is an outlined label before "Ch. 3 · 42 %"; in a narrow window it leads the subtitle of the header. It is the one part of the corner status that never dims, because a mode must always show its state (NAT-02). Normal has a block caret. The other keys are in two more groups, "Vim Keys: Scrolling and Finding" and "Vim Keys: Editing". The switch in Features is kept for the computer and not for the library.
<!-- CANON GAP (mockup 46): the search of `AdwShortcutsDialog` shows the rows found in one list, without the headings of their groups. Decision: 2026-12-28, assumed: the standard dialog stays; without a search the groups have their headings. -->
<!-- CANON GAP (mockup 47): `AdwWindowTitle` dims its whole subtitle. Decision: 2026-12-28, assumed: the mode is told apart by its weight, not by a brighter colour. -->
- **Import of a manuscript (IMP-01, IMP-02; 48 to 54).** Nothing is written before Import. The preview says how the chapters were found, lists every page found and, under "Needs a Look", only what is there. A file that cannot be read gives an `AdwAlertDialog`. "Import Chapters…" belongs to More Exports and is one Undo step.
- **Export (EXP-01 to EXP-06; 55, 56, 73 to 75).** One dialog, with radio rows; it opens on the last format used. The PDF row is absent where Typst is missing. More Exports adds the group More Formats. "Agents and Printers" has a row for Manuscript Format and one for Paperback for KDP, each a page of the same dialog. "Export…" inside the preview goes straight to the PDF.
<!-- CANON GAP (mockup 75): an empty ISBN reads "Not set" in the drawing. `AdwEntryRow` has no placeholder and shows only its title, as the empty Phone of mockup 74 does. Decision: 2026-12-28, assumed: the standard row stays. A number that cannot be an ISBN gives the row the class `error` and the title "ISBN: check the digits"; Export… then goes to it. -->
- **Email Draft to Myself (EXP-07; 76).** Ctrl+E and the main menu, after Export…. The author sends the message from their own mail application. An address with a slip gives the row the class `error` and disables Open Message; an empty one is left to the mail application.
- **Alignment (EDT-05; 57, 58).** Two rows of four toggles in Format: "Align Paragraph" and "Align All Prose". The second ends with a toast that has Undo.
<!-- CANON GAP (mockups 57, 58): the mockup draws bare icons under a heading. Decision: 2026-12-28, assumed: the four are joined toggles, as Libadwaita draws a choice of one, under an indented heading; a centered paragraph gets no more space around it. The large initial of a chapter shows on pages and in print, not in the continuous view. -->
- **Other fonts (EDT-04; 59).** "Other Font…" ends the list of Body Font; a chosen font has its own row, "Installed on this computer". A font of the library that this computer lacks says "Not installed on this computer", and the text has the default font meanwhile.
- **Read Aloud and Look Up (LNG-07; 60, 61, 84).** Both are in the context menu of the text. Reading marks the sentence of now and ends with Stop or Esc. Look Up opens Wiktionary in the browser, in the language of the book where that edition exists (owner decision, 2026-12-28).
<!-- CANON GAP (mockups 60, 61): the context menu keeps the entries of GTK (Delete, Undo, Select All, Insert Emoji) and those of the page over the two new ones. The bar with Stop is as solid as a popover, `radius.card`, 24 px over the bottom edge. The sentence of now has `page.selection`. The view follows the voice only while the author looks at the sentence being read. Decision: 2026-12-28, assumed. -->
- **Pen names (LIB-05; 64, 65).** With the module on, the title of the library is a menu button with the name of now under it. "Remove" asks for the pen name that takes the books and the shelves.
- **Bound shelves (BND; 66 to 68).** The volume stands before its books, with the edges of the others behind its cover. Unbind is the last row of its dialog; the books are never changed.
- **Covers (COV-02 to COV-04; 69 to 72, 82).** The menu of a book has the submenu Cover. "Paint From the Text…" shows, before the first picture, the key, what is sent and who pays. Both covers are kept and the menu changes between them. New Cover is in the menu while the generated cover is shown; with the module off and no other cover, it is directly in the menu of the book. "Paint From the Text…" is insensitive below 1,000 words and while a cover is being painted. It then stands in a section of its own, whose heading says why: "Needs a story of 1,000 words" or "A cover is being painted". The key has a row in Preferences only while one is kept.
<!-- CANON GAP (mockups 69 to 72, 82): the mockups do not show a picture of the author among the covers, nor painting when a key is kept. Decision: 2026-12-28, assumed: "Your Picture" stands between Generated Cover and Painted Cover; the dialog opens for each painting without the row of the key, because each one sends text and costs. -->
<!-- CANON GAP (mockups 69, 82): the mockups show the menu only while a cover can be painted. Decision: owner, 2026-12-30: the menu says why it cannot. The heading of a section says it, because an entry of a GTK menu has no tooltip and no second line. -->
<!-- CANON GAP (COV-02, SCR-01): no mockup has the menu of a screenplay. Decision: 2026-12-28, assumed: its typed cover is the only one, so its menu has no Cover and a picture dropped on it is no cover. A bound shelf keeps the generated cover, with New Cover alone in its menu. -->
<!-- CANON GAP (COV-04): no mockup has a computer without a keyring. Decision: 2026-12-28, assumed: the key stays in memory until Stesura closes, and a toast says so. -->
- **Languages (LNG-01; 62, 63).** Interface has the row Language: Follow System, English and Italian, then the others, each with "Translated with a machine". The others appear with their catalogs. "A new language appears when you start Stesura again" shows from when the list is first opened. The groups Reading Aloud and Look Up show while their module is on.
<!-- CANON GAP (mockup 63): the search field of `AdwComboRow` says "Search" and its text cannot be changed. Decision: 2026-12-28, assumed: the standard row stays. -->
<!-- CANON GAP (mockup 62): General also has Books and Backups, which the mockup omits. Decision: 2026-12-28, assumed: they stay, last. -->
- **Screenplay (SCR; 77 to 81, 83).** BOOK has the element of the caret and the scenes with their length in eighths. Ctrl+1…7 chooses the element (SCR-02), so in a screenplay Ctrl+1…4 does not change the view; the view switcher does.

<!-- CANON GAP (SCR-02, KEY-01): in a screenplay the views have no key of their own, only F6 and the switcher. Decision: 2026-12-28, assumed; built so in milestone 14S. -->
<!-- CANON GAP (6.10, mockup 77): the mockup draws the type of a screenplay larger than 10 characters and 6 lines to the inch of its page. Decision: 2026-12-28, assumed: the true measures, so that the page and the PDF break at the same lines (SCR-01). -->
<!-- CANON GAP (6.10, mockup 79): a scene card without a note shows the first words of the scene in quotes, as the cards of sections do, where the mockup has the prompt. A card is at least 178 px high and its heading is 0.78 em, so that a whole scene heading fits. Decision: 2026-12-28, assumed. -->
<!-- CANON GAP (6.10, mockup 83): the typed cover has fixed colours, sampled from the mockup, like the pictures of the other covers: card #d9c9a3, brass #b98a2f with the edge #93712f, ink #2a241a. Decision: 2026-12-28, assumed. -->
<!-- CANON GAP (6.6, mockup 65): the mockup draws the menu of a book without its keys for Move Left and Move Right. Decision: 2026-12-28, assumed: the keys that exist stay. -->
<!-- CANON GAP (LIB-05, mockups 66 to 68): these mockups have the plain title with the folder under it, where the rule above gives a menu button while the module is on. Decision: 2026-12-28, assumed: the button is always there with the module on, because a second name is made from it; the folder stands under the title while the name of now is empty. -->
<!-- CANON GAP (LIB-05): no mockup shows the dialogs of the pen names. Decision: 2026-12-28, assumed: "New Pen Name…" and "Rename…" are an `AdwAlertDialog` with one field, "Remove…" one with a radio list of the other names; the last name cannot be removed. -->
<!-- CANON GAP (BND-01, mockup 67): no mockup shows the menu of the volume. Decision: 2026-12-28, assumed: Open, New Cover, Export… and Unbind, in its context menu. Unbind needs no question and has an Undo toast. -->
<!-- CANON GAP (BND-02, mockup 68): the rows have the height of `AdwActionRow`, so at 1440 x 900 the last group and Unbind are reached by scrolling. Decision: 2026-12-28, assumed: the standard rows stay. The books can also be moved with Shift+Ctrl+Up and Down, which moves them on the shelf. -->
<!-- CANON GAP (EXP-01, mockup 65): an export from the shelf has no window that shows its progress. Decision: 2026-12-28, assumed: a toast with Cancel while it runs, and one with the result. -->

## 7. Motion

| Token | Value | Use |
|---|---|---|
| `motion.fast` | 150 ms, ease-out | Focus-mode dimming, hover overlays |
| `motion.base` | 250 ms, ease-out-cubic | View changes (NEO's fade), pane reveal (Libadwaita default) |
| `motion.page` | 500 ms, ease-in-out | The window going to the page of a new chapter; from more than three windows off it starts three windows off |
| `motion.dim` | 400 ms, ease-in-out, after 1.5 s of typing | Periphery dimming (UX-15); restoring is instant |

Nothing animates while the author types, except the caret and the one-time periphery dimming. A key, a move of the caret or the wheel ends `motion.page` at once. When the computer is busy and a frame comes late, `motion.page` lasts longer and does not jump. With animations disabled every transition is instant. No motion carries meaning on its own.

<!-- CANON GAP: no token for a scroll the application starts. The owner asked on 26 December 2026 for a smoother way to the page of a new chapter; the values of `motion.page` are assumed. -->

## 8. Accessibility checklist

- Text on the page ≥ 4.5:1 in every profile; dimmed text ≥ 3:1; high contrast as in 4.5.
- Every interactive element is reachable by keyboard, has an accessible name and role, and shows the Libadwaita focus ring.
- Pointer targets ≥ 24 × 24 px; frequent targets (header buttons, pane rows) ≥ 34 px high.
- Every drag has a keyboard and menu alternative.
- Group membership, selection, unresolved state and active view are readable without colour.
- Tested with Orca, keyboard only, 200 % text scale and high contrast (E2E-17).

## 9. Implementation notes

- Chrome CSS is limited to layout (`margin`, `padding`, `min-width`) and the Libadwaita variables; a CI check rejects colour literals in chrome CSS.
- Page tokens live in one stylesheet, scoped as below, and the Rust paginated widget reads the same values from a shared `PageTheme` struct so on-screen pages and Typst exports agree (PAG-04).

```css
/* page layer only */
.page-surface { --page-desk: #2a2928; --page-sheet: #fbfaf7; --page-ink: #1c1c1c;
  --page-ink-muted: #6a665e; --page-ink-dim: #8c8b8a; --page-ornament: #7c5d26; }
.page-surface.night { --page-desk: #191919; --page-sheet: #232221; --page-ink: #d6d2c6;
  --page-ink-muted: #918b7d; --page-ink-dim: #7c7a74; --page-ornament: #c9a86a; }
.page-surface.light { --page-desk: #efede8; }
.page-surface.brighter { --page-ink-muted: #5f5a4f; }
.page-surface.night.brighter { --page-ink-muted: #a39d8f; }
```

### 9.1 Mockups (decision of 24 December 2026)

`design/mockups/` holds the approved renders of every screen drawn so far, with an index of what each shows and which milestone delivers it. They apply this file; they do not replace it.

- **What they decide.** Composition: the regions and their order, the controls and their kind, labels and capitalisation, menu items with their grouping and order, pane sections, and the states shown. Token values come from sections 4 and 5 of this file, and behaviour from the specification. They are HTML renders, so pixels, font rasterisation and the sample text are not criteria.
- **The check.** Before interface work is called done, each delivered screen is captured from a real run of the build, at the mockup's window size and in its state, and compared with its mockup. The result is recorded per mockup in `DEVELOPMENT.md`: matches, deviation fixed, `CANON GAP` with its decision, or not delivered yet. A comparison that was not made is recorded as not made.
- **Later elements.** What a mockup shows and a later milestone delivers is absent from the build until then, never disabled or faked.
- **Changes.** A mockup changes only with the owner's approval, together with this file when a rule changes.

The full rule is `docs/specs/lp-20261217-stesura-1-0-spec.md` §5.4, and the schedule of the differences still open is the gap map in `docs/plans/lp-20261217-stesura-1-0-plan.md` §6.

## 10. Open points

1. Closed on 2026-12-26: the fonts are bundled with their licences and sources (`data/fonts/README.md`).
2. Card surface colours in Night are a new value (NEO has no dark cards); confirm on screen.
3. Periphery dimming needs a usability check against NAT-02: dimmed chrome must never read as disabled.
4. The symbolic app icon is a first version; check it and the full-colour icon in App Icon Preview (contexts, uniqueness, nightly variant) before the first release.
5. Closed on 2026-12-26 (6.4): the page views, the preview and the PDF draw the drop cap.
