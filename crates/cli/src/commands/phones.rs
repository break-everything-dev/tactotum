//! Phones, their apps and their codes.

use tactotum_core::phone::{Link, Reach};
use tactotum_core::text::plain;
use tactotum_protocol::{Reply, Request, UnlockCode};

use super::{Desk, Done, ask, ask_secret, strange};
use crate::arguments::{self, CodeKind};
use crate::show;

impl Desk {
    pub async fn phones(&mut self) -> Done {
        let Reply::Phones(cards) = self.client.ask(Request::Phones).await? else { return Err(strange()) };
        if self.json {
            show::json(&cards);
            return Ok(());
        }
        if cards.is_empty() {
            show::line("No phone is connected. “tactotum doctor” says what to do.");
            return Ok(());
        }
        let rows = cards.iter().map(|card| {
            let phone = &card.phone;
            let link = match phone.link {
                Link::Usb => "cable",
                Link::WifiPaired => "Wi-Fi",
                Link::WifiPlain => "Wi-Fi, not encrypted",
                Link::Emulator => "emulator",
            };
            let reach = match phone.reach {
                Reach::Ready => "ready",
                Reach::NotAllowedYet => "waits for your yes on its screen",
                Reach::NoPermission => "may not be used by this user",
                Reach::Silent => "does not answer",
            };
            let code = if card.has_code { "code known" } else { "" };
            let android =
                if phone.android.is_empty() { String::new() } else { format!("Android {}", phone.android) };
            vec![
                plain(&phone.id.0, 40),
                plain(&phone.name, 40),
                android,
                link.into(),
                reach.into(),
                code.into(),
            ]
        });
        show::table(&rows.collect::<Vec<_>>());
        for limit in cards.iter().flat_map(|card| &card.limits) {
            show::line(format!("  {limit}"));
        }
        Ok(())
    }

    pub async fn nearby(&mut self) -> Done {
        let Reply::Nearby(phones) = self.client.ask(Request::Nearby).await? else { return Err(strange()) };
        if self.json {
            show::json(&phones);
        } else if phones.is_empty() {
            show::line("No phone offers itself. Open “Wireless debugging” in its developer options.");
        } else {
            let rows = phones.iter().map(|phone| {
                let next = if phone.pairing { "tactotum pair" } else { "tactotum connect" };
                vec![plain(&phone.name, 40), format!("{next} {}", plain(&phone.address, 60))]
            });
            show::table(&rows.collect::<Vec<_>>());
        }
        Ok(())
    }

    pub async fn pair(&mut self, address: String) -> Done {
        let code = ask("The six digits that the phone shows: ").unwrap_or_default();
        self.just_do(Request::Pair { address, code }, "Paired. It connects by itself when it is near.").await
    }

    pub async fn connect(&mut self, address: String) -> Done {
        self.just_do(Request::Connect { address }, "Connected.").await
    }

    pub async fn disconnect(&mut self, phone: Option<String>) -> Done {
        let phone = self.phone(phone.as_deref()).await?;
        self.just_do(Request::Disconnect { phone }, "Disconnected.").await
    }

    pub async fn unlock_code(&mut self, command: arguments::UnlockCode) -> Done {
        match command {
            arguments::UnlockCode::Set { phone, kind } => {
                let phone = self.phone(phone.as_deref()).await?;
                let question = match kind {
                    CodeKind::Pin => "The PIN of the phone: ",
                    CodeKind::Password => "The password of the phone: ",
                    CodeKind::Pattern => "The dots of the pattern in order, 1 is at the upper left: ",
                };
                let secret = ask_secret(question)?;
                let code = match kind {
                    CodeKind::Pin => UnlockCode::Pin(secret),
                    CodeKind::Password => UnlockCode::Password(secret),
                    CodeKind::Pattern => UnlockCode::Pattern(secret),
                };
                let said = "It is in your keyring now. “tactotum unlock-code try” sees whether it works.";
                self.just_do(Request::SetCode { phone, code }, said).await
            }
            arguments::UnlockCode::Forget { phone } => {
                let phone = self.phone(phone.as_deref()).await?;
                self.just_do(Request::ForgetCode { phone }, "Forgotten.").await
            }
            arguments::UnlockCode::Try { phone } => {
                let phone = self.phone(phone.as_deref()).await?;
                self.just_do(Request::TryUnlock { phone }, "The phone was locked and unlocked again.").await
            }
        }
    }

    pub async fn apps(&mut self, phone: Option<String>) -> Done {
        let phone = self.phone(phone.as_deref()).await?;
        let Reply::Apps(cards) = self.client.ask(Request::Apps { phone }).await? else {
            return Err(strange());
        };
        if self.json {
            show::json(&cards);
            return Ok(());
        }
        let rows = cards.iter().map(|card| {
            let bounds = card.out_of_bounds.as_ref().map(|why| {
                let harmless = if card.only_suspected {
                    ". If that is wrong, add it to “harmless” in the settings"
                } else {
                    ""
                };
                format!("out of bounds: {why}{harmless}")
            });
            vec![plain(&card.app.label, 40), card.app.package.clone(), bounds.unwrap_or_default()]
        });
        show::table(&rows.collect::<Vec<_>>());
        Ok(())
    }
}
