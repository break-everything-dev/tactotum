//! What the owner is told, on the desktop and on the phone.

use std::sync::Arc;

use tactotum_core::run::{Outcome, Run, RunId};
use tactotum_core::text::plain;
use tactotum_device::{Answer, Notice};
use tactotum_pilot::Models;
use tactotum_protocol::{Due, Failure, News, Skip};

use crate::desk::Desk;
use crate::runner::Wish;
use crate::world::{Choice, DesktopNotice, OnDesktop};

/// Tells the owner that a task is about to begin, and does what they choose. Ends when the notice is of no use any
/// more.
pub async fn soon(desk: Arc<Desk>, due: Due) {
    desk.tell(News::Soon(due.clone()));
    // The first question to a model would otherwise wait until it has been loaded.
    tokio::spawn(warm_up(desk.clone(), due.clone()));
    let time = desk.world.clock.zone().to_datetime(due.at).strftime("%H:%M").to_string();
    let title = format!("“{}” begins at {time}", plain(&due.title, 80));
    let text = "Tactotum will use your phone then.".to_owned();
    let on_desktop = desk.world.desktop.notice(DesktopNotice {
        title: title.clone(),
        text: text.clone(),
        buttons: vec![(Choice::Skip, "Skip"), (Choice::Later, "Later"), (Choice::StartNow, "Start now")],
        stays: true,
    });
    let from_desktop = async {
        let mut notice = on_desktop.await?;
        notice.choice().await
    };
    let from_phone = async {
        let choice = on_phone(&desk, &due, Notice { title, text, buttons: true }).await;
        if choice.is_none() {
            std::future::pending::<()>().await;
        }
        choice
    };
    let choice = async {
        tokio::pin!(from_desktop, from_phone);
        tokio::select! {
            choice = &mut from_phone => choice,
            choice = &mut from_desktop => match choice {
                // Closed on the desktop: it may still be answered on the phone.
                None => from_phone.await,
                choice => choice,
            },
        }
    };
    let mut news = desk.listen();
    let over = async {
        while desk.state().agenda.is_still_due(&due, &desk.world.clock.zone()) {
            // The agenda is told about whenever it changes.
            loop {
                match news.recv().await {
                    Ok(News::Next(_) | News::Paused { .. }) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        }
    };
    let choice = tokio::select! {
        choice = choice => choice,
        () = over => None,
        () = desk.left() => None,
    };
    let task = &due.task;
    let done = match choice {
        Some(Choice::Skip) => desk.skip(task, Skip::At(due.at)),
        Some(Choice::Later) => desk.later(task, None).map(drop),
        Some(Choice::StartNow) => start_now(&desk, &due),
        _ => Ok(()),
    };
    if let Err(failure) = done {
        desk.tell(News::Problem(failure));
    }
}

fn start_now(desk: &Arc<Desk>, due: &Due) -> Result<(), Failure> {
    let known = desk.task(&due.task)?;
    let zone = desk.world.clock.zone();
    if !desk.state().agenda.started_by_hand(&due.task, &zone) {
        // It has begun by itself in the meantime.
        return Ok(());
    }
    desk.agenda_has_changed(std::slice::from_ref(&due.task))?;
    desk.begin(Wish::ByHand(known.file.task)).map(drop)
}

async fn warm_up(desk: Arc<Desk>, due: Due) {
    let Ok(known) = desk.task(&due.task) else { return };
    let Ok(models) = desk.models_for(known.file.task.models.as_deref()).await else { return };
    get_ready(&models).await;
}

/// Has the models loaded that will be asked in any case.
pub async fn get_ready(models: &Models) {
    for model in [&models.decide, &models.see].into_iter().flatten() {
        if let Err(error) = model.warm_up().await {
            tracing::warn!(model = model.name(), %error, "a model is not ready");
        }
    }
}

/// The same notice on the phone, if the owner wants that and the phone is there.
async fn on_phone(desk: &Desk, due: &Due, notice: Notice) -> Option<Choice> {
    if !desk.state().settings.notice_on_phone {
        return None;
    }
    let wanted = desk.task(&due.task).ok()?.file.task.phone;
    let phones = desk.world.phones.list();
    let phone =
        wanted.or_else(|| if let [only] = phones.as_slice() { Some(only.id.clone()) } else { None })?;
    let handset = desk.talk_to(&phone).await.ok()?;
    let mut posted = handset.notice(&notice).await.ok()?;
    Some(match posted.answer().await {
        Answer::Skip => Choice::Skip,
        Answer::Later => Choice::Later,
        Answer::StartNow => Choice::StartNow,
    })
}

/// Tells the owner how a run has ended if they should know. What went well needs no notice.
pub fn after(desk: &Arc<Desk>, run: &Run, was_due: bool) {
    let title = plain(&run.title, 80);
    let (title, why) = match &run.outcome {
        Some(Outcome::NeedsYou(why)) => (format!("“{title}” needs you"), why),
        Some(Outcome::Money(why)) => (format!("“{title}” came upon money and stopped"), why),
        // Whoever has started it by hand is watching.
        Some(Outcome::Failed(why)) if was_due => (format!("“{title}” did not work"), why),
        Some(Outcome::Skipped(why)) if was_due => (format!("“{title}” was left out"), why),
        _ => return,
    };
    let notice = DesktopNotice { title, text: plain(why, 300), buttons: Vec::new(), stays: false };
    let desk = desk.clone();
    tokio::spawn(async move {
        if let Some(notice) = desk.world.desktop.notice(notice).await {
            notice.leave();
        }
    });
}

/// Something was missed while the laptop slept.
pub async fn missed(desk: &Desk, due: &Due) {
    let time = desk.world.clock.zone().to_datetime(due.at).strftime("%-d %B at %H:%M");
    let notice = DesktopNotice {
        title: format!("“{}” was left out", plain(&due.title, 80)),
        text: format!("It was due on {time}, when this computer was asleep or off."),
        buttons: Vec::new(),
        stays: false,
    };
    if let Some(notice) = desk.world.desktop.notice(notice).await {
        notice.leave();
    }
}

/// Asks the owner to unlock the phone. The notice goes when the answer is dropped.
pub async fn please_unlock(desk: &Desk, title: &str) -> Option<Box<dyn OnDesktop>> {
    let notice = DesktopNotice {
        title: "Please unlock your phone".to_owned(),
        text: format!("“{}” is waiting for it.", plain(title, 80)),
        buttons: Vec::new(),
        stays: true,
    };
    desk.world.desktop.notice(notice).await
}

/// Tells the owner that their phone has not accepted its code. Once, since the code is not sent again.
pub fn code_was_refused(desk: &Arc<Desk>, why: &Failure) {
    let text = format!("{} {}", why.what, why.hint.as_deref().unwrap_or_default());
    let notice = DesktopNotice {
        title: "Your phone is still locked".to_owned(),
        text: text.trim_end().to_owned(),
        buttons: Vec::new(),
        stays: true,
    };
    let desk = desk.clone();
    tokio::spawn(async move {
        if let Some(notice) = desk.world.desktop.notice(notice).await {
            notice.leave();
        }
    });
}

/// Asks the owner whether a run may do something. The answer goes to the desk.
pub async fn question(desk: &Desk, run: &RunId, title: &str, what: &str) {
    let notice = DesktopNotice {
        title: format!("“{}” asks: may it?", plain(title, 60)),
        text: what.to_owned(),
        buttons: vec![(Choice::Allow, "Allow"), (Choice::Refuse, "Do not")],
        stays: true,
    };
    let Some(mut notice) = desk.world.desktop.notice(notice).await else { return };
    let yes = match notice.choice().await {
        Some(Choice::Allow) => true,
        Some(Choice::Refuse) => false,
        _ => return,
    };
    // Somebody else may have been quicker.
    let _ = desk.answer(run, yes);
}
