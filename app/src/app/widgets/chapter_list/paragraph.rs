//! Per-block paragraph rendering (prose, ruby, math, links, code blocks, highlights, selection).

use super::*;
use crate::app::*;

impl ChapterList {
    #[allow(clippy::too_many_arguments)]
    pub fn draw_reader_paragraph(
        &mut self,
        cx: &mut Cx2d,
        list: &mut ReaderList,
        item_id: usize,
        cache_id: usize,
        para: &str,
        code_text: Option<&str>,
        measure: bool,
        page_clip: Option<Rect>,
    ) -> crate::reader_columns::BlockMetrics {
        self.draw_reader_paragraph_inner(
            cx, list, item_id, cache_id, para, code_text, measure, false, None, page_clip,
        )
    }

    /// Offscreen measurement for background chapters or idle alternate-column
    /// pre-warming. Completely isolated from the visible chapter's HTML,
    /// selection, text-map, hit-run, and width caches.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_isolated_paragraph(
        &mut self,
        cx: &mut Cx2d,
        list: &mut ReaderList,
        item_id: usize,
        cache_id: usize,
        para: &str,
        code_text: Option<&str>,
        page_height: f64,
    ) -> crate::reader_columns::BlockMetrics {
        self.draw_reader_paragraph_inner(
            cx,
            list,
            item_id,
            cache_id,
            para,
            code_text,
            true,
            true,
            Some(page_height),
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_reader_paragraph_inner(
        &mut self,
        cx: &mut Cx2d,
        list: &mut ReaderList,
        item_id: usize,
        cache_id: usize,
        para: &str,
        code_text: Option<&str>,
        measure: bool,
        isolated: bool,
        page_height_override: Option<f64>,
        page_clip: Option<Rect>,
    ) -> crate::reader_columns::BlockMetrics {
        let reader_font = *READER_FONT.read().unwrap();
        let bold_text = *READER_BOLD_TEXT.read().unwrap();
        let reader_spacing = *READER_SPACING.read().unwrap();
        let reader_background = *READER_BACKGROUND.read().unwrap();
        let reader_theme = *READER_THEME.read().unwrap();
        let reader_scene = current_scene_palette();
        let reader_text_color = reader_scene.text;
        let code_template = if current_scene_is_dark() {
            id!(CodeNight)
        } else {
            match reader_background {
                ReaderBackground::Original => id!(CodeThemeLight),
                ReaderBackground::Paper => id!(CodePaper),
                ReaderBackground::Quiet => id!(CodeQuiet),
                ReaderBackground::Sepia => id!(CodeSepia),
                ReaderBackground::Sage => id!(CodeSage),
                ReaderBackground::Blush => id!(CodeBlush),
                ReaderBackground::Stone => id!(CodeStone),
                ReaderBackground::Snow => id!(CodeSnow),
                ReaderBackground::Night => id!(CodeNight),
                ReaderBackground::FollowTheme if reader_theme == ReaderTheme::Light => {
                    id!(CodeThemeLight)
                }
                ReaderBackground::FollowTheme => id!(CodeThemeDark),
            }
        };
        let reader_font_size = READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(self.font_default_size);
        let indent_paragraphs = *READER_INDENT_PARAGRAPHS.read().unwrap();
        let chapter_idx = CURRENT_CHAPTER.load(Ordering::Relaxed);
        let (selection_color, selection_range, chapter_highlights) = if measure {
            (Vec4f::default(), None, Vec::new())
        } else {
            let selection_color =
                crate::settings_swatch::active_selection_color(*SELECTION_SLOT.read().unwrap());
            self.draw_reader_selection.color = selection_color;
            let selection_range = *SEL_RANGE.read().unwrap();
            let highlights = CURRENT_BOOK
                .read()
                .unwrap()
                .as_ref()
                .and_then(|book| book.highlights.get(&chapter_idx))
                .cloned()
                .unwrap_or_default();
            (selection_color, selection_range, highlights)
        };
        let normal_family = if reader_font != ReaderFont::Original {
            if bold_text {
                self.font_active_bold.font_family.clone()
            } else {
                self.font_active_normal.font_family.clone()
            }
        } else if bold_text {
            self.font_standard_bold.font_family.clone()
        } else {
            self.font_standard_normal.font_family.clone()
        };
        let italic_family = if reader_font != ReaderFont::Original {
            if bold_text {
                self.font_active_bold_italic.font_family.clone()
            } else {
                self.font_active_italic.font_family.clone()
            }
        } else if bold_text {
            self.font_standard_bold_italic.font_family.clone()
        } else {
            self.font_standard_italic.font_family.clone()
        };
        let bold_family = if reader_font != ReaderFont::Original {
            self.font_active_bold.font_family.clone()
        } else {
            self.font_standard_bold.font_family.clone()
        };
        let bold_italic_family = if reader_font != ReaderFont::Original {
            self.font_active_bold_italic.font_family.clone()
        } else {
            self.font_standard_bold_italic.font_family.clone()
        };
        // A live drag creates a new end offset on nearly every pointer event.
        // The cache is self-healing, so cap it instead of retaining thousands
        // of obsolete transient ranges for the current chapter.
        if self.range_geometry_cache.len() > 1024 {
            self.range_geometry_cache.clear();
        }
        let mut needs_geometry_redraw = false;

        // Adapt only the display HTML: list/block IDs and stored
        // selection/highlight offsets still use the original para.
        let prepared = code_text.is_none().then(|| {
            if isolated {
                self.measure_paragraph_cache
                    .get(cache_id, para, indent_paragraphs)
            } else {
                self.paragraph_cache.get(item_id, para, indent_paragraphs)
            }
        });
        let tracked = prepared.as_ref().is_some_and(|p| p.tracked);
        let has_gloss = para.contains("<ruby");
        let is_table = is_table_block(para);
        let template = if code_text.is_some() {
            code_template
        } else if is_table && has_gloss {
            id!(TableGlossPara)
        } else if is_table {
            id!(TablePara)
        } else if has_gloss {
            id!(GlossPara)
        } else {
            id!(Para)
        };
        let line_spacing = reader_spacing.plain_line_spacing();
        let item = list.item(cx, cache_id, template);
        let figure_source = crate::reader_math::is_figure_source(para);
        if template == id!(Para) {
            if let Some(mut view) = item.borrow_mut::<View>() {
                // Source-only diagram labels keep their native text buffer,
                // but must not accumulate padding/list gaps into blank pages.
                // Reset both properties when the ReaderList slot is reused.
                view.walk.height = if figure_source {
                    Size::Fixed(0.)
                } else {
                    Size::fit()
                };
                view.walk.margin.bottom = if figure_source { -6. } else { 0. };
            }
        }
        let previous_layout_width = if isolated {
            None
        } else {
            self.item_layout_widths
                .get(&(chapter_idx, item_id))
                .copied()
        };
        let source_text: std::borrow::Cow<'_, str> = prepared
            .as_ref()
            .map(|p| std::borrow::Cow::Borrowed(p.text.as_str()))
            .unwrap_or_else(|| {
                std::borrow::Cow::Owned(readwise_core::vocab::annotate::rendered_text(para))
            });
        let source_len = source_text.len();
        let current_range =
            selection_range.and_then(|range| selection_range_in_block(range, item_id, source_len));
        let highlight_ranges: Vec<_> = if code_text.is_none() {
            chapter_highlights
                .iter()
                .filter_map(|highlight| {
                    let range = highlight_range_in_block(highlight, item_id, source_len)?;
                    Some((
                        range,
                        crate::mark_span::hl_color_for_name(&highlight.color),
                    ))
                })
                .collect()
        } else {
            Vec::new()
        };
        let make_pre_draw_key = |range| {
            reader_range_geometry_key(
                chapter_idx,
                item_id,
                range,
                previous_layout_width.unwrap_or(0.0),
                reader_font_size,
                line_spacing,
                reader_font,
                para,
            )
        };
        let probe_range = if measure {
            Some((0, source_len))
        } else if code_text.is_none() {
            current_range.or_else(|| {
                highlight_ranges
                    .iter()
                    .find(|(range, _)| {
                        !self
                            .range_geometry_cache
                            .contains_key(&make_pre_draw_key(*range))
                    })
                    .map(|(range, _)| *range)
            })
        } else {
            current_range
        };
        let narrow_viewport = {
            let w = cx.turtle().inner_rect().size.x;
            w > 0.0 && w < 520.0
        };
        let mut code_cache_changed = false;
        if let Some(code_text) = code_text {
            let code_view = item.widget(cx, ids!(code_view));
            if code_view.text() != code_text {
                code_view.set_text(cx, code_text);
                // Paged reading reuses ReaderList slots. A code container's
                // DrawList can still hold the previous block at this slot.
                // Invalidate it for the next frame, then draw without that
                // cache now so the first frame's measured height is correct.
                cx.redraw_area_in_draw(item.area());
                if let Some(mut view) = item.borrow_mut::<View>() {
                    view.set_optimize(cx, ViewOptimize::None);
                    code_cache_changed = true;
                }
            }
        } else {
            let html = item.widget(cx, ids!(para_html));
            let display_html = prepared.as_ref().map_or(para, |p| p.html.as_str());
            if let Some(mut inner) = html.borrow_mut::<Html>() {
                if inner.body.as_ref() != display_html {
                    // Html assigns anonymous custom tags (`mark`, `ruby`,
                    // links) positional IDs. Adding/removing a mark can
                    // therefore move a RubyWord onto an ID previously owned
                    // by MarkSpan. TextFlow::item_with_scope does not replace
                    // an existing item when its template changes, so retaining
                    // the map would draw the gloss as ordinary inline content.
                    // Rebuild only when the document actually changes; steady
                    // frames keep their widgets and area references.
                    inner.text_flow.clear_items();
                    inner.set_text(cx, display_html);
                }
                // Required on every platform: it builds the native
                // text buffer, hit tracker and selection geometry.
                // Touch input ownership is handled separately below.
                inner.text_flow.selectable = true;
                let gap = if indent_paragraphs { 0.0 } else { 0.33 };
                inner.text_flow.paragraph_margin = Inset {
                    top: gap,
                    bottom: gap,
                    ..Inset::default()
                };
                inner.text_flow.font_size = if is_table && narrow_viewport {
                    (reader_font_size * 0.85).max(10.5)
                } else {
                    reader_font_size
                };
                inner.text_flow.font_color = reader_text_color;
                inner.text_flow.draw_text.color = reader_text_color;
                // TextFlow still computes the authoritative rich-text
                // rectangles, but submits them transparently. ChapterList
                // captures and normalizes that same batch for both the live
                // selection and permanent highlights.
                inner.text_flow.draw_selection.color = Vec4f::default();
                inner.text_flow.draw_block.table_header_bg_color = reader_scene.field;
                inner.text_flow.draw_block.table_border_color = reader_scene.border;
                inner.text_flow.draw_block.code_color = reader_scene.hover;
                inner.text_flow.draw_block.quote_bg_color = reader_scene.hover;
                inner.text_flow.draw_block.quote_fg_color = reader_scene.text;
                inner.text_flow.draw_block.sep_color = reader_scene.border;
                inner.text_flow.draw_block.line_color = reader_scene.text;
                inner.text_flow.text_style_normal.font_family = normal_family.clone();
                inner.text_flow.text_style_italic.font_family = italic_family.clone();
                inner.text_flow.text_style_bold.font_family = bold_family.clone();
                inner.text_flow.text_style_bold_italic.font_family = bold_italic_family.clone();
                inner.text_flow.text_style_normal.line_spacing = line_spacing;
                inner.text_flow.text_style_italic.line_spacing = line_spacing;
                inner.text_flow.text_style_bold.line_spacing = line_spacing;
                inner.text_flow.text_style_bold_italic.line_spacing = line_spacing;
                inner.text_flow.text_style_fixed.line_spacing = line_spacing;
                let letter_spacing = *READER_CHARACTER_SPACING.read().unwrap();
                let word_spacing = *READER_WORD_SPACING.read().unwrap();
                let justify = !is_table && *READER_JUSTIFY_TEXT.read().unwrap();
                let flow = &mut inner.text_flow;
                for style in [
                    &mut flow.text_style_normal,
                    &mut flow.text_style_italic,
                    &mut flow.text_style_bold,
                    &mut flow.text_style_bold_italic,
                ] {
                    style.letter_spacing = letter_spacing;
                    style.word_spacing = word_spacing;
                    style.justify = justify;
                }
            };
        }
        let native_probe = if measure {
            Some((0, usize::MAX))
        } else {
            probe_range.and_then(|range| {
                if code_text.is_some() {
                    Some(range)
                } else {
                    self.text_map(item_id, para)?.native_range(range)
                }
            })
        };
        if let Some((start, end)) = native_probe {
            item.selection_set(start, end);
        } else {
            item.selection_clear();
        }
        let capture_geometry = code_text.is_none() && native_probe.is_some();
        if capture_geometry {
            let html = item.widget(cx, ids!(para_html));
            if let Some(mut inner) = html.borrow_mut::<Html>() {
                // Seed the batch in the current draw-call group so every
                // selection rectangle emitted by TextFlow lands in one
                // inspectable instance buffer.
                inner.text_flow.draw_selection.new_draw_call(cx);
                inner.text_flow.draw_selection.begin_many_instances(cx);
            };
        }
        crate::reader_hit::begin_capture(measure);
        crate::reader_inline_code::begin_capture(native_probe);
        crate::reader_math::begin_capture();
        let page_height = page_height_override.unwrap_or_else(|| {
            if self.pager.active {
                self.pager.layout.height
            } else {
                0.0
            }
        });
        crate::chapter_image::with_measurement(measure, || {
            crate::chapter_image::with_page_height(page_height, || {
                cx.with_text_measure_only(measure, |cx| item.draw_all_unscoped(cx));
            });
        });
        if code_cache_changed {
            if let Some(mut view) = item.borrow_mut::<View>() {
                view.set_optimize(cx, ViewOptimize::DrawList);
            }
        }
        let item_rect = item.area().rect(cx);
        let item_margin = item.walk(cx).margin;
        crate::reader_math::finish_capture();
        let (runs, overlays) = crate::reader_hit::end_capture(cx, item_rect.pos);
        let mut painted_bottom = 0.0_f64;
        let painted_cuts = if measure && !runs.is_empty() {
            let mut painted_rows = crate::reader_hit::painted_rows(&runs);
            painted_rows.extend(overlays);
            painted_bottom = painted_rows
                .iter()
                .map(|(rect, _)| rect.pos.y + rect.size.y)
                .fold(0.0_f64, f64::max);
            reader_painted_page_cuts(&painted_rows)
        } else {
            Vec::new()
        };
        let mut mapping_stable = true;
        if code_text.is_none() && !isolated {
            let html = item.widget(cx, ids!(para_html));
            let native = html
                .borrow::<Html>()
                .and_then(|inner| crate::reader_text::native_text(&inner.text_flow));
            mapping_stable = native.as_ref().is_some_and(|native| {
                self.text_map(item_id, para)
                    .is_some_and(|map| map.matches_native(native))
            });
            if !mapping_stable {
                self.text_maps.remove(&item_id);
                if let Some(map) = native.and_then(|native| {
                    crate::reader_text::TextMap::from_html(&source_text, para, native)
                }) {
                    self.text_maps
                        .insert(item_id, (reader_source_hash(para), map));
                    // Fresh/recycled HTML needs one draw to discover
                    // all actual block breaks before probing a range.
                    needs_geometry_redraw |= probe_range.is_some();
                }
                self.range_geometry_cache
                    .retain(|key, _| key.chapter != chapter_idx || key.block != item_id);
            }
        }
        let painted_selection = if tracked {
            native_probe.and_then(|(start, end)| {
                let rects = crate::reader_hit::selection_rects(&runs, start, end);
                (!rects.is_empty()).then_some(rects)
            })
        } else {
            None
        };
        let used_painted_selection = painted_selection.is_some();
        if !measure {
            if tracked {
                self.hit_runs
                    .insert(item.widget_uid(), (item_id, reader_source_hash(para), runs));
            } else {
                self.hit_runs.remove(&item.widget_uid());
            }
        }
        let width_stable = previous_layout_width
            .map(|previous| reader_geometry_width_is_stable(previous, item_rect.size.x))
            .unwrap_or(false);
        if !isolated {
            self.item_layout_widths
                .insert((chapter_idx, item_id), item_rect.size.x);
        }
        let make_geometry_key = |range| {
            reader_range_geometry_key(
                chapter_idx,
                item_id,
                range,
                item_rect.size.x,
                reader_font_size,
                line_spacing,
                reader_font,
                para,
            )
        };
        let current_key = current_range.map(make_geometry_key);
        let highlight_entries: Vec<_> = highlight_ranges
            .iter()
            .map(|(range, color)| (*range, make_geometry_key(*range), *color))
            .collect();
        let mut captured_current_geometry = None;
        let mut page_lines = Vec::new();
        if capture_geometry {
            let html = item.widget(cx, ids!(para_html));
            if let Some(mut inner) = html.borrow_mut::<Html>() {
                let mut raw = painted_selection
                    .map(|rects| {
                        rects
                            .into_iter()
                            .map(|mut rect| {
                                rect.pos += item_rect.pos;
                                rect
                            })
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        captured_draw_color_rects(cx, &inner.text_flow.draw_selection)
                    });
                if !used_painted_selection && !reader_plain_paragraph(para) {
                    crate::reader_inline_code::correct_rects(cx, &mut raw);
                }
                inner.text_flow.draw_selection.end_many_instances(cx);
                if measure {
                    painted_bottom = painted_bottom.max(
                        raw.iter()
                            .map(|rect| rect.pos.y + rect.size.y - item_rect.pos.y - 2.0)
                            .fold(0.0_f64, f64::max),
                    );
                    if painted_cuts.is_empty() {
                        page_lines = reader_pagination_rows(&raw);
                    }
                } else {
                    let normalized = if para.contains("<reader_math") {
                        normalize_math_selection_rects(&raw)
                    } else {
                        normalize_rich_selection_rects(&raw)
                    };
                    let (draw_current_now, cache_for_reuse) = reader_geometry_capture_policy(
                        probe_range,
                        current_range,
                        width_stable && mapping_stable,
                    );
                    if draw_current_now && mapping_stable {
                        // Live selection is transient UI, not persistent cache.
                        // Paint this frame immediately even while a resized item
                        // is waiting for its next stable-width frame.
                        captured_current_geometry = Some(normalized.clone());
                    }
                    if cache_for_reuse {
                        if let Some(key) = probe_range.map(make_geometry_key) {
                            self.range_geometry_cache
                                .insert(key, rects_relative_to(&normalized, item_rect.pos));
                        }
                    } else if mapping_stable || self.text_map(item_id, para).is_some() {
                        // The ReaderList item was still transitioning from the
                        // old window width. Never poison the new-width cache with
                        // this frame; request one stable redraw instead.
                        needs_geometry_redraw = true;
                    }
                }
            };
        }

        // Rich hit runs already describe every painted character, not just
        // TextFlow's single probe. Capture ALL missing marks in this draw;
        // scheduling one redraw per mark can stop after the first cached row
        // when the parent draw-list is reused (notably after partial recolour).
        if !measure && tracked && mapping_stable && width_stable {
            if let Some((_, _, runs)) = self.hit_runs.get(&item.widget_uid()) {
                for (range, key, _) in &highlight_entries {
                    if self.range_geometry_cache.contains_key(key) {
                        continue;
                    }
                    let Some((start, end)) = self
                        .text_maps
                        .get(&item_id)
                        .and_then(|(_, map)| map.native_range(*range))
                    else {
                        continue;
                    };
                    let raw = crate::reader_hit::selection_rects(runs, start, end);
                    if !raw.is_empty() {
                        let normalized = if para.contains("<reader_math") {
                            normalize_math_selection_rects(&raw)
                        } else {
                            normalize_rich_selection_rects(&raw)
                        };
                        self.range_geometry_cache.insert(*key, normalized);
                    }
                }
            }
        }

        if !measure {
            // Permanent highlights and the current selection are drawn from
            // exactly the same captured rich-text geometry. Translate cached
            // item-relative rectangles so ReaderList scrolling cannot stale it.
            // In paged mode, filter/clamp per-line rectangles against the active
            // fragment clip so a highlighted edge line never bleeds a thin sliver
            // onto the adjacent page.
            let clip_rect = |rect: Rect| {
                page_clip.map_or(Some(rect), |clip| reader_rect_in_page_clip(rect, clip))
            };
            let mut paint = Vec::new();
            for (_, key, color) in &highlight_entries {
                if let Some(rects) = self.range_geometry_cache.get(key).cloned() {
                    for rect in rects {
                        let screen = Rect {
                            pos: rect.pos + item_rect.pos,
                            size: rect.size,
                        };
                        if let Some(visible) = clip_rect(screen) {
                            paint.push((*color, visible));
                        }
                    }
                } else if self.text_map(item_id, para).is_some() {
                    needs_geometry_redraw = true;
                }
            }
            for (color, rect) in disjoint_highlight_paint(paint) {
                self.draw_reader_selection.color = color;
                self.draw_reader_selection.draw_abs(cx, rect);
            }
            if let Some(key) = current_key {
                if let Some(rects) = captured_current_geometry {
                    self.draw_reader_selection.color = selection_color;
                    for rect in rects {
                        if let Some(visible) = clip_rect(rect) {
                            self.draw_reader_selection.draw_abs(cx, visible);
                        }
                    }
                } else if let Some(rects) = self.range_geometry_cache.get(&key).cloned() {
                    self.draw_reader_selection.color = selection_color;
                    for rect in rects {
                        let screen = Rect {
                            pos: rect.pos + item_rect.pos,
                            size: rect.size,
                        };
                        if let Some(visible) = clip_rect(screen) {
                            self.draw_reader_selection.draw_abs(cx, visible);
                        }
                    }
                }
            }
        }

        let mut boundaries = Vec::new();
        if measure && code_text.is_some() {
            let code = item.widget(cx, ids!(code_view));
            if let Some(view) = code.borrow::<makepad_code_editor::code_view::CodeView>() {
                if let Some(session) = &view.session {
                    let native = session.layout();
                    let rect = view.editor.area().rect(cx);
                    let scale = rect.size.y / native.height().max(1.0);
                    let mut source = 0;
                    for (index, line) in native
                        .lines(0, native.as_text().as_lines().len())
                        .enumerate()
                    {
                        if index > 0 {
                            boundaries.push(crate::reader_columns::LineBoundary {
                                y: rect.pos.y - item_rect.pos.y
                                    + item_margin.top
                                    + line.y() * scale,
                                source,
                            });
                        }
                        source += line.text().len() + 1;
                    }
                }
            };
        }
        if !is_table && code_text.is_none() && (!painted_cuts.is_empty() || !page_lines.is_empty())
        {
            let native_len = item.selection_text_len();
            let isolated_text_map = if isolated {
                let html = item.widget(cx, ids!(para_html));
                html.borrow::<Html>()
                    .and_then(|inner| crate::reader_text::native_text(&inner.text_flow))
                    .and_then(|native| {
                        crate::reader_text::TextMap::from_html(&source_text, para, native)
                    })
            } else {
                None
            };
            let active_map = if isolated {
                isolated_text_map.as_ref()
            } else {
                self.text_map(item_id, para)
            };
            if !painted_cuts.is_empty() {
                for (cut_y, native) in painted_cuts {
                    let source = active_map.map_or_else(
                        || reader_fallback_source_index(native, native_len, source_len),
                        |map| map.source_index(native),
                    );
                    boundaries.push(crate::reader_columns::LineBoundary {
                        y: (cut_y + item_margin.top).max(0.0),
                        source,
                    });
                }
            } else {
                for (cut_y, point) in page_lines {
                    if let Some(native) = item.selection_point_to_char_index(cx, point) {
                        let source = active_map.map_or_else(
                            || reader_fallback_source_index(native, native_len, source_len),
                            |map| map.source_index(native),
                        );
                        boundaries.push(crate::reader_columns::LineBoundary {
                            y: (cut_y - item_rect.pos.y + item_margin.top).max(0.0),
                            source,
                        });
                    }
                }
            }
        }
        if needs_geometry_redraw && !measure {
            self.view.area().redraw(cx);
        }
        boundaries.sort_by(|a, b| a.y.total_cmp(&b.y));
        boundaries.dedup_by(|a, b| (a.y - b.y).abs() < 0.5);
        crate::reader_columns::BlockMetrics {
            height: if figure_source {
                0.
            } else {
                reader_block_visual_height(item_rect.size.y, painted_bottom)
                    + item_margin.top
                    + item_margin.bottom
            },
            boundaries,
            keep_together: is_table || code_text.is_some() || para.contains("<img"),
        }
    }
}
