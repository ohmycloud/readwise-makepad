//! Bounded blocking bridge to the existing Db facade (which owns a Tokio runtime).
//! Never call its block_on methods on Topcoat's asynchronous request threads.
use crate::{
    content::{self, BookContent},
    settings::Preferences,
};
use readwise_core::{
    Db,
    books::{epub_meta::TocEntry, models::BookShelfItem},
    settings::EnglishLevel,
    vocab::{lemma::lemmatize, models::VocabBookAddInput},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    ops::Deref,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::Semaphore;

pub const MAX_UPLOAD: usize = 200 * 1024 * 1024;
const CACHE_BYTES: usize = 64 * 1024 * 1024;
const CACHE_BOOKS: usize = 8;
const PDF_SESSION_LIMIT: usize = 2;
const GLOSSES_CACHE_LIMIT: usize = 16;

#[cfg(test)]
#[path = "pdf_session_tests.rs"]
mod pdf_session_tests;

#[derive(Clone)]
pub struct State {
    inner: Arc<Mutex<Library>>,
    jobs: Arc<Semaphore>,
    pub data_dir: PathBuf,
    pub allowed_hosts: Vec<String>,
    pub storage: sqlx::SqlitePool,
    pub ai_jobs: Arc<Semaphore>,
    _directory_lock: Arc<std::fs::File>,
}

type GlossCacheKey = (String, String, Option<&'static str>);
type GlossMap = Arc<HashMap<String, String>>;

pub struct Library {
    pub db: BlockingDb,
    cache: VecDeque<(String, Arc<BookContent>)>,
    math_cache: VecDeque<(String, usize, Arc<crate::math::MathPage>)>,
    // Retain parser/font caches across page-cache evictions, but bound the
    // number of open documents. These are released on deletion/server shutdown.
    pdf_sessions: VecDeque<(String, readwise_math::PdfSession)>,
    glosses_cache: VecDeque<(GlossCacheKey, GlossMap)>,
}

/// A native runtime must also be destroyed outside an async runtime context.
/// This matters on graceful server shutdown and in request-level tests.
pub struct BlockingDb(Option<Db>);

impl Deref for BlockingDb {
    type Target = Db;
    fn deref(&self) -> &Db {
        self.0.as_ref().unwrap()
    }
}

impl Drop for BlockingDb {
    fn drop(&mut self) {
        if let Some(db) = self.0.take() {
            if tokio::runtime::Handle::try_current().is_ok() {
                let _ = std::thread::spawn(move || drop(db)).join();
            } else {
                drop(db);
            }
        }
    }
}

pub struct PdfChapterNav {
    pub index: usize,
    pub total: usize,
    /// `None` for leading front-matter pages before the first outline entry.
    pub title: Option<String>,
    pub start_page: usize,
    pub end_page: usize,
    pub prev_chapter_page: Option<usize>,
    pub next_chapter_page: Option<usize>,
}

pub struct ReaderPage {
    pub book: BookShelfItem,
    pub title: String,
    pub chapter: usize,
    pub prev_chapter: Option<usize>,
    pub next_chapter: Option<usize>,
    pub total: usize,
    pub is_pdf: bool,
    pub pdf_chapter: Option<PdfChapterNav>,
    pub blocks: Vec<String>,
    pub toc: Vec<(String, usize, usize, Option<String>)>,
    pub preferences: Preferences,
    pub resume: Location,
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
pub struct Location {
    pub chapter: usize,
    pub block: usize,
    pub offset: usize,
}

impl Location {
    pub fn encode(self) -> String {
        // Web DOM text coordinates are intentionally not native TextFlow v3.
        format!("web:v1:{}:{}:{}", self.chapter, self.block, self.offset)
    }

    pub fn decode(value: &str) -> Self {
        let Some(value) = value.strip_prefix("web:v1:") else {
            return Self::default();
        };
        let fields: Vec<_> = value.split(':').collect();
        if fields.len() != 3 {
            return Self::default();
        }
        match (fields[0].parse(), fields[1].parse(), fields[2].parse()) {
            (Ok(chapter), Ok(block), Ok(offset)) => Self {
                chapter,
                block,
                offset,
            },
            _ => Self::default(),
        }
    }
}

impl State {
    pub async fn open(data_dir: PathBuf, allowed_hosts: Vec<String>) -> topcoat::Result<Self> {
        let path = data_dir.clone();
        let (db, directory_lock) = tokio::task::spawn_blocking(move || -> Result<_, String> {
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            let lock = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path.join("web-server.lock"))
                .map_err(|e| e.to_string())?;
            lock.try_lock()
                .map_err(|_| "该 Web 数据目录已有服务在使用".to_owned())?;
            let uploads = path.join("uploads");
            std::fs::create_dir_all(&uploads).map_err(|e| e.to_string())?;
            // With the directory lock held, these cannot belong to a live
            // receiver. Recover only our own abandoned temporary uploads.
            for entry in std::fs::read_dir(&uploads).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if !entry.file_name().to_string_lossy().starts_with("readwise-") {
                    continue;
                }
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                if kind.is_dir() {
                    std::fs::remove_dir_all(entry.path()).map_err(|e| e.to_string())?;
                } else if kind.is_file()
                    && readwise_core::books::supported_format(&entry.path()).is_some()
                {
                    std::fs::remove_file(entry.path()).map_err(|e| e.to_string())?;
                }
            }
            Ok((Db::open_in(path)?, Arc::new(lock)))
        })
        .await?
        .map_err(topcoat::Error::msg)?;
        let storage = crate::reading::open_storage(&data_dir).await?;
        Ok(Self {
            storage,
            ai_jobs: Arc::new(Semaphore::new(2)),
            inner: Arc::new(Mutex::new(Library {
                db: BlockingDb(Some(db)),
                cache: VecDeque::new(),
                math_cache: VecDeque::new(),
                pdf_sessions: VecDeque::new(),
                glosses_cache: VecDeque::new(),
            })),
            jobs: Arc::new(Semaphore::new(4)),
            data_dir,
            allowed_hosts,
            _directory_lock: directory_lock,
        })
    }

    pub async fn call<T, F>(&self, work: F) -> topcoat::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Library) -> Result<T, String> + Send + 'static,
    {
        let permit = self.jobs.clone().acquire_owned().await?;
        let inner = self.inner.clone();
        let directory_lock = self._directory_lock.clone();
        tokio::task::spawn_blocking(move || {
            let _directory_lock = directory_lock;
            let _permit = permit;
            let mut library = inner
                .lock()
                .map_err(|_| "数据库工作线程不可用".to_owned())?;
            work(&mut library)
        })
        .await?
        .map_err(topcoat::Error::msg)
    }
}

