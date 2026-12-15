# Hick's law (Hick–Hyman law)

**Kind:** copyrighted paper, notes only · **Supports:** NAT-07, menu design, preferences

> W. E. Hick. "On the rate of gain of information". *Quarterly Journal of
> Experimental Psychology* 4(1), 1952, pp. 11–26.
> [doi:10.1080/17470215208416600](https://doi.org/10.1080/17470215208416600)

Verified 2026-12-15 against the publisher's record (SAGE Journals) and
bibliographic indexes.

Companion paper usually cited with it: Ray Hyman, "Stimulus information as a
determinant of reaction time", *Journal of Experimental Psychology* 45(3),
1953, pp. 188–196. [doi:10.1037/h0056940](https://doi.org/10.1037/h0056940)

## Key ideas, in our words

- The time to choose among equally likely alternatives grows with the
  **logarithm** of their number: roughly `RT = a + b · log2(n + 1)`, the
  `+ 1` standing for the option of not responding. Going from 2 to 4 choices
  costs about as much as going from 4 to 8.
- Hyman showed that what matters is information, not the raw count: if some
  choices are much more likely than others, decisions are faster.
- **Limits.** The law describes choosing between known alternatives that the
  person can recognise immediately. It does not describe reading an
  unfamiliar menu item by item, which is closer to linear search. Practice
  also reduces the cost sharply.

## What it means for Stesura

- Keep choices short, especially in context menus: only the actions that make
  sense here, the frequent ones at the top, no disabled items that do not
  apply (NAT-07).
- Because unequal likelihoods speed up decisions, order by frequency and put
  the expected choice where the eye lands first. The GNOME HIG menu guidance
  (three to twelve items, groups, no nested submenus) is consistent with this.
- For unfamiliar lists (fonts, languages, export formats) the log law does
  not hold; offer search or sensible grouping instead.
- Fewer preferences is not only tidier, it is faster to use. Each new option
  must earn its place (see [progressive disclosure](nielsen-progressive-disclosure.md)).
