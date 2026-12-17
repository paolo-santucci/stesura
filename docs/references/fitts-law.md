# Fitts's law

**Kind:** copyrighted paper, notes only · **Supports:** NAT-07, pointer targets, context menus and popovers

> Paul M. Fitts. "The information capacity of the human motor system in
> controlling the amplitude of movement". *Journal of Experimental
> Psychology* 47(6), June 1954, pp. 381–391.
> [PubMed 13174710](https://pubmed.ncbi.nlm.nih.gov/13174710)

Verified 2026-12-15 against PubMed (title, author, journal, volume, issue,
pages, date). A DOI is not given because none of the sources checked
confirmed one for this paper.

Widely used later formulation: I. Scott MacKenzie, "Fitts' law as a research
and design tool in human-computer interaction", *Human-Computer Interaction*
7, 1992, pp. 91–139. [doi:10.1207/s15327051hci0701_3](https://doi.org/10.1207/s15327051hci0701_3)

## Key ideas, in our words

- The time to move to a target and hit it grows with the **distance** to the
  target and shrinks with the target's **size** along the direction of
  movement.
- The relation is logarithmic. In the form common in HCI (MacKenzie's):
  `MT = a + b · log2(D / W + 1)` (MacKenzie's "Shannon formulation"), where D is distance, W is target width, and
  a, b are measured for a device and a person. The log term is the *index of
  difficulty* in bits.
- Doubling the size of a target, or halving its distance, saves the same
  amount of time.
- Targets on a screen edge or corner are effectively very deep, because the
  pointer stops there; they are fast to hit.
- It applies to pointing (mouse, touchpad, touch). It does not apply to the
  keyboard, which is one reason keyboard paths are faster for frequent
  actions.

## What it means for Stesura

- Put pointer targets close to where the pointer already is: context menus
  and popovers open at the point of use, not in a distant toolbar (NAT-07).
- Make frequent pointer targets large. The HIG asks for click targets big
  enough for different devices and abilities; the standard Libadwaita
  widgets already account for this (see
  [GNOME HIG](gnome-hig.md), "Pointer and touch").
- Avoid small, precise targets in the writing surface (tiny handles,
  icon-only buttons that are hard to hit).
- When a task can be done with either mouse or keyboard, the benchmark
  counts the keyboard path; Fitts tells us how to keep the mouse path
  reasonable too.
