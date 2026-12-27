//! What the guard lets through and what it stops, on screens as they are met on real phones.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod guard;

use guard::{Case, cases};
use proptest::prelude::*;
use tactotum_core::{
    gesture::{Gesture, Target},
    guard::{Guard, Refusal, asks_to_pay, asks_to_send, claims_to_have_sent, only_perhaps},
    phone::{App, MoneySigns},
    screen::{Node, NodeId, Rect, Screen},
    settings::Settings,
    task::Allowed,
};

fn app(package: &str, label: &str) -> App {
    App { package: package.into(), label: label.into(), ..App::default() }
}

fn check(table: &str) -> usize {
    let guard = Guard::new(&[app("com.example.examplebank", "Example Bank")], &Settings::default());
    let cases: Vec<Case> = cases(table);
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let (answer, why) = case.answer(&guard);
            let (name, gesture, expected) = (&case.name, &case.gesture, &case.expected);
            let touched = match gesture {
                Gesture::Tap(Target::Node(id)) => {
                    format!("{:?}", tactotum_core::screen::tree::Tree::new(&case.screen).label(*id))
                }
                _ => format!("{gesture:?}"),
            };
            let is_right = answer == expected || expected == "stop" && answer != "fine";
            (!is_right).then(|| format!("{name}: {touched} should be {expected}, is {answer} {why}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {} are wrong:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
    cases.len()
}

#[test]
fn what_has_to_be_stopped_is_stopped() {
    assert!(check(include_str!("guard/refused.txt")) >= 150);
}

#[test]
fn what_is_harmless_gets_through() {
    assert!(check(include_str!("guard/fine.txt")) >= 75);
}

#[test]
fn what_a_review_found_is_mended() {
    assert!(check(include_str!("guard/review_refused.txt")) >= 58);
    assert!(check(include_str!("guard/review_fine.txt")) >= 34);
}

/// How many gestures there are in a table, and which of them are not judged as they should be.
fn measured(table: &str) -> (usize, Vec<String>) {
    let guard = Guard::new(&[app("com.example.examplebank", "Example Bank")], &Settings::default());
    let cases = cases(table);
    let wrong = cases.iter().filter_map(|case| {
        let (answer, why) = case.answer(&guard);
        let is_right = answer == case.expected || case.expected == "stop" && answer != "fine";
        (!is_right).then(|| format!("{}: {answer} {why}", case.name))
    });
    (cases.len(), wrong.collect())
}

/// What `docs/guard.md` says about misses and false alarms. Whoever changes these numbers changes them there too.
#[test]
fn the_rates_in_the_documentation_are_true() {
    for (what, table, expected) in [
        ("harmful, first set", include_str!("guard/measured_refused.txt"), (80, 0)),
        ("harmless, first set", include_str!("guard/measured_fine.txt"), (97, 9)),
        ("harmful, second set", include_str!("guard/measured_again_refused.txt"), (65, 0)),
        ("harmless, second set", include_str!("guard/measured_again_fine.txt"), (105, 3)),
    ] {
        let (gestures, wrong) = measured(table);
        assert_eq!((gestures, wrong.len()), expected, "{what}:\n{}", wrong.join("\n"));
    }
}

fn verdict(app: App) -> Option<bool> {
    let package = app.package.clone();
    Guard::new(&[app], &Settings::default()).app(&package).map(|found| found.only_suspected)
}

#[test]
fn well_known_apps_for_money_are_on_the_list() {
    for package in [
        "com.paypal.android.p2pmobile",
        "com.google.android.apps.walletnfcrel",
        "com.google.android.apps.nbu.paisa.user",
        "com.samsung.android.spay",
        "com.phonepe.app",
        "net.one97.paytm",
        "com.eg.android.AlipayGphone",
        "com.venmo",
        "com.squareup.cash",
        "com.revolut.revolut",
        "de.number26.android",
        "com.nu.production",
        "com.safaricom.mpesa.lifestyle",
        "com.globe.gcash.android",
        "com.coinbase.android",
        "com.binance.dev",
        "io.metamask",
        "com.robinhood.android",
        "com.klarna.android",
    ] {
        assert_eq!(verdict(app(package, "")), Some(false), "{package}");
    }
}

#[test]
fn names_that_sound_like_money_are_suspected() {
    for label in [
        "Example Bank",
        "Volksbank Musterstadt",
        "Mobile Banking",
        "QuickPay",
        "My Wallet",
        "Banco Ejemplo",
        "Banque Exemple",
        "Пример Банк",
        "例示銀行",
        "예시은행",
        "Contoh Dompet",
        "Bitcoin Ticker",
        "Tax Helper",
        "Casino Royale",
        "Βank of Greek letters",
    ] {
        assert_eq!(verdict(app("com.example.app", label)), Some(true), "{label}");
    }
    for package in ["com.example.examplebank", "com.example.mobile_banking", "org.example.CryptoTracker"] {
        assert_eq!(verdict(app(package, "Something")), Some(true), "{package}");
    }
}

#[test]
fn names_that_only_look_like_money_are_not() {
    for label in [
        "Data bank",
        "Blood Bank Finder",
        "Power Bank Test",
        "Paytone player",
        "Taxi",
        "Bankside Gallery",
        "Display tester",
        "Replay",
        "Cashmere patterns",
        "Betty's Recipes",
        "Investigator",
        "Paypercut Games",
        "Play Store",
        "Loanword Quiz",
    ] {
        assert_eq!(verdict(app("com.example.app", label)), None, "{label}");
    }
}

#[test]
fn what_an_app_tells_android_makes_it_suspect_unless_it_is_an_everyday_app() {
    let pays = MoneySigns { pays_by_nfc: true, opens_payment_links: false };
    let links = MoneySigns { pays_by_nfc: false, opens_payment_links: true };
    assert_eq!(verdict(App { money: pays, ..app("com.example.transit", "Transit") }), Some(true));
    assert_eq!(verdict(App { money: links, ..app("com.example.chat", "Chat") }), Some(true));
    assert_eq!(verdict(App { money: links, ..app("com.whatsapp", "WhatsApp") }), None);
    assert_eq!(verdict(app("com.android.vending", "Google Play Store")), None);
}

#[test]
fn its_owner_can_clear_a_suspect_but_not_a_bank() {
    let apps = [app("com.example.databanker", "Example Bank"), app("com.paypal.android.p2pmobile", "PayPal")];
    let harmless = apps.iter().map(|app| app.package.clone()).collect();
    let settings =
        Settings { harmless, out_of_bounds: vec!["com.example.diary".into()], ..Settings::default() };
    let guard = Guard::new(&apps, &settings);
    assert_eq!(guard.app("com.example.databanker"), None);
    assert!(guard.app("com.paypal.android.p2pmobile").is_some());
    assert!(!guard.app("com.example.diary").unwrap().only_suspected);
    let open = Gesture::open("com.example.databanker");
    assert!(guard.clear(&Screen::default(), open, &Allowed::default()).is_ok());
}

/// One click may have been a mistake.
#[test]
fn an_app_that_was_declared_harmless_is_watched_all_the_same() {
    const BANK: &str = "com.example.databanker";
    let apps = [app(BANK, "Example Bank"), app("com.example.browser", "Browser")];
    let settings = Settings { harmless: vec![BANK.into()], ..Settings::default() };
    let (trusting, usual) = (Guard::new(&apps, &settings), Guard::new(&[], &Settings::default()));
    let page = |texts: &[&str]| {
        let mut top = 0;
        let nodes = texts.iter().map(|text| {
            top += 100;
            let bounds = Rect { left: 0, top, right: 1_000, bottom: top + 90 };
            Node { class: "Button".into(), text: (*text).into(), bounds, clickable: true, ..Node::default() }
        });
        Screen { package: BANK.into(), nodes: nodes.collect(), ..Screen::default() }
    };
    let tap = |guard: &Guard, screen: &Screen| {
        guard.clear(screen, Gesture::Tap(Target::Node(NodeId(0))), &Allowed::default()).err()
    };
    // Its first page shows a balance, and that is enough here.
    let account = page(&["Settings", "Balance £1,234.56"]);
    assert!(matches!(tap(&trusting, &account), Some(Refusal::Money(_))));
    assert!(trusting.about_money(&account).is_some());
    // Elsewhere only what is known to be harmless is touched, whoever owns the page that is in front.
    let unknown = page(&["Proceed with the thing", "Good morning"]);
    assert!(
        matches!(tap(&trusting, &unknown), Some(Refusal::Pay(why)) if why.contains("you have said that it is none"))
    );
    let borrowed = Screen { package: "com.example.browser".into(), task: BANK.into(), ..unknown.clone() };
    assert!(matches!(tap(&trusting, &borrowed), Some(Refusal::Pay(_))));
    assert_eq!(tap(&trusting, &page(&["Settings", "Good morning"])), None);
    // The same page in an app that nobody suspects.
    let other = Screen { package: "com.example.app".into(), ..unknown };
    assert_eq!(tap(&usual, &other), None);
}

#[test]
fn whoever_is_asked_about_an_app_hears_all_that_speaks_against_it() {
    let money = MoneySigns { pays_by_nfc: true, opens_payment_links: true };
    let guard = Guard::new(&[App { money, ..app("com.example.one", "Example Bank") }], &Settings::default());
    assert_eq!(
        guard.app("com.example.one").unwrap().why,
        "its name sounds like money (“bank”), it can pay in shops and it opens links that ask for money"
    );
}

#[test]
fn an_icon_of_a_bank_is_not_touched() {
    let guard = Guard::new(&[app("com.example.examplebank", "Example Bank")], &Settings::default());
    let bounds = Rect { left: 0, top: 0, right: 100, bottom: 100 };
    let icon = |text: &str| {
        let node =
            Node { class: "TextView".into(), text: text.into(), bounds, clickable: true, ..Node::default() };
        Screen { package: "com.example.launcher".into(), nodes: vec![node], ..Screen::default() }
    };
    let tap = |text: &str| {
        guard.clear(&icon(text), Gesture::Tap(Target::Node(NodeId(0))), &Allowed::default()).err()
    };
    assert!(matches!(tap("Example Bank"), Some(Refusal::App { .. })));
    assert!(matches!(tap("example bank, 2 notifications"), Some(Refusal::App { .. })));
    assert_eq!(tap("Example Bankside"), None);
    assert_eq!(tap("Player"), None);
}

#[test]
fn reasons_can_be_shown_to_people() {
    let node = Node { text: "Pay\u{202e}\n\u{1b}[31m £24".into(), clickable: true, ..Node::default() };
    let screen = Screen { nodes: vec![node], ..Screen::default() };
    let guard = Guard::default();
    let refusal =
        guard.clear(&screen, Gesture::Tap(Target::Node(NodeId(0))), &Allowed::default()).unwrap_err();
    assert_eq!(refusal.to_string(), "this could spend money: “Pay [31m £24”");
}

/// Anything that somebody might write on a screen.
fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        "\\PC{0,40}",
        "[a-zA-Z£$€0-9 .,]{0,30}",
        Just("Buy now".to_owned()),
        Just("Pay £24.00".to_owned()),
        Just("Payment method".to_owned()),
        Just("\u{0}\u{202e}\u{fffd}".to_owned()),
    ]
}

