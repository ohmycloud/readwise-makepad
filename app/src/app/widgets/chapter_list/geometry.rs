//! Paged-reader layout state, selection/highlight rectangle normalization,
//! and visual row pagination cuts.

use crate::app::*;

#[derive(Default)]
pub struct ReaderPagedState {
    pub active: bool,
    pub signature: u64,
    pub content_version: u64,
    pub scroll_chapter: Option<usize>,
    pub layout: crate::reader_columns::ColumnLayout,
    pub metrics: Vec<Option<crate::reader_columns::BlockMetrics>>,
    pub anchor: crate::reader_columns::PageAnchor,
    pub next: crate::reader_columns::PageAnchor,
    pub drawn: Vec<(usize, WidgetRef, Rect)>,
    pub page_index: crate::reader_columns::PageIndex,
    pub pending_source: Option<(usize, usize)>,
    pub requested_source: Option<(usize, usize)>,
    // The logical reading point survives line/page rounding during reflow.
    // Never recapture it from the (possibly earlier) projected page start.
    pub reflow_source: Option<(usize, usize)>,
    pub scroll_gesture: crate::reader_scroll::ScrollGesture,
    pub measure_frame: NextFrame,
    pub requested_last_page: bool,
    pub extend_selection_after_draw: bool,
    pub spread_ready: bool,
    pub visible_pages: usize,
    pub needs_page_alignment: bool,
    // Coalesce a burst into one further turn, rather than dropping the input
    // or replaying a long wheel-event backlog after the reader stops scrolling.
    pub pending_turn: Option<bool>,
    pub turn_history: Vec<crate::reader_columns::PageAnchor>,
}

impl ReaderPagedState {
    pub fn source_anchor(
        &self,
        block: usize,
        scroll: f64,
        content_version: u64,
    ) -> Option<(usize, usize)> {
        self.requested_source.or(self.pending_source).or_else(|| {
            (self.content_version == content_version)
                .then(|| {
                    self.reflow_source.or_else(|| {
                        self.metrics
                            .get(block)
                            .and_then(Option::as_ref)
                            .filter(|metric| scroll >= -0.5 || !metric.boundaries.is_empty())
                            .map(|metric| (block, metric.source_at((-scroll).max(0.0))))
                    })
                })
                .flatten()
        })
    }

    pub fn source_location(
        &self,
        block: usize,
        scroll: f64,
        content_version: u64,
    ) -> Option<(usize, f64, usize)> {
        let (source_block, source) = self.source_anchor(block, scroll, content_version)?;
        let scroll = if source_block == block {
            scroll
        } else {
            self.metrics
                .get(source_block)
                .and_then(Option::as_ref)
                .map_or(0.0, |metric| -metric.y_at(source))
        };
        Some((source_block, scroll, source))
    }

    pub fn begin_reflow(
        &mut self,
        anchor: crate::reader_columns::PageAnchor,
        content_version: u64,
    ) {
        let requested = self.requested_source.take();
        let source = requested.or_else(|| {
            (self.active && self.content_version == content_version)
                .then(|| self.source_anchor(anchor.block, -anchor.y, content_version))
                .flatten()
        });
        self.reflow_source = source;
        self.pending_source = source;
    }

    pub fn did_navigate(&mut self) {
        self.reflow_source = None;
        self.pending_source = None;
        self.requested_source = None;
    }

    pub fn page_ready(&self) -> bool {
        self.spread_ready && !self.requested_last_page && self.pending_source.is_none()
    }

    pub fn take_pending_turn(&mut self, animating: bool) -> Option<bool> {
        if animating || !self.page_ready() {
            return None;
        }
        if self.pending_turn == Some(false)
            && self.turn_history.is_empty()
            && self.page_index.containing(self.anchor).is_none()
        {
            return None;
        }
        self.pending_turn.take()
    }
}

#[derive(Debug)]
pub struct ReaderPageTurn(pub bool);

#[derive(Debug)]
pub struct ReaderToolbarTap;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct ReaderRangeGeometryKey {
    pub chapter: usize,
    pub block: usize,
    pub start: usize,
    pub end: usize,
    pub viewport_width_half_px: i64,
    pub font_size_bits: u32,
    pub line_spacing_bits: u32,
    pub font_kind: u8,
    pub source_hash: u64,
}

