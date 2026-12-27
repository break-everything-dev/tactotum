//! The real program from end to end: a service with a made-up phone, commands, and an assistant that uses it.
//!
//! `cargo test -p tactotum --features pretend`

#![expect(clippy::unwrap_used, reason = "in a test, that is how to say that something has to be there")]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const BINARY: &str = env!("CARGO_BIN_EXE_tactotum");

/// A home of its own with a service in it.
struct House {
    home: tempfile::TempDir,
    service: Child,
}

fn program(home: &Path) -> Command {
    let mut command = Command::new(BINARY);
    // Without a bus, the keyring and the desktop of whoever runs this test stay out of it.
    command
        .env("TACTOTUM_HOME", home)
        .env("XDG_RUNTIME_DIR", home)
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent");
    command.env("TZ", "Europe/Paris").stdin(Stdio::null());
    command
}

impl House {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let service = program(home.path()).args(["service", "--pretend"]).spawn().unwrap();
        let house = Self { home, service };
        let begun = Instant::now();
        while house.try_run(&["service", "status"]).status.code() == Some(3) {
            assert!(begun.elapsed() < Duration::from_secs(20), "the service does not come");
            std::thread::sleep(Duration::from_millis(50));
        }
        house
    }

    fn try_run(&self, arguments: &[&str]) -> Output {
        program(self.home.path()).args(arguments).output().unwrap()
    }

    /// What a command prints. It has to succeed.
    fn run(&self, arguments: &[&str]) -> String {
        let output = self.try_run(arguments);
        assert!(output.status.success(), "{arguments:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }

    fn json(&self, arguments: &[&str]) -> Value {
        serde_json::from_str(&self.run(&[&["--json"], arguments].concat())).unwrap()
    }

    fn is_locked(&self) -> bool {
        // The command line has no word for it, so ask as the window does.
        let folder = std::fs::read_dir(self.home.path()).unwrap().flatten();
        let socket = folder
            .map(|file| file.path())
            .find(|path| path.extension().is_some_and(|ending| ending == "sock"));
        let mut line = BufReader::new(std::os::unix::net::UnixStream::connect(socket.unwrap()).unwrap());
        let mut ask = |id: u32, request: Value| -> Value {
            writeln!(line.get_mut(), "{}", json!({ "id": id, "request": request })).unwrap();
            let mut answer = String::new();
            line.read_line(&mut answer).unwrap();
            serde_json::from_str(&answer).unwrap()
        };
        ask(1, json!({ "hello": { "version": 1 } }));
        let answer = ask(2, json!({ "presence": { "phone": "made-up" } }));
        answer["reply"]["result"]["Ok"]["presence"]["locked"].as_bool().unwrap()
    }
}

impl Drop for House {
    fn drop(&mut self) {
        let _ = self.service.kill();
        let _ = self.service.wait();
    }
}

/// An assistant that uses the phone.
struct Assistant {
    server: Child,
    says: ChildStdin,
    hears: BufReader<ChildStdout>,
    asked: u32,
}

impl Assistant {
    fn new(house: &House, options: &[&str]) -> Self {
        let mut command = program(house.home.path());
        let command = command.arg("mcp").args(options).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut server = command.spawn().unwrap();
        let (says, hears) = (server.stdin.take().unwrap(), BufReader::new(server.stdout.take().unwrap()));
        Self { server, says, hears, asked: 0 }
    }

    /// Uses a tool. `Err` is what it says if it did not work.
    fn tool(&mut self, name: &str, arguments: &Value) -> Result<String, String> {
        self.asked += 1;
        let params = json!({ "name": name, "arguments": arguments });
        let call = json!({ "jsonrpc": "2.0", "id": self.asked, "method": "tools/call", "params": params });
        writeln!(self.says, "{call}").unwrap();
        let mut line = String::new();
        self.hears.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], self.asked);
        let text = answer["result"]["content"][0]["text"].as_str().unwrap().to_owned();
        if answer["result"]["isError"] == true { Err(text) } else { Ok(text) }
    }

    fn leave(mut self) {
        drop(self.says);
        assert!(self.server.wait().unwrap().success());
    }
}

/// The number of something in a list.
fn number(list: &str, words: &str) -> u32 {
    let line = list.lines().find(|line| line.starts_with('[') && line.contains(words));
    let line = line.unwrap_or_else(|| panic!("there is no “{words}” in:\n{list}"));
    line[1..line.find(']').unwrap()].parse().unwrap()
}

#[test]
fn a_task_can_be_added_run_and_looked_at() {
    let house = House::new();
    let added = house.run(&[
        "add",
        "Open Lumen and switch on the lamp",
        "--when",
        "weekdays at 7:30",
        "--title",
        "Lamp",
    ]);
    assert!(added.contains("Every weekday at 07:30."), "{added}");
    let ran = house.run(&["run", "lamp"]);
    assert!(ran.contains("Tapped “Ceiling lamp”") && ran.contains("Done."), "{ran}");
    let log = house.json(&["log", "last"]);
    assert_eq!((log["steps"].as_array().unwrap().len(), &log["run"]["outcome"]["kind"]), (3, &json!("done")));
    let file = std::fs::read_to_string(house.home.path().join("tasks/lamp.md")).unwrap();
    assert_eq!(file, "---\nwhen: weekdays at 7:30\n---\nOpen Lumen and switch on the lamp\n");
    assert!(house.is_locked());
}

