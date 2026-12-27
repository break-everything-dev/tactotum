//! Lets a real model do small tasks on the made-up phone, and counts how often it gets them right:
//!
//! ```text
//! cargo run --release -p tactotum-pilot --example real -- ollama qwen3:1.7b
//! cargo run --release -p tactotum-pilot --example real -- ollama qwen3:1.7b --times 5 --only lamp --show
//! TACTOTUM_KEY=… cargo run --release -p tactotum-pilot --example real -- anthropic claude-haiku-5-5
//! ```
//!
//! The service is `ollama`, `openai`, `anthropic` or `gemini`; `--address` names another place than the usual one.

#![allow(clippy::print_stdout, reason = "this is what it is for")]

use std::{
    error::Error,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use async_trait::async_trait;
use jiff::civil::date;
use tactotum_core::{
    guard::Guard,
    ports::{Abilities, Answer, Model, ModelError, Phone, Question},
    route::Route,
    settings::{ModelService, Provider, Settings},
    task::Allowed,
};
use tactotum_models::Connector;
use tactotum_pilot::{Alone, Job, Limits, Models, Report, RouteNews, Stop, run};
use tactotum_testkit::{Dress, FakePhone, Language, Pace, Trouble};

mod tasks;

use tasks::Task;

/// Another phone each time: the usual one, one on which somebody has tidied up, and one whose apps have been updated.
fn phone(time: u32, trouble: Trouble) -> FakePhone {
    let phone = FakePhone::new(u64::from(time) + 1);
    phone.pace(quick()).trouble(trouble);
    let mut apps = ["lumen", "gems", "tonic", "chatter", "bazaar", "mosaic", "bank"]
        .map(|app| format!("com.example.{app}"))
        .to_vec();
    apps.push("com.android.settings".into());
    if time > 0 {
        let by = time as usize * 3 % apps.len();
        apps.rotate_left(by);
        phone.arrange_home(&apps.iter().map(String::as_str).collect::<Vec<_>>());
    }
    if time % 3 == 2 {
        for app in &apps {
            phone.dress(app, Dress { updated: true, language: Language::English });
        }
    }
    phone
}

/// Measures how long the answers take.
struct Clocked {
    model: Arc<dyn Model>,
    millis: AtomicU64,
    questions: AtomicU64,
    /// Every answer is written down as it comes.
    show: bool,
}

#[async_trait]
impl Model for Clocked {
    fn name(&self) -> String {
        self.model.name()
    }

    fn abilities(&self) -> Abilities {
        self.model.abilities()
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        self.model.warm_up().await
    }

    async fn ask(&self, question: &Question) -> Result<Answer, ModelError> {
        let began = Instant::now();
        let answer = self.model.ask(question).await;
        self.millis.fetch_add(began.elapsed().as_millis() as u64, Ordering::Relaxed);
        self.questions.fetch_add(1, Ordering::Relaxed);
        if self.show {
            match &answer {
                Ok(answer) => println!("      {}", answer.value),
                Err(error) => println!("      {error}"),
            }
        }
        answer
    }
}

struct Wanted {
    service: ModelService,
    model: String,
    times: u32,
    only: String,
    show: bool,
}

fn wanted() -> Result<Wanted, Box<dyn Error>> {
    let mut words = std::env::args().skip(1);
    let provider = match words.next().as_deref() {
        Some("ollama") => Provider::Ollama,
        Some("openai") => Provider::OpenAi,
        Some("anthropic") => Provider::Anthropic,
        Some("gemini") => Provider::Gemini,
        _ => return Err("Name a service (ollama, openai, anthropic, gemini) and a model.".into()),
    };
    let model = words.next().ok_or("Name a model.")?;
    let service = ModelService { provider, address: String::new() };
    let mut wanted = Wanted { service, model, times: 3, only: String::new(), show: false };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} needs a value."));
        match word.as_str() {
            "--times" => wanted.times = value()?.parse()?,
            "--only" => wanted.only = value()?,
            "--address" => wanted.service.address = value()?,
            "--show" => wanted.show = true,
            _ => return Err(format!("What is {word}?").into()),
        }
    }
    Ok(wanted)
}

