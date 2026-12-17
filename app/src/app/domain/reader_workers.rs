//! Reader background workers & typed action messages (open book, gloss/card, highlights,
//! notes, bookmarks, full-book search, background pagination, and TTS).

use crate::app::*;

/// 释义卡片操作结果（后台 → UI）。
#[derive(Debug)]
pub(in crate::app) enum CardAction {
    VocabAdded(bool),
    MarkKnownSaved {
        lemma: String,
        known_count: Option<usize>,
    },
    MarkKnownFailed {
        lemma: String,
        book_id: Option<String>,
        error: String,
    },
}

pub(in crate::app) fn spawn_add_vocab(
    lemma: String,
    word: String,
    gloss: String,
    book_id: Option<String>,
    context_sentence: Option<String>,
) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        let level = readwise_core::vocab::lemma::word_level(&word);
        let gloss = if gloss.trim().is_empty() {
            db.get_word_glosses(std::slice::from_ref(&lemma))
                .ok()
                .and_then(|items| items.into_iter().next())
                .map(|item| item.gloss)
                .filter(|value| !value.trim().is_empty())
        } else {
            Some(gloss)
        };
        let context_sentence = context_sentence
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let input = readwise_core::vocab::models::VocabBookAddInput {
            lemma,
            word,
            gloss,
            level: Some(level),
            context_sentence,
            book_id,
        };
        match db.vocab_book_add(&input) {
            Ok(added) => Cx::post_action(CardAction::VocabAdded(added)),
            Err(e) => ::log::error!("加入生词本失败: {}", e),
        }
    });
}

pub(in crate::app) fn spawn_mark_known(lemma: String, book_id: Option<String>) {
    std::thread::spawn(move || {
        let result = DB
            .get()
            .ok_or_else(|| "数据库尚未就绪".to_string())
            .and_then(|db| {
                db.add_known_word(&lemma, "marked")?;
                // Keep vocab_book status consistent when a learning word is marked known in reader.
                let _ = db.vocab_book_set_status(&lemma, "mastered");
                let known_count = match db.get_known_words() {
                    Ok(words) => Some(words.len()),
                    Err(error) => {
                        ::log::error!("刷新已认识单词数量失败: {}", error);
                        None
                    }
                };
                Ok(known_count)
            });
        match result {
            Ok(known_count) => Cx::post_action(CardAction::MarkKnownSaved { lemma, known_count }),
            Err(error) => {
                ::log::error!("标记已认识失败: {}", error);
                Cx::post_action(CardAction::MarkKnownFailed {
                    lemma,
                    book_id,
                    error,
                });
            }
        }
    });
}

/// 选区状态事件（ChapterList → App）。
#[derive(Debug)]
pub(in crate::app) enum SelAction {
    Show { anchor: Option<DVec2> },
    Hide,
}

/// 笔记后台操作结果。
#[derive(Debug)]
pub(in crate::app) enum NoteAction {
    Refreshed {
        book_id: String,
        notes: Vec<readwise_core::notes::models::Note>,
        message: Option<String>,
        finish_composer: bool,
    },
    Error(String),
}

pub(in crate::app) fn spawn_load_notes(book_id: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        match db.get_notes_by_book(&book_id) {
            Ok(notes) => Cx::post_action(NoteAction::Refreshed {
                book_id,
                notes,
                message: None,
                finish_composer: false,
            }),
            Err(e) => Cx::post_action(NoteAction::Error(e)),
        }
    });
}

pub(in crate::app) const NOTE_EXTRA_SEPARATOR: &str = "\n\n[readwise-note-extra]\n\n";

pub(in crate::app) fn format_note_content(quote: &str, extra: &str) -> String {
    let quote = quote.trim();
    let extra = extra.trim();
    match (quote.is_empty(), extra.is_empty()) {
        (true, true) => String::new(),
        (false, true) => quote.to_string(),
        (true, false) => extra.to_string(),
        (false, false) => format!("{quote}{NOTE_EXTRA_SEPARATOR}{extra}"),
    }
}