#[test]
fn a_time_in_the_sentence_becomes_the_schedule_and_is_not_done_now() {
    let house = House::new();
    let sentence = "Open Lumen and turn off all lights every day at 23:00";
    let added = house.run(&["add", sentence]);
    assert!(added.contains("“Open Lumen and turn off all lights” is saved"), "{added}");
    assert!(added.contains("Every day at 23:00."), "{added}");
    let card = house.json(&["show", "open"]);
    assert_eq!(card["task"]["instructions"], "Open Lumen and turn off all lights");
    let said = house.json(&["add", sentence, "--when", "", "--title", "By hand"]);
    assert_eq!((&said["task"]["when"], &said["task"]["instructions"]), (&json!(""), &json!(sentence)));

    let refused = house.try_run(&["do", sentence]);
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(why.contains("I read a time in it: Every day at 23:00.") && why.contains("--now"), "{why}");
    assert_eq!(refused.status.code(), Some(1));
    let once = house.try_run(&["do", "Open Lumen and turn off all lights at 22:30"]);
    let why = String::from_utf8_lossy(&once.stderr).into_owned();
    assert!(why.starts_with("I read a time in it: On ") && why.contains("at 22:30."), "{why}");
    // The example of the help does what it says.
    assert!(house.run(&["do", "--now", sentence]).contains("All lights are off."));
    house.run(&["keep", "last"]);
}

#[test]
fn a_day_is_left_out_and_everything_pauses_until_a_day() {
    let house = House::new();
    house.run(&[
        "add",
        "Open Lumen and switch on the lamp",
        "--when",
        "every day at 12:00",
        "--title",
        "Lamp",
    ]);
    house.run(&["change", "lamp", "--title", "Noon light"]);
    let left_out = || {
        let next = house.run(&["next", "--days", "5"]);
        let row = next.lines().find(|line| line.starts_with("tomorrow") && line.contains("Noon")).unwrap();
        row.contains("left out")
    };
    let said = house.run(&["skip", "noon-light", "tomorrow"]);
    assert!(said.starts_with("“Noon light” is left out tomorrow at 12:00."), "{said}");
    assert!(left_out());
    let again = house.try_run(&["skip", "Noon light", "tomorrow", "at", "12:00"]);
    assert!(String::from_utf8_lossy(&again.stderr).contains("is left out already"), "{again:?}");
    let wrong = house.try_run(&["skip", "noon", "tomorrow", "at", "12:01"]);
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("is not due tomorrow at 12:01"), "{wrong:?}");
    house.run(&["unskip", "noon", "tomorrow"]);
    assert!(!left_out());

    let said = house.run(&["pause", "--until", "in", "2", "days"]);
    assert!(said.starts_with("Nothing starts by itself until ") && said.contains(" at 00:00."), "{said}");
    for command in [&["next"][..], &["list"], &["service", "status"]] {
        assert!(house.run(command).contains("Everything is paused until"), "{command:?}");
    }
    assert!(left_out(), "it is within the pause");
    assert_eq!(house.try_run(&["pause", "--until", "today"]).status.code(), Some(1));
    house.run(&["resume"]);
    assert!(!house.run(&["next"]).contains("paused"));
}

#[test]
fn what_went_wrong_is_said_first_until_it_was_seen() {
    let house = House::new();
    assert_eq!(house.try_run(&["do", "Open the bank"]).status.code(), Some(4));
    for command in [&["next"][..], &["list"]] {
        let said = house.run(command);
        assert!(said.starts_with("This went wrong, or needs you:"), "{said}");
        assert!(said.contains("Open the bank") && said.contains("tactotum seen"), "{said}");
    }
    assert!(house.json(&["next"]).is_array(), "programs find it in the status");
    assert_eq!(house.json(&["service", "status"])["attention"].as_array().unwrap().len(), 1);
    house.run(&["seen"]);
    assert!(!house.run(&["next"]).contains("went wrong"));
}

#[test]
fn a_file_that_somebody_writes_is_in_force_at_once() {
    let house = House::new();
    let file = house.home.path().join("tasks/by-hand.md");
    std::fs::write(&file, "---\nwhen: every day at noon\n---\nOpen Gems.\n").unwrap();
    let begun = Instant::now();
    let known =
        || house.json(&["list"]).as_array().unwrap().iter().any(|card| card["task"]["id"] == "by-hand");
    while !known() {
        assert!(begun.elapsed() < Duration::from_secs(5), "nobody has noticed");
    }
    std::fs::write(&file, "---\nminutes: many\n---\nOpen Gems.\n").unwrap();
    std::thread::sleep(Duration::from_millis(600));
    let refused = house.try_run(&["run", "by-hand"]);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("many"), "{refused:?}");
}

