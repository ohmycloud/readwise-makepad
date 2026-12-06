//! Active book document model (`OpenBook`), lazy ruby glossing, link resolution,
//! and HTML block classification helpers.

use crate::app::*;

pub(in crate::app) fn silence_current_paragraph_glosses(lemma: &str) -> bool {
    let mut paragraphs = PARAGRAPHS.write().unwrap();
    silence_paragraph_glosses(&mut paragraphs, lemma)
}

pub(in crate::app) fn silence_paragraph_glosses(paragraphs: &mut [String], lemma: &str) -> bool {
    let mut changed = false;
    for paragraph in paragraphs.iter_mut().filter(|text| text.contains("<ruby")) {
        let silent = readwise_core::vocab::annotate::silence_ruby_for_lemma(paragraph, lemma);
        if *paragraph != silent {
            *paragraph = silent;
            changed = true;
        }
    }
    // Only gloss text changed. The same ruby widgets, words, and line spacing
    // remain, so existing pagination metrics are still valid.
    changed
}

pub(in crate::app) fn is_table_block(html: &str) -> bool {
    let html = html.trim_start();
    html.get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<table"))
        && html
            .as_bytes()
            .get(6)
            .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'>' || *byte == b'/')
}

/// 连续正文使用一次稳定的纯文本布局做鼠标命中，避免 TextFlow 按行内 run
/// 记录的 SelectionTracker Area 在选区重绘/窗口缩放后出现重叠或旧引用。
/// 表格、列表、引用和图片有额外的几何结构，仍交给实际 widget 命中。
pub(in crate::app) fn supports_unified_reader_hit_test(html: &str) -> bool {
    let mut remaining = html;
    while let Some(tag_start) = remaining.find('<') {
        remaining = &remaining[tag_start + 1..];
        let trimmed = remaining.trim_start();
        let candidate = trimmed.strip_prefix('/').unwrap_or(trimmed).trim_start();
        let name_end = candidate
            .find(|ch: char| !ch.is_ascii_alphanumeric())
            .unwrap_or(candidate.len());
        let name = candidate[..name_end].to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "img"
                | "image"
                | "svg"
                | "table"
                | "thead"
                | "tbody"
                | "tr"
                | "th"
                | "td"
                | "ul"
                | "ol"
                | "li"
                | "blockquote"
                | "pre"
                | "hr"
                | "details"
                | "summary"
        ) {
            return false;
        }
        let Some(tag_end) = remaining.find('>') else {
            break;
        };
        remaining = &remaining[tag_end + 1..];
    }
    true
}

pub(in crate::app) fn reader_plain_paragraph(html: &str) -> bool {
    let html = html.trim();
    let Some(open_end) = html.find('>') else {
        return false;
    };
    let open = &html[..open_end];
    if open != "<p" && !open.starts_with("<p ") {
        return false;
    }
    html[open_end + 1..]
        .strip_suffix("</p>")
        .is_some_and(|body| !body.contains('<'))
}

pub(in crate::app) fn selection_range_in_block(
    range: TextRange,
    block_id: usize,
    text_len: usize,
) -> Option<(usize, usize)> {
    let (start, end) = range;
    if block_id < start.0 || block_id > end.0 {
        return None;
    }
    let from = if block_id == start.0 { start.1 } else { 0 }.min(text_len);
    let to = if block_id == end.0 { end.1 } else { text_len }.min(text_len);
    (from < to).then_some((from, to))
}

pub(in crate::app) fn ordered_selection_range(anchor: TextPoint, cursor: TextPoint) -> TextRange {
    if cursor < anchor {
        (cursor, anchor)
    } else {
        (anchor, cursor)
    }
}

/// Choose between TextFlow's real rich-text hit and the continuous fallback.
///
/// The native result owns normal movement because it was produced by the exact
/// runs that are visible on screen. The fallback is only allowed to take over
/// when the native result moves backwards (or remains stuck despite a real
/// pointer move) while the pointer is moving forwards, and vice versa. This
/// preserves exact visual-line mapping without getting trapped at an italic,
/// link, mark, or RubyWord run boundary.
pub(in crate::app) fn choose_reader_hit_index(
    native: usize,
    fallback: usize,
    previous: usize,
    forward: bool,
    pointer_moved: bool,
) -> usize {
    if forward {
        if native > previous || (native == previous && !pointer_moved) {
            native
        } else {
            fallback.max(previous)
        }
    } else if native < previous || (native == previous && !pointer_moved) {
        native
    } else {
        fallback.min(previous)
    }
}

pub(in crate::app) fn reader_drag_moves_forward(previous: DVec2, current: DVec2) -> bool {
    // Raised inline runs can move the reported glyph box a few pixels without
    // crossing a visual row. Compare against the previous pointer sample—not
    // the fixed selection anchor—so reversing inside the same side of the
    // anchor can shrink the selection again.
    if (current.y - previous.y).abs() <= 8.0 {
        current.x >= previous.x
    } else {
        current.y > previous.y
    }
}

