# Stesura UI design bible

Status: proposal, 15 December 2026. Derived from `docs/SPECIFICATION.md` v0.5 and `docs/canon/product-vision.md`. Where this file and the specification disagree, the specification wins until this file is updated.

## 1. Principles

The design system serves the north star: the author stays in the sentence, and every tool they switched on is at hand without extra navigation (§1.0, NAT-01…10). Four rules follow from it.

1. **Two layers, two owners.** The *chrome* (header bar, bottom bar, panels, dialogs, preferences, library) belongs to GNOME: it is built only from Libadwaita widgets, style classes and named colours, and it follows the system theme, accent colour, high contrast and text scaling. The *page* (the manuscript surface and everything printed on it) belongs to the book: it has its own typography and colour profiles, as NEO does. No token crosses the boundary in either direction.
2. **The page is quiet.** The writing surface shows only text and the marks the author put there. Status, counts and saving live at the edge (bottom bar), never over the text (NAT-01, NAT-06).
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
| Text scaling | Chrome follows the system text scale. The page has its own size and zoom (EDT-06) on top of it. |

## 3. Brand

| Token | Value | Use |
|---|---|---|
| `brand.name` | Stesura | Window title, About, AppStream. |
| `brand.tagline` | Stay in the sentence. | AppStream summary, About comments, website. Never inside the running UI. |
| `brand.navy` | `#083d5d` | App icon; AppStream `<branding>` primary colour, light scheme. |
| `brand.amber` | `#fcae33` | App icon; AppStream `<branding>` primary colour, dark scheme. |

The brand colours appear only in the icon, the AppStream metadata and the store listing. They never appear in the chrome or on the page. The icon follows the GNOME app icon guidelines (`design/icons/stesura.svg`, symbolic variant required).

Voice (from the product narrative): calm, precise, warm. UI copy uses sentence case, no exclamation marks, no promotional text (UX-08), and names actions by their result ("Restore", "Move to Darlings"), not by the mechanism.

## 4. Page tokens

These tokens apply only to the manuscript surface (`.page-surface` and its children) and to page-like views (Notes pages, Darlings text, editorial pages). The "desk" is the area around the sheet inside the scroller.

### 4.1 Page profiles (UX-05, from NEO)

| Token | Paper (default) | Night | Light |
|---|---|---|---|
| `page.desk` | `var(--view-bg-color)` in dark scheme, `#2a2928` otherwise | `#191919` | `#efede8` |
| `page.sheet` | `#fbfaf7` | `#232221` | `#fbfaf7` |
| `page.ink` | `#1c1c1c` (16.3:1) | `#d6d2c6` (10.5:1) | `#1c1c1c` (16.3:1) |
| `page.ink-muted` (chapter heads, scene marks, captions) | `#6a665e` (5.5:1) | `#918b7d` (4.7:1) | `#6a665e` (5.5:1) |
| `page.ink-dim` (focus mode) | `#8c8b8a` (3.3:1) | `#7c7a74` (3.7:1) | `#8c8b8a` (3.3:1) |
| `page.ornament` (drop cap tint off, scene-break glyph, card marks) | `#7c5d26` (5.8:1) | `#c9a86a` (7.0:1) | `#7c5d26` (5.8:1) |
| `page.sheet-edge` | shadow `0 4px 30px rgb(0 0 0 / .45)` | shadow `0 4px 30px rgb(0 0 0 / .7)` + 1 px `#2e2d2b` | 1 px `#e2dfd8`, no shadow |
| `page.selection` | system selection colour | system selection colour | system selection colour |

Ratios are text on `page.sheet`, WCAG 2.x. Paper keeps a light sheet on a dark desk even when the chrome is dark; Light is the same sheet in a light room; Night is a dark sheet. The profile is a per-device preference (OPT-04) and is independent of the chrome's colour scheme.

### 4.2 Marks on the page

