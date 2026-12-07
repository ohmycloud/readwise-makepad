//! Book page numbers come from the same measured pages used for turning.
//!
//! Keeps a bounded LRU cache of recent layouts per book content key so toggling
//! between single-column and two-column modes (or pre-warming the alternate
//! column layout while idle) restores exact page counts on Frame 1, and
//! provides calibrated instant estimates while a brand-new layout is measuring.
use crate::reader_columns::{BlockMetrics, PageAnchor, PageIndex};
use std::sync::Arc;

const MAX_CACHED_LAYOUTS: usize = 4;

#[derive(Debug)]
pub struct ChapterContent {
    pub paragraphs: Vec<String>,
    pub codes: Vec<Option<String>>,
}

#[derive(Debug)]
pub struct BookContent {
    pub key: u64,
    pub chapters: Vec<ChapterContent>,
}

#[derive(Clone, Default)]
struct ChapterPages {
    metrics: Vec<Option<BlockMetrics>>,
    index: PageIndex,
}

struct CachedLayout {
    layout_key: u64,
    area: f64,
    chapters: Vec<ChapterPages>,
}

impl CachedLayout {
    fn complete(&self) -> bool {
        !self.chapters.is_empty() && self.chapters.iter().all(|chapter| chapter.index.complete)
    }

    fn has_measurements(&self) -> bool {
        self.chapters
            .iter()
            .any(|chapter| chapter.metrics.iter().any(Option::is_some))
    }

    fn page_counts(&self) -> Vec<usize> {
        self.chapters
            .iter()
            .map(|chapter| chapter.index.starts.len().max(1))
            .collect()
    }
}

#[derive(Default)]
pub struct BookPages {
    pub content_key: u64,
    layout_key: u64,
    area: f64,
    content: Option<Arc<BookContent>>,
    chapter_weights: Vec<usize>,
    chapters: Vec<ChapterPages>,
    cached_layouts: Vec<CachedLayout>,
    /// Most recent completed layout `(area, per_chapter_page_counts)` for the
    /// current book. Preserved across same-book content recounts (e.g. marking
    /// a word known) so the footer never blinks to a placeholder mid-recount.
    last_known_counts: Option<(f64, Vec<usize>)>,
    pub revision: u64,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub current: usize,
    pub total: Option<usize>,
    pub pages_left_in_chapter: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplaySummary {
    pub current: usize,
    pub total: Option<usize>,
    pub pages_left_in_chapter: Option<usize>,
    pub current_exact: bool,
    pub total_exact: bool,
    pub chapter_exact: bool,
}

fn chapter_weight(chapter: &ChapterContent) -> usize {
    chapter
        .paragraphs
        .iter()
        .zip(&chapter.codes)
        .map(|(para, code)| {
            if let Some(code) = code {
                code.len().max(32)
            } else {
                // Strip tags cheaply by counting bytes outside `<...>`.
                let mut inside = false;
                let mut visible = 0usize;
                for byte in para.bytes() {
                    match byte {
                        b'<' => inside = true,
                        b'>' => inside = false,
                        _ if !inside => visible += 1,
                        _ => {}
                    }
                }
                if para.contains("<img") || para.contains("<reader_math") {
                    visible.max(240)
                } else {
                    visible.max(24)
                }
            }
        })
        .sum::<usize>()
        .max(1)
}

fn block_weight_prefix(chapter: &ChapterContent, up_to_block: usize) -> (usize, usize) {
    let total = chapter_weight(chapter);
    let prefix: usize = chapter
        .paragraphs
        .iter()
        .zip(&chapter.codes)
        .take(up_to_block)
        .map(|(para, code)| {
            if let Some(code) = code {
                code.len().max(32)
            } else {
                let mut inside = false;
                let mut visible = 0usize;
                for byte in para.bytes() {
                    match byte {
                        b'<' => inside = true,
                        b'>' => inside = false,
                        _ if !inside => visible += 1,
                        _ => {}
                    }
                }
                if para.contains("<img") || para.contains("<reader_math") {
                    visible.max(240)
                } else {
                    visible.max(24)
                }
            }
        })
        .sum();
    (prefix.min(total), total)
}

fn size_chapter_metrics(chapters: &mut [ChapterPages], content: &BookContent) {
    for (chapter, content) in chapters.iter_mut().zip(&content.chapters) {
        if chapter.metrics.len() != content.paragraphs.len() {
            chapter.metrics = vec![None; content.paragraphs.len()];
            chapter.index = PageIndex::default();
        }
    }
}

impl BookPages {
    #[cfg(test)]
    pub fn configure(&mut self, content_key: u64, layout_key: u64, chapters: usize) {
        self.configure_with_area(content_key, layout_key, chapters, self.area);
    }

