# Keystroke-Level Model (KLM, GOMS family)

**Kind:** copyrighted paper, notes only · **Supports:** NAT-05, NAT-09, NAT-10, benchmark tasks BEN-01…18

> Stuart K. Card, Thomas P. Moran and Allen Newell. "The Keystroke-Level
> Model for User Performance Time with Interactive Systems". *Communications
> of the ACM* 23(7), July 1980, pp. 396–410.
> [doi:10.1145/358886.358895](https://doi.org/10.1145/358886.358895)

Verified 2026-12-15 against bibliographic indexes (Scilit, Computer History
Museum catalogue) and course material reproducing the reference. The ACM page
itself refused automated access.

Related: the full GOMS framework (Goals, Operators, Methods, Selection rules)
is in Card, Moran and Newell, *The Psychology of Human-Computer Interaction*,
Lawrence Erlbaum, 1983. KLM is its simplest member.

## Key ideas, in our words

- To predict how long an expert takes to do a routine task without errors,
  write down the method as a sequence of elementary operators and add up
  their times.
- **Operators.** K: press a key or button. P: point at a target with a mouse.
  H: move a hand between keyboard and mouse ("homing"). D: draw with the
  mouse. M: mentally prepare for the next step. R: wait for the system.
- **Typical times**, as tabulated in David Kieras's widely used guide
  ["Using the Keystroke-Level Model to Estimate Execution Times"](https://www.cs.umd.edu/~golbeck/INST631/KSM.pdf)
  (University of Michigan, 1993), which follows Card, Moran and Newell:
  P 1.1 s, H 0.4 s, M about 1.2 s (range 0.6–1.35 s). K depends on typing
  skill: 0.12 s at 90 wpm, 0.20 s at 55 wpm, 0.28 s at 40 wpm, and 1.2 s for
  someone unfamiliar with the keyboard. Treat these as rough values.
- **Heuristic rules** say where M operators go: roughly, before each new
  "chunk" of a command, but not inside a chunk the user has learned as a unit.
- **Limits.** KLM assumes an expert who knows the method and makes no errors.
  It does not model learning, errors, fatigue or the cost of interruption.
  Use it to compare alternative methods for the same task, not as a
  promise of real times.

## What it means for Stesura

- Spec §1.0 counts **steps**, not seconds: one step is one distinct user
  action in KLM terms (a key combination, a click, a point-and-click), and
  typed text counts as one step whatever its length. This is deliberately
  simpler than full KLM.
- The most expensive KLM operator for a writer is **H**: every trip to the
  mouse and back costs time and breaks attention. That is why frequent
  actions must work from the keyboard (NAT-05) and the benchmark limits are
  for keyboard-only paths.
- Hidden **M** operators matter too: a menu with many similar choices, or a
  question the author did not expect, adds mental steps that a step count
  will not show. Pair step counts with [Hick's law](hicks-law.md) and the
  [Raskin](raskin-humane-interface.md) rules on modes and confirmations.
- NAT-09: a change may not increase the steps of any benchmark task. When
  comparing with NEO (NAT-10), count both apps with the same rules.

## Counting steps: worked example

BEN-05, insert a placeholder note and return to the text:
`Ctrl+Shift+X` (1 step) → type the note (1 step) → `Esc` (1 step) = 3 steps,
equal to the limit in spec §1.0. In full KLM it would be roughly
M K + M (typing) + K, with no H because the hands never leave the keyboard.
