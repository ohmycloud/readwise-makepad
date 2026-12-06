//! Read-only offline dictionary used by reader word cards, not ruby layout.
use std::{collections::HashMap, sync::LazyLock};

static ENTRIES: LazyLock<HashMap<String, (String, String)>> = LazyLock::new(|| {
    super::parse_compressed_json(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/word-dictionary.json.deflate"
    )))
    .expect("checked-in word dictionary must be valid")
});

pub fn warm_up() {
    LazyLock::force(&ENTRIES);
}

/// Fast offline English word check (used for PDF line-break de-hyphenation).
pub fn contains_word(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    if ENTRIES.contains_key(&lower) {
        return true;
    }
    let lemma = super::lemma::lemmatize(&lower);
    lemma != lower && ENTRIES.contains_key(&lemma)
}

const DOMAIN_TAGS: &[&str] = &["[计]", "[医]", "[法]", "[经]", "[化]", "[机]", "[电]"];

fn starts_with_general_pos(line: &str) -> bool {
    let lower = line.trim_start().to_ascii_lowercase();
    [
        "n.", "v.", "vt.", "vi.", "a.", "adj.", "adv.", "prep.", "pron.", "conj.", "num.", "art.",
        "aux.", "int.", "ad.",
    ]
    .iter()
    .any(|pos| lower.starts_with(pos))
}

fn starts_with_bracket_tag(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with('[') && t.find(']').is_some_and(|i| (2..=12).contains(&i))
}

/// True when the dictionary entry represents an abbreviation or domain-code
/// token rather than a regular English prose word (e.g., `abbr.`-only entries
/// or 2–4 letter phonetic-less domain codes like `str`, `src`, `ack`, `seq`).
pub fn is_abbreviation_only(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    let Some((phonetic, translation)) = ENTRIES.get(&lower) else {
        return false;
    };
    let lines: Vec<&str> = translation
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return true;
    }
    if lines
        .iter()
        .all(|l| l.to_ascii_lowercase().starts_with("abbr.") || l.starts_with("[缩]"))
    {
        return true;
    }
    if lower.len() <= 4
        && phonetic.trim().is_empty()
        && !lines.iter().any(|l| starts_with_general_pos(l))
        && lines
            .iter()
            .all(|l| starts_with_bracket_tag(l) || l.to_ascii_lowercase().starts_with("abbr."))
    {
        return true;
    }
    false
}

/// If a word's dictionary entry belongs exclusively to one specialist domain
/// tag (`[计]`, `[医]`, `[法]`, `[经]`, `[化]`, `[机]`, `[电]`), return it.
pub fn exclusive_domain_tag(word: &str) -> Option<&'static str> {
    let (_, translation) = ENTRIES.get(word)?;
    let mut found: Option<&'static str> = None;
    for line in translation.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if starts_with_general_pos(line) {
            return None;
        }
        let tag = DOMAIN_TAGS.iter().copied().find(|t| line.starts_with(t))?;
        if let Some(prev) = found {
            if prev != tag {
                return None;
            }
        } else {
            found = Some(tag);
        }
    }
    found
}

/// Extract a concise Chinese gloss from `word`'s matching domain-tagged line
/// in the checked-in dictionary (e.g. `"[计]"` -> `"卷积"` for `convolution`).
pub fn domain_short_gloss(word: &str, domain: &str) -> Option<String> {
    let (_, translation) = ENTRIES.get(word)?;
    for line in translation.lines().map(str::trim) {
        let Some(rest) = line.strip_prefix(domain) else {
            continue;
        };
        let first = rest
            .trim()
            .split([',', ';', '，', '；'])
            .next()?
            .trim();
        let cleaned = if first.chars().count() > 10 {
            strip_parentheticals(first)
        } else {
            first.to_string()
        };
        let cleaned = cleaned.trim_matches(|c: char| matches!(c, ' ' | '，' | '。' | ',' | '.' | '；' | ';'));
        if !cleaned.is_empty()
            && cleaned.chars().count() <= 12
            && cleaned.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
        {
            return Some(cleaned.to_string());
        }
    }
    None
}

