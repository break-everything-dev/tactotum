//! The made-up phone, with everything around it that a real one has: a lock, a moving image, fingers.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use tactotum_core::demonstration::{Deed, Demonstration, Moment};
use tactotum_core::gesture::{Gesture, Target};
use tactotum_core::guard::Cleared;
use tactotum_core::phone::{App, Link, Phone, PhoneId, Presence, Reach};
use tactotum_core::ports::{self, PhoneError, Settled};
use tactotum_core::screen::{NodeId, Picture, Point, Screen};
use tactotum_device::{Answer, Code, Filmed, Frame, FrameKind, Locked, Nearby, News, Notice, Trouble, Work};
use tactotum_testkit::FakePhone;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::time::Instant;

use crate::world::{Camera, Film, Handset, Hold, OnPhone, Phones, Show, View};

/// How often the moving image looks whether something has moved.
const LOOK: Duration = Duration::from_millis(150);

/// One made-up phone.
pub struct PretendPhones {
    list: watch::Sender<Vec<Phone>>,
    handset: Arc<PretendHandset>,
}

impl PretendPhones {
    pub fn new() -> Self {
        let phone = Phone {
            id: PhoneId("made-up".to_owned()),
            name: "Made-up phone".to_owned(),
            android: "16".to_owned(),
            api: 36,
            link: Link::Emulator,
            reach: Reach::Ready,
        };
        Self { list: watch::Sender::new(vec![phone]), handset: Arc::new(PretendHandset::new()) }
    }
}

#[cfg(test)]
impl PretendPhones {
    /// What a person with the phone in their hands can do.
    pub fn in_hand(&self) -> &PretendHandset {
        &self.handset
    }

    /// Takes the phone away, or brings it back.
    pub fn plug(&self, there: bool) {
        self.list.send_modify(|phones| {
            for phone in phones {
                phone.reach = if there { Reach::Ready } else { Reach::Silent };
            }
        });
    }
}

#[async_trait]
impl Phones for PretendPhones {
    fn watch(&self) -> watch::Receiver<Vec<Phone>> {
        self.list.subscribe()
    }

    fn trouble(&self) -> Option<Trouble> {
        None
    }

    async fn nearby(&self) -> Result<Vec<Nearby>, Trouble> {
        tokio::time::sleep(Duration::from_millis(400)).await;
        Ok(vec![Nearby { name: "Made-up tablet".into(), address: "192.0.2.7:37099".into(), pairing: true }])
    }

    async fn pair(&self, _address: &str, code: &str) -> Result<(), Trouble> {
        tokio::time::sleep(Duration::from_millis(400)).await;
        if code == "123456" { Ok(()) } else { Err(Trouble::NotPaired) }
    }

    async fn connect(&self, _address: &str) -> Result<(), Trouble> {
        Err(Trouble::NotConnected)
    }

    async fn disconnect(&self, _phone: &PhoneId) -> Result<(), Trouble> {
        Err(Trouble::Other("this phone is only made up and cannot leave".to_owned()))
    }

    async fn handset(&self, phone: &PhoneId) -> Result<Arc<dyn Handset>, Trouble> {
        if self.list.borrow().iter().any(|known| known.id == *phone && known.reach == Reach::Ready) {
            Ok(self.handset.clone())
        } else {
            Err(Trouble::NotConnected)
        }
    }
}

/// The state around the screen.
#[derive(Debug, Clone, Copy)]
struct Around {
    awake: bool,
    locked: bool,
    /// It cannot be opened without a code.
    needs_code: bool,
    touched: Option<Instant>,
    in_call: bool,
}

/// What the lock screen says to a code.
#[derive(Clone, Default)]
#[cfg_attr(not(test), expect(dead_code, reason = "only in tests does it refuse a code"))]
pub enum Verdict {
    #[default]
    Right,
    Locked(Locked),
    /// Nobody hears of it any more.
    Silence,
}

#[derive(Default)]
struct LockScreen {
    verdict: Verdict,
    /// So many codes have been sent.
    codes: u32,
}

/// The made-up phone.
pub struct PretendHandset {
    lock_screen: Mutex<LockScreen>,
    phone: FakePhone,
    around: Mutex<Around>,
    news: broadcast::Sender<News>,
    /// How long its camera takes. Without it, there is none.
    films_after: Mutex<Option<Duration>>,
    /// Who watches what is done on it.
    pupil: Mutex<Option<mpsc::UnboundedSender<Moment>>>,
}

impl PretendHandset {
    fn new() -> Self {
        let around = Around { awake: false, locked: true, needs_code: false, touched: None, in_call: false };
        Self {
            lock_screen: Mutex::default(),
            phone: FakePhone::default(),
            around: Mutex::new(around),
            news: broadcast::Sender::new(16),
            films_after: Mutex::default(),
            pupil: Mutex::default(),
        }
    }

