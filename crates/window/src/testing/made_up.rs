//! Invented tasks of an invented person, with everything that can happen to them.

use jiff::civil::Time;
use jiff::{Span, Timestamp, ToSpan as _};
use tactotum_core::memory::{JournalEntry, Notebook};
use tactotum_core::phone::{Link, Phone, PhoneId, Reach};
use tactotum_core::run::{Effort, Outcome, Run, RunId};
use tactotum_core::settings::{ModelChoice, ModelService, ModelSet, Provider};
use tactotum_core::task::{Allowed, Memory, Task, TaskId, WhenInUse};
use tactotum_protocol::{Failure, NotebookCard, NotebookVersion, PhoneCard, Question, RunCard, TaskCard};

use super::state::State;
use super::{crowd, steps};
use crate::model::schedule::reading;
use crate::model::time::Now;

/// A situation in which somebody may open the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// An ordinary day; a task is running.
    Busy,
    /// The same day, and nothing is running.
    Quiet,
    /// A task wants to send something and waits for an answer.
    Question,
    /// Sixty tasks, long titles, other scripts.
    Many,
    /// The very first start: no phone, no models, no tasks.
    Fresh,
    /// The phone is away.
    Trouble,
    /// The phone sleeps and is locked.
    Asleep,
    /// A night in which nearly nothing worked, and nobody has looked yet.
    Morning,
}

impl Scene {
    /// The scene with this name, for the tests.
    pub fn named(name: &str) -> Self {
        match name {
            "quiet" => Self::Quiet,
            "question" => Self::Question,
            "many" => Self::Many,
            "fresh" => Self::Fresh,
            "trouble" => Self::Trouble,
            "asleep" => Self::Asleep,
            "morning" => Self::Morning,
            _ => Self::Busy,
        }
    }
}

/// The only phone.
pub const PHONE: &str = "emulator-5554";

/// How things stand at a scene.
pub fn state(scene: Scene, now: &Now) -> State {
    let mut state = State::empty(now.clone());
    if scene == Scene::Fresh {
        return state;
    }
    let made = Maker { now: now.clone() };
    state.phones = vec![phone(if scene == Scene::Trouble { Reach::Silent } else { Reach::Ready })];
    state.runs = made.runs();
    state.tasks = made.tasks(&state.runs);
    state.notebooks = made.notebooks();
    add_models(&mut state);
    match scene {
        Scene::Busy => state.runs.push(made.under_way("meter", "Read the water meter", 21, steps::meter())),
        Scene::Question => {
            let night = made.under_way("good-night", "Good-night message", 48, steps::good_night());
            state.questions.push(Question {
                run: night.run.id.clone(),
                what: "Tap “Send” in Chatter".into(),
                until: now.at + 9.minutes(),
            });
            state.runs.push(night);
        }
        Scene::Many => crowd::add(&made, &mut state),
        Scene::Morning => made.add_a_bad_night(&mut state),
        Scene::Trouble => state.problems.push(Failure {
            what: "The phone does not answer.".into(),
            hint: Some("Unplug the cable and plug it in again, or restart the phone.".into()),
        }),
        Scene::Asleep => state.asleep = true,
        Scene::Quiet => state.attention.push(RunId("0820".into())),
        Scene::Fresh => {}
    }
    state
}

/// The phone, reached in one way or another.
pub fn phone(reach: Reach) -> PhoneCard {
    PhoneCard {
        phone: Phone {
            id: PhoneId(PHONE.into()),
            name: "Pixel 9".into(),
            android: "16".into(),
            api: 36,
            link: Link::Usb,
            reach,
        },
        has_code: true,
        showing: false,
        limits: Vec::new(),
    }
}

/// A task with everything as usual.
pub fn task(id: &str, title: &str, when: &str, instructions: &str) -> Task {
    Task {
        id: TaskId(id.into()),
        title: title.into(),
        instructions: instructions.into(),
        when: when.into(),
        enabled: true,
        phone: None,
        memory: Memory::Off,
        allowed: Allowed::default(),
        in_use: WhenInUse::Wait,
        minutes: 10,
        film: true,
        models: None,
    }
}

/// A notebook with everything that belongs to it.
#[derive(Debug, Clone)]
pub struct Book {
    pub card: NotebookCard,
    pub versions: Vec<NotebookVersion>,
    pub journal: Vec<JournalEntry>,
}

