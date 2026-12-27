//! Shows what we see of a phone, and how long it takes. Changes nothing on it.
//!
//! `cargo run -p tactotum-device --example look [serial]`
#![allow(clippy::print_stdout)]

use std::time::Instant;

use tactotum_core::{phone::PhoneId, ports::Phone as _, screen::Screen};
use tactotum_device::Phones;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let begun = Instant::now();
    let phones = Phones::open().await?;
    for phone in phones.list() {
        println!("{phone:?}");
    }
    let id =
        std::env::args().nth(1).map(PhoneId).or_else(|| phones.list().first().map(|phone| phone.id.clone()));
    let session = phones.session(&id.ok_or("no phone")?)?;
    println!("limits: {:?}", session.limits().await?);
    println!("connected after {:?}", begun.elapsed());
    let mut screen = Screen::default();
    for _ in 0..5 {
        let begun = Instant::now();
        screen = session.look().await?;
        println!(
            "look {} at {:?}: {} things in {:?}",
            screen.look,
            screen.generation,
            screen.nodes.len(),
            begun.elapsed()
        );
    }
    println!(
        "{} {} {:?} {:?} keyboard {}",
        screen.package, screen.activity, screen.windows, screen.size, screen.keyboard
    );
    for (id, node) in screen.iter() {
        let mut depth = 0;
        let mut parent = node.parent;
        while let Some(at) = parent {
            depth += 1;
            parent = screen.node(at).and_then(|node| node.parent);
        }
        let flags: String = [
            (node.clickable, 'c'),
            (node.long_clickable, 'l'),
            (node.scrollable, 's'),
            (node.editable, 'e'),
            (node.checkable, 'k'),
            (node.checked, 'K'),
            (node.focused, 'f'),
            (!node.enabled, 'x'),
            (node.password, 'p'),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, letter)| *letter)
        .collect();
        let text =
            [&node.text, &node.description, &node.hint].map(|text| text.escape_debug().to_string()).join("|");
        println!(
            "{:3} {}{} [{flags}] {text} {} {},{}-{},{}",
            id.0,
            "  ".repeat(depth),
            node.class,
            node.name,
            node.bounds.left,
            node.bounds.top,
            node.bounds.right,
            node.bounds.bottom
        );
    }
    let begun = Instant::now();
    let picture = session.picture(1024).await?;
    println!("{picture:?} in {:?}", begun.elapsed());
    std::fs::write(std::env::temp_dir().join("tactotum-look.jpg"), &picture.bytes)?;
    for _ in 0..2 {
        let begun = Instant::now();
        let apps = session.apps().await?;
        println!(
            "{} apps in {:?}, with signs of money: {:?}",
            apps.len(),
            begun.elapsed(),
            apps.iter()
                .filter(|app| app.money.pays_by_nfc || app.money.opens_payment_links)
                .map(|app| &app.label)
                .collect::<Vec<_>>()
        );
    }
    let begun = Instant::now();
    println!("{:?} in {:?}", session.presence().await?, begun.elapsed());
    Ok(())
}
