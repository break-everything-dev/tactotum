//! The phone: connecting it, touching it by hand, and the code that unlocks it.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::gesture::Gesture;
use tactotum_core::phone::PhoneId;
use tactotum_core::screen::Size;
use tactotum_protocol::{News, Reply, Request};

use super::renews;
use crate::hub::{Answer, Happening, hub};
use crate::model::phone::{Asked, Stroke, View, gesture, key, typed, unlock_code, view};
use crate::model::shell::say;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        type Handset = super::HandsetRust;

        /// The code has been put into the keyring, so it need not stand in a field any more.
        #[qsignal]
        #[cxx_name = "codeKept"]
        fn code_kept(self: Pin<&mut Handset>);

        /// Looks at another phone.
        #[qinvokable]
        fn choose(self: Pin<&mut Handset>, phone: &QString);
        /// Asks what the phone is doing.
        #[qinvokable]
        #[cxx_name = "lookAgain"]
        fn look_again(self: Pin<&mut Handset>);
        /// Looks for phones in the Wi-Fi.
        #[qinvokable]
        #[cxx_name = "lookAround"]
        fn look_around(self: Pin<&mut Handset>);
        /// Pairs with the phone that shows this code.
        #[qinvokable]
        fn pair(self: Pin<&mut Handset>, address: &QString, code: &QString);
        /// Connects by Wi-Fi.
        #[qinvokable]
        fn connect(self: Pin<&mut Handset>, address: &QString);
        /// Gives up the connection by Wi-Fi.
        #[qinvokable]
        fn disconnect(self: &Handset);
        /// Puts a code into the keyring: `pin`, `password` or `pattern`. `codeKept` follows, or `view.said` says why not.
        #[qinvokable]
        #[cxx_name = "keepCode"]
        fn keep_code(self: Pin<&mut Handset>, kind: &QString, code: &QString);
        /// Takes it out again.
        #[qinvokable]
        #[cxx_name = "forgetCode"]
        fn forget_code(self: &Handset);
        /// Wakes the phone and unlocks it, or locks it.
        #[qinvokable]
        fn wake(self: Pin<&mut Handset>, awake: bool);
        /// Locks the phone and unlocks it, to see whether it works.
        #[qinvokable]
        #[cxx_name = "tryUnlocking"]
        fn try_unlocking(self: Pin<&mut Handset>);

        /// A finger on the glass: where it came down and where it left, as shares of the glass, and how long it stayed.
        #[qinvokable]
        fn touch(self: &Handset, x: f64, y: f64, to_x: f64, to_y: f64, millis: i32, lying: bool);
        /// A key, see `model::phone::key`.
        #[qinvokable]
        fn press(self: Pin<&mut Handset>, key: &QString);
        /// Letters from the keyboard.
        #[qinvokable]
        #[cxx_name = "type"]
        fn write(self: Pin<&mut Handset>, letters: &QString);
    }

    impl cxx_qt::Initialize for Handset {}
    impl cxx_qt::Threading for Handset {}
}

/// The phone.
#[derive(Default)]
pub struct HandsetRust {
    view: QVariant,
    shown: Option<View>,
    asked: Asked,
    /// Letters that wait until the last ones have arrived. They would overtake each other otherwise.
    letters: String,
    writing: bool,
}

impl cxx_qt::Initialize for qobject::Handset {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().listen(move |happening| match happening {
            Happening::Changed => thread.queue(Self::renew).is_ok(),
            Happening::Connected | Happening::News(News::Phones(_)) => thread.queue(Self::look_again).is_ok(),
            _ => !thread.is_destroyed(),
        });
        self.look_again();
    }
}

renews!(qobject::Handset);

