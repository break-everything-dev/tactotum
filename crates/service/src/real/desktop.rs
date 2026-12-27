//! Notices on the desktop, and keeping the laptop awake while a task runs.

use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Mutex;
use tokio::sync::mpsc;
use zbus::export::futures_core::Stream;
use zbus::{Connection, OwnedFd, Variant};

use crate::world::{Choice, Desktop, DesktopNotice, OnDesktop};

/// Never goes away by itself.
const STAYS: i32 = 0;
/// Goes when the desktop thinks that it should.
const AS_USUAL: i32 = -1;
/// A click and the end of its notice are told within this time, in whichever order they are heard.
const AT_ONCE: Duration = Duration::from_millis(100);

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    #[expect(clippy::too_many_arguments, reason = "the specification wants them")]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    fn close_notification(&self, id: u32) -> zbus::Result<()>;

    fn get_capabilities(&self) -> zbus::Result<Vec<String>>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login {
    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> zbus::Result<OwnedFd>;
}

/// The desktop that the user has logged in to, if there is one.
#[derive(Debug, Default)]
pub struct RealDesktop {
    session: Mutex<Option<Connection>>,
}

impl RealDesktop {
    /// The bus of the session. It may come later than we do, or be started anew.
    async fn session(&self) -> zbus::Result<Connection> {
        let mut session = self.session.lock().await;
        if let Some(connection) = &*session {
            return Ok(connection.clone());
        }
        let connection = Connection::session().await?;
        *session = Some(connection.clone());
        Ok(connection)
    }

    #[cfg(test)]
    fn with(connection: Connection) -> Self {
        Self { session: Mutex::new(Some(connection)) }
    }

    async fn show(&self, notice: &DesktopNotice) -> zbus::Result<RealNotice> {
        let notifications = NotificationsProxy::new(&self.session().await?).await?;
        // Listen first, so that a quick click is not lost.
        let clicks = notifications.receive_action_invoked().await?;
        let closings = notifications.receive_notification_closed().await?;
        // What stands in a notice may come from the screen of a phone, and must not become a link.
        let marked = notifications.get_capabilities().await?.iter().any(|ability| ability == "body-markup");
        let text = if marked { without_markup(&notice.text) } else { notice.text.clone() };
        let actions: Vec<&str> =
            notice.buttons.iter().flat_map(|&(choice, label)| [key(choice), label]).collect();
        let hints = HashMap::from([("urgency", Variant::U8(1)), ("category", Variant::from("device"))]);
        let expires = if notice.stays { STAYS } else { AS_USUAL };
        let id = notifications
            .notify("Tactotum", 0, "tactotum", &notice.title, &text, &actions, hints, expires)
            .await?;
        let (chosen, choice) = mpsc::channel(1);
        let listening = tokio::spawn(async move {
            let (mut clicks, mut closings) = (clicks, closings);
            let choice = loop {
                tokio::select! {
                    click = next(&mut clicks) => match click.as_ref().map(ActionInvoked::args) {
                        Some(Ok(click)) if click.id == id => break choice_of(&click.action_key),
                        Some(_) => {}
                        None => break None,
                    },
                    closing = next(&mut closings) => match closing.as_ref().map(NotificationClosed::args) {
                        // Pressing a button closes the notice as well, and we may see that first.
                        Some(Ok(closing)) if closing.id == id => break just_pressed(&mut clicks, id).await,
                        Some(_) => {}
                        None => break None,
                    },
                }
            };
            // Nobody may wait for it any more.
            let _ = chosen.send(choice).await;
        });
        Ok(RealNotice { id, notifications: Some(notifications), choice, listening: listening.abort_handle() })
    }
}

/// The button that was pressed at the moment when a notice was closed, if any was.
async fn just_pressed(clicks: &mut ActionInvokedStream, id: u32) -> Option<Choice> {
    while let Ok(Some(click)) = tokio::time::timeout(AT_ONCE, next(clicks)).await {
        if let Ok(click) = click.args()
            && click.id == id
        {
            return choice_of(&click.action_key);
        }
    }
    None
}

/// The next thing in a stream, without a crate for this one line.
async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    std::future::poll_fn(|context| std::pin::Pin::new(&mut *stream).poll_next(context)).await
}

#[async_trait]
impl Desktop for RealDesktop {
    async fn has_notices(&self) -> bool {
        let asked = async { NotificationsProxy::new(&self.session().await?).await?.get_capabilities().await };
        asked.await.is_ok()
    }

    async fn notice(&self, notice: DesktopNotice) -> Option<Box<dyn OnDesktop>> {
        match self.show(&notice).await {
            Ok(shown) => Some(Box::new(shown)),
            Err(error) => {
                tracing::info!(%error, "there is no desktop to show notices");
                *self.session.lock().await = None;
                None
            }
        }
    }

    async fn stay_awake(&self, why: &str) -> Option<Box<dyn Send>> {
        let lock = async {
            let system = Connection::system().await?;
            LoginProxy::new(&system).await?.inhibit("sleep:idle", "Tactotum", why, "block").await
        };
        match lock.await {
            Ok(lock) => Some(Box::new(lock)),
            Err(error) => {
                tracing::info!(%error, "this computer cannot be kept awake");
                None
            }
        }
    }
}

/// A notice that can be seen.
struct RealNotice {
    id: u32,
    /// `None` if it should stay when this is dropped.
    notifications: Option<NotificationsProxy<'static>>,
    choice: mpsc::Receiver<Option<Choice>>,
    listening: tokio::task::AbortHandle,
}

