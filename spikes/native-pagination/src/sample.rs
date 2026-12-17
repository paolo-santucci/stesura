const PASSAGE: &str = "Elisa arrivò al ponte prima dell'alba. Il fiume era gonfio, e sulle rive gli alberi avevano ancora il colore della notte. Si fermò per ascoltare. Non c'era nessuno, eppure ogni cosa sembrava aspettare il suo ritorno. «Sono qui», disse piano. Poi riprese a camminare, senza sapere che cosa avrebbe trovato dall'altra parte.";

pub fn manuscript(large: bool) -> String {
    let mut text = String::new();
    let mut words = 0;
    let mut i = 0;
    while if large { words < 150_000 } else { i < 24 } {
        i += 1;
        let paragraph = format!("{i}. {PASSAGE}");
        words += paragraph.split_whitespace().count();
        text.push_str(&paragraph);
        text.push_str("\n\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_fixture_has_at_least_150k_words() {
        assert!(manuscript(true).split_whitespace().count() >= 150_000);
    }
}
