# Calm Technology (Weiser & Brown; Case)

**Kind:** copyrighted texts, notes only · **Supports:** NAT-01, NAT-06, status bar, notifications

> Mark Weiser and John Seely Brown. "Designing Calm Technology". Xerox PARC,
> 21 December 1995.
> [Text at calmtech.com](https://calmtech.com/papers/designing-calm-technology).
> A revised version, "The Coming Age of Calm Technology" (1996), is also at
> [calmtech.com](https://calmtech.com/papers/coming-age-calm-technology).

> Amber Case. *Calm Technology: Principles and Patterns for Non-Intrusive
> Design*. Sebastopol, CA: O'Reilly Media, 2015. ISBN 978-1-4919-2588-1.
> [Publisher's page](https://www.oreilly.com/library/view/calm-technology/9781491925874/).
> The eight principles are listed at [calmtech.com](https://calmtech.com/).

Verified 2026-12-15: the Weiser & Brown page (title, authors, Xerox PARC,
date); the O'Reilly catalogue entry for Case's book; the list of principles
on calmtech.com. Neither site states a license, so nothing is copied.

## Key ideas, in our words

**Weiser and Brown.**

- Attention has a **center** and a **periphery**. We are aware of many things
  at the periphery without attending to them, and we can bring one to the
  center when it matters, then let it go back.
- Calm technology works in both: it informs at the periphery and moves to the
  center only when needed, under the person's control.
- Good peripheral awareness keeps a person **located**: oriented and at ease
  in their surroundings, because they know what is going on without having
  to check.
- Their example is the *Dangling String*, a wire that twitched with network
  traffic: you sensed load without reading anything.

**Case's principles, paraphrased.** Technology should need as little
attention as possible; inform and calm rather than alarm; use the periphery;
amplify what people and machines each do best; communicate without always
speaking (light, sound, position instead of text); keep working, or fail
gracefully, when something breaks; use the least technology that solves the
problem; respect social norms.

## What it means for Stesura

- Word count, save state, sync and goal progress sit at the periphery (the
  bottom bar) and never move the caret (NAT-01).
- A state change the author does not need to act on is shown quietly, not
  announced. Only data at risk earns the center of attention.
- Prefer a change in an existing indicator over a new message. In GNOME
  terms: toasts for events the author caused, banners for lasting states,
  dialogs only for decisions (see [GNOME HIG](gnome-hig.md)).
- Fail gracefully: if sync or a spell-checker is unavailable, writing
  continues and the problem is shown at the periphery.
