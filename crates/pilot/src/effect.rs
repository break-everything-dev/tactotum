//! What came of a step, in a few words for a model. Small ones do not see by themselves that they have got somewhere.

use tactotum_core::{
    route::{RouteDeed, find},
    screen::{Node, Screen, tree::Tree},
    words::{comparable, quoted},
};

use crate::{
    trace::Deed,
    view::{data, title},
    walk::target,
};

/// More would only be read half.
const MOST_NEWS: usize = 3;
/// What is on a button, or the beginning of a text.
const LONGEST: usize = 40;

/// What the last of these steps has changed.
pub fn effect(trace: &[Deed]) -> Option<String> {
    let (deed, earlier) = trace.split_last()?;
    let after = deed.after.as_ref()?;
    if let Some(on) = deed.new_state() {
        return Some(format!("it is {} now", if on { "ON" } else { "OFF" }));
    }
    if deed.was_in_vain() {
        return Some("nothing changed".into());
    }
    if let RouteDeed::Write { text, .. } = &deed.what
        && after.nodes.iter().any(|node| node.editable && node.text.trim() == text.trim())
    {
        return Some("it is in the field now".into());
    }
    if let Some((was, is)) = became(deed) {
        return Some(format!("it said {} and says {} now", said(was), said(is)));
    }
    let Some(page) = title(after).filter(|page| title(&deed.before) != Some(page)) else {
        let news = news(&deed.before, after);
        return (!news.is_empty()).then(|| format!("new on the screen: {}", news.join(", ")));
    };
    let is_same = |screen: &&Screen| screen.package == after.package && title(screen) == Some(page);
    let Some(last_time) = earlier.iter().rev().map(|deed| &deed.before).find(is_same) else {
        return Some(format!("now on the page {}", said(page)));
    };
    let news = news(last_time, after);
    let page = said(page);
    Some(if news.is_empty() {
        format!("back on the page {page}, and nothing is new there")
    } else {
        format!("back on the page {page}. New there: {}", news.join(", "))
    })
}

fn said(text: &str) -> String {
    quoted(&data(text, LONGEST))
}

/// The texts that were not there before.
fn news(before: &Screen, now: &Screen) -> Vec<String> {
    let texts = |screen: &'_ Screen| -> Vec<String> {
        let reads =
            |node: &&Node| !node.editable && !node.bounds.is_empty() && !node.says().trim().is_empty();
        screen.nodes.iter().filter(reads).map(|node| node.says().to_owned()).collect()
    };
    let known = texts(before);
    let new = texts(now).into_iter().filter(|text| !known.contains(text));
    new.take(MOST_NEWS).map(|text| said(&text)).collect()
}

/// What was on the thing that was touched, and what is in its place now, if the page is still the same: "Play" has
/// become "Pause".
pub fn became(deed: &Deed) -> Option<(&str, &str)> {
    let after = deed.after.as_ref()?;
    if !matches!(deed.what, RouteDeed::Tap(_)) || title(after) != title(&deed.before) {
        return None;
    }
    let (then, now) = (Tree::new(&deed.before), Tree::new(after));
    let touched = find(&then, target(&deed.what)?)?.node;
    let place = then.node(touched)?.bounds;
    let (there, _) = after.iter().find(|(_, node)| node.bounds == place && node.touchable())?;
    let (was, is) = (*then.texts(touched).first()?, *now.texts(there).first()?);
    // In a list or an assistant, something else altogether moves up to the same place.
    let same = after.nodes.iter().filter(|node| deed.before.nodes.contains(node)).count();
    (comparable(was) != comparable(is) && same * 2 >= after.nodes.len()).then_some((was, is))
}