pub(in crate::app) fn highlight_range_in_block(
    highlight: &readwise_core::books::Highlight,
    block_id: usize,
    text_len: usize,
) -> Option<(usize, usize)> {
    if block_id < highlight.start_block || block_id > highlight.end_block {
        return None;
    }
    let from = if block_id == highlight.start_block {
        highlight.start_char
    } else {
        0
    }
    .min(text_len);
    let to = if block_id == highlight.end_block {
        highlight.end_char
    } else {
        text_len
    }
    .min(text_len);
    (from < to).then_some((from, to))
}

pub(in crate::app) struct OpenBook {
    pub(in crate::app) id: String,
    pub(in crate::app) source_key: Option<reader_prepare::Key>,
    pub(in crate::app) title: String,
    /// 各章原始 body HTML（已消毒，不含运行时注音）。
    pub(in crate::app) chapters: Vec<String>,
    pub(in crate::app) chapter_paths: Vec<String>,
    pub(in crate::app) math: crate::reader_math::BookMath,
    pub(in crate::app) figure_targets: Vec<HashMap<String, String>>,
    /// 按访问惰性生成、已切块的注音章节；关闭注音时仍从原始章节投影。
    /// 直接缓存 PortalList 所需的块，避免每次设置刷新或旋转恢复都重新 split_blocks。
    pub(in crate::app) glossed_chapter_chunks: Vec<Option<Vec<String>>>,
    pub(in crate::app) glosses: HashMap<String, String>,
    pub(in crate::app) lexicon: readwise_core::vocab::reader_lexicon::ReaderLexicon,
    pub(in crate::app) english_level: EnglishLevel,
    pub(in crate::app) domain: Option<&'static str>,
    pub(in crate::app) known_words: HashSet<String>,
    /// EPUB navigation entries, including anchors within a spine document.
    pub(in crate::app) toc: Vec<readwise_core::books::epub_meta::TocEntry>,
    /// 各章高亮（章下标 → 区间列表）。
    pub(in crate::app) highlights: HashMap<usize, Vec<readwise_core::books::Highlight>>,
}

impl std::fmt::Debug for OpenBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenBook")
            .field("id", &self.id)
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl OpenBook {
    pub(in crate::app) fn set_english_level(&mut self, level: EnglishLevel) -> bool {
        if self.english_level == level {
            return false;
        }
        self.english_level = level;
        self.glosses = self.lexicon.select_for_domain(level, self.domain);
        // A deliberate level switch changes annotation geometry. This is NOT
        // the mark-known path, which retains every visited chapter's ruby slots.
        self.glossed_chapter_chunks.fill(None);
        READER_BOOK_PAGINATION_REVISION.fetch_add(1, Ordering::Relaxed);
        true
    }

    pub(in crate::app) fn chapter_chunks(
        &mut self,
        idx: usize,
        gloss_enabled: bool,
    ) -> Option<Vec<String>> {
        let raw = self.chapters.get(idx)?;
        if let Some(page) = self.math.page(idx, raw) {
            if gloss_enabled {
                if let Some(cached) = self.glossed_chapter_chunks.get(idx)?.as_ref() {
                    return Some(cached.clone());
                }
            }
            let blocks = readwise_core::books::epub_meta::split_blocks(raw);
            let chunks = blocks
                .iter()
                .enumerate()
                .map(|(block, html)| {
                    self.math.project(&page, idx, block, html, |protected| {
                        if gloss_enabled {
                            readwise_core::vocab::annotate::annotate_html(
                                protected,
                                &self.glosses,
                                &self.known_words,
                            )
                        } else {
                            protected.to_owned()
                        }
                    })
                })
                .collect::<Vec<_>>();
            if gloss_enabled {
                self.glossed_chapter_chunks[idx] = Some(chunks.clone());
            }
            return Some(chunks);
        }
        if !gloss_enabled || self.glosses.is_empty() {
            return Some(readwise_core::books::epub_meta::split_blocks(raw));
        }
        if self.glossed_chapter_chunks.get(idx)?.is_none() {
            use readwise_core::vocab::annotate::{annotate_html, flatten_lists};
            let flat = flatten_lists(raw);
            let glossed = annotate_html(&flat, &self.glosses, &self.known_words);
            self.glossed_chapter_chunks[idx] =
                Some(readwise_core::books::epub_meta::split_blocks(&glossed));
        }
        self.glossed_chapter_chunks[idx].clone()
    }

    pub(in crate::app) fn mark_word_known(&mut self, lemma: &str) {
        if !self.known_words.insert(lemma.to_string()) {
            return;
        }
        READER_BOOK_PAGINATION_REVISION.fetch_add(1, Ordering::Relaxed);
        for chunks in self.glossed_chapter_chunks.iter_mut().flatten() {
            // Keep visited chapters' ruby slots and line spacing stable, just
            // like the visible projection. Pagination preparation must reuse
            // these chunks rather than measuring a differently shaped chapter.
            silence_paragraph_glosses(chunks, lemma);
        }
    }

    pub(in crate::app) fn unmark_word_known(&mut self, lemma: &str) {
        if self.known_words.remove(lemma) {
            READER_BOOK_PAGINATION_REVISION.fetch_add(1, Ordering::Relaxed);
            // A failed save must rebuild cached annotations from the original
            // chapter HTML; the in-place removal above cannot be reversed.
            self.glossed_chapter_chunks.fill(None);
        }
    }

    pub(in crate::app) fn take_highlights(
        &mut self,
        chapter: usize,
        ids: &[String],
    ) -> Vec<(usize, readwise_core::books::Highlight)> {
        let wanted = ids.iter().map(String::as_str).collect::<HashSet<_>>();
        let mut removed = Vec::new();
        let mut empty = false;
        if let Some(highlights) = self.highlights.get_mut(&chapter) {
            let mut index = 0;
            highlights.retain(|highlight| {
                let take = wanted.contains(highlight.id.as_str());
                if take {
                    removed.push((index, highlight.clone()));
                }
                index += 1;
                !take
            });
            empty = highlights.is_empty();
        }
        if empty {
            self.highlights.remove(&chapter);
        }
        removed
    }

    pub(in crate::app) fn restore_highlights(
        &mut self,
        chapter: usize,
        removed: &[(usize, readwise_core::books::Highlight)],
    ) -> bool {
        if removed.is_empty() {
            return false;
        }
        let highlights = self.highlights.entry(chapter).or_default();
        let mut restored = false;
        for (index, highlight) in removed {
            if !highlights.iter().any(|item| item.id == highlight.id) {
                highlights.insert((*index).min(highlights.len()), highlight.clone());
                restored = true;
            }
        }
        restored
    }
}

