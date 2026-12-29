//! Finding the socket of Speech Dispatcher, and starting the service where nothing has.

use super::SpeechError;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Another address, as every client of the service reads it.
const ADDRESS: &str = "SPEECHD_ADDRESS";
const UNIX_PREFIX: &str = "unix_socket:";
const PROGRAM: &str = "speech-dispatcher";
/// How long the service may take to listen after it was started.
const START_LIMIT: Duration = Duration::from_secs(3);
const START_POLL: Duration = Duration::from_millis(50);

/// The socket of the author's session; `None` where the session has no place for one.
fn path() -> Option<PathBuf> {
    if let Some(address) = std::env::var_os(ADDRESS) {
        return address
            .to_str()?
            .strip_prefix(UNIX_PREFIX)
            .map(PathBuf::from);
    }
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    Some(runtime.join("speech-dispatcher/speechd.sock"))
}

/// Connects to the service. The session starts it when something connects; where it does
/// not, the service is asked to start itself, as its own library does.
///
/// # Errors
/// [`SpeechError::Unavailable`] when the computer has no such service.
pub(super) fn connect() -> Result<UnixStream, SpeechError> {
    let path = path().ok_or(SpeechError::Unavailable)?;
    if let Ok(stream) = UnixStream::connect(&path) {
        return Ok(stream);
    }
    if std::env::var_os(ADDRESS).is_some() {
        // Whoever names another address also runs what listens there.
        return Err(SpeechError::Unavailable);
    }
    let started = Command::new(PROGRAM)
        .arg("--spawn")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match started {
        Ok(status) if status.success() => {}
        // It is not installed, or its settings say that nobody may start it.
        Ok(_) => return Err(SpeechError::Unavailable),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(SpeechError::Unavailable)
        }
        Err(error) => return Err(SpeechError::Connection(error)),
    }
    let limit = Instant::now() + START_LIMIT;
    // The program returns before the service listens.
    loop {
        match UnixStream::connect(&path) {
            Ok(stream) => return Ok(stream),
            Err(_) if Instant::now() < limit => std::thread::sleep(START_POLL),
            Err(_) => return Err(SpeechError::Unavailable),
        }
    }
}
