# GNOME Human Interface Guidelines

**Kind:** open documentation, **license not declared** · notes here, full text fetched locally · **Supports:** every NAT rule, UX, KEY, NOT, OPT

> GNOME Project. *GNOME Human Interface Guidelines*.
> https://developer.gnome.org/hig/ ·
> source: https://gitlab.gnome.org/Teams/Design/hig-www
> (reStructuredText, built with Sphinx).
> Pinned commit: `97028eac37922e787cad5796215f7e986451883a` (2026-06-20).

The HIG is the golden standard for Stesura (AGENTS.md §1). When this page and
the HIG disagree, the HIG wins; fix this page.

## License status

Checked 2026-12-15 at the pinned commit: the `hig-www` repository has **no
license file and no license statement**. Its `COPYING.md` only lists authors
for pages imported from the previous HIG. The Sphinx configuration hides the
copyright line. The previous HIG, in `gnome-devel-docs`, was relicensed to
CC BY-SA 4.0 in August 2014
([commit notice](https://mail.gnome.org/archives/commits-list/2014-August/msg05209.html)),
but that statement was not carried over to the current site.

Until GNOME states a license, the text is **not copied into this
repository**. Run `docs/references/fetch-gnome-hig.sh` to get the full
source at the pinned commit in `docs/references/gnome-hig/`, which git
ignores. Agents should read the local copy when it exists and the website
otherwise.

## Design principles, in our words

The [principles page](https://developer.gnome.org/hig/principles.html) has
four headings. Spec §1.0 adopts all four.

- **Design for People.** Inclusive of abilities, cultures and devices; little
  specialist knowledge needed.
- **Make it Simple.** Do one thing well; focus on one situation; don't show
  everything at once, use progressive disclosure; keep frequent actions close
  and rare ones further away.
- **Reduce User Effort.** Automate what can be automated; minimise steps;
  minimise what people must remember; keep text short.
- **Be Considerate.** Anticipate and prevent mistakes; prefer undo to
  confirmation for destructive actions; respect people's time and attention,
  don't interrupt.

These line up with the other references: *Make it Simple* with
[progressive disclosure](nielsen-progressive-disclosure.md) and
[Fitts](fitts-law.md); *Reduce User Effort* with [KLM](klm-goms.md);
*Be Considerate* with [Raskin](raskin-humane-interface.md) and
[Calm Technology](calm-technology.md).

## Pages most relevant to Stesura

Paths are relative to `source/` in the local copy; links go to the live site.

| Topic | Page | Why it matters here |
|---|---|---|
| Keyboard | [guidelines/keyboard](https://developer.gnome.org/hig/guidelines/keyboard.html) | Every action reachable by keyboard; Ctrl+letter for custom shortcuts, Shift+Ctrl to reverse or extend; no Alt or Super shortcuts; access keys on labelled controls. NAT-05, KEY. |
| Standard shortcuts | [reference/keyboard](https://developer.gnome.org/hig/reference/keyboard.html) | Use GNOME's standard keys before inventing ours. Check ADR-13 for known conflicts with NEO. |
| Pointer and touch | [guidelines/pointer-touch](https://developer.gnome.org/hig/guidelines/pointer-touch.html) | Click targets large enough for all devices and abilities; hover must not be the only way to reveal an action or essential information; no right-click actions on buttons; the secondary action opens a context menu and needs a keyboard path. NAT-07, KEY-01. |
| Dialogs | [patterns/feedback/dialogs](https://developer.gnome.org/hig/patterns/feedback/dialogs.html) | Never open a dialog unexpectedly; prefer undo (with a toast) to confirmation; avoid error dialogs; Esc cancels. NAT-01, NAT-03. |
| Toasts | [patterns/feedback/toasts](https://developer.gnome.org/hig/patterns/feedback/toasts.html) | Transient, in-window feedback for an event, typically with Undo. |
| Banners | [patterns/feedback/banners](https://developer.gnome.org/hig/patterns/feedback/banners.html) | Persistent states (offline, read-only). Attention-grabbing, so only for important states. |
| Notifications | [patterns/feedback/notifications](https://developer.gnome.org/hig/patterns/feedback/notifications.html) | System-level messages, for when the author is in another app. Toasts are better for anything relevant only inside Stesura. |
| Menus | [patterns/controls/menus](https://developer.gnome.org/hig/patterns/controls/menus.html) | 3–12 items, ordered by importance or frequency, grouped, no nested submenus; standard primary menu items. NAT-07. |
| Boxed lists | [patterns/containers/boxed-lists](https://developer.gnome.org/hig/patterns/containers/boxed-lists.html) | Editable lists: add with a button at the top or a button row at the end of the list; reorder with drag handles plus "move up" and "move down" menu items. Basis for the add row of the BOOK pane (bible 6.3). |
| Popovers | [patterns/containers/popovers](https://developer.gnome.org/hig/patterns/containers/popovers.html) | Overlays attached to the button that opens them, for view options, tool palettes or short lists. |
| Utility panes | [patterns/containers/utility-panes](https://developer.gnome.org/hig/patterns/containers/utility-panes.html) | Side panels relevant to the main view (cards, notes); F9 toggles them. |
| Sidebars | [patterns/nav/sidebars](https://developer.gnome.org/hig/patterns/nav/sidebars.html) | Navigation between chapters and views. |
| Header bars | [patterns/containers/header-bars](https://developer.gnome.org/hig/patterns/containers/header-bars.html) | What belongs in the window's top bar, and what doesn't. |
| Search | [patterns/nav/search](https://developer.gnome.org/hig/patterns/nav/search.html) | Find in book (FIND-01). |
| Writing style | [guidelines/writing-style](https://developer.gnome.org/hig/guidelines/writing-style.html) | Tone, capitalisation and labels for every UI string. |
| Typography | [guidelines/typography](https://developer.gnome.org/hig/guidelines/typography.html) | UI text styles (not manuscript typography). |
| Accessibility | [guidelines/accessibility](https://developer.gnome.org/hig/guidelines/accessibility.html) | Keyboard, screen reader and contrast requirements; accessibility can override NAT rules. |
| Adaptive | [guidelines/adaptive](https://developer.gnome.org/hig/guidelines/adaptive.html) | Narrow windows, panels that overlay instead of squeezing the text. |
| UI styling | [guidelines/ui-styling](https://developer.gnome.org/hig/guidelines/ui-styling.html) | Keep custom styling to a minimum. |

Libadwaita API documentation is linked from each HIG page and listed in spec
§21.

## Updating

To move to a newer HIG: change the pinned commit here and in
`fetch-gnome-hig.sh`, re-check the license status, and review the table
above against the changed pages (`git diff OLD NEW -- source/`).
