//! Sandbox-offline probe (experiment (b), criterion B-OFFLINE).

use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Attempts one TCP connection to `target` within `timeout`.
///
/// Returns `true` when the connection succeeded, which means the sandbox is not offline.
/// Every failure (refused, unreachable, timed out) counts as "not connected".
pub fn connect_succeeds(target: SocketAddr, timeout: Duration) -> bool {
    TcpStream::connect_timeout(&target, timeout).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn listening_port_connects() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = listener.local_addr().unwrap();
        assert!(connect_succeeds(target, Duration::from_secs(2)));
    }

    #[test]
    fn closed_port_does_not_connect() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = listener.local_addr().unwrap();
        drop(listener);
        assert!(!connect_succeeds(target, Duration::from_secs(2)));
    }
}