pub(in crate::app) fn split_note_content(content: &str) -> (&str, &str) {
    content
        .split_once(NOTE_EXTRA_SEPARATOR)
        .map(|(quote, extra)| (quote.trim(), extra.trim()))
        .unwrap_or((content.trim(), ""))
}

pub(in crate::app) fn spawn_create_note(item: ShelfItem, quote: String, extra: String) {
    let english = app_language() == AppLanguage::English;
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        let content = format_note_content(&quote, &extra);
        if let Err(e) = db.create_note(&item.id, &item.title, &item.author, &content) {
            Cx::post_action(NoteAction::Error(e));
            return;
        }
        match db.get_notes_by_book(&item.id) {
            Ok(notes) => Cx::post_action(NoteAction::Refreshed {
                book_id: item.id,
                notes,
                message: Some(if english {
                    "Note saved ✓".to_string()
                } else {
                    "笔记已保存 ✓".to_string()
                }),
                finish_composer: true,
            }),
            Err(e) => Cx::post_action(NoteAction::Error(e)),
        }
    });
}

pub(in crate::app) fn spawn_update_note(book_id: String, note_id: String, content: String) {
    let english = app_language() == AppLanguage::English;
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(e) = db.update_note(&note_id, &content) {
            Cx::post_action(NoteAction::Error(e));
            return;
        }
        match db.get_notes_by_book(&book_id) {
            Ok(notes) => Cx::post_action(NoteAction::Refreshed {
                book_id,
                notes,
                message: Some(if english {
                    "Note updated ✓".to_string()
                } else {
                    "笔记已更新 ✓".to_string()
                }),
                finish_composer: false,
            }),
            Err(e) => Cx::post_action(NoteAction::Error(e)),
        }
    });
}

pub(in crate::app) fn spawn_delete_note(book_id: String, note_id: String) {
    let english = app_language() == AppLanguage::English;
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(e) = db.delete_note(&note_id) {
            Cx::post_action(NoteAction::Error(e));
            return;
        }
        match db.get_notes_by_book(&book_id) {
            Ok(notes) => Cx::post_action(NoteAction::Refreshed {
                book_id,
                notes,
                message: Some(if english {
                    "Note deleted".to_string()
                } else {
                    "笔记已删除".to_string()
                }),
                finish_composer: false,
            }),
            Err(e) => Cx::post_action(NoteAction::Error(e)),
        }
    });
}

/// 高亮保存结果。
#[derive(Debug)]
pub(in crate::app) enum HlAction {
    Applied {
        book_id: String,
        chapter: usize,
        range: TextRange,
        highlights: Vec<readwise_core::books::Highlight>,
    },
    Saved {
        book_id: String,
        highlight: readwise_core::books::Highlight,
        chapter: usize,
    },
    Deleted {
        book_id: String,
        chapter: usize,
        ids: Vec<String>,
    },
    DeleteFailed {
        book_id: String,
        chapter: usize,
        removed: Vec<(usize, readwise_core::books::Highlight)>,
        error: String,
    },
    Error(String),
}

