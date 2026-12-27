//! The glass of a phone: what is on it now, or what was on it when a step was done.

use core::pin::Pin;
use std::time::Duration;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QImage, QImageFormat, QPainter, QString};
use tactotum_core::phone::PhoneId;
use tactotum_core::run::RunId;
use tactotum_protocol::{Reply, Request};

use crate::hub::hub;
use crate::model::shell::say;
use crate::moving::{Content, Live, Newest, Picture, Played, Player, Seen};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qpainter.h");
        type QPainter = cxx_qt_lib::QPainter;
        include!("cxx-qt-lib/qimage.h");
        type QImage = cxx_qt_lib::QImage;

        include!(<QtQuick/QQuickItem>);
        type QQuickItem;

        include!("tactotum-window/picture.h");
        #[rust_name = "draw_fitted"]
        unsafe fn drawFitted(painter: *mut QPainter, image: &QImage, width: f64, height: f64);
    }

    unsafe extern "C++Qt" {
        include!(<QtQuick/QQuickPaintedItem>);
        /// Qt's base for whatever draws itself.
        #[qobject]
        type QQuickPaintedItem;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QQuickPaintedItem]
        #[qml_element]
        #[qproperty(QString, phone, READ, WRITE = set_phone, NOTIFY)]
        #[qproperty(i32, longest)]
        #[qproperty(f64, shape, READ, NOTIFY)]
        #[qproperty(bool, seen, READ, NOTIFY)]
        #[qproperty(QString, trouble, READ, NOTIFY)]
        #[qproperty(f64, length, READ, NOTIFY)]
        #[qproperty(f64, position, READ, NOTIFY)]
        #[qproperty(bool, playing, READ, NOTIFY)]
        type Glass = super::GlassRust;

        /// Another picture is to be seen.
        #[qsignal]
        fn drawn(self: Pin<&mut Glass>);

        /// Shows this phone from now on, or none.
        #[cxx_name = "setPhone"]
        fn set_phone(self: Pin<&mut Glass>, phone: QString);

        /// Shows the picture from just before a step.
        #[qinvokable]
        #[cxx_name = "showStep"]
        fn show_step(self: Pin<&mut Glass>, run: &QString, step: i32);

        /// Shows a film from its beginning. `length` becomes more than zero if it can be played.
        #[qinvokable]
        #[cxx_name = "openFilm"]
        fn open_film(self: Pin<&mut Glass>, path: &QString);
        /// Looks at another place of the film, in milliseconds.
        #[qinvokable]
        fn seek(self: &Glass, millis: f64);
        /// Plays the film, so many times as fast as it was. Zero halts it.
        #[qinvokable]
        fn play(self: &Glass, speed: i32);

        #[cxx_override]
        unsafe fn paint(self: Pin<&mut Glass>, painter: *mut QPainter);

    }

    // Qt's own functions, harmless from the window's thread, where all of this runs.
    unsafe extern "RustQt" {
        #[inherit]
        fn width(self: &Glass) -> f64;
        #[inherit]
        fn height(self: &Glass) -> f64;
        #[inherit]
        #[cxx_name = "update"]
        fn draw_again(self: Pin<&mut Glass>);
    }

    impl cxx_qt::Threading for Glass {}
    impl cxx_qt::Constructor<(), BaseArguments = (*mut QQuickItem,)> for Glass {}
}

/// The glass of a phone.
pub struct GlassRust {
    phone: QString,
    /// The longer side of what is asked for, in pixels.
    longest: i32,
    /// Height by width.
    shape: f64,
    /// There is a picture.
    seen: bool,
    trouble: QString,
    image: QImage,
    live: Option<Live>,
    film: Option<Player>,
    /// How long the film is and where it stands, in milliseconds.
    length: f64,
    position: f64,
    playing: bool,
    /// Which picture is wanted. An answer to an earlier wish comes too late.
    wish: u64,
}

impl Default for GlassRust {
    fn default() -> Self {
        Self {
            phone: QString::default(),
            longest: 960,
            shape: 20.0 / 9.0,
            seen: false,
            trouble: QString::default(),
            image: QImage::default(),
            live: None,
            film: None,
            length: 0.0,
            position: 0.0,
            playing: false,
            wish: 0,
        }
    }
}

/// Qt's base wants to be told its parent, and QML does that only afterwards.
impl cxx_qt::Constructor<()> for qobject::Glass {
    type BaseArguments = (*mut qobject::QQuickItem,);
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments((): ()) -> (Self::NewArguments, Self::BaseArguments, Self::InitializeArguments) {
        ((), (std::ptr::null_mut(),), ())
    }

    fn new((): ()) -> GlassRust {
        GlassRust::default()
    }
}

