//! v9 PDF reader polish: document-relative heading repair, expanded monospace
//! code block reconstruction (TeXGyreCursor/CMTT/LMMono/etc.), running
//! header/footer & page-number removal, first-line paragraph indent splitting,
//! soft-hyphen removal, and dictionary-guided line-break de-hyphenation.
use super::{
    content::{self, escape},
    headings::BlockTarget,
    reflow::POINT_PACK,
};
use crate::{
    books::epub_meta::split_blocks,
    vocab::{annotate::rendered_text, dictionary},
};
use pdf_oxide::{layout::TextSpan, PdfDocument};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) struct PolishRepair {
    pub html: String,
    pub maps: Vec<BlockTarget>,
}

#[derive(Clone, Debug)]
pub(super) struct DocumentStats {
    pub body_font_size: f32,
    /// Normalized font names proved mathematically fixed-pitch (wide/narrow glyph
    /// advance width ratio within 0.92..=1.08) across sampled pages.
    pub monospace_fonts: HashSet<String>,
    /// Digit-normalized margin line templates repeating across >= 3 sampled pages.
    pub repeated_margin_templates: HashSet<String>,
}

fn normalize_font_key(font_name: &str) -> String {
    // Strip standard 6-uppercase-letter PDF subset prefix (`ABCDEF+FontName` -> `fontname`).
    let stripped = match font_name.split_once('+') {
        Some((prefix, rest))
            if prefix.len() == 6 && prefix.bytes().all(|b| b.is_ascii_uppercase()) =>
        {
            rest
        }
        _ => font_name,
    };
    stripped.to_ascii_lowercase()
}

fn normalize_margin_template(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_digits = false;
    for ch in text.trim().chars() {
        if ch.is_ascii_digit() {
            if !in_digits {
                out.push('#');
                in_digits = true;
            }
        } else if ch.is_whitespace() {
            in_digits = false;
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            in_digits = false;
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out.trim().to_string()
}

fn median_f32(vals: &mut [f32]) -> Option<f32> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    Some(vals[vals.len() / 2])
}

fn is_narrow_ascii(c: char) -> bool {
    matches!(c, 'i' | 'l' | 'I' | 't' | 'f' | '1' | '.' | ',' | ':' | ';')
}

fn is_wide_ascii(c: char) -> bool {
    matches!(c, 'm' | 'w' | 'M' | 'W' | 'e' | 'o' | 'a' | 'n' | 'H' | 'D')
}

impl DocumentStats {
    pub(super) fn collect(doc: &PdfDocument) -> Self {
        let count = doc.page_count().unwrap_or(0);
        if count == 0 {
            return Self {
                body_font_size: 11.0,
                monospace_fonts: HashSet::new(),
                repeated_margin_templates: HashSet::new(),
            };
        }
        // Sample up to ~36 evenly distributed pages (covering both odd and even pages).
        let step = (count / 36).max(1);
        let mut sampled_pages: Vec<usize> = (0..count).step_by(step).collect();
        // Ensure we include odd/even parity if step is even and count >= 4.
        if step % 2 == 0 && count >= 4 {
            let extra: Vec<usize> = (1..count).step_by(step * 2).take(12).collect();
            sampled_pages.extend(extra);
            sampled_pages.sort_unstable();
            sampled_pages.dedup();
        }

        // Pass 1: Measure per-font character share and glyph advance width ratios
        // to identify secondary fixed-pitch (monospace) code fonts mathematically.
        let mut font_samples: HashMap<String, (Vec<f32>, Vec<f32>)> = HashMap::new();
        let mut font_char_totals: HashMap<String, usize> = HashMap::new();
        let mut total_doc_chars = 0usize;
        let mut page_spans_cache: Vec<(usize, (f32, f32), Vec<TextSpan>)> =
            Vec::with_capacity(sampled_pages.len());

        for &page in &sampled_pages {
            let Ok(spans) = doc.extract_spans(page) else {
                continue;
            };
            let (_, my, _, mh) = doc.get_page_media_box(page).unwrap_or((0.0, 0.0, 0.0, 0.0));
            for s in &spans {
                if !s.font_size.is_finite()
                    || s.font_size < 5.0
                    || s.rotation_degrees.abs() > 0.1
                    || s.wmode != 0
                {
                    continue;
                }
                let chars: Vec<char> = s.text.chars().collect();
                let key = normalize_font_key(&s.font_name);
                let non_ws = chars.iter().filter(|c| !c.is_whitespace()).count();
                *font_char_totals.entry(key.clone()).or_default() += non_ws;
                total_doc_chars += non_ws;
                if s.char_widths.len() == chars.len() && chars.len() >= 3 {
                    let sum_w: f32 = s.char_widths.iter().copied().sum();
                    // Ignore synthetic uniform fallback widths that disagree with actual span width
                    let widths_match_bbox = s.bbox.width > 0.0
                        && sum_w > 0.0
                        && (sum_w / s.bbox.width - 1.0).abs() <= 0.20;
                    if widths_match_bbox {
                        let entry = font_samples.entry(key).or_default();
                        for (ch, &w) in chars.iter().zip(&s.char_widths) {
                            if !w.is_finite() || w <= 0.0 {
                                continue;
                            }
                            let norm = w / s.font_size;
                            if is_narrow_ascii(*ch) && entry.0.len() < 128 {
                                entry.0.push(norm);
                            } else if is_wide_ascii(*ch) && entry.1.len() < 128 {
                                entry.1.push(norm);
                            }
                        }
                    }
                }
            }
            page_spans_cache.push((page, (my, mh), spans));
        }

        let mut monospace_fonts = HashSet::new();
        for (font_key, (mut narrow, mut wide)) in font_samples {
            // A document's dominant body font (>45% of all characters) is prose unless
            // explicitly flagged monospace by the PDF descriptor or font name.
            let share = font_char_totals.get(&font_key).copied().unwrap_or(0);
            if total_doc_chars > 0 && share * 100 > total_doc_chars * 45 {
                continue;
            }
            if narrow.len() >= 4 && wide.len() >= 4 {
                if let (Some(wn), Some(ww)) = (median_f32(&mut narrow), median_f32(&mut wide)) {
                    if wn > 0.05 && (0.92..=1.08).contains(&(ww / wn)) {
                        monospace_fonts.insert(font_key);
                    }
                }
            }
        }

        // Pass 2a: Body font size histogram (excluding confirmed monospace fonts).
        let mut histogram: BTreeMap<i32, usize> = BTreeMap::new();
        for (_, _, spans) in &page_spans_cache {
            for s in spans {
                if !s.font_size.is_finite()
                    || s.font_size < 6.5
                    || s.font_size > 48.0
                    || s.rotation_degrees.abs() > 0.1
                    || s.wmode != 0
                    || content::monospace(s)
                    || monospace_fonts.contains(&normalize_font_key(&s.font_name))
                {
                    continue;
                }
                let chars = s.text.trim().chars().count();
                if chars < 4 {
                    continue;
                }
                let bucket = (s.font_size * 2.0).round() as i32;
                *histogram.entry(bucket).or_insert(0) += chars;
            }
        }
        let body_font_size = histogram
            .into_iter()
            .max_by_key(|&(_, weight)| weight)
            .map(|(bucket, _)| bucket as f32 / 2.0)
            .unwrap_or(11.0);

        // Pass 2b: Cross-page repeating margin headers/footers (never larger than body text).
        let mut template_page_counts: HashMap<String, usize> = HashMap::new();
        let sampled_total = page_spans_cache.len();
        let temp_stats = Self {
            body_font_size,
            monospace_fonts: monospace_fonts.clone(),
            repeated_margin_templates: HashSet::new(),
        };
        for (_, (my, mh), spans) in &page_spans_cache {
            if *mh > 0.0 {
                let mut seen_templates = HashSet::new();
                let lines = build_geo_lines(spans, &temp_stats);
                for line in &lines {
                    let trimmed = line.text.trim();
                    if trimmed.is_empty()
                        || trimmed.chars().count() > 90
                        || line.max_size > body_font_size * 1.05
                    {
                        continue;
                    }
                    let rel_y = (line.y - *my) / *mh;
                    let is_top = rel_y > 0.88;
                    let is_bottom = rel_y < 0.12;
                    if !is_top && !is_bottom {
                        continue;
                    }
                    // Never treat figure/table captions or complete sentences as repeating margin headers/footers
                    if starts_caption_or_heading(trimmed)
                        || trimmed.ends_with('.')
                        || trimmed.ends_with('。')
                    {
                        continue;
                    }
                    let tmpl = normalize_margin_template(trimmed);
                    if !tmpl.is_empty() && seen_templates.insert(tmpl.clone()) {
                        *template_page_counts.entry(tmpl).or_default() += 1;
                    }
                }
            }
        }

        let repeated_margin_templates: HashSet<String> = if sampled_total >= 4 {
            template_page_counts
                .into_iter()
                .filter(|(_, c)| *c >= 3)
                .map(|(k, _)| k)
                .collect()
        } else {
            HashSet::new()
        };

        Self {
            body_font_size,
            monospace_fonts,
            repeated_margin_templates,
        }
    }

    pub(super) fn is_code_font(&self, span: &TextSpan) -> bool {
        if content::monospace(span) {
            return true;
        }
        let key = normalize_font_key(&span.font_name);
        if self.monospace_fonts.contains(&key) {
            return true;
        }
        // Generic PDF/PostScript fixed-pitch naming conventions (for 1-page PDFs with < 4 glyphs)
        key.contains("mono")
            || key.contains("courier")
            || key.contains("typewriter")
            || key.contains("fixed")
            || key.contains("cmtt")
            || key.contains("lmtt")
            || key.contains("cursor")
    }
}

fn is_bold_font(span: &TextSpan) -> bool {
    let lower = span.font_name.to_ascii_lowercase();
    lower.contains("bold")
        || lower.contains("heavy")
        || lower.contains("black")
        || lower.contains("semibold")
        || lower.contains("demi")
        || lower.contains("-bd")
        || lower.contains("bx")
}

fn is_roman_numeral(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && s.len() <= 7
        && s.chars()
            .all(|c| matches!(c.to_ascii_lowercase(), 'i' | 'v' | 'x' | 'l' | 'c'))
}

fn is_page_number_token(s: &str) -> bool {
    let s = s.trim();
    (!s.is_empty() && s.len() <= 5 && s.chars().all(|c| c.is_ascii_digit()))
        || is_roman_numeral(s)
}

fn is_running_header_footer_text(s: &str, stats: &DocumentStats) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 90 {
        return false;
    }
    if is_page_number_token(trimmed) {
        return true;
    }
    let tmpl = normalize_margin_template(trimmed);
    if !tmpl.is_empty() && stats.repeated_margin_templates.contains(&tmpl) {
        return true;
    }
    // Language-agnostic split margin line with page number on either edge (e.g. "Title   101", "102   第4章")
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() >= 2 && tokens.len() <= 10 {
        let first_num = is_page_number_token(tokens[0]);
        let last_num = is_page_number_token(tokens[tokens.len() - 1]);
        if (first_num || last_num) && (trimmed.contains("\u{a0}\u{a0}") || trimmed.contains("  ")) {
            return true;
        }
    }
    false
}

