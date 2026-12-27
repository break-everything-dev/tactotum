//! Pictures from the made-up phone.

use std::sync::OnceLock;
use std::time::Duration;

use tactotum_core::gesture::{Gesture, Target};
use tactotum_core::guard::Guard;
use tactotum_core::ports::{Phone as _, PhoneError};
use tactotum_core::screen::{NodeId, Picture};
use tactotum_core::settings::Settings;
use tactotum_core::task::Allowed;
use tactotum_testkit::{FakePhone, Pace};

const LUMEN: &str = "com.example.lumen";
/// The longer side of the pictures.
const LONGEST: u32 = 960;

/// What one sees while the lights are switched on: the home screen, the app, a room, and the lamp that is lit.
/// Empty if the phone does not play along; a test will say so.
pub fn pictures() -> &'static [Picture] {
    static PICTURES: OnceLock<Vec<Picture>> = OnceLock::new();
    PICTURES.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build();
        runtime.map_or_else(|_| Vec::new(), |runtime| runtime.block_on(film()).unwrap_or_default())
    })
}

async fn film() -> Result<Vec<Picture>, PhoneError> {
    let phone = FakePhone::default();
    let none = Duration::ZERO;
    phone.pace(Pace { look: none, picture: none, act: none, lag: none, animation: none });
    let guard = Guard::new(&phone.apps().await?, &Settings::default());
    let mut pictures = vec![phone.picture(LONGEST).await?];
    let mut next = Gesture::Open { package: LUMEN.into() };
    for name in ["Rooms", "Kitchen", ""] {
        let screen = phone.look().await?;
        let cleared = guard
            .clear(&screen, next, &Allowed::default())
            .map_err(|_| PhoneError::Other("the guard does not like it".into()))?;
        phone.act(&cleared).await?;
        phone.settle(Duration::from_millis(5), Duration::from_millis(200)).await?;
        pictures.push(phone.picture(LONGEST).await?);
        let screen = phone.look().await?;
        let Some(place) = screen.nodes.iter().position(|node| node.text == name) else { break };
        next = Gesture::Tap(Target::Node(NodeId(place as u32)));
    }
    Ok(pictures)
}
