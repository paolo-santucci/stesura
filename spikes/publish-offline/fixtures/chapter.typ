// Export fixture for B-EXPORT and B-FONTS: 432 x 648 pt pages (6 x 9 in), three sections
// separated by explicit page breaks, one Italian sentence. Only fonts bundled in the Typst
// binary are used, and no package imports.
#set page(width: 432pt, height: 648pt, margin: 54pt)
#set text(font: "Libertinus Serif", size: 11pt, lang: "it")

= Primo capitolo
Il giardino è bello, disse Marta, perché la primavera arriva e l'età resta aperta.

#pagebreak()

= Secondo capitolo
Il testo del secondo capitolo comincia su una nuova pagina.

#pagebreak()

= Terzo capitolo
Il testo del terzo capitolo chiude il documento di prova.