impl Library {
    pub fn book(&self, id: &str) -> Result<Option<BookShelfItem>, String> {
        Ok(self
            .db
            .get_shelf_items()?
            .into_iter()
            .find(|book| book.id == id))
    }

    pub fn delete_book(&mut self, id: &str) -> Result<(), String> {
        self.db.delete_book(id)?;
        self.cache.retain(|(book_id, _)| book_id != id);
        self.math_cache.retain(|(book_id, _, _)| book_id != id);
        self.pdf_sessions.retain(|(book_id, _)| book_id != id);
        self.glosses_cache
            .retain(|((book_id, _, _), _)| book_id != id);
        Ok(())
    }

    fn glosses_and_known(
        &mut self,
        book_id: &str,
        english_level: &str,
        domain: Option<&'static str>,
    ) -> Result<(GlossMap, HashSet<String>), String> {
        let key = (book_id.to_owned(), english_level.to_owned(), domain);
        if let Some(index) = self.glosses_cache.iter().position(|(k, _)| k == &key) {
            let entry = self.glosses_cache.remove(index).unwrap();
            let glosses = entry.1.clone();
            self.glosses_cache.push_back(entry);
            let known: HashSet<String> = self.db.get_known_words()?.into_iter().collect();
            return Ok((glosses, known));
        }
        let (lexicon, known) = self.db.gloss_context(Some(book_id))?;
        let glosses: Arc<HashMap<String, String>> = Arc::new(
            lexicon
                .select_for_domain(EnglishLevel::from_str(english_level), domain)
                .into_iter()
                .map(|(lemma, gloss)| (lemma, content::escape(&gloss)))
                .collect(),
        );
        while self.glosses_cache.len() >= GLOSSES_CACHE_LIMIT {
            self.glosses_cache.pop_front();
        }
        self.glosses_cache.push_back((key, glosses.clone()));
        Ok((glosses, known))
    }

