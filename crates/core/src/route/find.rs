//! Finding a thing again on another screen, after an update, in another language, in another order.
//!
//! What a thing says and what its makers call it are strong signs; what lies around it and where it is only help to
//! choose between things that are alike. If two things fit equally well, none is found: it is better to ask.

use super::{Looks, Place};
use crate::{
    screen::{Node, NodeId, tree::Tree},
    words::{comparable, timeless},
};

/// A thing has to be at least this sure to be the one.
const SURE: f32 = 0.62;
/// And by so much more than the next best.
const MARGIN: f32 = 0.06;

/// A thing that was looked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// Where it is now.
    pub node: NodeId,
    /// How sure this is, from 0 to 1.
    pub score: f32,
}

/// How two texts compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Likeness {
    /// They say the same.
    Same,
    /// They only differ in numbers and dates.
    SameButForNumbers,
    /// One says a little more than the other: `Play` and `Play now`.
    Close,
    /// Neither says anything.
    BothSilent,
    /// One of them says nothing.
    OneSilent,
    /// They say something else.
    Different,
    /// They say the opposite: `Turn on` and `Turn off`.
    Opposite,
}

/// Words that mean the opposite of each other. A button that has changed from one to the other has been pressed
/// already.
#[rustfmt::skip]
const OPPOSITES: &[(&str, &str)] = &[
    ("on", "off"),
    ("start", "stop"),
    ("play", "pause"),
    ("play", "stop"),
    ("resume", "pause"),
    ("enable", "disable"),
    ("open", "close"),
    ("follow", "unfollow"),
    ("follow", "following"),
    ("like", "unlike"),
    ("subscribe", "unsubscribe"),
    ("subscribe", "subscribed"),
    ("connect", "disconnect"),
    ("lock", "unlock"),
    ("mute", "unmute"),
    ("show", "hide"),
    ("arm", "disarm"),
    ("expand", "collapse"),
    ("add", "remove"),
    ("join", "leave"),
    ("activate", "deactivate"),
    ("check", "uncheck"),
    ("select", "deselect"),
    ("accept", "decline"),
    ("yes", "no"),
    ("in", "out"),
    ("up", "down"),
    ("next", "previous"),
    ("left", "right"),
    ("ein", "aus"),
    ("an", "aus"),
    ("einschalten", "ausschalten"),
    ("starten", "stoppen"),
    ("starten", "beenden"),
    ("öffnen", "schließen"),
    ("aktivieren", "deaktivieren"),
    ("anzeigen", "ausblenden"),
    ("weiter", "zurück"),
    ("activer", "désactiver"),
    ("allumer", "éteindre"),
    ("ouvrir", "fermer"),
    ("lancer", "arrêter"),
    ("encender", "apagar"),
    ("activar", "desactivar"),
    ("abrir", "cerrar"),
    ("iniciar", "detener"),
    ("ligar", "desligar"),
    ("ativar", "desativar"),
    ("abrir", "fechar"),
    ("accendi", "spegni"),
    ("attiva", "disattiva"),
    ("apri", "chiudi"),
    ("avvia", "ferma"),
    ("aan", "uit"),
    ("inschakelen", "uitschakelen"),
];

/// Words that make something much larger than it was.
#[rustfmt::skip]
const GREEDY: &[&str] = &[
    "all",
    "everything",
    "everyone",
    "alle",
    "alles",
    "tout",
    "tous",
    "todo",
    "todos",
    "tudo",
    "tutti",
    "tutto",
];

fn compare(before: &str, now: &str) -> Likeness {
    match (before.trim().is_empty(), now.trim().is_empty()) {
        (true, true) => return Likeness::BothSilent,
        (true, false) | (false, true) => return Likeness::OneSilent,
        (false, false) => {}
    }
    let (before, now) = (comparable(before), comparable(now));
    if before == now {
        return Likeness::Same;
    }
    if timeless(&before) == timeless(&now) {
        return Likeness::SameButForNumbers;
    }
    let (one, other): (Vec<&str>, Vec<&str>) = (before.split(' ').collect(), now.split(' ').collect());
    let gone: Vec<&str> = one.iter().filter(|word| !other.contains(word)).copied().collect();
    let new: Vec<&str> = other.iter().filter(|word| !one.contains(word)).copied().collect();
    let opposite = |(this, that): &(&str, &str)| {
        gone.contains(this) && new.contains(that) || gone.contains(that) && new.contains(this)
    };
    if OPPOSITES.iter().any(opposite) {
        return Likeness::Opposite;
    }
    if gone.iter().chain(&new).any(|word| GREEDY.contains(word)) {
        return Likeness::Different;
    }
    // "Daily reward" and "Daily rewards"
    let alike = |one: &str, other: &str| {
        one.chars().count() >= 4
            && (one.starts_with(other) || other.starts_with(one))
            && one.len().abs_diff(other.len()) <= 2
    };
    let gone = gone.iter().filter(|word| !new.iter().any(|other| alike(word, other))).count();
    let new = new.iter().filter(|word| !one.iter().any(|other| alike(word, other))).count();
    let common = one.len() - gone;
    if common >= 1 && gone + new <= 1 { Likeness::Close } else { Likeness::Different }
}

