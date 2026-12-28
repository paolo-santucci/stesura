use super::super::notices::Notice;
use super::super::source::{Align, Look, Piece, Source};
use super::super::ImportError;
use super::read;
use crate::document::model::Mark;
use crate::document::styled::Glyph;
use std::fs::File;
use std::io::{Seek, Write};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const STYLES: &str = r#"<w:styles xmlns:w="w">
    <w:style w:type="paragraph" w:default="1" w:styleId="Normale"><w:name w:val="Normal"/></w:style>
    <w:style w:type="paragraph" w:styleId="Titolo"><w:name w:val="Title"/></w:style>
    <w:style w:type="paragraph" w:styleId="Titolo1"><w:name w:val="heading 1"/><w:rPr><w:b/></w:rPr></w:style>
    <w:style w:type="paragraph" w:styleId="Auto"><w:name w:val="heading 2"/><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style>
    <w:style w:type="paragraph" w:styleId="Sommario1"><w:name w:val="toc 1"/></w:style>
    <w:style w:type="paragraph" w:styleId="Linea"><w:name w:val="Horizontal Line"/><w:pPr><w:pBdr><w:top w:val="nil"/><w:bottom w:val="double"/></w:pBdr></w:pPr></w:style>
    <w:style w:type="paragraph" w:styleId="Verse"><w:name w:val="Verse"/></w:style>
</w:styles>"#;
const NUMBERING: &str = r#"<w:numbering xmlns:w="w">
    <w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1)"/></w:lvl></w:abstractNum>
    <w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="Capitolo %1"/></w:lvl></w:abstractNum>
    <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>
</w:numbering>"#;
const FOOTNOTES: &str = r#"<w:footnotes xmlns:w="w"><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:t>no</w:t></w:r></w:p></w:footnote>
    <w:footnote w:id="1"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Una </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>nota</w:t></w:r></w:p></w:footnote></w:footnotes>"#;
const ENDNOTES: &str = r#"<w:endnotes xmlns:w="w"><w:endnote w:id="1"><w:p><w:r><w:t>In fondo</w:t></w:r></w:p></w:endnote></w:endnotes>"#;
const CORE: &str = r#"<cp:coreProperties xmlns:cp="c" xmlns:dc="d"><dc:title>x</dc:title><dc:creator>Ada &amp; Bo</dc:creator></cp:coreProperties>"#;

