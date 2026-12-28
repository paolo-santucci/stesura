// The look of a screenplay (SCR-01, SCR-06).
//
// Stesura breaks the lines and the pages itself, on a grid of ten characters and six
// lines to the inch. Here each line only gets its place, so that the PDF has the lines
// of the page on screen.

#let column = 0.1in
#let line = 12pt

#let script(title: none, author: none, lang: "en", region: none, body) = {
  set document(title: title, author: if author == none { () } else { author }, date: none)
  set page(width: 8.5in, height: 11in, margin: 0in)
  // The box of a line is as high as the line, whatever stands in it.
  set text(
    font: "Courier Prime",
    size: 12pt,
    lang: lang,
    region: region,
    top-edge: 0.75em,
    bottom-edge: -0.25em,
    hyphenate: false,
    ligatures: false,
  )
  show heading: it => text(size: 12pt, weight: "regular", it.body)
  body
}

// Words with their first character in `column` and `row` of the paper.
#let row(at-column, at-row, body) = place(
  top + left,
  dx: at-column * column,
  dy: at-row * line,
  box(body),
)

// The first line of a scene, which the outline of the PDF lists as `name`.
#let scene(at-column, at-row, name, body) = row(
  at-column,
  at-row,
  heading(level: 1, outlined: false, bookmarked: true, body),
)
