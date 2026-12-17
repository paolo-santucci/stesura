# Product vision: Stesura

> **Status:** Approved on 2026-12-15
> **Last updated:** 2026-12-15
> **In one sentence:** A native GNOME word processor for anyone writing a book, where the whole book is one writing space and every tool the author switched on is at hand without leaving the page.

## Audience and problem

- **Who:** Anyone writing a book on Linux and GNOME, novelists and screenwriters on equal footing. Italian and English are first-class; 1.0 also ships every interface language and spellcheck dictionary NEO Desktop offers. Academic writing is out (NG6).
- **Problem:** Managing files, styles and windows pulls the author out of the sentence.
- **Today they:** Use NEO Desktop, an Electron app that fits Linux poorly, or LibreOffice, which treats a book as one long document to format.

## North star

**NS.** An author never loses their place: every tool they switched on is at hand without extra navigation, and brings them back exactly where they were writing.

Stesura may depart from NEO and add new features, but none may make a frequent action need extra navigation or a change of view.

## User promises

- **P1. Your writing point is sacred.** Leaving and returning from any panel, view or dialog restores caret, selection and scroll. *You can tell it holds when:* round-trip tests leave the caret unmoved (NAT-04).
- **P2. No word is lost silently.** Every edit can be undone or lands in Darlings; an interrupted save can be recovered. *You can tell it holds when:* simulated crashes leave every word recoverable.
- **P3. Your books are yours.** Markdown, Fountain and TOML files in a visible folder, readable without Stesura; no account, no network for ordinary work. *You can tell it holds when:* a book reads fully in a text editor and the app works offline.
- **P4. Everything works from the keyboard.** Every action, from onboarding to export. *You can tell it holds when:* keyboard-only tests cover every action.
- **P5. Nothing steals your focus while you write.** No popups, notifications or unrequested underlines, except to protect data. *You can tell it holds when:* focus stays in the text through autosave, sync and non-critical errors (NAT-01).
- **P6. Switching a feature off never hides what you wrote.** *You can tell it holds when:* round trips with each feature off or omitted lose nothing (OPT-03, MOD-05).

## Strategic bets

- **B1. Native GNOME, Linux first.** We believe Linux authors want a writing app that belongs to their desktop, not a port. So we invest in Rust, GTK 4, Libadwaita, the HIG and Flatpak, with a GTK-free core so an Android or Mac interface stays possible. We give up Windows and Mac users for now. We would be wrong if, 12 months after the first Flathub release, no author other than Paolo has completed a work in Stesura.
- **B2. Every optional feature is a module, off by default.** The core writing features (manuscript, chapters, scenes, notes, placeholders, Darlings, snapshots, Find, spellcheck) are always on. We believe each author needs different tools, and a screen showing only what they chose keeps them writing. So we invest in independent modules, switchable at runtime and omittable from a build; first-launch onboarding, before any writing starts, may offer them, never per book. We give up discoverability out of the box and accept a larger test matrix. We would be wrong if, in moderated first-use tests, authors cannot find a module they need without help, or feature requests keep arriving for what a module already does.
- **B3. NEO parity on outcomes, not behavior.** We believe NEO's way of writing, not its exact behavior, is the right baseline. So 1.0 delivers every observable NEO Desktop capability, including NEO import, and may replace a behavior with a better one. We give up an early 1.0. We would be wrong if authors coming from NEO cannot find the features they use regularly.

## Non-goals

- **NG1. No third-party plugins.** We will not load external code, even though others could add features.
- **NG2. No Stesura sync, cloud or account.** We will not run a service, even though built-in sync is convenient; folders synced by other tools keep working.
- **NG3. No AI that writes.** We will not generate or rewrite manuscript text, even though authors ask for it. AI may serve outside the text (painted covers today; brainstorming or hostile review later), only on opt-in with the author's own key.
- **NG4. No lists, tables, links or images in the manuscript.** We follow NEO: the editor cannot create them and pasted ones are flattened, even though some books use them; ones already in a file are preserved.
- **NG5. No telemetry.** No usage data, even anonymous, even though it would show whether authors finish books.
- **NG6. No academic writing.** No citations or thesis templates, even though students would ask.
- **NG7. No paid tier.** Free under GPL-3.0-only, even though a paid edition could fund it; donations welcome.

## Decision principles

- **D1. Data safety first.** When anything conflicts with keeping words safe, choose data safety.
- **D2. Accessibility over flow.** When flow would weaken keyboard or screen reader access, choose access (P4).
- **D3. Flow over features.** When a feature adds steps to a reference task (BEN-01 to BEN-18) or interrupts writing, redesign or drop it.
- **D4. HIG over NEO.** When the GNOME HIG and NEO disagree, follow the HIG unless an ADR documents the exception (as UX-14 does).
- **D5. Portable core over convenience.** When GTK or GIO in the core would be quicker, keep them out (B1).
- **D6. NEO familiarity as tiebreaker.** When nothing higher decides, keep NEO's behavior.

### Priority order

When principles or promises pull in different directions, resolve them in this order:

1. D1: lost words cannot be recovered.
2. D2: an author who cannot reach a feature has no flow.
3. D3: the reason Stesura exists.
4. D4: native conventions beat inherited ones.
5. D5: keeps other platforms possible.
6. D6: tiebreaker only.

## Positioning and story

- **Positioning:** For people writing a book on Linux, Stesura is a GNOME word processor where the whole book is one writing space. Unlike NEO (Electron) and LibreOffice (a generic document), it is native to GNOME, saves open plain text, and never takes the author away from where they are writing.
- **Why this exists:** Paolo writes books with NEO Desktop. Its Electron build fit Linux poorly (spellcheck, menus, process icon), so instead of patching it he started a native GNOME app that keeps NEO's way of writing and improves on it.
- **What sets it apart:** HIG-first native design; a continuous manuscript in open files; modules off by default, every action on the keyboard.

## Success signals

- **S1.** Authors other than Paolo complete a work in Stesura (supports NS, B1). Target: at least one within 12 months of the first Flathub release. Learned without tracking (NG5): a public "Finished with Stesura" page linked from About, Flathub statistics, issues, donations.
- **S2.** Paolo writes his next book entirely in Stesura (supports NS). No target yet.
- **S3.** No reference task exceeds its maximum steps or regresses between releases (supports D3).

## Open questions

- Collaboration, Windows and project dashboards are neither promised nor ruled out. *Why it matters:* each would test NG2, D3 or B1. *Who can answer:* founder, on first request.
