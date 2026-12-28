// The look of a printed book: one title page, a new page for each chapter. The
// composition calls these functions, gives the size of the page and never sets a
// style itself. The margins are the same for every size.
// The body font is one of those Stesura carries, or one the author chose among those
// of the computer. "Libertinus Serif" is part of the
// Typst binary, so every computer gives the same pages; it has the characters that
// the body font does not, and other fonts have the rest.

#let margin = 0.75in
// From the baseline of a line to the top of its letters, whatever the font: every
// body font gives the same number of lines on a page.
#let line-top = 0.645em
#let leading = 0.72em

// True on the pages before the story, which have no number.
#let in-front = state("in-front", false)

#let ornament = [\* #h(0.6em) \* #h(0.6em) \*]

#let book(title: "", width: 0mm, height: 0mm, font: "Libertinus Serif", lang: none, region: none, title-page: true, body) = {
  set document(title: title, date: none)
  set page(
    width: width,
    height: height,
    margin: (x: margin, top: 0.8in, bottom: 0.9in),
    footer: context {
      let number = counter(page).get().first()
      if number > 0 and not in-front.get() { align(center, text(size: 9pt, str(number))) }
    },
  )
  set text(
    font: (font, "Libertinus Serif"),
    size: 11pt,
    top-edge: line-top,
    bottom-edge: "baseline",
    ..if lang != none { (lang: lang, region: region) },
  )
  set par(justify: true, leading: leading, spacing: leading)
  // The footnotes stand at the foot of their page under a short line, numbered
  // through the whole book as the editor numbers them.
  set footnote.entry(separator: line(length: 30%, stroke: 0.5pt), gap: 0.5em)
  show footnote.entry: set text(size: 9pt)
  show footnote.entry: set par(leading: 0.55em)

  // The title page has no number, and the story starts on page 1. A chapter alone has
  // no title page.
  if title-page {
    counter(page).update(0)
    v(1fr)
    align(center, par(justify: false, text(size: 24pt, hyphenate: false, title)))
    v(2fr)
  }
  body
}

// Starts a new page. `starts` is true for the first page after those at the
// front of the book: the numbers begin there. `breaks` is false for the first page of a
// text without a title page, which is on a new sheet already.
#let turn(starts, breaks) = {
  if breaks { pagebreak() }
  if starts {
    in-front.update(false)
    counter(page).update(1)
  }
}

// The head of a page. `bookmark` is the entry in the outline of the PDF, none
// for a story with no chapters; the page shows the number and the title on two
// lines, as the editor does, and either can be none.
#let head(bookmark, number, title, above: 1.1in, ..entry) = {
  let drawn = block(above: 0pt, below: 3em, width: 100%, {
    v(above)
    set align(center)
    set par(justify: false)
    set text(weight: "regular", hyphenate: false)
    if number != none {
      text(size: 9.5pt, tracking: 0.12em, upper(number))
    }
    if number != none and title != none {
      v(0.6em)
    }
    if title != none {
      text(size: 17pt, title)
    }
  })
  show heading: it => drawn
  if bookmark == none { drawn } else { heading(bookmark, ..entry) }
}

#let chapter(bookmark, number, title, level: 1, starts: false, breaks: true) = {
  turn(starts, breaks)
  head(bookmark, number, title, level: level)
}

// The page of a Part: its name stands lower than that of a chapter.
#let part(bookmark, number, title, starts: false, breaks: true) = {
  turn(starts, breaks)
  head(bookmark, number, title, above: 2.4in)
}

// A page before the story, which the Contents does not list.
#let front(bookmark, number, title) = {
  pagebreak()
  in-front.update(true)
  head(bookmark, number, title, outlined: false, bookmarked: true)
}

// The list of the pages that follow, made from their headings.
#let contents() = {
  set par(justify: false)
  show outline.entry.where(level: 1): set block(above: 1em)
  outline(title: none, indent: 1.5em)
}

// The text of a dedication or an epigraph.
#let centred(body) = align(center, body)

