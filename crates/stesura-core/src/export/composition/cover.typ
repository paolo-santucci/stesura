// The cover of a paperback as one sheet: the back, the spine and the front, with what
// the printer cuts away around them. Every size is that of the cut book but `bleed`.
//
// The back is left empty for the text of the author and for the barcode, which Amazon
// prints itself.

#let spine-words(title, author, ink, font, spine, height) = context {
  let line(size) = {
    set text(font: (font, "Libertinus Serif"), size: size, fill: ink, hyphenate: false)
    (title, author).filter(words => words != none).map(words => box(words)).join(h(2em))
  }
  // KDP wants a sixteenth of an inch between the words and each edge of the spine.
  let thickness = calc.min(spine - 0.125in, 24pt)
  let natural = measure(line(10pt))
  let size = calc.min(10pt * (thickness / natural.height), 10pt * ((height - 1in) / natural.width), 16pt)
  rotate(90deg, reflow: true, line(size))
}

#let cover(title: "", author: none, font: "", lang: none, region: none, width: 0in, height: 0in, spine: 0in, bleed: 0in, ground: black, ink: white, has-spine-words: false, picture: "") = {
  set document(title: title, date: none)
  set page(width: 2 * (width + bleed) + spine, height: height + 2 * bleed, margin: 0pt, fill: ground)
  set text(top-edge: "ascender", bottom-edge: "descender", ..if lang != none { (lang: lang, region: region) })
  let front = bleed + width + spine
  // The picture ends at the cut; a stretched one under it fills what is cut away.
  place(dx: front, image(picture, width: width + bleed, height: height + 2 * bleed, fit: "stretch"))
  place(dx: front, dy: bleed, image(picture, width: width, height: height, fit: "stretch"))
  if has-spine-words {
    place(dx: bleed + width, block(
      width: spine, height: height + 2 * bleed,
      align(center + horizon, spine-words(title, author, ink, font, spine, height)),
    ))
  }
}