/// Makes things for a day.
pub struct Maker {
    now: Now,
}

impl Maker {
    /// A time today.
    pub fn today(&self, clock: &str) -> Timestamp {
        self.ago(0, clock)
    }

    /// A time so many days ago.
    fn ago(&self, days: i64, clock: &str) -> Timestamp {
        let time: Time = clock.parse().unwrap_or_default();
        let day = self.now.today().saturating_sub(Span::new().days(days));
        self.now.zone.to_ambiguous_timestamp(day.to_datetime(time)).compatible().unwrap_or(self.now.at)
    }

    /// A task as the service would tell of it.
    pub fn card(&self, task: Task, route: &[&str], usual: Option<u32>) -> TaskCard {
        TaskCard {
            reading: reading(&task.when, &self.now),
            task,
            route: route.iter().map(|step| (*step).to_owned()).collect(),
            last: None,
            usual_seconds: usual,
            problem: None,
        }
    }

    fn tasks(&self, runs: &[RunCard]) -> Vec<TaskCard> {
        let mut cards = vec![
            self.card(
                task(
                    "weather",
                    "Weather and calendar",
                    "every day at 7:30",
                    "Open the weather and tell me in one sentence what it will be like until tonight. Then look \
                     into the calendar and tell me how many appointments there are today and when the first one is.",
                ),
                &[
                    "Open Skies",
                    "Decide what the forecast means for today",
                    "Open the calendar",
                    "Decide which appointments count",
                ],
                Some(14),
            ),
            self.card(garden(), &[], Some(95)),
            self.card(
                task(
                    "meter",
                    "Read the water meter",
                    "on the last Sunday of the month at 11:32",
                    "Open Meterbook, start a new reading and write down what the camera shows for cold and warm water.",
                ),
                &["Open Meterbook", "Tap “New reading”", "Decide what the camera shows"],
                Some(40),
            ),
            self.card(
                task(
                    "parcel",
                    "Fetch the parcel notice",
                    "every day at 11:45",
                    "Look in the post office's app whether a parcel is waiting, and tell me its number.",
                ),
                &["Open Post Box", "Read “Waiting for you”"],
                Some(9),
            ),
            self.card(
                task(
                    "evening-lights",
                    "Evening lights",
                    "every day at 19:00",
                    "Turn on the ceiling lamp in the kitchen, in Lumen.",
                ),
                &["Open Lumen", "Tap “Kitchen”", "Switch on “Ceiling lamp”", "Check that it is lit"],
                Some(7),
            ),
            self.card(
                lesson(),
                &["Open Mosaic", "Tap “Go on learning”", "Decide what the exercise asks for"],
                Some(330),
            ),
            self.card(
                good_night(),
                &[
                    "Open Chatter",
                    "Tap “Alex”",
                    "Decide whether anybody has said good night",
                    "Write the message",
                    "Tap “Send”",
                ],
                Some(12),
            ),
            self.card(photos(), &[], None),
        ];
        for card in &mut cards {
            let of_it = runs.iter().filter(|run| run.run.task.as_ref() == Some(&card.task.id));
            card.last = of_it.max_by_key(|run| run.run.started).map(|run| run.run.clone());
        }
        cards
    }

    /// A run that is over.
    pub fn run(
        id: &str,
        task: Option<&str>,
        title: &str,
        at: Timestamp,
        seconds: i64,
        outcome: Outcome,
    ) -> RunCard {
        RunCard {
            run: Run {
                id: RunId(id.into()),
                task: task.map(|task| TaskId(task.into())),
                title: title.into(),
                instructions: title.into(),
                phone: PhoneId(PHONE.into()),
                started: at,
                ended: Some(at + seconds.seconds()),
                film: !matches!(outcome, Outcome::Skipped(_)),
                outcome: Some(outcome),
                effort: Effort::default(),
                models: vec!["example-vl:8b on Ollama".into()],
            },
            steps: Vec::new(),
            end_picture: true,
            film: None,
            kept: false,
            until: Some(at + 72.hours()),
        }
    }

    /// A run that began so many seconds ago and still goes on.
    fn under_way(
        &self,
        task: &str,
        title: &str,
        seconds: i64,
        steps: Vec<tactotum_core::run::Step>,
    ) -> RunCard {
        let began = self.now.at - seconds.seconds();
        let mut card = Self::run("0900", Some(task), title, began, 0, Outcome::Done(String::new()));
        card.run.ended = None;
        card.run.outcome = None;
        card.until = None;
        card.steps = steps;
        card
    }

