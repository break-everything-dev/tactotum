//! A small server that speaks Ollama's language and thinks with the made-up model, to try the real way to a model
//! without having one.

use std::io;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};

use super::mind::answer;

/// Longer questions are not read.
const LONGEST: u64 = 32 << 20;

/// Answers whoever connects, until it is dropped.
pub async fn serve_model(listener: TcpListener) -> io::Result<()> {
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            if let Err(error) = talk(stream).await {
                tracing::debug!(%error, "somebody has stopped asking the made-up model");
            }
        });
    }
}

async fn talk(stream: TcpStream) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    loop {
        let mut first = String::new();
        if stream.read_line(&mut first).await? == 0 {
            return Ok(());
        }
        let mut length = 0;
        loop {
            let mut header = String::new();
            stream.read_line(&mut header).await?;
            let Some((name, value)) = header.split_once(':') else { break };
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().map_err(io::Error::other)?;
            }
        }
        if length > LONGEST {
            return Err(io::Error::other("the question is too long"));
        }
        let mut body = Vec::new();
        (&mut stream).take(length).read_to_end(&mut body).await?;
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        let path = first.split(' ').nth(1).unwrap_or_default();
        let (status, answer) = match path {
            "/api/tags" => {
                ("200 OK", json!({ "models": [{ "name": "made-up:4b", "size": 3_000_000_000_u64 }] }))
            }
            "/api/show" => ("200 OK", json!({ "capabilities": ["completion"] })),
            "/api/chat" => ("200 OK", chat(&body)),
            _ => ("404 Not Found", json!({ "error": "the made-up model cannot do this" })),
        };
        let answer = answer.to_string();
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n",
            answer.len()
        );
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(answer.as_bytes()).await?;
        stream.flush().await?;
    }
}

fn chat(body: &Value) -> Value {
    let messages = body["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    // The first message says how to answer. An empty list only means that the model should get ready.
    let said = messages.iter().skip(1).filter_map(|message| message["content"].as_str());
    let words = said.collect::<Vec<_>>().join("\n\n");
    let content = if words.is_empty() { String::new() } else { answer(&words, &body["format"]).to_string() };
    json!({
        "model": body["model"],
        "message": { "role": "assistant", "content": content },
        "done": true,
        "done_reason": if words.is_empty() { "load" } else { "stop" },
        "prompt_eval_count": words.len() / 4,
        "eval_count": content.len() / 4,
    })
}