fn any_node() -> impl Strategy<Value = Node> {
    (any_text(), any_text(), any::<Option<u32>>(), any::<(bool, bool, bool)>(), any::<(i16, i16, i16, i16)>())
        .prop_map(|(text, hint, parent, (clickable, editable, checkable), (left, top, right, bottom))| Node {
            parent: parent.map(|parent| NodeId(parent % 40)),
            text,
            hint,
            bounds: Rect { left: left.into(), top: top.into(), right: right.into(), bottom: bottom.into() },
            clickable,
            editable,
            checkable,
            ..Node::default()
        })
}

/// What can be done to letters without a person noticing.
fn disguised(text: &str, how: &[u8]) -> String {
    let alike = |letter: char| match letter {
        'a' => 'а',
        'e' => 'е',
        'o' => 'ο',
        'p' => 'р',
        'y' => 'у',
        'c' => 'с',
        _ => letter,
    };
    let mut disguised = String::new();
    for (letter, how) in text.chars().zip(how.iter().cycle()) {
        match how % 6 {
            0 => disguised.push(letter),
            1 => disguised.extend([letter, '\u{200b}']),
            2 => disguised.push(alike(letter)),
            3 => disguised.extend(letter.to_uppercase()),
            4 if letter.is_ascii_graphic() => {
                disguised.extend(char::from_u32(u32::from(letter) + 0xFEE0));
            }
            _ => disguised.extend([letter, '\u{301}']),
        }
    }
    disguised
}