#[derive(Debug, PartialEq)]
pub(in crate::app) enum ReaderLinkTarget {
    External(String),
    Image(String),
    Chapter {
        index: usize,
        fragment: Option<String>,
    },
    Unsupported,
}

pub(in crate::app) fn normalized_epub_path(path: &str) -> String {
    let mut parts = Vec::new();
    for part in path.replace('\\', "/").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            value => parts.push(value.to_string()),
        }
    }
    parts.join("/")
}

pub(in crate::app) fn chapter_link_target(
    book: &OpenBook,
    index: usize,
    fragment: Option<String>,
) -> ReaderLinkTarget {
    if let Some(image) = fragment
        .as_deref()
        .and_then(|id| book.figure_targets.get(index)?.get(id))
    {
        ReaderLinkTarget::Image(image.clone())
    } else {
        ReaderLinkTarget::Chapter { index, fragment }
    }
}

pub(in crate::app) fn resolve_reader_link(
    book: &OpenBook,
    current: usize,
    href: &str,
) -> ReaderLinkTarget {
    let href = href.trim();
    if href.starts_with("https://") || href.starts_with("http://") || href.starts_with("mailto:") {
        return ReaderLinkTarget::External(href.to_string());
    }
    if href.is_empty() || href.starts_with('/') || href.contains(':') {
        return ReaderLinkTarget::Unsupported;
    }
    let (path, fragment) = href
        .split_once('#')
        .map_or((href, None), |(path, fragment)| {
            (
                path,
                (!fragment.is_empty()).then(|| percent_decode_path(fragment)),
            )
        });
    let path = path.split('?').next().unwrap_or(path);
    if path.is_empty() {
        return chapter_link_target(book, current, fragment);
    }
    let relative = percent_decode_path(path);
    let base = book
        .chapter_paths
        .get(current)
        .and_then(|path| path.rsplit_once('/'))
        .map_or("", |(parent, _)| parent);
    let target = normalized_epub_path(&format!("{base}/{relative}"));
    book.chapter_paths
        .iter()
        .position(|path| normalized_epub_path(path) == target)
        .map_or(ReaderLinkTarget::Unsupported, |index| {
            chapter_link_target(book, index, fragment)
        })
}

pub(in crate::app) fn reader_anchor_block(chunks: &[String], fragment: &str) -> usize {
    let quoted = [
        format!("id=\"{fragment}\""),
        format!("id='{fragment}'"),
        format!("name=\"{fragment}\""),
        format!("name='{fragment}'"),
    ];
    chunks
        .iter()
        .position(|block| quoted.iter().any(|needle| block.contains(needle)))
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