pub fn reader_source_hash(source: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}

pub fn reader_range_geometry_key(
    chapter: usize,
    block: usize,
    range: (usize, usize),
    viewport_width: f64,
    font_size: f32,
    line_spacing: f32,
    font: ReaderFont,
    source: &str,
) -> ReaderRangeGeometryKey {
    ReaderRangeGeometryKey {
        chapter,
        block,
        start: range.0,
        end: range.1,
        viewport_width_half_px: (viewport_width * 2.0).round() as i64,
        font_size_bits: font_size.to_bits(),
        line_spacing_bits: line_spacing.to_bits(),
        font_kind: font.index() as u8,
        source_hash: reader_source_hash(source),
    }
}

pub fn reader_geometry_width_is_stable(before: f64, after: f64) -> bool {
    before > 0.0 && after > 0.0 && (before - after).abs() <= 0.5
}

pub fn reader_geometry_capture_policy(
    probe: Option<(usize, usize)>,
    current: Option<(usize, usize)>,
    width_stable: bool,
) -> (bool, bool) {
    // Live selection is always drawn immediately. Only reuse across frames is
    // gated on layout stability.
    (current.is_some() && probe == current, width_stable)
}

/// Read the rectangle instances that TextFlow just submitted through its
/// transparent DrawColor batch. This uses public draw-batch metadata and never
/// reaches into TextFlow's private SelectionTracker.
pub fn captured_draw_color_rects(cx: &Cx2d, draw: &DrawColor) -> Vec<Rect> {
    let Some(many) = draw.draw_super.many_instances.as_ref() else {
        return Vec::new();
    };
    let Some(shader_id) = draw.draw_super.draw_vars.draw_shader_id else {
        return Vec::new();
    };
    let mapping = &cx.draw_shaders[shader_id.index].mapping;
    let (Some(rect_pos), Some(rect_size)) = (mapping.rect_pos, mapping.rect_size) else {
        return Vec::new();
    };
    let stride = mapping.instances.total_slots;
    if stride == 0 {
        return Vec::new();
    }
    let start = many.instance_area.instance_offset;
    if start >= many.instances.len() {
        return Vec::new();
    }
    let mut rects = Vec::new();
    for base in (start..many.instances.len()).step_by(stride) {
        if base + rect_size + 1 >= many.instances.len()
            || base + rect_pos + 1 >= many.instances.len()
        {
            break;
        }
        let rect = Rect {
            pos: dvec2(
                many.instances[base + rect_pos] as f64,
                many.instances[base + rect_pos + 1] as f64,
            ),
            size: dvec2(
                many.instances[base + rect_size] as f64,
                many.instances[base + rect_size + 1] as f64,
            ),
        };
        if rect.size.x > 0.0 && rect.size.y > 0.0 {
            rects.push(rect);
        }
    }
    rects
}

#[derive(Clone, Copy, Debug)]
pub struct ReaderSelectionLine {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub max_height: f64,
}

/// Group TextFlow's per-run rectangles without changing their vertical bounds.
/// Raised ruby and other rich runs can extend above the ordinary text on a row.
pub fn rich_selection_lines(rects: &[Rect]) -> Vec<ReaderSelectionLine> {
    let mut lines: Vec<ReaderSelectionLine> = Vec::new();
    for rect in rects
        .iter()
        .copied()
        .filter(|rect| rect.size.x > 0.0 && rect.size.y > 0.0)
    {
        let right = rect.pos.x + rect.size.x;
        let bottom = rect.pos.y + rect.size.y;
        if let Some(line) = lines.last_mut() {
            let center = rect.pos.y + rect.size.y * 0.5;
            let line_center = (line.top + line.bottom) * 0.5;
            let vertical_tolerance = line.max_height.max(rect.size.y) * 1.05;
            let continues_horizontally = rect.pos.x + 3.0 >= line.right;
            if continues_horizontally && (center - line_center).abs() <= vertical_tolerance {
                line.left = line.left.min(rect.pos.x);
                line.right = line.right.max(right);
                line.top = line.top.min(rect.pos.y);
                line.bottom = line.bottom.max(bottom);
                line.max_height = line.max_height.max(rect.size.y);
                continue;
            }
        }
        lines.push(ReaderSelectionLine {
            left: rect.pos.x,
            right,
            top: rect.pos.y,
            bottom,
            max_height: rect.size.y,
        });
    }

    lines
}

