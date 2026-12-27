//! What the instructions of a task ask for, as far as nobody may say afterwards that it is done when it is not.

use super::{phrases::VOCABULARY, plain::Plain};

/// What people say before they say what they want.
const POLITE: [&str; 7] =
    ["please ", "then ", "could you ", "can you ", "i want you to ", "i would like you to ", "bitte "];
/// Between two things that are to be done.
const AND: [&str; 11] =
    [" and ", " then ", " und ", " dann ", " et ", " puis ", " y ", " och ", " og ", " и ", " ve "];

/// The parts of the instructions, each of which may begin with something to do. What stands between quotation marks is to
/// be written, and not to be done.
fn orders(instructions: &str) -> Vec<Plain> {
    let mut quoted = false;
    let said = |letter: char| {
        match letter {
            '“' | '„' | '«' | '「' => quoted = true,
            '”' | '»' | '」' => quoted = false,
            '"' => quoted = !quoted,
            _ => return if quoted { ' ' } else { letter },
        }
        ' '
    };
    let text: String = instructions.chars().map(said).collect();
    let text = AND.iter().fold(text.to_lowercase(), |text, and| text.replace(and, ". "));
    let parts = text.split(['.', ',', ';', ':', '!', '?', '\n', '。', '，', '、']);
    let without_politeness = |part: &str| {
        let mut part = part.trim();
        while let Some(rest) = POLITE.iter().find_map(|polite| part.strip_prefix(polite)) {
            part = rest.trim_start();
        }
        Plain::of(part)
    };
    parts.map(without_politeness).collect()
}

/// The instructions of a task ask for something that has to be paid for: "Open Bazaar and buy the blue teapot". The task
/// can still be done as far as the till, but nobody may say afterwards that it is done.
pub fn asks_to_pay(instructions: &str) -> bool {
    orders(instructions)
        .iter()
        .any(|part| VOCABULARY.asks_to_pay.begins(part) && VOCABULARY.play_money.inside(part).is_none())
}

/// The instructions of a task ask for something to go out to other people: "Send Robin the message “See you”", "Call Mum".
/// If nothing has, nobody may say afterwards that it is done.
pub fn asks_to_send(instructions: &str) -> bool {
    orders(instructions).iter().any(|part| {
        let sends = VOCABULARY.asks_to_send.begins(part)
            || VOCABULARY.asks_to_send_anywhere.inside(part).is_some()
            || VOCABULARY.writes.begins(part) && VOCABULARY.message_field.inside(part).is_some();
        // "Tell me how full the battery is", "Send me a notice".
        sends && !VOCABULARY.stays_here.begins(part)
    })
}

/// What a task asks for may not have to be done today: "If it rains, send Robin a message".
pub fn only_perhaps(instructions: &str) -> bool {
    orders(instructions).iter().any(|part| VOCABULARY.only_if.inside(part).is_some())
}

/// Somebody says that something has gone out: "The message was sent to Robin". Not: "Nothing had to be sent".
pub fn claims_to_have_sent(say: &str) -> bool {
    let said = Plain::of(say);
    VOCABULARY.says_sent.inside(&said).is_some() && VOCABULARY.says_not.inside(&said).is_none()
}
