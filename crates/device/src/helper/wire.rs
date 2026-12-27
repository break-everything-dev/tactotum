//! Messages to and from the helper. See `docs/helper-protocol.md`.

use std::io;

use serde::Deserialize;
use serde_json::value::RawValue;
use tactotum_core::ports::PhoneError;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// A picture of the largest screen, as PNG, is smaller than this.
const LARGEST: usize = 64 << 20;

/// One message: JSON, and bytes that are not words.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Message {
    pub words: Vec<u8>,
    pub bytes: Vec<u8>,
}

pub(crate) async fn read(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Message> {
    let words = from.read_u32().await? as usize;
    let bytes = from.read_u32().await? as usize;
    if words > LARGEST || bytes > LARGEST {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a message of impossible size"));
    }
    let mut message = Message { words: vec![0; words], bytes: vec![0; bytes] };
    from.read_exact(&mut message.words).await?;
    from.read_exact(&mut message.bytes).await?;
    Ok(message)
}

pub(crate) async fn write(to: &mut (impl AsyncWrite + Unpin), words: &[u8], bytes: &[u8]) -> io::Result<()> {
    // The bytes may be a secret, so they are not copied into a buffer that nobody wipes.
    let mut head = Vec::with_capacity(8 + words.len());
    head.extend((words.len() as u32).to_be_bytes());
    head.extend((bytes.len() as u32).to_be_bytes());
    head.extend(words);
    to.write_all(&head).await?;
    if !bytes.is_empty() {
        to.write_all(bytes).await?;
    }
    to.flush().await
}

/// What the words of a message from the helper mean.
#[derive(Debug)]
pub(crate) enum Meaning {
    /// The answer to a question.
    Answer { id: u64, answer: Result<Box<RawValue>, PhoneError> },
    /// Something has happened.
    News(News),
}

/// Something that has happened on the phone.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum News {
    /// The screen went on or off.
    Presence,
    /// Somebody touched the glass.
    Finger,
    /// The helper says something about itself, for our log.
    Log(String),
    /// Somebody tapped a button of the notice.
    Answer(String),
    /// Somebody who shows something has done something.
    Moment(Box<tactotum_core::demonstration::Moment>),
}

#[derive(Deserialize)]
struct Envelope {
    id: Option<u64>,
    #[serde(default)]
    ok: Option<Box<RawValue>>,
    failed: Option<String>,
    why: Option<String>,
    news: Option<News>,
}

pub(crate) fn understand(words: &[u8]) -> Result<Meaning, serde_json::Error> {
    let envelope: Envelope = serde_json::from_slice(words)?;
    if let Some(news) = envelope.news {
        return Ok(Meaning::News(news));
    }
    let id = envelope.id.unwrap_or_default();
    let answer = match envelope.failed {
        Some(kind) => Err(failure(&kind, envelope.why.unwrap_or_default())),
        None => Ok(envelope.ok.unwrap_or_default()),
    };
    Ok(Meaning::Answer { id, answer })
}

fn failure(kind: &str, why: String) -> PhoneError {
    match kind {
        "screen_changed" => PhoneError::ScreenChanged,
        "gone" => PhoneError::Gone,
        "out_of_bounds" => PhoneError::OutOfBounds(why),
        "taken_over" => PhoneError::TakenOver,
        "no_such_app" => PhoneError::NoSuchApp(why),
        _ => PhoneError::Other(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_message_survives_the_journey() {
        let mut line = Vec::new();
        write(&mut line, br#"{"id":1}"#, b"\0\xff").await.unwrap();
        let message = read(&mut line.as_slice()).await.unwrap();
        assert_eq!(message, Message { words: br#"{"id":1}"#.into(), bytes: b"\0\xff".into() });
        assert!(read(&mut line[..12].as_ref()).await.is_err(), "half a message is none");
        assert!(read(&mut [0xff; 32].as_slice()).await.is_err(), "nonsense does not fill the memory");
    }

    #[test]
    fn an_answer_is_told_from_a_refusal_and_from_news() {
        let answer = |words: &str| match understand(words.as_bytes()).unwrap() {
            Meaning::Answer { id: 7, answer } => answer.map(|value| value.get().to_owned()),
            other => panic!("{other:?}"),
        };
        assert_eq!(answer(r#"{"id":7,"ok":{"a":1}}"#), Ok(r#"{"a":1}"#.into()));
        assert_eq!(answer(r#"{"id":7,"ok":null}"#), Ok("null".into()));
        assert_eq!(answer(r#"{"id":7,"failed":"gone","why":""}"#), Err(PhoneError::Gone));
        assert_eq!(
            answer(r#"{"id":7,"failed":"from_the_future","why":"no idea"}"#),
            Err(PhoneError::Other("no idea".into()))
        );
        assert!(matches!(understand(br#"{"news":"finger"}"#).unwrap(), Meaning::News(News::Finger)));
        assert!(
            matches!(understand(br#"{"news":{"answer":"skip"}}"#).unwrap(), Meaning::News(News::Answer(word)) if word == "skip")
        );
    }
}