/// An archive with `parts`.
pub(in crate::import) fn archive(parts: &[(&str, &str)]) -> File {
    let mut writer = ZipWriter::new(tempfile::tempfile().unwrap());
    for (name, text) in parts {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    let mut file = writer.finish().unwrap();
    file.rewind().unwrap();
    file
}

/// A document with `body`, as Word lays it out.
pub(in crate::import) fn document(body: &str) -> File {
    let relation = |kind: &str, target: &str| {
        format!("<Relationship Id=\"{kind}\" Type=\"http://x/{kind}\" Target=\"{target}\"/>")
    };
    let relations = ["styles", "numbering", "footnotes", "endnotes"]
        .map(|kind| relation(kind, &format!("{kind}.xml")))
        .concat();
    let main = format!("<w:document xmlns:w=\"w\"><w:body>{body}<w:sectPr/></w:body></w:document>");
    archive(&[
        (
            "_rels/.rels",
            &format!(
                "<Relationships>{}</Relationships>",
                relation("officeDocument", "word/document.xml")
            ),
        ),
        (
            "word/_rels/document.xml.rels",
            &format!("<Relationships>{relations}</Relationships>"),
        ),
        ("word/document.xml", &main),
        ("word/styles.xml", STYLES),
        ("word/numbering.xml", NUMBERING),
        ("word/footnotes.xml", FOOTNOTES),
        ("word/endnotes.xml", ENDNOTES),
        ("docProps/core.xml", CORE),
    ])
}

fn source(body: &str) -> Source {
    read(document(body)).unwrap()
}

/// A paragraph of the style `style` with `runs`.
fn styled(style: &str, runs: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>{runs}</w:p>")
}

/// A run.
fn run(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn plain(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// The pieces, one on a line: a letter for each mark before the letters that have it.
fn shown(source: &Source) -> String {
    let line = |line: &super::super::source::Line| {
        let mut text = String::new();
        let mut marks: &[Mark] = &[];
        for styled in line {
            if styled.marks != marks {
                marks = &styled.marks;
                let letters = marks.iter().map(|mark| match mark {
                    Mark::Strong => 'b',
                    Mark::Emphasis => 'i',
                    Mark::Underline => 'u',
                    Mark::Strike => 's',
                });
                text.push('{');
                text.extend(letters);
                text.push('}');
            }
            match &styled.glyph {
                Glyph::Char(c) => text.push(*c),
                Glyph::Footnote(words) => {
                    let words = words.0.iter().map(|run| run.text.as_str());
                    text.push_str(&format!("[^{}]", words.collect::<String>().trim()));
                }
                other => panic!("{other:?}"),
            }
        }
        text
    };
    let piece = |piece: &Piece| match piece {
        Piece::Heading(level, lines) => format!("#{level} {}", lines.join(" / ")),
        Piece::Title(lines) => format!("title {}", lines.join(" / ")),
        Piece::Text(text) => {
            let look = match (text.look, text.align) {
                (_, Some(Align::Center)) => "center ",
                (_, Some(Align::Right)) => "right ",
                (Look::Verse, _) => "verse ",
                (Look::Flush, _) => "flush ",
                (Look::Prose, None) => "",
            };
            let lines: Vec<_> = text.lines.iter().map(line).collect();
            format!("{look}{}", lines.join(" / "))
        }
        Piece::Break => "---".to_owned(),
        Piece::Blank => "blank".to_owned(),
        Piece::PageBreak => "page".to_owned(),
        Piece::Block(_) => unreachable!("Word has none"),
    };
    source
        .pieces
        .iter()
        .map(piece)
        .collect::<Vec<_>>()
        .join("\n")
}

fn notices(source: &Source) -> Vec<(Notice, usize)> {
    source.notices.iter().collect()
}

#[test]
fn styles_tell_the_title_the_headings_and_the_text() {
    let body = [
        styled("Titolo", &run("Il lago")),
        styled(
            "Titolo1",
            &format!("{}<w:r><w:br/></w:r>{}", run("Capitolo 1"), run("L’alba")),
        ),
        plain("Era  notte."),
        "<w:p/>".to_owned(),
        styled("Verse", &run("Un verso")),
        "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t>* * *</w:t></w:r></w:p>".to_owned(),
        "<w:p><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:r><w:t>Due</w:t></w:r></w:p>".to_owned(),
        "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\"/></w:pBdr></w:pPr></w:p>".to_owned(),
        styled("Linea", ""),
    ];
    let source = source(&body.concat());
    assert_eq!(
        shown(&source),
        "title Il lago\n#1 Capitolo 1 / L’alba\nEra  notte.\nblank\nverse Un verso\n\
         center * * *\n#1 Due\n---\n---"
    );
    assert_eq!(source.author.as_deref(), Some("Ada & Bo"));
    assert_eq!(notices(&source), []);
}

#[test]
fn letters_keep_their_marks() {
    let run = |properties: &str, text: &str| {
        format!("<w:r><w:rPr>{properties}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
    };
    let body = [
        run("<w:b/>", "uno"),
        run("<w:i/><w:u w:val=\"single\"/>", "due"),
        run("<w:strike/><w:b w:val=\"false\"/>", "tre"),
        run("<w:u w:val=\"none\"/>", "quattro"),
        run("<w:vanish/>", "nascosto"),
        run("<w:vertAlign w:val=\"superscript\"/>", "o"),
        "<w:r><w:tab/><w:t>a</w:t><w:noBreakHyphen/><w:t>b&#xAD;c</w:t><w:softHyphen/><w:sym w:font=\"Symbol\" w:char=\"F0A7\"/><w:sym w:font=\"x\" w:char=\"2020\"/></w:r>".to_owned(),
    ];
    let source = source(&format!("<w:p>{}</w:p>", body.concat()));
    assert_eq!(shown(&source), "{b}uno{iu}due{s}tre{}quattroo a\u{2011}bc†");
    assert_eq!(
        notices(&source),
        [
            (Notice::RaisedLetters, 1),
            (Notice::HiddenText, 1),
            (Notice::Symbols, 1)
        ]
    );
}

#[test]
fn page_breaks_come_from_breaks_paragraphs_and_sections() {
    let body = [
        format!("<w:p>{}<w:r><w:br w:type=\"page\"/></w:r>{}</w:p>", run("uno"), run("due")),
        "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".to_owned(),
        format!("<w:p><w:pPr><w:pageBreakBefore/></w:pPr>{}</w:p>", run("tre")),
        format!("<w:p><w:pPr><w:sectPr/></w:pPr>{}</w:p>", run("quattro")),
        "<w:p><w:pPr><w:sectPr><w:type w:val=\"continuous\"/></w:sectPr></w:pPr><w:r><w:lastRenderedPageBreak/><w:t>cinque</w:t></w:r></w:p>".to_owned(),
    ];
    assert_eq!(
        shown(&source(&body.concat())),
        "uno\npage\ndue\npage\npage\ntre\nquattro\npage\ncinque"
    );
}

#[test]
fn numbers_and_bullets_become_text() {
    let item = |text: &str| {
        format!("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr>{}</w:p>", run(text))
    };
    let body = [
        styled("Auto", &run("L’alba")),
        item("uno"),
        item("due"),
        styled("Auto", ""),
    ];
    let source = source(&body.concat());
    assert_eq!(
        shown(&source),
        "#2 Capitolo 1 / L’alba\n1) uno\n2) due\n#2 Capitolo 2"
    );
    assert_eq!(notices(&source), [(Notice::Lists, 1)]);
}

#[test]
fn notes_go_where_they_are_referred_to() {
    let note = "<w:r><w:footnoteReference w:id=\"1\"/></w:r>";
    let end = "<w:r><w:endnoteReference w:id=\"1\"/></w:r>";
    let missing = "<w:r><w:footnoteReference w:id=\"9\"/></w:r>";
    let body = [
        styled("Titolo1", &format!("{}{note}", run("Uno"))),
        format!(
            "<w:p>{}{note}{}{end}{missing}</w:p>",
            run("Era"),
            run(" notte")
        ),
    ];
    let source = source(&body.concat());
    assert_eq!(
        shown(&source),
        "#1 Uno\nUna {i}nota\nEra[^Una nota] notte[^In fondo]"
    );
    assert_eq!(
        notices(&source),
        [(Notice::Endnotes, 1), (Notice::TitleNotes, 1)]
    );
}

#[test]
fn tracked_changes_are_taken_as_accepted() {
    let body = format!(
        "<w:p>{}<w:del><w:r><w:delText>vecchio</w:delText></w:r></w:del><w:ins>{}</w:ins></w:p>\
         <w:p><w:del><w:r><w:delText>via</w:delText></w:r></w:del></w:p>\
         <w:moveFrom>{}</w:moveFrom>",
        run("Il "),
        run("nuovo"),
        plain("altrove")
    );
    let source = source(&body);
    assert_eq!(shown(&source), "Il nuovo");
    assert_eq!(notices(&source), [(Notice::TrackedChanges, 3)]);
}

#[test]
fn links_keep_their_words_and_a_list_of_contents_is_left_out() {
    let field = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let instruction = |text: &str| format!("<w:r><w:instrText>{text}</w:instrText></w:r>");
    let toc = format!(
        "{}{}{}{}",
        field("begin"),
        instruction(" TOC \\o &quot;1-3&quot; "),
        field("separate"),
        run("Uno 3")
    );
    let linked = "<w:r><w:rPr><w:u w:val=\"single\"/></w:rPr><w:t>qui</w:t></w:r>";
    let body = [
        styled("Sommario1", &toc),
        styled("Sommario1", &run("Due 9")),
        format!("<w:p>{}</w:p>", field("end")),
        format!(
            "<w:p>{}<w:hyperlink w:id=\"rId9\">{linked}</w:hyperlink></w:p>",
            run("Vedi ")
        ),
        format!(
            "<w:p>{}{}{}{linked}{}</w:p>",
            field("begin"),
            instruction("HYPERLINK &quot;http://x&quot;"),
            field("separate"),
            field("end")
        ),
        // One that never ends its instruction hides nothing after its paragraph.
        format!("<w:p>{}{}</w:p>", field("begin"), instruction("PAGE")),
        plain("Dopo"),
    ];
    let source = source(&body.concat());
    assert_eq!(shown(&source), "Vedi qui\nqui\nDopo");
    assert_eq!(
        notices(&source),
        [(Notice::Links, 2), (Notice::Contents, 1)]
    );
}

#[test]
fn a_list_of_contents_that_never_ends_hides_no_text() {
    let open = "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/><w:instrText>TOC</w:instrText>\
         <w:fldChar w:fldCharType=\"separate\"/><w:t>Uno 3</w:t></w:r></w:p>";
    let with_heading = format!("{open}{}{}", styled("Titolo1", &run("Uno")), plain("Testo"));
    assert_eq!(shown(&source(&with_heading)), "#1 Uno\nTesto");
    let without = format!("{open}{}", plain("Testo"));
    assert!(matches!(
        read(document(&without)),
        Err(ImportError::Damaged)
    ));
}

#[test]
fn tables_become_paragraphs_and_frames_disappear() {
    let cell = |inside: &str| format!("<w:tc>{inside}</w:tc>");
    let body = format!(
        "<w:tbl><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl><w:tbl><w:tr>{}</w:tr></w:tbl>",
        cell(&plain("a")),
        cell(&format!("{}{}", plain("b"), plain("c"))),
        cell("<w:p/>"),
        cell(&plain("d")),
        cell(&format!(
            "{}{}",
            styled("Titolo1", &run("Uno")),
            plain("Testo")
        )),
    );
    let source = source(&body);
    assert_eq!(shown(&source), "flush a | b c\nflush d\n#1 Uno\nTesto");
    assert_eq!(notices(&source), [(Notice::Tables, 1)]);
}

#[test]
fn pictures_are_counted_and_the_text_of_boxes_kept() {
    let text_box = format!("<w:txbxContent>{}</w:txbxContent>", plain("nel riquadro"));
    let body = format!(
        "<w:p><w:r><w:drawing><a:blip/></w:drawing></w:r></w:p>\
         <w:p>{}<w:r><mc:AlternateContent><mc:Choice><w:drawing>{text_box}</w:drawing></mc:Choice>\
         <mc:Fallback><w:pict>{text_box}</w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>\
         <w:p><w:r><w:pict><v:rect o:hr=\"t\"/></w:pict></w:r></w:p>\
         <w:p><w:r><w:drawing><wp:inline><wp:extent cx=\"5943600\" cy=\"19050\"/></wp:inline></w:drawing></w:r></w:p>\
         <w:p><w:r><w:commentReference w:id=\"0\"/></w:r><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>",
        run("Testo")
    );
    let source = source(&body);
    assert_eq!(shown(&source), "Testo\nnel riquadro\n---\n---");
    assert_eq!(
        notices(&source),
        [
            (Notice::Pictures, 1),
            (Notice::Comments, 1),
            (Notice::Formulas, 1)
        ]
    );
}

#[test]
fn hostile_and_foreign_files_are_refused() {
    let error = |file: File| read(file).unwrap_err();
    let file = |bytes: &[u8]| {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(bytes).unwrap();
        file.rewind().unwrap();
        file
    };
    let old = [
        &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1][..],
        &[0; 632],
    ]
    .concat();
    assert!(matches!(error(file(&old)), ImportError::OldFormat));
    let name = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes);
    let protected: Vec<u8> = old.iter().copied().chain(name).collect();
    assert!(matches!(error(file(&protected)), ImportError::Protected));
    for bytes in [
        &b""[..],
        b"PK",
        b"PK\x03\x04 not an archive",
        b"{\\rtf1 hello}",
    ] {
        assert!(matches!(error(file(bytes)), ImportError::Damaged));
    }
    // An archive of something else, and one that names a part outside itself.
    assert!(matches!(
        error(archive(&[("mimetype", "x")])),
        ImportError::Damaged
    ));
    let outside = "<Relationships><Relationship Type=\"x/officeDocument\" Target=\"../../etc/passwd\"/></Relationships>";
    assert!(matches!(
        error(archive(&[("_rels/.rels", outside)])),
        ImportError::Damaged
    ));
    let bomb =
        "<!DOCTYPE d [<!ENTITY a \"aaaaaaaa\">]><d><body><p><r><t>&a;</t></r></p></body></d>";
    assert!(matches!(
        error(archive(&[("word/document.xml", bomb)])),
        ImportError::Damaged
    ));
    let deep = format!(
        "{}{}",
        "<w:tbl><w:tr><w:tc>".repeat(500),
        "</w:tc></w:tr></w:tbl>".repeat(500)
    );
    assert!(matches!(error(document(&deep)), ImportError::TooLarge));
    assert!(matches!(error(document("<w:p>")), ImportError::Damaged));
}

#[test]
fn a_small_archive_with_a_huge_text_is_refused() {
    let words = "a".repeat(1 << 20);
    let body = plain(&words).repeat(13);
    let file = document(&body);
    assert!(file.metadata().unwrap().len() < 1 << 20);
    assert!(matches!(read(file), Err(ImportError::TooLarge)));
}

#[test]
fn an_archive_with_a_damaged_part_is_refused() {
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    writer.start_file("word/document.xml", stored).unwrap();
    writer
        .write_all(b"<d><body><p><r><t>Era notte</t></r></p></body></d>")
        .unwrap();
    let mut bytes = writer.finish().unwrap().into_inner();
    let at = bytes.windows(5).position(|part| part == b"notte").unwrap();
    bytes[at] = b'l';
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(&bytes).unwrap();
    file.rewind().unwrap();
    assert!(matches!(read(file), Err(ImportError::Damaged)));
}