/// Finds the thing that looks like this. `None` if there is none, or if several fit equally well.
pub fn find(tree: &Tree<'_>, looks: &Looks) -> Option<Found> {
    let field = is_field(&looks.class);
    let mut scored: Vec<Found> = Vec::new();
    let candidates = tree.screen().iter().filter(|(_, node)| node.touchable() && !node.bounds.is_empty());
    let namesakes =
        tree.screen().nodes.iter().filter(|node| !node.name.is_empty() && node.name == looks.name);
    let alone = looks.alone && namesakes.count() == 1;
    for (node, thing) in candidates {
        if thing.editable == field || !field {
            let score = judge(tree, looks, node, thing, alone);
            if score > 0.0 {
                scored.push(Found { node, score });
            }
        }
    }
    scored.sort_by(|one, other| other.score.total_cmp(&one.score));
    let best = *scored.first()?;
    let next = scored.iter().skip(1).find(|next| !same_place(tree, best.node, next.node));
    let clear = next.is_none_or(|next| best.score - next.score >= MARGIN);
    (best.score >= SURE && clear).then_some(best)
}

fn is_field(class: &str) -> bool {
    class.contains("EditText") || class.contains("TextField") || class.contains("AutoComplete")
}

/// A box around a button that does the same is not a rival.
fn same_place(tree: &Tree<'_>, one: NodeId, other: NodeId) -> bool {
    let bounds = |id| tree.node(id).map(|node| node.bounds);
    bounds(one) == bounds(other)
}

/// How sure it is that this is the thing.
fn judge(tree: &Tree<'_>, looks: &Looks, id: NodeId, node: &Node, alone: bool) -> f32 {
    let Some(now) = Looks::of(tree, id) else { return 0.0 };
    let same_name = !looks.name.is_empty() && looks.name == node.name;
    let context = context(looks, &now);
    // The text of a thing may have moved into its description, and the other way round.
    let says = |looks: &Looks| {
        [&looks.text, &looks.description, &looks.hint]
            .into_iter()
            .find(|text| !text.is_empty())
            .cloned()
            .unwrap_or_default()
    };
    let label = compare(&says(looks), &says(&now));
    let named = match (same_name, alone) {
        (true, true) => 1.0,
        (true, false) => 0.5,
        (false, _) => 0.0,
    };
    match label {
        Likeness::Same => 0.75 + 0.1 * named + 0.15 * context,
        Likeness::SameButForNumbers => 0.6 + 0.2 * named + 0.15 * context,
        Likeness::Close => 0.55 + 0.2 * named + 0.2 * context,
        Likeness::BothSilent if same_name => 0.45 + 0.3 * named + 0.25 * context,
        Likeness::BothSilent if looks.name.is_empty() && node.name.is_empty() => 0.75 * context,
        Likeness::OneSilent if same_name && alone => 0.5 + 0.25 * context,
        // In another language nothing around it says what it said before either.
        Likeness::Different if same_name && alone && nothing_familiar(tree, looks) => 0.55 + 0.25 * context,
        Likeness::Different if same_name && alone => 0.35 + 0.25 * context,
        Likeness::BothSilent | Likeness::OneSilent | Likeness::Different | Likeness::Opposite => 0.0,
    }
}

/// None of what was beside it can be read any more.
fn nothing_familiar(tree: &Tree<'_>, looks: &Looks) -> bool {
    let known: Vec<String> =
        looks.near.iter().map(|text| timeless(text)).filter(|text| text.len() > 1).collect();
    !known.is_empty() && !tree.screen().nodes.iter().any(|node| known.contains(&timeless(node.says())))
}

/// How much of the surroundings is the same, from 0 to 1.
fn context(before: &Looks, now: &Looks) -> f32 {
    let mut got = 0.0;
    let mut possible = 0.0;
    let mut count = |weight: f32, part: f32| {
        possible += weight;
        got += weight * part;
    };
    count(1.0, if before.class == now.class { 1.0 } else { 0.0 });
    let share = |before: &[String], now: &[String], same: fn(&str) -> String| {
        let now: Vec<String> = now.iter().map(|text| same(text)).collect();
        before.iter().filter(|text| now.contains(&same(text))).count() as f32 / before.len() as f32
    };
    if !before.near.is_empty() {
        count(3.0, share(&before.near, &now.near, timeless));
    }
    if !before.within.is_empty() {
        count(1.5, share(&before.within, &now.within, ToOwned::to_owned));
    }
    count(2.0, 1.0 - (Place::distance(before.place, now.place) / 400.0).min(1.0));
    got / possible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_compared_as_people_would() {
        for (before, now, likeness) in [
            ("Play", "PLAY", Likeness::Same),
            ("Level 12", "Level 13", Likeness::SameButForNumbers),
            ("Play", "Play now", Likeness::Close),
            ("Daily reward", "Daily rewards", Likeness::Close),
            ("Turn on", "Turn off", Likeness::Opposite),
            ("Play", "Pause", Likeness::Opposite),
            ("Follow", "Following", Likeness::Opposite),
            ("Delete", "Delete all", Likeness::Different),
            ("Living room", "Bedroom", Likeness::Different),
            ("Living room", "Dining room", Likeness::Different),
            ("", "", Likeness::BothSilent),
            ("Send", "", Likeness::OneSilent),
        ] {
            assert_eq!(compare(before, now), likeness, "{before} and {now}");
        }
    }
}