    pub fn configure_with_area(
        &mut self,
        content_key: u64,
        layout_key: u64,
        chapters: usize,
        area: f64,
    ) {
        let valid_area = if area.is_finite() && area > 1.0 {
            area
        } else {
            0.0
        };
        let chapter_count_changed = self.chapters.len() != chapters;
        let content_changed = self.content_key != content_key || chapter_count_changed;
        if content_changed {
            // Preserve the last completed counts across same-book content_key
            // refreshes (e.g. marking a word known), but drop them if the book
            // structure itself changed.
            if !chapter_count_changed {
                self.capture_last_known_counts();
            } else {
                self.last_known_counts = None;
            }
            self.content = None;
            self.chapter_weights.clear();
            self.cached_layouts.clear();
            self.content_key = content_key;
            self.layout_key = layout_key;
            self.area = valid_area;
            self.chapters = (0..chapters).map(|_| ChapterPages::default()).collect();
            self.revision += 1;
            return;
        }
        if self.layout_key != layout_key {
            self.capture_last_known_counts();
            let outgoing_key = self.layout_key;
            let outgoing_area = self.area;
            let outgoing = std::mem::take(&mut self.chapters);
            let outgoing_entry = CachedLayout {
                layout_key: outgoing_key,
                area: outgoing_area,
                chapters: outgoing,
            };
            if outgoing_key != 0 && outgoing_entry.has_measurements() {
                self.store_cached_layout(outgoing_entry);
            }

            if let Some(pos) = self.cached_layouts.iter().position(|entry| {
                entry.layout_key == layout_key && entry.chapters.len() == chapters
            }) {
                let restored = self.cached_layouts.remove(pos);
                self.chapters = restored.chapters;
                self.area = if valid_area > 0.0 {
                    valid_area
                } else {
                    restored.area
                };
            } else {
                self.chapters = (0..chapters).map(|_| ChapterPages::default()).collect();
                self.area = valid_area;
            }
            self.layout_key = layout_key;
            self.size_metrics();
            self.revision += 1;
        } else if valid_area > 0.0 {
            self.area = valid_area;
        }
    }

    fn capture_last_known_counts(&mut self) {
        if self.complete() {
            let counts: Vec<usize> = self
                .chapters
                .iter()
                .map(|chapter| chapter.index.starts.len().max(1))
                .collect();
            self.last_known_counts = Some((self.area, counts));
        } else if let Some(cached) = self.cached_layouts.iter().rev().find(|c| c.complete()) {
            self.last_known_counts = Some((cached.area, cached.page_counts()));
        }
    }

    fn store_cached_layout(&mut self, entry: CachedLayout) {
        self.cached_layouts
            .retain(|existing| existing.layout_key != entry.layout_key);
        self.cached_layouts.push(entry);
        while self.cached_layouts.len() > MAX_CACHED_LAYOUTS {
            self.cached_layouts.remove(0);
        }
    }

    pub fn set_content(&mut self, content: Arc<BookContent>) {
        if content.key != self.content_key {
            // The UI validates the active book before accepting this result.
            // Preparation can finish before that book's first draw.
            self.configure_with_area(
                content.key,
                self.layout_key,
                content.chapters.len(),
                self.area,
            );
        }
        self.chapter_weights = content.chapters.iter().map(chapter_weight).collect();
        self.content = Some(content);
        self.size_metrics();
        self.revision += 1;
    }

