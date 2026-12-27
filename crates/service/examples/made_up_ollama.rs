//! A model that is not there: speaks Ollama's language, knows a handful of tasks, and can open apps.
//!
//! `cargo run -p tactotum-service --features pretend --example made_up_ollama -- 11500` says where it listens. Then
//! `tactotum settings services.ollama.address http://127.0.0.1:11500` and `tactotum models choose ollama made-up:4b`.

#![expect(clippy::print_stdout, reason = "it says where it listens")]

use std::net::Ipv4Addr;

use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let port = std::env::args().nth(1).and_then(|port| port.parse().ok()).unwrap_or(0);
    // Nobody but this computer.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("http://{}", listener.local_addr()?);
    tactotum_service::serve_model(listener).await
}