fn strip_parentheticals(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '(' | '（' => depth += 1,
            ')' | '）' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Automatically detect a book's dominant specialist domain from a bounded
/// sample of its chapter HTML (e.g., `Some("[计]")` for programming/ML books,
/// `Some("[医]")` for medical books, `None` for novels or general prose).
pub fn detect_dominant_domain<'a>(chapters: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    let all: Vec<&'a str> = chapters.into_iter().collect();
    if all.is_empty() {
        return None;
    }
    let step = (all.len() / 24).max(1);
    let mut scores: HashMap<&'static str, usize> = HashMap::new();
    let mut scanned_chars = 0usize;
    let mut code_bonus = 0usize;
    for html in all.into_iter().step_by(step) {
        if scanned_chars >= 48_000 {
            break;
        }
        code_bonus += html.matches("<pre").count().min(8) * 3;
        code_bonus += html.matches("<code").count().min(12);
        let mut in_tag = false;
        let mut word = String::new();
        for ch in html.chars() {
            if scanned_chars >= 48_000 {
                break;
            }
            if ch == '<' {
                in_tag = true;
            } else if ch == '>' {
                in_tag = false;
                continue;
            }
            if in_tag {
                continue;
            }
            scanned_chars += 1;
            if ch.is_ascii_alphabetic() {
                word.push(ch.to_ascii_lowercase());
            } else if !word.is_empty() {
                if word.len() >= 4 {
                    if let Some(tag) = exclusive_domain_tag(&word)
                        .or_else(|| {
                            let lemma = super::lemma::lemmatize(&word);
                            (lemma != word)
                                .then(|| exclusive_domain_tag(&lemma))
                                .flatten()
                        })
                    {
                        *scores.entry(tag).or_default() += 1;
                    }
                }
                word.clear();
            }
        }
    }
    if code_bonus > 0 {
        *scores.entry("[计]").or_default() += code_bonus.min(36);
    }
    let mut ranked: Vec<(&'static str, usize)> = scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    let &(best_tag, best_score) = ranked.first()?;
    let second_score = ranked.get(1).map_or(0, |&(_, s)| s);
    (best_score >= 8 && best_score >= second_score.saturating_mul(2)).then_some(best_tag)
}

pub struct Entry<'a> {
    pub headword: &'a str,
    pub phonetic: &'a str,
    pub translation: &'a str,
}

pub fn lookup<'a>(word: &'a str, lemma: &'a str) -> Option<Entry<'a>> {
    // Lemma data has the complete senses; inflected forms often only say
    // "past participle of …". Do not present lemma IPA as inflected-word IPA.
    let (headword, (phonetic, translation)) = ENTRIES
        .get_key_value(lemma)
        .or_else(|| ENTRIES.get_key_value(&word.to_lowercase()))?;
    Some(Entry {
        headword,
        phonetic,
        translation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inflections_use_full_lemma_senses_and_identify_the_ipa_headword() {
        let entry = lookup("cited", "cite").unwrap();
        assert_eq!(entry.headword, "cite");
        assert!(!entry.phonetic.is_empty());
        assert!(entry.translation.contains("引用"));
    }

    #[test]
    fn missing_words_are_not_fabricated() {
        assert!(lookup("not-a-dictionary-word", "not-a-dictionary-word").is_none());
        assert!(lookup("solitude", "solitude")
            .unwrap()
            .translation
            .contains("孤独"));
    }

    #[test]
    fn filters_dictionary_abbreviations_and_selects_domain_senses_automatically() {
        assert!(is_abbreviation_only("str"));
        assert!(is_abbreviation_only("src"));
        assert!(is_abbreviation_only("seq"));
        assert!(is_abbreviation_only("ack"));
        assert!(!is_abbreviation_only("solitude"));
        assert!(!is_abbreviation_only("convolution"));

        assert_eq!(domain_short_gloss("convolution", "[计]").as_deref(), Some("卷积"));
        assert_eq!(domain_short_gloss("decoder", "[计]").as_deref(), Some("译码器"));
        assert_eq!(domain_short_gloss("encoder", "[计]").as_deref(), Some("编码器"));
        assert_eq!(domain_short_gloss("iterate", "[计]").as_deref(), Some("迭代"));
        assert_eq!(domain_short_gloss("kernel", "[计]").as_deref(), Some("内核"));
        assert_eq!(domain_short_gloss("scalar", "[计]").as_deref(), Some("标量"));

        assert_eq!(
            detect_dominant_domain(["<pre>fn main() {}</pre><p>Recursion and compiler bytecode.</p>"]),
            None
        );
        assert_eq!(
            detect_dominant_domain([
                "<pre>fn a() {}</pre><pre>fn b() {}</pre><pre>fn c() {}</pre><p>recursion</p>"
            ]),
            Some("[计]")
        );
        assert_eq!(
            detect_dominant_domain(["<p>The quiet village stood under the moonlight.</p>"]),
            None
        );
    }
}