/// Merge TextFlow's per-run selection rectangles into visual lines.
///
/// The painted selection is bottom-aligned and fills spaces between runs and
/// rows. These adjusted rectangles are unsuitable as page clipping boundaries.
pub fn normalize_rich_selection_rects(rects: &[Rect]) -> Vec<Rect> {
    let mut lines = rich_selection_lines(rects);
    // A ruby/italic fragment may be vertically raised, while neighboring prose
    // gives the real baseline. Bottom-align every fragment merged into that line.
    for line in &mut lines {
        line.top = line.bottom - line.max_height;
    }

    // Every adjacent pair must use the exact same boundary. A tall annotation
    // can make the raw glyph bands overlap; expanding each row back to its own
    // raw bounds would then paint that overlap twice as a darker stripe.
    let boundaries: Vec<f64> = lines
        .windows(2)
        .map(|pair| {
            let upper_center = (pair[0].top + pair[0].bottom) * 0.5;
            let lower_center = (pair[1].top + pair[1].bottom) * 0.5;
            (upper_center + lower_center) * 0.5
        })
        .collect();

    let mut out = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let top = index
            .checked_sub(1)
            .and_then(|previous| boundaries.get(previous).copied())
            .unwrap_or(line.top - 2.0);
        let bottom = boundaries.get(index).copied().unwrap_or(line.bottom + 2.0);
        out.push(Rect {
            pos: dvec2(line.left, top),
            size: dvec2((line.right - line.left).max(1.0), (bottom - top).max(1.0)),
        });
    }
    out
}

// The same displaced owner can belong to two non-contiguous source tails.
// Union same-colour paint before alpha blending, never tint that owner twice.
pub fn disjoint_highlight_paint(paint: Vec<(Vec4f, Rect)>) -> Vec<(Vec4f, Rect)> {
    let mut out: Vec<(Vec4f, Rect)> = Vec::new();
    for (color, rect) in paint {
        let mut pieces = vec![rect];
        for (_, old) in out.iter().filter(|(old_color, _)| *old_color == color) {
            pieces = pieces
                .into_iter()
                .flat_map(|r| {
                    let left = r.pos.x.max(old.pos.x);
                    let top = r.pos.y.max(old.pos.y);
                    let right = (r.pos.x + r.size.x).min(old.pos.x + old.size.x);
                    let bottom = (r.pos.y + r.size.y).min(old.pos.y + old.size.y);
                    if right <= left || bottom <= top {
                        return vec![r];
                    }
                    [
                        (r.pos.x, r.pos.y, r.size.x, top - r.pos.y),
                        (r.pos.x, bottom, r.size.x, r.pos.y + r.size.y - bottom),
                        (r.pos.x, top, left - r.pos.x, bottom - top),
                        (right, top, r.pos.x + r.size.x - right, bottom - top),
                    ]
                    .into_iter()
                    .filter(|(_, _, w, h)| *w > 0. && *h > 0.)
                    .map(|(x, y, w, h)| Rect {
                        pos: dvec2(x, y),
                        size: dvec2(w, h),
                    })
                    .collect()
                })
                .collect();
            if pieces.is_empty() {
                break;
            }
        }
        out.extend(pieces.into_iter().map(|rect| (color, rect)));
    }
    out
}

