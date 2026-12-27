//! The whole service against a made-up phone, with time that passes as quickly as it can.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde_json::json;
use tactotum_core::gesture::{Gesture, Target};
use tactotum_core::guard::Guard;
use tactotum_core::memory::Notebook;
use tactotum_core::phone::PhoneId;
use tactotum_core::ports::Phone as _;
use tactotum_core::run::{Outcome, Run, RunId};
use tactotum_core::screen::{Node, Screen};
use tactotum_core::settings::{ModelChoice, ModelService, ModelSet, Provider, Settings};
use tactotum_core::task::{Allowed, Memory, Task, TaskId, WhenInUse};
use tactotum_protocol::{Failure, News, Reply, Request, Skip};
use tactotum_store::Folders;
use tokio::sync::broadcast;
use tokio::time::Instant;

use crate::clockwork;
use crate::desk::{Caller, Desk};
use crate::pictures::Pictures;
use crate::pretend::{PretendPhones, world_with};
use crate::real::RealMinds;
use crate::store::Store;
use crate::world::{Clock, View as _, World};

/// Goes with the time of tokio, which stands still while something is done and jumps when nothing is.
struct TestClock(Timestamp, Instant);

#[async_trait]
impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        self.0 + SignedDuration::try_from(self.1.elapsed()).unwrap()
    }

    fn zone(&self) -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    async fn wait_until(&self, then: Timestamp, _wake: bool) {
        tokio::time::sleep(Duration::try_from(then.duration_since(self.now())).unwrap_or_default()).await;
    }
}

pub struct House {
    home: tempfile::TempDir,
    pub desk: Arc<Desk>,
    pub phones: Arc<PretendPhones>,
    news: broadcast::Receiver<News>,
    caller: Caller,
}

impl House {
    /// Sunday, 27 December 2026, 19:00 in Paris.
    pub fn new() -> Self {
        Self::with(|world| world)
    }

    /// With something else in the world.
    fn with(change: impl FnOnce(World) -> World) -> Self {
        let home = tempfile::tempdir().unwrap();
        let phones = Arc::new(PretendPhones::new());
        let clock = TestClock("2026-12-27T18:00:00Z".parse().unwrap(), Instant::now());
        let world = change(World { clock: Arc::new(clock), ..world_with(phones.clone()) });
        let desk = Desk::open(world, Store::open(&Folders::in_one(home.path())).unwrap()).unwrap();
        tokio::spawn(clockwork::run(desk.clone()));
        Self { home, news: desk.listen(), desk, phones, caller: Caller::default() }
    }

    /// The service ends, and a new one begins with what is on the disk.
    pub fn restart(&mut self) {
        let world = self.desk.world.clone();
        self.desk.leave();
        self.desk = Desk::open(world, Store::open(&Folders::in_one(self.home.path())).unwrap()).unwrap();
        tokio::spawn(clockwork::run(self.desk.clone()));
        self.news = self.desk.listen();
    }

    pub fn home(&self) -> &std::path::Path {
        self.home.path()
    }

    pub async fn ask(&self, request: Request) -> Reply {
        self.try_ask(request).await.unwrap()
    }

    /// As one and the same client.
    pub async fn try_ask(&self, request: Request) -> Result<Reply, Failure> {
        self.desk.ask(request, &self.caller).await
    }

    pub async fn save(&self, task: Task) -> TaskId {
        let Reply::Task(card) = self.ask(Request::SaveTask(task)).await else { panic!("no task") };
        card.task.id
    }

    pub async fn run_now(&self, task: &TaskId) -> RunId {
        let Reply::Started(run) = self.ask(Request::RunNow { task: task.clone() }).await else {
            panic!("no run")
        };
        run
    }