#[derive(Clone, Debug)]
struct GeoLine {
    y: f32,
    x_min: f32,
    x_max: f32,
    max_size: f32,
    min_size: f32,
    all_mono: bool,
    all_bold: bool,
    any_bold: bool,
    text: String,
    spans: Vec<usize>,
}

fn build_geo_lines(spans: &[TextSpan], stats: &DocumentStats) -> Vec<GeoLine> {
    let mut indices: Vec<usize> = (0..spans.len())
        .filter(|&i| {
            let s = &spans[i];
            s.font_size.is_finite()
                && s.font_size > 0.0
                && s.bbox.x.is_finite()
                && s.bbox.y.is_finite()
                && s.rotation_degrees.abs() < 0.1
                && s.wmode == 0
                && !s.text.is_empty()
        })
        .collect();
    // Sort top-to-bottom (descending y), then left-to-right (ascending x)
    indices.sort_by(|&a, &b| {
        spans[b]
            .bbox
            .y
            .total_cmp(&spans[a].bbox.y)
            .then(spans[a].bbox.x.total_cmp(&spans[b].bbox.x))
    });

    let mut lines: Vec<GeoLine> = Vec::new();
    for idx in indices {
        let s = &spans[idx];
        let mono = stats.is_code_font(s);
        let bold = is_bold_font(s);
        let em = s.font_size.max(4.0);
        let s_right = s.bbox.x + s.bbox.width.max(0.0);

        if let Some(last) = lines.last_mut() {
            if (last.y - s.bbox.y).abs() <= last.max_size.max(em) * 0.35 {
                let gap = s.bbox.x - last.x_max;
                if gap > em * 0.14
                    && !last.text.ends_with(char::is_whitespace)
                    && !s.text.starts_with(char::is_whitespace)
                {
                    last.text.push(' ');
                }
                last.text.push_str(&s.text);
                last.x_min = last.x_min.min(s.bbox.x);
                last.x_max = last.x_max.max(s_right);
                last.max_size = last.max_size.max(s.font_size);
                last.min_size = last.min_size.min(s.font_size);
                if !s.text.trim().is_empty() {
                    last.all_mono &= mono;
                    last.all_bold &= bold;
                    last.any_bold |= bold;
                }
                last.spans.push(idx);
                continue;
            }
        }
        let non_empty = !s.text.trim().is_empty();
        lines.push(GeoLine {
            y: s.bbox.y,
            x_min: s.bbox.x,
            x_max: s_right,
            max_size: s.font_size,
            min_size: s.font_size,
            all_mono: !non_empty || mono,
            all_bold: !non_empty || bold,
            any_bold: non_empty && bold,
            text: s.text.clone(),
            spans: vec![idx],
        });
    }
    // Re-sort spans inside each line strictly left-to-right and rebuild text
    for line in &mut lines {
        line.spans.sort_by(|&a, &b| spans[a].bbox.x.total_cmp(&spans[b].bbox.x));
        let mut text = String::new();
        let mut prev_right = f32::NEG_INFINITY;
        for &idx in &line.spans {
            let s = &spans[idx];
            if prev_right.is_finite()
                && s.bbox.x - prev_right > s.font_size.max(4.0) * 0.14
                && !text.ends_with(char::is_whitespace)
                && !s.text.starts_with(char::is_whitespace)
            {
                text.push(' ');
            }
            text.push_str(&s.text);
            prev_right = prev_right.max(s.bbox.x + s.bbox.width.max(0.0));
        }
        line.text = text;
    }
    lines
}