    fn change(&self, what: impl FnOnce(&mut Around)) {
        what(&mut self.around.lock().unwrap_or_else(PoisonError::into_inner));
        let _ = self.news.send(News::Presence);
    }

    fn around(&self) -> Around {
        *self.around.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show_pupil(&self, before: Screen, gesture: &Gesture, since: Instant) {
        let pupil = self.pupil.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some(pupil) = pupil else { return };
        if let Some(deed) = deed(gesture, &before) {
            let at_millis = since.elapsed().as_millis() as u64;
            let _ = pupil.send(Moment { at_millis, before, deed });
        }
    }
}

#[cfg(test)]
impl PretendHandset {
    pub fn fake(&self) -> &FakePhone {
        &self.phone
    }

    /// Somebody touches the glass.
    pub fn finger(&self) {
        self.change(|around| {
            around.touched = Some(Instant::now());
            (around.awake, around.locked) = (true, false);
        });
        let _ = self.news.send(News::Finger);
    }

    pub fn ring(&self, in_call: bool) {
        self.change(|around| around.in_call = in_call);
    }

    /// What it says to codes from now on.
    pub fn says_to_codes(&self, verdict: Verdict) {
        self.lock_screen.lock().unwrap_or_else(PoisonError::into_inner).verdict = verdict;
    }

    /// How many codes were sent to it.
    pub fn codes(&self) -> u32 {
        self.lock_screen.lock().unwrap_or_else(PoisonError::into_inner).codes
    }

    pub fn needs_code(&self) {
        self.change(|around| around.needs_code = true);
    }

    /// It can be filmed, and the first picture comes after this time.
    pub fn films_after(&self, time: Duration) {
        *self.films_after.lock().unwrap_or_else(PoisonError::into_inner) = Some(time);
    }

    pub fn is_locked(&self) -> bool {
        self.around().locked
    }
}

/// What the owner would have done with a finger.
fn deed(gesture: &Gesture, screen: &Screen) -> Option<Deed> {
    let place = |target: &Target| -> (Point, Option<NodeId>) {
        match target {
            Target::Node(id) => {
                (screen.node(*id).map(|node| node.bounds.centre()).unwrap_or_default(), Some(*id))
            }
            Target::Point(point) => {
                let under = screen.iter().filter(|(_, node)| node.bounds.contains(*point)).last();
                (*point, under.map(|(id, _)| id))
            }
        }
    };
    Some(match gesture {
        Gesture::Open { package, .. } => Deed::Opened { package: package.clone() },
        Gesture::Tap(target) => {
            let (at, node) = place(target);
            Deed::Tapped { at, node }
        }
        Gesture::DoubleTap(target) => {
            let (at, node) = place(target);
            Deed::DoubleTapped { at, node }
        }
        Gesture::Hold(target) => {
            let (at, node) = place(target);
            Deed::Held { at, node }
        }
        Gesture::Write { target, text, .. } => {
            let node = target.as_ref().and_then(|target| place(target).1);
            Deed::Wrote { node, text: text.clone(), secret: false }
        }
        Gesture::Swipe { from, to, millis } => Deed::Swiped { from: *from, to: *to, millis: *millis },
        Gesture::Press(key) => Deed::Pressed(*key),
        Gesture::Scroll { .. } => return None,
    })
}

#[async_trait]
impl ports::Phone for PretendHandset {
    async fn look(&self) -> Result<Screen, PhoneError> {
        self.phone.look().await
    }

    async fn picture(&self, longest: u32) -> Result<Picture, PhoneError> {
        self.phone.picture(longest).await
    }

    async fn act(&self, intent: &Cleared) -> Result<(), PhoneError> {
        let (before, since) = (self.phone.peek().screen, Instant::now());
        self.phone.act(intent).await?;
        self.show_pupil(before, &intent.intent().gesture, since);
        Ok(())
    }

    async fn settle(&self, quiet: Duration, limit: Duration) -> Result<Settled, PhoneError> {
        self.phone.settle(quiet, limit).await
    }

    async fn apps(&self) -> Result<Vec<App>, PhoneError> {
        self.phone.apps().await
    }

    async fn presence(&self) -> Result<Presence, PhoneError> {
        let around = self.around();
        Ok(Presence {
            awake: around.awake,
            locked: around.locked,
            idle_seconds: Some(around.touched.map_or(3600, |touched| touched.elapsed().as_secs())),
            in_call: around.in_call,
            ..self.phone.presence().await?
        })
    }
}

#[async_trait]
impl Handset for PretendHandset {
    fn as_phone(&self) -> &dyn ports::Phone {
        self
    }

    fn limits(&self) -> Vec<String> {
        vec!["This phone is only made up. It cannot be filmed.".to_owned()]
    }

    fn news(&self) -> broadcast::Receiver<News> {
        self.news.subscribe()
    }

    async fn begin(&self, work: Work) -> Result<Box<dyn Hold>, Trouble> {
        let _ = work;
        Ok(Box::new(PretendHold(self.news.subscribe())))
    }