#[test]
fn commands_say_with_a_number_how_it_went() {
    let house = House::new();
    let code = |arguments: &[&str]| house.try_run(arguments).status.code().unwrap();
    assert_eq!(code(&["do", "Open the bank"]), 4, "money is refused");
    assert_eq!(code(&["show", "nothing"]), 1);
    assert_eq!(code(&["dance"]), 2);
    assert_eq!(code(&["service", "stop"]), 0);
    assert_eq!(code(&["service", "status"]), 3);
}

#[test]
fn stop_waits_until_the_phone_was_given_back() {
    let mut house = House::new();
    house.run(&["do", "--no-wait", "Open Lumen and switch on the ceiling lamp in the living room"]);
    let begun = Instant::now();
    while house.is_locked() {
        assert!(begun.elapsed() < Duration::from_secs(20), "the run does not begin");
        std::thread::sleep(Duration::from_millis(50));
    }
    house.run(&["service", "stop"]);
    // It has hung up because it is over, not because it was about to be. So the next one can begin at once.
    let lock = std::fs::File::open(house.home.path().join("state/lock")).unwrap();
    assert!(lock.try_lock().is_ok(), "it is still there");
    let begun = Instant::now();
    while house.service.try_wait().unwrap().is_none() {
        assert!(begun.elapsed() < Duration::from_millis(500), "it is still there");
        std::thread::sleep(Duration::from_millis(5));
    }
    let log = std::fs::read_to_string(house.home.path().join("state/tactotum.log")).unwrap_or_default();
    assert!(!log.contains("could not be"), "{log}");
}

#[test]
fn there_is_only_one_service() {
    let house = House::new();
    let second = house.try_run(&["service", "--pretend"]);
    assert_eq!(second.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&second.stderr).contains("running already"));
    house.run(&["list"]);
}

#[test]
fn an_assistant_does_not_touch_what_it_has_not_seen() {
    let house = House::new();
    let (mut one, mut other) = (Assistant::new(&house, &[]), Assistant::new(&house, &[]));
    assert!(
        one.tool("phone_tap", &json!({ "x": 500, "y": 500 })).unwrap_err().contains("phone_screen first")
    );
    one.tool("phone_wake", &json!({})).unwrap();
    let rooms = one.tool("phone_open", &json!({ "app": "Lumen" })).unwrap();
    // Meanwhile somebody else goes on to another page of the same app.
    other.tool("phone_screen", &json!({})).unwrap();
    other.tool("phone_tap", &json!({ "on": number(&rooms, "Living room") })).unwrap();
    for tap in [json!({ "x": 500, "y": 200 }), json!({ "on": number(&rooms, "Living room") })] {
        let refused = one.tool("phone_tap", &tap).unwrap_err();
        assert!(refused.contains("screen has changed") && refused.contains("Look again"), "{refused}");
    }
    one.tool("phone_screen", &json!({})).unwrap();
    assert!(one.tool("phone_tap", &json!({ "x": 500, "y": 200 })).is_ok(), "now it knows what is there");
}

/// Tries to send and to replace what stands in the field, and goes back to the list of chats.
fn not_from_the_one_before(assistant: &mut Assistant, chat: &str) -> String {
    let write = json!({ "on": number(chat, "] field"), "text": "Good evening!" });
    let send = json!({ "on": number(chat, "“Send”") });
    for (tool, arguments) in [("phone_tap", send), ("phone_write", write)] {
        let refused = assistant.tool(tool, &arguments).unwrap_err();
        assert!(refused.contains("a draft that is not yours"), "{refused}");
    }
    let mut chats = chat.to_owned();
    while chats.contains("] field") {
        chats = assistant.tool("phone_press", &json!({ "key": "back" })).unwrap();
    }
    chats
}

#[test]
fn an_assistant_can_use_the_phone_but_not_send_anything_unless_it_may() {
    let house = House::new();
    for (options, with, may) in [(&[][..], "Robin", false), (&["--may-send"][..], "Mum", true)] {
        let mut assistant = Assistant::new(&house, options);
        assistant.tool("phone_wake", &json!({})).unwrap();
        let chats = assistant.tool("phone_open", &json!({ "app": "Chatter" })).unwrap();
        // The one before has left its draft there.
        let chats = if may { not_from_the_one_before(&mut assistant, &chats) } else { chats };
        let chat = assistant.tool("phone_tap", &json!({ "on": number(&chats, with) })).unwrap();
        let write = json!({ "on": number(&chat, "] field"), "text": "Good morning!" });
        let written = assistant.tool("phone_write", &write).unwrap();
        let sent = assistant.tool("phone_tap", &json!({ "on": number(&written, "“Send”") }));
        assert_eq!(sent.is_ok(), may, "{sent:?}");
        assert!(assistant.tool("phone_open", &json!({ "app": "Example Bank" })).is_err(), "never");
        assert!(!house.is_locked());
        assistant.leave();
        assert!(house.is_locked(), "it was locked before the assistant came");
    }
}
