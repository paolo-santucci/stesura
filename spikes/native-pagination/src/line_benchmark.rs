//! Long-document line metadata benchmark, excluding painting and GTK widgets.
use gtk::{pango, prelude::*};
use std::{collections::HashMap, time::Instant};
use stesura_pagination_spike::{incremental::Plan, line_pages::Line, sample};

const WIDTH: i32 = 592;
const BODY: i32 = 680;

fn measure(
    layout: &pango::Layout,
    text: &str,
    cache: &mut HashMap<String, Vec<Line>>,
) -> (Vec<Line>, usize) {
    let mut next_cache = HashMap::new();
    let mut all = Vec::new();
    let mut offset = 0;
    let mut misses = 0;
    for part in text.split_inclusive('\n').chain((text.is_empty() || text.ends_with('\n')).then_some("")) {
        if !next_cache.contains_key(part) {
            let local = if let Some(lines) = cache.get(part) {
                lines.clone()
            } else {
                misses += 1;
                let mut lines = crate::line_probe::shape(layout, part.strip_suffix('\n').unwrap_or(part));
                let last = lines.last_mut().expect("Pango shapes empty text to one line");
                last.source.end = part.len();
                last.height += 8;
                lines
            };
            next_cache.insert(part.to_owned(), local);
        }
        all.extend(next_cache[part].iter().map(|line| Line {
            source: (offset + line.source.start)..(offset + line.source.end),
            height: line.height,
        }));
        offset += part.len();
    }
    *cache = next_cache;
    (all, misses)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    let view = gtk::TextView::new();
    let layout = view.create_pango_layout(None);
    let mut font = pango::FontDescription::from_string("Serif");
    font.set_absolute_size(18.0 * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    layout.set_width(WIDTH * pango::SCALE);
    layout.set_wrap(pango::WrapMode::WordChar);
    let text = sample::manuscript(true);
    let mut cache = HashMap::new();
    let start = Instant::now();
    let (lines, misses) = measure(&layout, &text, &mut cache);
    let baseline = Plan::full(&lines, text.len(), BODY)?;
    println!("line benchmark: {} words; {} lines; {} pages; {} cold misses; {:.2} ms cold",
        text.split_whitespace().count(), lines.len(), baseline.placements.last().unwrap().page+1,
        misses, start.elapsed().as_secs_f64()*1000.0);

    let start = Instant::now();
    let (unchanged, warm_misses) = measure(&layout, &text, &mut cache);
    let warm = baseline.reflow(&unchanged, text.len(), BODY)?;
    assert_eq!(warm_misses, 0);
    assert_eq!(warm.placements, baseline.placements);
    println!("line benchmark: {:.2} ms warm; {} reused prefix", start.elapsed().as_secs_f64()*1000.0, warm.stats.prefix);

    let paragraph_starts: Vec<_> = text.match_indices("\n\n").map(|(i,_)| i+2)
        .filter(|&i| i < text.len()).collect();
    for (name, offset) in [("start",0),("middle",paragraph_starts[paragraph_starts.len()/2]),("end",*paragraph_starts.last().unwrap())] {
        let mut edited = text.clone();
        let end = offset + edited[offset..].find('\n').unwrap_or(edited.len()-offset);
        edited.insert_str(end, &" È una prova. 🌱".repeat(40));

        let mut edit_cache = cache.clone();
        let start = Instant::now();
        let (changed, misses) = measure(&layout, &edited, &mut edit_cache);
        let incremental = baseline.reflow(&changed, edited.len(), BODY)?;
        let elapsed = start.elapsed().as_secs_f64()*1000.0;
        let (full, _) = measure(&layout, &edited, &mut HashMap::new());
        assert_eq!(changed, full);
        assert_eq!(incremental.placements, Plan::full(&full, edited.len(), BODY)?.placements);
        assert_eq!(misses, 1);
        let rebuilt: String = incremental.placements.iter().map(|p| &edited[p.source.clone()]).collect();
        assert_eq!(rebuilt, edited);
        println!("line benchmark {name}: {elapsed:.2} ms; {misses} cache miss; prefix={} recomputed={} stable suffix={}; exact full-plan equivalence",
            incremental.stats.prefix, incremental.stats.recomputed, incremental.stats.suffix);
    }
    Ok(())
}
