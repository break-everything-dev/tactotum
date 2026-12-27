//! Pictures from the made-up phone.

use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use tactotum_core::gesture::{Gesture, Target};
use tactotum_core::guard::Guard;
use tactotum_core::ports::{Phone as _, PhoneError};
use tactotum_core::screen::{NodeId, Picture, Rect};
use tactotum_core::settings::Settings;
use tactotum_core::task::Allowed;
use tactotum_film::{Frame, Packing, Writer};
use tactotum_testkit::{FakePhone, Pace};

const LUMEN: &str = "com.example.lumen";
/// The longer side of the pictures.
const LONGEST: u32 = 960;

/// The screen from just before something was done, and what was touched then.
pub struct Moment {
    pub picture: Picture,
    pub touched: Option<Rect>,
}

/// What one sees while the lights are switched on: the home screen, the app, a room, and the lamp that is lit.
/// Empty if the phone does not play along; a test will say so.
pub fn moments() -> &'static [Moment] {
    static MOMENTS: OnceLock<Vec<Moment>> = OnceLock::new();
    MOMENTS.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build();
        runtime.map_or_else(|_| Vec::new(), |runtime| runtime.block_on(film()).unwrap_or_default())
    })
}

/// What belongs to a step with this number. Those that are too many see the end.
pub fn moment(step: u32) -> Option<&'static Moment> {
    let moments = moments();
    moments.get((step as usize).saturating_sub(1)).or_else(|| moments.last())
}

async fn film() -> Result<Vec<Moment>, PhoneError> {
    let phone = FakePhone::default();
    let none = Duration::ZERO;
    phone.pace(Pace { look: none, picture: none, act: none, lag: none, animation: none });
    let guard = Guard::new(&phone.apps().await?, &Settings::default());
    let mut moments = Vec::new();
    for name in ["Lumen", "Kitchen", "Ceiling lamp", ""] {
        let screen = phone.look().await?;
        let picture = phone.picture(LONGEST).await?;
        let place = screen.nodes.iter().position(|node| !name.is_empty() && node.text == name);
        moments.push(Moment { picture, touched: place.map(|place| screen.nodes[place].bounds) });
        let next = match (name, place) {
            ("Lumen", _) => Gesture::Open { package: LUMEN.into() },
            (_, Some(place)) => Gesture::Tap(Target::Node(NodeId(place as u32))),
            (_, None) => break,
        };
        let cleared = guard
            .clear(&screen, next, &Allowed::default())
            .map_err(|_| PhoneError::Other("the guard does not like it".into()))?;
        phone.act(&cleared).await?;
        phone.settle(Duration::from_millis(5), Duration::from_millis(200)).await?;
    }
    Ok(moments)
}

/// Writes these moments down as a film of seven seconds. The bytes of the pictures are PNG, which whoever shows them
/// finds out by looking.
pub fn write_film(path: &Path) -> Option<()> {
    let mut writer = Writer::new(path);
    for (moment, step) in moments().iter().zip(super::steps::lights()) {
        let frame = Frame {
            at: if step.number == 1 { Duration::ZERO } else { Duration::from_millis(step.at_millis - 300) },
            packing: Packing::Jpeg,
            key: true,
            width: moment.picture.size.width.try_into().ok()?,
            height: moment.picture.size.height.try_into().ok()?,
            bytes: &moment.picture.bytes,
        };
        writer.frame(&frame).ok()?;
    }
    writer.finish(Duration::from_secs(7)).ok().map(drop)
}
