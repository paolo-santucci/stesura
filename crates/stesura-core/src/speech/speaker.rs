//! A conversation with Speech Dispatcher, in its own protocol (SSIP).
//!
//! Every line ends with CR LF. An answer is any number of lines `NNN-text` and one last
//! `NNN text`, where 1xx and 2xx are good news and 3xx to 5xx are not. What becomes of a
//! text is told later, between two answers, by a line with the number of the text, one
//! with that of the client and `7NN WORD`.

use super::{socket, Speed, Voice};
use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// How long an answer may take: a voice can be loaded meanwhile.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);
/// The longest wait for more bytes in one read.
const READ_SLICE: Duration = Duration::from_millis(50);
/// More than this without the end of a line is not the protocol.
const MAX_LINE: usize = 1 << 20;

/// Why nothing is read aloud.
#[derive(Debug)]
pub enum SpeechError {
    /// The computer has no speech service, or it cannot be reached from here.
    Unavailable,
    /// The connection failed.
    Connection(io::Error),
    /// The service did not take a command; its own words, for a log.
    Refused(String),
}

impl fmt::Display for SpeechError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("the computer has no speech service"),
            Self::Connection(error) => write!(f, "the speech service went away: {error}"),
            Self::Refused(answer) => write!(f, "the speech service refused a command: {answer}"),
        }
    }
}

impl std::error::Error for SpeechError {}

impl From<io::Error> for SpeechError {
    fn from(error: io::Error) -> Self {
        Self::Connection(error)
    }
}

/// What became of a text given to [`Speaker::say`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spoken {
    Began(u64),
    Ended(u64),
    /// Something stopped it before its end: this program, or another that speaks.
    Cancelled(u64),
}

/// A connection to the speech service. Dropping it ends what it was saying.
#[derive(Debug)]
pub struct Speaker {
    stream: UnixStream,
    /// Bytes read and not yet part of a whole line.
    pending: Vec<u8>,
    /// What was told while an answer was awaited.
    told: VecDeque<Spoken>,
    /// The number of the text the next event is about.
    about: Option<u64>,
}

impl Speaker {
    /// Connects to the service of the author's session. Blocks for as long as the
    /// service takes to start.
    ///
    /// # Errors
    /// Every [`SpeechError`].
    pub fn connect() -> Result<Self, SpeechError> {
        Self::on(socket::connect()?)
    }

    fn on(stream: UnixStream) -> Result<Self, SpeechError> {
        stream.set_read_timeout(Some(READ_SLICE))?;
        stream.set_write_timeout(Some(ANSWER_LIMIT))?;
        let mut speaker = Self {
            stream,
            pending: Vec::new(),
            told: VecDeque::new(),
            about: None,
        };
        speaker.command("SET self CLIENT_NAME stesura:stesura:reader")?;
        // Texts of this priority wait for each other.
        speaker.command("SET self PRIORITY message")?;
        for event in ["BEGIN", "END", "CANCEL"] {
            speaker.command(&format!("SET self NOTIFICATION {event} on"))?;
        }
        Ok(speaker)
    }