    /// Waits for news of a kind.
    pub async fn hear<T>(&mut self, wanted: impl Fn(News) -> Option<T>) -> T {
        let hear = async {
            loop {
                if let Some(found) = wanted(self.news.recv().await.unwrap()) {
                    return found;
                }
            }
        };
        tokio::time::timeout(Duration::from_hours(24 * 7), hear).await.expect("nobody has heard of it")
    }

    pub async fn ended(&mut self) -> Run {
        self.hear(|news| if let News::Ended(run) = news { Some(*run) } else { None }).await
    }

    pub async fn busy_with(&mut self, words: &str) {
        self.hear(
            |news| if let News::Busy { what, .. } = news { what.contains(words).then_some(()) } else { None },
        )
        .await;
    }

    /// The time on the clock at the wall.
    pub fn time(&self, at: Timestamp) -> String {
        self.desk.world.clock.zone().to_datetime(at).strftime("%d %H:%M").to_string()
    }

    fn is_locked(&self) -> bool {
        self.phones.in_hand().is_locked()
    }

    /// Whether an app was opened at its first page, whatever somebody had begun in it.
    fn opened_afresh(&self) -> bool {
        let done = self.phones.in_hand().fake().done();
        done.iter().any(|gesture| matches!(gesture, Gesture::Open { afresh: true, .. }))
    }
}

pub fn task(title: &str, when: &str, instructions: &str) -> Task {
    Task {
        id: TaskId::default(),
        title: title.into(),
        instructions: instructions.into(),
        when: when.into(),
        enabled: true,
        phone: None,
        memory: Memory::Off,
        allowed: Allowed::default(),
        in_use: WhenInUse::Wait,
        minutes: 5,
        film: true,
        models: None,
    }
}

pub fn lights(when: &str) -> Task {
    task("Lights", when, "Open Lumen and switch on the ceiling lamp in the living room.")
}

pub fn done(run: &Run) -> bool {
    matches!(run.outcome, Some(Outcome::Done(_)))
}

#[tokio::test(start_paused = true)]
async fn a_task_is_announced_done_on_time_and_the_phone_is_locked_again() {
    let mut house = House::new();
    house.save(lights("every day at 19:30")).await;
    let soon = house.hear(|news| if let News::Soon(due) = news { Some(due) } else { None }).await;
    assert_eq!((house.time(house.desk.now()), house.time(soon.at)), ("27 19:25".into(), "27 19:30".into()));
    let run = house.ended().await;
    assert!(done(&run), "{run:?}");
    assert_eq!(house.time(run.started), "27 19:30");
    let lumen = house.phones.in_hand().fake().facts("com.example.lumen");
    assert_eq!(lumen["Living room"]["Ceiling lamp"], json!(true));
    assert!(house.is_locked(), "it was locked before");
    assert!(house.opened_afresh(), "nobody was in the middle of something");
    assert!(house.desk.store.films.of(&run.id).unwrap().picture(0).exists(), "how it has ended can be seen");
    let Reply::Run(card) = house.ask(Request::Run { run: run.id }).await else { panic!("no card") };
    assert_eq!(card.steps.len(), 3);
    let began = house.ended().await.started;
    assert_eq!(house.time(began), "28 19:30");
}

/// In real time, because the model is asked through a real socket.
#[tokio::test]
async fn a_real_connection_to_a_model_works_from_the_settings_to_the_end_of_the_run() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(crate::serve_model(listener));
    let mut house = House::with(|world| World { minds: Arc::new(RealMinds::default()), ..world });
    let id = house.save(lights("")).await;
    house.run_now(&id).await;
    assert!(matches!(house.ended().await.outcome, Some(Outcome::Failed(why)) if why.contains("model")));

    let mut settings = Settings::default();
    settings.services.insert("made-up".into(), ModelService { provider: Provider::Ollama, address });
    let decide = ModelChoice { service: "made-up".into(), model: "made-up:4b".into() };
    let usual = ModelSet { decide: decide.clone(), see: None, think: None, search: None };
    settings.models.insert("usual".into(), usual);
    house.ask(Request::SaveSettings(Box::new(settings))).await;
    assert!(matches!(house.ask(Request::TryModel(decide)).await, Reply::Tried { sees: false, .. }));
    house.run_now(&id).await;
    let run = house.ended().await;
    assert!(done(&run), "{run:?}");
    assert!(run.effort.questions >= 4 && run.models[0].contains("made-up:4b"), "{run:?}");
    house.run_now(&id).await;
    assert_eq!(house.ended().await.effort.questions, 0, "the second time, it knows the way");
}