impl qobject::Handset {
    fn current(&self) -> View {
        view(&hub().known(), &self.asked)
    }

    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Asked)) {
        change(&mut self.as_mut().rust_mut().asked);
        self.renew();
    }

    fn phone(&self) -> PhoneId {
        PhoneId(self.current().phone)
    }

    /// Asks for something that takes a while, and says on the page what came of it.
    fn attempt(self: Pin<&mut Self>, busy: &str, request: Request, worked: &'static str) {
        let busy = busy.to_owned();
        self.attempt_then(&busy, request, worked, |_| ());
    }

    fn attempt_then(
        self: Pin<&mut Self>,
        busy: &str,
        request: Request,
        worked: &'static str,
        then: impl FnOnce(Pin<&mut Self>) + Send + 'static,
    ) {
        let thread = self.qt_thread();
        self.change(|asked| {
            busy.clone_into(&mut asked.busy);
            asked.said.clear();
        });
        hub().ask(request, move |_, answer: Answer| {
            let _ = thread.queue(move |mut handset| {
                let good = answer.is_ok();
                handset.as_mut().change(|asked| {
                    asked.busy.clear();
                    asked.said = answer.map_or_else(|why| say(&why), |_| worked.to_owned());
                    asked.good = good;
                });
                if good {
                    then(handset);
                }
            });
        });
    }

    fn choose(self: Pin<&mut Self>, phone: &QString) {
        let mut this = self;
        this.as_mut().change(|asked| *asked = Asked { chosen: phone.to_string(), ..Asked::default() });
        this.look_again();
    }

    fn look_again(self: Pin<&mut Self>) {
        let (thread, phone, ready) = (self.qt_thread(), self.phone(), self.current().ready);
        self.renew();
        if !ready {
            return;
        }
        hub().ask(Request::Presence { phone }, move |_, answer| {
            let presence = if let Ok(Reply::Presence(presence)) = answer { Some(presence) } else { None };
            let _ = thread.queue(move |handset| handset.change(|asked| asked.presence = presence));
        });
    }

    fn look_around(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        self.change(|asked| "looking".clone_into(&mut asked.busy));
        hub().ask(Request::Nearby, move |_, answer| {
            let _ = thread.queue(move |handset| {
                handset.change(|asked| {
                    asked.busy.clear();
                    match answer {
                        Ok(Reply::Nearby(nearby)) => asked.nearby = Some(nearby),
                        Ok(_) => {}
                        Err(why) => (asked.said, asked.good) = (say(&why), false),
                    }
                });
            });
        });
    }

    fn pair(self: Pin<&mut Self>, address: &QString, code: &QString) {
        let (address, code) = (address.to_string().trim().to_owned(), code.to_string().replace(' ', ""));
        let words = "Paired. This computer and the phone know each other now.";
        self.attempt_then("pairing", Request::Pair { address, code }, words, Self::look_around);
    }

    fn connect(self: Pin<&mut Self>, address: &QString) {
        let address = address.to_string().trim().to_owned();
        self.attempt("connecting", Request::Connect { address }, "Connected.");
    }

    fn disconnect(&self) {
        hub().send(Request::Disconnect { phone: self.phone() });
    }

    fn keep_code(self: Pin<&mut Self>, kind: &QString, code: &QString) {
        match unlock_code(&kind.to_string(), code.to_string()) {
            Ok(code) => {
                let request = Request::SetCode { phone: self.phone(), code };
                self.attempt_then(
                    "keeping",
                    request,
                    "The code is in the keyring. Try it out once.",
                    Self::code_kept,
                );
            }
            Err(why) => self.change(|asked| (asked.said, asked.good) = (why.to_owned(), false)),
        }
    }

    fn forget_code(&self) {
        hub().send(Request::ForgetCode { phone: self.phone() });
    }

    fn wake(self: Pin<&mut Self>, awake: bool) {
        let phone = self.phone();
        let (busy, request) =
            if awake { ("waking", Request::Wake { phone }) } else { ("locking", Request::Lock { phone }) };
        self.attempt_then(busy, request, "", Self::look_again);
    }

    fn try_unlocking(self: Pin<&mut Self>) {
        let request = Request::TryUnlock { phone: self.phone() };
        self.attempt("unlocking", request, "It works: the phone was locked and unlocked.");
    }

    fn touch(&self, x: f64, y: f64, to_x: f64, to_y: f64, millis: i32, lying: bool) {
        let size = self.asked.presence.map(|presence| presence.size);
        let screen = size.filter(|size| size.width > 0).unwrap_or(Size { width: 1080, height: 2400 });
        self.act(gesture(Stroke { from: (x, y), to: (to_x, to_y), millis }, screen, lying));
    }

    fn press(self: Pin<&mut Self>, name: &QString) {
        if let Some(gesture) = key(&name.to_string()) {
            self.act(gesture);
        }
    }

    fn act(&self, gesture: Gesture) {
        hub().send(by_hand(self.phone(), gesture));
    }

    fn write(mut self: Pin<&mut Self>, letters: &QString) {
        self.as_mut().rust_mut().letters.push_str(&letters.to_string());
        self.send_letters();
    }

    fn send_letters(mut self: Pin<&mut Self>) {
        if self.writing || self.letters.is_empty() {
            return;
        }
        let (thread, phone) = (self.qt_thread(), self.phone());
        let mut fields = self.as_mut().rust_mut();
        fields.writing = true;
        let gesture = typed(std::mem::take(&mut fields.letters));
        hub().ask(by_hand(phone, gesture), move |hub, answer| {
            if let Err(why) = answer {
                hub.complain(&say(&why));
            }
            let _ = thread.queue(|mut handset| {
                handset.as_mut().rust_mut().writing = false;
                handset.send_letters();
            });
        });
    }
}

/// What a person does themselves, on whatever the phone shows now.
fn by_hand(phone: PhoneId, gesture: Gesture) -> Request {
    Request::Touch { phone, gesture, seen: None, look: None, allowed: None }
}