pub(in crate::app) fn spawn_apply_highlight(
    book_id: String,
    chapter: usize,
    range: TextRange,
    slot: usize,
) {
    let color =
        crate::mark_span::HL_COLOR_NAMES[slot.min(crate::mark_span::HL_COLOR_NAMES.len() - 1)];
    std::thread::spawn(move || {
        let ((sb, sc), (eb, ec)) = range;
        let result = DB
            .get()
            .ok_or_else(|| "数据库尚未就绪".to_owned())
            .and_then(|db| db.apply_highlight(&book_id, chapter, (sb, sc, eb, ec), color));
        match result {
            Ok(highlights) => Cx::post_action(HlAction::Applied {
                book_id,
                chapter,
                range,
                highlights,
            }),
            Err(error) => Cx::post_action(HlAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_add_highlight(book_id: String, chapter: usize, range: TextRange) {
    let color = crate::mark_span::active_hl_color_name();
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        let ((sb, sc), (eb, ec)) = range;
        match db.add_highlight(&book_id, chapter, (sb, sc, eb, ec), &color) {
            Ok(id) => {
                let hl = readwise_core::books::Highlight {
                    id,
                    start_block: sb,
                    start_char: sc,
                    end_block: eb,
                    end_char: ec,
                    color,
                };
                Cx::post_action(HlAction::Saved {
                    book_id,
                    highlight: hl,
                    chapter,
                });
            }
            Err(e) => Cx::post_action(HlAction::Error(e)),
        }
    });
}

pub(in crate::app) fn spawn_delete_highlights(
    book_id: String,
    chapter: usize,
    ids: Vec<String>,
    removed: Vec<(usize, readwise_core::books::Highlight)>,
) {
    std::thread::spawn(move || {
        let result = DB
            .get()
            .ok_or_else(|| "数据库尚未就绪".to_string())
            .and_then(|db| db.delete_highlights(&book_id, &ids));
        match result {
            Ok(_) => Cx::post_action(HlAction::Deleted {
                book_id,
                chapter,
                ids,
            }),
            Err(error) => Cx::post_action(HlAction::DeleteFailed {
                book_id,
                chapter,
                removed,
                error,
            }),
        }
    });
}

/// 打开书的结果（后台 → UI）。
#[derive(Debug)]
pub(in crate::app) enum ReaderAction {
    Opened {
        request_id: u64,
        // Publish on the UI thread together with its paragraphs/resume point,
        // never expose a new book paired with the previous book's widgets.
        book: Mutex<Option<OpenBook>>,
        resume: ReaderLocation,
        bookmarks: Vec<readwise_core::books::Bookmark>,
        gloss_count: usize,
        parse_ms: u128,
        prepare_ms: u128,
        initial_gloss_ms: u128,
    },
    OpenError {
        request_id: u64,
        error: String,
    },
}

impl ReaderAction {
    pub(in crate::app) fn take_opened_book(
        &self,
        current_request_id: u64,
        requested_id: Option<&str>,
    ) -> Option<OpenBook> {
        let Self::Opened {
            request_id, book, ..
        } = self
        else {
            return None;
        };
        if *request_id != current_request_id {
            return None;
        }
        let mut book = book.lock().unwrap();
        if book
            .as_ref()
            .is_none_or(|book| requested_id != Some(book.id.as_str()))
        {
            return None;
        }
        book.take()
    }
}

#[derive(Debug)]
pub(in crate::app) enum BookmarkAction {
    Updated {
        book_id: String,
        bookmarks: Vec<readwise_core::books::Bookmark>,
    },
    Error {
        book_id: String,
        error: String,
    },
}

#[derive(Debug)]
pub(in crate::app) enum ReaderSearchAction {
    Results {
        book_id: String,
        query: String,
        hits: Vec<ReaderSearchHit>,
    },
}

pub(in crate::app) fn centered_search_excerpt(
    plain: &str,
    needle_lower: &str,
    max_chars: usize,
) -> String {
    let compact = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let compact_chars: Vec<char> = compact.chars().collect();
    if compact_chars.len() <= max_chars {
        return compact;
    }
    let lower = compact.to_lowercase();
    let match_char = lower
        .find(needle_lower)
        .map(|byte_idx| lower[..byte_idx].chars().count())
        .unwrap_or(0);
    let half = max_chars / 3;
    let start = match_char.saturating_sub(half);
    let end = (start + max_chars).min(compact_chars.len());
    let start = end.saturating_sub(max_chars);
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(&compact_chars[start..end]);
    if end < compact_chars.len() {
        out.push('…');
    }
    out
}

pub(in crate::app) fn spawn_reader_search(book_id: String, query: String) {
    std::thread::spawn(move || {
        let chapters = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .filter(|book| book.id == book_id)
            .map(|book| book.chapters.clone());
        let mut hits = Vec::new();
        if let Some(chapters) = chapters {
            let needle = query.trim().to_lowercase();
            if !needle.is_empty() {
                for (chapter, html) in chapters.iter().enumerate() {
                    for (block, fragment) in readwise_core::books::epub_meta::split_blocks(html)
                        .iter()
                        .enumerate()
                    {
                        let plain = readwise_core::vocab::annotate::rendered_text(fragment);
                        if plain.to_lowercase().contains(&needle) {
                            hits.push(ReaderSearchHit {
                                chapter,
                                block,
                                excerpt: centered_search_excerpt(&plain, &needle, 120),
                            });
                            if hits.len() >= 100 {
                                break;
                            }
                        }
                    }
                    if hits.len() >= 100 {
                        break;
                    }
                }
            }
        }
        Cx::post_action(ReaderSearchAction::Results {
            book_id,
            query,
            hits,
        });
    });
}

pub(in crate::app) fn spawn_bookmark_change(
    book_id: String,
    remove_id: Option<String>,
    location: String,
    label: String,
) {
    std::thread::spawn(move || {
        let result = DB
            .get()
            .ok_or_else(|| "数据库尚未就绪".to_string())
            .and_then(|db| {
                if let Some(id) = remove_id {
                    db.delete_bookmark(&book_id, &id)?;
                } else {
                    db.add_bookmark(&book_id, &location, &label)?;
                }
                db.get_bookmarks(&book_id)
            });
        match result {
            Ok(bookmarks) => Cx::post_action(BookmarkAction::Updated { book_id, bookmarks }),
            Err(error) => Cx::post_action(BookmarkAction::Error { book_id, error }),
        }
    });
}

#[derive(Debug)]
pub(in crate::app) enum ReaderPaginationAction {
    Ready {
        book_id: String,
        content: Arc<crate::reader_book_pages::BookContent>,
    },
}

pub(in crate::app) fn pagination_chapter_chunks(
    html: &str,
    cached: Option<Vec<String>>,
    gloss_enabled: bool,
    glosses: &HashMap<String, String>,
    known_words: &HashSet<String>,
) -> Vec<String> {
    if let Some(cached) = cached.filter(|_| gloss_enabled) {
        return cached;
    }
    let html = if gloss_enabled && !glosses.is_empty() {
        use readwise_core::vocab::annotate::{annotate_html, flatten_lists};
        annotate_html(&flatten_lists(html), glosses, known_words)
    } else {
        html.to_string()
    };
    readwise_core::books::epub_meta::split_blocks(&html)
}

/// Prepare the same chapter HTML used by the reader off the rendering thread.
/// Glyph layout is then measured incrementally with the display renderer.
pub(in crate::app) fn spawn_build_reader_pagination(book_id: String, content_key: u64) {
    std::thread::spawn(move || {
        let (chapter_count, glosses, known_words) = {
            let guard = CURRENT_BOOK.read().unwrap();
            let Some(book) = guard.as_ref().filter(|book| book.id == book_id) else {
                return;
            };
            (
                book.chapters.len(),
                book.glosses.clone(),
                book.known_words.clone(),
            )
        };
        let gloss_enabled = *GLOSS_ENABLED.read().unwrap();
        let mut chapters = Vec::with_capacity(chapter_count);
        for chapter in 0..chapter_count {
            if reader_book_content_key().is_none_or(|(_, key, _)| key != content_key) {
                return;
            }
            let (html, cached) = {
                let guard = CURRENT_BOOK.read().unwrap();
                let Some(book) = guard.as_ref().filter(|book| book.id == book_id) else {
                    return;
                };
                let Some(html) = book.chapters.get(chapter) else {
                    return;
                };
                (html.clone(), book.glossed_chapter_chunks[chapter].clone())
            };
            let mut paragraphs =
                pagination_chapter_chunks(&html, cached, gloss_enabled, &glosses, &known_words);
            if paragraphs.is_empty() {
                paragraphs.push(String::new());
            }
            let codes = paragraphs
                .iter()
                .map(|html| readwise_core::books::epub_meta::code_block_text(html))
                .collect();
            chapters.push(crate::reader_book_pages::ChapterContent { paragraphs, codes });
        }
        Cx::post_action(ReaderPaginationAction::Ready {
            book_id,
            content: Arc::new(crate::reader_book_pages::BookContent {
                key: content_key,
                chapters,
            }),
        });
    });
}

pub(in crate::app) fn selected_single_word(text: &str) -> Option<String> {
    let word = text.trim().trim_matches(|c: char| {
        !c.is_ascii_alphabetic() && c != '\'' && c != '\u{2019}' && c != '-'
    });
    (!word.is_empty()
        && word.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && word
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == '\'' || c == '\u{2019}' || c == '-'))
    .then(|| word.to_string())
}

pub(in crate::app) fn percent_encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(in crate::app) static ACTIVE_TTS_CHILD: LazyLock<Mutex<Option<std::process::Child>>> =
    LazyLock::new(|| Mutex::new(None));

#[cfg(target_os = "macos")]
static MACOS_INSTALLED_VOICES: OnceLock<std::collections::HashSet<String>> = OnceLock::new();

#[cfg(target_os = "macos")]
fn macos_installed_voices() -> &'static std::collections::HashSet<String> {
    MACOS_INSTALLED_VOICES.get_or_init(|| {
        let mut voices = std::collections::HashSet::new();
        if let Ok(output) = std::process::Command::new("say").args(["-v", "?"]).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if let Some(name) = line.split_whitespace().next() {
                    voices.insert(name.to_string());
                }
            }
        }
        voices
    })
}

