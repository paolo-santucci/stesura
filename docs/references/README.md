# UX reference wiki

Short notes on the sources behind Stesura's UX rules (spec §1.0, NAT-01…10,
and §21). Read this index first, then open only the pages your task needs.
Each page gives the full citation, the key ideas in our own words, and what
they mean for Stesura.

## Pages

| Page | Source | Kind | Read it when you work on |
|---|---|---|---|
| [gnome-hig.md](gnome-hig.md) | GNOME Human Interface Guidelines | open, license undeclared: notes + local fetch | Any UI. The HIG is the golden standard. |
| [neo.md](neo.md) | NEO's own documentation | MIT, copied in full in [`neo/`](neo/) | Parity with NEO, step comparisons (NAT-10). |
| [pandoc.md](pandoc.md) | Pandoc User's Guide 3.15 | GPL-2.0-or-later, copied in full in [`pandoc/`](pandoc/) | The book's Markdown grammar and escapes (ADR-15), exports. |
| [raskin-humane-interface.md](raskin-humane-interface.md) | Raskin, *The Humane Interface* (2000) | copyrighted: notes | Dialogs, confirmations, modes, undo (NAT-01…03). |
| [csikszentmihalyi-flow.md](csikszentmihalyi-flow.md) | Csikszentmihalyi, *Flow* (1990) | copyrighted: notes | Responsiveness, interruptions, goals and sprints (NAT-08). |
| [calm-technology.md](calm-technology.md) | Weiser & Brown (1995); Case (2015) | copyrighted: notes | Status bar, save and sync state, notifications (NAT-01). |
| [nielsen-progressive-disclosure.md](nielsen-progressive-disclosure.md) | Nielsen, "Progressive Disclosure" (2006) | copyrighted: notes | Panels, menus, preferences, optional features (NAT-06). |
| [klm-goms.md](klm-goms.md) | Card, Moran & Newell, KLM (1980) | copyrighted: notes | Counting steps, benchmark tasks (NAT-05, NAT-09). |
| [fitts-law.md](fitts-law.md) | Fitts (1954) | copyrighted: notes | Pointer targets, context menus, popovers (NAT-07). |
| [hicks-law.md](hicks-law.md) | Hick (1952) | copyrighted: notes | Menu length and order, number of options (NAT-07). |

## By topic

- **A dialog, confirmation or message:** gnome-hig (Dialogs, Toasts, Banners), raskin, calm-technology.
- **A keyboard shortcut or command:** gnome-hig (Keyboard, Standard shortcuts), klm-goms, neo.
- **A menu, popover or context menu:** gnome-hig (Menus, Popovers), hicks-law, fitts-law.
- **A panel, preference or optional feature:** nielsen-progressive-disclosure, gnome-hig (Utility panes), neo.
- **Status, saving, sync, word counts, goals:** calm-technology, csikszentmihalyi-flow.
- **A mode (focus, full screen, Vim, sprint):** raskin, gnome-hig (Keyboard).
- **The Markdown grammar, an escape or a Markdown export:** pandoc.
- **Changing the steps of a benchmark task (BEN-xx):** klm-goms, neo.

## Rules for this wiki

1. **Never copy copyrighted text.** Pages for copyrighted works hold notes in
   our own words, a full citation and links. Short headings or names of
   principles are fine; passages are not.
2. **Copy open sources only with their license.** A copied source keeps its
   license file and a `SOURCE.md` with the upstream URL, pinned commit,
   date and hashes (see [`neo/SOURCE.md`](neo/SOURCE.md)). A source with no
   declared license is fetched locally, not committed (see
   [gnome-hig.md](gnome-hig.md)).
3. **Verify citations.** Each page records what was checked and when. If you
   could not confirm a detail (a DOI, an ISBN), leave it out and say so.
4. **Keep pages current.** When you learn something new about a source while
   working, or a decision changes how a source applies to Stesura, update its
   page in the same commit. Add a new page, and a row above, for any new
   source the spec cites.
5. **The spec decides.** These pages explain the reasoning behind the rules;
   they do not add requirements. If a page seems to conflict with
   `docs/SPECIFICATION.md`, follow the spec and flag the conflict.
6. **Keep pages short.** Agents read them before UX work; a page should take
   a minute to read.
