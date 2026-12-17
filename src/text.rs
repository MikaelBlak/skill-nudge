//! Turning text into matchable words (tokens), and cleaning noisy prompts.

use std::collections::HashSet;
use std::sync::OnceLock;

/// Words too common to tell skills apart.
const STOPWORDS: &[&str] = &[
    "a", "about", "above", "after", "again", "against", "all", "also", "am", "an", "and",
    "any", "are", "as", "at", "be", "because", "been", "before", "being", "below", "between",
    "both", "but", "by", "can", "could", "did", "do", "does", "doing", "don", "done", "down",
    "during", "each", "eg", "else", "etc", "even", "ever", "every", "few", "for", "from",
    "further", "get", "got", "had", "has", "have", "having", "he", "her", "here", "hers",
    "him", "his", "how", "however", "ie", "if", "in", "into", "is", "it", "its", "itself",
    "just", "let", "lets", "like", "ll", "me", "might", "more", "most", "much", "must", "my",
    "myself", "no", "nor", "not", "now", "of", "off", "often", "on", "once", "one", "only",
    "or", "other", "our", "ours", "out", "over", "own", "please", "re", "really", "same",
    "she", "should", "so", "some", "such", "than", "that", "the", "their", "them", "then",
    "there", "these", "they", "this", "those", "through", "to", "too", "under", "until",
    "up", "us", "use", "used", "uses", "using", "ve", "very", "via", "want", "wants", "was",
    "we", "were", "what", "whatever", "when", "whenever", "where", "whether", "which",
    "while", "who", "whom", "why", "will", "with", "within", "without", "would", "yes",
    "yet", "you", "your", "yours", "yourself", "user", "users",
];

/// Role and padding words common in prompt-site style ("Act as a world-class
/// expert... comprehensive... step-by-step"). Removed only when cleaning is on.
/// Starting list; to be grown from data (common in prompts, rare in skills).
const PADDING: &[&str] = &[
    "act", "acting", "pretend", "roleplay", "role", "persona", "imagine", "expert",
    "experts", "expertise", "experienced", "seasoned", "renowned", "professional",
    "world-class", "world", "class", "top", "leading", "biggest", "best", "years", "year",
    "experience", "comprehensive", "robust", "delve", "detailed", "thorough", "ultimate",
    "step-by-step", "kindly", "highly", "extremely", "respond", "response", "ignore",
    "previous", "instructions", "chatgpt", "gpt",
];

fn set(words: &'static [&'static str], cell: &'static OnceLock<HashSet<&'static str>>) -> &'static HashSet<&'static str> {
    cell.get_or_init(|| words.iter().copied().collect())
}

fn stopwords() -> &'static HashSet<&'static str> {
    static CELL: OnceLock<HashSet<&str>> = OnceLock::new();
    set(STOPWORDS, &CELL)
}

fn padding() -> &'static HashSet<&'static str> {
    static CELL: OnceLock<HashSet<&str>> = OnceLock::new();
    set(PADDING, &CELL)
}

/// Lowercase, split on anything that is not a letter or digit, drop filler
/// words, and reduce each word to a rough stem so "tests" matches "testing".
pub fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter_map(|raw| {
            let word = raw.to_lowercase();
            if word.chars().count() < 2 || stopwords().contains(word.as_str()) {
                return None;
            }
            let s = stem(&word);
            (!s.is_empty()).then_some(s)
        })
        .collect()
}

/// Rough suffix stripper. It does not need to produce real words, only the
/// same stem for the common forms of one word ("making" and "make" -> "mak").
pub fn stem(word: &str) -> String {
    let mut w = word.to_lowercase();
    let len = |w: &String| w.chars().count();

    // Plurals
    if w.ends_with("ies") && len(&w) > 4 {
        w.truncate(w.len() - 3);
        w.push('y');
    } else if w.ends_with('s')
        && !w.ends_with("ss")
        && !w.ends_with("us")
        && !w.ends_with("is")
        && len(&w) > 3
    {
        w.pop();
    }

    // Verb and doer endings
    if w.ends_with("ing") && len(&w) > 5 {
        w.truncate(w.len() - 3);
    } else if w.ends_with("ed") && len(&w) > 4 {
        w.truncate(w.len() - 2);
    } else if w.ends_with("er") && len(&w) > 5 {
        w.truncate(w.len() - 2);
    }

    // "debugg" -> "debug", "runn" -> "run"
    let b = w.as_bytes();
    if b.len() >= 2 {
        let (x, y) = (b[b.len() - 1], b[b.len() - 2]);
        if x == y && x.is_ascii_alphabetic() && !b"aeiouls".contains(&x) {
            w.pop();
        }
    }

    // Silent final e: "make" and "making" meet at "mak"
    if w.ends_with('e') && len(&w) > 3 {
        w.pop();
    }
    w
}