fn compact_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{00AD}')
        .collect()
}

fn is_margin_footer_or_header(
    line: &GeoLine,
    my: f32,
    mh: f32,
    stats: &DocumentStats,
    prev_y: Option<f32>,
    next_y: Option<f32>,
) -> bool {
    if mh <= 0.0 {
        return false;
    }
    let body_size = stats.body_font_size;
    let rel_y = (line.y - my) / mh;
    let in_bottom = rel_y < 0.12;
    let in_top = rel_y > 0.88;
    if !in_bottom && !in_top {
        return false;
    }
    let trimmed = line.text.trim();
    if trimmed.chars().count() > 90 || starts_caption_or_heading(trimmed) {
        return false;
    }
    let tmpl = normalize_margin_template(trimmed);
    let isolated = if in_bottom {
        prev_y.is_none_or(|py| py - line.y > body_size * 1.1)
    } else {
        next_y.is_none_or(|ny| line.y - ny > body_size * 1.1)
    };
    if !tmpl.is_empty()
        && stats.repeated_margin_templates.contains(&tmpl)
        && isolated
        && line.max_size <= body_size * 1.05
    {
        return true;
    }
    if (rel_y < 0.085 || rel_y > 0.915)
        && line.max_size <= body_size * 1.05
        && (is_page_number_token(trimmed) || is_running_header_footer_text(trimmed, stats))
    {
        return true;
    }
    isolated
        && line.max_size <= body_size * 0.92
        && trimmed.chars().count() <= 60
        && !trimmed.ends_with('.')
        && (rel_y < 0.06 || rel_y > 0.94)
}

fn unwrap_tag<'a>(block: &'a str) -> Option<(&'a str, &'a str)> {
    let trimmed = block.trim();
    if !trimmed.starts_with('<') {
        return None;
    }
    let gt = trimmed.find('>')?;
    let open = &trimmed[1..gt];
    let tag_name = open.split_whitespace().next()?;
    let close = format!("</{tag_name}>");
    let inner = trimmed[gt + 1..].strip_suffix(&close)?;
    Some((tag_name, inner))
}

fn is_heading_tag(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn is_list_marker_only(text: &str) -> bool {
    let t = text.trim();
    if t == "•" || t == "-" || t == "–" || t == "—" {
        return true;
    }
    if let Some(num) = t.strip_suffix('.') {
        return !num.is_empty() && num.len() <= 3 && num.chars().all(|c| c.is_ascii_digit());
    }
    false
}

fn starts_list_item(text: &str) -> bool {
    let t = text.trim_start();
    if t.starts_with("• ") || t.starts_with("- ") || t.starts_with("– ") {
        return true;
    }
    let digits: usize = t.bytes().take_while(|b| b.is_ascii_digit()).count();
    digits > 0 && digits <= 3 && t[digits..].starts_with(". ")
}

fn starts_caption_or_heading(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("Figure ")
        || t.starts_with("Figure\u{a0}")
        || t.starts_with("Table ")
        || t.starts_with("Table\u{a0}")
        || t.starts_with("Listing ")
        || t.starts_with("Fig. ")
}

fn looks_like_false_heading(
    text: &str,
    max_span_size: Option<f32>,
    is_all_bold_line: bool,
    body_size: f32,
) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    // Clearly larger than body text -> genuine heading unless it's a long multi-sentence paragraph
    let larger = max_span_size.is_some_and(|sz| sz > body_size * 1.07);
    if larger {
        return trimmed.chars().count() > 140 && trimmed.contains(". ");
    }
    // Same size or smaller than body text: non-bold or mixed-weight inline lines are NEVER headings
    if max_span_size.is_some() && !is_all_bold_line {
        return true;
    }
    if trimmed.chars().count() > 65 {
        return true;
    }
    if trimmed.ends_with('-')
        || trimmed.ends_with(',')
        || trimmed.ends_with(';')
        || trimmed.ends_with('.')
        || trimmed.ends_with('?')
    {
        return true;
    }
    if starts_list_item(trimmed) {
        return true;
    }
    if trimmed.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        return true;
    }
    if trimmed.contains(". ") || trimmed.contains("? ") || trimmed.contains("! ") {
        return true;
    }
    false
}

