//! The voice, away from the thread of GTK: the speech service can take seconds to start.
//!
//! [`Voice::next`] blocks, so it runs on a worker, which hands the voice back with each
//! piece of news. The page gives the texts through a channel, and closes it to stop.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Duration;

use stesura_core::speech::{voice_for, Speaker, SpeechError, Spoken};
use stesura_core::storage::SpeechSettings;

/// How long a text or the end can wait while the voice is listened to.
const LISTEN: Duration = Duration::from_millis(50);

/// What the voice tells the page. It reads the texts in the order they were given.
pub(super) enum News {
    /// The voice speaks the language of the book and can begin.
    Ready,
    /// There is no such voice, or no voice at all.
    NoVoice,
    /// It began the first of the texts that have not ended.
    Began,
    /// It ended that text.
    Ended,
    /// Something else on the computer stopped the voice.
    Cancelled,
    Failed(SpeechError),
    /// The page closed the channel. The voice is silent.
    Closed,
}

/// The voice that reads one time.
pub(super) struct Voice {
    language: String,
    settings: SpeechSettings,
    texts: Receiver<String>,
    speaker: Option<Speaker>,
    /// The numbers the service gave to the texts that have not ended.
    numbers: VecDeque<u64>,
    /// Closes when the voice is silent.
    _silent: Sender<()>,
}

impl Voice {
    pub(super) fn new(
        language: String,
        settings: SpeechSettings,
        texts: Receiver<String>,
        silent: Sender<()>,
    ) -> Self {
        Self {
            language,
            settings,
            texts,
            speaker: None,
            numbers: VecDeque::new(),
            _silent: silent,
        }
    }

    /// Waits for the next piece of news and speaks the texts that come meanwhile. After
    /// anything but `Ready`, `Began` and `Ended` there is no more.
    pub(super) fn next(&mut self) -> News {
        let news = match self.speaker.take() {
            None => self.begin(),
            Some(mut speaker) => {
                let news = self.follow(&mut speaker);
                self.speaker = Some(speaker);
                news
            }
        };
        match news {
            Ok(news) => news,
            Err(SpeechError::Unavailable) => News::NoVoice,
            Err(error) => News::Failed(error),
        }
    }

    fn begin(&mut self) -> Result<News, SpeechError> {
        let mut speaker = Speaker::connect()?;
        let voices = speaker.voices(Some(&self.language))?;
        let Some(voice) = voice_for(&voices, &self.language, self.settings.voice.as_ref()) else {
            return Ok(News::NoVoice);
        };
        speaker.set_voice(voice, self.settings.speed)?;
        self.speaker = Some(speaker);
        Ok(News::Ready)
    }

    fn follow(&mut self, speaker: &mut Speaker) -> Result<News, SpeechError> {
        // Between two looks at the channel the voice has one turn to tell something.
        loop {
            match self.texts.try_recv() {
                Ok(text) => {
                    self.numbers.push_back(speaker.say(&text)?);
                    continue;
                }
                Err(TryRecvError::Disconnected) => {
                    speaker.stop()?;
                    return Ok(News::Closed);
                }
                Err(TryRecvError::Empty) => {}
            }
            let is_first = |number| self.numbers.front() == Some(&number);
            match speaker.listen(LISTEN)? {
                Some(Spoken::Began(number)) if is_first(number) => return Ok(News::Began),
                Some(Spoken::Ended(number)) if is_first(number) => {
                    self.numbers.pop_front();
                    return Ok(News::Ended);
                }
                Some(Spoken::Cancelled(_)) => return Ok(News::Cancelled),
                Some(Spoken::Began(_) | Spoken::Ended(_)) | None => {}
            }
        }
    }
}
