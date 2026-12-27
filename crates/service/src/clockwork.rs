//! Waits for the next thing that is due, and has it done.

use std::sync::Arc;

use jiff::Timestamp;
use tactotum_core::run::{Effort, Outcome, Run};
use tactotum_core::task::TaskId;
use tactotum_protocol::{Due, Failure};

use crate::agenda::Event;
use crate::desk::Desk;
use crate::notices;
use crate::runner::Wish;
use crate::store::told;

/// Old things are thrown away at least this often, even if nothing runs.
const TIDY: jiff::SignedDuration = jiff::SignedDuration::from_hours(6);

/// Runs until the service ends. Sleeps until something is due, and wakes up early only if the agenda changes, the
/// clock is set or the laptop wakes up.
pub async fn run(desk: Arc<Desk>) {
    let mut tidy_at = desk.now();
    loop {
        let now = desk.now();
        if now >= tidy_at {
            if let Err(failure) = desk.tidy() {
                tracing::warn!(%failure, "could not tidy up");
            }
            tidy_at = now.checked_add(TIDY).unwrap_or(now);
        }
        if let Err(failure) = look(&desk) {
            // Without the marks, a task could be done twice, so nothing was begun.
            tracing::error!(%failure, "the agenda could not be written down");
            desk.tell(tactotum_protocol::News::Problem(failure));
        }
        let (rules, zone) = (desk.rules(), desk.world.clock.zone());
        let next = desk.state().agenda.next_poll(&zone, rules);
        // Tidying is no reason to wake a laptop. A notice is: until the task begins, the Wi-Fi comes back.
        let wake = next.is_some_and(|next| next <= tidy_at) && desk.state().settings.wake_computer;
        let then = next.map_or(tidy_at, |next| next.min(tidy_at));
        tokio::select! {
            () = desk.world.clock.wait_until(then, wake) => {}
            () = desk.agenda_changed.notified() => {}
            () = desk.left() => return,
        }
    }
}

fn look(desk: &Arc<Desk>) -> Result<(), Failure> {
    desk.end_pause_in_time()?;
    let (now, zone, rules) = (desk.now(), desk.world.clock.zone(), desk.rules());
    let events = desk.state().agenda.poll(now, &zone, rules);
    if events.is_empty() {
        return Ok(());
    }
    // First it is written down that they were dealt with, and then they are.
    let tasks: Vec<TaskId> = events.iter().map(|event| due_of(event).task.clone()).collect();
    desk.agenda_has_changed(&tasks)?;
    for event in events {
        match event {
            Event::Soon(due) => drop(tokio::spawn(notices::soon(desk.clone(), due))),
            Event::Start { due, late } => {
                tracing::debug!(task = due.task.0, late, "a task is due");
                let task = desk.task(&due.task)?.file.task;
                desk.begin(Wish::Due { task, due })?;
            }
            Event::Missed(due) => {
                write_down_as_missed(desk, &due, now)?;
                let desk = desk.clone();
                tokio::spawn(async move { notices::missed(&desk, &due).await });
            }
        }
    }
    Ok(())
}

const fn due_of(event: &Event) -> &Due {
    match event {
        Event::Soon(due) | Event::Missed(due) | Event::Start { due, .. } => due,
    }
}

/// So that it can be seen later that there should have been a run.
fn write_down_as_missed(desk: &Desk, due: &Due, now: Timestamp) -> Result<(), Failure> {
    let task = desk.task(&due.task)?.file.task;
    let run = Run {
        id: desk.store.database.new_run_id(now).map_err(told)?,
        task: Some(task.id),
        title: task.title,
        instructions: task.instructions,
        phone: task.phone.unwrap_or_default(),
        started: due.at,
        ended: Some(now),
        outcome: Some(Outcome::Skipped("This computer was asleep or off at that time.".to_owned())),
        effort: Effort::default(),
        film: false,
        models: Vec::new(),
    };
    desk.store.database.put_run(&run).map_err(told)?;
    desk.tell(tactotum_protocol::News::Ended(Box::new(run)));
    desk.tell(tactotum_protocol::News::Tasks);
    desk.attention_has_changed();
    Ok(())
}