    fn size_metrics(&mut self) {
        if let Some(content) = &self.content {
            size_chapter_metrics(&mut self.chapters, content);
            for cached in &mut self.cached_layouts {
                size_chapter_metrics(&mut cached.chapters, content);
            }
        }
    }

    pub fn restore(
        &self,
        chapter: usize,
        blocks: usize,
    ) -> Option<(Vec<Option<BlockMetrics>>, PageIndex)> {
        let cached = self.chapters.get(chapter)?;
        (cached.metrics.len() == blocks).then(|| (cached.metrics.clone(), cached.index.clone()))
    }

    pub fn chapter_index(&self, chapter: usize) -> Option<&PageIndex> {
        self.chapters.get(chapter).map(|cached| &cached.index)
    }

    #[cfg(test)]
    pub fn has_cached_layout(&self, layout_key: u64) -> bool {
        self.layout_key == layout_key
            || self
                .cached_layouts
                .iter()
                .any(|entry| entry.layout_key == layout_key)
    }

    pub fn record_current(
        &mut self,
        chapter: usize,
        metrics: &[Option<BlockMetrics>],
        index: &PageIndex,
    ) {
        let Some(cached) = self.chapters.get_mut(chapter) else {
            return;
        };
        if cached.metrics.len() != metrics.len() {
            cached.metrics = vec![None; metrics.len()];
            cached.index = PageIndex::default();
        }
        for (saved, measured) in cached.metrics.iter_mut().zip(metrics) {
            if saved.is_none() && measured.is_some() {
                *saved = measured.clone();
            }
        }
        if cached.index.starts.len() != index.starts.len()
            || cached.index.complete != index.complete
        {
            cached.index = index.clone();
            self.revision += 1;
        }
        if self.complete() {
            self.capture_last_known_counts();
        }
    }

    /// Earlier chapters establish the exact global offset before later ones.
    pub fn next_work(
        &self,
        current: usize,
        preceding_only: bool,
    ) -> Option<(usize, usize, Arc<BookContent>)> {
        let content = self.content.as_ref()?;
        self.chapters
            .iter()
            .enumerate()
            .filter(|(chapter, _)| *chapter != current && (!preceding_only || *chapter < current))
            .find_map(|(chapter, pages)| {
                let block = pages.metrics.iter().position(Option::is_none)?;
                Some((chapter, block, content.clone()))
            })
    }

    pub fn record_block(
        &mut self,
        chapter: usize,
        block: usize,
        metric: BlockMetrics,
        height: f64,
    ) {
        let pages = &mut self.chapters[chapter];
        let previous = (pages.index.starts.len(), pages.index.complete);
        pages.metrics[block] = Some(metric);
        pages.index.advance(&pages.metrics, height);
        if previous != (pages.index.starts.len(), pages.index.complete) {
            self.revision += 1;
        }
        if self.complete() {
            self.capture_last_known_counts();
        }
    }

    /// Finds the next unmeasured block for an alternate (idle pre-warm) layout
    /// such as the opposite single/two-column mode. Prioritizes the current
    /// chapter first, then preceding chapters, then the remaining book.
    pub fn next_prewarm_work(
        &mut self,
        alt_layout_key: u64,
        alt_area: f64,
        current: usize,
    ) -> Option<(usize, usize, Arc<BookContent>)> {
        if alt_layout_key == 0 || alt_layout_key == self.layout_key {
            return None;
        }
        let content = self.content.as_ref()?.clone();
        let chapter_count = content.chapters.len();
        if chapter_count == 0 {
            return None;
        }
        let idx = if let Some(pos) = self
            .cached_layouts
            .iter()
            .position(|entry| entry.layout_key == alt_layout_key)
        {
            pos
        } else {
            let mut chapters: Vec<ChapterPages> = (0..chapter_count)
                .map(|_| ChapterPages::default())
                .collect();
            size_chapter_metrics(&mut chapters, &content);
            self.store_cached_layout(CachedLayout {
                layout_key: alt_layout_key,
                area: alt_area,
                chapters,
            });
            self.cached_layouts.len() - 1
        };
        let entry = &mut self.cached_layouts[idx];
        if entry.chapters.len() != chapter_count {
            entry.chapters = (0..chapter_count)
                .map(|_| ChapterPages::default())
                .collect();
            size_chapter_metrics(&mut entry.chapters, &content);
        }
        if entry.complete() {
            return None;
        }
        let current = current.min(chapter_count - 1);
        let order = std::iter::once(current)
            .chain(0..current)
            .chain((current + 1)..chapter_count);
        for chapter in order {
            if let Some(block) = entry.chapters[chapter]
                .metrics
                .iter()
                .position(Option::is_none)
            {
                return Some((chapter, block, content));
            }
        }
        None
    }

