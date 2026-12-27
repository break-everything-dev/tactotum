//! The service itself: whether it is there and well, and how to get rid of it.

use tactotum_protocol::{Finding, Health, Reply, Request};

use super::{Done, confirm, strange};
use crate::arguments::Service;
use crate::client::{Client, Trouble};
use crate::{program, show, unit};

pub async fn service(command: Service, json: bool) -> Done {
    match command {
        Service::Run => Ok(()),
        Service::Install => {
            // One that was started by hand would stand in the way.
            end().await?;
            let file = unit::install()?;
            show::line(format!(
                "The service runs now, and whenever you log in. Its unit is {}.",
                file.display()
            ));
            Ok(())
        }
        Service::Uninstall => {
            let said = if unit::uninstall()? {
                "The service does not start by itself any more. Tasks only run while it runs."
            } else {
                "It was not installed."
            };
            show::line(said);
            Ok(())
        }
        Service::Status => status(json).await,
        Service::Stop => {
            if end().await? {
                show::line("The service has ended.");
                Ok(())
            } else {
                Err(Trouble::NotRunning)
            }
        }
        Service::Restart => {
            if !unit::is_installed() || !unit::restart() {
                end().await?;
            }
            Client::call_or_start().await?;
            show::line("The service was started again.");
            Ok(())
        }
    }
}

async fn status(json: bool) -> Done {
    let mut client = Client::call().await?;
    let Reply::Status(status) = client.ask(Request::Status).await? else { return Err(strange()) };
    if json {
        show::json(&status);
        return Ok(());
    }
    show::line("The service is running.");
    show::paused(status.paused, status.paused_until);
    if !unit::is_installed() {
        show::line("It does not start by itself after logging in. “tactotum service install” changes that.");
    }
    for card in &status.running {
        show::line(format!("Running: {} ({})", card.run.title, card.run.id.0));
    }
    for question in &status.questions {
        show::line(format!("Asks: {}. Answer with “tactotum answer yes” or “no”.", question.what));
    }
    if let Some(next) = status.next.iter().find(|due| !due.skipped) {
        show::line(format!("Next: {} {}", next.title, show::when(next.at)));
    }
    for problem in &status.problems {
        let hint = problem.hint.as_deref().unwrap_or_default();
        show::line(format!("!! {} {hint}", problem.what));
    }
    show::attention(&status.attention);
    Ok(())
}

/// Ends the service and waits until it is gone. Returns whether there was one.
async fn end() -> Result<bool, Trouble> {
    let mut client = match Client::call().await {
        Ok(client) => client,
        Err(Trouble::NotRunning) => return Ok(false),
        // It may be of another version, and then this is what people want most.
        Err(trouble) => return Err(trouble),
    };
    // Whether the answer or the end comes first makes no difference to whoever wants the end.
    client.send(Request::Quit).await?;
    // It hangs up when every phone has been given back and it is over.
    while client.next_news().await.is_ok() {}
    for _ in 0..600 {
        if matches!(Client::call().await, Err(Trouble::NotRunning)) {
            return Ok(true);
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    Err(Trouble::new("The service does not want to end.", "Look into its log: tactotum.log."))
}

pub async fn doctor(json: bool) -> Done {
    let mut findings = Vec::new();
    match Client::call_or_start().await {
        Ok(mut client) => {
            if !json {
                show::aside("Looking. The model may have to be loaded first.");
            }
            let Reply::Findings(more) = client.ask(Request::Examine).await? else { return Err(strange()) };
            let installed = unit::is_installed();
            findings.push(Finding {
                what: if installed {
                    "The service runs, and starts whenever you log in.".to_owned()
                } else {
                    "The service runs, but does not start by itself after logging in.".to_owned()
                },
                health: if installed { Health::Good } else { Health::Fair },
                advice: (!installed).then(|| "“tactotum service install” changes that.".to_owned()),
            });
            findings.extend(more);
        }
        Err(trouble) => findings.push(Finding {
            what: trouble.to_string(),
            health: Health::Bad,
            advice: Some("Start “tactotum service” in another terminal to see what it says.".to_owned()),
        }),
    }
    let bad = findings.iter().any(|finding| finding.health == Health::Bad);
    if json {
        show::json(&findings);
    } else {
        for finding in &findings {
            show::line(format!("{}  {}", show::health(finding.health), finding.what));
            if let Some(advice) = &finding.advice {
                show::line(format!("    {advice}"));
            }
        }
        show::line("");
        show::line(if bad { "Something important is missing." } else { "Tactotum can work." });
    }
    if bad { Err(Trouble::NotDone) } else { Ok(()) }
}

pub async fn uninstall(yes: bool) -> Done {
    let leftovers =
        tactotum_service::leftovers().await.map_err(|error| Trouble::new(error.to_string(), None))?;
    let program = program::installed();
    let by_hand = if program.is_none() { program::by_hand() } else { Vec::new() };
    if leftovers.is_empty() && program.is_none() && !unit::file().is_some_and(|file| file.exists()) {
        show::line("There is nothing to delete.");
        return Ok(());
    }
    show::line("This will be deleted:");
    for (path, bytes) in &leftovers.places {
        show::line(format!("  {} ({})", path.display(), show::how_large(*bytes)));
    }
    if leftovers.secrets > 0 {
        show::line(format!("  {} secrets in your keyring", leftovers.secrets));
    }
    if let Some(file) = unit::file().filter(|file| file.exists()) {
        show::line(format!("  {}", file.display()));
    }
    if let Some(program) = &program {
        let (place, size) = (program.place.display(), show::how_large(program.bytes));
        show::line(format!("  {place}, and its entries in the menu and the manual ({size})"));
    }
    show::line("This stays:");
    if program.is_none() {
        show::line(
            "  the program itself, because it did not come with install.sh. Delete it yourself afterwards:",
        );
        for file in &by_hand {
            show::line(format!("    {}", file.display()));
        }
    }
    show::line("  what others use too: adb with its key in ~/.android, and your models");
    show::line(
        "  USB or Wi-Fi debugging on the phone. Its developer options switch it off. Nothing else is left there.",
    );
    if !yes && !confirm("Delete all of it? This cannot be undone.") {
        return Err(Trouble::new("Nothing was deleted.", "Add --yes if nobody is there to be asked."));
    }
    program::close_windows();
    end().await?;
    unit::uninstall()?;
    leftovers.delete().await.map_err(|error| Trouble::new(error.to_string(), None))?;
    if let Some(program) = program {
        program.delete()?;
    }
    show::line("Deleted.");
    if let [file, ..] = by_hand.as_slice() {
        show::line(format!("Now the program itself can go: {}", file.display()));
    }
    Ok(())
}
