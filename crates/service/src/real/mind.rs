//! The real models and the real pilot.

use std::sync::Arc;

use async_trait::async_trait;
use tactotum_core::demonstration::Demonstration;
use tactotum_core::guard::Guard;
use tactotum_core::phone::App;
use tactotum_core::ports::{Model, Phone};
use tactotum_core::settings::{ModelChoice, ModelService};
use tactotum_pilot::{Company, Job, Lesson, Models, Report, Stop};
use tactotum_protocol::{Failure, ModelCard, Secret};

use crate::store::failure;
use crate::world::{Minds, Pilot};

/// Models of real services.
#[derive(Debug, Clone, Copy)]
pub struct RealMinds;

#[async_trait]
impl Minds for RealMinds {
    fn model(&self, _: &ModelService, _: &ModelChoice, _: Option<Secret>) -> Result<Arc<dyn Model>, Failure> {
        Err(not_yet())
    }

    async fn list(&self, _: &ModelService, _: Option<Secret>) -> Result<Vec<ModelCard>, Failure> {
        Err(not_yet())
    }
}

fn not_yet() -> Failure {
    failure("this version cannot ask models yet", None)
}

/// The pilot.
#[derive(Debug, Clone, Copy)]
pub struct RealPilot;

#[async_trait]
impl Pilot for RealPilot {
    async fn run(
        &self,
        job: Job,
        phone: &dyn Phone,
        models: &Models,
        guard: &Guard,
        company: &dyn Company,
        stop: &Stop,
    ) -> Report {
        tactotum_pilot::run(job, phone, models, guard, company, stop).await
    }

    async fn learn(&self, shown: &Demonstration, apps: &[App], models: &Models) -> Lesson {
        tactotum_pilot::learn(shown, apps, models).await
    }
}