#[cfg(target_os = "macos")]
fn pick_macos_voice(text: &str, accent: PronunciationAccent) -> Option<&'static str> {
    let installed = macos_installed_voices();
    let candidates: &[&str] = if text_contains_cjk(text) {
        &["Tingting", "Meijia", "Sinji"]
    } else {
        match accent {
            PronunciationAccent::Us => {
                &["Samantha", "Ava", "Allison", "Alex", "Nicky", "Aaron", "Victoria", "Fred"]
            }
            PronunciationAccent::Uk => {
                &["Daniel", "Serena", "Kate", "Martha", "Arthur", "Oliver", "Karen"]
            }
        }
    };
    candidates
        .iter()
        .copied()
        .find(|voice| installed.contains(*voice))
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
fn text_contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF
        )
    })
}

fn sanitize_tts_text(text: &str) -> String {
    text.replace(['【', '】'], "").trim().to_string()
}

pub(in crate::app) fn speak_text(text: String) {
    let accent = *PRONUNCIATION_ACCENT.read().unwrap();
    speak_text_with_accent(text, accent);
}

pub(in crate::app) fn speak_text_with_accent(text: String, accent: PronunciationAccent) {
    let cleaned = sanitize_tts_text(&text);
    if cleaned.is_empty() {
        return;
    }
    #[cfg(target_os = "ios")]
    {
        crate::ios_tts::speak_text_with_locale(cleaned, accent.as_str());
        return;
    }
    #[cfg(target_os = "android")]
    {
        let locale = accent.as_str();
        std::thread::spawn(move || {
            crate::android_tts::speak_text_with_locale(&cleaned, locale);
        });
        return;
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    std::thread::spawn(move || {
        if let Ok(mut guard) = ACTIVE_TTS_CHILD.lock() {
            if let Some(mut prev) = guard.take() {
                let _ = prev.kill();
                let _ = prev.wait();
            }
        }
        let is_cjk = text_contains_cjk(&cleaned);
        let single_word = !cleaned.contains(char::is_whitespace);
        #[cfg(target_os = "macos")]
        let spawned = {
            let mut cmd = std::process::Command::new("say");
            if let Some(voice) = pick_macos_voice(&cleaned, accent) {
                cmd.args(["-v", voice]);
            }
            if !is_cjk {
                cmd.args(["-r", if single_word { "165" } else { "178" }]);
            }
            cmd.arg("--").arg(&cleaned).spawn()
        };
        #[cfg(target_os = "windows")]
        let spawned = {
            let locale = if is_cjk { "zh-CN" } else { accent.as_str() };
            let rate = if !is_cjk && single_word { "-1" } else { "0" };
            std::process::Command::new("PowerShell")
                .args([
                    "-NoProfile",
                    "-Command",
                    "Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; try { $s.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet, [System.Speech.Synthesis.VoiceAge]::NotSet, 0, [System.Globalization.CultureInfo]::new($args[1])) } catch {}; $s.Rate=[int]$args[2]; $s.Speak($args[0])",
                    "--",
                    &cleaned,
                    locale,
                    rate,
                ])
                .spawn()
        };
        #[cfg(target_os = "linux")]
        let spawned = {
            let spd_lang = if is_cjk { "zh" } else { accent.as_str() };
            let espeak_voice = if is_cjk {
                "zh"
            } else if accent == PronunciationAccent::Uk {
                "en-gb"
            } else {
                "en-us"
            };
            std::process::Command::new("spd-say")
                .args(["-l", spd_lang, "--", &cleaned])
                .spawn()
                .or_else(|_| {
                    std::process::Command::new("espeak-ng")
                        .args(["-v", espeak_voice, "--", &cleaned])
                        .spawn()
                })
                .or_else(|_| {
                    std::process::Command::new("espeak")
                        .args(["-v", espeak_voice, "--", &cleaned])
                        .spawn()
                })
        };
        match spawned {
            Ok(child) => {
                if let Ok(mut guard) = ACTIVE_TTS_CHILD.lock() {
                    *guard = Some(child);
                }
            }
            Err(error) => ::log::error!("发音失败: {}", error),
        }
    });
    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        target_os = "linux",
        target_os = "ios",
        target_os = "android"
    )))]
    {
        let _ = (&cleaned, accent);
        ::log::info!("当前平台暂不支持系统发音");
    }
}

