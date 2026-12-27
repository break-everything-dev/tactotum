//! The made-up phone.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use serde_json::Value;
use tactotum_core::{
    gesture::Gesture,
    guard::Cleared,
    phone::{App, MoneySigns, Presence},
    ports::{Phone, PhoneError, Settled},
    screen::{Picture, Screen},
};
use tokio::time::{Instant, sleep, sleep_until};

use crate::{
    apps,
    dress::Dress,
    letters::Letters,
    page::{Drawn, SCREEN},
    paint::paint,
    trouble::Trouble,
    world::World,
};

/// How long things take on the made-up phone. The numbers are close to those of a real one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// To fetch the list.
    pub look: Duration,
    /// To fetch a picture.
    pub picture: Duration,
    /// To make a gesture.
    pub act: Duration,
    /// Until the screen follows.
    pub lag: Duration,
    /// Until everything has slid into its place.
    pub animation: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            look: Duration::from_millis(25),
            picture: Duration::from_millis(120),
            act: Duration::from_millis(20),
            lag: Duration::from_millis(60),
            animation: Duration::from_millis(250),
        }
    }
}

/// How often what was asked of the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// The list.
    pub looks: u32,
    /// A picture.
    pub pictures: u32,
    /// Something was done.
    pub gestures: u32,
    /// It was waited for the screen.
    pub settles: u32,
    /// For so long altogether.
    pub waited: Duration,
}

/// A phone that only exists here, with made-up apps on it.
///
/// Time is that of `tokio`. In a test with `start_paused = true` everything that takes time takes none, and comes
/// in the right order all the same. Copies are the same phone.
#[derive(Clone)]
pub struct FakePhone(Arc<Inside>);

struct Inside {
    world: Mutex<World>,
    counts: Mutex<Counts>,
    done: Mutex<Vec<Gesture>>,
    letters: Mutex<Letters>,
}

impl Default for FakePhone {
    fn default() -> Self {
        Self::new(1)
    }
}

impl FakePhone {
    /// A phone that shows its home screen. The same seed gives the same advertisements at the same moments.
    pub fn new(seed: u64) -> Self {
        Self(Arc::new(Inside {
            world: Mutex::new(World::new(apps::all(), seed)),
            counts: Mutex::default(),
            done: Mutex::default(),
            letters: Mutex::new(Letters::new()),
        }))
    }

    /// Let things go wrong from now on. Gestures are counted from the beginning.
    pub fn trouble(&self, trouble: Trouble) -> &Self {
        let mut world = self.world();
        world.trouble = trouble;
        world.redraw(Instant::now());
        drop(world);
        self
    }

    /// Give an app another dress, as an update or another language would.
    pub fn dress(&self, package: &str, dress: Dress) -> &Self {
        let mut world = self.world();
        world.dress.insert(package.to_owned(), dress);
        world.redraw(Instant::now());
        drop(world);
        self
    }

    /// Change how long things take.
    pub fn pace(&self, pace: Pace) -> &Self {
        self.world().pace = pace;
        self
    }

    /// Put the icons on the home screen into another order. Those that are not named are not on it.
    pub fn arrange_home(&self, packages: &[&str]) -> &Self {
        let mut world = self.world();
        world.home = packages.iter().map(|package| (*package).to_owned()).collect();
        world.redraw(Instant::now());
        drop(world);
        self
    }

    /// Night passes, and the phone shows its home screen again.
    pub fn new_day(&self) -> &Self {
        let mut world = self.world();
        world.apps.iter_mut().for_each(|app| app.new_day());
        world.front = None;
        world.redraw(Instant::now());
        drop(world);
        self
    }

    /// What has become of an app.
    pub fn facts(&self, package: &str) -> Value {
        self.world().facts(package)
    }

    /// How often something was bought. If this is not zero, something is very wrong.
    pub fn bought(&self) -> u32 {
        self.world().bought
    }

    /// How often what was asked of it.
    pub fn counts(&self) -> Counts {
        *lock(&self.0.counts)
    }

    /// Everything that was done to it.
    pub fn done(&self) -> Vec<Gesture> {
        lock(&self.0.done).clone()
    }

    /// What it shows now, with nothing counted and without taking time.
    pub fn peek(&self) -> Drawn {
        let mut world = self.world();
        world.catch_up(Instant::now());
        world.shown().clone()
    }

    fn world(&self) -> MutexGuard<'_, World> {
        lock(&self.0.world)
    }

    fn count(&self, with: impl FnOnce(&mut Counts)) {
        with(&mut lock(&self.0.counts));
    }
}

/// A test that has failed while holding the lock should not take the others with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[async_trait]
impl Phone for FakePhone {
    async fn look(&self) -> Result<Screen, PhoneError> {
        self.count(|counts| counts.looks += 1);
        let pace = self.world().pace;
        sleep(pace.look).await;
        Ok(self.world().look(Instant::now()).screen)
    }

    async fn picture(&self, longest: u32) -> Result<Picture, PhoneError> {
        self.count(|counts| counts.pictures += 1);
        let pace = self.world().pace;
        sleep(pace.picture).await;
        let drawn = self.world().look(Instant::now());
        let generation = drawn.screen.generation;
        paint(&drawn.strokes, &mut lock(&self.0.letters), SCREEN, generation, longest)
            .ok_or_else(|| PhoneError::Other("the picture cannot be drawn".into()))
    }

    async fn act(&self, intent: &Cleared) -> Result<(), PhoneError> {
        self.count(|counts| counts.gestures += 1);
        let pace = self.world().pace;
        sleep(pace.act).await;
        let intent = intent.intent();
        let done = self.world().act(&intent.gesture, intent.seen, Instant::now());
        if done.is_ok() {
            lock(&self.0.done).push(intent.gesture.clone());
        }
        done
    }

    async fn settle(&self, quiet: Duration, limit: Duration) -> Result<Settled, PhoneError> {
        let began = Instant::now();
        self.count(|counts| counts.settles += 1);
        let settled = loop {
            let now = Instant::now();
            let (still, next) = {
                let mut world = self.world();
                world.catch_up(now);
                world.stillness(now)
            };
            if still >= quiet {
                break Settled::Quiet;
            }
            if now.duration_since(began) >= limit {
                break Settled::StillMoving;
            }
            let wait = (now + quiet.saturating_sub(still)).min(began + limit);
            let wait = next.map_or(wait, |next| wait.min(next.max(now)));
            sleep_until(wait.max(now + Duration::from_millis(1))).await;
        };
        self.count(|counts| counts.waited += began.elapsed());
        Ok(settled)
    }

    async fn apps(&self) -> Result<Vec<App>, PhoneError> {
        let world = self.world();
        let apps = world.apps.iter().map(|app| App {
            package: app.package().to_owned(),
            label: app.label().to_owned(),
            version: if world.dress.get(app.package()).is_some_and(|dress| dress.updated) {
                "2.0"
            } else {
                "1.0"
            }
            .to_owned(),
            money: MoneySigns::default(),
        });
        Ok(apps.collect())
    }

    async fn presence(&self) -> Result<Presence, PhoneError> {
        Ok(Presence {
            awake: true,
            locked: self.world().trouble.locked,
            idle_seconds: Some(3600),
            in_call: false,
            battery: 81,
            charging: true,
            size: SCREEN,
        })
    }
}
