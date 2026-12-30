// The look of a printed book: one title page, a new page for each chapter. The
// composition calls these functions, gives the size of the page and never sets a
// style itself. The margins are the same for every size.
// The body font is one of those Stesura carries, or one the author chose among those
// of the computer. "Libertinus Serif" is part of the
// Typst binary, so every computer gives the same pages; it has the characters that
// the body font does not, and other fonts have the rest.
//
// Before this text the composition sets `paperback`: none for the preview and the PDF,
// or a dictionary for the inside of a printed paperback, with `inside`, the margin
// at the spine, and `author`, the name over the left pages. A paperback has mirrored
// margins, each chapter on a right-hand page, a line over the text and the numbers at
// the outer corners.

#let margin = 0.75in
// From the baseline of a line to the top of its letters, whatever the font: every
// body font gives the same number of lines on a page.
#let line-top = 0.645em
#let leading = 0.72em

// The margins of a paperback but for the one at the spine.
#let paperback-outside = 0.5in
// The width of the text on a page of `width`.
#let text-width(width) = {
  if paperback == none { width - 2 * margin } else { width - paperback.inside - paperback-outside }
}

// True on the pages before the story, which have no number.
#let in-front = state("in-front", false)

#let ornament = [\* #h(0.6em) \* #h(0.6em) \*]

// The sheets of a paperback. `<sheet>` stands where a page of the book begins and
// `<sheet-end>` where its text ends, so a sheet between an end and the next begin is
// the blank one before a right-hand page.
#let sheets-until(mark, sheet) = query(mark).filter(it => it.location().page() <= sheet).len()
#let is-blank(sheet) = sheets-until(<sheet>, sheet) == sheets-until(<sheet-end>, sheet - 1)
#let opens-here(sheet) = query(<sheet>).any(it => it.location().page() == sheet)

#let running-head(title) = context {
  let sheet = here().page()
  if in-front.get() or is-blank(sheet) or opens-here(sheet) { return }
  set text(size: 8.5pt, hyphenate: false)
  align(center, if calc.even(sheet) and paperback.author != none { paperback.author } else { title })
}

#let outer-number = context {
  let sheet = here().page()
  let number = counter(page).get().first()
  if number == 0 or in-front.get() or is-blank(sheet) { return }
  align(if calc.even(sheet) { left } else { right }, text(size: 9pt, str(number)))
}

