// Fixture for B-FONTS: requests a family that the sandbox runtime provides but that is not
// bundled in the Typst binary. With --ignore-system-fonts and no --font-dir the compiler must
// warn and fall back to a bundled family, so the PDF never depends on the host.
#set page(width: 432pt, height: 648pt)
#set text(font: "Adwaita Sans", lang: "it")

Il giardino è bello.
