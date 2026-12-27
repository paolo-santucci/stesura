//! The numbers and bullets Word puts before a paragraph and does not store in its text.

use super::super::ImportError;
use super::xml::{for_each_child, Element};
use std::collections::{HashMap, HashSet};
use std::io::BufRead;

const LEVELS: usize = 9;

#[derive(Clone, Debug)]
struct Level {
    /// How the number is written: `decimal`, `bullet` and so on.
    format: String,
    /// The text of the marker, with `%1` for the number of the first level.
    text: String,
    start: u32,
}

#[derive(Debug, Default)]
pub(super) struct Numbering {
    lists: HashMap<String, Vec<Option<Level>>>,
    /// Which list each number of a paragraph stands for, and the levels it starts again
    /// with their first number.
    numbers: HashMap<String, (String, Vec<(usize, u32)>)>,
    /// The last number of each level of each list.
    counts: HashMap<String, [u32; LEVELS]>,
    /// The lists that were used.
    used: HashSet<String>,
}

impl Numbering {
    pub(super) fn read(part: impl BufRead) -> Result<Self, ImportError> {
        let mut read = Self::default();
        for_each_child(part, None, |element| {
            let value = |name| {
                element
                    .child(name)
                    .and_then(Element::val)
                    .map(str::to_owned)
            };
            match element.name.as_str() {
                "abstractNum" => {
                    let id = element.attribute("abstractNumId").unwrap_or_default();
                    read.lists.insert(id.to_owned(), levels(&element));
                }
                "num" => {
                    let id = element.attribute("numId").unwrap_or_default();
                    let list = value("abstractNumId").unwrap_or_default();
                    read.numbers
                        .insert(id.to_owned(), (list, restarts(&element)));
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(read)
    }

    /// The marker of the next paragraph with the properties `numPr`; `None` when it is
    /// in no list. `true` with it for the first paragraph of a list.
    pub(super) fn next(&mut self, properties: &Element) -> Option<(String, bool)> {
        let value = |name| properties.child(name).and_then(Element::val);
        let number = value("numId").filter(|id| *id != "0")?;
        let (list, restarts) = self.numbers.get(number)?;
        let levels = self.lists.get(list)?;
        let at: usize = value("ilvl")
            .and_then(|level| level.parse().ok())
            .unwrap_or(0);
        let level = levels.get(at)?.as_ref()?;
        let is_new = self.used.insert(number.to_owned());
        if level.format == "none" {
            return Some((String::new(), is_new));
        }
        if level.format == "bullet" {
            // The bullets of the symbol fonts have no letter.
            let sign = level.text.chars().next();
            let sign = sign.filter(|c| !matches!(c, '\u{E000}'..='\u{F8FF}' | 'o'));
            return Some((format!("{} ", sign.unwrap_or('•')), is_new));
        }
        let start_of = |level: &Option<Level>| level.as_ref().map_or(1, |level| level.start);
        let counts = self.counts.entry(list.clone()).or_default();
        if is_new {
            for (level, start) in restarts {
                counts[*level] = start.saturating_sub(1);
            }
        }
        counts[at] = if counts[at] == 0 {
            level.start
        } else {
            counts[at].saturating_add(1)
        };
        // The levels below start again.
        counts[at + 1..].fill(0);
        let mut text = level.text.clone();
        for (index, count) in counts.iter().enumerate().take(at + 1) {
            let of_level = levels.get(index).unwrap_or(&None);
            let count = if *count == 0 {
                start_of(of_level)
            } else {
                *count
            };
            let format = of_level
                .as_ref()
                .map_or("decimal", |level| level.format.as_str());
            text = text.replace(&format!("%{}", index + 1), &written(count, format));
        }
        Some((format!("{text} "), is_new))
    }
}

/// The levels a use of a list counts from the start again.
fn restarts(number: &Element) -> Vec<(usize, u32)> {
    let overrides = number.elements().filter(|e| e.name == "lvlOverride");
    let restart = |element: &Element| {
        let level = element.attribute("ilvl")?.parse().ok()?;
        let start = element.child("startOverride")?.val()?.parse().ok()?;
        (level < LEVELS).then_some((level, start))
    };
    overrides.filter_map(restart).collect()
}

fn levels(list: &Element) -> Vec<Option<Level>> {
    let mut levels = vec![None; LEVELS];
    for element in list.elements().filter(|element| element.name == "lvl") {
        let value = |name| element.child(name).and_then(Element::val);
        let at = element
            .attribute("ilvl")
            .and_then(|level| level.parse::<usize>().ok());
        if let Some(level) = at.and_then(|at| levels.get_mut(at)) {
            *level = Some(Level {
                format: value("numFmt").unwrap_or("decimal").to_owned(),
                text: value("lvlText").unwrap_or_default().to_owned(),
                start: value("start")
                    .and_then(|start| start.parse().ok())
                    .unwrap_or(1),
            });
        }
    }
    levels
}

/// `number` in one of the formats of Word; one that is not known is written in digits.
fn written(number: u32, format: &str) -> String {
    let letter = |first: u8| {
        // a to z, then aa to zz, as Word counts.
        let index = number.saturating_sub(1);
        let sign = char::from(first + u8::try_from(index % 26).unwrap_or(0));
        let times = usize::try_from(index / 26 + 1).unwrap_or(1).min(8);
        sign.to_string().repeat(times)
    };
    match format {
        "lowerLetter" => letter(b'a'),
        "upperLetter" => letter(b'A'),
        "lowerRoman" => roman(number).to_lowercase(),
        "upperRoman" => roman(number),
        _ => number.to_string(),
    }
}

fn roman(number: u32) -> String {
    if number > 3999 {
        return number.to_string();
    }
    let steps = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut rest = number;
    let mut text = String::new();
    for (step, letters) in steps {
        while rest >= step {
            text.push_str(letters);
            rest -= step;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const PART: &str = r#"<numbering>
        <abstractNum abstractNumId="7">
            <lvl ilvl="0"><start val="1"/><numFmt val="decimal"/><lvlText val="%1."/></lvl>
            <lvl ilvl="1"><start val="1"/><numFmt val="lowerRoman"/><lvlText val="%1.%2)"/></lvl>
        </abstractNum>
        <abstractNum abstractNumId="8"><lvl ilvl="0"><numFmt val="bullet"/><lvlText val="–"/></lvl>
            <lvl ilvl="1"><numFmt val="bullet"/><lvlText val="&#xF0B7;"/></lvl></abstractNum>
        <num numId="1"><abstractNumId val="7"/></num>
        <num numId="3"><abstractNumId val="7"/><lvlOverride ilvl="0"><startOverride val="1"/></lvlOverride></num>
        <num numId="2"><abstractNumId val="8"/></num>
    </numbering>"#;

    #[test]
    fn markers_count_up_and_start_again_below() {
        let mut numbering = Numbering::read(PART.as_bytes()).unwrap();
        let mut next = |number: &str, level: &str| {
            let xml =
                format!("<d><numPr><ilvl val=\"{level}\"/><numId val=\"{number}\"/></numPr></d>");
            let mut found = None;
            for_each_child(xml.as_bytes(), None, |element| {
                found = numbering.next(&element);
                Ok(())
            })
            .unwrap();
            found.map(|(marker, _)| marker)
        };
        let markers: Vec<_> = [("1", "0"), ("1", "1"), ("1", "1"), ("1", "0"), ("1", "1")]
            .iter()
            .map(|(number, level)| next(number, level).unwrap())
            .collect();
        assert_eq!(markers, ["1. ", "1.i) ", "1.ii) ", "2. ", "2.i) "]);
        // Another use of the same list goes on, unless it says where it starts.
        assert_eq!(next("3", "0").as_deref(), Some("1. "));
        assert_eq!(next("3", "0").as_deref(), Some("2. "));
        assert_eq!(next("2", "0").as_deref(), Some("– "));
        assert_eq!(next("2", "1").as_deref(), Some("• "));
        for (number, level) in [("0", "0"), ("9", "0"), ("1", "5"), ("1", "99")] {
            assert_eq!(next(number, level), None);
        }
    }

    #[test]
    fn numbers_are_written_as_word_does() {
        assert_eq!(written(28, "lowerLetter"), "bb");
        assert_eq!(written(1994, "upperRoman"), "MCMXCIV");
        assert_eq!(written(4, "ordinal"), "4");
    }
}