    /// The voices of every program the service has, or only those that may speak
    /// `language`. A program that cannot list its voices has none here.
    ///
    /// # Errors
    /// [`SpeechError::Connection`]; [`SpeechError::Refused`] when the service has no
    /// program at all.
    pub fn voices(&mut self, language: Option<&str>) -> Result<Vec<Voice>, SpeechError> {
        let modules = self.command("LIST OUTPUT_MODULES")?;
        let mut voices = Vec::new();
        for module in modules {
            let listed = self
                .command(&format!("SET self OUTPUT_MODULE {module}"))
                .and_then(|_| self.voice_lines(language));
            match listed {
                Ok(lines) => voices.extend(lines.iter().filter_map(|line| voice(&module, line))),
                Err(SpeechError::Refused(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(voices)
    }

    /// The lines of the voices of the program in use. An older service does not take a
    /// language there and is asked for all of them.
    fn voice_lines(&mut self, language: Option<&str>) -> Result<Vec<String>, SpeechError> {
        let short = language.and_then(|tag| tag.split(['-', '_']).next());
        if let Some(short) = short.filter(|short| is_word(short)) {
            match self.command(&format!("LIST SYNTHESIS_VOICES {short}")) {
                Ok(lines) if !lines.is_empty() => return Ok(lines),
                Ok(_) | Err(SpeechError::Refused(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.command("LIST SYNTHESIS_VOICES")
    }

    /// Reads with `voice` at `speed` from the next text on.
    ///
    /// # Errors
    /// [`SpeechError::Connection`], and [`SpeechError::Refused`] when the voice is gone.
    pub fn set_voice(&mut self, voice: &Voice, speed: Speed) -> Result<(), SpeechError> {
        let words = [&voice.module, &voice.language];
        if !words.iter().all(|word| is_word(word)) || voice.name.contains(['\r', '\n']) {
            return Err(SpeechError::Refused("not the name of a voice".to_owned()));
        }
        self.command(&format!("SET self OUTPUT_MODULE {}", voice.module))?;
        self.command(&format!("SET self LANGUAGE {}", voice.language))?;
        self.command(&format!("SET self SYNTHESIS_VOICE {}", voice.name))?;
        self.command(&format!("SET self RATE {}", speed.rate()))?;
        Ok(())
    }

    /// Queues `text` behind those before it and returns its number, which
    /// [`Speaker::listen`] names.
    ///
    /// # Errors
    /// [`SpeechError::Connection`] and [`SpeechError::Refused`].
    pub fn say(&mut self, text: &str) -> Result<u64, SpeechError> {
        self.command("SPEAK")?;
        let mut data = String::with_capacity(text.len() + 8);
        for line in text.lines() {
            // A line with a full stop alone would end the text.
            if line.starts_with('.') {
                data.push('.');
            }
            data.push_str(line);
            data.push_str("\r\n");
        }
        data.push('.');
        let answer = self.command(&data)?;
        let number = answer.first().and_then(|line| line.parse().ok());
        number.ok_or_else(|| SpeechError::Refused("a text without a number".to_owned()))
    }

    /// Waits up to `limit` for the next news of a text; `None` when there was none.
    ///
    /// # Errors
    /// [`SpeechError::Connection`].
    pub fn listen(&mut self, limit: Duration) -> Result<Option<Spoken>, SpeechError> {
        let limit = Instant::now() + limit;
        while self.told.is_empty() {
            let Some(line) = self.line(limit)? else {
                return Ok(None);
            };
            // Nothing was asked, so a line that is no event answers nothing.
            self.take_event(&line);
        }
        Ok(self.told.pop_front())
    }

    /// Stops the voice and forgets every queued text.
    ///
    /// # Errors
    /// [`SpeechError::Connection`] and [`SpeechError::Refused`].
    pub fn stop(&mut self) -> Result<(), SpeechError> {
        self.command("CANCEL self").map(drop)
    }

    /// Sends `command` and returns the lines of the answer before its last one.
    fn command(&mut self, command: &str) -> Result<Vec<String>, SpeechError> {
        self.stream.write_all(command.as_bytes())?;
        self.stream.write_all(b"\r\n")?;
        let limit = Instant::now() + ANSWER_LIMIT;
        let mut lines = Vec::new();
        loop {
            let line = self
                .line(limit)?
                .ok_or_else(|| SpeechError::Connection(io::Error::from(io::ErrorKind::TimedOut)))?;
            if self.take_event(&line) {
                continue;
            }
            let is_good = line.starts_with(['1', '2']);
            match (line.as_bytes().get(3), line.get(4..)) {
                (Some(b'-'), Some(text)) => lines.push(text.to_owned()),
                (Some(b' '), _) if is_good => return Ok(lines),
                _ => return Err(SpeechError::Refused(line)),
            }
        }
    }

    /// Takes `line` when it tells of a text; `false` for a line of an answer.
    fn take_event(&mut self, line: &str) -> bool {
        if !line.starts_with('7') {
            return false;
        }
        match line.as_bytes().get(3) {
            // The first line has the number of the text, the second that of the client.
            Some(b'-') => {
                let number = line.get(4..).and_then(|number| number.parse().ok());
                self.about = self.about.or(number);
            }
            _ => {
                let number = self.about.take();
                let spoken = number.and_then(|number| match line.get(..3)? {
                    "701" => Some(Spoken::Began(number)),
                    "702" => Some(Spoken::Ended(number)),
                    "703" => Some(Spoken::Cancelled(number)),
                    _ => None,
                });
                self.told.extend(spoken);
            }
        }
        true
    }

    /// The next line without its end; `None` when none came until `limit`.
    fn line(&mut self, limit: Instant) -> Result<Option<String>, SpeechError> {
        let mut bytes = [0; 4096];
        loop {
            if let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.pending.drain(..=end).collect();
                let line = String::from_utf8_lossy(&line);
                return Ok(Some(line.trim_end_matches(['\r', '\n']).to_owned()));
            }
            if self.pending.len() > MAX_LINE {
                return Err(io::Error::from(io::ErrorKind::InvalidData).into());
            }
            match self.stream.read(&mut bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into()),
                Ok(count) => self.pending.extend_from_slice(&bytes[..count]),
                Err(error) => match error.kind() {
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
                        if Instant::now() >= limit {
                            return Ok(None);
                        }
                    }
                    io::ErrorKind::Interrupted => {}
                    _ => return Err(error.into()),
                },
            }
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        // The service ends the texts of a client that says goodbye only when they are
        // done. Nothing can be told to anybody here when it is gone already.
        let _ = self.stream.write_all(b"CANCEL self\r\nQUIT\r\n");
    }
}

/// Whether `text` is one word of a command.
fn is_word(text: &str) -> bool {
    !text.is_empty() && !text.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// The voice of `module` in a line of the list: its name, its language and its variant.
/// The variants of a voice, the same one with another timbre, are left out: `espeak-ng`
/// has a hundred for each of its languages.
fn voice(module: &str, line: &str) -> Option<Voice> {
    let mut fields = line.split('\t');
    let (name, language) = (fields.next()?, fields.next()?);
    let variant = fields.next().unwrap_or("none");
    let is_variant = name
        .strip_suffix(variant)
        .is_some_and(|name| name.ends_with('+'));
    let is_whole = !name.is_empty() && is_word(language) && !is_variant;
    is_whole.then(|| Voice {
        module: module.to_owned(),
        name: name.to_owned(),
        language: language.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::thread::JoinHandle;

    /// A service that expects each command of `script` in turn and gives its answer.
    fn service(script: &'static [(&'static str, &'static str)]) -> (UnixStream, JoinHandle<()>) {
        let (client, server) = UnixStream::pair().unwrap();
        let run = std::thread::spawn(move || {
            let mut commands = BufReader::new(server.try_clone().unwrap()).lines();
            let mut server = server;
            let welcome = [
                "CLIENT_NAME",
                "PRIORITY message",
                "BEGIN on",
                "END on",
                "CANCEL on",
            ];
            for word in welcome {
                let command = commands.next().unwrap().unwrap();
                assert!(command.contains(word), "{command}");
                server.write_all(b"208 OK\r\n").unwrap();
            }
            for (expected, answer) in script {
                assert_eq!(commands.next().unwrap().unwrap(), *expected);
                server.write_all(answer.as_bytes()).unwrap();
            }
            // Until the client goes, with its goodbye.
            commands.map_while(Result::ok).for_each(drop);
        });
        (client, run)
    }

    #[test]
    fn a_text_is_numbered_and_followed_to_its_end() {
        let (stream, run) = service(&[
            ("SPEAK", "230 OK RECEIVING DATA\r\n"),
            ("Ciao.", ""),
            ("..E basta", ""),
            (
                ".",
                "225-21\r\n225 OK MESSAGE QUEUED\r\n701-21\r\n701-4\r\n701 BEGIN\r\n",
            ),
            // News of a text can come before an answer.
            (
                "SPEAK",
                "702-21\r\n702-4\r\n702 END\r\n230 OK RECEIVING DATA\r\n",
            ),
            ("Poi.", ""),
            (".", "225-22\r\n225 OK MESSAGE QUEUED\r\n"),
            (
                "CANCEL self",
                "703-22\r\n703-4\r\n703 CANCELED\r\n213 OK CANCELED\r\n",
            ),
        ]);
        let mut speaker = Speaker::on(stream).unwrap();
        assert_eq!(speaker.say("Ciao.\n.E basta").unwrap(), 21);
        let next = |speaker: &mut Speaker| speaker.listen(Duration::from_secs(5)).unwrap();
        assert_eq!(next(&mut speaker), Some(Spoken::Began(21)));
        assert_eq!(speaker.say("Poi.").unwrap(), 22);
        assert_eq!(next(&mut speaker), Some(Spoken::Ended(21)));
        speaker.stop().unwrap();
        assert_eq!(next(&mut speaker), Some(Spoken::Cancelled(22)));
        assert_eq!(speaker.listen(Duration::ZERO).unwrap(), None);
        drop(speaker);
        run.join().unwrap();
    }

    #[test]
    fn the_voices_of_every_program_are_listed_without_their_variants() {
        let (stream, run) = service(&[
            (
                "LIST OUTPUT_MODULES",
                "250-espeak-ng\r\n250-mute\r\n250-rhvoice\r\n250 OK MODULE LIST SENT\r\n",
            ),
            ("SET self OUTPUT_MODULE espeak-ng", "216 OK\r\n"),
            (
                "LIST SYNTHESIS_VOICES it",
                "249-Italian\tit\tnone\r\n249-Italian+Adam\tit\tAdam\r\n249 OK\r\n",
            ),
            ("SET self OUTPUT_MODULE mute", "216 OK\r\n"),
            ("LIST SYNTHESIS_VOICES it", "304 CANT LIST VOICES\r\n"),
            ("LIST SYNTHESIS_VOICES", "304 CANT LIST VOICES\r\n"),
            ("SET self OUTPUT_MODULE rhvoice", "216 OK\r\n"),
            // An older service, which does not know the language there.
            ("LIST SYNTHESIS_VOICES it", "500 ERR INVALID COMMAND\r\n"),
            (
                "LIST SYNTHESIS_VOICES",
                "249-Anna\tpl\tnone\r\n249-Lucia\tit\t\r\n249 OK\r\n",
            ),
        ]);
        let mut speaker = Speaker::on(stream).unwrap();
        let voices = speaker.voices(Some("it-IT")).unwrap();
        let named: Vec<_> = voices
            .iter()
            .map(|voice| {
                (
                    voice.module.as_str(),
                    voice.name.as_str(),
                    voice.language.as_str(),
                )
            })
            .collect();
        assert_eq!(
            named,
            [
                ("espeak-ng", "Italian", "it"),
                ("rhvoice", "Anna", "pl"),
                ("rhvoice", "Lucia", "it")
            ]
        );
        drop(speaker);
        run.join().unwrap();
    }

    #[test]
    fn a_refused_command_and_a_lost_connection_are_errors() {
        let (stream, run) = service(&[("SPEAK", "401 ERR INTERNAL\r\n")]);
        let mut speaker = Speaker::on(stream).unwrap();
        assert!(matches!(speaker.say("Ciao"), Err(SpeechError::Refused(_))));
        let broken = Voice {
            module: "a b".to_owned(),
            name: "x".to_owned(),
            language: "it".to_owned(),
        };
        let refused = speaker.set_voice(&broken, Speed::Normal);
        assert!(matches!(refused, Err(SpeechError::Refused(_))));
        drop(speaker);
        run.join().unwrap();

        let (client, server) = UnixStream::pair().unwrap();
        drop(server);
        assert!(matches!(
            Speaker::on(client),
            Err(SpeechError::Connection(_))
        ));
    }
}
