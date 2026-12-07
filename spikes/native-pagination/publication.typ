#set page(width: 6in, height: 9in, margin: (inside: 0.9in, outside: 0.7in, top: 0.8in, bottom: 0.8in), numbering: "1")
#set text(size: 11pt, lang: "it")
#set par(justify: true, first-line-indent: 1em)
#for paragraph in read("manuscript.txt").split("\n") {
  if paragraph.trim() != "" {
    par(text(paragraph))
  }
}