    async fn unlock(&self, code: Option<&Code>) -> Result<(), Locked> {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let around = self.around();
        if around.locked && around.needs_code {
            if code.is_none() {
                return Err(Locked::NoCode { wanted: None });
            }
            let verdict = {
                let mut lock = self.lock_screen.lock().unwrap_or_else(PoisonError::into_inner);
                lock.codes += 1;
                lock.verdict.clone()
            };
            match verdict {
                Verdict::Right => {}
                Verdict::Locked(locked) => return Err(locked),
                Verdict::Silence => std::future::pending().await,
            }
        }
        self.change(|around| (around.awake, around.locked) = (true, false));
        Ok(())
    }

    async fn lock(&self) -> Result<(), Trouble> {
        tokio::time::sleep(Duration::from_millis(200)).await;
        self.change(|around| (around.awake, around.locked) = (false, true));
        Ok(())
    }

    async fn view(&self, longest: u32) -> Result<Box<dyn View>, Trouble> {
        Ok(Box::new(PretendView { phone: self.phone.clone(), longest, last: None, began: Instant::now() }))
    }

    fn camera(&self) -> Option<Box<dyn Camera>> {
        let films_after = *self.films_after.lock().unwrap_or_else(PoisonError::into_inner);
        films_after.map(|after| Box::new(PretendCamera(after)) as Box<dyn Camera>)
    }

    async fn notice(&self, _notice: &Notice) -> Result<Box<dyn OnPhone>, Trouble> {
        Ok(Box::new(NobodyAnswers))
    }

    async fn show(&self) -> Result<Box<dyn Show>, Trouble> {
        let (pupil, moments) = mpsc::unbounded_channel();
        *self.pupil.lock().unwrap_or_else(PoisonError::into_inner) = Some(pupil);
        self.change(|around| (around.awake, around.locked) = (true, false));
        Ok(Box::new(PretendShow { phone: self.phone.clone(), moments, seen: Vec::new() }))
    }
}

struct PretendHold(broadcast::Receiver<News>);

#[async_trait]
impl Hold for PretendHold {
    async fn taken_over(&self) -> PhoneError {
        let mut news = self.0.resubscribe();
        while !matches!(news.recv().await, Ok(News::Finger) | Err(broadcast::error::RecvError::Closed)) {}
        PhoneError::TakenOver
    }

    async fn end(self: Box<Self>) {}
}

/// A picture whenever something has moved. They are PNG files and not JPEG: whoever shows them looks at the
/// first bytes anyway.
struct PretendView {
    phone: FakePhone,
    longest: u32,
    last: Option<Screen>,
    began: Instant,
}

#[async_trait]
impl View for PretendView {
    async fn next(&mut self) -> Option<Frame> {
        loop {
            let screen = self.phone.peek().screen;
            if self.last.as_ref() != Some(&screen) {
                self.last = Some(screen);
                let picture = ports::Phone::picture(&self.phone, self.longest).await.ok()?;
                return Some(Frame {
                    kind: FrameKind::Jpeg,
                    key: true,
                    size: picture.size,
                    micros: self.began.elapsed().as_micros() as u64,
                    bytes: picture.bytes.into(),
                });
            }
            tokio::time::sleep(LOOK).await;
        }
    }
}

struct NobodyAnswers;

#[async_trait]
impl OnPhone for NobodyAnswers {
    async fn answer(&mut self) -> Answer {
        std::future::pending().await
    }
}

struct PretendShow {
    phone: FakePhone,
    moments: mpsc::UnboundedReceiver<Moment>,
    seen: Vec<Moment>,
}

#[async_trait]
impl Show for PretendShow {
    async fn next(&mut self) -> Option<Moment> {
        let moment = self.moments.recv().await?;
        self.seen.push(moment.clone());
        Some(moment)
    }

    async fn finish(mut self: Box<Self>) -> Result<Demonstration, Trouble> {
        while let Ok(moment) = self.moments.try_recv() {
            self.seen.push(moment);
        }
        Ok(Demonstration { moments: self.seen, last: Some(self.phone.peek().screen) })
    }
}

/// Films nothing, but begins and ends like a real one.
struct PretendCamera(Duration);

impl Camera for PretendCamera {
    fn film(self: Box<Self>, _to: &Path, _sound: bool) -> Box<dyn Film> {
        Box::new(PretendFilm(Instant::now() + self.0))
    }
}

/// Has its first picture at this time.
struct PretendFilm(Instant);

#[async_trait]
impl Film for PretendFilm {
    fn position(&self) -> Duration {
        self.0.elapsed()
    }

    async fn finish(self: Box<Self>) -> Result<Filmed, Trouble> {
        if self.0 > Instant::now() {
            return Err(Trouble::Other("it was over before the phone showed its screen".to_owned()));
        }
        Ok(Filmed { path: PathBuf::new(), length: self.position(), bytes: 0 })
    }
}
