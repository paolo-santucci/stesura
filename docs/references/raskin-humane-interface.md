# Raskin, *The Humane Interface*

**Kind:** copyrighted book, notes only · **Supports:** NAT-01, NAT-02, NAT-03, NAT-05, NAT-09

> Jef Raskin. *The Humane Interface: New Directions for Designing Interactive
> Systems*. Addison-Wesley, 2000. ISBN 0-201-37937-6.
> [Publisher's page (O'Reilly)](https://www.oreilly.com/library/view/humane-interface-the/0201379376/)

Verified 2026-12-15 against the O'Reilly catalogue entry (title, subtitle,
author, Addison-Wesley Professional, March 2000, ISBN 0201379376).

## Key ideas, in our words

- **Locus of attention.** A person can attend consciously to only one thing at
  a time. While writing, that one thing is the sentence under the caret.
  Anything that pulls attention elsewhere (a dialog, a moving element, a
  question) costs the author their train of thought, and the cost is paid
  again when they return.
- **Habituation.** Actions repeated often become automatic and stop being
  thought about. This is good for typing and shortcuts, and bad for routine
  confirmations: people learn to dismiss them without reading, so the
  confirmation protects nothing. Raskin argues for a reliable, universal undo
  instead of "are you sure?" prompts.
- **Modes.** An interface is modal when the same gesture does different things
  depending on a state the person is not attending to. Mode errors happen
  precisely because the state is outside the locus of attention. Raskin's
  preferred alternatives are modeless designs, or *quasimodes*: states that
  last only while the person actively holds them (for example while a key is
  held down), so they cannot be forgotten.
- **Monotony.** Ideally there is one obvious way to do each thing. Several
  equivalent routes make people stop and choose, which interrupts habit
  formation.
- **Quantification.** Interface choices can be compared with numbers: count
  the elementary operations a task needs (he uses the GOMS keystroke-level
  model; see [KLM](klm-goms.md)) and use [Fitts's](fitts-law.md) and
  [Hick's](hicks-law.md) laws for pointing and choosing. This is the basis
  for our step-count gate.

## What it means for Stesura

- No modal dialog, popup or notification takes focus from the text unless
  data is at risk (NAT-01). Status lives at the periphery (see
  [Calm Technology](calm-technology.md)).
- Reversible actions do not ask for confirmation; one Undo reverses them
  (NAT-03). Confirmation stays only for actions that truly cannot be undone.
  The GNOME HIG says the same in its dialog guidance.
- Modes we cannot avoid (Vim, focus, full screen, sprint) always show their
  state and are left with Esc or the same command that entered them (NAT-02).
- Frequent writing actions stay on the keyboard, and tasks are measured in
  steps (NAT-05, NAT-09, the BEN table in spec §1.0).

## Using this page

Do not quote the book in the repository. If you need more than these notes,
read the book itself and add your own summary here, with the chapter
reference.
