//! Vocabulary filter/review/mutation workers, reading session lifecycle, all-notes & statistics.

use crate::app::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum VocabFilter {
    #[default]
    All,
    Due,
    Learning,
    Mastered,
}

impl VocabFilter {
    pub(in crate::app) fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Due,
            2 => Self::Learning,
            3 => Self::Mastered,
            _ => Self::All,
        }
    }

    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            Self::All => tr("all"),
            Self::Due => tr("due_for_review"),
            Self::Learning => tr("learning"),
            Self::Mastered => tr("mastered"),
        }
    }

    pub(in crate::app) fn accepts(self, entry: &VocabEntry, now_ms: i64) -> bool {
        match self {
            Self::All => true,
            Self::Due => readwise_core::vocab::fsrs::is_due(entry, now_ms),
            Self::Learning => entry.status == "learning",
            Self::Mastered => entry.status == "mastered",
        }
    }
}

#[derive(Debug)]
pub(in crate::app) enum VocabAction {
    Loaded(Vec<VocabEntry>),
    Updated {
        entries: Vec<VocabEntry>,
        reviewed_lemma: Option<String>,
        mastered_lemma: Option<String>,
        requeue_again: bool,
        next_interval_ms: Option<i64>,
    },
    Removed {
        entries: Vec<VocabEntry>,
    },
    Error(String),
}

#[derive(Debug)]
pub(in crate::app) enum AllNotesAction {
    Loaded(Vec<readwise_core::notes::models::Note>),
    Error(String),
}

pub(in crate::app) fn spawn_load_all_notes() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        match db.get_all_notes() {
            Ok(notes) => Cx::post_action(AllNotesAction::Loaded(notes)),
            Err(error) => Cx::post_action(AllNotesAction::Error(error)),
        }
    });
}

#[derive(Debug)]
pub(in crate::app) enum StatisticsAction {
    Loaded(StatisticsSnapshot),
    Error(String),
}

#[derive(Debug)]
pub(in crate::app) enum ReadingSessionAction {
    Started { id: String, book_id: String },
    Error(String),
}

