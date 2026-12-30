---
ref: manual-screenplays
order: 10
title: "Screenplays"
seo_title: "Write a screenplay on Linux: Fountain, PDF and Final Draft"
description: "Write a script in Stesura with automatic elements, name suggestions and page numbers. Import and export Fountain and FDX."
---
Turn on **Screenplay** in Preferences › Features. The **+** button of the library then has **New Screenplay**.

{% include shot.html name="screenplay" alt="A page of a screenplay, with the element of the line and the list of scenes on the left." %}

## Write

Type as you think. A line that begins with `INT.` or `EXT.` becomes a scene heading. A name in capitals becomes a character, and what follows is dialogue. When you start a name or a place that you have already used, the rest appears in grey: press <kbd>Tab</kbd> or <kbd>Enter</kbd> to accept it.

If the guess is wrong, set the element of the line yourself:

| Press | Element |
|---|---|
| <kbd>Ctrl+1</kbd> | Scene heading |
| <kbd>Ctrl+2</kbd> | Action |
| <kbd>Ctrl+3</kbd> | Character |
| <kbd>Ctrl+4</kbd> | Parenthetical |
| <kbd>Ctrl+5</kbd> | Dialogue |
| <kbd>Ctrl+6</kbd> | Transition |
| <kbd>Ctrl+7</kbd> | Shot |
| <kbd>Ctrl+Enter</kbd> | Page break |
{: .keys}

In a screenplay these keys choose elements, so you change view with the buttons at the top of the window.

## Scenes and pages

The pane on the left lists the scenes with their length in eighths of a page. Drag one to move it. The corner of the window shows the page and an estimate of the running time, one minute for each page.

The title page is the first entry of the list.

## Files

A screenplay is a plain text file in the [Fountain](https://fountain.io) format, which other writing programs read too. You can export it as PDF, Fountain or Final Draft (`.fdx`), and import Fountain and Final Draft files with **Import Manuscript…**.

Dual dialogue, scene numbers and revision marks are not made by Stesura yet.
