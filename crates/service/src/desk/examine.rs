//! Looks whether everything that is needed is there, and says what to do about it.

use tactotum_core::phone::{Link, Reach};
use tactotum_protocol::{Failure, Finding, Health, PhoneCard, Reply};

use super::Desk;
use super::tidy::LITTLE_ROOM;
use crate::store::{phone_trouble, sentence};

fn good(what: impl AsRef<str>) -> Finding {
    Finding { what: sentence(what.as_ref()), health: Health::Good, advice: None }
}

fn wrong(health: Health, what: impl AsRef<str>, advice: &str) -> Finding {
    let advice = Some(advice.to_owned()).filter(|advice| !advice.is_empty());
    Finding { what: sentence(what.as_ref()), health, advice }
}

fn failed(health: Health, failure: Failure) -> Finding {
    Finding { what: failure.what, health, advice: failure.hint }
}

impl Desk {
    /// Looks at everything, the most important things first.
    pub async fn examine(&self) -> Vec<Finding> {
        let mut findings = self.examine_phones().await;
        findings.extend(self.examine_model().await);
        findings.push(if self.world.keyring.is_there().await {
            good("the keyring is there")
        } else {
            let advice =
                "Without one, no code and no key can be kept. Install and open KWallet or GNOME Keyring.";
            wrong(Health::Fair, "there is no keyring", advice)
        });
        findings.push(if self.world.desktop.has_notices().await {
            good("notices can be shown on this desktop")
        } else {
            wrong(Health::Fair, "no notices can be shown here", "You will not be told before a task begins.")
        });
        findings.extend(self.examine_files());
        findings
    }

    async fn examine_phones(&self) -> Vec<Finding> {
        if let Some(trouble) = self.world.phones.trouble() {
            return vec![failed(Health::Bad, phone_trouble(trouble))];
        }
        let cards = self.phone_cards().await;
        if cards.is_empty() {
            let advice = "Plug it in, or pair it by Wi-Fi (“tactotum nearby”). USB debugging has to be on.";
            return vec![wrong(Health::Bad, "no phone is connected", advice)];
        }
        let mut findings = Vec::new();
        for PhoneCard { phone, has_code, .. } in cards {
            let name = tactotum_core::text::plain(&phone.name, 60);
            let trouble = match phone.reach {
                Reach::Ready => None,
                Reach::NotAllowedYet => Some(tactotum_device::Trouble::NotAllowedYet),
                Reach::NoPermission => Some(tactotum_device::Trouble::NoPermission),
                Reach::Silent => Some(tactotum_device::Trouble::NotConnected),
            };
            if let Some(trouble) = trouble {
                findings.push(failed(Health::Bad, phone_trouble(trouble)));
                continue;
            }
            let handset = match self.talk_to(&phone.id).await {
                Ok(handset) => handset,
                Err(trouble) => {
                    findings.push(failed(Health::Bad, phone_trouble(trouble)));
                    continue;
                }
            };
            findings.push(good(format!("{name} is ready, with Android {}", phone.android)));
            findings.extend(handset.limits().iter().map(|limit| wrong(Health::Fair, limit, "")));
            if phone.link == Link::WifiPlain {
                let advice = "Pair it with a code instead (“tactotum pair”), or use a cable. No code is sent this way.";
                findings.push(wrong(
                    Health::Fair,
                    format!("the connection to {name} is not encrypted"),
                    advice,
                ));
            }
            if let Some(refusal) = self.refusal(&phone.id) {
                findings.push(failed(Health::Fair, refusal));
            } else if !has_code {
                let advice = "That is fine if it stays unlocked at home (Extend Unlock) or has no code. Otherwise: \
                              “tactotum unlock-code set”.";
                findings.push(wrong(Health::Fair, format!("no code is known to unlock {name}"), advice));
            }
        }
        findings
    }

    async fn examine_model(&self) -> Option<Finding> {
        if !self.world.minds.are_needed() {
            return None;
        }
        let choice = match self.usual_choice() {
            Ok(Some(choice)) => choice,
            Ok(None) => {
                let best = tactotum_core::tried::BEST.model;
                let advice = format!(
                    "With Ollama on this computer, for example: “ollama pull {best}”, then “tactotum models choose \
                     ollama {best}”. The settings of the window have advice about others."
                );
                return Some(wrong(Health::Bad, "no model has been chosen", &advice));
            }
            Err(failure) => return Some(failed(Health::Bad, failure)),
        };
        let name = tactotum_core::text::plain(&choice.model, 80);
        Some(match self.try_model(&choice).await {
            Ok(Reply::Tried { millis, .. }) if millis > 5000 => {
                let seconds = millis / 1000;
                let advice =
                    "Each step that is not known yet takes this long. A smaller model may be better.";
                wrong(Health::Fair, format!("{name} takes {seconds} seconds for a small answer"), advice)
            }
            Ok(Reply::Tried { millis, .. }) => good(format!("{name} answers in {millis} ms")),
            Ok(_) => good(format!("{name} answers")),
            Err(failure) => failed(Health::Bad, failure),
        })
    }

    fn examine_files(&self) -> Vec<Finding> {
        let state = self.state();
        let mut findings: Vec<Finding> =
            state.settings_problem.iter().map(|problem| failed(Health::Fair, problem.clone())).collect();
        let broken = state.tasks.values().filter_map(|known| {
            let title = tactotum_core::text::plain(&known.file.task.title, 60);
            let problem = known.file.problem.clone().or_else(|| match &known.reading {
                Some(Err(wrong)) => Some(wrong.what.clone()),
                _ => None,
            })?;
            Some(wrong(
                Health::Fair,
                format!("“{title}” is not in force: {problem}"),
                "Mend it: “tactotum edit”.",
            ))
        });
        findings.extend(broken);
        if state.settings.wake_computer && !self.world.clock.can_wake() {
            let advice =
                "Let systemd start the service (“tactotum service install”). It needs systemd 254 or newer.";
            findings.push(wrong(Health::Fair, "this computer cannot be woken for a task", advice));
        }
        if self.store.films.room().is_some_and(|room| room < 2 * LITTLE_ROOM) {
            findings.push(wrong(
                Health::Fair,
                "there is little room left on the disk",
                "Soon nothing will be filmed.",
            ));
        }
        findings
    }
}