/// Only an explicit book open retires the previous document. Annotation-only
/// changes must keep their existing paragraphs, geometry and page history.
pub(in crate::app) fn begin_open_book_request(item: ShelfItem) -> u64 {
    let request_id = OPEN_BOOK_REQUEST_ID.fetch_add(1, Ordering::AcqRel) + 1;
    *CURRENT_ITEM.write().unwrap() = Some(item);
    *CURRENT_BOOK.write().unwrap() = None;
    *READER_OPEN_ERROR.write().unwrap() = None;
    replace_paragraphs(Vec::new());
    CURRENT_CHAPTER.store(0, Ordering::Relaxed);
    CURRENT_READER_BLOCK.store(0, Ordering::Relaxed);
    CURRENT_READER_SCROLL_BITS.store(0.0_f64.to_bits(), Ordering::Relaxed);
    CURRENT_READER_SOURCE.store(usize::MAX, Ordering::Relaxed);
    request_id
}

/// 后台加载整本书章节 + 恢复进度；结果由 UI 原子投影。
pub(in crate::app) fn spawn_open_book(item: ShelfItem, request_id: u64) {
    reader_prepare::request(item, request_id);
}

pub(in crate::app) fn prepare_open_book(
    item: ShelfItem,
    request_id: u64,
) -> Result<reader_prepare::Prepared, String> {
    let source_key = reader_prepare::Key::capture(&item);
    let open_started = std::time::Instant::now();
    let loaded = DB
        .get()
        .ok_or_else(|| "数据库尚未就绪".to_string())?
        .load_book_chapters(&item.id, std::path::Path::new(&item.file_path))?;
    let mut chapters = Vec::with_capacity(loaded.chapters.len());
    let mut chapter_paths = Vec::with_capacity(loaded.chapters.len());
    let mut figure_targets = Vec::with_capacity(loaded.chapters.len());
    for info in loaded.chapters {
        chapter_paths.push(info.source_path);
        figure_targets.push(info.figure_targets);
        chapters.push(info.html);
    }
    let parse_ms = open_started.elapsed().as_millis();
    let total = chapters.len();
    let mut auxiliary_ready = true;
    let resume = DB
        .get()
        .and_then(|db| {
            db.get_status(&item.id)
                .inspect_err(|_| auxiliary_ready = false)
                .ok()
                .flatten()
        })
        .map(|status| ReaderLocation::decode(&status.location, total))
        .unwrap_or_default();
    let highlights = DB
        .get()
        .and_then(|db| {
            db.get_highlights_by_chapter(&item.id)
                .inspect_err(|_| auxiliary_ready = false)
                .ok()
        })
        .unwrap_or_default();
    let bookmarks = DB
        .get()
        .and_then(|db| {
            db.get_bookmarks(&item.id)
                .inspect_err(|_| auxiliary_ready = false)
                .ok()
        })
        .unwrap_or_default();
    let (lexicon, known_words) = DB
        .get()
        .and_then(|db| {
            db.gloss_context(Some(&item.id))
                .inspect_err(|_| auxiliary_ready = false)
                .ok()
        })
        .unwrap_or_default();
    if request_id != 0 && OPEN_BOOK_REQUEST_ID.load(Ordering::Acquire) != request_id {
        return Err("Open request superseded".into());
    }
    let english_level = *ENGLISH_LEVEL.read().unwrap();
    let domain = readwise_core::vocab::dictionary::detect_dominant_domain(
        chapters.iter().map(String::as_str),
    );
    let glosses = lexicon.select_for_domain(english_level, domain);
    let mut math = crate::reader_math::BookMath::new(&item.file_path, &item.id, request_id);
    if let Some(raw) = chapters.get(resume.chapter) {
        math.prepare_initial(resume.chapter, raw);
    }
    let mut book = OpenBook {
        id: item.id.clone(),
        source_key: None,
        math,
        title: item.title.clone(),
        glossed_chapter_chunks: vec![None; chapters.len()],
        chapters,
        chapter_paths,
        figure_targets,
        toc: loaded.toc,
        glosses,
        lexicon,
        english_level,
        domain,
        known_words,
        highlights,
    };
    let gloss_started = std::time::Instant::now();
    if *GLOSS_ENABLED.read().unwrap() {
        let _ = book.chapter_chunks(resume.chapter, true);
    }
    let initial_gloss_ms = gloss_started.elapsed().as_millis();
    book.source_key = source_key
        .filter(|key| auxiliary_ready && Some(key) == reader_prepare::Key::capture(&item).as_ref());
    Ok(reader_prepare::Prepared {
        book,
        resume,
        bookmarks,
        parse_ms,
        prepare_ms: open_started.elapsed().as_millis(),
        initial_gloss_ms,
    })
}