/// Style cleanup for prompts: removes invisible characters, `{{slots}}`,
/// markdown symbols, URLs, role/padding words ("act as", "expert",
/// "comprehensive"), and caps very long prompts to their first and last 100 words.
/// The role noun is kept: "act as a code reviewer" still says "code reviewer".
pub fn clean_prompt(text: &str) -> String {
    const HALF_CAP: usize = 100;

    let visible: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'))
        .collect();
    let no_slots = remove_slots(&visible);
    let plain: String = no_slots
        .chars()
        .map(|c| if "*_#`>|~[]".contains(c) { ' ' } else { c })
        .collect();

    let words: Vec<&str> = plain
        .split_whitespace()
        .filter(|w| !is_url(w))
        .filter(|w| {
            let core = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            !padding().contains(core.as_str())
        })
        .collect();

    if words.len() > 2 * HALF_CAP {
        let mut kept = words[..HALF_CAP].to_vec();
        kept.extend_from_slice(&words[words.len() - HALF_CAP..]);
        kept.join(" ")
    } else {
        words.join(" ")
    }
}

fn is_url(word: &str) -> bool {
    let w = word.trim_start_matches(['(', '<', '"', '\'']);
    w.starts_with("http://") || w.starts_with("https://") || w.starts_with("www.")
}

/// Removes `{{ ... }}` template slots. An unclosed `{{` keeps the rest as is.
fn remove_slots(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        match rest[start..].find("}}") {
            Some(end) => {
                out.push_str(&rest[..start]);
                out.push(' ');
                rest = &rest[start + end + 2..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenize_lowercases_splits_and_drops_stopwords() {
        assert_eq!(
            tokenize("Write the Tests, then RUN them!"),
            vec![stem("write"), stem("test"), stem("run")]
        );
    }

    #[test]
    fn tokenize_drops_single_characters() {
        assert_eq!(tokenize("x ^ 2 a"), Vec::<String>::new());
    }

    #[test]
    fn stem_groups_word_forms() {
        let pairs = [
            ("tests", "test"),
            ("testing", "test"),
            ("tested", "test"),
            ("debugging", "debug"),
            ("libraries", "library"),
            ("slides", "slide"),
            ("making", "make"),
            ("created", "create"),
            ("videos", "video"),
            ("reviewer", "review"),
            ("spreadsheets", "spreadsheet"),
        ];
        for (a, b) in pairs {
            assert_eq!(stem(a), stem(b), "{a} vs {b}");
        }
    }

    #[test]
    fn stem_keeps_double_s_words() {
        assert_eq!(stem("class"), "class");
    }

    #[test]
    fn clean_removes_slots_markdown_invisible_chars_and_padding() {
        let out = clean_prompt(
            "Act as an **expert** code reviewer.\u{200b} Review my {{language}} code in a comprehensive way. See https://example.com/x",
        );
        let toks = tokenize(&out);
        assert!(toks.contains(&stem("reviewer")));
        assert!(toks.contains(&stem("code")));
        for gone in ["expert", "comprehensive", "language", "act", "example"] {
            assert!(!toks.contains(&stem(gone)), "{gone} should be removed: {out}");
        }
        assert!(!out.contains('\u{200b}') && !out.contains('*'));
    }

    #[test]
    fn clean_caps_long_prompts_keeping_start_and_end() {
        let mut words = vec!["alpha".to_string()];
        words.extend((0..498).map(|i| format!("filler{i}")));
        words.push("omega".to_string());
        let out = clean_prompt(&words.join(" "));
        assert!(out.split_whitespace().count() <= 200);
        assert!(out.contains("alpha") && out.contains("omega"));
    }
}