    pub fn content(&mut self, book: &BookShelfItem) -> Result<Arc<BookContent>, String> {
        if let Some(index) = self.cache.iter().position(|(id, _)| id == &book.id) {
            let entry = self.cache.remove(index).unwrap();
            let content = entry.1.clone();
            self.cache.push_back(entry);
            return Ok(content);
        }
        let path = Path::new(&book.file_abs_path);
        let loaded = self.db.load_book_chapters(&book.id, path)?;
        let content = Arc::new(content::prepare(
            loaded,
            &book.id,
            path.parent().ok_or("书籍路径无效")?,
        ));
        if content.bytes <= CACHE_BYTES {
            while self.cache.len() >= CACHE_BOOKS
                || self.cache.iter().map(|(_, c)| c.bytes).sum::<usize>() + content.bytes
                    > CACHE_BYTES
            {
                self.cache.pop_front();
            }
            self.cache.push_back((book.id.clone(), content.clone()));
        }
        Ok(content)
    }

    #[cfg(test)]
    pub fn reader(&mut self, id: &str, chapter: usize) -> Result<Option<ReaderPage>, String> {
        let preferences = Preferences::load(&self.db)?;
        self.reader_with_preferences(id, chapter, preferences)
    }

    pub fn reader_with_preferences(
        &mut self,
        id: &str,
        chapter: usize,
        preferences: Preferences,
    ) -> Result<Option<ReaderPage>, String> {
        let Some(book) = self.book(id)? else {
            return Ok(None);
        };
        let content = self.content(&book)?;
        let Some(selected) = content.chapter(chapter) else {
            return Ok(None);
        };
        let math = if let Some(index) = self
            .math_cache
            .iter()
            .position(|(id, page, _)| id == &book.id && *page == chapter)
        {
            let entry = self.math_cache.remove(index).unwrap();
            let math = entry.2.clone();
            self.math_cache.push_back(entry);
            math
        } else {
            let math = if Path::new(&book.file_abs_path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
            {
                let session = self
                    .pdf_sessions
                    .iter()
                    .position(|(id, _)| id == &book.id)
                    .and_then(|i| self.pdf_sessions.remove(i))
                    .unwrap_or_else(|| {
                        let pdf_path = Path::new(&book.file_abs_path);
                        let managed = pdf_path.file_name().is_some_and(|s| s == "book.pdf")
                            && pdf_path
                                .parent()
                                .and_then(Path::parent)
                                .and_then(Path::file_name)
                                .is_some_and(|s| s == "books");
                        let session = if managed {
                            readwise_math::PdfSession::with_cache(
                                pdf_path,
                                pdf_path.parent().unwrap().join("pdf-visual-cache"),
                            )
                        } else {
                            readwise_math::PdfSession::new(pdf_path)
                        };
                        (book.id.clone(), session)
                    });
                let math = Arc::new(session.1.page(chapter, &selected.blocks, &selected.text));
                while self.pdf_sessions.len() >= PDF_SESSION_LIMIT {
                    self.pdf_sessions.pop_front();
                }
                self.pdf_sessions.push_back(session);
                math
            } else {
                Arc::new(crate::math::MathPage::pdf(
                    Path::new(&book.file_abs_path),
                    chapter,
                    &selected.blocks,
                    &selected.text,
                ))
            };
            while self.math_cache.len() >= 6
                || self
                    .math_cache
                    .iter()
                    .map(|(_, _, m)| m.bytes)
                    .sum::<usize>()
                    + math.bytes
                    > 8 * 1024 * 1024
            {
                if self.math_cache.pop_front().is_none() {
                    break;
                }
            }
            if math.bytes <= 8 * 1024 * 1024 {
                self.math_cache
                    .push_back((book.id.clone(), chapter, math.clone()));
            }
            math
        };
        let (glosses, known) =
            self.glosses_and_known(id, &preferences.english_level, content.domain())?;
        let blocks = selected
            .blocks
            .iter()
            .enumerate()
            .map(|(index, block)| {
                math.annotate(index, block, |html| {
                    if html == block.as_str()
                        && let Some(cached_code) = selected.cached_highlighted_code(index)
                    {
                        return cached_code.to_owned();
                    }
                    crate::content::annotate(html, &glosses, &known)
                })
            })
            .collect();
        let mut resume = self
            .db
            .get_status(id)?
            .map(|status| Location::decode(&status.location))
            .unwrap_or_default();
        if resume.chapter != chapter || resume.block >= selected.blocks.len() {
            resume = Location {
                chapter,
                ..Default::default()
            };
        }
        let is_pdf = Path::new(&book.file_abs_path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        let total = content.chapter_count();
        let is_blank = |idx: usize| -> bool { is_pdf && content.is_blank_pdf_page(idx) };
        let prev_chapter = (0..chapter).rev().find(|&i| !is_blank(i));
        let next_chapter = ((chapter + 1)..total).find(|&i| !is_blank(i));
        let pdf_chapter = if is_pdf {
            pdf_chapter_nav(&content.toc, total, chapter, &is_blank)
        } else {
            None
        };
        Ok(Some(ReaderPage {
            book,
            title: selected.title.clone(),
            chapter,
            prev_chapter,
            next_chapter,
            total,
            is_pdf,
            pdf_chapter,
            blocks,
            toc: content
                .toc
                .iter()
                .map(|entry| {
                    (
                        entry.title.clone(),
                        entry.level,
                        entry.chapter,
                        entry.fragment.clone(),
                    )
                })
                .collect(),
            preferences,
            resume,
        }))
    }

    pub fn save_excerpt(
        &mut self,
        id: &str,
        chapter: usize,
        text: &str,
        note: &str,
    ) -> Result<String, String> {
        let book = self.book(id)?.ok_or("书籍不存在")?;
        let content = self.content(&book)?;
        let title = content.chapter_title(chapter).ok_or("章节不存在")?;
        let text = if note.trim().is_empty() {
            format!("{}\n\n—— {}", text.trim(), title)
        } else {
            format!("{}\n\n{}\n\n—— {}", text.trim(), note.trim(), title)
        };
        Ok(self
            .db
            .create_note(&book.id, &book.title, &book.author, &text)?
            .id)
    }

    pub fn progress(&mut self, id: &str, location: Location) -> Result<(), String> {
        let book = self.book(id)?.ok_or("书籍不存在")?;
        let content = self.content(&book)?;
        let chapter = content.chapter(location.chapter).ok_or("章节不存在")?;
        if location.block >= chapter.blocks.len() || location.offset > 10_000_000 {
            return Err("阅读锚点无效".into());
        }
        self.db.update_progress(
            id,
            location.chapter as i64 + 1,
            content.chapter_count() as i64,
            &location.encode(),
        )
    }

    pub fn add_vocabulary(&self, input: &VocabBookAddInput) -> Result<bool, String> {
        validate_word(&input.lemma)?;
        if input.word.len() > 200 || input.gloss.as_ref().is_some_and(|g| g.len() > 2000) {
            return Err("词汇内容过长".into());
        }
        if let Some(id) = &input.book_id
            && self.book(id)?.is_none()
        {
            return Err("书籍不存在".into());
        }
        self.db.vocab_book_add(input)
    }
}

/// Derives logical PDF chapters from the document outline (`toc`), leaving
/// underlying per-page chapter indices and highlight/anchor coordinates intact.
/// Returns `None` when the PDF has no real outline (fallback `PDF 1..N` entries)
/// or fewer than two distinct chapter start pages.
pub fn pdf_chapter_nav(
    toc: &[TocEntry],
    total_pages: usize,
    current_page: usize,
    is_blank: &impl Fn(usize) -> bool,
) -> Option<PdfChapterNav> {
    if total_pages == 0 || current_page >= total_pages || toc.is_empty() {
        return None;
    }
    let is_fallback_page_toc = toc.len() == total_pages
        && toc
            .iter()
            .enumerate()
            .all(|(i, e)| e.level == 0 && e.chapter == i && e.title == format!("PDF {}", i + 1));
    if is_fallback_page_toc {
        return None;
    }

    let min_level = toc.iter().map(|e| e.level).min()?;
    let unique_at_level = |level: usize| -> Vec<(usize, String)> {
        let mut by_page = std::collections::BTreeMap::<usize, String>::new();
        for entry in toc {
            if entry.level == level && entry.chapter < total_pages {
                let title = entry.title.trim();
                if !title.is_empty() {
                    by_page.entry(entry.chapter).or_insert_with(|| title.to_owned());
                }
            }
        }
        by_page.into_iter().collect()
    };

    let l0 = unique_at_level(min_level);
    let l1 = unique_at_level(min_level + 1);

    let starts: Vec<(usize, String)> = if l0.len() <= 1 && l1.len() >= 2 {
        // Single root wrapper node (e.g. Book Title at level 0, Chapters at level 1).
        l1
    } else if l0.len() <= 4 && total_pages >= 100 && l1.len() >= 5 {
        // Part-grouped outline (few Part entries at level 0, Chapters at level 1).
        // Keep level-1 chapters plus any childless level-0 entries (Preface/Appendix).
        let mut by_page = std::collections::BTreeMap::<usize, String>::new();
        for (i, entry) in toc.iter().enumerate() {
            if entry.chapter >= total_pages {
                continue;
            }
            let title = entry.title.trim();
            if title.is_empty() {
                continue;
            }
            if entry.level == min_level + 1 {
                by_page.entry(entry.chapter).or_insert_with(|| title.to_owned());
            } else if entry.level == min_level {
                let has_child = toc[i + 1..]
                    .iter()
                    .take_while(|next| next.level > min_level)
                    .any(|next| next.level == min_level + 1 && next.chapter < total_pages);
                if !has_child {
                    by_page.entry(entry.chapter).or_insert_with(|| title.to_owned());
                }
            }
        }
        by_page.into_iter().collect()
    } else {
        l0
    };

    if starts.len() < 2 {
        return None;
    }

    let mut sections: Vec<(Option<String>, usize, usize)> = Vec::with_capacity(starts.len() + 1);
    if starts[0].0 > 0 {
        sections.push((None, 0, starts[0].0));
    }
    for (i, (start, title)) in starts.iter().enumerate() {
        let end = starts.get(i + 1).map_or(total_pages, |(next, _)| *next);
        if *start < end {
            sections.push((Some(title.clone()), *start, end));
        }
    }

    let sec_idx = sections
        .iter()
        .position(|(_, start, end)| current_page >= *start && current_page < *end)?;
    let (title, start_page, end_page) = sections[sec_idx].clone();
    let first_non_blank = |start: usize, end: usize| (start..end).find(|&p| !is_blank(p));
    let prev_chapter_page = (0..sec_idx)
        .rev()
        .find_map(|i| first_non_blank(sections[i].1, sections[i].2));
    let next_chapter_page = ((sec_idx + 1)..sections.len())
        .find_map(|i| first_non_blank(sections[i].1, sections[i].2));

    Some(PdfChapterNav {
        index: sec_idx,
        total: sections.len(),
        title,
        start_page,
        end_page,
        prev_chapter_page,
        next_chapter_page,
    })
}

pub fn validate_word(word: &str) -> Result<String, String> {
    if word.len() < 2
        || word.len() > 80
        || !word.starts_with(|ch: char| ch.is_ascii_alphabetic())
        || word.chars().filter(|ch| ch.is_ascii_alphabetic()).count() < 2
        || !word
            .chars()
            .all(|c| c.is_ascii_alphabetic() || matches!(c, '\'' | '’' | '-'))
    {
        return Err("词形无效".into());
    }
    Ok(lemmatize(word))
}

pub fn validate_epub(path: &Path) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| "不是有效的 EPUB 文件".to_owned())?;
    if archive.len() > 20_000 {
        return Err("EPUB 内部文件过多".into());
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        total = total.checked_add(entry.size()).ok_or("EPUB 解压大小超限")?;
        if entry.size() > 64 * 1024 * 1024 || total > 512 * 1024 * 1024 {
            return Err("EPUB 解压大小超限（单项 64 MB，总计 512 MB）".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_are_source_anchors_not_scroll_pixels_or_native_coordinates() {
        let value = Location {
            chapter: 2,
            block: 15,
            offset: 231,
        };
        assert_eq!(Location::decode(&value.encode()), value);
        for value in [
            "v3:2:15:231",
            "web:v1:0:0:NaN",
            "web:v1:0:0:1:2",
            "web:v1:-1:0:0",
        ] {
            assert_eq!(Location::decode(value), Location::default());
        }
    }

    #[test]
    fn mutation_words_are_bounded_and_normalized() {
        assert_eq!(validate_word("forests").unwrap(), "forest");
        for word in [
            "<script>",
            "a",
            "two words",
            "../../etc/passwd",
            "---",
            "'s",
        ] {
            assert!(validate_word(word).is_err());
        }
    }

    #[test]
    fn pdf_chapter_nav_ignores_fallback_page_toc() {
        let toc: Vec<TocEntry> = (0..10)
            .map(|p| TocEntry {
                title: format!("PDF {}", p + 1),
                level: 0,
                chapter: p,
                fragment: None,
            })
            .collect();
        assert!(pdf_chapter_nav(&toc, 10, 3, &|_| false).is_none());
    }

    #[test]
    fn pdf_chapter_nav_groups_outline_chapters_and_skips_blank_pages() {
        let toc = vec![
            TocEntry { title: "Chapter 1: Intro".into(), level: 0, chapter: 10, fragment: None },
            TocEntry { title: "1.1 Overview".into(), level: 1, chapter: 11, fragment: None },
            TocEntry { title: "Chapter 2: Prompting".into(), level: 0, chapter: 31, fragment: None },
            TocEntry { title: "2.7 Hallucinations".into(), level: 1, chapter: 52, fragment: None },
            TocEntry { title: "Chapter 3: Evals".into(), level: 0, chapter: 70, fragment: None },
        ];
        // Page 52 (human page 53) sits inside Chapter 2 (pages 31..70).
        let nav = pdf_chapter_nav(&toc, 120, 52, &|p| p == 70).unwrap();
        assert_eq!(nav.index, 2); // 0=front matter, 1=Ch1, 2=Ch2, 3=Ch3
        assert_eq!(nav.total, 4);
        assert_eq!(nav.title.as_deref(), Some("Chapter 2: Prompting"));
        assert_eq!((nav.start_page, nav.end_page), (31, 70));
        assert_eq!(nav.prev_chapter_page, Some(10));
        assert_eq!(nav.next_chapter_page, Some(71)); // skipped blank page 70
    }

    #[test]
    fn pdf_chapter_nav_promotes_part_wrapped_chapters() {
        let toc = vec![
            TocEntry { title: "Preface".into(), level: 0, chapter: 2, fragment: None },
            TocEntry { title: "Part 1".into(), level: 0, chapter: 10, fragment: None },
            TocEntry { title: "Chapter 1".into(), level: 1, chapter: 11, fragment: None },
            TocEntry { title: "Chapter 2".into(), level: 1, chapter: 45, fragment: None },
            TocEntry { title: "Chapter 3".into(), level: 1, chapter: 90, fragment: None },
            TocEntry { title: "Part 2".into(), level: 0, chapter: 130, fragment: None },
            TocEntry { title: "Chapter 4".into(), level: 1, chapter: 131, fragment: None },
            TocEntry { title: "Chapter 5".into(), level: 1, chapter: 180, fragment: None },
            TocEntry { title: "Appendix".into(), level: 0, chapter: 240, fragment: None },
        ];
        let nav = pdf_chapter_nav(&toc, 260, 52, &|_| false).unwrap();
        assert_eq!(nav.title.as_deref(), Some("Chapter 2"));
        assert_eq!((nav.start_page, nav.end_page), (45, 90));
        assert_eq!(nav.prev_chapter_page, Some(11));
        assert_eq!(nav.next_chapter_page, Some(90));
    }
}