    /// What has been done, the oldest first.
    fn runs(&self) -> Vec<RunCard> {
        let done = |words: &str| Outcome::Done(words.into());
        let mut runs = Vec::new();
        for day in (1..=3).rev() {
            let id = |last: u32| format!("0{}{last}", 8 - day);
            let mut add = |last, task, title, clock, seconds, outcome| {
                runs.push(Self::run(&id(last), Some(task), title, self.ago(day, clock), seconds, outcome));
            };
            add(10, "weather", "Weather and calendar", "07:30", 13 + day, done("Bright and cold all day."));
            let watered = done("Eleven plants watered, a pear tree planted.");
            add(20, "garden", "Water the garden in Little Grove", "08:05", 90 + day * 7, watered);
            add(70, "evening-lights", "Evening lights", "19:00", 7, done("The lamp in the kitchen is lit."));
            let lesson = if day == 2 {
                Outcome::Stopped("Somebody touched the phone.".into())
            } else {
                done("Lesson 14 is done with two mistakes, both in the past tense.")
            };
            add(80, "language-lesson", "Language lesson", "21:30", 320, lesson);
        }
        for card in &mut runs {
            if card.run.title == "Evening lights" {
                card.steps = steps::lights();
                card.run.effort = Effort { steps_known: 4, ..Effort::default() };
            }
        }
        let rain = done("Dry until four, then rain. Two appointments, the first at 9:15.");
        let mut weather =
            Self::run("0810", Some("weather"), "Weather and calendar", self.today("07:30"), 14, rain);
        weather.steps = steps::weather();
        weather.run.effort =
            Effort { questions: 2, tokens_read: 5210, tokens_written: 214, steps_known: 2, steps_decided: 2 };
        let update = Outcome::Failed(
            "Little Grove wants an update before it opens. Update it once by hand, and tomorrow it will work again."
                .into(),
        );
        let title = "Water the garden in Little Grove";
        let mut garden = Self::run("0820", Some("garden"), title, self.today("08:05"), 41, update);
        garden.steps = steps::garden();
        let lit = done("The kitchen is lit.");
        let mut kitchen = Self::run("0830", None, "Turn on the kitchen lights", self.today("11:02"), 6, lit);
        kitchen.steps = steps::lights().into_iter().take(3).collect();
        runs.extend([weather, garden, kitchen]);
        runs
    }

    fn add_a_bad_night(&self, state: &mut State) {
        let away = "The phone is not connected. Plug it in, or connect it by Wi-Fi.";
        let price = "There was a price on the button, so I stopped before it.";
        let night = [
            ("0791", None, "Order cat food", "20:10", Outcome::Money(price.into())),
            ("0792", Some("photos"), "Save this week's photos", "21:05", Outcome::Failed(away.into())),
            ("0793", Some("good-night"), "Good-night message", "22:15", Outcome::Failed(away.into())),
            (
                "0794",
                None,
                "Lamps off",
                "22:30",
                Outcome::NeedsYou("Lumen wants you to sign in again.".into()),
            ),
        ];
        for (id, task, title, clock, outcome) in night {
            state.runs.push(Self::run(id, task, title, self.ago(1, clock), 4, outcome));
            state.attention.push(RunId(id.into()));
        }
    }

