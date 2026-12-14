//! Port of `src/lib/fuzzy.ts`.

use crate::{is_js_space, js_trim};

/// JS `t.split(/[\s\-_/&.]+/)`. Empty pieces (leading separator) are kept like JS does; they never
/// match a non-empty prefix and contribute `''` to the initials, so behaviour is identical.
fn words(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| is_js_space(c) || matches!(c, '-' | '_' | '/' | '&' | '.'))
}

fn is_subsequence(q: &str, t: &str) -> bool {
    let mut q = q.chars().peekable();
    for c in t.chars() {
        match q.peek() {
            None => break,
            Some(&n) if n == c => {
                q.next();
            }
            Some(_) => {}
        }
    }
    q.peek().is_none()
}

fn score_one(q: &str, text: &str) -> f64 {
    let t = text.to_lowercase();
    if t == q {
        return 100.0;
    }
    if t.starts_with(q) {
        return 80.0;
    }
    if words(&t).any(|w| w.starts_with(q)) {
        return 60.0;
    }
    if t.contains(q) {
        return 40.0;
    }
    let initials: String = words(&t).filter_map(|w| w.chars().next()).collect();
    if initials.starts_with(q) {
        return 55.0;
    }
    // `q.length > 1` counts UTF-16 units in JS.
    if q.encode_utf16().count() > 1 && is_subsequence(q, &t) {
        return 12.0;
    }
    0.0
}

/// Scores a query against a title (first field) and keywords. 0 means no match.
///
/// An empty (or whitespace-only) query scores 1 for everything. Fields after the first are weighted 0.85.
pub fn score<S: AsRef<str>>(query: &str, fields: &[S]) -> f64 {
    let q = js_trim(query).to_lowercase();
    if q.is_empty() {
        return 1.0;
    }
    let mut best = 0.0;
    for (i, f) in fields.iter().enumerate() {
        let s = score_one(&q, f.as_ref()) * if i == 0 { 1.0 } else { 0.85 };
        if s > best {
            best = s;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_scores_one() {
        assert_eq!(score("", &["Anything"]), 1.0);
        assert_eq!(score("   ", &["Anything"]), 1.0);
        assert_eq!(score("", &[] as &[&str]), 1.0);
    }

    #[test]
    fn exact_prefix_word_substring() {
        assert_eq!(score("chrome", &["Chrome"]), 100.0);
        assert_eq!(score("chr", &["Google Chrome"]), 60.0);
        assert_eq!(score("goo", &["Google Chrome"]), 80.0);
        assert_eq!(score("oog", &["Google Chrome"]), 40.0);
    }

    #[test]
    fn word_boundaries_use_all_separators() {
        for t in ["a-b", "a_b", "a/b", "a&b", "a.b", "a b", "a\tb"] {
            assert_eq!(score("b", &[t]), 60.0, "{t:?}");
        }
    }

    #[test]
    fn initials() {
        // "vsc" is not a prefix, word prefix or substring of "visual studio code".
        assert_eq!(score("vsc", &["Visual Studio Code"]), 55.0);
        assert_eq!(score("vs", &["Visual Studio Code"]), 55.0);
    }

    #[test]
    fn subsequence_needs_two_chars() {
        assert_eq!(score("vsd", &["Visual Studio Code"]), 12.0);
        assert_eq!(score("z", &["Visual Studio Code"]), 0.0);
        assert_eq!(score("zq", &["Visual Studio Code"]), 0.0);
        // single char that only matches as subsequence cannot exist (it would be a substring)
    }

    #[test]
    fn keywords_are_weighted_085() {
        let s = score("smile", &["Grinning Face", "smile", "happy"]);
        assert!((s - 85.0).abs() < 1e-9, "{s}");
        // title wins when it scores higher
        assert_eq!(score("face", &["Face", "face"]), 100.0);
    }

    #[test]
    fn query_is_trimmed_and_lowercased() {
        assert_eq!(score("  CHROME ", &["chrome"]), 100.0);
        assert_eq!(score("Chrome", &["CHROME"]), 100.0);
    }

    #[test]
    fn leading_separator_gives_empty_first_word() {
        // JS: "-foo".split(/[...]+/) => ["", "foo"]; initials "f"
        assert_eq!(score("f", &["-foo"]), 60.0);
        assert_eq!(score("fo", &["-foo"]), 60.0);
    }

    #[test]
    fn no_match_scores_zero() {
        assert_eq!(score("xyz", &["Calculator", "math"]), 0.0);
    }

    #[test]
    fn accepts_owned_strings() {
        let fields = vec![String::from("Notes")];
        assert_eq!(score("notes", &fields), 100.0);
    }
}