// Ends a page of the book and goes to the next sheet, in a paperback to the next
// right-hand one unless `anywhere`.
#let next-sheet(anywhere: false) = {
  if paperback == none { pagebreak() } else {
    [#metadata(none)<sheet-end>]
    if anywhere { pagebreak() } else { pagebreak(to: "odd") }
    [#metadata(none)<sheet>]
  }
}

#let book(title: "", width: 0mm, height: 0mm, font: "Libertinus Serif", lang: none, region: none, title-page: true, body) = {
  set document(title: title, date: none)
  set page(
    width: width,
    height: height,
    ..if paperback == none {
      (margin: (x: margin, top: 0.8in, bottom: 0.9in), footer: context {
        let number = counter(page).get().first()
        if number > 0 and not in-front.get() { align(center, text(size: 9pt, str(number))) }
      })
    } else {
      (
        margin: (inside: paperback.inside, outside: paperback-outside, top: 0.85in, bottom: 0.8in),
        binding: left,
        header: running-head(title),
        footer: outer-number,
      )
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

  // On paper a divided word is looked at longer: fewer of them, and no last line of one
  // short word.
  set text(costs: (hyphenation: 200%, runt: 500%)) if paperback != none
  if paperback != none {
    in-front.update(true)
    [#metadata(none)<sheet>]
  }
  // The title page has no number, and the story starts on page 1. A chapter alone has
  // no title page.
  if title-page {
    counter(page).update(0)
    v(1fr)
    align(center, par(justify: false, text(size: 24pt, hyphenate: false, title)))
    if paperback != none and paperback.author != none {
      v(2em, weak: true)
      align(center, text(size: 13pt, hyphenate: false, paperback.author))
    }
    v(2fr)
  }
  body
  if paperback != none {
    [#metadata(none)<sheet-end>]
    // A sheet of paper has two sides: this adds a blank page after an odd count, and
    // nothing after an even one.
    pagebreak(weak: true, to: "odd")
  }
}

// Starts a new page. `starts` is true for the first page after those at the
// front of the book: the numbers begin there. `breaks` is false for the first page of a
// text without a title page, which is on a new sheet already.
#let turn(starts, breaks) = {
  if breaks { next-sheet() }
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
  next-sheet()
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

// A word with a capital letter in a paperback: it is never divided.
#let name(body) = text(hyphenate: false, body)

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
// high as three lines, which draws `overhang` past its width, and the paragraphs after
// it that can stand beside the initial. Each is a dictionary: `to` as for `stand`,
// `indent` for a first line moved in, and `words`, each with the space after it. The
// first has no indent, and its words are without the initial.
//
// Typst does not let text flow around a shape, so the words that fit beside the
// initial are counted: they make a paragraph of their own, whose lines are moved in by
// the room of the initial and whose last line is justified as the others are. When a
// paragraph leaves lines beside the initial, the next one goes on there.
// The initial stands in the first line, so that a reader of the PDF finds it before
// the word it begins.
#let opening(family, overhang, initial, ..paragraphs) = context {
  let paragraphs = paragraphs.pos()
  let width = text-width(page.width)
  let gap = leading.to-absolute()
  let pitch = line-top.to-absolute() + gap
  let letter(size) = text(
    font: family, size: size, top-edge: "cap-height", bottom-edge: "baseline", hyphenate: false, initial,
  )
  // From the top of the letters of the first line to the baseline of the third.
  let cap = measure(text(top-edge: "cap-height")[H]).height
  let size = (2 * pitch + cap) / measure(letter(100pt)).height * 100pt
  let room = measure(letter(size)).width + overhang.em * size + 0.35em.to-absolute()
  // As high as a line, for a paragraph that is the initial alone.
  let first-room = box(width: room, height: line-top, place(bottom, letter(size), dy: 2 * pitch))
  let height-of(rows) = rows * pitch - gap
  // The first `count` words of `own` after `start`, the room of its first line.
  // The rules are given to each paragraph: one set here would not reach what is measured.
  let beside(own, start, count) = par(
    justify: own.to == "justify", first-line-indent: 0em, hanging-indent: room, {
      start
      // Without the last space, or the end of the line would not be justified.
      own.words.slice(0, count).enumerate().map(((i, word)) => if i + 1 < count { word.join() } else { word.first() }).join()
      if count < own.words.len() { linebreak(justify: own.to == "justify") }
    },
  )
  // The most words that fit in `rows` lines: those up to `least` do, those up to `most`
  // do not. Three lines never hold 200 words, and a paragraph of thousands is slow to
  // measure.
  let most-words(own, start, rows) = {
    let (least, most) = (0, calc.min(own.words.len(), 200) + 1)
    while most - least > 1 {
      let middle = calc.quo(least + most, 2)
      if measure(beside(own, start, middle), width: width).height < height-of(rows) + 1pt { least = middle } else { most = middle }
    }
    least
  }
  // What stands beside the initial, and what is left of `paragraphs` under it.
  let (placed, under, rows) = ((), none, 3)
  // From paragraph to paragraph, until the lines are full.
  while rows > 0 and paragraphs.len() > 0 {
    let own = paragraphs.first()
    let start = if placed.len() == 0 { first-room } else { box(width: room + if own.indent { 1.5em } else { 0em }) }
    let count = most-words(own, start, rows)
    // Its first word is wider than the line.
    if count == 0 and placed.len() > 0 { break }
    let set-lines = beside(own, start, count)
    placed.push(set-lines)
    paragraphs = paragraphs.slice(1)
    if count < own.words.len() {
      under = par(justify: own.to == "justify", first-line-indent: 0em, own.words.slice(count).flatten().join())
      break
    }
    rows -= calc.round((measure(set-lines, width: width).height + gap) / pitch)
  }
  block(breakable: false, width: 100%, height: height-of(3), above: leading, below: leading, placed.join())
  under
  for own in paragraphs {
    let indent = (amount: if own.indent { 1.5em } else { 0em }, all: true)
    par(justify: own.to == "justify", first-line-indent: indent, own.words.flatten().join())
  }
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

// The back of the title page of a paperback: `lines`, then what the author wrote on
// the copyright page of the book.
#let copyright-page(..lines, body) = {
  next-sheet(anywhere: true)
  v(1fr)
  set text(size: 9pt)
  set par(justify: false, first-line-indent: 0em, spacing: 1em)
  body
  for line in lines.pos() { par(line) }
}

// A page at the back of a paperback: a heading, or none, and short paragraphs.
#let back-page(title, ..lines) = {
  next-sheet()
  if title != none { head(none, none, title) } else { v(2.4in) }
  set align(center)
  set par(justify: false, spacing: 1em)
  for line in lines.pos() { par(first-line-indent: 0em, line) }
}