    pub fn record_prewarm_block(
        &mut self,
        alt_layout_key: u64,
        chapter: usize,
        block: usize,
        metric: BlockMetrics,
        height: f64,
    ) {
        let Some(entry) = self
            .cached_layouts
            .iter_mut()
            .find(|entry| entry.layout_key == alt_layout_key)
        else {
            return;
        };
        let Some(pages) = entry.chapters.get_mut(chapter) else {
            return;
        };
        if block >= pages.metrics.len() {
            return;
        }
        pages.metrics[block] = Some(metric);
        pages.index.advance(&pages.metrics, height);
    }

    pub fn complete(&self) -> bool {
        !self.chapters.is_empty() && self.chapters.iter().all(|chapter| chapter.index.complete)
    }

    #[cfg(test)]
    pub fn summary(
        &self,
        chapter: usize,
        current: &PageIndex,
        anchor: PageAnchor,
        columns: usize,
    ) -> Option<Summary> {
        if chapter >= self.chapters.len()
            || self.chapters[..chapter]
                .iter()
                .any(|chapter| !chapter.index.complete)
        {
            return None;
        }
        let page = current.page_number(anchor)?;
        let before: usize = self.chapters[..chapter]
            .iter()
            .map(|chapter| chapter.index.starts.len())
            .sum();
        Some(Summary {
            current: before + page + 1,
            total: self.complete().then(|| {
                self.chapters
                    .iter()
                    .map(|chapter| chapter.index.starts.len())
                    .sum()
            }),
            pages_left_in_chapter: current
                .complete
                .then(|| current.starts.len().saturating_sub(page + columns)),
        })
    }

    fn reference_counts(&self) -> Option<(f64, Vec<usize>)> {
        if let Some(cached) = self
            .cached_layouts
            .iter()
            .rev()
            .find(|entry| entry.complete() && entry.chapters.len() == self.chapters.len())
        {
            return Some((cached.area, cached.page_counts()));
        }
        self.last_known_counts
            .as_ref()
            .filter(|(_, counts)| counts.len() == self.chapters.len())
            .cloned()
    }

    fn calibrated_weight_per_page(&self, chapter: usize, current: &PageIndex) -> Option<f64> {
        if self.chapter_weights.len() != self.chapters.len() {
            return None;
        }
        let mut total_weight = 0.0_f64;
        let mut total_pages = 0.0_f64;
        for (idx, pages) in self.chapters.iter().enumerate() {
            let index = if idx == chapter {
                current
            } else {
                &pages.index
            };
            if index.complete && !index.starts.is_empty() {
                total_weight += self.chapter_weights[idx] as f64;
                total_pages += index.starts.len() as f64;
            }
        }
        if total_pages > 0.0 {
            return Some((total_weight / total_pages).max(1.0));
        }
        // Before any single chapter completes, calibrate only once at least one
        // full page boundary exists so a single short heading line cannot
        // produce a wildly inflated page estimate.
        let completed_pages = current.starts.len().saturating_sub(1);
        if completed_pages >= 1 {
            let end_block = current.starts[completed_pages].block;
            if end_block > 0 {
                if let Some(content) = self.content.as_ref() {
                    if let Some(ch) = content.chapters.get(chapter) {
                        let (prefix_w, _) = block_weight_prefix(ch, end_block);
                        if prefix_w > 0 {
                            return Some((prefix_w as f64 / completed_pages as f64).max(1.0));
                        }
                    }
                }
            }
        }
        None
    }

