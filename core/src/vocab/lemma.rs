use std::collections::HashMap;
use std::sync::LazyLock;

/// 变形 → 原形表（自老项目 lemmas-en.json，构建期压缩嵌入）。
static LEMMAS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    super::parse_compressed_json(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/lemmas-en.json.deflate"
    )))
    .unwrap_or_default()
});

/// 词 → 词表等级（1-4）。
static LEVELS: LazyLock<HashMap<String, i64>> = LazyLock::new(|| {
    super::parse_compressed_json(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/word-levels.json.deflate"
    )))
    .unwrap_or_default()
});

/// 词表外单词的虚拟等级（高于所有读者等级）。
pub const OFF_LIST_LEVEL: i64 = 5;

/// 统一弯引号并剥离缩写后缀（don't -> do, won't -> will, it's -> it）。
pub fn normalize_token(raw: &str) -> String {
    let mut s = raw.to_lowercase();
    if s.contains('\u{2019}') {
        s = s.replace('\u{2019}', "'");
    }
    match s.as_str() {
        "won't" => return "will".to_string(),
        "can't" => return "can".to_string(),
        "shan't" => return "shall".to_string(),
        _ => {}
    }
    if s.ends_with("n't") && s.len() > 3 {
        s.truncate(s.len() - 3);
        return s;
    }
    for suffix in ["'s", "'ll", "'ve", "'re", "'d", "'m", "'t"] {
        if s.ends_with(suffix) && s.len() > suffix.len() {
            s.truncate(s.len() - suffix.len());
            return s;
        }
    }
    s
}

/// 变形还原为原形；不在表中则原样返回。
pub fn lemmatize(word: &str) -> String {
    let normalized = normalize_token(word);
    LEMMAS.get(&normalized).cloned().unwrap_or(normalized)
}

/// 词的等级：1-4；词表外为 OFF_LIST_LEVEL。表面形优先（data 不被还原成 datum）。
pub fn word_level(word: &str) -> i64 {
    let normalized = normalize_token(word);
    if let Some(l) = LEVELS.get(&normalized) {
        return *l;
    }
    let lemma = LEMMAS.get(&normalized).cloned().unwrap_or(normalized);
    LEVELS.get(&lemma).copied().unwrap_or(OFF_LIST_LEVEL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_contractions() {
        assert_eq!(normalize_token("Don't"), "do");
        assert_eq!(normalize_token("won't"), "will");
        assert_eq!(normalize_token("can't"), "can");
        assert_eq!(normalize_token("shan\u{2019}t"), "shall");
        assert_eq!(normalize_token("it\u{2019}s"), "it");
        assert_eq!(normalize_token("Reader"), "reader");
    }

    #[test]
    fn lemma_data_loaded() {
        assert!(LEMMAS.len() > 1000, "lemmas 数据应已嵌入");
        assert!(LEVELS.len() > 1000, "词级数据应已嵌入");
    }
}
