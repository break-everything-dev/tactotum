//! A program sends what it has written itself, and nothing else.

use tactotum_core::gesture::{Gesture, Key, Target};
use tactotum_core::phone::PhoneId;
use tactotum_core::screen::{Node, Screen};
use tactotum_core::task::Allowed;
use tactotum_protocol::{Failure, Reply, Request};

use crate::desk::Caller;
use crate::tests::House;

const DRAFT: &str = "I am still angry with you";

fn phone() -> PhoneId {
    PhoneId("made-up".into())
}

/// A phone on which somebody has opened the chat with Robin.
async fn chat() -> House {
    let house = House::new();
    house.ask(Request::Wake { phone: phone() }).await;
    by_hand(&house, Gesture::open("com.example.chatter")).await;
    by_hand(&house, tap(&house, |node| node.says() == "Robin").await).await;
    house
}

async fn screen(house: &House) -> Screen {
    let Reply::Seen { screen, .. } = house.ask(Request::Look { phone: phone(), picture: None }).await else {
        panic!("nothing seen")
    };
    *screen
}

async fn place(house: &House, wanted: impl Fn(&Node) -> bool) -> Target {
    let screen = screen(house).await;
    Target::Point(screen.nodes.iter().find(|node| wanted(node)).expect("it is not there").bounds.centre())
}

async fn tap(house: &House, wanted: impl Fn(&Node) -> bool) -> Gesture {
    Gesture::Tap(place(house, wanted).await)
}

async fn write(house: &House, text: &str, replace: bool) -> Gesture {
    let target = Some(place(house, |node| node.editable).await);
    Gesture::Write { target, text: text.into(), replace }
}

async fn send(house: &House) -> Gesture {
    tap(house, |node| node.says() == "Send").await
}

async fn by_hand(house: &House, gesture: Gesture) {
    house.ask(Request::Touch { phone: phone(), gesture, seen: None, look: None, allowed: None }).await;
}

/// A program that may do whatever a program can be allowed.
async fn by_program(house: &House, caller: &Caller, gesture: Gesture) -> Result<Reply, Failure> {
    let allowed = Some(Allowed { send: true, delete: true, apps: Vec::new() });
    let touch = Request::Touch { phone: phone(), gesture, seen: None, look: None, allowed };
    house.desk.ask(touch, caller).await
}

fn sent(house: &House) -> Vec<String> {
    let chats = house.phones.in_hand().fake().facts("com.example.chatter");
    serde_json::from_value(chats["Robin"].clone()).unwrap()
}

fn draft(house: &House) -> String {
    let chats = house.phones.in_hand().fake().facts("com.example.chatter");
    chats["drafts"]["Robin"].as_str().unwrap().to_owned()
}

#[tokio::test(start_paused = true)]
async fn a_program_neither_sends_nor_changes_what_somebody_else_has_begun_to_write() {
    let house = chat().await;
    by_hand(&house, write(&house, DRAFT, true).await).await;
    let program = Caller::default();
    for gesture in [
        send(&house).await,
        write(&house, "Hello", true).await,
        write(&house, " Not really.", false).await,
        write(&house, "", true).await,
        Gesture::Press(Key::Backspace),
    ] {
        let refused = by_program(&house, &program, gesture.clone()).await.expect_err("it was let through");
        assert_eq!(refused.what, "There is a draft that is not yours in this field.", "{gesture:?}");
    }
    assert_eq!((draft(&house).as_str(), sent(&house).len()), (DRAFT, 0));
    // Whoever has the phone in their hand decides for themselves.
    by_hand(&house, send(&house).await).await;
    assert_eq!(sent(&house), [DRAFT]);
}

#[tokio::test(start_paused = true)]
async fn a_program_sends_what_it_has_written_itself_and_only_that() {
    let house = chat().await;
    let (program, another) = (Caller::default(), Caller::default());
    by_program(&house, &program, write(&house, "See you", true).await).await.unwrap();
    by_program(&house, &program, write(&house, " at six", false).await).await.unwrap();
    assert!(by_program(&house, &another, send(&house).await).await.is_err(), "another one has written it");
    by_program(&house, &program, send(&house).await).await.unwrap();
    assert_eq!(sent(&house), ["See you at six"]);

    // Its owner adds something before it goes out.
    by_program(&house, &program, write(&house, "Bring the rope", true).await).await.unwrap();
    by_hand(&house, write(&house, ", or stay at home", false).await).await;
    assert!(by_program(&house, &program, send(&house).await).await.is_err());
    assert_eq!(sent(&house), ["See you at six"]);
}
