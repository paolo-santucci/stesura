# Nielsen, "Progressive Disclosure"

**Kind:** copyrighted article, notes only · **Supports:** NAT-06, OPT-01, modular features (§13.1), UX-13

> Jakob Nielsen. "Progressive Disclosure". Nielsen Norman Group, 3 December
> 2006. https://www.nngroup.com/articles/progressive-disclosure/

Verified 2026-12-15 against the article page (title, author, date).

## Key ideas, in our words

- Show the few options most people need first; offer the rest on request.
  Beginners make fewer mistakes, and experts don't have to scan past rarely
  used features. The article claims gains in learnability, efficiency and
  error rate.
- **Getting the split right is the hard part.** Everything frequently needed
  must be on the first level, and nothing confusing should be. Decide with
  task analysis, field studies, frequency data and usability tests, not by
  guessing. Usage data alone can mislead, because people also visit things by
  mistake.
- **Keep it to two levels.** Three or more usually confuse people. If you need
  more, simplify first, then group advanced features in ways users
  understand.
- The secondary level must be easy to find, and the way in should be clearly
  labelled.
- **Staged disclosure** (wizards) is a different, linear technique. It suits
  tasks made of independent steps, and works badly when steps depend on each
  other.

## What it means for Stesura

- The writing surface shows only the text. Tools and panels appear in
  context or on request; features start switched off in a new library
  (NAT-06, OPT-01, §13.1).
- Two levels: the writing surface, then the menu, panel or popover that holds
  the rest. Avoid a third level for anything used while writing.
- Nothing is unfindable: every action appears in a menu or in the keyboard
  shortcuts window (UX-13). Disclosure hides, it never removes.
- Decide what is "frequent" with evidence. NEO's defaults and the benchmark
  tasks (BEN-xx) are our first frequency data.
- Use staged disclosure only for genuinely linear flows, such as onboarding
  or export, never for actions the author repeats while writing.