// Keep a displaced formula proxy from bridging an unselected stretch of prose.
// Vertical bands still use the same paragraph painter; only real horizontal
// gaps (larger than a normal space) are retained inside that band.
pub fn normalize_math_selection_rects(rects: &[Rect]) -> Vec<Rect> {
    let bands = normalize_rich_selection_rects(rects);
    let mut pieces = vec![Vec::<(f64, f64)>::new(); bands.len()];
    for rect in rects {
        let center = rect.pos.y + rect.size.y * 0.5;
        if let Some((i, _)) = bands.iter().enumerate().min_by(|(_, a), (_, b)| {
            (a.pos.y + a.size.y * 0.5 - center)
                .abs()
                .total_cmp(&(b.pos.y + b.size.y * 0.5 - center).abs())
        }) {
            pieces[i].push((rect.pos.x, rect.pos.x + rect.size.x));
        }
    }
    bands
        .into_iter()
        .zip(pieces)
        .flat_map(|(band, mut pieces)| {
            pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut spans: Vec<(f64, f64)> = Vec::new();
            for (left, right) in pieces {
                if let Some(last) = spans.last_mut().filter(|last| left <= last.1 + 2.) {
                    last.1 = last.1.max(right);
                } else {
                    spans.push((left, right));
                }
            }
            spans.into_iter().map(move |(left, right)| Rect {
                pos: dvec2(left, band.pos.y),
                size: dvec2(right - left, band.size.y),
            })
        })
        .collect()
}

/// Return cuts between the actual TextFlow row boxes. TextFlow adds 2px above
/// and below every selection rectangle; retaining that highlight padding can
/// make adjacent rows appear to overlap and leave pagination with no cuts.
pub fn reader_pagination_rows(rects: &[Rect]) -> Vec<(f64, DVec2)> {
    const SELECTION_PADDING: f64 = 2.0;
    let lines = reader_visual_row_bands(
        rects.iter().copied().map(|rect| (rect, 0)),
        SELECTION_PADDING,
    );
    lines
        .windows(2)
        .filter_map(|pair| {
            let upper = pair[0].0;
            let lower = pair[1].0;
            let gap = lower.top - upper.bottom;
            (gap >= 0.0).then(|| {
                (
                    // Leave most of the gap with the following row so its
                    // raised ruby label stays on the same page as its word.
                    upper.bottom + gap.min(4.0) * 0.5,
                    dvec2(
                        lower.left + (lower.right - lower.left).min(1.0) * 0.5,
                        lower.top + (lower.bottom - lower.top) * 0.5,
                    ),
                )
            })
        })
        .collect()
}

/// TextFlow emits runs in document order. A run can paint several rows before
/// the next run returns to an earlier visual row, so pagination must union
/// their vertical ink bands before choosing any cut.
pub fn reader_visual_row_bands(
    rows: impl Iterator<Item = (Rect, usize)>,
    padding: f64,
) -> Vec<(ReaderSelectionLine, usize)> {
    let mut rows: Vec<_> = rows
        .filter_map(|(rect, source)| {
            let top = rect.pos.y + padding;
            let bottom = rect.pos.y + rect.size.y - padding;
            (rect.size.x > 0.0 && bottom > top).then_some((rect, source, top, bottom))
        })
        .collect();
    rows.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.pos.x.total_cmp(&b.0.pos.x)));
    let mut lines: Vec<(ReaderSelectionLine, usize)> = Vec::new();
    for (rect, source, top, bottom) in rows {
        let right = rect.pos.x + rect.size.x;
        if let Some((line, first_source)) = lines.last_mut() {
            if top < line.bottom - 0.5 {
                line.left = line.left.min(rect.pos.x);
                line.right = line.right.max(right);
                line.top = line.top.min(top);
                line.bottom = line.bottom.max(bottom);
                line.max_height = line.max_height.max(bottom - top);
                *first_source = (*first_source).min(source);
                continue;
            }
        }
        lines.push((
            ReaderSelectionLine {
                left: rect.pos.x,
                right,
                top,
                bottom,
                max_height: bottom - top,
            },
            source,
        ));
    }
    lines
}

pub fn reader_painted_page_cuts(rows: &[(Rect, usize)]) -> Vec<(f64, usize)> {
    let lines = reader_visual_row_bands(rows.iter().copied(), 0.0);
    lines
        .windows(2)
        .filter_map(|pair| {
            let (upper, _) = pair[0];
            let (lower, source) = pair[1];
            let gap = lower.top - upper.bottom;
            // Ruby is painted above the word's row box; keep that space on the
            // next page rather than cutting halfway through the line gap.
            (gap >= 0.0).then_some((upper.bottom + gap.min(4.0) * 0.5, source))
        })
        .collect()
}

