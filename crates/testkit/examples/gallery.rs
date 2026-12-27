//! Draws every made-up app into a folder: `cargo run -p tactotum-testkit --example gallery -- <folder>`.

use std::{error::Error, path::PathBuf, time::Duration};

use tactotum_core::{gesture::Gesture, guard::Guard, ports::Phone, settings::Settings, task::Allowed};
use tactotum_testkit::FakePhone;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("Name a folder.")?);
    std::fs::create_dir_all(&folder)?;
    let phone = FakePhone::default();
    // Nothing is touched here, only opened and looked at.
    let guard = Guard::new(&[], &Settings::default());
    std::fs::write(folder.join("home.png"), phone.picture(1200).await?.bytes)?;
    for app in phone.apps().await? {
        let screen = phone.look().await?;
        let open = Gesture::Open { package: app.package.clone() };
        phone.act(&guard.clear(&screen, open, &Allowed::default())?).await?;
        phone.settle(Duration::from_millis(100), Duration::from_secs(1)).await?;
        std::fs::write(folder.join(format!("{}.png", app.package)), phone.picture(1200).await?.bytes)?;
    }
    Ok(())
}
