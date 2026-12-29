//! Says a few sentences with a voice of this computer, to try the speech service:
//!
//!     cargo run -p stesura-core --features read-aloud --example read_aloud -- it "Ciao." "Due."

#[cfg(feature = "read-aloud")]
use stesura_core::speech::{voice_for, Speaker, SpeechError, Speed, Spoken};

// The manifest cannot ask for the feature: the development image reads the manifests
// without the files they name.
#[cfg(not(feature = "read-aloud"))]
fn main() {
    eprintln!("this example needs --features read-aloud");
}

#[cfg(feature = "read-aloud")]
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
        let Some(spoken) = speaker.listen(std::time::Duration::from_secs(20))? else {
            println!("no news");
            break;
        };
        println!("{spoken:?}");
        left -= usize::from(!matches!(spoken, Spoken::Began(_)));
    }
    Ok(())
}
