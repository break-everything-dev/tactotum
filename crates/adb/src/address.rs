//! Where the server listens.

use std::path::PathBuf;

/// Where the ADB server listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// `host:port`, on this computer or another one.
    Tcp(String),
    /// A socket in the file system.
    Unix(PathBuf),
}

const USUAL_PORT: &str = "5037";

impl Address {
    /// Where `adb` itself would look, according to the environment.
    pub fn from_env() -> Self {
        Self::from_vars(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
    }

    fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        if let Some(socket) = var("ADB_SERVER_SOCKET") {
            if let Some(path) = socket.strip_prefix("localfilesystem:") {
                return Self::Unix(path.into());
            }
            if let Some(tcp) = socket.strip_prefix("tcp:") {
                let whole = if tcp.contains(':') { tcp.to_owned() } else { format!("127.0.0.1:{tcp}") };
                return Self::Tcp(whole);
            }
        }
        let host = var("ANDROID_ADB_SERVER_ADDRESS").unwrap_or_else(|| "127.0.0.1".into());
        let port = var("ANDROID_ADB_SERVER_PORT").unwrap_or_else(|| USUAL_PORT.into());
        Self::Tcp(format!("{host}:{port}"))
    }

    /// The server runs on this computer, so that we may start it.
    pub(crate) fn is_here(&self) -> bool {
        match self {
            Self::Tcp(address) => {
                ["127.0.0.1:", "localhost:", "[::1]:"].iter().any(|here| address.starts_with(here))
            }
            Self::Unix(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(vars: &[(&str, &str)]) -> Address {
        Address::from_vars(|name| {
            vars.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_environment_is_understood_as_adb_does() {
        assert_eq!(with(&[]), Address::Tcp("127.0.0.1:5037".into()));
        assert_eq!(with(&[("ANDROID_ADB_SERVER_PORT", "6000")]), Address::Tcp("127.0.0.1:6000".into()));
        assert_eq!(with(&[("ADB_SERVER_SOCKET", "tcp:6001")]), Address::Tcp("127.0.0.1:6001".into()));
        assert_eq!(with(&[("ADB_SERVER_SOCKET", "tcp:box:6002")]), Address::Tcp("box:6002".into()));
        assert_eq!(
            with(&[("ADB_SERVER_SOCKET", "localfilesystem:/run/adb.sock")]),
            Address::Unix("/run/adb.sock".into())
        );
    }

    #[test]
    fn a_server_elsewhere_is_not_ours_to_start() {
        assert!(Address::Tcp("127.0.0.1:5037".into()).is_here());
        assert!(!Address::Tcp("box:5037".into()).is_here());
    }
}
