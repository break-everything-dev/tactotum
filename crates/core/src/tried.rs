//! What we know about models because we have let them do small tasks. `docs/pilot.md` says how, and what that is worth.

/// A model that has done the small tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tried {
    /// What Ollama calls it.
    pub model: &'static str,
    /// How large it is, in tenths of a gigabyte.
    pub size: u32,
    /// How often the phone was as it should be, and the report true.
    pub right: u32,
    /// Of so many times.
    pub of: u32,
}

const fn tried(model: &'static str, size: u32, right: u32, of: u32) -> Tried {
    Tried { model, size, right, of }
}

/// All that were tried, the best first. The same figures as in `docs/pilot.md`.
pub const TRIED: [Tried; 8] = [
    tried("gemma4:e4b", 66, 57, 57),
    tried("qwen3-vl:8b-instruct", 62, 53, 57),
    tried("qwen3-vl:4b-instruct", 33, 50, 57),
    tried("qwen3.5:4b", 33, 45, 57),
    tried("qwen3:4b", 25, 43, 57),
    tried("qwen3.5:9b", 66, 28, 33),
    tried("qwen3.5:0.8b", 14, 4, 33),
    tried("qwen3:1.7b", 14, 3, 33),
];

/// The one to take where there is room for it.
pub const BEST: Tried = TRIED[0];
/// The smallest that is of use.
pub const SMALL: Tried = TRIED[2];

/// What came of trying this model, for its owner. `None` if nobody has.
pub fn note(model: &str) -> Option<String> {
    let tried = TRIED.iter().find(|tried| tried.model == model)?;
    let Tried { right, of, .. } = tried;
    let well = if right * 2 < *of { " It is too small for this." } else { "" };
    Some(format!("When we tried it, it did {right} of {of} small tasks right.{well}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_model_that_was_tried_has_a_note() {
        assert_eq!(note("gemma4:e4b").unwrap(), "When we tried it, it did 57 of 57 small tasks right.");
        assert!(note("qwen3:1.7b").unwrap().ends_with("It is too small for this."));
        assert_eq!(note("example:4b"), None);
        assert_eq!(note("gemma4:e4b-other"), None, "another one with nearly the same name is another one");
    }

    #[test]
    fn the_page_about_the_pilot_says_the_same() {
        let page = include_str!("../../../docs/pilot.md");
        for Tried { model, .. } in TRIED {
            assert!(page.contains(&format!("`{model}`")), "{model}");
        }
    }
}
