//! A film of what was done, played, halted, and looked at anywhere.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tactotum_film::{Error, Film, Packing};

use super::decode::Decoder;
use super::{Content, Picture};

/// While it plays, the time is told at least this often.
const TELLS: Duration = Duration::from_millis(100);

/// What becomes of playing a film.
#[derive(Debug, PartialEq, Eq)]
pub enum Played {
    /// It can be played, and is this long.
    Opened(Duration),
    /// What is to be seen now.
    Picture(Picture),
    /// Where it is, and whether it goes on by itself.
    At(Duration, bool),
    /// It cannot be played, in words for people.
    Broken(String),
}

#[derive(Debug, Clone, Copy)]
enum Order {
    Seek(Duration),
    /// So many times as fast as it was. Zero halts it.
    Play(u32),
}

/// Plays a film for as long as it exists.
#[derive(Debug)]
pub struct Player {
    orders: Sender<Order>,
}

impl Player {
    /// Opens a film and shows how it begins. `tell` hears what becomes of it, on another thread.
    pub fn open(path: PathBuf, tell: impl Fn(Played) + Send + 'static) -> Self {
        let (orders, waiting) = mpsc::channel();
        thread::spawn(move || match Projector::open(&path) {
            Ok(projector) => projector.run(&waiting, &tell),
            Err(why) => tell(Played::Broken(why)),
        });
        Self { orders }
    }

    /// Looks at another place, and stays there if it stood still.
    pub fn seek(&self, to: Duration) {
        self.order(Order::Seek(to));
    }

    /// Goes on by itself, so many times as fast as it was. Zero halts it.
    pub fn play(&self, speed: u32) {
        self.order(Order::Play(speed));
    }

    fn order(&self, order: Order) {
        // Without a film that could be opened, nobody listens any more, and `Broken` has said so.
        let _ = self.orders.send(order);
    }
}

struct Projector {
    film: Film,
    decoder: Option<Decoder>,
    /// The frame that the decoder has seen last.
    decoded: Option<usize>,
    /// The frame that is shown.
    shown: Option<usize>,
}

impl Projector {
    fn open(path: &std::path::Path) -> Result<Self, String> {
        let film = Film::open(path).map_err(|why| match why {
            Error::Io(why) => format!("The film cannot be opened: {why}."),
            why => format!("The film cannot be played: {why}."),
        })?;
        let needs_decoder = film.samples().iter().any(|sample| sample.packing == Packing::H264);
        let decoder = if needs_decoder { Decoder::new() } else { None };
        if needs_decoder && decoder.is_none() {
            return Err("This computer has no decoder for films.".into());
        }
        Ok(Self { film, decoder, decoded: None, shown: None })
    }