| Token | Value | Rule |
|---|---|---|
| `mark.placeholder.bg` | `#f6e3b8` | Placeholder (NOT-02). Text on it uses `#1c1c1c` in every profile (13.5:1). |
| `mark.placeholder.edge` | 2 px bottom border, `#c0392b` | Shape cue, so the mark reads without colour. |
| `mark.placeholder.radius` | 2 px | |
| `mark.unresolved` | `#c0392b` (5.2:1 on Paper) | Left edge of unresolved stickies in lists; always with the word or icon for "unresolved". |
| `mark.footnote` | superscript numeral, `page.ornament` | |
| `mark.nb-space` | `page.ink` at 15 % (22 % in Night) | Non-breaking marks and soft-hyphen ticks, only when the option is on (OPT-02). |
| `mark.search-hit` | system selection colour at 40 %, current hit at 100 % | |
| `mark.spelling` | Pango error underline, system error colour | On request only (spellcheck is on demand). |

### 4.3 Typography (EDT-04, EDT-06, "Immediate typography")

Bundled fonts are OFL or GUST-licensed and listed in the SEC-02 audit. Defaults are NEO's, with Linux substitutes where NEO relies on Windows or macOS fonts.

| Token | Value |
|---|---|
| `type.body.default` | Gelasio (metric-compatible with Georgia, NEO's default) |
| `type.body.choices` | Gelasio, TeX Gyre Pagella (Palatino), Libre Baskerville, Source Serif, Jost, iA Writer Quattro, plus any installed font through the font chooser |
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
| `type.scene-break` | centred glyph `⁂` in `page.ornament`, 1.5 em above and below |
| `type.screenplay` | Courier Prime 12 pt equivalent, industry layout (SCR) |
| `type.mono` | IBM Plex Mono (LitRPG boxes, code-like inserts) |
| `type.note` | body font, italic, 0.82 × body size (notes and sticky text on the page) |

### 4.4 Page geometry

| Token | Regular | Wide | Wider |
|---|---|---|---|
| `page.width` | 720 px logical | 900 px | 1080 px |
| `page.pad-x` | 72 px | 56 px | 40 px |
| `page.pad-top` / `pad-bottom` | 70 px / 90 px | same | same |

Page views (off by default, decision of 15 December): sheet ratio A4 `1.4142` or US Letter `1.2941`, margins 12 % of the sheet width, gap between sheets 28 px × zoom, single or facing pages. Zoom scales the whole page layer, 50–200 %, per view (EDT-06). Below `page.width + 2 × 24 px` of window width the sheet fills the window with `page.pad-x` reduced to 24 px.

### 4.5 Contrast variants

- **Brighter Interface** (UX-06): `page.ink-muted` becomes `#5f5a4f` (Paper/Light, 6.6:1) and `#a39d8f` (Night, 5.9:1); chrome secondary labels use `.dim-label` replaced by full opacity.
- **High contrast** (system): the sheet becomes `#ffffff` / ink `#000000` (Paper, Light) or `#000000` / `#ffffff` (Night); muted ink equals ink; focus-mode dimming is replaced by a 3 px margin bar beside the active paragraph or sentence; placeholder marks get a 1 px full border in the ink colour.

## 5. Chrome tokens

The chrome adds almost nothing to Libadwaita. These are the only Stesura values.

| Token | Value | Notes |
|---|---|---|
| `space.unit` | 6 px | Libadwaita rhythm. Allowed steps: 3, 6, 12, 18, 24, 36, 48. |
| `radius.card` | 12 px | Outline cards, bookshelf covers (Libadwaita `.card` radius). |
| `radius.small` | 6 px | Chips, the zoom entry, list highlights (Libadwaita button radius). |
| `pane.width` | 260 px default, 200–360 px, remembered | CHAPTERS, CARDS, NOTES, LOOSE CARDS. |
| `bottombar.height` | 46 px | Same as an `AdwHeaderBar`, so the window looks balanced. |
| `breakpoint.narrow` | 720 sp | Below it, panes overlay the page (`AdwOverlaySplitView` collapsed). |
| `breakpoint.compact` | 480 sp | Below it, bottom-bar statistics collapse into a popover; the view switcher stays (UX-14). |
| `type.pane-heading` | `.caption-heading`, uppercase label | CHAPTERS, CARDS, NOTES, LOOSE CARDS. |
| `type.stats` | `.numeric`, `.caption` | Word count, chapter, zoom in the bottom bar. |

Colours in the chrome come only from Libadwaita named colours and style classes (`.accent`, `.success`, `.warning`, `.error`, `.dim-label`, `.card`, `.boxed-list`, `.navigation-sidebar`).

## 6. Components

Libadwaita widgets are used as shipped. The components below are the ones specific to Stesura; each lists anatomy, states and accessibility.

### 6.1 Project window (UX-01, UX-14)

Anatomy, top to bottom: `AdwHeaderBar` (book title, primary menu, pane toggles; no project navigation) → `AdwOverlaySplitView` (start pane CHAPTERS, content, end pane CARDS/NOTES or LOOSE CARDS) → bottom bar.

- Panes open and close independently from the keyboard (F9 for the start pane is the candidate; Shift+F9 or a menu entry for the end pane) and remember their state per view.
- F6 / Shift+F6 cycle regions: page → bottom bar → start pane → end pane → header bar (KEY-02).
- Esc from any pane or popover returns the caret to where it was (NAT-04).

### 6.2 Bottom bar

| Zone | Content | Widget |
|---|---|---|
| Start | Back to Library | Flat button, `go-previous-symbolic` + "Library" label at wide sizes |
| Centre | Manuscript, Notes, Outline, Darlings | Linked toggle-button group (`.linked`), one active; Ctrl+1…4 |
| End | Words today / total, current chapter, zoom | `.numeric .caption` labels; chapter is a menu button; zoom is a menu button with −, reset, + |

States: the active view uses the toggle's checked state (shape and weight, not colour only). In focus mode and fullscreen the bar fades out after 2 s of typing and returns on pointer motion near the bottom edge or on any shortcut that needs it (UX-07). This is a deliberate deviation from the HIG view switcher (UX-14).

### 6.3 Side panes

- Heading: `type.pane-heading`, 12 px start padding, 18 px top.
- Body: `.navigation-sidebar` list for CHAPTERS; card list for CARDS; `.boxed-list` for NOTES.
- Add actions sit at the bottom of each list as a flat row "New chapter", "New card", "New note", never in the header bar (UX-14).
- Drag-and-drop reorders; every reorder also has a keyboard path (Alt+↑/↓) and menu entries "Move up/down" (UX-09).
- Current chapter: selected row state of the sidebar list.

### 6.4 Manuscript page

Anatomy: desk → sheet → chapter head → paragraphs (with drop cap on the first) → scene breaks → marks.

| State | Visual |
|---|---|
| Default | Sheet on the desk, caret in `page.ink`. |
| Focus mode Paragraph / Sentence (EDT-08) | Text outside the active unit uses `page.ink-dim`; transition 150 ms. High contrast: margin bar instead. |
| Typewriter scrolling | Active line held at 45 % of the viewport height. |
| Read-only content (unsupported inline elements, §14.2) | Shown as an inline block with `page.ink-muted` label "Kept as in the file" and a dashed 1 px edge; focusable, announced as read-only. |
| Saving error | Never on the page; see 6.8. |

Accessibility: the page is one text region exposed to Orca with paragraph, heading and list-like roles from the semantic model; placeholders are announced as "placeholder: ⟨note text⟩"; footnote markers as "footnote ⟨n⟩".

### 6.5 Outline cards (OUT, ROW)

| Part | Token |
|---|---|
| Card surface | `#f4f1e8` on Paper/Light, `#2b2a28` on Night; ink `#1c1c1c` / `#d6d2c6` |
| Card head | `page.sheet`, title in body font 1.05 em |
| Secondary text | `#6f6a5e` (4.8:1) / `#a39d8f` |
| Chapter mark | Drop-cap font of the book, `#7a6538` / `page.ornament` |
| Radius / padding | `radius.card` / 12 px |
| Card width | 220 px × card zoom (50–150 %) |
| Grid gap | 12 px |

Layout: chapter card first in its row, scene cards to its right, wrapping only inside the group; continuation rows are indented under the first scene and the chapter column stays empty (decision of 15 December, ROW-02). States: default, hover (`var(--card-shade-color)` overlay), keyboard focus (Libadwaita focus ring), selected (2 px inset outline in the system accent plus checked icon), dragging (lifted shadow, origin slot shows a dashed outline). Each card is a focusable grid item announced as "Chapter ⟨n⟩, ⟨title⟩, ⟨k⟩ scenes" or "Scene ⟨title⟩".

### 6.6 Bookshelf (LIB-02)

Covers are 2:3, 140 px wide (zoomable), with `radius.small` corners so they read as books rather than cards. Labelled shelves use `.title-4` headings. A book without a cover shows a generated cover: title in the book's body font on `page.sheet` with `page.ornament` rule. Goal progress is an `AdwLevelBar`-style bar under the cover plus "1,240 / 2,000 words" text. New book and New screenplay are the first two tiles of the first shelf.

### 6.7 Notes, placeholders and Darlings

- Placeholder on the page: see 4.2. Clicking or Enter on it opens an inline popover anchored to the mark (not a dialog); Esc returns to the caret (BEN-05).
- NOTES pane: one `.boxed-list` row per note or placeholder, chapter in `.caption .dim-label` above, unresolved rows prefixed with an icon and the word "Open".
- Darlings view: a single page in the page layer, entries separated by a thin rule and their origin in `page.ink-muted`; "Restore" is a flat button per entry.

### 6.8 Feedback

| Case | Pattern |
|---|---|
| Reversible result (moved, deleted, restored) | `AdwToast` with Undo, 5 s; never a confirmation (NAT-03). |
| Irreversible action | `AdwAlertDialog`, destructive response styled `.destructive-action`, default response is Cancel. |
| Save or I/O error | `AdwBanner` at the top of the content area, persistent until resolved, with a "Show details" action; never a success toast (UX-08). |
| Long operation (export, import) | Progress in the bottom bar's end zone with Cancel; the page stays editable. |
| Release notes, donation | Only in `AdwAboutDialog` (UX-10). No "What's new" pop-up. |

### 6.9 Preferences and onboarding

`AdwPreferencesDialog` with pages General, Page, Features, Shortcuts. Features lists the 15 optional features (OPT-01) as `AdwSwitchRow`s in NEO's groups, each with a one-line subtitle. Onboarding (LIB-01) is an `AdwNavigationView` of at most four pages; the font and drop-cap page shows a live page preview using the page tokens.

## 7. Motion

| Token | Value | Use |
|---|---|---|
| `motion.fast` | 150 ms, ease-out | Focus-mode dimming, hover overlays |
| `motion.base` | 250 ms, ease-out-cubic | View changes (NEO's fade), pane reveal (Libadwaita default) |
| `motion.bar-fade` | 400 ms, ease-in-out, after 2 s idle | Bottom bar in focus mode and fullscreen |

Nothing animates while the author types, except the caret. With animations disabled every transition is instant. No motion carries meaning on its own.

## 8. Accessibility checklist

- Text on the page ≥ 4.5:1 in every profile; dimmed text ≥ 3:1; high contrast as in 4.5.
- Every interactive element is reachable by keyboard, has an accessible name and role, and shows the Libadwaita focus ring.
- Pointer targets ≥ 24 × 24 px; frequent targets (bottom bar, pane rows) ≥ 34 px high.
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

## 10. Open points

1. Gelasio and TeX Gyre (GUST Font License) need the SEC-02 licence check before bundling.
2. Card surface colours in Night are a new value (NEO has no dark cards); confirm on screen.
3. The bottom bar's fade-out in focus mode needs a usability check against NAT-02 (no hidden modes).
4. A symbolic app icon variant does not exist yet.