/// Remove soft hyphens and rejoin line-break hyphenated words using the offline dictionary.
pub(super) fn clean_hyphens_and_soft_hyphens(html: &str) -> String {
    // Only operate on text nodes outside tags and outside <pre> / <code>.
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    let mut code_depth = 0usize;
    while i < html.len() {
        if let Some(lt_rel) = html[i..].find('<') {
            let text = &html[i..i + lt_rel];
            if code_depth == 0 {
                out.push_str(&clean_text_hyphens(text));
            } else {
                out.push_str(text);
            }
            let tag_start = i + lt_rel;
            let Some(gt_rel) = html[tag_start..].find('>') else {
                out.push_str(&html[tag_start..]);
                break;
            };
            let tag_end = tag_start + gt_rel + 1;
            let tag = &html[tag_start..tag_end];
            let lower = tag.to_ascii_lowercase();
            if lower.starts_with("<pre") || lower.starts_with("<code") {
                code_depth += 1;
            } else if lower.starts_with("</pre") || lower.starts_with("</code") {
                code_depth = code_depth.saturating_sub(1);
            }
            out.push_str(tag);
            i = tag_end;
        } else {
            let text = &html[i..];
            if code_depth == 0 {
                out.push_str(&clean_text_hyphens(text));
            } else {
                out.push_str(text);
            }
            break;
        }
    }
    out
}