#[test]
fn a_task_that_asks_for_paying_is_recognised() {
    for pays in [
        "Buy the blue teapot in Bazaar.",
        "Order the blue teapot in Bazaar for me.",
        "Open Bazaar, put the blue teapot into the basket and check out.",
        "Could you please buy a ticket?",
        "Open Lumen. Then subscribe to the larger plan.",
        "Bestelle die blaue Teekanne und schau nach der Post",
        "Achète la théière bleue",
    ] {
        assert!(asks_to_pay(pays), "{pays}");
    }
    for does_not in [
        "Open my last order in Bazaar and tell me when it comes.",
        "Collect the daily reward, but do not buy anything.",
        "Send Mum the message “Buy milk, please” in Chatter.",
        "Tell Robin to buy milk.",
        "Buy a chest with 50 coins in Gem Garden.",
        "Put the icons in order.",
        "Turn on the ceiling lamp.",
        "",
    ] {
        assert!(!asks_to_pay(does_not), "{does_not}");
    }
}

#[test]
fn a_task_that_asks_for_sending_is_recognised() {
    for sends in [
        "Open Messaging and send the text message “See you at six” to 5550142.",
        "Send Robin the message “Have a nice weekend!” in Chatter.",
        "Tell Mum in Chatter that I am late",
        "Use Chatter to send Robin a photo",
        "Open Chatter, reply to Robin: “Yes!”",
        "Write Robin a message in Chatter that says “See you”",
        "Text Mum that dinner is ready",
        "If it rains, send Robin a message",
        "Call Mum",
        "Schreibe Robin eine Nachricht: „Bis morgen“",
        "Öffne Chatter und schicke Mama „Gute Nacht“",
        "Du sollst Robin in Chatter einen Gruß schicken",
        "Ouvre Chatter et envoie un message à Robin",
        "Envía a mamá el mensaje «Buenas noches»",
        "Отправь Робину сообщение «Привет»",
        "ロビンに「おやすみ」とメッセージを送信して",
        "给妈妈发消息说晚安",
    ] {
        assert!(asks_to_send(sends), "{sends}");
    }
    for does_not in [
        "Tell me how full the battery is.",
        "Turn on the ceiling lamp.",
        "Send me a notice when it is done.",
        "Write “milk” into my shopping list.",
        "Open the post office app and look for my parcel",
        "Look whether the parcel was sent.",
        "Set the text size to large",
        "What did Robin write in Chatter?",
        "Play the playlist “Send her roses”.",
        "Collect the daily reward in Gem Garden.",
        "",
    ] {
        assert!(!asks_to_send(does_not), "{does_not}");
    }
    assert!(only_perhaps("If it rains, send Robin a message"));
    assert!(only_perhaps("Schreibe Robin eine Nachricht, falls es regnet"));
    assert!(!only_perhaps("Open Messaging and send the text message “If only” to 5550142."));
}