#[async_trait]
impl OnDesktop for RealNotice {
    async fn choice(&mut self) -> Option<Choice> {
        self.choice.recv().await.flatten()
    }

    fn leave(mut self: Box<Self>) {
        self.notifications = None;
    }
}

impl Drop for RealNotice {
    fn drop(&mut self) {
        self.listening.abort();
        let Some(notifications) = self.notifications.take() else { return };
        let id = self.id;
        // Closing takes a moment, and nobody waits for it. When the service ends, there may be nobody left to do it.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { notifications.close_notification(id).await });
        }
    }
}

const KEYS: [(Choice, &str); 5] = [
    (Choice::Skip, "skip"),
    (Choice::Later, "later"),
    (Choice::StartNow, "start"),
    (Choice::Allow, "allow"),
    (Choice::Refuse, "refuse"),
];

fn key(choice: Choice) -> &'static str {
    KEYS.iter().find(|(other, _)| *other == choice).map_or("", |(_, key)| key)
}

fn choice_of(key: &str) -> Option<Choice> {
    KEYS.iter().find(|(_, other)| *other == key).map(|&(choice, _)| choice)
}

fn without_markup(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
#[expect(
    clippy::used_underscore_binding,
    clippy::unused_self,
    reason = "the made-up desktop ignores most things"
)]
mod tests {
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex as StdMutex};

    use zbus::object_server::SignalEmitter;

    use super::*;

    /// A desktop that writes down what it is told.
    #[derive(Clone, Default)]
    struct MadeUp(Arc<StdMutex<Vec<String>>>);

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl MadeUp {
        #[expect(clippy::too_many_arguments, reason = "the specification wants them")]
        async fn notify(
            &self,
            #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
            _app_name: String,
            _replaces_id: u32,
            _app_icon: String,
            summary: String,
            body: String,
            actions: Vec<String>,
            _hints: HashMap<String, Variant<'_>>,
            expire_timeout: i32,
        ) -> u32 {
            self.0
                .lock()
                .unwrap()
                .push(format!("{summary} | {body} | {} | {expire_timeout}", actions.join(",")));
            // Somebody else's notice, and then ours: quicker than anybody can listen.
            Self::action_invoked(&emitter, 6, "skip".into()).await.unwrap();
            if let Some(last) = actions.iter().rev().nth(1) {
                Self::action_invoked(&emitter, 7, last.clone()).await.unwrap();
                // Pressing a button closes a notice, says the specification.
                Self::notification_closed(&emitter, 7, 2).await.unwrap();
            }
            7
        }

        fn close_notification(&self, id: u32) {
            self.0.lock().unwrap().push(format!("closed {id}"));
        }

        fn get_capabilities(&self) -> Vec<String> {
            vec!["actions".into(), "body-markup".into()]
        }

        #[zbus(signal)]
        async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: String)
        -> zbus::Result<()>;

        #[zbus(signal)]
        async fn notification_closed(emitter: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;
    }

    async fn desktop() -> (RealDesktop, MadeUp, Connection) {
        let made_up = MadeUp::default();
        let (ours, theirs) = UnixStream::pair().unwrap();
        for end in [&ours, &theirs] {
            end.set_nonblocking(true).unwrap();
        }
        let served = zbus::connection::Builder::unix_stream(theirs)
            .server(zbus::Guid::generate())
            .p2p()
            .serve_at("/org/freedesktop/Notifications", made_up.clone())
            .build();
        let connected = zbus::connection::Builder::unix_stream(ours).p2p().build();
        let (served, connected) = tokio::join!(served, connected);
        (RealDesktop::with(connected.unwrap()), made_up, served.unwrap())
    }

    #[tokio::test]
    async fn a_click_is_heard_and_the_notice_goes_when_it_is_of_no_use_any_more() {
        let (desktop, made_up, _served) = desktop().await;
        let notice = DesktopNotice {
            title: "“Lights” begins at 19:30".into(),
            text: "<a href=\"x\">Tap</a> & win".into(),
            buttons: vec![(Choice::Skip, "Skip"), (Choice::Later, "Later")],
            stays: true,
        };
        let mut shown = desktop.notice(notice).await.unwrap();
        assert_eq!(shown.choice().await, Some(Choice::Later));
        drop(shown);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(
            *made_up.0.lock().unwrap(),
            [
                "“Lights” begins at 19:30 | &lt;a href=\"x\"&gt;Tap&lt;/a&gt; &amp; win | skip,Skip,later,Later | 0",
                "closed 7"
            ]
        );
    }

    #[tokio::test]
    async fn a_button_counts_although_the_desktop_closes_the_notice_at_the_same_moment() {
        let (desktop, _made_up, _served) = desktop().await;
        // Which of the two is seen first is a matter of luck.
        for time in 0..50 {
            let buttons = vec![(Choice::Skip, "Skip")];
            let notice = DesktopNotice { title: "Soon".into(), text: String::new(), buttons, stays: true };
            let mut shown = desktop.notice(notice).await.unwrap();
            assert_eq!(shown.choice().await, Some(Choice::Skip), "the {time}th time");
        }
    }

    #[tokio::test]
    async fn what_is_only_told_stays_until_it_has_been_read() {
        let (desktop, made_up, _served) = desktop().await;
        let notice =
            DesktopNotice { title: "Done".into(), text: String::new(), buttons: vec![], stays: false };
        desktop.notice(notice).await.unwrap().leave();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(*made_up.0.lock().unwrap(), ["Done |  |  | -1"]);
    }
}
