//! What the tests on a real Android have in common. They use our own app, see `helper/testapp`.

use std::{sync::Arc, time::Duration};

use tactotum_adb::{Device, Server};
use tactotum_core::{
    gesture::{Gesture, Target},
    guard::Guard,
    phone::Phone,
    ports::{self, PhoneError},
    screen::{Node, NodeId, Point, Screen},
    settings::Settings,
    task::Allowed,
};
use tactotum_device::{Phones, Session};

use ports::Phone as _;

pub const APP: &str = "dev.tactotum.testapp";

/// Long enough for a runner of GitHub. `PATIENCE` in seconds, for an emulator without help from the processor.
fn patience() -> Duration {
    let given = std::env::var("PATIENCE").ok().and_then(|seconds| seconds.parse().ok());
    Duration::from_secs(given.unwrap_or(20))
}

pub struct Playground {
    /// Keeps the list up to date for as long as it is there.
    _phones: Phones,
    pub session: Arc<Session>,
    pub adb: Device,
}

impl Playground {
    /// Opens our app at one of its screens. `ANDROID_SERIAL` says on which phone, if there are several.
    pub async fn at(screen: &str) -> Self {
        // What the helper says about itself is worth having when something goes wrong. Only the first test sets it up.
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .with_test_writer()
            .try_init();
        let phones = Phones::open().await.unwrap();
        let wanted = std::env::var("ANDROID_SERIAL").ok();
        let is_it =
            |phone: &Phone| phone.api > 0 && wanted.as_ref().is_none_or(|wanted| *wanted == phone.id.0);
        let mut list = phones.watch();
        let there = tokio::time::timeout(patience(), list.wait_for(|list| list.iter().any(is_it))).await;
        let id = there
            .expect("no phone to test with")
            .unwrap()
            .iter()
            .find(|phone| is_it(phone))
            .unwrap()
            .id
            .clone();
        let adb = Server::open().await.unwrap().device(&id.0);
        let session = phones.session(&id).await.unwrap();
        let playground = Self { _phones: phones, session, adb };
        if !screen.is_empty() {
            playground.open(screen).await;
        }
        playground
    }

    pub async fn shell(&self, command: &str) -> String {
        self.adb.shell(command).await.unwrap().text()
    }

    pub async fn open(&self, screen: &str) {
        self.shell("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard; cmd statusbar collapse").await;
        // As its icon does it, and with nothing left of the time before.
        let icon = "-a android.intent.action.MAIN -c android.intent.category.LAUNCHER";
        let start = format!("am start -W {icon} -n {APP}/.MainActivity --es screen {screen}");
        self.shell(&format!("am force-stop {APP}; {start}")).await;
        self.until(&format!("the screen {screen}"), |screen| {
            screen.package == APP && screen.nodes.iter().any(|node| node.text == "Nothing yet")
        })
        .await;
    }

    pub async fn look(&self) -> Screen {
        self.session.look().await.unwrap()
    }

    /// Looks until something can be seen.
    pub async fn until(&self, what: &str, seen: impl Fn(&Screen) -> bool) -> Screen {
        let end = tokio::time::Instant::now() + patience();
        loop {
            let screen = self.look().await;
            if seen(&screen) {
                return screen;
            }
            // A computer that is short of breath makes Android ask whether to close what does not answer.
            if screen.nodes.iter().any(|node| node.name.ends_with(":id/aerr_wait")) {
                let _ = self.tap(&screen, "aerr_wait").await;
            }
            assert!(tokio::time::Instant::now() < end, "{what} did not come: {}", show(&screen));
            self.session.settle(Duration::from_millis(200), Duration::from_secs(2)).await.unwrap();
        }
    }

    /// Waits until our app says something in its first line.
    pub async fn says(&self, words: &str) -> Screen {
        self.until(words, |screen| {
            screen.nodes.iter().any(|node| node.name.ends_with(":id/status") && node.text == words)
        })
        .await
    }

    pub async fn act(&self, screen: &Screen, gesture: Gesture) -> Result<(), PhoneError> {
        let guard = Guard::new(&[], &Settings::default());
        let allowed = Allowed { send: true, delete: true, apps: Vec::new() };
        self.session.act(&guard.clear(screen, gesture, &allowed).unwrap()).await
    }

    pub async fn tap(&self, screen: &Screen, text: &str) -> Result<(), PhoneError> {
        self.act(screen, Gesture::Tap(target(screen, text))).await
    }

    /// Types into a field as a person would, by keyboard. The guard lets nobody but a person write a password.
    pub async fn type_by_hand(&self, screen: &Screen, field: &str, text: &str) {
        let place = find(screen, field).1.bounds.centre();
        self.shell(&format!("input tap {} {}", place.x, place.y)).await;
        self.until("the cursor", |screen| find(screen, field).1.focused).await;
        self.shell(&format!("input text {text}")).await;
    }

    /// Puts a finger on the glass, or takes it away. Only an emulator can do this.
    pub fn finger(&self, at: Point, down: bool) {
        let (x, y) = (at.x.to_string(), at.y.to_string());
        let status = std::process::Command::new("adb")
            .args([
                "-s",
                self.adb.serial(),
                "emu",
                "event",
                "mouse",
                &x,
                &y,
                "0",
                if down { "1" } else { "0" },
            ])
            .stdout(std::process::Stdio::null())
            .status();
        assert!(status.unwrap().success());
    }

    pub async fn finger_tap(&self, at: Point) {
        self.finger(at, true);
        tokio::time::sleep(Duration::from_millis(60)).await; // As a person does it.
        self.finger(at, false);
    }
}

/// A screen in a few lines, for messages.
fn show(screen: &Screen) -> String {
    let words =
        |node: &Node| [&node.name, &node.text, &node.description, &node.hint].map(String::as_str).join(" ");
    let things: Vec<String> = screen.nodes.iter().map(|node| words(node).trim().to_owned()).collect();
    format!("{} {:?} {:?}: {}", screen.package, screen.generation, screen.windows, things.join(" · "))
}

/// The thing with this text, description, hint or last part of its name.
pub fn find<'a>(screen: &'a Screen, text: &str) -> (NodeId, &'a Node) {
    let name = format!(":id/{text}");
    let is_it = |node: &Node| {
        node.text == text || node.description == text || node.hint == text || node.name.ends_with(&name)
    };
    screen.iter().find(|(_, node)| is_it(node)).unwrap_or_else(|| panic!("no “{text}” in {}", show(screen)))
}

pub fn target(screen: &Screen, text: &str) -> Target {
    Target::Node(find(screen, text).0)
}
