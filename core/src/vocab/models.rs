use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BookWord {
    pub lemma: String,
    #[serde(rename = "contextSentence")]
    pub context_sentence: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WordGloss {
    pub lemma: String,
    pub gloss: String,
    pub level: Option<i64>,
}

#[derive(Deserialize, Debug)]
pub struct GlossInput {
    pub lemma: String,
    pub gloss: String,
    pub level: Option<i64>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VocabBookEntry {
    pub lemma: String,
    pub word: String,
    pub gloss: Option<String>,
    pub level: Option<i64>,
    pub context_sentence: Option<String>,
    pub book_id: Option<String>,
    #[serde(default)]
    pub book_title: Option<String>,
    pub status: String,
    pub review_count: i64,
    #[serde(default)]
    pub fsrs_state: i64,
    #[serde(default)]
    pub fsrs_stability: f64,
    #[serde(default)]
    pub fsrs_difficulty: f64,
    #[serde(default)]
    pub fsrs_due_at: i64,
    #[serde(default)]
    pub fsrs_last_review_at: Option<i64>,
    #[serde(default)]
    pub fsrs_lapses: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct FsrsReviewOutcome {
    pub entry: VocabBookEntry,
    pub interval_ms: i64,
    pub graduated_to_mastered: bool,
    pub demoted_to_learning: bool,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VocabBookAddInput {
    pub lemma: String,
    pub word: String,
    pub gloss: Option<String>,
    pub level: Option<i64>,
    pub context_sentence: Option<String>,
    pub book_id: Option<String>,
}