#[tokio::test(start_paused = true)]
async fn it_waits_until_nobody_is_using_the_phone() {
    let mut house = House::new();
    house.save(lights("every day at 19:30")).await;
    tokio::time::sleep(Duration::from_secs(29 * 60 + 50)).await;
    house.phones.in_hand().finger();
    house.busy_with("nobody is using").await;
    tokio::time::sleep(Duration::from_secs(30)).await;
    house.phones.in_hand().finger();
    let run = house.ended().await;
    assert!(done(&run), "{run:?}");
    let waited = run.ended.unwrap().duration_since(run.started);
    assert!((60..180).contains(&waited.as_secs()), "{waited:?}");
    assert!(!house.is_locked(), "it was open before, so it stays open");
    assert!(!house.opened_afresh(), "somebody was using the phone a moment ago");
}

#[tokio::test(start_paused = true)]
async fn a_task_that_should_not_disturb_is_left_out() {
    let mut house = House::new();
    house.save(Task { in_use: WhenInUse::Skip, ..lights("every day at 19:30") }).await;
    tokio::time::sleep(Duration::from_secs(29 * 60 + 50)).await;
    house.phones.in_hand().finger();
    assert_eq!(house.ended().await.outcome, Some(Outcome::Skipped("Somebody was using the phone.".into())));
}

#[tokio::test(start_paused = true)]
async fn nobody_is_interrupted_during_a_call() {
    let mut house = House::new();
    house.save(Task { in_use: WhenInUse::Run, ..lights("every day at 19:30") }).await;
    house.phones.in_hand().ring(true);
    house.busy_with("nobody is using").await;
    tokio::time::sleep(Duration::from_mins(10)).await;
    house.phones.in_hand().ring(false);
    assert!(done(&house.ended().await));
}

#[tokio::test(start_paused = true)]
async fn a_finger_on_the_glass_stops_it_and_the_phone_stays_with_its_owner() {
    let mut house = House::new();
    let id = house.save(lights("")).await;
    house.run_now(&id).await;
    house.hear(|news| if let News::Step { .. } = news { Some(()) } else { None }).await;
    house.phones.in_hand().finger();
    let run = house.ended().await;
    assert_eq!(run.outcome, Some(Outcome::Stopped("Somebody touched the phone.".into())));
    assert!(!house.is_locked());
}

#[tokio::test(start_paused = true)]
async fn whoever_presses_stop_gets_the_phone_locked() {
    let mut house = House::new();
    let id = house.save(lights("")).await;
    let run = house.run_now(&id).await;
    house.busy_with("Asking").await;
    house.ask(Request::Stop { run }).await;
    assert_eq!(house.ended().await.outcome, Some(Outcome::Stopped("You have pressed stop.".into())));
    assert!(house.is_locked());
}

#[tokio::test(start_paused = true)]
async fn it_asks_before_it_sends_something_and_takes_silence_for_a_no() {
    let mut house = House::new();
    let id = house.save(task("Greeting", "", "Open Chatter and send Robin a good morning.")).await;
    for answer in [Some(true), Some(false), None] {
        let run = house.run_now(&id).await;
        let question =
            house.hear(|news| if let News::Asks(question) = news { Some(question) } else { None }).await;
        assert_eq!(question.run, run);
        let Reply::Status(status) = house.ask(Request::Status).await else { panic!("no status") };
        assert_eq!(status.questions, [question], "who comes later sees it too");
        if let Some(yes) = answer {
            house.ask(Request::Answer { run: run.clone(), yes }).await;
        }
        house.hear(|news| if let News::Answered { .. } = news { Some(()) } else { None }).await;
        let run = house.ended().await;
        assert_eq!(done(&run), answer == Some(true), "{run:?}");
        let run = run.id;
        assert!(house.try_ask(Request::Answer { run, yes: true }).await.is_err(), "nobody asks any more");
    }
}

