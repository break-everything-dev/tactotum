//! What is known about models from their names. A service that says it itself is believed instead.

use tactotum_core::ports::{Abilities, Places};

/// Parts of the names of models that understand pictures.
const SEEING: [&str; 38] = [
    "vl",
    "vision",
    "llava",
    "bakllava",
    "moondream",
    "minicpm-v",
    "minicpm-o",
    "internvl",
    "pixtral",
    "gemma3",
    "gemma-3",
    "gemma4",
    "gemma-4",
    "gemini",
    "claude",
    "gpt-4o",
    "gpt-4.1",
    "gpt-5",
    "gpt-6",
    "o3",
    "o4",
    "llama4",
    "llama-4",
    "llama3.2-vision",
    "mistral-small",
    "ministral-3",
    "mistral-medium",
    "magistral-small",
    "qwen3.5",
    "qwen3.6",
    "qwen3.7",
    "qwen4",
    "qvq",
    "glm-4.5v",
    "glm-4.6v",
    "kimi-k2.5",
    "omni",
    "ui-tars",
];

/// What a model of this name can probably do.
pub fn guess(model: &str) -> Abilities {
    // What comes before the last slash is the shop: `openai/gpt-5.2`.
    let whole = model.to_lowercase();
    let name = whole.rsplit('/').next().unwrap_or_default();
    let has = |part: &str| name.contains(part);
    // Gemma 3 is blind in its smallest sizes.
    let blind = has("270m") || has("gemma3:1b") || has("gemma-3-1b") || has("embed");
    let sees = !blind && SEEING.iter().any(|part| has(part));
    let (places, longest, pixels) = if has("claude") {
        // Larger pictures are shrunk before the model sees them. This much is left alone by all of them.
        (Places::Pixels, 1568, 1_190_000)
    } else if has("gpt") || name.starts_with("o3") || name.starts_with("o4") {
        (Places::Pixels, 1536, 1_500_000)
    } else if has("qwen2.5vl") || has("qwen2.5-vl") || has("ui-tars") {
        (Places::Pixels, 1092, 0)
    } else if has("gemini") {
        (Places::Thousandths, 1280, 0)
    } else {
        // Qwen from 3 on, Gemma, GLM, InternVL. Small enough for a computer at home.
        (Places::Thousandths, 1120, 0)
    };
    Abilities { sees, places, longest, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_are_recognised_whoever_offers_them() {
        for model in [
            "qwen3-vl:8b",
            "qwen3.5:4b",
            "gemma3:4b",
            "openai/gpt-5.2",
            "claude-haiku-5-5",
            "gemini-3.5-flash",
        ] {
            assert!(guess(model).sees, "{model}");
        }
        for model in
            ["qwen3:4b", "llama3.2:3b", "gemma3:1b", "gpt-oss:20b", "nomic-embed-text", "deepseek-v3"]
        {
            assert!(!guess(model).sees, "{model}");
        }
        assert_eq!(guess("qwen2.5vl:7b").places, Places::Pixels);
        assert_eq!(guess("qwen3-vl:4b").places, Places::Thousandths);
        assert_eq!(guess("anthropic/claude-sonnet-5.5").places, Places::Pixels);
    }
}
