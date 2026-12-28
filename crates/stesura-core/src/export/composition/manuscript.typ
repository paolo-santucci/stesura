// The look of Manuscript Format, as agents and editors ask for it. The functions have
// the names of those in `book.typ`, so the composition calls them in the same way.

#let size = 12pt
#let line-top = 0.7em
// From one baseline to the next: two lines of an office printer.
#let pitch = 24pt
#let leading = pitch - 0.7 * size
#let indent = 0.5in

// `first` is the number of the first sheet, the only one without a header: the title
// page is 0, and a short story has its title on page 1.
#let book(
  title: "", contact: (), words: "", byline: none, header: "", first: 0,
  paper: "a4", font: "", lang: none, region: none, body,
) = {
  set document(title: title, date: none)
  set page(paper: paper, margin: 1in, header-ascent: 0.4in, header: context {
    if here().page() > 1 { align(right, header + str(counter(page).get().first())) }
  })
  set text(
    font: (font, "Libertinus Serif"),
    size: size,
    hyphenate: false,
    top-edge: line-top,
    bottom-edge: "baseline",
    ..if lang != none { (lang: lang, region: region) },
  )
  set par(justify: false, leading: leading, spacing: leading)
  set footnote.entry(separator: line(length: 30%, stroke: 0.5pt), gap: 0.5em)
  show footnote.entry: set par(leading: 0.5em)

  counter(page).update(first)
  layout(area => {
    block(width: 100%, height: area.height / 2, below: 0pt, {
      set par(leading: 0.5em, spacing: 0.5em)
      grid(columns: (1fr, auto), column-gutter: 1em, contact.join(linebreak()), words)
    })
  })
  align(center, {
    par(title)
    if byline != none { par(byline) }
  })
  if first == 1 { v(pitch) }
  body
}

// A new page a third of the way down, with the number and the title of the page.
#let head(bookmark, number, title, ..entry) = {
  pagebreak(weak: true)
  let lines = (number, title).filter(line => line != none)
  let drawn = layout(area => block(width: 100%, above: 0pt, below: leading, {
    v(area.height / 3)
    set align(center)
    set text(weight: "regular", size: size)
    for line in lines { par(line) }
    if lines.len() > 0 { v(pitch, weak: false) }
  }))
  show heading: it => drawn
  if bookmark == none { drawn } else { heading(bookmark, ..entry) }
}
#let chapter(bookmark, number, title, level: 1, starts: false) = head(bookmark, number, title, level: level)
#let part(bookmark, number, title, starts: false) = head(bookmark, number, title)
#let front(bookmark, number, title) = head(bookmark, number, title)

#let centred(body) = align(center, body)

// Every paragraph is moved in, the first one too.
// A paragraph the author set apart has its place by the word of the file format. The
// others are ragged, as the format wants.
#let prose(to: none, body) = par(first-line-indent: (amount: indent, all: true), body)
#let flush(to: none, body) = {
  let edges = (center: center, right: right)
  if to != none and to in edges { align(edges.at(to), par(first-line-indent: 0em, body)) } else { prose(body) }
}

#let verse(..lines) = block(
  inset: (x: indent), above: pitch + leading, below: pitch + leading,
  par(lines.pos().join(linebreak())),
)
#let litrpg(lines) = block(
  width: 100%, above: pitch, below: pitch, inset: 0.8em, stroke: 0.5pt,
  {
    show raw: set text(font: ("Courier Prime", "DejaVu Sans Mono"), size: 10pt / 0.8)
    set par(leading: 0.5em)
    raw(lines, block: true)
  },
)
#let scene-break() = block(width: 100%, sticky: true, align(center, [\#]))
#let kept(..lines) = block(par(lines.pos().join(linebreak())))

// The word that closes the manuscript.
#let the-end(word) = block(width: 100%, above: pitch + leading, align(center, word))
