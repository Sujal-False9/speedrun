//! Built-in categories, copied item for item from focus.cjs:23-48.

use std::sync::LazyLock;

use crate::types::{FocusCategory, FocusItem};

pub(crate) const SOCIAL_MEDIA_ID: &str = "social";

/// Icons a user category may use (focus.cjs:590). Anything else becomes `star`.
pub const CATEGORY_ICONS: [&str; 8] = ["users", "play", "message", "newspaper", "cart", "gamepad", "briefcase", "star"];

fn site(domain: &str, titles: &[&str]) -> FocusItem {
    FocusItem::website(domain, titles)
}

fn app(name: &str, exe: &str) -> FocusItem {
    FocusItem::app(name, exe)
}

fn cat(id: &str, name: &str, icon: &str, items: Vec<FocusItem>) -> FocusCategory {
    FocusCategory { id: id.into(), name: name.into(), icon: icon.into(), builtin: true, items }
}

static BUILTIN: LazyLock<Vec<FocusCategory>> = LazyLock::new(|| {
    vec![
        cat(
            SOCIAL_MEDIA_ID,
            "Social Media",
            "users",
            vec![
                site("x.com", &["/ X", " on X", "X. It\u{2019}s what"]),
                site("twitter.com", &["Twitter"]),
                site("instagram.com", &["Instagram"]),
                site("facebook.com", &["Facebook"]),
                site("reddit.com", &["Reddit", "r/"]),
                site("tiktok.com", &["TikTok"]),
                site("linkedin.com", &["LinkedIn"]),
                site("threads.net", &["Threads"]),
                site("bsky.app", &["Bluesky"]),
                site("pinterest.com", &["Pinterest"]),
                site("snapchat.com", &["Snapchat"]),
            ],
        ),
        cat(
            "streaming",
            "Streaming",
            "play",
            vec![
                site("youtube.com", &["YouTube"]),
                site("netflix.com", &["Netflix"]),
                site("twitch.tv", &["Twitch"]),
                site("primevideo.com", &["Prime Video"]),
                site("hotstar.com", &["Hotstar", "JioHotstar"]),
                site("disneyplus.com", &["Disney+"]),
                site("hulu.com", &["Hulu"]),
                app("Netflix", "netflix"),
                app("Spotify", "spotify"),
            ],
        ),
        cat(
            "messaging",
            "Messaging",
            "message",
            vec![
                app("WhatsApp", "whatsapp"),
                app("Telegram", "telegram"),
                app("Discord", "discord"),
                app("Slack", "slack"),
                app("Microsoft Teams", "ms-teams"),
                site("web.whatsapp.com", &["WhatsApp"]),
                site("discord.com", &["Discord"]),
                site("web.telegram.org", &["Telegram"]),
            ],
        ),
        cat(
            "news",
            "News",
            "newspaper",
            vec![
                site("news.ycombinator.com", &["Hacker News"]),
                site("cnn.com", &["CNN"]),
                site("bbc.com", &["BBC"]),
                site("nytimes.com", &["New York Times", "NYTimes"]),
                site("theverge.com", &["The Verge"]),
                site("timesofindia.indiatimes.com", &["Times of India"]),
                site("ndtv.com", &["NDTV"]),
                site("news.google.com", &["Google News"]),
            ],
        ),
        cat(
            "shopping",
            "Shopping",
            "cart",
            vec![
                site("amazon.com", &["Amazon"]),
                site("amazon.in", &["Amazon.in"]),
                site("flipkart.com", &["Flipkart"]),
                site("myntra.com", &["Myntra"]),
                site("ebay.com", &["eBay"]),
                site("etsy.com", &["Etsy"]),
                site("aliexpress.com", &["AliExpress"]),
            ],
        ),
        cat(
            "gaming",
            "Gaming",
            "gamepad",
            vec![
                app("Steam", "steam"),
                app("Epic Games Launcher", "epicgameslauncher"),
                app("Battle.net", "battle.net"),
                app("Xbox", "xboxpcapp"),
                site("store.steampowered.com", &["Steam"]),
                site("chess.com", &["Chess.com"]),
                site("lichess.org", &["lichess"]),
            ],
        ),
    ]
});

/// The six built-in categories (`BUILTIN`, focus.cjs:23).
pub fn builtin_categories() -> &'static [FocusCategory] {
    &BUILTIN
}

/// Built-ins followed by the user's own categories (`categories()`, focus.cjs:189).
pub fn all_categories(user: &[FocusCategory]) -> Vec<FocusCategory> {
    BUILTIN.iter().chain(user).cloned().collect()
}
