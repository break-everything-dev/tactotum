//! Everything outside of the service that it needs, behind small traits: phones, models, the pilot, the desktop, the
//! keyring and the clock.
//!
//! [`real`](crate::real) has the real ones, `pretend` a made-up phone with a made-up model, and tests put in what
//! they like.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use tactotum_core::demonstration::{Demonstration, Moment};
use tactotum_core::guard::Guard;
use tactotum_core::phone::{App, Phone, PhoneId};
use tactotum_core::ports::{self, Model, ModelError, PhoneError};
use tactotum_core::settings::ModelService;
use tactotum_device::{Answer, Code, Filmed, Frame, Locked, Nearby, News, Notice, Trouble, Work};
use tactotum_models::Tried;
use tactotum_pilot::{Company, Job, Lesson, Models, Report, Stop};
use tactotum_protocol::{Failure, ModelCard, Secret};
use tokio::sync::{broadcast, watch};

/// All of it.
#[derive(Clone)]
pub struct World {
    /// The phones.
    pub phones: Arc<dyn Phones>,
    /// The models.
    pub minds: Arc<dyn Minds>,
    /// Who gets things done.
    pub pilot: Arc<dyn Pilot>,
    /// Notices, and keeping the laptop awake.
    pub desktop: Arc<dyn Desktop>,
    /// Secrets.
    pub keyring: Arc<dyn Keyring>,
    /// The time.
    pub clock: Arc<dyn Clock>,
}

/// The phones that there are. See [`tactotum_device::Phones`].
#[async_trait]
pub trait Phones: Send + Sync {
    /// The phones that are there now.
    fn list(&self) -> Vec<Phone> {
        self.watch().borrow().clone()
    }
    /// Tells whenever a phone comes, goes or changes.
    fn watch(&self) -> watch::Receiver<Vec<Phone>>;
    /// Why there cannot be any, such as a missing `adb`.
    fn trouble(&self) -> Option<Trouble>;
    /// Phones in the Wi-Fi.
    async fn nearby(&self) -> Result<Vec<Nearby>, Trouble>;
    /// Pairs with one.
    async fn pair(&self, address: &str, code: &str) -> Result<(), Trouble>;
    /// Connects to one.
    async fn connect(&self, address: &str) -> Result<(), Trouble>;
    /// Gives up a connection.
    async fn disconnect(&self, phone: &PhoneId) -> Result<(), Trouble>;
    /// The connection to one phone, the same for everybody.
    async fn handset(&self, phone: &PhoneId) -> Result<Arc<dyn Handset>, Trouble>;
}

/// One phone. See [`tactotum_device::Session`].
#[async_trait]
pub trait Handset: ports::Phone {
    /// The same as what the pilot needs.
    fn as_phone(&self) -> &dyn ports::Phone;
    /// What cannot be done with it.
    fn limits(&self) -> Vec<String>;
    /// What happens on it.
    fn news(&self) -> broadcast::Receiver<News>;
    /// Begins to use it.
    async fn begin(&self, work: Work) -> Result<Box<dyn Hold>, Trouble>;
    /// Wakes and unlocks it.
    async fn unlock(&self, code: Option<&Code>) -> Result<(), Locked>;
    /// Locks it.
    async fn lock(&self) -> Result<(), Trouble>;
    /// Watches its screen.
    async fn view(&self, longest: u32) -> Result<Box<dyn View>, Trouble>;
    /// Gets a camera ready, if its screen can be filmed. Nothing is kept before it is told to film.
    fn camera(&self) -> Option<Box<dyn Camera>>;
    /// Shows a notice on it.
    async fn notice(&self, notice: &Notice) -> Result<Box<dyn OnPhone>, Trouble>;
    /// Watches what somebody does on it.
    async fn show(&self) -> Result<Box<dyn Show>, Trouble>;
}

/// We are using the phone. See [`tactotum_device::Working`].
#[async_trait]
pub trait Hold: Send + Sync {
    /// Waits until somebody touches the glass.
    async fn taken_over(&self) -> PhoneError;
    /// Gives the phone back.
    async fn end(self: Box<Self>);
}

/// See [`tactotum_device::Viewer`].
#[async_trait]
pub trait View: Send {
    /// The next frame.
    async fn next(&mut self) -> Option<Frame>;
}

/// See [`tactotum_device::Camera`].
pub trait Camera: Send {
    /// Films from now on.
    fn film(self: Box<Self>, to: &Path, sound: bool) -> Box<dyn Film>;
}

