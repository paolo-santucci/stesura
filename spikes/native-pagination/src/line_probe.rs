//! Native Pango line layout + Rust page placement. Layout-only, not an editor.
use gtk::{pango, prelude::*};
use stesura_pagination_spike::line_pages::{facing_position, pack, Line};

pub(crate) fn shape(layout: &pango::Layout, text: &str) -> Vec<Line> {
    layout.set_text(text);
    let shaped = layout.lines_readonly();
    let mut lines = Vec::with_capacity(shaped.len());
    for (index, line) in shaped.iter().enumerate() {
        let start = usize::try_from(line.start_index()).unwrap();
        // Own any paragraph separator in the preceding source range.
        let end = shaped.get(index + 1)
            .map_or(text.len(), |next| usize::try_from(next.start_index()).unwrap());
        assert!(text.is_char_boundary(start) && text.is_char_boundary(end));
        let (_, logical) = line.pixel_extents();
        lines.push(Line { source: start..end, height: logical.height().max(1) });
    }
    lines
}

pub fn probe() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    let view = gtk::TextView::new();
    let layout = view.create_pango_layout(None);
    let mut font = pango::FontDescription::from_string("Serif");
    font.set_absolute_size(18.0 * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    layout.set_width(300 * pango::SCALE);
    layout.set_wrap(pango::WrapMode::WordChar);

    // One long paragraph, combining marks, emoji, RTL text, blank paragraph,
    // a final newline and a zero-length caret line.
    let original = "È e\u{301} 🌱 العربية עברית ".repeat(100) + "\n\nFine.\n";
    for text in [original.clone(), original.replacen("Fine.", "Fine! Una modifica.", 1)] {
        let lines = shape(&layout, &text);
        let pages = pack(&lines, text.len(), 140)?;
        let rebuilt: String = pages.iter().map(|line| &text[line.source.clone()]).collect();
        assert_eq!(rebuilt, text);
        assert!(pages.last().unwrap().page > 1);
        assert!(pages.iter().all(|line| line.y + line.height <= 140));
        // At least one break occurs inside the first logical paragraph.
        let newline = text.find('\n').unwrap();
        assert!(pages.windows(2).any(|pair| pair[0].page != pair[1].page && pair[1].source.start < newline));
        for line in &pages {
            let (row, column) = facing_position(line.page);
            assert!(column <= 1);
            assert!(row <= line.page);
        }
        println!("line layout: {} bytes, {} lines, {} pages; exact source coverage; long paragraph split; facing placements OK",
            text.len(), lines.len(), pages.last().unwrap().page + 1);
    }
    Ok(())
}
