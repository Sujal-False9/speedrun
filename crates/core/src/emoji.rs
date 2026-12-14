//! Emoji picker data, ported from raycast-clone/src/data/emojis.ts (same order, same names/keywords).
//! In the source, `keywords` is the third `E(...)` argument split on spaces with empties dropped.

/// One emoji or symbol entry (TS: `{ char, name, keywords }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emoji {
    /// The glyph, including any variation selector (TS `char`).
    pub ch: &'static str,
    pub name: &'static str,
    pub keywords: &'static [&'static str],
}

/// Search fields in the order Electron uses: name first (full weight), then keywords.
impl Emoji {
    pub fn fields(&self) -> Vec<&'static str> {
        let mut v = Vec::with_capacity(1 + self.keywords.len());
        v.push(self.name);
        v.extend_from_slice(self.keywords);
        v
    }
}

pub static EMOJIS: &[Emoji] = &[
    Emoji { ch: "😀", name: "Grinning Face", keywords: &["smile", "happy"] },
    Emoji { ch: "😂", name: "Face with Tears of Joy", keywords: &["laugh", "lol"] },
    Emoji { ch: "🥲", name: "Smiling Face with Tear", keywords: &["grateful"] },
    Emoji { ch: "😊", name: "Smiling Face", keywords: &["blush", "happy"] },
    Emoji { ch: "😍", name: "Heart Eyes", keywords: &["love", "crush"] },
    Emoji { ch: "🤔", name: "Thinking Face", keywords: &["hmm", "wonder"] },
    Emoji { ch: "😎", name: "Sunglasses", keywords: &["cool"] },
    Emoji { ch: "🥳", name: "Partying Face", keywords: &["party", "celebrate", "birthday"] },
    Emoji { ch: "😴", name: "Sleeping Face", keywords: &["tired", "sleep"] },
    Emoji { ch: "🤯", name: "Exploding Head", keywords: &["mind", "blown", "wow"] },
    Emoji { ch: "😭", name: "Loudly Crying Face", keywords: &["sad", "cry"] },
    Emoji { ch: "😅", name: "Grinning with Sweat", keywords: &["nervous", "phew"] },
    Emoji { ch: "🙃", name: "Upside-Down Face", keywords: &["sarcasm", "silly"] },
    Emoji { ch: "😬", name: "Grimacing Face", keywords: &["awkward", "yikes"] },
    Emoji { ch: "🫠", name: "Melting Face", keywords: &["hot", "embarrassed"] },
    Emoji { ch: "🤝", name: "Handshake", keywords: &["deal", "agree"] },
    Emoji { ch: "👍", name: "Thumbs Up", keywords: &["yes", "ok", "like", "approve"] },
    Emoji { ch: "👎", name: "Thumbs Down", keywords: &["no", "dislike"] },
    Emoji { ch: "👏", name: "Clapping Hands", keywords: &["applause", "bravo"] },
    Emoji { ch: "🙏", name: "Folded Hands", keywords: &["please", "thanks", "pray"] },
    Emoji { ch: "👀", name: "Eyes", keywords: &["look", "see", "watching"] },
    Emoji { ch: "💪", name: "Flexed Biceps", keywords: &["strong"] },
    Emoji { ch: "✌️", name: "Victory Hand", keywords: &["peace"] },
    Emoji { ch: "🤞", name: "Crossed Fingers", keywords: &["luck", "hope"] },
    Emoji { ch: "👋", name: "Waving Hand", keywords: &["hello", "hi", "bye"] },
    Emoji { ch: "🔥", name: "Fire", keywords: &["lit", "hot"] },
    Emoji { ch: "✨", name: "Sparkles", keywords: &["magic", "shiny", "new"] },
    Emoji { ch: "⭐", name: "Star", keywords: &["favorite"] },
    Emoji { ch: "🎉", name: "Party Popper", keywords: &["celebrate", "tada"] },
    Emoji { ch: "🚀", name: "Rocket", keywords: &["launch", "ship", "fast"] },
    Emoji { ch: "💡", name: "Light Bulb", keywords: &["idea"] },
    Emoji { ch: "✅", name: "Check Mark", keywords: &["done", "yes", "complete"] },
    Emoji { ch: "❌", name: "Cross Mark", keywords: &["no", "wrong", "cancel"] },
    Emoji { ch: "⚠️", name: "Warning", keywords: &["caution", "alert"] },
    Emoji { ch: "🐛", name: "Bug", keywords: &["insect", "issue"] },
    Emoji { ch: "🛠️", name: "Hammer and Wrench", keywords: &["tools", "fix", "build"] },
    Emoji { ch: "⚡", name: "High Voltage", keywords: &["fast", "zap", "lightning"] },
    Emoji { ch: "💯", name: "Hundred Points", keywords: &["perfect", "score"] },
    Emoji { ch: "❤️", name: "Red Heart", keywords: &["love"] },
    Emoji { ch: "💔", name: "Broken Heart", keywords: &["sad", "heartbreak"] },
    Emoji { ch: "🧠", name: "Brain", keywords: &["smart", "think"] },
    Emoji { ch: "👻", name: "Ghost", keywords: &["boo", "halloween"] },
    Emoji { ch: "💀", name: "Skull", keywords: &["dead", "dying"] },
    Emoji { ch: "🤖", name: "Robot", keywords: &["bot", "ai"] },
    Emoji { ch: "👾", name: "Alien Monster", keywords: &["game", "arcade"] },
    Emoji { ch: "☕", name: "Hot Beverage", keywords: &["coffee", "tea"] },
    Emoji { ch: "🍕", name: "Pizza", keywords: &["food"] },
    Emoji { ch: "🍔", name: "Hamburger", keywords: &["food", "burger"] },
    Emoji { ch: "🍿", name: "Popcorn", keywords: &["movie", "snack"] },
    Emoji { ch: "🎯", name: "Direct Hit", keywords: &["target", "goal", "bullseye"] },
    Emoji { ch: "📌", name: "Pushpin", keywords: &["pin"] },
    Emoji { ch: "📎", name: "Paperclip", keywords: &["attach"] },
    Emoji { ch: "📝", name: "Memo", keywords: &["note", "write"] },
    Emoji { ch: "📅", name: "Calendar", keywords: &["date", "schedule"] },
    Emoji { ch: "📈", name: "Chart Increasing", keywords: &["growth", "up"] },
    Emoji { ch: "📉", name: "Chart Decreasing", keywords: &["down", "loss"] },
    Emoji { ch: "💻", name: "Laptop", keywords: &["computer"] },
    Emoji { ch: "⌨️", name: "Keyboard", keywords: &["type"] },
    Emoji { ch: "🔒", name: "Locked", keywords: &["secure", "private"] },
    Emoji { ch: "🔑", name: "Key", keywords: &["password"] },
    Emoji { ch: "🌙", name: "Crescent Moon", keywords: &["night", "sleep"] },
    Emoji { ch: "☀️", name: "Sun", keywords: &["day", "weather"] },
    Emoji { ch: "🌈", name: "Rainbow", keywords: &["pride", "colors"] },
    Emoji { ch: "🐶", name: "Dog Face", keywords: &["puppy", "pet"] },
    Emoji { ch: "🐱", name: "Cat Face", keywords: &["kitty", "pet"] },
    Emoji { ch: "🦄", name: "Unicorn", keywords: &["magic"] },
    Emoji { ch: "→", name: "Rightwards Arrow", keywords: &["arrow", "symbol"] },
    Emoji { ch: "←", name: "Leftwards Arrow", keywords: &["arrow", "symbol"] },
    Emoji { ch: "↑", name: "Upwards Arrow", keywords: &["arrow", "symbol"] },
    Emoji { ch: "↓", name: "Downwards Arrow", keywords: &["arrow", "symbol"] },
    Emoji { ch: "✓", name: "Check", keywords: &["tick", "symbol"] },
    Emoji { ch: "×", name: "Multiplication Sign", keywords: &["times", "symbol"] },
    Emoji { ch: "°", name: "Degree Sign", keywords: &["temperature", "symbol"] },
    Emoji { ch: "€", name: "Euro Sign", keywords: &["currency", "money"] },
    Emoji { ch: "₹", name: "Indian Rupee Sign", keywords: &["currency", "money", "inr"] },
    Emoji { ch: "©", name: "Copyright Sign", keywords: &["symbol"] },
    Emoji { ch: "™", name: "Trade Mark Sign", keywords: &["symbol", "tm"] },
    Emoji { ch: "…", name: "Ellipsis", keywords: &["dots", "symbol"] },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_entries_as_the_ts_table() {
        assert_eq!(EMOJIS.len(), 78);
        let first = EMOJIS[0];
        assert_eq!(first.ch, "\u{1F600}");
        assert_eq!(first.name, "Grinning Face");
        assert_eq!(first.keywords, ["smile", "happy"]);
        let last = EMOJIS[EMOJIS.len() - 1];
        assert_eq!(last.ch, "\u{2026}");
        assert_eq!(last.name, "Ellipsis");
        assert_eq!(last.keywords, ["dots", "symbol"]);
    }

    #[test]
    fn variation_selectors_survive() {
        let victory = EMOJIS.iter().find(|e| e.name == "Victory Hand").expect("Victory Hand");
        assert_eq!(victory.ch, "\u{270C}\u{FE0F}");
        let warning = EMOJIS.iter().find(|e| e.name == "Warning").expect("Warning");
        assert_eq!(warning.ch, "\u{26A0}\u{FE0F}");
        let heart = EMOJIS.iter().find(|e| e.name == "Red Heart").expect("Red Heart");
        assert_eq!(heart.ch, "\u{2764}\u{FE0F}");
        let wrench = EMOJIS.iter().find(|e| e.name == "Hammer and Wrench").expect("Hammer and Wrench");
        assert_eq!(wrench.ch, "\u{1F6E0}\u{FE0F}");
    }

    #[test]
    fn keywords_are_split_on_spaces() {
        let e = EMOJIS.iter().find(|e| e.name == "Exploding Head").expect("Exploding Head");
        assert_eq!(e.keywords, ["mind", "blown", "wow"]);
        let n = EMOJIS.iter().find(|e| e.name == "Check Mark").expect("Check Mark");
        assert_eq!(n.keywords, ["done", "yes", "complete"]);
        assert!(EMOJIS.iter().all(|e| !e.keywords.iter().any(|k| k.is_empty() || k.contains(' '))));
    }

    #[test]
    fn symbols_and_currency_are_at_the_end() {
        let tail: Vec<&str> = EMOJIS.iter().rev().take(4).map(|e| e.name).collect();
        assert_eq!(tail, ["Ellipsis", "Trade Mark Sign", "Copyright Sign", "Indian Rupee Sign"]);
    }

    #[test]
    fn fields_put_the_name_first() {
        let e = EMOJIS[0];
        assert_eq!(e.fields(), ["Grinning Face", "smile", "happy"]);
        assert!(crate::fuzzy::score("smile", &e.fields()) > 0.0);
    }

    #[test]
    fn every_entry_is_non_empty_and_unique_by_name() {
        for (i, e) in EMOJIS.iter().enumerate() {
            assert!(!e.ch.is_empty() && !e.name.is_empty());
            assert!(EMOJIS[i + 1..].iter().all(|o| o.name != e.name), "duplicate {}", e.name);
        }
    }
}