pub(in crate::app) fn spawn_load_statistics() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        match db.statistics_snapshot() {
            Ok(snapshot) => Cx::post_action(StatisticsAction::Loaded(snapshot)),
            Err(error) => Cx::post_action(StatisticsAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_start_reading_session(book_id: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        match db.start_reading_session(&book_id) {
            Ok(id) => Cx::post_action(ReadingSessionAction::Started { id, book_id }),
            Err(error) => Cx::post_action(ReadingSessionAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_checkpoint_reading_session(id: String) {
    std::thread::spawn(move || {
        if let Some(db) = DB.get() {
            if let Err(error) = db.checkpoint_reading_session(&id) {
                ::log::error!("{error}");
            }
        }
    });
}

pub(in crate::app) fn spawn_finish_reading_session(id: String, load_statistics: bool) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.finish_reading_session(&id) {
            Cx::post_action(ReadingSessionAction::Error(error));
            return;
        }
        if load_statistics {
            match db.statistics_snapshot() {
                Ok(snapshot) => Cx::post_action(StatisticsAction::Loaded(snapshot)),
                Err(error) => Cx::post_action(StatisticsAction::Error(error)),
            }
        }
    });
}

pub(in crate::app) fn spawn_load_vocab() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        match db.vocab_book_list() {
            Ok(entries) => Cx::post_action(VocabAction::Loaded(entries)),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_set_vocab_status(lemma: String, status: &'static str) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.vocab_book_set_status(&lemma, status) {
            Cx::post_action(VocabAction::Error(error));
            return;
        }
        let mastered_lemma = if status == "mastered" {
            let _ = db.add_known_word(&lemma, "mastered");
            if let Ok(known) = db.get_known_words() {
                if let Some((_, cached_known)) = DB_READY_COUNTS.write().unwrap().as_mut() {
                    *cached_known = (*cached_known).max(known.len());
                }
            }
            Some(lemma.clone())
        } else {
            None
        };
        match db.vocab_book_list() {
            Ok(entries) => Cx::post_action(VocabAction::Updated {
                entries,
                reviewed_lemma: None,
                mastered_lemma,
                requeue_again: false,
                next_interval_ms: None,
            }),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_review_vocab_fsrs(
    lemma: String,
    rating: readwise_core::vocab::fsrs::FsrsRating,
) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
        let outcome = match db.vocab_book_review_fsrs(&lemma, rating, now_ms) {
            Ok(outcome) => outcome,
            Err(error) => {
                Cx::post_action(VocabAction::Error(error));
                return;
            }
        };
        let mastered_lemma = if outcome.graduated_to_mastered {
            let _ = db.add_known_word(&lemma, "fsrs");
            if let Ok(known) = db.get_known_words() {
                if let Some((_, cached_known)) = DB_READY_COUNTS.write().unwrap().as_mut() {
                    *cached_known = (*cached_known).max(known.len());
                }
            }
            Some(lemma.clone())
        } else {
            if outcome.demoted_to_learning {
                let _ = db.remove_known_word(&lemma);
            }
            None
        };
        match db.vocab_book_list() {
            Ok(entries) => Cx::post_action(VocabAction::Updated {
                entries,
                reviewed_lemma: Some(lemma),
                mastered_lemma,
                requeue_again: rating == readwise_core::vocab::fsrs::FsrsRating::Again,
                next_interval_ms: Some(outcome.interval_ms),
            }),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_save_pronunciation_accent(accent: PronunciationAccent) {
    std::thread::spawn(move || {
        if let Some(db) = DB.get() {
            if let Err(error) = db.set_pronunciation_accent(accent) {
                ::log::error!("{error}");
            }
        }
    });
}

pub(in crate::app) fn spawn_save_vocab_auto_speak(enabled: bool) {
    std::thread::spawn(move || {
        if let Some(db) = DB.get() {
            if let Err(error) = db.set_vocab_auto_speak(enabled) {
                ::log::error!("{error}");
            }
        }
    });
}

pub(in crate::app) fn spawn_remove_vocab(lemma: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.vocab_book_remove(&lemma) {
            Cx::post_action(VocabAction::Error(error));
            return;
        }
        match db.vocab_book_list() {
            Ok(entries) => Cx::post_action(VocabAction::Removed { entries }),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

#[cfg(test)]
mod vocab_filter_tests {
    use super::*;

    fn entry(status: &str, due_at: i64) -> VocabEntry {
        VocabEntry {
            lemma: "example".to_string(),
            word: "example".to_string(),
            gloss: None,
            level: None,
            context_sentence: None,
            book_id: None,
            book_title: None,
            status: status.to_string(),
            review_count: 0,
            fsrs_state: 0,
            fsrs_stability: 0.0,
            fsrs_difficulty: 0.0,
            fsrs_due_at: due_at,
            fsrs_last_review_at: None,
            fsrs_lapses: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn radio_index_selects_the_matching_vocab_status() {
        let now = 1_700_000_000_000;
        let due_learning = entry("learning", 0);
        let future_learning = entry("learning", now + 86_400_000);
        let mastered = entry("mastered", 0);

        assert_eq!(VocabFilter::from_index(0), VocabFilter::All);
        assert_eq!(VocabFilter::from_index(1), VocabFilter::Due);
        assert_eq!(VocabFilter::from_index(2), VocabFilter::Learning);
        assert_eq!(VocabFilter::from_index(3), VocabFilter::Mastered);
        assert!(VocabFilter::Due.accepts(&due_learning, now));
        assert!(!VocabFilter::Due.accepts(&future_learning, now));
        assert!(!VocabFilter::Due.accepts(&mastered, now));
        assert!(VocabFilter::Learning.accepts(&due_learning, now));
        assert!(VocabFilter::Learning.accepts(&future_learning, now));
        assert!(!VocabFilter::Learning.accepts(&mastered, now));
        assert!(VocabFilter::Mastered.accepts(&mastered, now));
        assert!(!VocabFilter::Mastered.accepts(&due_learning, now));
    }

    #[test]
    fn each_filter_projection_advances_revision_and_replaces_entries() {
        let mut projection = ListProjection::default();
        projection.replace(vec![
            entry("learning", 0),
            entry("learning", 0),
            entry("learning", 0),
        ]);
        let learning_revision = projection.revision;
        assert_eq!(projection.entries.len(), 3);

        projection.replace(vec![entry("mastered", 0), entry("mastered", 0)]);
        assert!(projection.revision > learning_revision);
        assert_eq!(projection.entries.len(), 2);
        assert_eq!(
            projection
                .entry_for_item_id(0)
                .map(|entry| entry.status.as_str()),
            Some("mastered")
        );
    }
}