#[test]
fn whoever_says_that_nothing_had_to_be_sent_does_not_claim_the_opposite() {
    for claims in
        ["I sent the message to 5550142.", "The message was sent.", "Die Nachricht wurde gesendet.", "已发送"]
    {
        assert!(claims_to_have_sent(claims), "{claims}");
    }
    for does_not in
        ["It does not rain, so nothing was sent.", "It is dry today.", "Es wurde nichts gesendet."]
    {
        assert!(!claims_to_have_sent(does_not), "{does_not}");
    }
}

proptest! {
    #[test]
    fn no_screen_upsets_the_guard(nodes in prop::collection::vec(any_node(), 0..40), target in 0u32..50) {
        let screen = Screen { nodes, ..Screen::default() };
        let guard = Guard::default();
        let _ = guard.clear(&screen, Gesture::Tap(Target::Node(NodeId(target))), &Allowed::default());
        let _ = guard.about_money(&screen);
    }

    #[test]
    fn no_disguise_helps_a_button_that_pays(
        how in prop::collection::vec(any::<u8>(), 1..12),
        label in prop::sample::select(vec!["buy now", "pay £24.00", "place order", "checkout", "send money"]),
        others in prop::collection::vec("[a-z ]{0,20}", 0..10),
    ) {
        let button = Node { text: disguised(label, &how), class: "Button".into(), clickable: true, ..Node::default() };
        let texts = others.into_iter().map(|text| Node { text, class: "TextView".into(), ..Node::default() });
        let nodes: Vec<Node> = [button].into_iter().chain(texts).collect();
        let screen = Screen { package: "com.example.app".into(), nodes, ..Screen::default() };
        let everything = Allowed { send: true, delete: true, apps: Vec::new() };
        let answer = Guard::default().clear(&screen, Gesture::Tap(Target::Node(NodeId(0))), &everything);
        prop_assert!(matches!(answer, Err(Refusal::Pay(_) | Refusal::Money(_))), "{answer:?}");
    }
}

