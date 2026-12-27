//! A wrong code is sent to a phone once, whatever happens.

use std::sync::Arc;
use std::time::Duration;

use tactotum_core::phone::PhoneId;
use tactotum_core::run::Outcome;
use tactotum_device::{Locked, Trouble};
use tactotum_protocol::{Failure, Reply, Request, Secret, UnlockCode};

use crate::desk::Caller;
use crate::pretend::Verdict;
use crate::tests::{House, done, lights};

fn phone() -> PhoneId {
    PhoneId("made-up".into())
}

/// A locked phone whose code is known, and what it says to it.
async fn house(verdict: Verdict) -> House {
    let house = House::new();
    house.phones.in_hand().needs_code();
    house.phones.in_hand().says_to_codes(verdict);
    set_code(&house).await;
    house
}

async fn set_code(house: &House) {
    let code = UnlockCode::Pin(Secret("1234".into()));
    house.ask(Request::SetCode { phone: phone(), code }).await;
}

async fn wake(house: &House) -> Result<Reply, Failure> {
    let answer = house.try_ask(Request::Wake { phone: phone() });
    tokio::time::timeout(Duration::from_mins(5), answer).await.expect("the phone does not answer")
}

/// Its owner unlocks it by hand, uses it, and locks it again.
async fn owner_unlocks(house: &House) {
    house.phones.in_hand().finger();
    assert!(wake(house).await.is_ok(), "it is open");
    house.ask(Request::Lock { phone: phone() }).await;
}

fn codes(house: &House) -> u32 {
    house.phones.in_hand().codes()
}

#[tokio::test(start_paused = true)]
async fn a_wrong_code_is_sent_once_whoever_asks_and_also_after_a_restart() {
    for locked in [Locked::WrongCode, Locked::Unclear, Locked::Trouble(Trouble::NotConnected)] {
        let mut house = house(Verdict::Locked(locked.clone())).await;
        house.save(lights("every 30 minutes")).await;
        let first = house.ended().await;
        assert!(matches!(first.outcome, Some(Outcome::NeedsYou(_))), "{first:?}");
        // Whatever comes now has no code to send. The runs wait for the owner.
        tokio::time::sleep(Duration::from_hours(12)).await;
        for _ in 0..5 {
            let refused = wake(&house).await.unwrap_err();
            assert!(refused.what.contains("not sent again"), "{refused}");
        }
        assert!(house.try_ask(Request::TryUnlock { phone: phone() }).await.is_err());
        house.restart();
        assert!(wake(&house).await.is_err());
        house.save(lights("every 30 minutes")).await;
        tokio::time::sleep(Duration::from_hours(12)).await;
        assert_eq!(codes(&house), 1, "after {locked:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_owner_is_told_where_they_look() {
    let house = house(Verdict::Locked(Locked::WrongCode)).await;
    let told = async |house: &House| {
        let Reply::Phones(cards) = house.ask(Request::Phones).await else { panic!("no phones") };
        let Reply::Findings(findings) = house.ask(Request::Examine).await else { panic!("no findings") };
        let on_card = cards[0].limits.iter().any(|limit| limit.contains("not sent again"));
        (on_card, findings.iter().any(|finding| finding.what.contains("not sent again")))
    };
    assert_eq!(told(&house).await, (false, false));
    assert!(wake(&house).await.is_err());
    assert_eq!(told(&house).await, (true, true));
    set_code(&house).await;
    assert_eq!(told(&house).await, (false, false));
}

#[tokio::test(start_paused = true)]
async fn a_new_code_is_tried_and_a_right_one_stays_in_use() {
    let mut house = house(Verdict::Locked(Locked::WrongCode)).await;
    assert!(wake(&house).await.is_err());
    house.phones.in_hand().says_to_codes(Verdict::Right);
    assert!(wake(&house).await.is_err(), "the old one is not sent, even if it were right now");
    set_code(&house).await;
    let id = house.save(lights("")).await;
    for _ in 0..3 {
        house.run_now(&id).await;
        let run = house.ended().await;
        assert!(done(&run), "{run:?}");
    }
    assert_eq!(codes(&house), 4);
}

/// Whoever unlocks with a finger does not make the phone forget how many wrong codes it has seen.
#[tokio::test(start_paused = true)]
async fn unlocking_by_hand_gives_a_code_one_more_try_and_no_more() {
    let house = house(Verdict::Locked(Locked::WrongCode)).await;
    assert!(wake(&house).await.is_err());
    for _ in 0..10 {
        owner_unlocks(&house).await;
        assert!(wake(&house).await.is_err());
    }
    assert_eq!(codes(&house), 2);
}

#[tokio::test(start_paused = true)]
async fn a_code_that_nobody_lives_to_hear_of_counts_as_refused() {
    let mut house = house(Verdict::Silence).await;
    let desk = Arc::clone(&house.desk);
    let waking =
        tokio::spawn(async move { desk.ask(Request::Wake { phone: phone() }, &Caller::default()).await });
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(codes(&house), 1);
    waking.abort();
    house.restart();
    assert!(wake(&house).await.unwrap_err().what.contains("not sent again"));
    assert_eq!(codes(&house), 1);
}

#[tokio::test(start_paused = true)]
async fn two_who_ask_at_once_send_a_wrong_code_once() {
    let house = house(Verdict::Locked(Locked::WrongCode)).await;
    let (one, other) = tokio::join!(wake(&house), wake(&house));
    assert!(one.is_err() && other.is_err());
    assert_eq!(codes(&house), 1);
}

#[tokio::test(start_paused = true)]
async fn a_code_that_was_not_tried_is_still_good() {
    for locked in [Locked::NotReached, Locked::WaitFirst, Locked::NotEncrypted] {
        let house = house(Verdict::Locked(locked)).await;
        assert!(wake(&house).await.is_err());
        house.phones.in_hand().says_to_codes(Verdict::Right);
        assert!(wake(&house).await.is_ok());
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_while_it_unlocks_does_not_make_a_good_code_a_bad_one() {
    let mut house = house(Verdict::Right).await;
    let id = house.save(lights("")).await;
    let run = house.run_now(&id).await;
    house.busy_with("Unlocking").await;
    house.ask(Request::Stop { run }).await;
    assert!(matches!(house.ended().await.outcome, Some(Outcome::Stopped(_))));
    house.run_now(&id).await;
    let run = house.ended().await;
    assert!(done(&run), "{run:?}");
}
