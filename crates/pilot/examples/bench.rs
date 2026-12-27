//! What the pilot itself costs, apart from the phone and the model:
//!
//! ```text
//! cargo run --release -p tactotum-pilot --example bench
//! ```
//!
//! The made-up phone answers at once here, and the model has its answers ready, so what is left is our own work. The
//! second table lets the phone take its usual time and shows how long a run would feel.

#![allow(clippy::print_stdout, reason = "this is what it is for")]

use std::{
    error::Error,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use jiff::civil::date;
use serde_json::{Value, json};
use tactotum_core::{
    gesture::{Gesture, Target},
    guard::Guard,
    ports::{Model, Part, Phone, Question},
    route::Route,
    screen::{Node, NodeId, Screen},
    settings::Settings,
    task::Allowed,
};
use tactotum_pilot::{Alone, Job, Limits, Models, Report, RouteNews, Stop, run};
use tactotum_testkit::{FakePhone, Pace, ScriptedModel};

const TASKS: [(&str, &[&str]); 3] = [
    (
        "Turn on the ceiling lamp in the living room.",
        &[
            r#"[{"act":"open","app":"Lumen"}]"#,
            r#"[{"act":"tap","on":"Living room"}]"#,
            r#"[{"act":"tap","on":"Ceiling lamp"}]"#,
            r#"[{"act":"done","say":"It is on."}]"#,
        ],
    ),
    (
        "Collect the daily reward in Gem Garden.",
        &[
            r#"[{"act":"open","app":"Gem Garden"}]"#,
            r#"[{"act":"tap","on":"\"Daily reward\""}]"#,
            r#"[{"act":"tap","on":"Collect"}]"#,
            r#"[{"act":"done","say":"It has been collected."}]"#,
        ],
    ),
    (
        "Play Evening calm in Tonic.",
        &[
            r#"[{"act":"open","app":"Tonic"}]"#,
            r#"[{"act":"scroll","way":"down"}]"#,
            r#"[{"act":"tap","on":"Evening calm"}]"#,
            r#"[{"act":"tap","on":"\"Play\""}]"#,
            r#"[{"act":"done","say":"It is playing."}]"#,
        ],
    ),
];

fn job(instructions: &str, route: Option<Route>) -> Job {
    Job {
        instructions: instructions.into(),
        allowed: Allowed::default(),
        route,
        memory: None,
        now: date(2026, 3, 9).at(7, 30, 0, 0),
        limits: Limits::default(),
    }
}

fn script(answers: &[&str], takes: Duration) -> Result<Arc<ScriptedModel>, serde_json::Error> {
    let answers: Result<Vec<Value>, _> = answers
        .iter()
        .map(|deeds| Ok(json!({ "why": "it is the way", "do": serde_json::from_str::<Value>(deeds)? })))
        .collect();
    Ok(Arc::new(ScriptedModel::list(answers?).takes(takes)))
}

async fn fly(
    phone: &FakePhone,
    job: Job,
    model: Option<Arc<ScriptedModel>>,
) -> Result<Report, Box<dyn Error>> {
    let guard = Guard::new(&phone.apps().await?, &Settings::default());
    let decide = model.map(|model| -> Arc<dyn Model> { model });
    let models = Models { decide, ..Models::default() };
    Ok(run(job, phone, &models, &guard, &Alone, &Stop::default()).await)
}

fn at_once() -> Pace {
    let nothing = Duration::ZERO;
    Pace { look: nothing, picture: nothing, act: nothing, lag: nothing, animation: nothing }
}

/// So often a known route is walked to get a steady number.
const RUNS: u32 = 50;

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() -> Result<(), Box<dyn Error>> {
    println!("Our own work, with a phone and a model that answer at once\n");
    println!("{:<48}{:>7}{:>16}{:>18}", "task", "steps", "first run", "known route");
    let mut routes = Vec::new();
    let mut questions = Vec::new();
    for (task, answers) in TASKS {
        let model = script(answers, Duration::ZERO)?;
        let phone = FakePhone::default();
        phone.pace(at_once());
        let began = Instant::now();
        let first = fly(&phone, job(task, None), Some(Arc::clone(&model))).await?;
        let first_took = began.elapsed();
        let RouteNews::Keep(route) = first.route else {
            return Err(format!("{task} {:?}", first.outcome).into());
        };
        let phones: Vec<FakePhone> = (0..RUNS).map(|_| FakePhone::default()).collect();
        for phone in &phones {
            phone.pace(at_once());
        }
        let began = Instant::now();
        for phone in &phones {
            fly(phone, job(task, Some(route.clone())), None).await?;
        }
        let steps = first.steps.len() as u32;
        println!(
            "{task:<48}{steps:>7}{:>10.2} ms/step{:>12.2} ms/step",
            millis(first_took) / f64::from(steps),
            millis(began.elapsed()) / f64::from(RUNS * steps)
        );
        questions.extend(model.asked());
        routes.push(route);
    }

    println!(
        "\nA run as it feels, on a phone that takes its usual time and a model that takes 0.8 s for an answer\n"
    );
    println!("{:<48}{:>16}{:>12}{:>18}{:>12}", "task", "first run", "questions", "known route", "questions");
    for ((task, answers), route) in TASKS.iter().zip(&routes) {
        let phone = FakePhone::default();
        let began = tokio::time::Instant::now();
        let first = fly(&phone, job(task, None), Some(script(answers, Duration::from_millis(800))?)).await?;
        let first_took = began.elapsed();
        let phone = FakePhone::default();
        let began = tokio::time::Instant::now();
        let second = fly(&phone, job(task, Some(route.clone())), None).await?;
        println!(
            "{task:<48}{:>14.1} s{:>12}{:>16.2} s{:>12}",
            first_took.as_secs_f64(),
            first.effort.questions,
            began.elapsed().as_secs_f64(),
            second.effort.questions
        );
    }

    questions_in_numbers(&questions);
    guard_in_numbers().await
}

/// How much a model has to read. A token of English has about four letters, and one of our lists about three.
fn questions_in_numbers(questions: &[Question]) {
    let words = |question: &Question| -> String {
        let parts = question.messages.iter().flat_map(|message| &message.parts);
        parts.filter_map(|part| if let Part::Text(text) = part { Some(text.clone()) } else { None }).collect()
    };
    let screens: Vec<usize> = questions
        .iter()
        .map(words)
        .filter_map(|text| {
            let screen = &text[text.rfind("<screen")?..];
            Some(screen[..screen.rfind("</screen>")?].chars().count().div_ceil(3))
        })
        .collect();
    let (Some(least), Some(most)) = (screens.iter().min(), screens.iter().max()) else { return };
    let mean = screens.iter().sum::<usize>() / screens.len();
    println!(
        "\nThe screen in a question: {least} to {most} tokens, {mean} on average (letters divided by three)."
    );
    let whole: usize =
        questions.iter().map(|question| question.instructions.len().div_ceil(4)).max().unwrap_or_default();
    println!("What is the same in every question: {whole} tokens of instructions.");
}

/// How long the guard thinks about a large screen.
async fn guard_in_numbers() -> Result<(), Box<dyn Error>> {
    let phone = FakePhone::default();
    let guard = Guard::new(&phone.apps().await?, &Settings::default());
    let open = guard.clear(
        &phone.look().await?,
        Gesture::Open { package: "com.example.tonic".into() },
        &Allowed::default(),
    )?;
    phone.act(&open).await?;
    phone.settle(Duration::from_millis(100), Duration::from_secs(1)).await?;
    let small = phone.look().await?;
    let mut large = Screen { nodes: Vec::new(), ..small.clone() };
    while large.nodes.len() < 400 {
        let base = large.nodes.len() as u32;
        large.nodes.extend(small.nodes.iter().cloned().map(|mut node| {
            node.parent = node.parent.map(|parent| NodeId(parent.0 + base));
            node
        }));
    }
    // Where money can be spent, the guard has more to read.
    let mut priced = large.clone();
    priced.nodes.push(Node { text: "£24.00 a night".into(), class: "TextView".into(), ..Node::default() });
    println!();
    for (screen, what) in [(&small, ""), (&large, ""), (&priced, ", one of them a price")] {
        const TIMES: u32 = 500;
        let took = Mutex::new(Vec::new());
        for _ in 0..TIMES {
            let began = Instant::now();
            let _ = guard.clear(screen, Gesture::Tap(Target::Node(NodeId(8))), &Allowed::default());
            took.lock().map_err(|_| "poisoned")?.push(began.elapsed());
        }
        let mut took = took.into_inner().map_err(|_| "poisoned")?;
        took.sort();
        println!(
            "The guard on a screen with {} things{what}: {:.3} ms, the slowest of a hundred {:.3} ms.",
            screen.nodes.len(),
            millis(took[took.len() / 2]),
            millis(took[took.len() * 99 / 100])
        );
    }
    Ok(())
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
