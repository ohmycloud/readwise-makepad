//! Reading difficulty is a local frequency approximation, not an official CEFR
//! word list. Custom membership is independent of difficulty and learning status.
use crate::settings::EnglishLevel;
use std::collections::HashMap;
use std::sync::LazyLock;

static VOCABULARY: LazyLock<HashMap<String, (u8, String)>> = LazyLock::new(|| {
    super::parse_compressed_json(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/reader-vocabulary.json.deflate"
    )))
    .expect("checked-in reading vocabulary must be valid")
});

#[derive(Default)]
pub struct ReaderLexicon {
    pub use_builtin: bool,
    pub standard: HashMap<String, String>,
    pub custom: HashMap<String, String>,
}

impl ReaderLexicon {
    pub fn builtin() -> Self {
        Self {
            use_builtin: true,
            standard: HashMap::new(),
            custom: HashMap::new(),
        }
    }

    pub fn standard_gloss(&self, word: &str) -> Option<&str> {
        if let Some(gloss) = self.standard.get(word) {
            return Some(gloss.as_str());
        }
        if self.use_builtin {
            return VOCABULARY.get(word).map(|(_, gloss)| gloss.as_str());
        }
        None
    }

    pub fn builtin_gloss_matches(word: &str, gloss: &str) -> bool {
        VOCABULARY
            .get(word)
            .is_some_and(|(_, builtin_gloss)| builtin_gloss == gloss)
    }

    pub fn select(&self, level: EnglishLevel) -> HashMap<String, String> {
        self.select_for_domain(level, None)
    }

    pub fn select_for_domain(
        &self,
        level: EnglishLevel,
        domain: Option<&str>,
    ) -> HashMap<String, String> {
        let Some(threshold) = level.annotation_threshold() else {
            return self.custom.clone();
        };
        let mut selected = HashMap::new();
        if self.use_builtin {
            for (word, (band, gloss)) in VOCABULARY.iter() {
                if *band <= threshold {
                    continue;
                }
                if let Some(override_gloss) = self.standard.get(word) {
                    if !override_gloss.trim().is_empty() {
                        selected.insert(word.clone(), override_gloss.clone());
                    }
                    continue;
                }
                if super::dictionary::is_abbreviation_only(word) {
                    continue;
                }
                let effective = domain
                    .and_then(|dom| super::dictionary::domain_short_gloss(word, dom))
                    .unwrap_or_else(|| gloss.clone());
                if !effective.trim().is_empty() {
                    selected.insert(word.clone(), effective);
                }
            }
        }
        for (word, gloss) in &self.standard {
            if gloss.trim().is_empty() {
                continue;
            }
            if (!self.use_builtin || !VOCABULARY.contains_key(word))
                && reading_band(word) > threshold
            {
                selected.insert(word.clone(), gloss.clone());
            }
        }
        selected
    }

    pub fn is_builtin(word: &str) -> bool {
        VOCABULARY.contains_key(word)
    }
}

pub fn reading_band(word: &str) -> u8 {
    VOCABULARY.get(word).map_or(7, |(band, _)| *band)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_levels_have_strictly_fewer_glosses_and_custom_is_independent() {
        let mut lexicon = ReaderLexicon::builtin();
        lexicon.custom.insert("forest".into(), "自定义森林".into());
        lexicon
            .custom
            .insert("customonly".into(), "自定义词".into());
        let mut previous_words: Option<HashMap<String, String>> = None;
        let mut previous = VOCABULARY.len();
        for level in EnglishLevel::ALL.into_iter().take(6) {
            let selected = lexicon.select(level);
            assert!(!selected.is_empty());
            assert!(
                selected.len() < previous,
                "{level:?}: {} >= {previous}",
                selected.len()
            );
            assert!(!selected.contains_key("customonly"));
            if let Some(prev) = &previous_words {
                assert!(selected.keys().all(|word| prev.contains_key(word)));
            }
            previous = selected.len();
            previous_words = Some(selected);
        }
        assert_eq!(lexicon.select(EnglishLevel::C3), lexicon.custom);
        assert!(!lexicon.select(EnglishLevel::C3).contains_key("solitude"));
    }

    #[test]
    fn local_band_examples_and_unknown_word_fallback() {
        assert_eq!(reading_band("good"), 1);
        assert_eq!(reading_band("forest"), 2);
        assert_eq!(reading_band("murmur"), 3);
        assert_eq!(reading_band("solitude"), 4);
        assert_eq!(reading_band("vigil"), 5);
        assert_eq!(reading_band("abjure"), 6);
        assert_eq!(reading_band("uncataloguedword"), 7);
    }
}