    fn run(mut self, orders: &Receiver<Order>, tell: &impl Fn(Played)) {
        let length = self.film.length();
        tell(Played::Opened(length));
        let (mut at, mut speed) = (Duration::ZERO, 0_u32);
        // When and where it began to go on by itself.
        let mut begun = (Instant::now(), at);
        let mut order = None;
        loop {
            match order {
                Some(Order::Seek(to)) => at = to.min(length),
                Some(Order::Play(wanted)) => {
                    // Whoever presses play at the end wants to see it again.
                    at = if wanted > 0 && speed == 0 && at >= length { Duration::ZERO } else { at };
                    speed = wanted;
                }
                None if speed > 0 => at = (begun.1 + begun.0.elapsed() * speed).min(length),
                None => {}
            }
            if order.is_some() {
                begun = (Instant::now(), at);
            }
            if at >= length {
                speed = 0;
            }
            if let Some(picture) = self.show(self.film.shown_at(at)) {
                tell(Played::Picture(picture));
            }
            tell(Played::At(at, speed > 0));
            order = if speed == 0 {
                // It stands still, and so do we.
                match orders.recv() {
                    Ok(order) => Some(order),
                    Err(_) => return,
                }
            } else {
                match orders.recv_timeout(self.until_next(at, speed)) {
                    Ok(order) => Some(order),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            };
            // Of many places in a row, such as those of a mouse that is being dragged, only the last counts.
            while matches!(order, Some(Order::Seek(_))) {
                let Ok(newer) = orders.try_recv() else { break };
                order = Some(newer);
            }
        }
    }

    /// How long nothing changes.
    fn until_next(&self, at: Duration, speed: u32) -> Duration {
        let sample = self.film.samples()[self.film.shown_at(at)];
        ((sample.at + sample.lasts).saturating_sub(at) / speed).min(TELLS)
    }

    /// The picture of a frame, if it is another one than before.
    fn show(&mut self, frame: usize) -> Option<Picture> {
        if self.shown == Some(frame) {
            return None;
        }
        let sample = self.film.samples()[frame];
        let picture = match sample.packing {
            Packing::Jpeg => self.film.read(frame).ok().map(|bytes| Picture {
                width: sample.width.into(),
                height: sample.height.into(),
                content: Content::File(bytes),
            }),
            Packing::H264 => self.decode(frame),
        };
        if picture.is_some() {
            self.shown = Some(frame);
        }
        picture
    }

    fn decode(&mut self, frame: usize) -> Option<Picture> {
        let key = self.film.begin_for(frame);
        // Going on is quicker than beginning again, but only forwards and up to the next frame that stands alone.
        let from = self.decoded.filter(|last| (key..frame).contains(last)).map_or(key, |last| last + 1);
        let decoder = self.decoder.as_mut()?;
        let mut picture = None;
        for each in from..=frame {
            let bytes = self.film.read(each).ok()?;
            picture = decoder.decode(&bytes).or(picture);
            self.decoded = Some(each);
        }
        picture
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tactotum_film::{Frame, Writer};

    use super::*;

    /// Three pictures: at the beginning, after one second and after three. The film lasts four.
    fn film(path: &Path) {
        let mut writer = Writer::new(path);
        for (second, bytes) in [(0, b"one"), (1, b"two"), (3, b"six")] {
            let at = Duration::from_secs(second);
            writer
                .frame(&Frame { at, packing: Packing::Jpeg, key: true, width: 9, height: 20, bytes })
                .unwrap();
        }
        writer.finish(Duration::from_secs(4)).unwrap();
    }

    fn told(waiting: &Receiver<Played>, until: impl Fn(&Played) -> bool) -> Vec<Played> {
        let mut told = Vec::new();
        while told.last().is_none_or(|last| !until(last)) {
            told.push(waiting.recv_timeout(Duration::from_secs(5)).unwrap());
        }
        told
    }

    fn pictures(told: &[Played]) -> Vec<&[u8]> {
        let bytes = |one: &'_ Played| matches!(one, Played::Picture(_));
        told.iter()
            .filter(|one| bytes(one))
            .map(|one| match one {
                Played::Picture(Picture { content: Content::File(bytes), .. }) => bytes.as_slice(),
                _ => &[],
            })
            .collect()
    }

    #[test]
    fn a_film_is_looked_at_anywhere_and_played_to_its_end() {
        let path = std::env::temp_dir().join(format!("tactotum-film-{}.mp4", std::process::id()));
        film(&path);
        let (tell, waiting) = mpsc::channel();
        let player = Player::open(path.clone(), move |played| drop(tell.send(played)));
        let still = |at: u64| move |played: &Played| *played == Played::At(Duration::from_secs(at), false);
        let begun = told(&waiting, still(0));
        assert_eq!(begun[0], Played::Opened(Duration::from_secs(4)));
        assert_eq!(pictures(&begun), [b"one"]);
        player.seek(Duration::from_secs(2));
        assert_eq!(pictures(&told(&waiting, still(2))), [b"two"]);
        player.play(0);
        player.seek(Duration::from_secs(3));
        assert_eq!(
            pictures(&told(&waiting, still(3))),
            [b"six"],
            "halting does not swallow what comes after it"
        );
        player.seek(Duration::from_secs(2));
        told(&waiting, still(2));
        player.seek(Duration::from_secs(99));
        assert_eq!(pictures(&told(&waiting, still(4))), [b"six"]);
        // At its end, playing begins again.
        player.play(8);
        let whole = told(&waiting, still(4));
        assert_eq!(pictures(&whole), [&b"one"[..], b"two", b"six"]);
        assert!(whole.len() > 4, "the time is told on the way");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn what_is_no_film_is_said_to_be_none() {
        let (tell, waiting) = mpsc::channel();
        let _player = Player::open("/nonexistent/film.mp4".into(), move |played| drop(tell.send(played)));
        let Played::Broken(why) = waiting.recv_timeout(Duration::from_secs(5)).unwrap() else {
            panic!("broken")
        };
        assert!(why.starts_with("The film cannot be opened"), "{why}");
    }

    #[test]
    #[ignore = "needs the library libopenh264"]
    fn a_film_in_h264_is_decoded_from_the_nearest_frame_that_stands_alone() {
        use openh264::encoder::{Encoder, EncoderConfig};
        use openh264::formats::{RgbSliceU8, YUVBuffer};

        let path = std::env::temp_dir().join(format!("tactotum-h264-{}.mp4", std::process::id()));
        let api = super::super::decode::load().unwrap();
        let mut encoder = Encoder::with_api_config(api, EncoderConfig::new()).unwrap();
        let mut writer = Writer::new(&path);
        for second in 0..6_u64 {
            let grey = vec![40 * second as u8 + 20; 160 * 320 * 3];
            let source = YUVBuffer::from_rgb_source(RgbSliceU8::new(&grey, (160, 320)));
            if second == 3 {
                encoder.force_intra_frame();
            }
            let bytes = encoder.encode(&source).unwrap().to_vec();
            let (at, key) = (Duration::from_secs(second), second % 3 == 0);
            let frame = Frame { at, packing: Packing::H264, key, width: 160, height: 320, bytes: &bytes };
            writer.frame(&frame).unwrap();
        }
        writer.finish(Duration::from_secs(6)).unwrap();
        let mut projector = Projector::open(&path).unwrap();
        for frame in [4, 5, 1, 2, 0] {
            let picture = projector.show(frame).unwrap();
            let Content::Pixels(pixels) = picture.content else { panic!("pixels") };
            let wanted = i32::try_from(40 * frame + 20).unwrap();
            assert!((i32::from(pixels[0]) - wanted).abs() < 12, "frame {frame}: {} not {wanted}", pixels[0]);
        }
        std::fs::remove_file(path).unwrap();
    }
}
