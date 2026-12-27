//! Showing how something is done, and making a task of it.

use tactotum_core::task::{Task, WhenInUse};
use tactotum_core::text::plain;
use tactotum_protocol::{News, Reply, Request, just_once};

use super::{Desk, Done, ask, edit, strange};
use crate::client::Trouble;
use crate::show;

impl Desk {
    pub async fn learn(&mut self, phone: Option<String>) -> Done {
        if !show::somebody_is_there() {
            return Err(Trouble::new("Somebody has to show it.", "Type this in a terminal."));
        }
        let phone = self.phone(phone.as_deref()).await?;
        self.client.ask(Request::Subscribe).await?;
        self.client.ask(Request::StartShowing { phone: phone.clone() }).await?;
        show::aside(
            "Do it once on the phone now. Press Enter here when you have finished, Ctrl+C to forget it.",
        );
        let mut enter = tokio::task::spawn_blocking(|| ask(""));
        loop {
            tokio::select! {
                _ = &mut enter => break,
                news = self.client.next_news() => {
                    if let News::Saw { what, .. } = news? {
                        show::aside(format!("  {}", plain(&what, 200)));
                    }
                }
                _ = tokio::signal::ctrl_c() => {
                    self.client.ask(Request::CancelShowing { phone }).await?;
                    show::aside("Forgotten.");
                    // The thread that waits for Enter cannot be stopped otherwise.
                    std::process::exit(1);
                }
            }
        }
        let Reply::Shown(shown) = self.client.ask(Request::StopShowing { phone: phone.clone() }).await?
        else {
            return Err(strange());
        };
        show::line("");
        show::line(&shown.instructions);
        show::line("");
        for doubt in &shown.doubts {
            show::line(format!("? {doubt}"));
        }
        let instructions = match ask("Is that right? Enter: yes, e: edit it, n: forget it. ").as_deref() {
            Some("") => shown.instructions,
            Some("e" | "E") => in_editor(&shown.instructions)?,
            _ => return Err(Trouble::new("Nothing was saved.", None)),
        };
        let title = ask(&format!("What to call it [{}]: ", shown.title)).filter(|title| !title.is_empty());
        let when = ask("When, in plain English (empty: when you start it): ").unwrap_or_default();
        let when = self.in_our_words(when).await?;
        let task = Task {
            id: shown.draft,
            title: title.unwrap_or(shown.title),
            when,
            in_use: WhenInUse::Wait,
            ..just_once(&instructions, Some(phone))
        };
        let Reply::Task(card) = self.client.ask(Request::SaveTask(task)).await? else {
            return Err(strange());
        };
        show::line(format!("“{}” is saved as {}.", card.task.title, card.task.id.0));
        show::reading(&card.reading);
        Ok(())
    }
}

/// Lets the user change a text in their editor.
fn in_editor(text: &str) -> Result<String, Trouble> {
    let file = tempfile::Builder::new().prefix("tactotum-").suffix(".md").tempfile()?;
    std::fs::write(file.path(), text)?;
    edit(file.path())?;
    Ok(std::fs::read_to_string(file.path())?)
}