/// 章节 → PortalList 块。永久高亮只保留数据库坐标，由 ChapterList 在正文
/// 排版完成后覆盖绘制，绝不向 HTML 注入 `<mark>` 或改变行内 run。
pub(in crate::app) fn build_chapter_chunks(book: &mut OpenBook, idx: usize) -> Option<Vec<String>> {
    book.chapter_chunks(idx, *GLOSS_ENABLED.read().unwrap())
}

pub(in crate::app) fn overlapping_highlight_ids(
    highlights: &[readwise_core::books::Highlight],
    range: TextRange,
) -> Vec<String> {
    let (selection_start, selection_end) = range;
    highlights
        .iter()
        .filter(|highlight| {
            let highlight_start = (highlight.start_block, highlight.start_char);
            let highlight_end = (highlight.end_block, highlight.end_char);
            highlight_start < selection_end && selection_start < highlight_end
        })
        .map(|highlight| highlight.id.clone())
        .collect()
}

#[cfg(test)]
mod note_content_tests {
    use super::{format_note_content, split_note_content, NOTE_EXTRA_SEPARATOR};

    #[test]
    fn note_content_keeps_quote_separate_from_editable_body() {
        let content = format_note_content("  原文第一段\n原文第二段  ", "  我的理解  ");
        assert_eq!(
            content,
            format!("原文第一段\n原文第二段{NOTE_EXTRA_SEPARATOR}我的理解")
        );
        assert_eq!(
            split_note_content(&content),
            ("原文第一段\n原文第二段", "我的理解")
        );
    }

