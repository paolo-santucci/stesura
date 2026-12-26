// The look of a printed book: one title page, a new page for each chapter. The
// composition calls these functions, gives the size of the page and never sets a
// style itself. The margins are the same for every size.
// "Libertinus Serif" is part of the Typst binary, so every computer gives the
// same pages; other fonts are used only for characters it does not have.

#let ornament = [\* #h(0.6em) \* #h(0.6em) \*]

#let book(title: "", width: 0mm, height: 0mm, lang: none, region: none, body) = {
  set document(title: title, date: none)
  set page(
    width: width,
    height: height,
    margin: (x: 0.75in, top: 0.8in, bottom: 0.9in),
    footer: context {
      let number = counter(page).get().first()
      if number > 0 { align(center, text(size: 9pt, str(number))) }
    },
  )
  set text(font: "Libertinus Serif", size: 11pt, ..if lang != none { (lang: lang, region: region) })
  set par(justify: true, leading: 0.72em, spacing: 0.72em)

  // The title page has no number, and the first chapter starts on page 1.
  counter(page).update(0)
  v(1fr)
  align(center, par(justify: false, text(size: 24pt, hyphenate: false, title)))
  v(2fr)
  body
}

// `bookmark` is the entry in the outline of the PDF; the page shows the number
// and the title on two lines, as the editor does.
#let chapter(bookmark, number, title) = {
  pagebreak()
  show heading: it => block(above: 0pt, below: 3em, width: 100%, {
    v(1.1in)
    set align(center)
    set par(justify: false)
    set text(weight: "regular", hyphenate: false)
    text(size: 9.5pt, tracking: 0.12em, upper(number))
    if title != none {
      v(0.6em)
      text(size: 17pt, title)
    }
  })
  heading(level: 1, bookmark)
}

#let prose(body) = par(first-line-indent: (amount: 1.5em, all: true), body)
#let flush(body) = par(first-line-indent: 0em, body)

#let verse(..lines) = block(
  inset: (x: 2.5em),
  above: 1.4em,
  below: 1.4em,
  par(justify: false, first-line-indent: 0em, lines.pos().join(linebreak())),
)

// Sticky: a break is never the last thing on a page.
#let scene-break() = block(above: 1.6em, below: 1.6em, width: 100%, sticky: true, align(center, ornament))

// Content that Stesura keeps as it is in the file, shown as it is in the file.
#let kept(..lines) = block(
  above: 1.4em,
  below: 1.4em,
  par(justify: false, first-line-indent: 0em, lines.pos().join(linebreak())),
)