    fn notebooks(&self) -> Vec<Book> {
        let entry =
            |run: &str, at, text: &str| JournalEntry { run: RunId(run.into()), at, text: text.into() };
        let version = |at, run: Option<&str>, text: String| NotebookVersion {
            at,
            run: run.map(|run| RunId(run.into())),
            text,
        };
        let book =
            |name: &str, text: &str, task: &str, versions: Vec<NotebookVersion>, journal: Vec<_>| Book {
                card: NotebookCard {
                    notebook: Notebook { name: name.into(), text: text.into() },
                    changed: versions.first().map(|version| version.at),
                    tasks: vec![TaskId(task.into())],
                    entries: journal.len() as u32,
                },
                versions,
                journal,
            };
        let earlier_garden = GARDEN.replace("There are 31", "There are 22").replace("Level 12", "Level 11");
        let by_hand = LEARNING.replace("lesson 15", "lesson 14").replace("- *por* and *para*\n", "");
        let first =
            LEARNING.replace("lesson 15", "lesson 13").replace("Repeat the past tense, then", "Go on with");
        vec![
            book(
                "garden",
                GARDEN,
                "garden",
                vec![
                    version(self.ago(1, "08:07"), Some("0720"), GARDEN.into()),
                    version(self.ago(2, "08:07"), Some("0620"), earlier_garden),
                ],
                vec![
                    entry(
                        "0720",
                        self.ago(1, "08:07"),
                        "Watered eleven plants. The reward was nine seeds, now there are 31.",
                    ),
                    entry(
                        "0620",
                        self.ago(2, "08:07"),
                        "Watered ten plants; the bucket was empty for the last one. Reached level 12.",
                    ),
                    entry("0520", self.ago(3, "08:07"), "Planted the pear tree beside the well."),
                ],
            ),
            book(
                "learning",
                LEARNING,
                "language-lesson",
                vec![
                    version(self.ago(1, "21:36"), Some("0780"), LEARNING.into()),
                    version(self.ago(2, "20:10"), None, by_hand),
                    version(self.ago(3, "21:36"), Some("0580"), first),
                ],
                vec![
                    entry(
                        "0780",
                        self.ago(1, "21:36"),
                        "Lesson 14, two mistakes, both in the past tense: “fui” can mean “I went” and “I was”.",
                    ),
                    entry(
                        "0580",
                        self.ago(3, "21:36"),
                        "Lesson 13 without a mistake. New words: ferry, harbour, delay.",
                    ),
                ],
            ),
        ]
    }
}

const LEARNING: &str = "\
# Portuguese

We are at **lesson 15** of 40, one a day.

## Still difficult

- The past tense of *ir* and *ser*: they look the same
- *por* and *para*

## Next

Repeat the past tense, then lesson 15.
";

const GARDEN: &str = "\
# Little Grove

Level 12. The bucket holds 11.

- The pear tree wants water every day until it is grown.
- **Next to plant:** two rows of beans, as soon as there are 40 seeds. There are 31.

What did not work: collecting the reward before the plants are watered, because it closes the garden.
";

fn garden() -> Task {
    let mut garden = task(
        "garden",
        "Water the garden in Little Grove",
        "every day at 8:05",
        "Open Little Grove, water every plant that hangs its head, plant what the notebook says is next, and collect \
         the daily reward. Do not buy anything.",
    );
    garden.memory = Memory::Own;
    garden
}

fn lesson() -> Task {
    let mut lesson = task(
        "language-lesson",
        "Language lesson",
        "every day at 21:30",
        "Open Mosaic and do one lesson of Portuguese. Repeat whatever was wrong the last time before you begin \
         something new. If there is an advertisement, wait until it can be closed.\n\nStop after one lesson.",
    );
    lesson.memory = Memory::Shared("learning".into());
    lesson
}

fn good_night() -> Task {
    let mut night = task(
        "good-night",
        "Good-night message",
        "every day at 22:15",
        "Write “Good night, sleep well!” to Alex in Chatter, unless one of us has said good night already.",
    );
    night.allowed.apps = vec!["com.example.chatter".into()];
    night
}

fn photos() -> Task {
    let mut photos = task(
        "photos",
        "Save this week's photos",
        "on Sundays at 23:00",
        "Open the gallery, choose all pictures since last Sunday and save them to the folder “Weeks”.",
    );
    photos.enabled = false;
    photos.minutes = 25;
    photos
}

/// Two services and two sets of models, as somebody has them who has tried a few things.
fn add_models(state: &mut State) {
    let choice = |service: &str, model: &str| ModelChoice { service: service.into(), model: model.into() };
    let settings = &mut state.settings.settings;
    let address = "https://models.example.com/v1".into();
    settings.services.insert("Example Cloud".into(), ModelService { provider: Provider::OpenAi, address });
    let home = ModelSet { decide: choice("ollama", "example-vl:8b"), ..ModelSet::default() };
    let clever = ModelSet { think: Some(choice("Example Cloud", "large-1")), ..home.clone() };
    settings.models.insert("At home".into(), home);
    settings.models.insert("Clever".into(), clever);
    settings.usual_models = "At home".into();
    state.settings.keys = vec!["Example Cloud".into()];
    state.settings.films_bytes = 214 << 20;
}