/// See [`tactotum_device::Filming`].
#[async_trait]
pub trait Film: Send + Sync {
    /// How far it is. Zero until the phone has shown its screen.
    fn position(&self) -> Duration;
    /// Ends it.
    async fn finish(self: Box<Self>) -> Result<Filmed, Trouble>;
}

/// See [`tactotum_device::Posted`]. Dropping it takes the notice away.
#[async_trait]
pub trait OnPhone: Send {
    /// Waits for a tap on one of its buttons.
    async fn answer(&mut self) -> Answer;
}

/// See [`tactotum_device::Showing`].
#[async_trait]
pub trait Show: Send {
    /// The next thing that the person does.
    async fn next(&mut self) -> Option<Moment>;
    /// Everything that was shown.
    async fn finish(self: Box<Self>) -> Result<Demonstration, Trouble>;
}

/// Where models come from. `only_here`: no question may leave this computer.
#[async_trait]
pub trait Minds: Send + Sync {
    /// A model of a service, the same one each time. Does not ask it anything yet.
    fn model(
        &self,
        service: &ModelService,
        model: &str,
        key: Option<&Secret>,
        only_here: bool,
    ) -> Result<Arc<dyn Model>, Failure>;
    /// Without one that the owner has chosen, there are none.
    fn are_needed(&self) -> bool {
        true
    }
    /// The models that a service has.
    async fn list(
        &self,
        service: &ModelService,
        key: Option<&Secret>,
        only_here: bool,
    ) -> Result<Vec<ModelCard>, Failure>;
    /// How quick a model is, and whether it can see.
    async fn try_out(&self, model: &dyn Model) -> Result<Tried, ModelError>;
}

/// Gets things done. See [`tactotum_pilot`].
#[async_trait]
pub trait Pilot: Send + Sync {
    /// Does a job.
    async fn run(
        &self,
        job: Job,
        phone: &dyn ports::Phone,
        models: &Models,
        guard: &Guard,
        company: &dyn Company,
        stop: &Stop,
    ) -> Report;
    /// Turns what was shown into instructions.
    async fn learn(&self, shown: &Demonstration, apps: &[App], models: &Models) -> Lesson;
}

/// What a person has chosen in a notice of the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Leave it out this time.
    Skip,
    /// Put it off.
    Later,
    /// Do not wait any longer.
    StartNow,
    /// It may.
    Allow,
    /// It may not.
    Refuse,
}

/// A notice for the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopNotice {
    /// The first line.
    pub title: String,
    /// What stands below.
    pub text: String,
    /// The buttons and what is written on them.
    pub buttons: Vec<(Choice, &'static str)>,
    /// It stays until somebody has seen it.
    pub stays: bool,
}

/// The desktop.
#[async_trait]
pub trait Desktop: Send + Sync {
    /// Whether notices can be seen.
    async fn has_notices(&self) -> bool;
    /// Shows a notice until it is dropped.
    async fn notice(&self, notice: DesktopNotice) -> Option<Box<dyn OnDesktop>>;
    /// Keeps the laptop from going to sleep until the answer is dropped.
    async fn stay_awake(&self, why: &str) -> Option<Box<dyn Send>>;
}

/// A notice on the desktop. Dropping it takes it away.
#[async_trait]
pub trait OnDesktop: Send {
    /// Waits for a click on one of its buttons. `None` if it was closed.
    async fn choice(&mut self) -> Option<Choice>;
    /// Leaves it there for the person to read.
    fn leave(self: Box<Self>);
}

/// Where secrets are kept.
#[async_trait]
pub trait Keyring: Send + Sync {
    /// Whether there is one, and it can be used.
    async fn is_there(&self) -> bool;
    /// Whether there is a secret of this name. Does not look at it.
    async fn has(&self, name: &str) -> bool;
    /// The secret of this name.
    async fn get(&self, name: &str) -> Result<Option<Secret>, Failure>;
    /// Keeps a secret.
    async fn put(&self, name: &str, label: &str, secret: &Secret) -> Result<(), Failure>;
    /// Forgets it.
    async fn forget(&self, name: &str) -> Result<(), Failure>;
}

/// The clock on the wall.
#[async_trait]
pub trait Clock: Send + Sync {
    /// What time it is.
    fn now(&self) -> Timestamp;
    /// Where we are.
    fn zone(&self) -> TimeZone;
    /// Waits until then, or until the clock was set or the laptop woke up, whichever comes first. With `wake`, a
    /// laptop that sleeps is woken for it, if the system lets us.
    async fn wait_until(&self, then: Timestamp, wake: bool);
    /// Whether the system lets us wake it.
    fn can_wake(&self) -> bool {
        true
    }
}