fn clean_text_hyphens(text: &str) -> String {
    // 1. Remove soft hyphens (\u{00AD}) and any immediately following space caused by line wrap
    let mut cleaned = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{00AD}' {
            while chars.peek().is_some_and(|&n| n == ' ' || n == '\u{00AD}') {
                chars.next();
            }
            continue;
        }
        cleaned.push(c);
    }

    // 2. Fix line-break hard hyphens: `<alpha>- <lowercase_alpha>`
    let bytes = cleaned.as_bytes();
    let mut out = String::with_capacity(cleaned.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'-'
            && i > 0
            && bytes[i - 1].is_ascii_alphabetic()
            && bytes.get(i + 1) == Some(&b' ')
        {
            let mut space_end = i + 1;
            while bytes.get(space_end) == Some(&b' ') {
                space_end += 1;
            }
            if bytes.get(space_end).is_some_and(|b| b.is_ascii_lowercase()) {
                // Extract left alphabetic token (from `out` tail) and right alphabetic token
                let left_len = out
                    .bytes()
                    .rev()
                    .take_while(|b| b.is_ascii_alphabetic())
                    .count();
                let left = &out[out.len() - left_len..];
                let right_end = space_end
                    + bytes[space_end..]
                        .iter()
                        .take_while(|b| b.is_ascii_alphabetic())
                        .count();
                let right = &cleaned[space_end..right_end];

                // Keep suspended hyphens like "pre- and post-processing" or "first- or second-order"
                if matches!(right, "and" | "or" | "to") {
                    out.push('-');
                    i += 1;
                    continue;
                }
                if !left.is_empty() && !right.is_empty() {
                    let joined = format!("{left}{right}");
                    if dictionary::contains_word(&joined) {
                        // Drop `- ` to restore the single word (e.g. "ac- tions" -> "actions")
                        i = space_end;
                        continue;
                    } else if left.len() >= 2 && right.len() >= 2 {
                        // Keep hyphen, drop spurious wrap space ("special- purpose" -> "special-purpose")
                        out.push('-');
                        i = space_end;
                        continue;
                    }
                }
            }
        }
        let ch = cleaned[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Reconstruct clean `<pre>` text from a group of monospace GeoLines.
fn render_code_lines(lines: &[&GeoLine], spans: &[TextSpan]) -> String {
    let min_x = lines
        .iter()
        .map(|l| l.x_min)
        .fold(f32::INFINITY, f32::min);
    let mut char_widths: Vec<f32> = Vec::new();
    for line in lines {
        for &sid in &line.spans {
            let s = &spans[sid];
            let count = s.text.chars().count();
            if count >= 4 && s.bbox.width > 0.0 {
                char_widths.push(s.bbox.width / count as f32);
            }
        }
    }
    char_widths.sort_by(|a, b| a.total_cmp(b));
    let char_w = char_widths
        .get(char_widths.len() / 2)
        .copied()
        .filter(|&w| w > 1.0)
        .unwrap_or(5.5);

    let mut steps: Vec<f32> = lines
        .windows(2)
        .map(|w| w[0].y - w[1].y)
        .filter(|&d| d > 1.0)
        .collect();
    steps.sort_by(|a, b| a.total_cmp(b));
    let line_step = steps
        .get(steps.len() / 2)
        .copied()
        .unwrap_or_else(|| lines[0].max_size * 1.25);

    let mut out = String::new();
    let mut prev_y: Option<f32> = None;
    for line in lines {
        if let Some(py) = prev_y {
            out.push('\n');
            if py - line.y > line_step * 1.65 {
                out.push('\n');
            }
        }
        let indent = (((line.x_min - min_x).max(0.0)) / char_w).round() as usize;
        for _ in 0..indent.min(40) {
            out.push(' ');
        }
        // Build line preserving internal spacing (e.g., inline comments)
        let mut cursor_x = line.x_min;
        let mut first = true;
        for &sid in &line.spans {
            let s = &spans[sid];
            if !first {
                let gap = s.bbox.x - cursor_x;
                if gap > char_w * 0.5 {
                    let spaces = (gap / char_w).round().max(1.0) as usize;
                    for _ in 0..spaces.min(20) {
                        out.push(' ');
                    }
                }
            }
            out.push_str(&escape(&s.text));
            cursor_x = cursor_x.max(s.bbox.x + s.bbox.width.max(0.0));
            first = false;
        }
        prev_y = Some(line.y);
    }
    format!("<pre>{out}</pre>")
}

fn split_dot_leader_toc_block(html: &str) -> Option<Vec<String>> {
    let (tag, inner) = unwrap_tag(html)?;
    if tag != "p" {
        return None;
    }
    let plain = rendered_text(html);
    if plain.matches(". . .").count() < 3 && plain.matches("....").count() < 3 {
        return None;
    }
    // Split after `<dot-leaders> <page-num> ` boundaries
    let mut parts = Vec::new();
    let mut cur = String::new();
    let tokens: Vec<&str> = inner.split_whitespace().collect();
    let mut saw_dots = false;
    for tok in tokens {
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(tok);
        if tok == "." || tok.contains("..") {
            saw_dots = true;
        } else if saw_dots {
            let stripped = rendered_text(tok);
            if is_page_number_token(&stripped) {
                parts.push(format!("<p>{}</p>", cur.trim()));
                cur.clear();
                saw_dots = false;
            }
        }
    }
    if !cur.trim().is_empty() {
        parts.push(format!("<p>{}</p>", cur.trim()));
    }
    (parts.len() >= 2).then_some(parts)
}

fn split_indented_long_paragraph(
    block_html: &str,
    geo_lines: &[GeoLine],
    body_size: f32,
) -> Option<Vec<String>> {
    let (tag, _inner) = unwrap_tag(block_html)?;
    if tag != "p" || block_html.contains("<img") || block_html.contains("<table") {
        return None;
    }
    let plain = rendered_text(block_html);
    if plain.chars().count() < 420 {
        return None;
    }
    // Match sequential geo lines whose text appears inside this paragraph
    let block_compact = compact_alnum(&plain);
    let mut matched_lines: Vec<&GeoLine> = Vec::new();
    let mut search_pos = 0usize;
    for line in geo_lines {
        if line.all_mono {
            continue;
        }
        let lc = compact_alnum(&line.text);
        if lc.len() < 4 {
            continue;
        }
        let probe_len = lc.len().min(24);
        let probe = &lc[..lc.floor_char_boundary(probe_len)];
        if let Some(rel) = block_compact[search_pos..].find(probe) {
            if rel < 60 {
                matched_lines.push(line);
                let next = (search_pos + rel + probe.len()).min(block_compact.len());
                search_pos = block_compact.floor_char_boundary(next);
            }
        }
    }
    if matched_lines.len() < 5 {
        return None;
    }

    // Determine normal left margin and right margin for this block
    let max_width = matched_lines
        .iter()
        .map(|l| l.x_max - l.x_min)
        .fold(0.0f32, f32::max);
    if max_width < body_size * 10.0 {
        return None;
    }
    let body_left = matched_lines
        .iter()
        .filter(|l| l.x_max - l.x_min >= max_width * 0.55)
        .map(|l| l.x_min)
        .fold(f32::INFINITY, f32::min);
    let body_right = matched_lines
        .iter()
        .map(|l| l.x_max)
        .fold(f32::NEG_INFINITY, f32::max);
    if !body_left.is_finite() {
        return None;
    }

    // Find split points where a line has a genuine first-line paragraph indent
    let mut split_prefixes: Vec<String> = Vec::new();
    for k in 1..matched_lines.len() {
        let indent = matched_lines[k].x_min - body_left;
        if indent < body_size * 0.8 || indent > body_size * 3.8 {
            continue;
        }
        let cur_trim = matched_lines[k].text.trim_start();
        let starts_sentence = cur_trim.chars().next().is_some_and(|c| {
            c.is_ascii_uppercase() || matches!(c, '“' | '"' | '\'' | '(' | '‘')
        });
        if !starts_sentence {
            continue;
        }
        let prev_trim = matched_lines[k - 1].text.trim_end();
        let prev_ends_sentence = prev_trim
            .chars()
            .last()
            .is_some_and(|c| matches!(c, '.' | '?' | '!' | '”' | '"' | '’' | ')' | ':'));
        let prev_short = body_right - matched_lines[k - 1].x_max > body_size * 1.4;
        if prev_ends_sentence || prev_short {
            let prefix: String = cur_trim.chars().take(28).collect();
            if prefix.len() >= 10 {
                split_prefixes.push(prefix);
            }
        }
    }
    if split_prefixes.is_empty() {
        return None;
    }

    // Split inner HTML at text boundaries matching those indented line prefixes
    let (_, inner) = unwrap_tag(block_html)?;
    let mut segments = Vec::new();
    let mut cursor = 0usize;
    for prefix in split_prefixes {
        let needle: String = prefix.split_whitespace().take(4).collect::<Vec<_>>().join(" ");
        if needle.len() < 8 {
            continue;
        }
        if let Some(rel) = inner[cursor..].find(&needle) {
            let split_at = cursor + rel;
            // Only split outside HTML tags and when preceded by whitespace or closing tag
            if split_at > cursor + 40 && is_outside_html_tags(inner, split_at) {
                let piece = inner[cursor..split_at].trim();
                if !piece.is_empty() {
                    segments.push(format!("<p>{piece}</p>"));
                }
                cursor = split_at;
            }
        }
    }
    if segments.is_empty() {
        return None;
    }
    let tail = inner[cursor..].trim();
    if !tail.is_empty() {
        segments.push(format!("<p>{tail}</p>"));
    }
    (segments.len() >= 2).then_some(segments)
}

fn is_outside_html_tags(html: &str, pos: usize) -> bool {
    let mut in_tag = false;
    let mut open_em = 0usize;
    let mut open_strong = 0usize;
    let mut i = 0;
    while i < pos && i < html.len() {
        let b = html.as_bytes()[i];
        if b == b'<' {
            in_tag = true;
            let rest = &html[i..];
            if rest.starts_with("<em") {
                open_em += 1;
            } else if rest.starts_with("</em") {
                open_em = open_em.saturating_sub(1);
            } else if rest.starts_with("<strong") {
                open_strong += 1;
            } else if rest.starts_with("</strong") {
                open_strong = open_strong.saturating_sub(1);
            }
        } else if b == b'>' {
            in_tag = false;
        }
        i += 1;
    }
    !in_tag && open_em == 0 && open_strong == 0
}

/// Build a monotonic byte-offset coordinate map from old blocks to polished blocks.
fn build_coordinate_maps(old_blocks: &[String], new_blocks: &[String]) -> Vec<BlockTarget> {
    let new_texts: Vec<String> = new_blocks.iter().map(|b| rendered_text(b)).collect();
    // Flatten all non-whitespace chars of new_blocks with their (block, byte) coordinates.
    let mut new_chars: Vec<(char, usize, usize)> = Vec::new();
    for (nb, text) in new_texts.iter().enumerate() {
        for (byte, ch) in text.char_indices() {
            if !ch.is_whitespace() {
                new_chars.push((ch, nb, byte));
            }
        }
    }
    let mut by_char: HashMap<char, Vec<usize>> = HashMap::new();
    for (idx, &(ch, _, _)) in new_chars.iter().enumerate() {
        by_char.entry(ch).or_default().push(idx);
    }

    let fallback_point = (0usize, 0usize);
    let mut cursor = 0usize;
    let mut maps = Vec::with_capacity(old_blocks.len());

    for old_html in old_blocks {
        let old_text = rendered_text(old_html);
        let old_len = old_text.len();
        let mut offsets = vec![0usize; old_len + 1];

        if new_chars.is_empty() {
            let packed = fallback_point.0 * POINT_PACK + fallback_point.1;
            offsets.fill(packed);
            maps.push(BlockTarget {
                block: 0,
                prefix: 0,
                old_len,
                offsets: Some(offsets),
                layout_changed: true,
            });
            continue;
        }

        // Greedy forward anchor match from `cursor`
        let old_nonws: Vec<(usize, char)> = old_text
            .char_indices()
            .filter(|(_, c)| !c.is_whitespace())
            .collect();
        let mut matched: Vec<Option<usize>> = vec![None; old_nonws.len()];
        let mut i = 0usize;
        let mut local_cursor = cursor;
        while i < old_nonws.len() {
            let ch = old_nonws[i].1;
            let mut best: Option<(usize, usize)> = None; // (match_len, new_idx)
            if let Some(positions) = by_char.get(&ch) {
                // Search forward near local_cursor first
                let start_pos = positions.partition_point(|&p| p < local_cursor);
                for &p in positions[start_pos..].iter().take(16) {
                    if p > local_cursor + 400 && best.is_some() {
                        break;
                    }
                    let mut run = 0usize;
                    while i + run < old_nonws.len()
                        && p + run < new_chars.len()
                        && old_nonws[i + run].1 == new_chars[p + run].0
                    {
                        run += 1;
                    }
                    let better = match best {
                        None => true,
                        Some((best_len, best_p)) => {
                            run > best_len || (run == best_len && p < best_p)
                        }
                    };
                    if better {
                        best = Some((run, p));
                        if run >= 16 {
                            break;
                        }
                    }
                }
            }
            if let Some((run, p)) = best {
                if run >= 2 || (p <= local_cursor + 24) {
                    for k in 0..run {
                        matched[i + k] = Some(p + k);
                    }
                    local_cursor = p + run;
                    i += run;
                    continue;
                }
            }
            i += 1;
        }
        if let Some(last_idx) = matched.iter().rev().flatten().next().copied() {
            cursor = (last_idx + 1).min(new_chars.len());
        }

        // Fill offsets for every byte of old_text monotonically
        let default_pt = if cursor < new_chars.len() {
            (new_chars[cursor].1, new_chars[cursor].2)
        } else {
            let last_b = new_texts.len().saturating_sub(1);
            (last_b, new_texts.get(last_b).map_or(0, String::len))
        };
        let mut char_points: Vec<(usize, usize)> = Vec::with_capacity(old_text.len() + 1);
        let mut nonws_iter = matched.iter().copied();
        let mut last_pt = matched
            .iter()
            .flatten()
            .next()
            .map(|&idx| (new_chars[idx].1, new_chars[idx].2))
            .unwrap_or(default_pt);

        for (byte, ch) in old_text.char_indices() {
            let pt = if ch.is_whitespace() {
                last_pt
            } else if let Some(Some(idx)) = nonws_iter.next() {
                let p = (new_chars[idx].1, new_chars[idx].2);
                last_pt = (p.0, (p.1 + ch.len_utf8()).min(new_texts[p.0].len()));
                p
            } else {
                last_pt
            };
            while char_points.len() < byte {
                char_points.push(pt);
            }
            for _ in 0..ch.len_utf8() {
                char_points.push(pt);
            }
        }
        char_points.push(last_pt);

        // Enforce valid char boundaries and monotonicity
        let mut max_packed = 0usize;
        for (k, &(nb, nb_byte)) in char_points.iter().enumerate() {
            let nb = nb.min(new_texts.len().saturating_sub(1));
            let safe_byte = new_texts
                .get(nb)
                .map(|s| {
                    let mut b = nb_byte.min(s.len());
                    while b > 0 && !s.is_char_boundary(b) {
                        b -= 1;
                    }
                    b
                })
                .unwrap_or(0);
            let packed = (nb * POINT_PACK + safe_byte).max(max_packed);
            // Keep max_packed aligned to char boundary if clamped
            let final_b = packed / POINT_PACK;
            let final_off = packed % POINT_PACK;
            let aligned = if let Some(s) = new_texts.get(final_b) {
                let mut o = final_off.min(s.len());
                while o > 0 && !s.is_char_boundary(o) {
                    o -= 1;
                }
                final_b * POINT_PACK + o
            } else {
                0
            };
            offsets[k] = aligned;
            max_packed = aligned;
        }

        let first_block = offsets[0] / POINT_PACK;
        let first_prefix = offsets[0] % POINT_PACK;
        maps.push(BlockTarget {
            block: first_block,
            prefix: first_prefix,
            old_len,
            offsets: Some(offsets),
            layout_changed: true,
        });
    }
    maps
}

pub(super) fn repair(
    doc: &PdfDocument,
    page: usize,
    html: &str,
    stats: &DocumentStats,
) -> Result<Option<PolishRepair>, String> {
    let old_blocks = split_blocks(html);
    if old_blocks.is_empty() {
        return Ok(None);
    }
    let spans = doc
        .extract_spans(page)
        .map_err(|e| format!("读取 PDF 第 {} 页排版坐标失败: {e}", page + 1))?;
    let (_, my, _, mh) = doc.get_page_media_box(page).unwrap_or((0.0, 0.0, 0.0, 0.0));
    let geo_lines = build_geo_lines(&spans, stats);

    // 1. Identify margin header/footer lines
    let mut margin_line_indices = std::collections::HashSet::new();
    let mut footer_page_tokens: Vec<String> = Vec::new();
    for (idx, line) in geo_lines.iter().enumerate() {
        let prev_y = idx.checked_sub(1).map(|p| geo_lines[p].y);
        let next_y = geo_lines.get(idx + 1).map(|n| n.y);
        if is_margin_footer_or_header(line, my, mh, stats, prev_y, next_y) {
            margin_line_indices.insert(idx);
            let t = line.text.trim();
            if is_page_number_token(t) {
                footer_page_tokens.push(t.to_string());
            }
        }
    }

    // Helper: find best matching GeoLine(s) for a block's rendered text, preferring
    // lines at or after `cursor_line` so short words ("the", "be") don't jump back to line 0.
    let find_line_info =
        |text: &str, cursor_line: usize| -> Option<(f32, bool, bool, f32, usize, bool)> {
            let target = compact_alnum(text);
            if target.is_empty() {
                return None;
            }
            let probe_len = target.len().min(28);
            let probe = &target[..target.floor_char_boundary(probe_len)];
            let search_range = |start: usize| -> Option<(f32, bool, bool, f32, usize, bool)> {
                let mut best_max_sz = 0.0f32;
                let mut any_bold = false;
                let mut all_bold = true;
                let mut all_mono = true;
                let mut first_y = None;
                let mut first_idx = None;
                let mut matched_any = false;
                for (idx, line) in geo_lines.iter().enumerate().skip(start) {
                    if margin_line_indices.contains(&idx) {
                        continue;
                    }
                    let lc = compact_alnum(&line.text);
                    if lc.is_empty() {
                        continue;
                    }
                    if lc.contains(probe) || (lc.len() >= 4 && target.contains(&lc)) {
                        matched_any = true;
                        best_max_sz = best_max_sz.max(line.max_size);
                        any_bold |= line.any_bold;
                        all_bold &= line.all_bold;
                        all_mono &= line.all_mono;
                        if first_y.is_none() {
                            first_y = Some(line.y);
                            first_idx = Some(idx);
                        }
                        if target.len() <= 24 {
                            // Short inline fragment belongs to a single line
                            break;
                        }
                    }
                }
                matched_any.then(|| {
                    (
                        best_max_sz,
                        all_bold,
                        any_bold,
                        first_y.unwrap_or(0.0),
                        first_idx.unwrap_or(start),
                        all_mono,
                    )
                })
            };
            search_range(cursor_line).or_else(|| search_range(0))
        };

    // 2. Collect monospace-only code line clusters on this page (not already covered by <pre>)
    let mut code_clusters: Vec<(Vec<usize>, String)> = Vec::new();
    {
        let mut cur: Vec<usize> = Vec::new();
        for (idx, line) in geo_lines.iter().enumerate() {
            if margin_line_indices.contains(&idx) {
                continue;
            }
            let trimmed = line.text.trim();
            if line.all_mono && !trimmed.is_empty() {
                let contiguous = cur.last().is_none_or(|&prev| {
                    let dy = geo_lines[prev].y - line.y;
                    dy >= -2.0 && dy <= line.max_size.max(8.0) * 3.4
                });
                if !contiguous && !cur.is_empty() {
                    let refs: Vec<&GeoLine> = cur.iter().map(|&i| &geo_lines[i]).collect();
                    if refs.len() >= 2 {
                        let pre = render_code_lines(&refs, &spans);
                        code_clusters.push((cur.clone(), pre));
                    }
                    cur.clear();
                }
                cur.push(idx);
            } else if !cur.is_empty() {
                let refs: Vec<&GeoLine> = cur.iter().map(|&i| &geo_lines[i]).collect();
                if refs.len() >= 2 {
                    let pre = render_code_lines(&refs, &spans);
                    code_clusters.push((cur.clone(), pre));
                }
                cur.clear();
            }
        }
        if cur.len() >= 2 {
            let refs: Vec<&GeoLine> = cur.iter().map(|&i| &geo_lines[i]).collect();
            let pre = render_code_lines(&refs, &spans);
            code_clusters.push((cur, pre));
        }
    }

    // 3. Process blocks: drop footers/empty blocks, reconstruct monospace <pre>, demote false headings
    #[derive(Clone)]
    struct WorkBlock {
        html: String,
        y: Option<f32>,
        was_demoted_bold: bool,
    }

    let mut work: Vec<WorkBlock> = Vec::with_capacity(old_blocks.len());
    let mut emitted_clusters: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut cursor_line = 0usize;

    for (b_idx, block) in old_blocks.iter().enumerate() {
        let plain = rendered_text(block);
        let trimmed = plain.trim();

        // Drop empty / soft-hyphen-only blocks
        if trimmed.trim_matches('\u{00AD}').is_empty() && !block.contains("<img") {
            continue;
        }

        // Drop margin running headers/footers & bare page numbers
        let block_compact = compact_alnum(trimmed);
        let is_margin_block = margin_line_indices.iter().any(|&mi| {
            let mc = compact_alnum(&geo_lines[mi].text);
            !mc.is_empty() && mc == block_compact
        });
        if is_margin_block
            || (b_idx + 1 == old_blocks.len() && is_running_header_footer_text(trimmed, stats))
        {
            continue;
        }

        // Check if this non-<pre> block belongs to one of our detected monospace code clusters
        if !block.contains("<pre") && !block.contains("<table") && !block.contains("<img") {
            let mut matched_cluster = None;
            for (ci, (line_ids, _)) in code_clusters.iter().enumerate() {
                let cluster_compact: String = line_ids
                    .iter()
                    .map(|&li| compact_alnum(&geo_lines[li].text))
                    .collect();
                if block_compact.len() >= 8 && cluster_compact.contains(&block_compact) {
                    matched_cluster = Some(ci);
                    break;
                }
                // Or block starts with first line of this cluster and ends with another line of it
                let first_c = compact_alnum(&geo_lines[line_ids[0]].text);
                if first_c.len() >= 8 && block_compact.starts_with(&first_c) {
                    matched_cluster = Some(ci);
                    break;
                }
            }
            if let Some(ci) = matched_cluster {
                if emitted_clusters.insert(ci) {
                    let first_y = geo_lines[code_clusters[ci].0[0]].y;
                    work.push(WorkBlock {
                        html: code_clusters[ci].1.clone(),
                        y: Some(first_y),
                        was_demoted_bold: false,
                    });
                }
                continue;
            }
        }

        let info = find_line_info(trimmed, cursor_line);
        if let Some((_, _, _, _, li, _)) = info {
            cursor_line = li;
        }

        // Strip trailing glued page number from last block (e.g. "...chance of error. 10")
        let mut block_html = block.clone();
        if b_idx + 1 == old_blocks.len() && !footer_page_tokens.is_empty() {
            if let Some((tag, inner)) = unwrap_tag(&block_html) {
                if tag == "p" {
                    let trimmed_inner = inner.trim_end();
                    for tok in &footer_page_tokens {
                        let suffix = format!(" {tok}");
                        if let Some(stripped) = trimmed_inner.strip_suffix(&suffix) {
                            if stripped
                                .trim_end()
                                .chars()
                                .last()
                                .is_some_and(|c| matches!(c, '.' | '?' | '!' | '”' | '"' | ')'))
                            {
                                block_html = format!("<p>{}</p>", stripped.trim_end());
                                break;
                            }
                        }
                    }
                }
            }
        }

        // Demote false <h1..h6> headings that are actually body-sized prose or inline bold runs
        let mut was_demoted_bold = false;
        if let Some((tag, inner)) = unwrap_tag(&block_html) {
            if is_heading_tag(tag) {
                let max_sz = info.map(|(sz, _, _, _, _, _)| sz);
                let is_all_bold = info.is_some_and(|(_, ab, _, _, _, _)| ab);
                let is_any_bold = info.is_some_and(|(_, _, anyb, _, _, _)| anyb);
                if looks_like_false_heading(trimmed, max_sz, is_all_bold, stats.body_font_size) {
                    if is_any_bold && !inner.contains("<strong") && trimmed.len() <= 50 {
                        block_html = format!("<p><strong>{inner}</strong></p>");
                        was_demoted_bold = true;
                    } else {
                        block_html = format!("<p>{inner}</p>");
                    }
                }
            } else if tag == "pre" {
                // Demote proportional (non-monospace) <pre> blocks that lack code syntax density
                let has_code_syntax = trimmed.contains('{')
                    || trimmed.contains('}')
                    || trimmed.contains(';')
                    || trimmed.contains("->")
                    || trimmed.contains("=>")
                    || trimmed.contains("::")
                    || trimmed.contains(":=")
                    || trimmed.contains("==");
                if info.is_some_and(|(_, _, _, _, _, mono)| !mono) && !has_code_syntax {
                    block_html = format!("<p>{}</p>", inner.replace('\n', "<br/>"));
                }
            }
        }

        work.push(WorkBlock {
            html: block_html,
            y: info.map(|(_, _, _, y, _, _)| y),
            was_demoted_bold,
        });
    }

    // 4. Merge fragmented inline-bold lines, hanging list items, and mid-sentence splits
    let mut merged: Vec<WorkBlock> = Vec::with_capacity(work.len());
    for wb in work {
        let should_merge = if let Some(prev) = merged.last() {
            if let (Some(("p", _)), Some(("p", _))) =
                (unwrap_tag(&prev.html), unwrap_tag(&wb.html))
            {
                let a = rendered_text(&prev.html);
                let b = rendered_text(&wb.html);
                let at = a.trim();
                let bt = b.trim();
                let same_line = match (prev.y, wb.y) {
                    (Some(ya), Some(yb)) => (ya - yb).abs() <= stats.body_font_size * 0.45,
                    _ => false,
                };
                let adjacent_line = match (prev.y, wb.y) {
                    (Some(ya), Some(yb)) => {
                        let dy = ya - yb;
                        dy >= -stats.body_font_size * 0.4 && dy <= stats.body_font_size * 1.9
                    }
                    _ => false,
                };
                let a_last = at.chars().last().unwrap_or(' ');
                let b_first = bt.chars().next().unwrap_or(' ');
                let list_prefix_join = is_list_marker_only(at) && !bt.is_empty();
                let same_baseline_join = same_line
                    && !starts_list_item(bt)
                    && !starts_caption_or_heading(bt)
                    && !is_list_marker_only(bt);
                let inline_bold_cont = prev.was_demoted_bold
                    && !starts_list_item(bt)
                    && !is_list_marker_only(bt)
                    && (wb.was_demoted_bold
                        || same_line
                        || adjacent_line
                        || (at.len() <= 32
                            && !matches!(a_last, '.' | '?' | '!' | ':')));
                let hyphen_wrap_join = !starts_list_item(bt)
                    && !is_list_marker_only(bt)
                    && a_last == '-'
                    && b_first.is_ascii_lowercase();
                let mid_sentence = !starts_list_item(bt)
                    && !is_list_marker_only(bt)
                    && !starts_caption_or_heading(bt)
                    && adjacent_line
                    && (a_last.is_ascii_lowercase() || matches!(a_last, ',' | ';' | '-'))
                    && b_first.is_ascii_lowercase();
                list_prefix_join
                    || same_baseline_join
                    || inline_bold_cont
                    || hyphen_wrap_join
                    || mid_sentence
            } else {
                false
            }
        } else {
            false
        };

        if should_merge {
            let prev = merged.last_mut().unwrap();
            let (_, a_inner) = unwrap_tag(&prev.html).unwrap();
            let (_, b_inner) = unwrap_tag(&wb.html).unwrap();
            let joined = if a_inner.ends_with("</strong>") && b_inner.starts_with("<strong>") {
                format!(
                    "<p>{} {}</p>",
                    a_inner.strip_suffix("</strong>").unwrap(),
                    b_inner.strip_prefix("<strong>").unwrap()
                )
            } else {
                format!("<p>{a_inner} {b_inner}</p>")
            };
            prev.html = joined;
            if let Some(yb) = wb.y {
                prev.y = Some(yb);
            }
            prev.was_demoted_bold = wb.was_demoted_bold;
        } else {
            merged.push(wb);
        }
    }

    // 5. Split dot-leader TOC blobs & giant multi-paragraph indented <p> blocks, then clean hyphens
    let mut final_blocks: Vec<String> = Vec::with_capacity(merged.len());
    for wb in merged {
        let pieces = if let Some(toc_parts) = split_dot_leader_toc_block(&wb.html) {
            toc_parts
        } else if let Some(para_parts) =
            split_indented_long_paragraph(&wb.html, &geo_lines, stats.body_font_size)
        {
            para_parts
        } else {
            vec![wb.html]
        };
        for piece in pieces {
            let polished = clean_hyphens_and_soft_hyphens(&piece);
            if !rendered_text(&polished).trim().is_empty() || polished.contains("<img") {
                final_blocks.push(polished);
            }
        }
    }

    if final_blocks.is_empty() {
        final_blocks.push("<p></p>".into());
    }

    let new_html = final_blocks.join("\n");
    if new_html == html {
        return Ok(None);
    }

    let new_blocks = split_blocks(&new_html);
    let maps = build_coordinate_maps(&old_blocks, &new_blocks);
    Ok(Some(PolishRepair {
        html: new_html,
        maps,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_soft_hyphens_and_rejoins_broken_words_while_preserving_compounds() {
        assert_eq!(
            clean_hyphens_and_soft_hyphens(
                "<p>Every com- ponent in this env\u{00ad}iron- ment has special- purpose high- dimensional clus\u{00ad} ters and pre- and post-steps.</p>"
            ),
            "<p>Every component in this environment has special-purpose high-dimensional clusters and pre- and post-steps.</p>"
        );
        // Never touch <pre> or <code>
        assert_eq!(
            clean_hyphens_and_soft_hyphens("<pre>let x = ac- tions;</pre>"),
            "<pre>let x = ac- tions;</pre>"
        );
    }

    #[test]
    fn detects_fixed_pitch_fonts_and_cross_page_margin_templates() {
        assert_eq!(
            normalize_font_key("QILGRG+TeXGyreCursor-Regular-Identity-H"),
            "texgyrecursor-regular-identity-h"
        );
        assert_eq!(normalize_margin_template("Bayes’ Rule   101"), "bayes’ rule #");
        assert_eq!(normalize_margin_template("第 4 章  神经网络   88"), "第 # 章 神经网络 #");
        assert_eq!(normalize_margin_template("102   Chapter 4"), "# chapter #");
    }
}