impl qobject::Glass {
    fn set_phone(mut self: Pin<&mut Self>, phone: QString) {
        if self.phone == phone {
            return;
        }
        let mut fields = self.as_mut().rust_mut();
        fields.wish += 1;
        let wish = fields.wish;
        fields.live = None;
        fields.phone = phone;
        self.as_mut().phone_changed();
        self.as_mut().complain("");
        let phone = self.phone.to_string();
        if phone.is_empty() {
            return;
        }
        let (thread, newest) = (self.qt_thread(), Newest::default());
        let longest = self.longest.unsigned_abs();
        // Whatever is told after this glass is gone reaches nobody, and that is as it should be.
        let live = Live::watch(PhoneId(phone), longest, move |seen| match seen {
            Seen::Picture(picture) => {
                if newest.put(picture) {
                    let newest = newest.clone();
                    let _ = thread.queue(move |glass| {
                        if let Some(picture) = newest.take().filter(|_| glass.wish == wish) {
                            glass.show(picture);
                        }
                    });
                }
            }
            Seen::Over(why) => {
                let why = why.map(|why| say(&why)).unwrap_or_default();
                let _ = thread.queue(move |mut glass| {
                    if glass.wish == wish {
                        glass.as_mut().complain(&why);
                    }
                });
            }
        });
        self.rust_mut().live = Some(live);
    }

    fn show_step(mut self: Pin<&mut Self>, run: &QString, step: i32) {
        let mut fields = self.as_mut().rust_mut();
        fields.wish += 1;
        let wish = fields.wish;
        fields.live = None;
        fields.film = None;
        let thread = self.qt_thread();
        let request = Request::StepPicture { run: RunId(run.to_string()), step: step.unsigned_abs() };
        hub().ask(request, move |_, answer| {
            let _ = thread.queue(move |mut glass| {
                if glass.wish != wish {
                    return;
                }
                match answer {
                    Ok(Reply::Picture { jpeg }) => {
                        let content = Content::File(BASE64_STANDARD.decode(jpeg).unwrap_or_default());
                        glass.show(Picture { width: 0, height: 0, content });
                    }
                    Ok(_) => {}
                    Err(why) => glass.as_mut().complain(&say(&why)),
                }
            });
        });
    }

    fn open_film(mut self: Pin<&mut Self>, path: &QString) {
        let mut fields = self.as_mut().rust_mut();
        fields.wish += 1;
        let wish = fields.wish;
        fields.live = None;
        let (thread, newest) = (self.qt_thread(), Newest::default());
        let film = Player::open(path.to_string().into(), move |played| {
            if let Played::Picture(picture) = played {
                if newest.put(picture) {
                    let newest = newest.clone();
                    let _ = thread.queue(move |glass| {
                        if let Some(picture) = newest.take().filter(|_| glass.wish == wish) {
                            glass.show(picture);
                        }
                    });
                }
            } else {
                let _ = thread.queue(move |glass| {
                    if glass.wish == wish {
                        glass.follow(played);
                    }
                });
            }
        });
        self.rust_mut().film = Some(film);
    }

    /// Takes in where the film stands.
    fn follow(mut self: Pin<&mut Self>, played: Played) {
        match played {
            Played::Opened(length) => {
                self.as_mut().rust_mut().length = length.as_millis() as f64;
                self.length_changed();
            }
            Played::At(at, playing) => {
                self.as_mut().rust_mut().position = at.as_millis() as f64;
                self.as_mut().position_changed();
                if self.playing != playing {
                    self.as_mut().rust_mut().playing = playing;
                    self.playing_changed();
                }
            }
            Played::Broken(why) => {
                self.as_mut().rust_mut().film = None;
                self.complain(&why);
            }
            Played::Picture(_) => {}
        }
    }

    fn seek(&self, millis: f64) {
        if let Some(film) = &self.film {
            film.seek(Duration::from_millis(millis.max(0.0) as u64));
        }
    }

    fn play(&self, speed: i32) {
        if let Some(film) = &self.film {
            film.play(speed.unsigned_abs());
        }
    }

    fn show(mut self: Pin<&mut Self>, picture: Picture) {
        let image = match picture.content {
            Content::File(file) => QImage::from_data(&file, None).unwrap_or_default(),
            Content::Pixels(pixels) => {
                // SAFETY: whoever makes such a picture has put four bytes in for each pixel.
                unsafe {
                    QImage::from_raw_bytes(
                        pixels,
                        picture.width,
                        picture.height,
                        QImageFormat::Format_RGBX8888,
                    )
                }
            }
        };
        let seen = !image.is_null();
        if seen {
            let shape = f64::from(image.height()) / f64::from(image.width().max(1));
            if (self.shape - shape).abs() > 0.001 {
                self.as_mut().rust_mut().shape = shape;
                self.as_mut().shape_changed();
            }
        }
        self.as_mut().rust_mut().image = image;
        if self.seen != seen {
            self.as_mut().rust_mut().seen = seen;
            self.as_mut().seen_changed();
        }
        self.as_mut().draw_again();
        self.drawn();
    }

    fn complain(mut self: Pin<&mut Self>, why: &str) {
        let why = QString::from(why);
        if self.trouble != why {
            self.as_mut().rust_mut().trouble = why;
            self.trouble_changed();
        }
    }

    unsafe fn paint(self: Pin<&mut Self>, painter: *mut QPainter) {
        if !self.image.is_null() {
            // SAFETY: Qt calls this with a painter that is ready, and it lives until we return.
            unsafe { qobject::draw_fitted(painter, &self.image, self.width(), self.height()) };
        }
    }
}
