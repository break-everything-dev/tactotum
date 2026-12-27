//! The real pilot. Only what was shown is put into words by rote, until the pilot can do that as well.

use async_trait::async_trait;
use tactotum_core::demonstration::Demonstration;
use tactotum_core::guard::Guard;
use tactotum_core::phone::App;
use tactotum_core::ports::Phone;
use tactotum_core::route::Route;
use tactotum_pilot::{Company, Job, Lesson, Models, Report, Stop};

use crate::real::RealPilot;
use crate::words;
use crate::world::Pilot;

#[derive(Debug, Clone, Copy)]
pub struct PretendPilot;

#[async_trait]
impl Pilot for PretendPilot {
    async fn run(
        &self,
        job: Job,
        phone: &dyn Phone,
        models: &Models,
        guard: &Guard,
        company: &dyn Company,
        stop: &Stop,
    ) -> Report {
        RealPilot.run(job, phone, models, guard, company, stop).await
    }

    async fn learn(&self, shown: &Demonstration, _apps: &[App], _models: &Models) -> Lesson {
        let steps: Vec<String> = shown.moments.iter().map(words::shown).collect();
        let as_order = |step: &String| {
            let step = step.replacen("Tapped", "Tap", 1).replacen("Opened", "Open", 1);
            step.replacen("Pressed", "Press", 1) + "."
        };
        Lesson {
            title: "What you have shown".to_owned(),
            instructions: steps.iter().map(as_order).collect::<Vec<_>>().join("\n"),
            doubts: vec!["Should it always be the same one, or whatever is on top of the list?".to_owned()],
            steps,
            route: Route::default(),
        }
    }
}
