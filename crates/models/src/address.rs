//! Where a service is.

use std::net::IpAddr;

use reqwest::Url;
use tactotum_core::{ports::ModelError, settings::Provider};

/// The address of a service, without a slash at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    text: String,
    host: String,
    near: bool,
}

impl Address {
    /// Reads what the owner has written. Empty: the usual address of the provider.
    pub fn read(provider: Provider, written: &str) -> Result<Self, ModelError> {
        let written = written.trim();
        let usual = match provider {
            Provider::Ollama => "http://127.0.0.1:11434",
            Provider::OpenAi => "https://api.openai.com/v1",
            Provider::Anthropic => "https://api.anthropic.com",
            Provider::Gemini => "https://generativelanguage.googleapis.com",
        };
        let written = if written.is_empty() { usual } else { written };
        // "localhost:1234" is what people write.
        let whole = if written.contains("://") { written.to_owned() } else { format!("http://{written}") };
        let wrong = || ModelError::Other(format!("“{written}” is not the address of a service"));
        let url = Url::parse(&whole).map_err(|_| wrong())?;
        let plain = url.username().is_empty() && url.password().is_none() && url.query().is_none();
        if !matches!(url.scheme(), "http" | "https") || !plain || url.fragment().is_some() {
            return Err(wrong());
        }
        let host = url.host_str().ok_or_else(wrong)?.trim_matches(['[', ']']).to_owned();
        let near = host == "localhost" || host.parse::<IpAddr>().is_ok_and(|address| address.is_loopback());
        if !near && url.scheme() == "http" && provider != Provider::Ollama && !is_private(&host) {
            return Err(ModelError::Other(format!(
                "{host} would be asked without encryption. Write https:// before it"
            )));
        }
        let mut text = url.as_str().trim_end_matches('/').to_owned();
        if provider == Provider::OpenAi && url.path().trim_matches('/').is_empty() {
            // All of them speak under /v1, and nobody remembers to write it.
            text.push_str("/v1");
        }
        Ok(Self { text, host, near })
    }

    /// The service runs on this computer.
    pub const fn is_near(&self) -> bool {
        self.near
    }

    /// The name of the computer.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The address of something that the service offers: `/api/chat`.
    pub fn with(&self, path: &str) -> String {
        format!("{}{path}", self.text)
    }
}

/// A computer in the same house.
fn is_private(host: &str) -> bool {
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(address)) => address.is_private() || address.is_link_local(),
        Ok(IpAddr::V6(address)) => address.is_unique_local() || address.is_unicast_link_local(),
        Err(_) => host.rsplit_once('.').is_none_or(|(_, last)| matches!(last, "local" | "lan" | "internal")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_write_is_understood() {
        let read = |provider, written| Address::read(provider, written).unwrap().with("/x");
        assert_eq!(read(Provider::Ollama, ""), "http://127.0.0.1:11434/x");
        assert_eq!(read(Provider::Ollama, "localhost:11434/"), "http://localhost:11434/x");
        assert_eq!(read(Provider::OpenAi, "http://localhost:1234"), "http://localhost:1234/v1/x");
        assert_eq!(read(Provider::OpenAi, "https://example.com/api/v1"), "https://example.com/api/v1/x");
        assert_eq!(read(Provider::Gemini, ""), "https://generativelanguage.googleapis.com/x");
    }

    #[test]
    fn nonsense_and_open_connections_are_refused() {
        for written in
            ["ftp://example.com", "https://user:secret@example.com", "https://example.com?key=1", "http://"]
        {
            assert!(Address::read(Provider::OpenAi, written).is_err(), "{written}");
        }
        assert!(Address::read(Provider::OpenAi, "http://models.example.com").is_err());
        assert!(Address::read(Provider::OpenAi, "http://10.0.0.7:8000").is_ok());
    }

    #[test]
    fn only_loopback_is_near() {
        let near = |written| Address::read(Provider::Ollama, written).unwrap().is_near();
        assert!(
            near("http://127.0.0.1:1")
                && near("http://[::1]:1")
                && near("localhost:1")
                && near("127.9.9.9:1")
        );
        assert!(
            !near("http://10.0.0.7:11434")
                && !near("http://localhost.example.com")
                && !near("127.0.0.1.example.com")
        );
    }
}