#[tokio::test(start_paused = true)]
async fn a_question_waits_for_a_quarter_of_an_hour_or_longer_and_that_does_not_count() {
    let mut house = House::new();
    for (minutes, answered_after, waits) in
        [(1, Some(14), 14), (40, Some(35), 35), (1, None, 15), (40, None, 40)]
    {
        let greeting = task("Greeting", "", "Open Chatter and send Robin a good morning.");
        let id = house.save(Task { minutes, ..greeting }).await;
        let run = house.run_now(&id).await;
        house.hear(|news| if let News::Asks(_) = news { Some(()) } else { None }).await;
        if let Some(after) = answered_after {
            tokio::time::sleep(Duration::from_mins(after)).await;
            house.ask(Request::Answer { run, yes: true }).await;
        }
        let run = house.ended().await;
        let took = run.ended.unwrap().duration_since(run.started).as_mins();
        assert_eq!(took, waits, "{run:?}");
        match answered_after {
            Some(_) => assert!(done(&run), "{run:?}"),
            None => assert!(matches!(run.outcome, Some(Outcome::NeedsYou(_))), "{run:?}"),
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_bank_that_was_left_open_does_not_stop_a_task_that_has_nothing_to_do_with_it() {
    let mut house = House::new();
    let (phone, bank) = (PhoneId("made-up".into()), "com.example.examplebank");
    let gesture = Gesture::open(bank);
    let open = || Request::Touch {
        phone: phone.clone(),
        gesture: gesture.clone(),
        seen: None,
        look: None,
        allowed: None,
    };
    assert!(house.try_ask(open()).await.is_err(), "not even by hand");
    // Its owner has opened it.
    let harmless = Settings { harmless: vec![bank.into()], ..Settings::default() };
    house.ask(Request::SaveSettings(Box::new(harmless))).await;
    house.ask(open()).await;
    house.ask(Request::SaveSettings(Box::default())).await;
    let id = house.save(lights("")).await;
    house.run_now(&id).await;
    let run = house.ended().await;
    assert!(done(&run), "{run:?}");
}

#[tokio::test(start_paused = true)]
async fn nobody_waits_for_the_film_and_the_steps_are_found_in_it_all_the_same() {
    let steps = async |films_after: Option<Duration>| {
        let mut house = House::new();
        if let Some(time) = films_after {
            house.phones.in_hand().films_after(time);
        }
        let id = house.save(lights("")).await;
        let run = house.run_now(&id).await;
        assert!(done(&house.ended().await));
        let Reply::Run(card) = house.ask(Request::Run { run }).await else { panic!("no card") };
        let took = card.run.ended.unwrap().duration_since(card.run.started);
        let film = card.run.film;
        (card.steps.iter().map(|step| step.at_millis).collect::<Vec<_>>(), took, film)
    };
    let (without, quickly, film) = steps(None).await;
    assert!(without[0] < without[1] && without[1] < without[2] && !film, "{without:?}");
    // The first picture comes when the first step is over and before the second begins.
    let begins = without[0] + 200;
    let (with, took, film) = steps(Some(Duration::from_millis(begins))).await;
    assert_eq!(with, [0, without[1] - begins, without[2] - begins]);
    assert!(film && took == quickly, "{took:?} {quickly:?}");
    // A phone that is too slow for a film still gets its lamp switched on. The pictures of the steps are there.
    let (all, _, film) = steps(Some(Duration::from_secs(60))).await;
    assert_eq!((all, film), (without, false));
}

#[tokio::test(start_paused = true)]
async fn whoever_wants_no_film_gets_no_pictures_either() {
    let mut house = House::new();
    house.phones.in_hand().films_after(Duration::ZERO);
    for film in [true, false] {
        let id = house.save(Task { film, ..lights("") }).await;
        let run = house.run_now(&id).await;
        assert_eq!(house.ended().await.film, film);
        let picture = house.try_ask(Request::StepPicture { run: run.clone(), step: 1 }).await;
        assert_eq!((picture.is_ok(), house.desk.store.films.runs().contains(&run)), (film, film));
    }
}

#[tokio::test(start_paused = true)]
async fn a_till_is_not_shown_to_anybody_not_even_as_a_picture() {
    let house = House::new();
    let phone = PhoneId("made-up".into());
    house.ask(Request::Wake { phone: phone.clone() }).await;
    let look = || house.try_ask(Request::Look { phone: phone.clone(), picture: Some(600) });
    let gesture = Gesture::open("com.example.bazaar");
    house.ask(Request::Touch { phone: phone.clone(), gesture, seen: None, look: None, allowed: None }).await;
    assert!(look().await.is_ok(), "a shop may be looked at");
    // Its owner goes to the till by hand. So the guard is asked about a page that says nothing.
    let fake = house.phones.in_hand().fake();
    for label in ["Teapot, blue", "Add to basket", "Basket", "Go to checkout"] {
        let screen = fake.look().await.unwrap();
        let button = screen.nodes.iter().find(|node| node.says() == label).unwrap().bounds.centre();
        let nodes = screen.nodes.iter();
        let nodes = nodes.map(|node| Node { bounds: node.bounds, parent: node.parent, ..Node::default() });
        let page = Screen { nodes: nodes.collect(), ..screen.clone() };
        let tap = Gesture::Tap(Target::Point(button));
        fake.act(&Guard::default().clear(&page, tap, &Allowed::default()).unwrap()).await.unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    assert!(Guard::default().about_money(&fake.look().await.unwrap()).is_some(), "it has to be a till");
    let refused = look().await.expect_err("a till was shown");
    assert!(!refused.what.contains('£'), "{refused}");
}

#[tokio::test(start_paused = true)]
async fn a_look_from_before_is_no_way_past_the_guard() {
    let house = House::new();
    let phone = PhoneId("made-up".into());
    house.ask(Request::Wake { phone: phone.clone() }).await;
    let touch = |gesture, look: Option<u64>| {
        let allowed = look.is_some().then(Allowed::default);
        house.try_ask(Request::Touch { phone: phone.clone(), gesture, seen: None, look, allowed })
    };
    touch(Gesture::open("com.example.lumen"), None).await.unwrap();
    let Reply::Seen { screen, .. } = house.ask(Request::Look { phone: phone.clone(), picture: None }).await
    else {
        panic!("nothing seen")
    };
    let (id, row) = screen.iter().find(|(_, node)| node.says() == "Living room").unwrap();
    let place = Gesture::Tap(Target::Point(row.bounds.centre()));
    // Its owner goes somewhere else in the same app.
    touch(place.clone(), None).await.unwrap();
    let before = house.phones.in_hand().fake().counts().gestures;
    for gesture in [Gesture::Tap(Target::Node(id)), place] {
        let refused = touch(gesture, Some(screen.look)).await.unwrap_err();
        assert!(refused.what.contains("screen has changed"), "{refused}");
    }
    assert!(touch(Gesture::Tap(Target::Node(id)), None).await.is_err(), "a number without its list");
    assert_eq!(house.phones.in_hand().fake().counts().gestures, before, "nothing was touched");
}

#[tokio::test(start_paused = true)]
async fn two_tasks_at_the_same_time_are_done_one_after_the_other() {
    let mut house = House::new();
    house.save(lights("every day at 19:30")).await;
    house.save(task("Gems", "every day at 19:30", "Open Gem Garden.")).await;
    house.busy_with("another task").await;
    let (first, second) = (house.ended().await, house.ended().await);
    assert!(done(&first) && done(&second), "{first:?} {second:?}");
    assert_ne!(first.task, second.task);
    assert!(house.is_locked());
}

#[tokio::test(start_paused = true)]
async fn it_waits_for_a_phone_that_is_away_but_not_for_ever() {
    let mut house = House::new();
    let id = house.save(lights("every day at 19:30")).await;
    house.phones.plug(false);
    house.busy_with("Waiting for the phone").await;
    tokio::time::sleep(Duration::from_mins(40)).await;
    house.phones.plug(true);
    assert!(done(&house.ended().await));

    house.phones.plug(false);
    let run = house.ended().await;
    assert_eq!(run.outcome, Some(Outcome::Skipped("The phone is not connected.".into())));
    assert_eq!(house.time(run.ended.unwrap()), "28 21:30");

    house.run_now(&id).await;
    assert!(
        matches!(house.ended().await.outcome, Some(Outcome::Failed(_))),
        "whoever is there need not wait"
    );
}

#[tokio::test(start_paused = true)]
async fn a_locked_phone_without_a_code_is_opened_by_its_owner() {
    let mut house = House::new();
    house.phones.in_hand().needs_code();
    let id = house.save(lights("")).await;
    house.run_now(&id).await;
    house.busy_with("you to unlock").await;
    tokio::time::sleep(Duration::from_mins(3)).await;
    house.phones.in_hand().finger();
    assert!(done(&house.ended().await));
}

#[tokio::test(start_paused = true)]
async fn what_is_remembered_is_there_the_next_time_and_can_be_undone() {
    let mut house = House::new();
    let gems =
        Task { memory: Memory::Own, ..task("Gems", "", "Open Gem Garden and collect the daily reward.") };
    let id = house.save(gems).await;
    for _ in 0..2 {
        house.run_now(&id).await;
        house.ended().await;
    }
    let name = id.0.clone();
    let Reply::Notebooks(cards) = house.ask(Request::Notebooks).await else { panic!("no notebooks") };
    assert_eq!((cards[0].entries, &cards[0].tasks[..]), (2, std::slice::from_ref(&id)));
    assert!(cards[0].notebook.text.contains("Done 2 times"));
    let Reply::Versions(versions) = house.ask(Request::Versions { name: name.clone() }).await else {
        panic!()
    };
    assert!(versions[0].text.contains("Done 1 times"), "{versions:?}");
    let search = Request::Journal { name, search: "rewards".into(), limit: 1 };
    let Reply::Journal(found) = house.ask(search).await else { panic!("no journal") };
    assert_eq!(found.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_shared_notebook_is_not_taken_from_a_run_that_writes_in_it() {
    let mut house = House::new();
    let id = house.save(Task { memory: Memory::Shared("home".into()), ..lights("") }).await;
    house.ask(Request::WriteNotebook(Notebook { name: "home".into(), text: "- Quiet".into() })).await;
    house.run_now(&id).await;
    house.busy_with("Asking").await;
    let delete = || house.try_ask(Request::DeleteNotebook { name: "home".into() });
    assert!(delete().await.is_err());
    house.ended().await;
    house.ask(Request::DeleteNotebook { name: "home".into() }).await;
}

#[tokio::test(start_paused = true)]
async fn old_runs_are_thrown_away_after_three_days_unless_they_are_kept() {
    let mut house = House::new();
    let id = house.save(lights("")).await;
    let (old, kept) = (house.run_now(&id).await, house.run_now(&id).await);
    house.ended().await;
    house.ended().await;
    house.ask(Request::Keep { run: kept.clone(), keep: true }).await;
    let runs = async |house: &House| -> Vec<RunId> {
        let Reply::Runs(runs) = house.ask(Request::Runs { task: None, limit: 9, before: None }).await else {
            panic!()
        };
        runs.into_iter().map(|run| run.id).collect()
    };
    tokio::time::sleep(Duration::from_hours(71)).await;
    assert_eq!(runs(&house).await, [kept.clone(), old.clone()]);
    tokio::time::sleep(Duration::from_hours(8)).await;
    assert_eq!(runs(&house).await, std::slice::from_ref(&kept));
    assert_eq!(house.desk.store.films.runs(), [kept], "its pictures are gone as well");
}

#[tokio::test(start_paused = true)]
async fn skip_and_pause_keep_the_phone_alone() {
    let mut house = House::new();
    let id = house.save(lights("every day at 19:30")).await;
    house.ask(Request::Skip { task: id.clone(), how: Skip::Today }).await;
    let began = house.ended().await.started;
    assert_eq!(house.time(began), "28 19:30");
    house.ask(Request::Pause { paused: true, until: None }).await;
    tokio::time::sleep(Duration::from_hours(24)).await;
    house.ask(Request::Pause { paused: false, until: None }).await;
    let began = house.ended().await.started;
    assert_eq!(house.time(began), "30 19:30");
}

#[tokio::test(start_paused = true)]
async fn a_model_may_only_answer_with_a_schedule_that_can_be_read_back() {
    let house = House::new();
    let ask = |when: &str| house.try_ask(Request::InterpretSchedule { when: when.into() });
    let Ok(Reply::Reading(reading)) = ask("shortly after breakfast").await else { panic!("not understood") };
    assert_eq!((reading.plain.as_str(), reading.notes.len()), ("Every day at 08:30", 1));
    let Ok(Reply::Reading(reading)) = ask("at noon").await else { panic!("not understood") };
    assert_eq!(reading.plain, "Every day at 12:00", "that needs no model");
    assert!(ask("whenever it suits you best").await.is_err());
}

#[tokio::test(start_paused = true)]
async fn a_client_that_cannot_decode_video_gets_whole_pictures_when_something_has_changed() {
    let house = House::new();
    let phone = PhoneId("made-up".into());
    house.ask(Request::Wake { phone: phone.clone() }).await;
    let mut pictures = Pictures::new(house.desk.handset(&phone).await.unwrap(), 400);
    let mut next = async || tokio::time::timeout(Duration::from_secs(5), pictures.next()).await;
    let first = next().await.unwrap().expect("a picture");
    assert!(first.key && first.size.height == 400 && !first.bytes.is_empty(), "{first:?}");
    assert!(next().await.is_err(), "nothing has moved");
    let gesture = Gesture::open("com.example.lumen");
    house.ask(Request::Touch { phone, gesture, seen: None, look: None, allowed: None }).await;
    assert!(next().await.unwrap().expect("another picture").micros > first.micros);
}

#[tokio::test(start_paused = true)]
async fn what_was_shown_becomes_a_task_with_its_route() {
    let mut house = House::new();
    let phone = PhoneId("made-up".into());
    house.ask(Request::StartShowing { phone: phone.clone() }).await;
    let gesture = Gesture::open("com.example.lumen");
    house.ask(Request::Touch { phone: phone.clone(), gesture, seen: None, look: None, allowed: None }).await;
    let saw = house.hear(|news| if let News::Saw { what, .. } = news { Some(what) } else { None }).await;
    assert_eq!(saw, "Opened Lumen");
    let Reply::Shown(shown) = house.ask(Request::StopShowing { phone }).await else {
        panic!("nothing shown")
    };
    let draft = Task { id: shown.draft, ..task(&shown.title, "", &shown.instructions) };
    let id = house.save(draft).await;
    assert_eq!(id.0, "lumen");
    house.run_now(&id).await;
    let run = house.ended().await;
    assert!(done(&run) && run.effort.questions == 0, "it was shown the way: {run:?}");
}
