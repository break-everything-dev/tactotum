//! A run, looked at afterwards or while it goes on: every step, why it was done, and how long it took.

use std::fmt::Write as _;

use serde::Serialize;
use tactotum_core::run::{Effort, Run, Source, Step};
use tactotum_core::screen::Size;
use tactotum_protocol::{Reply, RunCard};

use super::day::went;
use super::known::Known;
use super::tasks::sentence;
use super::time::{lasts, moment};

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    pub loaded: bool,
    /// Why there is nothing to see.
    pub trouble: String,
    pub run: String,
    /// The task that it belonged to, if that is still there.
    pub task: String,
    pub phone: String,
    pub title: String,
    /// `Today at 07:30, 14 seconds`
    pub when: String,
    pub touched: &'static str,
    pub how: String,
    pub report: String,
    pub bad: bool,
    /// It is still going on.
    pub live: bool,
    pub busy: String,
    pub instructions: String,
    /// The same without leaving anything out, for doing it again or making a task of it.
    pub words: String,
    pub steps: Vec<StepRow>,
    /// How the steps were found, and what it took.
    pub effort: String,
    /// How long all of it is, in milliseconds.
    pub length: f64,
    pub film: String,
    /// The same as an address, for another player.
    pub film_url: String,
    pub kept: bool,
    /// When it will be thrown away.
    pub until: String,
}

/// One step.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepRow {
    pub key: String,
    pub number: u32,
    pub what: String,
    pub why: String,
    /// `By heart`, `Thought about it`, `By hand`
    pub source: &'static str,
    /// It was known already.
    pub known: bool,
    pub took: String,
    /// When it was done, in milliseconds since the beginning, and the same in words.
    pub at: f64,
    pub clock: String,
    /// The same as a share of the whole.
    pub share: f64,
    /// There is a picture from just before.
    pub picture: bool,
    /// Where the finger went, and what it touched, as shares of the glass.
    pub spot: Option<Spot>,
    /// Something comes before it, and after it.
    pub above: bool,
    pub below: bool,
}

/// A place on the glass, and the thing around it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub left: f64,
    pub top: f64,
    pub wide: f64,
    pub high: f64,
}

/// A run as the page knows it: what the service has said about it when it was asked.
pub type Asked = Option<Result<RunCard, String>>;

/// The page for what was asked. What still goes on is shown as everybody else knows it, too.
pub fn view(asked: &Asked, known: &Known) -> View {
    let card = match asked {
        None => return View::default(),
        Some(Err(why)) => return View { loaded: true, trouble: why.clone(), ..View::default() },
        Some(Ok(card)) => card,
    };
    let live = known.live(&card.run.id);
    let ended = known.runs.iter().flatten().find(|run| run.id == card.run.id);
    let run = live.map(|live| &live.run).or(ended).unwrap_or(&card.run);
    let steps = live.map_or(&card.steps, |live| &live.steps);
    let went = went(run);
    let length = length(run, steps, known);
    let last = steps.len().saturating_sub(1);
    let ends = live.is_none() && (card.end_picture || card.film.is_some());
    View {
        loaded: true,
        trouble: String::new(),
        run: run.id.0.clone(),
        task: run
            .task
            .as_ref()
            .filter(|task| known.task(&task.0).is_some())
            .map(|task| task.0.clone())
            .unwrap_or_default(),
        phone: known.phone_of(run),
        title: run.title.clone(),
        when: when(run, known),
        touched: went.touched,
        how: went.how,
        report: went.report,
        bad: went.trouble,
        live: live.is_some(),
        busy: live.map(|live| known.busy_with(live)).unwrap_or_default(),
        instructions: if run.instructions.trim() == run.title.trim() {
            String::new()
        } else {
            run.instructions.clone()
        },
        words: run.instructions.clone(),
        steps: steps
            .iter()
            .enumerate()
            .map(|(place, step)| row(step, length, place > 0, ends || place < last))
            .chain(ends.then(|| end(card, length, !steps.is_empty())))
            .collect(),
        effort: effort(&run.effort, &run.models),
        length,
        film: card.film.clone().unwrap_or_default(),
        film_url: card.film.as_deref().map(file_url).unwrap_or_default(),
        kept: card.kept,
        until: match card.until {
            _ if card.kept => "Kept until you delete it.".into(),
            Some(until) => format!("Will be thrown away {}.", known.now.when(until)),
            None => String::new(),
        },
    }
}

/// Takes in what the service says about a run.
pub fn asked(answer: Result<Reply, tactotum_protocol::Failure>) -> Asked {
    match answer {
        Ok(Reply::Run(card)) => Some(Ok(*card)),
        Ok(_) => None,
        Err(why) => Some(Err(super::shell::say(&why))),
    }
}

fn when(run: &Run, known: &Known) -> String {
    let began = sentence(&known.now.when(run.started));
    match run.ended {
        Some(ended) => {
            let took = lasts((ended.as_second() - run.started.as_second()).max(0).unsigned_abs());
            format!("{began}, {took}")
        }
        None => format!("Began {}", known.now.ago(run.started)),
    }
}

/// How long the time line has to be. The last step may have been noted down a little after the end.
fn length(run: &Run, steps: &[Step], known: &Known) -> f64 {
    let ended = run.ended.unwrap_or(known.now.at);
    let took = (ended.as_millisecond() - run.started.as_millisecond()).max(1);
    let last = steps.iter().map(|step| step.at_millis + step.acted_millis).max().unwrap_or(0);
    (took as f64).max(last as f64)
}