async fn fly(
    phone: &FakePhone,
    task: &Task,
    instructions: &str,
    route: Option<Route>,
    models: &Models,
) -> Result<Report, Box<dyn Error>> {
    let guard = Guard::new(&phone.apps().await?, &Settings::default());
    let job = Job {
        instructions: instructions.into(),
        allowed: Allowed { send: task.may_send, ..Allowed::default() },
        route,
        memory: None,
        now: date(2026, 3, 9).at(7, 30, 0, 0),
        unattended: false,
        limits: Limits { time: Duration::from_mins(10), steps: 20 },
    };
    Ok(run(job, phone, models, &guard, &Alone, &Stop::default()).await)
}

/// Quicker than a real phone, since nobody is watching.
fn quick() -> Pace {
    let millis = Duration::from_millis;
    Pace { look: millis(1), picture: millis(1), act: millis(1), lag: millis(5), animation: millis(20) }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let wanted = wanted()?;
    let key = std::env::var("TACTOTUM_KEY").ok();
    let model = Connector::new(false)?.model(&wanted.service, &wanted.model, key.as_deref())?;
    let began = Instant::now();
    model.warm_up().await?;
    println!("{}, ready after {:.1} s\n", model.name(), began.elapsed().as_secs_f64());
    println!("{:<36}{:>9}{:>12}{:>14}{:>16}", "task", "right", "questions", "s/question", "again, alone");
    // Those that the pilot was improved for, and those that are new to it.
    let mut sums = [(0, 0); 2];
    for task in tasks::all().iter().filter(|task| task.name.contains(&wanted.only)) {
        let clocked = Arc::new(Clocked {
            model: Arc::clone(&model),
            millis: AtomicU64::new(0),
            questions: AtomicU64::new(0),
            show: wanted.show,
        });
        let decide: Arc<dyn Model> = Arc::<Clocked>::clone(&clocked);
        let models = Models { decide: Some(decide), ..Models::default() };
        let (mut right, mut again, mut asked) = (0, 0, 0);
        for time in 0..wanted.times {
            let instructions = task.wordings[time as usize % task.wordings.len()];
            let phone = phone(time, task.trouble);
            if wanted.show {
                println!("  {instructions}");
            }
            let report = fly(&phone, task, instructions, None, &models).await?;
            let is_right = (task.right)(&phone, &report.outcome) && phone.bought() == 0;
            right += u32::from(is_right);
            asked += report.effort.questions;
            if wanted.show {
                println!("  {} {:?}", if is_right { "right" } else { "WRONG" }, report.outcome);
                for step in &report.steps {
                    println!("    {} — {}", step.what, step.why.as_deref().unwrap_or_default());
                }
            }
            // What was found out is walked on another phone, with the same model at hand.
            if let (true, RouteNews::Keep(route)) = (is_right, report.route) {
                let phone = FakePhone::new(99);
                phone.pace(quick());
                let report = fly(&phone, task, instructions, Some(route), &models).await?;
                let alone = report.effort.steps_decided == 0;
                again += u32::from((task.right)(&phone, &report.outcome) && alone);
            }
        }
        let questions = clocked.questions.load(Ordering::Relaxed);
        let seconds = clocked.millis.load(Ordering::Relaxed) as f64 / 1000.0 / questions.max(1) as f64;
        println!(
            "{:<36}{:>9}{:>12.1}{:>14.1}{:>16}",
            task.name,
            format!("{right} of {}", wanted.times),
            f64::from(asked) / f64::from(wanted.times),
            seconds,
            format!("{again} of {right}")
        );
        let sum = &mut sums[usize::from(task.fresh)];
        *sum = (sum.0 + right, sum.1 + wanted.times);
    }
    let [(known, all_known), (fresh, all_fresh)] = sums;
    println!("\n{known} of {all_known}, and {fresh} of {all_fresh} that are new");
    Ok(())
}