// Where the lines of a paragraph stand, by the word of the file format. "justify" is
// what every paragraph has but those of a centred page.
#let stand(to, body) = {
  let edges = (left: left, center: center, right: right, justify: left)
  set align(edges.at(to))
  set par(justify: to == "justify")
  body
}

#let prose(to: none, body) = {
  let drawn = par(first-line-indent: (amount: 1.5em, all: true), body)
  if to == none { drawn } else { stand(to, drawn) }
}
#let flush(to: none, body) = {
  let drawn = par(first-line-indent: 0em, body)
  if to == none { drawn } else { stand(to, drawn) }
}

// The first paragraph of a chapter, with a large initial of the font `family` as
// high as three lines, which draws `overhang` past its width. `words` are the rest
// of the paragraph, each with the space after it.
//
// Typst does not let text flow around a shape, so the words that fit beside the
// initial are counted: they make a paragraph of their own, whose lines but the
// first are moved in by the room of the initial and whose last line is justified as the
// others are.
// The initial stands in the first line, so that a reader of the PDF finds it before
// the word it begins.
#let opening(family, overhang, initial, to: "justify", ..words) = context {
  // Given to each paragraph: a rule set here would not reach what is measured.
  let is-justified = to == "justify"
  let words = words.pos()
  let width = page.width - 2 * margin
  let pitch = (line-top + leading).to-absolute()
  let letter(size) = text(
    font: family, size: size, top-edge: "cap-height", bottom-edge: "baseline", hyphenate: false, initial,
  )
  // From the top of the letters of the first line to the baseline of the third.
  let cap = measure(text(top-edge: "cap-height")[H]).height
  let size = (2 * pitch + cap) / measure(letter(100pt)).height * 100pt
  let room = measure(letter(size)).width + overhang.em * size + 0.35em.to-absolute()
  let lines-height = 3 * pitch - leading.to-absolute()
  let beside(count) = par(justify: is-justified, first-line-indent: 0em, hanging-indent: room, {
    box(width: room, height: 0pt, place(top, dy: -cap, letter(size)))
    // Without the last space, or the end of the line would not be justified.
    words.slice(0, count).enumerate().map(((i, word)) => if i + 1 < count { word.join() } else { word.first() }).join()
    if count < words.len() { linebreak(justify: is-justified) }
  })
  let fits(count) = measure(beside(count), width: width).height < lines-height + 1pt
  // The most words that fit: those up to `least` do, those up to `most` do not.
  let (least, most) = (0, words.len() + 1)
  while most - least > 1 {
    let middle = calc.quo(least + most, 2)
    if fits(middle) { least = middle } else { most = middle }
  }
  block(breakable: false, width: 100%, height: lines-height, above: leading, below: leading, beside(least))
  if least < words.len() { par(justify: is-justified, first-line-indent: 0em, words.slice(least).flatten().join()) }
}

#let verse(..lines) = block(
  inset: (x: 2.5em),
  above: 1.4em,
  below: 1.4em,
  par(justify: false, first-line-indent: 0em, lines.pos().join(linebreak())),
)

// A LitRPG box: literal text, whose spaces and blank lines count. It can go on over
// the next page.
#let litrpg(lines) = block(
  width: 100%,
  above: 1.4em,
  below: 1.4em,
  inset: (x: 0.9em, y: 0.8em),
  radius: 2pt,
  fill: luma(96%),
  stroke: 0.5pt + luma(55%),
  {
    show raw: set text(font: ("IBM Plex Mono", "DejaVu Sans Mono"), size: 9.5pt / 11pt * 1em)
    set par(justify: false, leading: 0.55em)
    raw(lines, block: true)
  },
)

// Sticky: a break is never the last thing on a page.
#let scene-break() = block(above: 1.6em, below: 1.6em, width: 100%, sticky: true, align(center, ornament))

// Content that Stesura keeps as it is in the file, shown as it is in the file.
#let kept(..lines) = block(
  above: 1.4em,
  below: 1.4em,
  par(justify: false, first-line-indent: 0em, lines.pos().join(linebreak())),
)