    #[test]
    fn legacy_note_content_is_shown_as_one_complete_quote() {
        assert_eq!(
            split_note_content("  旧笔记\n仍是完整引用  "),
            ("旧笔记\n仍是完整引用", "")
        );
    }
}

#[cfg(test)]
mod highlight_overlap_tests {
    use super::*;

    fn highlight(id: &str, start: TextPoint, end: TextPoint) -> readwise_core::books::Highlight {
        readwise_core::books::Highlight {
            id: id.to_string(),
            start_block: start.0,
            start_char: start.1,
            end_block: end.0,
            end_char: end.1,
            color: "yellow".to_string(),
        }
    }

    #[test]
    fn selection_deletes_every_intersecting_highlight_but_not_touching_neighbors() {
        let highlights = vec![
            highlight("before", (2, 0), (2, 4)),
            highlight("first", (2, 4), (2, 12)),
            highlight("cross", (2, 10), (3, 8)),
            highlight("after", (3, 8), (3, 20)),
        ];
        assert_eq!(
            overlapping_highlight_ids(&highlights, ((2, 6), (3, 8))),
            vec!["first".to_string(), "cross".to_string()]
        );
        assert!(overlapping_highlight_ids(&highlights, ((4, 0), (4, 3))).is_empty());
    }

    #[test]
    fn highlight_projects_across_blocks_without_exceeding_visible_text() {
        let highlight = highlight("cross", (2, 4), (4, 18));
        assert_eq!(highlight_range_in_block(&highlight, 1, 20), None);
        assert_eq!(highlight_range_in_block(&highlight, 2, 20), Some((4, 20)));
        assert_eq!(highlight_range_in_block(&highlight, 3, 12), Some((0, 12)));
        assert_eq!(highlight_range_in_block(&highlight, 4, 10), Some((0, 10)));
        assert_eq!(highlight_range_in_block(&highlight, 5, 20), None);
    }

