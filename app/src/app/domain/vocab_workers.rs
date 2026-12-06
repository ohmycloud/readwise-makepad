//! Vocabulary filter/review/mutation workers, reading session lifecycle, all-notes & statistics.

use crate::app::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum VocabFilter {
    #[default]
    All,
    Learning,
    Mastered,
}

impl VocabFilter {
    pub(in crate::app) fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Learning,
            2 => Self::Mastered,
            _ => Self::All,
        }
    }

    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            Self::All => tr("all"),
            Self::Learning => tr("learning"),
            Self::Mastered => tr("mastered"),
        }
    }

    pub(in crate::app) fn accepts(self, entry: &VocabEntry) -> bool {
        match self {
            Self::All => true,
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
        message: String,
        reviewed_lemma: Option<String>,
        mastered_lemma: Option<String>,
    },
    Removed {
        entries: Vec<VocabEntry>,
        message: String,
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
    let english = app_language() == AppLanguage::English;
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
                message: if status == "mastered" {
                    if english {
                        format!("{lemma} marked as mastered")
                    } else {
                        format!("{lemma} 已标为掌握")
                    }
                } else if english {
                    format!("{lemma} moved back to Learning")
                } else {
                    format!("{lemma} 已回到学习中")
                },
                reviewed_lemma: None,
                mastered_lemma,
            }),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_review_vocab(lemma: String, status: &'static str) {
    let english = app_language() == AppLanguage::English;
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.vocab_book_review_with_status(&lemma, status) {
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
                message: if status == "mastered" {
                    if english {
                        format!("{lemma}: Got it ✓")
                    } else {
                        format!("{lemma}：这次认识 ✓")
                    }
                } else if english {
                    format!("{lemma}: Keep learning")
                } else {
                    format!("{lemma}：继续学习")
                },
                reviewed_lemma: Some(lemma),
                mastered_lemma,
            }),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_remove_vocab(lemma: String) {
    let english = app_language() == AppLanguage::English;
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.vocab_book_remove(&lemma) {
            Cx::post_action(VocabAction::Error(error));
            return;
        }
        match db.vocab_book_list() {
            Ok(entries) => Cx::post_action(VocabAction::Removed {
                entries,
                message: if english {
                    format!("Removed {lemma} from Vocabulary")
                } else {
                    format!("已从生词本移除 {lemma}")
                },
            }),
            Err(error) => Cx::post_action(VocabAction::Error(error)),
        }
    });
}

#[cfg(test)]
mod vocab_filter_tests {
    use super::*;

    fn entry(status: &str) -> VocabEntry {
        VocabEntry {
            lemma: "example".to_string(),
            word: "example".to_string(),
            gloss: None,
            level: None,
            context_sentence: None,
            book_id: None,
            status: status.to_string(),
            review_count: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn radio_index_selects_the_matching_vocab_status() {
        let learning = entry("learning");
        let mastered = entry("mastered");

        assert_eq!(VocabFilter::from_index(0), VocabFilter::All);
        assert_eq!(VocabFilter::from_index(1), VocabFilter::Learning);
        assert_eq!(VocabFilter::from_index(2), VocabFilter::Mastered);
        assert!(VocabFilter::Learning.accepts(&learning));
        assert!(!VocabFilter::Learning.accepts(&mastered));
        assert!(VocabFilter::Mastered.accepts(&mastered));
        assert!(!VocabFilter::Mastered.accepts(&learning));
    }

    #[test]
    fn each_filter_projection_advances_revision_and_replaces_entries() {
        let mut projection = ListProjection::default();
        projection.replace(vec![
            entry("learning"),
            entry("learning"),
            entry("learning"),
        ]);
        let learning_revision = projection.revision;
        assert_eq!(projection.entries.len(), 3);

        projection.replace(vec![entry("mastered"), entry("mastered")]);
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
