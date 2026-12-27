//! A window and a service of different ages have to understand each other as long as [`VERSION`] is the same.
//!
//! `version_1/` holds what programs of version 1 have really written, one example of every kind. Once 1 is released,
//! these files are only added to. If a change breaks this test, either give the new field a default or raise
//! [`VERSION`] and begin a new folder.

#![expect(clippy::unwrap_used, reason = "in a test, that is how to say that something has to be there")]

use std::collections::BTreeSet;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use tactotum_protocol::{Call, Line, News, Reply, Request, VERSION};

const REQUESTS: &str = include_str!("version_1/requests.jsonl");
const LINES: &str = include_str!("version_1/lines.jsonl");

/// Everything that stood in the old line has to stand in the new one, with the same value. New fields may be there.
#[track_caller]
fn still_says(new: &Value, old: &Value, whole: &str) {
    match (new, old) {
        (Value::Object(new), Value::Object(old)) => {
            for (name, old) in old {
                let new = new.get(name).unwrap_or_else(|| panic!("“{name}” is gone from {whole}"));
                still_says(new, old, whole);
            }
        }
        (Value::Array(new), Value::Array(old)) => {
            assert_eq!(new.len(), old.len(), "in {whole}");
            for (new, old) in new.iter().zip(old) {
                still_says(new, old, whole);
            }
        }
        _ => assert_eq!(new, old, "in {whole}"),
    }
}

#[track_caller]
fn read_all<T: DeserializeOwned + Serialize>(lines: &str) -> Vec<T> {
    let read = |line: &str| {
        let read: T = serde_json::from_str(line).unwrap_or_else(|error| panic!("{error} in {line}"));
        still_says(&serde_json::to_value(&read).unwrap(), &serde_json::from_str(line).unwrap(), line);
        read
    };
    lines.lines().map(read).collect()
}

/// All kinds that there are. Whoever asks for one that there is not is told their names.
fn kinds<T: DeserializeOwned>() -> BTreeSet<String> {
    let Err(error) = serde_json::from_str::<T>("\"no such kind\"") else { panic!("there is such a kind") };
    error.to_string().split('`').skip(3).step_by(2).map(str::to_owned).collect()
}

fn kind<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value).unwrap() {
        Value::String(name) => name,
        Value::Object(fields) => fields.into_iter().next().unwrap().0,
        other => panic!("{other} has no kind"),
    }
}

#[test]
fn what_was_written_by_version_1_is_still_understood() {
    assert_eq!(VERSION, 1, "begin a new folder of examples");
    let calls: Vec<Call> = read_all(REQUESTS);
    let asked: BTreeSet<String> = calls.iter().map(|call| kind(&call.request)).collect();
    assert_eq!(asked, kinds::<Request>(), "there is no example of some request");

    let lines: Vec<Line> = read_all(LINES);
    let (mut replies, mut news) = (BTreeSet::new(), BTreeSet::new());
    for line in &lines {
        match line {
            Line::Reply { result: Ok(reply), .. } => replies.insert(kind(reply)),
            Line::Reply { result: Err(_), .. } => continue,
            Line::News(told) => news.insert(kind(told)),
        };
    }
    assert_eq!(replies, kinds::<Reply>(), "there is no example of some reply");
    assert_eq!(news, kinds::<News>(), "there is no example of some news");
}

#[test]
fn what_an_older_client_does_not_say_has_a_meaning() {
    let old = r#"{"id":1,"request":{"touch":{"phone":"made-up","gesture":{"press":"back"},"seen":null}}}"#;
    let Request::Touch { look, allowed, .. } = serde_json::from_str::<Call>(old).unwrap().request else {
        panic!("it is something else now")
    };
    assert_eq!((look, allowed), (None, None));
}

#[test]
fn a_newer_client_may_say_more_than_we_know() {
    let new = r#"{"id":1,"request":{"presence":{"phone":"made-up","in_a_hurry":true}},"since":"yesterday"}"#;
    assert!(serde_json::from_str::<Call>(new).is_ok());
}
