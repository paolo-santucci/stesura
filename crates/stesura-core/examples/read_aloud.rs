//! Says a few sentences with a voice of this computer, to try the speech service:
//!
//!     cargo run -p stesura-core --features read-aloud --example read_aloud -- it "Ciao." "Due."

use std::time::Duration;
use stesura_core::speech::{voice_for, Speaker, SpeechError, Speed, Spoken};

fn main() -> Result<(), SpeechError> {
    let mut words = std::env::args().skip(1);
    let language = words.next().unwrap_or_else(|| "en".to_owned());
    let mut speaker = Speaker::connect()?;
    println!("{} voices", speaker.voices(None)?.len());
    let voices = speaker.voices(Some(&language))?;
    let Some(voice) = voice_for(&voices, &language, None) else {
        println!("no voice for {language}");
        return Ok(());
    };
    println!("{voice:?}");
    speaker.set_voice(voice, Speed::Normal)?;
    let mut left = 0;
    for text in words {
        println!("{} {text}", speaker.say(&text)?);
        left += 1;
    }
    while left > 0 {
        let Some(spoken) = speaker.listen(Duration::from_secs(20))? else {
            println!("no news");
            break;
        };
        println!("{spoken:?}");
        left -= usize::from(!matches!(spoken, Spoken::Began(_)));
    }
    Ok(())
}