    #[test]
    fn failed_delete_restores_only_removed_highlights_in_original_order() {
        let mut book = OpenBook {
            id: "book".into(),
            source_key: None,
            math: Default::default(),
            title: String::new(),
            chapters: Vec::new(),
            chapter_paths: Vec::new(),
            figure_targets: Vec::new(),
            glossed_chapter_chunks: Vec::new(),
            glosses: HashMap::new(),
            lexicon: Default::default(),
            english_level: EnglishLevel::A1,
            domain: None,
            known_words: HashSet::new(),
            toc: Vec::new(),
            highlights: HashMap::from([(
                2,
                vec![
                    highlight("first", (0, 0), (0, 1)),
                    highlight("second", (0, 1), (0, 2)),
                    highlight("third", (0, 2), (0, 3)),
                ],
            )]),
        };
        let ids = vec!["first".to_string(), "third".to_string()];
        let removed = book.take_highlights(2, &ids);
        let remaining = book.highlights.get(&2).unwrap();
        assert_eq!(
            remaining
                .iter()
                .map(|hl| hl.id.as_str())
                .collect::<Vec<_>>(),
            vec!["second"]
        );
        assert!(book.restore_highlights(2, &removed));
        assert!(!book.restore_highlights(2, &removed));
        assert_eq!(
            book.highlights
                .get(&2)
                .unwrap()
                .iter()
                .map(|hl| hl.id.as_str())
                .collect::<Vec<_>>(),
            vec!["first", "second", "third"]
        );
    }
}