pub fn reader_block_visual_height(layout_height: f64, painted_bottom: f64) -> f64 {
    if painted_bottom > layout_height {
        painted_bottom + 1.0
    } else {
        layout_height
    }
}

pub fn reader_fallback_source_index(native: usize, native_len: usize, source_len: usize) -> usize {
    if native_len == 0 {
        return 0;
    }
    ((native.min(native_len) as f64 / native_len as f64) * source_len as f64) as usize
}

/// Filters and clamps a single visual line's highlight/selection rectangle against
/// the active paged fragment's vertical clip bounds.
///
/// Normalized highlight bands extend a few pixels beyond the glyph row (and to
/// inter-row midpoints), which can cross a paragraph page-break boundary. A line
/// whose vertical center lies outside `clip` belongs to an adjacent page and must
/// not bleed a thin sliver onto this page.
pub fn reader_rect_in_page_clip(rect: Rect, clip: Rect) -> Option<Rect> {
    if rect.size.x <= 0.0 || rect.size.y <= 0.0 || clip.size.y <= 0.0 {
        return None;
    }
    let rect_top = rect.pos.y;
    let rect_bottom = rect.pos.y + rect.size.y;
    let clip_top = clip.pos.y;
    let clip_bottom = clip.pos.y + clip.size.y;
    let spans_whole_clip = rect_top < clip_top && rect_bottom > clip_bottom;
    let center_y = (rect_top + rect_bottom) * 0.5;
    if !spans_whole_clip && (center_y < clip_top || center_y > clip_bottom) {
        return None;
    }
    let top = rect_top.max(clip_top);
    let bottom = rect_bottom.min(clip_bottom);
    (bottom > top).then_some(Rect {
        pos: dvec2(rect.pos.x, top),
        size: dvec2(rect.size.x, bottom - top),
    })
}

pub fn rects_relative_to(rects: &[Rect], origin: DVec2) -> Vec<Rect> {
    rects
        .iter()
        .map(|rect| Rect {
            pos: rect.pos - origin,
            size: rect.size,
        })
        .collect()
}

pub struct UnifiedReaderLayout {
    pub laidout: Rc<LaidoutText>,
    pub origin: DVec2,
    pub font_scale: f32,
    pub text_len: usize,
}

/// 把每行的选区扩展到相邻字形框之间的中线。相邻两行选中时，前一行的
/// bottom 与后一行的 top 因而完全相同，不会在行距中留下未着色的细缝。
#[cfg(test)]
pub fn visual_selection_row_bounds(
    previous_glyph_bottom: Option<f32>,
    glyph_top: f32,
    glyph_bottom: f32,
    next_glyph_top: Option<f32>,
    edge_padding: f32,
) -> (f32, f32) {
    let top = previous_glyph_bottom
        .map(|previous_bottom| (previous_bottom + glyph_top) * 0.5)
        .unwrap_or(glyph_top - edge_padding);
    let bottom = next_glyph_top
        .map(|next_top| (glyph_bottom + next_top) * 0.5)
        .unwrap_or(glyph_bottom + edge_padding);
    (top.min(glyph_top), bottom.max(glyph_bottom))
}

/// Html/TextFlow 的 Area 在含自定义内联 widget（例如 RubyWord）时可能只反映
/// 当前已使用的内容宽度。阅读段落自身是 Fill，统一命中/着色必须以宿主段落的
/// 右边界为准，否则纯文本覆盖层会比正文更早换行，只覆盖视觉行的左半段。
pub fn reader_markup_available_width(
    host_rect: Rect,
    html_rect: Rect,
    padding_left: f64,
    padding_right: f64,
) -> f32 {
    let host_right = host_rect.pos.x + host_rect.size.x;
    let html_right = html_rect.pos.x + html_rect.size.x;
    let content_right = host_right.max(html_right);
    (content_right - html_rect.pos.x - padding_left - padding_right).max(1.0) as f32
}
