//! How books are read aloud on this computer, `speech.toml` in the settings folder of
//! the application (LNG-07). The voices belong to the computer, so the choice does too.

use super::root::Root;
use super::{settings_file, DeviceSettings};
use crate::speech::{Speed, Voice};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;

const FILE_NAME: &str = "speech.toml";
const SCHEMA_VERSION: u32 = 1;

/// The voice and the speed the author chose.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechSettings {
    /// `None` for the voice of the computer that speaks the language of the book. A
    /// voice kept here may be gone.
    pub voice: Option<Voice>,
    pub speed: Speed,
}

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SpeechFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    speed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    voice: Option<VoiceTable>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct VoiceTable {
    module: String,
    name: String,
    language: String,
}

impl DeviceSettings {
    /// Reads the voice and the speed. Takes no lock and creates nothing. Without the
    /// file they are those of [`SpeechSettings::default`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content is
    ///   not UTF-8, not valid TOML, of another version, or has an unknown key or speed.
    ///   The file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn speech(&self) -> Result<SpeechSettings> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(SpeechSettings::default());
        };
        let file: SpeechFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        let speed = match file.speed {
            Some(id) => Speed::from_id(&id).ok_or(Error::InvalidRegistry)?,
            None => Speed::default(),
        };
        let voice = file.voice.map(|voice| Voice {
            module: voice.module,
            name: voice.name,
            language: voice.language,
        });
        Ok(SpeechSettings { voice, speed })
    }

    /// Changes the voice or the speed, atomically and durably. Nothing is written when
    /// `change` changes nothing.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::speech`]: a file that cannot be trusted is not
    /// replaced. [`Error::Serialization`] and [`Error::Io`] when the write failed. The
    /// old file or the complete new one is on disk.
    pub fn change_speech(&self, change: impl FnOnce(&mut SpeechSettings)) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            let before = self.speech()?;
            let mut settings = before.clone();
            change(&mut settings);
            if settings == before {
                return Ok(None);
            }
            let file = SpeechFile {
                schema_version: SCHEMA_VERSION,
                speed: Some(settings.speed.id().to_owned()),
                voice: settings.voice.map(|voice| VoiceTable {
                    module: voice.module,
                    name: voice.name,
                    language: voice.language,
                }),
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_voice_and_the_speed_are_read_back() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        assert_eq!(device.speech().unwrap(), SpeechSettings::default());
        assert!(!folder.exists(), "reading creates nothing");
        let voice = Voice {
            module: "rhvoice".to_owned(),
            name: "Città".to_owned(),
            language: "it".to_owned(),
        };
        device
            .change_speech(|s| s.voice = Some(voice.clone()))
            .unwrap();
        device.change_speech(|s| s.speed = Speed::Faster).unwrap();
        let kept = SpeechSettings {
            voice: Some(voice),
            speed: Speed::Faster,
        };
        assert_eq!(device.speech().unwrap(), kept);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join(FILE_NAME);
        for source in [
            "schema_version = 1\nfuture = 3\n",
            "schema_version = 1\nspeed = \"warp\"\n",
            "schema_version = 2\n",
        ] {
            fs::write(&path, source).unwrap();
            assert!(matches!(device.speech(), Err(Error::InvalidRegistry)));
            let kept = device.change_speech(|s| s.speed = Speed::Slower);
            assert!(matches!(kept, Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