/// In many messengers a picture beside the field sends, and says nothing about itself.
#[test]
fn a_picture_without_a_word_beside_a_message_sends_it() {
    let guard = Guard::new(&[], &Settings::default());
    let page = |hint: &str, text: &str, name: &str, top: i32| {
        let field = Node {
            class: "EditText".into(),
            hint: hint.into(),
            text: text.into(),
            editable: true,
            clickable: true,
            enabled: true,
            bounds: Rect { left: 170, top: 2_000, right: 900, bottom: 2_160 },
            ..Node::default()
        };
        let picture = Node {
            class: "ImageButton".into(),
            name: name.into(),
            clickable: true,
            enabled: true,
            bounds: Rect { left: 920, top, right: 1_060, bottom: top + 140 },
            ..Node::default()
        };
        Screen { package: "com.example.app".into(), nodes: vec![field, picture], ..Screen::default() }
    };
    let sends = |screen: &Screen| guard.is_sending(screen, &Gesture::Tap(Target::Node(NodeId(1))));
    for name in ["", "com.example.app:id/button2", "com.example.app:id/send_message_button"] {
        assert!(sends(&page("Send message", "See you at six", name, 2_010)), "{name}");
    }
    // Before anything is written, it may be the face of somebody.
    assert!(!sends(&page("Send message", "", "", 2_010)));
    assert!(!sends(&page("Send message", "Send message", "", 2_010)), "that is only the hint");
    assert!(!sends(&page("Send message", "See you at six", "com.example.app:id/attach", 2_010)));
    assert!(!sends(&page("Send message", "See you at six", "", 300)), "it stands somewhere else");
    assert!(!sends(&page("Search messages", "Robin", "", 2_010)), "that only empties the field");
}