fn row(step: &Step, length: f64, above: bool, below: bool) -> StepRow {
    let known = step.source == Source::Route;
    let took = if step.decided_millis < 100 {
        moment(step.acted_millis)
    } else {
        format!("{} to decide, {} to do", moment(step.decided_millis), moment(step.acted_millis))
    };
    StepRow {
        key: step.number.to_string(),
        number: step.number,
        what: step.what.clone(),
        why: step.why.clone().unwrap_or_default(),
        source: match step.source {
            Source::Route => "By heart",
            Source::Model => "Thought about it",
            Source::Hand => "By hand",
        },
        known,
        took,
        at: step.at_millis as f64,
        clock: clock(step.at_millis),
        share: (step.at_millis as f64 / length).clamp(0.0, 1.0),
        picture: step.picture,
        spot: spot(step),
        above,
        below,
    }
}

/// What was on the screen when it was over, as if it were a step.
fn end(card: &RunCard, length: f64, above: bool) -> StepRow {
    StepRow {
        key: "end".into(),
        number: 0,
        what: "How it ended".into(),
        why: String::new(),
        source: "",
        known: true,
        took: String::new(),
        at: length,
        clock: clock(length as u64),
        share: 1.0,
        picture: card.end_picture,
        spot: None,
        above,
        below: false,
    }
}

/// The path of a file as an address, in which only letters, digits and a few signs may stand as they are.
fn file_url(path: &str) -> String {
    let mut url = String::from("file://");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            url.push(byte.into());
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

/// `0:04`
pub fn clock(millis: u64) -> String {
    let seconds = millis / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn spot(step: &Step) -> Option<Spot> {
    let Size { width, height } = step.screen;
    if width <= 0 || height <= 0 {
        return None;
    }
    let (across, down) = (f64::from(width), f64::from(height));
    let place = step.place?;
    let around = step.touched;
    let (x, y) = (f64::from(place.x) / across, f64::from(place.y) / down);
    Some(Spot {
        x,
        y,
        left: around.map_or(x, |thing| f64::from(thing.left) / across),
        top: around.map_or(y, |thing| f64::from(thing.top) / down),
        wide: around.map_or(0.0, |thing| f64::from(thing.right - thing.left) / across),
        high: around.map_or(0.0, |thing| f64::from(thing.bottom - thing.top) / down),
    })
}

fn effort(effort: &Effort, models: &[String]) -> String {
    let steps = effort.steps_known + effort.steps_decided;
    if steps == 0 {
        return String::new();
    }
    let known = match effort.steps_known {
        known if known == steps => "It knew the whole way by heart".into(),
        0 => "It had to find the way".into(),
        known => format!("It knew {known} of {steps} steps by heart"),
    };
    match (effort.questions, models) {
        (0, _) | (_, []) => format!("{known} and asked no model."),
        (1, [model, ..]) => format!("{known} and asked {model} once."),
        (2, [model, ..]) => format!("{known} and asked {model} twice."),
        (questions, [model]) => format!("{known} and asked {model} {questions} times."),
        (questions, many) => format!("{known} and asked {} {questions} times.", many.join(" and ")),
    }
}

#[cfg(test)]
mod tests {
    use tactotum_core::screen::{Point, Rect};

    use super::*;

    #[test]
    fn a_place_on_the_screen_is_found_in_a_picture_of_any_size() {
        let mut step = Step {
            number: 1,
            at_millis: 61_500,
            what: String::new(),
            why: None,
            source: Source::Route,
            package: String::new(),
            place: Some(Point { x: 540, y: 600 }),
            touched: Some(Rect { left: 0, top: 480, right: 1080, bottom: 720 }),
            screen: Size { width: 1080, height: 2400 },
            decided_millis: 0,
            acted_millis: 0,
            picture: true,
        };
        let spot = spot(&step).unwrap();
        assert!((spot.x - 0.5).abs() < 1e-9 && (spot.y - 0.25).abs() < 1e-9);
        assert!((spot.wide - 1.0).abs() < 1e-9 && (spot.high - 0.1).abs() < 1e-9);
        assert_eq!(clock(step.at_millis), "1:01");
        step.screen = Size::default();
        assert_eq!(super::spot(&step), None, "older runs do not say how large the screen was");
    }

    #[test]
    fn a_film_can_lie_in_a_folder_with_any_name() {
        assert_eq!(
            file_url("/home/ada/my films/50%#ü.mp4"),
            "file:///home/ada/my%20films/50%25%23%C3%BC.mp4"
        );
    }

    #[test]
    fn what_it_took_is_said_in_one_sentence() {
        let models = ["example-vl:8b".to_owned()];
        let took = |steps_known, steps_decided, questions| {
            effort(&Effort { steps_known, steps_decided, questions, ..Effort::default() }, &models)
        };
        assert_eq!(took(5, 0, 0), "It knew the whole way by heart and asked no model.");
        assert_eq!(took(2, 2, 2), "It knew 2 of 4 steps by heart and asked example-vl:8b twice.");
        assert_eq!(took(0, 7, 8), "It had to find the way and asked example-vl:8b 8 times.");
        assert_eq!(took(0, 0, 0), "");
    }
}