    fn reference_scale(
        &self,
        chapter: usize,
        current: &PageIndex,
        ref_area: f64,
        ref_counts: &[usize],
    ) -> f64 {
        let mut new_sum = 0.0_f64;
        let mut old_sum = 0.0_f64;
        for (idx, pages) in self.chapters.iter().enumerate() {
            let index = if idx == chapter {
                current
            } else {
                &pages.index
            };
            if index.complete && !index.starts.is_empty() {
                new_sum += index.starts.len() as f64;
                old_sum += ref_counts[idx].max(1) as f64;
            }
        }
        if old_sum > 0.0 {
            (new_sum / old_sum).clamp(0.15, 6.0)
        } else if ref_area > 1.0 && self.area > 1.0 {
            // Geometric column area ratio predicts 1-col <-> 2-col scaling accurately
            // on Frame 1 before a single chapter finishes re-measuring.
            (ref_area / self.area).clamp(0.15, 6.0)
        } else {
            1.0
        }
    }

    /// Returns exact page numbers whenever measured, or smoothly calibrated
    /// estimates during reflow so switching single/two-column mode never stalls
    /// on placeholder dots (`…` / `Calculating pages…`).
    pub fn display_summary(
        &self,
        chapter: usize,
        current: &PageIndex,
        anchor: PageAnchor,
        columns: usize,
        block_count: usize,
    ) -> Option<DisplaySummary> {
        if chapter >= self.chapters.len() {
            return None;
        }
        let columns = columns.max(1);
        let reference = self.reference_counts();
        let ref_scale = reference
            .as_ref()
            .map(|(ref_area, counts)| self.reference_scale(chapter, current, *ref_area, counts));
        let weight_per_page = self.calibrated_weight_per_page(chapter, current);

        let estimate_chapter = |idx: usize| -> Option<(usize, bool)> {
            let index = if idx == chapter {
                current
            } else {
                &self.chapters[idx].index
            };
            if index.complete {
                return Some((index.starts.len().max(1), true));
            }
            if let (Some((_, ref_counts)), Some(scale)) = (&reference, ref_scale) {
                let est = ((ref_counts[idx].max(1) as f64) * scale).round().max(1.0) as usize;
                return Some((est.max(index.starts.len().max(1)), false));
            }
            if let Some(wpp) = weight_per_page {
                if let Some(&weight) = self.chapter_weights.get(idx) {
                    let est = ((weight as f64) / wpp).round().max(1.0) as usize;
                    return Some((est.max(index.starts.len().max(1)), false));
                }
            }
            None
        };

        let (chapter_total_opt, chapter_exact) = match estimate_chapter(chapter) {
            Some((total, exact)) => (Some(total), exact),
            None => (None, false),
        };

        let (page_in_chapter, in_chapter_exact) = if let Some(page) = current.page_number(anchor) {
            (page, true)
        } else if let Some(ch_total) = chapter_total_opt {
            let frac = if let Some(ch_content) = self
                .content
                .as_ref()
                .and_then(|content| content.chapters.get(chapter))
            {
                let (prefix, total) = block_weight_prefix(ch_content, anchor.block);
                prefix as f64 / total.max(1) as f64
            } else if block_count > 1 {
                (anchor.block.min(block_count - 1) as f64) / (block_count as f64)
            } else {
                0.0
            };
            let est_page =
                ((frac * ch_total as f64).floor() as usize).min(ch_total.saturating_sub(1));
            (est_page, false)
        } else {
            return None;
        };

        let mut before = 0usize;
        let mut before_exact = true;
        for idx in 0..chapter {
            let Some((count, exact)) = estimate_chapter(idx) else {
                return None;
            };
            before += count;
            before_exact &= exact;
        }

        let mut after = 0usize;
        let mut after_exact = true;
        let mut have_all_after = true;
        for idx in (chapter + 1)..self.chapters.len() {
            if let Some((count, exact)) = estimate_chapter(idx) {
                after += count;
                after_exact &= exact;
            } else {
                have_all_after = false;
                after_exact = false;
                break;
            }
        }

        let current_page = before + page_in_chapter + 1;
        let total = chapter_total_opt
            .filter(|_| have_all_after)
            .map(|ch_total| (before + ch_total + after).max(current_page));
        let pages_left_in_chapter =
            chapter_total_opt.map(|ch_total| ch_total.saturating_sub(page_in_chapter + columns));

        Some(DisplaySummary {
            current: current_page,
            total,
            pages_left_in_chapter,
            current_exact: before_exact && in_chapter_exact,
            total_exact: before_exact && chapter_exact && after_exact && self.complete(),
            chapter_exact: chapter_exact && in_chapter_exact,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured_pages(count: usize) -> (Vec<Option<BlockMetrics>>, PageIndex) {
        let metrics = vec![
            Some(BlockMetrics {
                height: 100.0,
                boundaries: vec![],
                keep_together: false
            });
            count
        ];
        let mut index = PageIndex::default();
        index.advance(&metrics, 100.0);
        (metrics, index)
    }

    #[test]
    fn next_chapter_continues_at_26_despite_different_paragraph_density() {
        let mut book = BookPages::default();
        book.configure(1, 10, 2);
        let (first_metrics, first_index) = measured_pages(25);
        book.record_current(0, &first_metrics, &first_index);
        let (second_metrics, second_index) = measured_pages(16);
        book.record_current(1, &second_metrics, &second_index);
        assert_eq!(
            book.summary(1, &second_index, PageAnchor::default(), 2),
            Some(Summary {
                current: 26,
                total: Some(41),
                pages_left_in_chapter: Some(14),
            })
        );
    }

    #[test]
    fn current_page_does_not_wait_for_the_rest_of_the_chapter_or_book() {
        let mut book = BookPages::default();
        book.configure(1, 10, 2);
        let mut metrics = vec![None; 100];
        metrics[0] = Some(BlockMetrics {
            height: 100.0,
            boundaries: vec![],
            keep_together: false,
        });
        let mut index = PageIndex::default();
        index.advance(&metrics, 100.0);
        assert_eq!(
            book.summary(0, &index, PageAnchor::default(), 1),
            Some(Summary {
                current: 1,
                total: None,
                pages_left_in_chapter: None,
            })
        );
    }

    #[test]
    fn layout_change_invalidates_exact_counts_and_chapter_switch_does_not() {
        let mut book = BookPages::default();
        book.configure(1, 10, 1);
        let (metrics, index) = measured_pages(25);
        book.record_current(0, &metrics, &index);
        book.configure(1, 10, 1);
        assert!(book.complete());
        assert!(book.restore(0, 25).unwrap().1.complete);
        book.configure(1, 11, 1);
        assert!(!book.complete());
    }

    #[test]
    fn toggling_back_to_a_recent_column_layout_restores_exact_pages_immediately() {
        let mut book = BookPages::default();
        book.configure_with_area(1, 100, 2, 600_000.0);
        let (m0_one, i0_one) = measured_pages(10);
        let (m1_one, i1_one) = measured_pages(8);
        book.record_current(0, &m0_one, &i0_one);
        book.record_current(1, &m1_one, &i1_one);
        assert!(book.complete());

        // Switch to 2-column layout (narrower area -> ~2x pages).
        book.configure_with_area(1, 200, 2, 300_000.0);
        assert!(!book.complete());
        // Before a single block of 2-column finishes measuring, display_summary
        // immediately provides a calibrated proportional estimate (no `…` stall).
        let instant = book
            .display_summary(1, &PageIndex::default(), PageAnchor::default(), 2, 8)
            .expect("calibrated estimate on Frame 1");
        assert_eq!(instant.current, 21);
        assert_eq!(instant.total, Some(36));
        assert_eq!(instant.pages_left_in_chapter, Some(14));
        assert!(!instant.current_exact);

        let (m0_two, i0_two) = measured_pages(20);
        let (m1_two, i1_two) = measured_pages(16);
        book.record_current(0, &m0_two, &i0_two);
        book.record_current(1, &m1_two, &i1_two);
        assert!(book.complete());

        // Toggle back to 1-column: exact measured cache restores instantaneously.
        book.configure_with_area(1, 100, 2, 600_000.0);
        assert!(book.complete());
        let (_, restored_idx) = book.restore(1, 8).unwrap();
        let exact = book
            .display_summary(1, &restored_idx, PageAnchor::default(), 1, 8)
            .unwrap();
        assert_eq!(exact.current, 11);
        assert_eq!(exact.total, Some(18));
        assert_eq!(exact.pages_left_in_chapter, Some(7));
        assert!(exact.current_exact && exact.total_exact && exact.chapter_exact);
    }

    #[test]
    fn idle_prewarm_populates_alternate_column_layout_for_instant_first_switch() {
        let mut book = BookPages::default();
        book.set_content(Arc::new(BookContent {
            key: 7,
            chapters: vec![
                ChapterContent {
                    paragraphs: vec!["<p>Ch0</p>".into(); 3],
                    codes: vec![None; 3],
                },
                ChapterContent {
                    paragraphs: vec!["<p>Ch1</p>".into(); 2],
                    codes: vec![None; 2],
                },
            ],
        }));
        book.configure_with_area(7, 100, 2, 600_000.0);
        let (m0, i0) = measured_pages(3);
        let (m1, i1) = measured_pages(2);
        book.record_current(0, &m0, &i0);
        book.record_current(1, &m1, &i1);
        assert!(book.complete());

        // Pre-warm alternate layout (200) while reading chapter 1: chapter 1 is prioritized first.
        let mut order = Vec::new();
        while let Some((chapter, block, _)) = book.next_prewarm_work(200, 300_000.0, 1) {
            order.push((chapter, block));
            book.record_prewarm_block(
                200,
                chapter,
                block,
                BlockMetrics {
                    height: 100.0,
                    boundaries: vec![],
                    keep_together: false,
                },
                50.0,
            );
        }
        assert_eq!(order, vec![(1, 0), (1, 1), (0, 0), (0, 1), (0, 2)]);

        // First-ever switch to layout 200 is already 100% complete!
        book.configure_with_area(7, 200, 2, 300_000.0);
        assert!(book.complete());
        let (_, idx1) = book.restore(1, 2).unwrap();
        assert_eq!(
            book.summary(1, &idx1, PageAnchor::default(), 2),
            Some(Summary {
                current: 7,
                total: Some(10),
                pages_left_in_chapter: Some(2),
            })
        );
    }

    #[test]
    fn content_key_change_invalidates_cached_layouts_but_keeps_same_book_estimate() {
        let mut book = BookPages::default();
        book.configure_with_area(1, 100, 2, 400_000.0);
        let (m0, i0) = measured_pages(10);
        let (m1, i1) = measured_pages(5);
        book.record_current(0, &m0, &i0);
        book.record_current(1, &m1, &i1);

        // Simulate marking a word known (content_key bumps 1 -> 2, same 2 chapters).
        book.configure_with_area(2, 100, 2, 400_000.0);
        assert!(!book.complete());
        assert!(book.summary(1, &i1, PageAnchor::default(), 1).is_none());
        // Display summary keeps smooth non-blinking numbers while recount runs.
        let smooth = book
            .display_summary(1, &i1, PageAnchor::default(), 1, 5)
            .unwrap();
        assert_eq!(smooth.current, 11);
        assert_eq!(smooth.total, Some(15));
        assert_eq!(smooth.pages_left_in_chapter, Some(4));
        assert!(smooth.chapter_exact);
        assert!(!smooth.current_exact);
    }

    #[test]
    fn preparation_before_first_draw_survives_layout_configuration() {
        let mut book = BookPages::default();
        book.set_content(Arc::new(BookContent {
            key: 1,
            chapters: vec![ChapterContent {
                paragraphs: vec!["<p>Text</p>".into()],
                codes: vec![None],
            }],
        }));
        book.configure(1, 10, 1);
        assert_eq!(
            book.next_work(1, true)
                .map(|(chapter, block, _)| (chapter, block)),
            Some((0, 0))
        );
        let (metrics, index) = measured_pages(1);
        book.record_current(0, &metrics, &index);
        book.configure(2, 10, 1);
        assert!(!book.complete());
        assert!(book.next_work(1, true).is_none());
    }

    #[test]
    fn a_late_chapter_waits_for_measured_offsets_and_reuses_them_when_going_back() {
        let mut book = BookPages::default();
        book.configure(1, 10, 3);
        let (metrics, index) = measured_pages(4);
        book.record_current(2, &metrics, &index);
        assert!(book.summary(2, &index, PageAnchor::default(), 2).is_none());
        let (first, first_index) = measured_pages(3);
        let (second, second_index) = measured_pages(2);
        book.record_current(0, &first, &first_index);
        book.record_current(1, &second, &second_index);
        assert_eq!(
            book.summary(2, &index, PageAnchor::default(), 2)
                .unwrap()
                .current,
            6
        );
        let (_, restored) = book.restore(1, 2).unwrap();
        assert_eq!(
            book.summary(1, &restored, PageAnchor::default(), 2)
                .unwrap()
                .current,
            4
        );
    }

    #[test]
    fn fresh_book_mid_chapter_calibrates_from_completed_pages_without_heading_spike() {
        let mut book = BookPages::default();
        let make_chapter = |blocks: usize| ChapterContent {
            paragraphs: (0..blocks)
                .map(|i| format!("<p>{}</p>", "word ".repeat(20 + (i % 3))))
                .collect(),
            codes: vec![None; blocks],
        };
        book.set_content(Arc::new(BookContent {
            key: 7,
            chapters: vec![make_chapter(10), make_chapter(10), make_chapter(10)],
        }));
        book.configure_with_area(7, 100, 3, 500_000.0);

        // Only block 0 measured (not yet a completed page boundary): must NOT
        // emit a wildly inflated estimate from an incomplete first page.
        let mut partial = vec![None; 10];
        partial[0] = Some(BlockMetrics {
            height: 24.0,
            boundaries: vec![],
            keep_together: false,
        });
        let mut partial_idx = PageIndex::default();
        partial_idx.advance(&partial, 100.0);
        assert!(partial_idx.starts.len() <= 1);
        assert!(book
            .display_summary(1, &partial_idx, PageAnchor::default(), 1, 10)
            .is_none());

        // Even with a single full page measured (`starts.len() == 1`, `starts = [(0,0)]`)
        // before the next page boundary is discovered, we still wait until `starts.len() >= 2`.
        partial[0] = Some(BlockMetrics {
            height: 100.0,
            boundaries: vec![],
            keep_together: false,
        });
        partial_idx = PageIndex::default();
        partial_idx.advance(&partial, 100.0);
        assert_eq!(partial_idx.starts.len(), 1);
        assert!(book
            .display_summary(1, &partial_idx, PageAnchor::default(), 1, 10)
            .is_none());

        // Once 2 full pages are measured (`starts.len() >= 3`), calibration kicks in smoothly.
        for block in &mut partial[0..4] {
            *block = Some(BlockMetrics {
                height: 100.0,
                boundaries: vec![],
                keep_together: false,
            });
        }
        let mut idx = PageIndex::default();
        idx.advance(&partial, 100.0);
        assert!(idx.starts.len() >= 3);
        let est = book
            .display_summary(1, &idx, PageAnchor::default(), 1, 10)
            .expect("calibrated estimate once full page boundaries exist");
        // Each chapter has 10 uniform blocks -> ~10 pages per chapter -> chapter 1 starts near page 11 of 30.
        assert!((9..=13).contains(&est.current), "est={est:?}");
        assert!(
            est.total.is_some_and(|total| (26..=34).contains(&total)),
            "est={est:?}"
        );
        assert!(!est.current_exact);
    }

    #[test]
    fn lru_cache_bounds_retained_layouts_and_tracks_hits() {
        let mut book = BookPages::default();
        let (m, idx) = measured_pages(5);
        for key in 1..=6u64 {
            book.configure_with_area(1, key, 1, 400_000.0);
            book.record_current(0, &m, &idx);
        }
        // Active layout is 6, plus at most MAX_CACHED_LAYOUTS (4) recent layouts: 5, 4, 3, 2.
        assert!(book.has_cached_layout(6));
        assert!(book.has_cached_layout(5));
        assert!(book.has_cached_layout(2));
        assert!(!book.has_cached_layout(1));
    }
}
