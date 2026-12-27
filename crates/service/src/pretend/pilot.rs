//! Does a few things on the made-up phone by rote, so that there is something to see: steps, a question, a refusal.

use std::time::Duration;

use async_trait::async_trait;
use tactotum_core::demonstration::Demonstration;
use tactotum_core::gesture::{Gesture, Target};
use tactotum_core::guard::{Guard, Refusal};
use tactotum_core::phone::App;
use tactotum_core::ports::Phone;
use tactotum_core::route::Route;
use tactotum_core::run::{Effort, Outcome, Source, Step};
use tactotum_core::screen::{NodeId, Screen};
use tactotum_core::task::Allowed;
use tactotum_pilot::{Company, Job, Lesson, Models, Report, RouteNews, Stop};
use tokio::time::Instant;

use crate::words;
use crate::world::Pilot;

/// How long it pretends to think.
const THOUGHT: Duration = Duration::from_millis(700);

/// Knows a handful of tasks by heart.
#[derive(Debug, Clone, Copy)]
pub struct PretendPilot;

/// One thing to do.
enum Move {
    Open(&'static str, &'static str),
    /// Tap whatever says this.
    Tap(&'static str),
    /// Ask first.
    May(&'static str),
}

/// What to do for which word in the instructions, and what to say at the end.
const BY_HEART: &[(&str, &[Move], &str)] = &[
    (
        "lumen",
        &[Move::Open("com.example.lumen", "Lumen"), Move::Tap("Living room"), Move::Tap("Ceiling lamp")],
        "The ceiling lamp in the living room is on.",
    ),
    ("gems", &[Move::Open("com.example.gems", "Gems")], "The daily reward has been collected."),
    (
        "chatter",
        &[Move::Open("com.example.chatter", "Chatter"), Move::May("Send “Good morning!” to Ada in Chatter")],
        "Ada has got a good morning.",
    ),
    ("bank", &[Move::Open("com.example.examplebank", "Example Bank")], "The balance has been looked at."),
];

struct Doing<'a> {
    phone: &'a dyn Phone,
    guard: &'a Guard,
    company: &'a dyn Company,
    allowed: &'a Allowed,
    steps: Vec<Step>,
    effort: Effort,
}

impl Doing<'_> {
    async fn think(&mut self) {
        self.company.busy("Asking the model");
        tokio::time::sleep(THOUGHT).await;
        self.effort.questions += 1;
        self.effort.steps_decided += 1;
        self.effort.tokens_read += 900;
        self.effort.tokens_written += 40;
        self.company.effort(self.effort);
    }

    async fn go(&mut self, step: &Move) -> Result<(), Outcome> {
        let lost = |error: tactotum_core::ports::PhoneError| Outcome::Failed(error.to_string());
        let begun = Instant::now();
        self.think().await;
        let screen = self.phone.look().await.map_err(lost)?;
        let (gesture, what, node) = match step {
            Move::Open(package, label) => {
                (Gesture::Open { package: (*package).to_owned() }, format!("Opened {label}"), None)
            }
            Move::Tap(text) => {
                let node = find(&screen, text)
                    .ok_or_else(|| Outcome::Failed(format!("There is no “{text}” on the screen.")))?;
                (Gesture::Tap(Target::Node(node)), format!("Tapped “{text}”"), Some(node))
            }
            Move::May(what) => {
                return if self.allowed.send || self.company.may(what).await {
                    Ok(())
                } else {
                    Err(Outcome::NeedsYou("It was not allowed to send anything.".to_owned()))
                };
            }
        };
        let decided = begun.elapsed();
        let cleared = self.guard.clear(&screen, gesture, self.allowed).map_err(|refusal| match refusal {
            Refusal::App { .. } | Refusal::Money(_) => Outcome::Money(refusal.to_string()),
            _ => Outcome::NeedsYou(refusal.to_string()),
        })?;
        let number = self.steps.len() as u32 + 1;
        let picture = self.company.before(number);
        self.phone.act(&cleared).await.map_err(lost)?;
        let settled = self.phone.settle(Duration::from_millis(150), Duration::from_secs(3)).await;
        settled.map_err(lost)?;
        let touched = node.and_then(|node| screen.node(node)).map(|node| node.bounds);
        let step = Step {
            number,
            at_millis: 0,
            what,
            why: Some("It is what comes next.".to_owned()),
            source: Source::Model,
            package: screen.package.clone(),
            place: touched.map(tactotum_core::screen::Rect::centre),
            touched,
            screen: screen.size,
            decided_millis: decided.as_millis() as u64,
            acted_millis: begun.elapsed().saturating_sub(decided).as_millis() as u64,
            picture,
        };
        self.company.step(&step);
        self.steps.push(step);
        Ok(())
    }
}

/// Whatever says this, or the switch beside it.
fn find(screen: &Screen, text: &str) -> Option<NodeId> {
    let (label, node) = screen.iter().find(|(_, node)| node.text == text || node.description == text)?;
    let switch = screen.iter().find(|(_, other)| other.checkable && other.parent == node.parent);
    Some(switch.map_or(label, |(id, _)| id))
}

#[async_trait]
impl Pilot for PretendPilot {
    async fn run(
        &self,
        job: Job,
        phone: &dyn Phone,
        _models: &Models,
        guard: &Guard,
        company: &dyn Company,
        stop: &Stop,
    ) -> Report {
        let words = job.instructions.to_lowercase();
        let known = BY_HEART.iter().find(|(word, ..)| words.contains(word));
        let allowed = &job.allowed;
        let mut doing =
            Doing { phone, guard, company, allowed, steps: Vec::new(), effort: Effort::default() };
        let done = async {
            let Some((_, moves, result)) = known else {
                doing.think().await;
                return Outcome::Failed(
                    "This model is only made up and does not know how to do that.".to_owned(),
                );
            };
            for step in *moves {
                if let Err(outcome) = doing.go(step).await {
                    return outcome;
                }
            }
            Outcome::Done((*result).to_owned())
        };
        let outcome = tokio::select! {
            why = stop.wanted() => Outcome::Stopped(why),
            outcome = done => outcome,
        };
        let went_well = matches!(outcome, Outcome::Done(_));
        let remembers = job.memory.as_ref().filter(|_| went_well);
        let page = remembers.map(|memory| {
            let lines = memory.notebook.text.lines().filter(|line| line.starts_with("- ")).count();
            format!("# What is known\n\n- Collected {} times so far.\n", lines.max(memory.journal.len()) + 1)
        });
        Report {
            journal: remembers
                .map(|_| "Opened Gems and collected the daily reward. All went well.".to_owned()),
            notebook: page,
            outcome,
            steps: doing.steps,
            effort: doing.effort,
            route: RouteNews::Same,
            models: vec!["made-up-vl:8b".to_owned()],
        }
    }

    async fn learn(&self, shown: &Demonstration, _apps: &[App], _models: &Models) -> Lesson {
        let steps: Vec<String> = shown.moments.iter().map(words::shown).collect();
        let instructions = steps
            .iter()
            .map(|step| {
                step.replacen("Tapped", "Tap", 1)
                    .replacen("Opened", "Open", 1)
                    .replacen("Pressed", "Press", 1)
                    + "."
            })
            .collect::<Vec<_>>()
            .join("\n");
        Lesson {
            title: "What you have shown".to_owned(),
            instructions,
            doubts: vec!["Should it always be the same one, or whatever is on top of the list?".to_owned()],
            steps,
            route: Route::default(),
        }
    }
}
