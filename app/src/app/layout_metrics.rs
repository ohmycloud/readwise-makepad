//! Pure responsive layout geometry, safe-area sizing, overlay anchoring, and swipe tracking.

use super::*;

pub(in crate::app) const PARA_COUNT: usize = 200;
pub(in crate::app) const COMPACT_LAYOUT_BREAKPOINT: f64 = 720.0;
#[cfg(any(target_os = "macos", test))]
pub(in crate::app) const DESKTOP_MIN_WINDOW_WIDTH: f64 = COMPACT_LAYOUT_BREAKPOINT;
pub(in crate::app) const MOBILE_LANDSCAPE_COMPACT_HEIGHT: f64 = 600.0;
pub(in crate::app) const READER_SWIPE_MIN_DISTANCE: f64 = 64.0;
pub(in crate::app) const READER_SWIPE_MAX_DURATION: f64 = 0.9;
pub(in crate::app) const READER_SWIPE_AXIS_RATIO: f64 = 1.35;
pub(in crate::app) const READER_SWIPE_VERTICAL_CANCEL: f64 = 28.0;

pub(in crate::app) fn current_clipped_rect(cx: &Cx, area: Area) -> Rect {
    if !area.is_valid(cx) {
        return Rect::default();
    }
    // A ScriptReapply can clear a draw list before its widgets receive fresh
    // Areas. Makepad's Area::is_valid checks the redraw ID, but not rect_id.
    if let Area::Rect(rect) = area {
        let Some(draw_list) = cx.draw_lists.checked_index(rect.draw_list_id) else {
            return Rect::default();
        };
        if rect.rect_id >= draw_list.rect_areas.len() {
            return Rect::default();
        }
    }
    area.clipped_rect(cx)
}

pub(in crate::app) fn is_touch_platform() -> bool {
    cfg!(any(target_os = "android", target_os = "ios"))
}

pub(in crate::app) fn uses_compact_layout_for_platform(size: DVec2, is_mobile: bool) -> bool {
    is_mobile
        && size.x > 0.0
        && size.y > 0.0
        && (size.x < COMPACT_LAYOUT_BREAKPOINT || size.y < MOBILE_LANDSCAPE_COMPACT_HEIGHT)
}

pub(in crate::app) fn uses_compact_layout(size: DVec2) -> bool {
    uses_compact_layout_for_platform(size, is_touch_platform())
}

/// Paged touch reading divides the viewport into left 22% (previous),
/// center 56% (toggle toolbar), and right 22% (next) tap zones.
pub(in crate::app) fn reader_paged_tap_turn(rect: Rect, tap: DVec2) -> Option<bool> {
    if rect.size.x <= 0.0 {
        return None;
    }
    let ratio = (tap.x - rect.pos.x) / rect.size.x;
    if ratio < 0.22 {
        Some(false)
    } else if ratio > 0.78 {
        Some(true)
    } else {
        None
    }
}

pub(in crate::app) fn screen_orientation_changed(old_size: DVec2, new_size: DVec2) -> bool {
    if old_size.x <= 0.0 || old_size.y <= 0.0 || new_size.x <= 0.0 || new_size.y <= 0.0 {
        return false;
    }
    (old_size.x > old_size.y) != (new_size.x > new_size.y)
}

pub(in crate::app) fn should_show_mobile_nav(
    compact_layout: bool,
    virtual_keyboard_open: bool,
) -> bool {
    compact_layout && !virtual_keyboard_open
}

pub(in crate::app) fn reader_body_top_inset(compact: bool, in_caption: bool) -> f64 {
    if compact || in_caption {
        0.0
    } else {
        54.0
    }
}

pub(in crate::app) fn mobile_reader_button_size(width: f64, insets: SafeAreaInsets) -> f64 {
    // Seven actions, five intra-group gaps, and 8px of padding at each edge.
    ((width - insets.left - insets.right - 26.0) / 7.0).clamp(24.0, 44.0)
}

pub(in crate::app) fn reader_customise_rect(size: DVec2, insets: SafeAreaInsets) -> Rect {
    crate::reader_settings_panel::popover_layout(size, insets, None, ReaderSettingsTab::Theme).0
}

pub(in crate::app) fn library_surface_visibility(visible_count: usize) -> (bool, bool) {
    // Keep the data-owning PortalList mounted even when it is empty. If it is
    // hidden, a responsive rebuild can leave it uninstantiated and later
    // set_visible calls become no-ops until another user action finds it.
    (visible_count == 0, true)
}

pub(in crate::app) fn shelf_grid_columns_for_width(width: f64) -> usize {
    // Match the number of columns to the space available for roughly 200px cards.
    // The row templates have six cells; narrow screens always keep two columns.
    ((width - 48.0 + 8.0) / 208.0).floor().clamp(2.0, 6.0) as usize
}

pub(in crate::app) fn shelf_grid_cover_height(width: f64, columns: usize) -> f64 {
    let columns = columns.max(1) as f64;
    // PortalList padding, row gaps, scrollbar, and the card's own padding.
    let cell_width = (width - 48.0 - 8.0 * (columns - 1.0) - 12.0) / columns;
    ((cell_width - 20.0).max(1.0) * 116.0 / 86.0).round()
}

pub(in crate::app) fn shelf_grid_row_count(book_count: usize, columns: usize) -> usize {
    book_count.div_ceil(columns.max(1))
}

pub(in crate::app) fn shelf_grid_book_index(
    row: usize,
    column: usize,
    columns: usize,
    book_count: usize,
) -> Option<usize> {
    let index = row.checked_mul(columns)?.checked_add(column)?;
    (index < book_count).then_some(index)
}

pub(in crate::app) fn shelf_cover_needs_load(
    loaded_covers: &HashMap<WidgetUid, Option<String>>,
    card_uid: WidgetUid,
    cover_path: &Option<String>,
) -> bool {
    // An empty ref cannot be cached safely. A real UID identifies the actual
    // PortalList card instance that owns the image texture, not merely the
    // book currently projected into that card.
    card_uid == WidgetUid(0) || loaded_covers.get(&card_uid) != Some(cover_path)
}

pub(in crate::app) const LIST_COVER_WIDTH_TO_HEIGHT: f64 = 44.0 / 56.0;

pub(in crate::app) fn shelf_list_cover_size(info_height: f64, shelf_width: f64) -> DVec2 {
    // Reserve the list's 48px padding, the card's 24px padding, two
    // 14px gaps, a 40px menu and at least 80px for text. Cover growth
    // must not narrow the text and recursively inflate the next measurement.
    let max_width = (shelf_width - 48.0 - 24.0 - 28.0 - 40.0 - 80.0).clamp(32.0, 128.0);
    let width = (info_height.max(0.0) * LIST_COVER_WIDTH_TO_HEIGHT).min(max_width);
    dvec2(width, width / LIST_COVER_WIDTH_TO_HEIGHT)
}

pub(in crate::app) fn reader_last_page_start(block_count: usize, blocks_per_page: usize) -> usize {
    let last = block_count.saturating_sub(1);
    let span = blocks_per_page.max(1);
    (last / span) * span
}

pub(in crate::app) fn reader_tap_opens_inline(action: &Action) -> bool {
    reader_tap_selectable_inline(action)
        || action.as_widget_action().is_some_and(|action| {
            matches!(action.cast(), RubyWordAction::Clicked { .. })
                || matches!(
                    action.cast(),
                    crate::chapter_image::ChapterImageAction::Open(_)
                        | crate::chapter_image::ChapterImageAction::OpenData(_)
                )
        })
}

pub(in crate::app) fn reader_tap_selectable_inline(action: &Action) -> bool {
    let Some(action) = action.as_widget_action() else {
        return false;
    };
    // Links navigate away so they wait for the double-tap word-selection window.
    // Ruby word cards are reversible overlays: open them immediately on tap and
    // dismiss/yield if a second press starts a double-tap word selection.
    matches!(
        action.cast(),
        makepad_widgets::html::HtmlLinkAction::Clicked { .. }
    )
}

pub(in crate::app) fn should_keep_started_reading_session(
    invalidated: bool,
    app_in_foreground: bool,
    on_reader_page: bool,
    is_current_book: bool,
) -> bool {
    !invalidated && app_in_foreground && on_reader_page && is_current_book
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ReaderSwipeDirection {
    Previous,
    Next,
}

pub(in crate::app) fn restored_page_after_rebuild(value: usize, has_current_book: bool) -> AppPage {
    let page = AppPage::from_persisted(value);
    if page == AppPage::Reader && !has_current_book {
        AppPage::Library
    } else {
        page
    }
}

pub(in crate::app) fn reader_swipe_direction(
    start: DVec2,
    end: DVec2,
    elapsed: f64,
) -> Option<ReaderSwipeDirection> {
    let delta = end - start;
    if !(0.0..=READER_SWIPE_MAX_DURATION).contains(&elapsed)
        || delta.x.abs() < READER_SWIPE_MIN_DISTANCE
        || delta.x.abs() < delta.y.abs() * READER_SWIPE_AXIS_RATIO
    {
        return None;
    }
    Some(if delta.x < 0.0 {
        ReaderSwipeDirection::Next
    } else {
        ReaderSwipeDirection::Previous
    })
}

#[derive(Default)]
pub(in crate::app) struct ReaderSwipeGesture {
    pub(in crate::app) origin: Option<(u64, DVec2, f64)>,
    pub(in crate::app) cancelled: bool,
    pub(in crate::app) vertical: bool,
    pub(in crate::app) allow_previous: bool,
    pub(in crate::app) allow_next: bool,
}

impl ReaderSwipeGesture {
    pub(in crate::app) fn begin(&mut self, uid: u64, abs: DVec2, time: f64) {
        self.origin = Some((uid, abs, time));
        self.cancelled = false;
        self.vertical = false;
        self.allow_previous = true;
        self.allow_next = true;
    }

    pub(in crate::app) fn cancel(&mut self) {
        self.origin = None;
        self.cancelled = true;
    }

    pub(in crate::app) fn update(
        &mut self,
        touch: &TouchPoint,
        event_time: f64,
    ) -> Option<ReaderSwipeDirection> {
        let Some((uid, start, start_time)) = self.origin else {
            return None;
        };
        if touch.uid != uid {
            self.cancel();
            return None;
        }
        let project = |pos: DVec2| {
            if self.vertical {
                dvec2(pos.y, pos.x)
            } else {
                pos
            }
        };
        let start = project(start);
        let end = project(touch.abs);
        let delta = end - start;
        if touch.state == TouchState::Move
            && delta.y.abs() > READER_SWIPE_VERTICAL_CANCEL
            && delta.y.abs() > delta.x.abs()
        {
            self.cancelled = true;
        }
        if touch.state != TouchState::Stop {
            return None;
        }
        self.origin = None;
        if self.cancelled {
            return None;
        }
        reader_swipe_direction(start, end, event_time - start_time).filter(|direction| {
            match direction {
                ReaderSwipeDirection::Previous => self.allow_previous,
                ReaderSwipeDirection::Next => self.allow_next,
            }
        })
    }
}

pub(in crate::app) const SELECTION_POPUP_MAX_WIDTH: f64 = 560.0;
pub(in crate::app) const SELECTION_POPUP_SIDE_INSET: f64 = 12.0;
pub(in crate::app) const SELECTION_POPUP_GAP: f64 = 10.0;
pub(in crate::app) const SELECTION_POPUP_ESTIMATED_HEIGHT: f64 = 44.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct SelectionActionStyle {
    pub(in crate::app) popup_pad: f64,
    pub(in crate::app) row_spacing: f64,
    pub(in crate::app) divider_margin_x: f64,
    pub(in crate::app) button_height: f64,
    pub(in crate::app) text_pad_x: f64,
    pub(in crate::app) text_spacing: f64,
    pub(in crate::app) text_icon_size: f64,
    pub(in crate::app) font_size: f32,
    pub(in crate::app) icon_btn_w: f64,
    pub(in crate::app) action_icon_size: f64,
    pub(in crate::app) swatch_size: f64,
}

/// Keeps all selection toolbar actions (`Ask AI | Explain Define ... Marker 4×Swatches Note`)
/// on a single horizontal row across phone and desktop widths without wrapping.
pub(in crate::app) fn selection_action_style(
    popup_width: f64,
    english: bool,
) -> SelectionActionStyle {
    if english {
        if popup_width >= 485.0 {
            SelectionActionStyle {
                popup_pad: 6.0,
                row_spacing: 2.0,
                divider_margin_x: 4.0,
                button_height: 32.0,
                text_pad_x: 6.5,
                text_spacing: 3.5,
                text_icon_size: 15.0,
                font_size: 10.5,
                icon_btn_w: 30.0,
                action_icon_size: 15.0,
                swatch_size: 30.0,
            }
        } else if popup_width >= 385.0 {
            SelectionActionStyle {
                popup_pad: 5.0,
                row_spacing: 1.0,
                divider_margin_x: 2.0,
                button_height: 30.0,
                text_pad_x: 4.5,
                text_spacing: 2.0,
                text_icon_size: 11.0,
                font_size: 9.0,
                icon_btn_w: 24.0,
                action_icon_size: 13.0,
                swatch_size: 23.0,
            }
        } else if popup_width >= 330.0 {
            SelectionActionStyle {
                popup_pad: 4.0,
                row_spacing: 1.0,
                divider_margin_x: 1.5,
                button_height: 29.0,
                text_pad_x: 4.0,
                text_spacing: 0.0,
                text_icon_size: 0.0,
                font_size: 8.5,
                icon_btn_w: 23.0,
                action_icon_size: 12.5,
                swatch_size: 22.0,
            }
        } else {
            SelectionActionStyle {
                popup_pad: 4.0,
                row_spacing: 0.5,
                divider_margin_x: 1.0,
                button_height: 28.0,
                text_pad_x: 3.0,
                text_spacing: 0.0,
                text_icon_size: 0.0,
                font_size: 7.5,
                icon_btn_w: 21.0,
                action_icon_size: 11.5,
                swatch_size: 20.0,
            }
        }
    } else if popup_width >= 445.0 {
        SelectionActionStyle {
            popup_pad: 6.0,
            row_spacing: 2.0,
            divider_margin_x: 4.0,
            button_height: 32.0,
            text_pad_x: 8.0,
            text_spacing: 5.0,
            text_icon_size: 16.0,
            font_size: 11.0,
            icon_btn_w: 30.0,
            action_icon_size: 16.0,
            swatch_size: 30.0,
        }
    } else if popup_width >= 385.0 {
        SelectionActionStyle {
            popup_pad: 5.0,
            row_spacing: 1.5,
            divider_margin_x: 3.0,
            button_height: 30.0,
            text_pad_x: 6.0,
            text_spacing: 3.0,
            text_icon_size: 13.0,
            font_size: 10.0,
            icon_btn_w: 27.0,
            action_icon_size: 14.0,
            swatch_size: 26.0,
        }
    } else if popup_width >= 345.0 {
        SelectionActionStyle {
            popup_pad: 4.0,
            row_spacing: 1.0,
            divider_margin_x: 2.0,
            button_height: 29.0,
            text_pad_x: 5.0,
            text_spacing: 2.5,
            text_icon_size: 12.0,
            font_size: 9.5,
            icon_btn_w: 24.0,
            action_icon_size: 13.0,
            swatch_size: 23.0,
        }
    } else if popup_width >= 325.0 {
        SelectionActionStyle {
            popup_pad: 4.0,
            row_spacing: 1.0,
            divider_margin_x: 1.5,
            button_height: 28.0,
            text_pad_x: 4.0,
            text_spacing: 2.0,
            text_icon_size: 11.0,
            font_size: 9.0,
            icon_btn_w: 23.0,
            action_icon_size: 12.5,
            swatch_size: 22.0,
        }
    } else {
        SelectionActionStyle {
            popup_pad: 4.0,
            row_spacing: 0.5,
            divider_margin_x: 1.5,
            button_height: 28.0,
            text_pad_x: 4.0,
            text_spacing: 0.0,
            text_icon_size: 0.0,
            font_size: 9.0,
            icon_btn_w: 22.0,
            action_icon_size: 12.0,
            swatch_size: 21.0,
        }
    }
}

pub(in crate::app) fn selection_popup_height(viewport: Rect, content_height: f64) -> f64 {
    content_height
        .max(1.0)
        .min((viewport.size.y - SELECTION_POPUP_SIDE_INSET * 2.0).max(1.0))
}

pub(in crate::app) const WORD_CARD_MAX_WIDTH: f64 = 480.0;
pub(in crate::app) const WORD_CARD_SIDE_INSET: f64 = 12.0;
pub(in crate::app) const WORD_CARD_NARROW_SIDE_INSET: f64 = 8.0;
pub(in crate::app) const WORD_CARD_GAP: f64 = 15.0;
pub(in crate::app) const WORD_CARD_MIN_HEIGHT: f64 = 152.0;
pub(in crate::app) const WORD_CARD_MAX_HEIGHT: f64 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct WordCardAnchor {
    /// Horizontal center of the target word (arrow target X).
    pub(in crate::app) x: f64,
    /// Top clearance boundary (includes ruby gloss above the word when present).
    pub(in crate::app) top: f64,
    /// Bottom clearance boundary (bottom edge of the word row).
    pub(in crate::app) bottom: f64,
}

impl WordCardAnchor {
    pub(in crate::app) fn from_rect(bounds: Rect) -> Self {
        Self {
            x: bounds.pos.x + bounds.size.x * 0.5,
            top: bounds.pos.y,
            bottom: bounds.pos.y + bounds.size.y.max(0.0),
        }
    }

    pub(in crate::app) fn from_point(point: DVec2, half_height: f64) -> Self {
        let half_height = half_height.max(0.0);
        Self {
            x: point.x,
            top: point.y - half_height,
            bottom: point.y + half_height,
        }
    }
}

pub(in crate::app) fn word_card_horizontal_inset(viewport: Rect) -> f64 {
    let preferred = if viewport.size.x < 420.0 {
        WORD_CARD_NARROW_SIDE_INSET
    } else {
        WORD_CARD_SIDE_INSET
    };
    preferred.min(viewport.size.x.max(0.0) * 0.25)
}

pub(in crate::app) fn word_card_width(viewport: Rect) -> f64 {
    let horizontal_inset = word_card_horizontal_inset(viewport);
    WORD_CARD_MAX_WIDTH.min((viewport.size.x - horizontal_inset * 2.0).max(1.0))
}

pub(in crate::app) fn word_card_height(viewport: Rect) -> f64 {
    WORD_CARD_MAX_HEIGHT.min((viewport.size.y - WORD_CARD_SIDE_INSET * 2.0).max(1.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct WordCardActionStyle {
    pub(in crate::app) foot_pad_x: f64,
    pub(in crate::app) foot_pad_y: f64,
    pub(in crate::app) row_spacing: f64,
    pub(in crate::app) button_height: f64,
    pub(in crate::app) button_pad_x: f64,
    pub(in crate::app) button_spacing: f64,
    pub(in crate::app) icon_size: f64,
    pub(in crate::app) font_size: f32,
}

/// Keeps all four word-card footer actions on a single horizontal row across
/// desktop, iOS, and Android widths without clipping or wrapping to two rows.
pub(in crate::app) fn word_card_action_style(
    card_width: f64,
    english: bool,
) -> WordCardActionStyle {
    if english {
        if card_width >= 460.0 {
            WordCardActionStyle {
                foot_pad_x: 10.0,
                foot_pad_y: 8.0,
                row_spacing: 4.0,
                button_height: 30.0,
                button_pad_x: 6.0,
                button_spacing: 2.5,
                icon_size: 11.0,
                font_size: 9.0,
            }
        } else if card_width >= 355.0 {
            WordCardActionStyle {
                foot_pad_x: 5.0,
                foot_pad_y: 7.0,
                row_spacing: 3.0,
                button_height: 28.0,
                button_pad_x: 3.5,
                button_spacing: 0.0,
                icon_size: 0.0,
                font_size: 8.0,
            }
        } else if card_width >= 336.0 {
            WordCardActionStyle {
                foot_pad_x: 4.0,
                foot_pad_y: 6.0,
                row_spacing: 2.5,
                button_height: 28.0,
                button_pad_x: 3.0,
                button_spacing: 0.0,
                icon_size: 0.0,
                font_size: 7.5,
            }
        } else {
            WordCardActionStyle {
                foot_pad_x: 4.0,
                foot_pad_y: 6.0,
                row_spacing: 2.0,
                button_height: 27.0,
                button_pad_x: 2.5,
                button_spacing: 0.0,
                icon_size: 0.0,
                font_size: 7.0,
            }
        }
    } else if card_width >= 450.0 {
        WordCardActionStyle {
            foot_pad_x: 12.0,
            foot_pad_y: 8.0,
            row_spacing: 6.0,
            button_height: 30.0,
            button_pad_x: 8.5,
            button_spacing: 4.0,
            icon_size: 14.0,
            font_size: 10.5,
        }
    } else if card_width >= 395.0 {
        WordCardActionStyle {
            foot_pad_x: 8.0,
            foot_pad_y: 7.0,
            row_spacing: 4.0,
            button_height: 29.0,
            button_pad_x: 6.0,
            button_spacing: 2.5,
            icon_size: 11.5,
            font_size: 9.5,
        }
    } else if card_width >= 365.0 {
        WordCardActionStyle {
            foot_pad_x: 6.0,
            foot_pad_y: 7.0,
            row_spacing: 3.5,
            button_height: 28.0,
            button_pad_x: 5.0,
            button_spacing: 2.0,
            icon_size: 10.5,
            font_size: 9.0,
        }
    } else if card_width >= 336.0 {
        WordCardActionStyle {
            foot_pad_x: 6.0,
            foot_pad_y: 6.0,
            row_spacing: 3.0,
            button_height: 28.0,
            button_pad_x: 4.0,
            button_spacing: 2.0,
            icon_size: 10.0,
            font_size: 8.5,
        }
    } else {
        WordCardActionStyle {
            foot_pad_x: 5.0,
            foot_pad_y: 6.0,
            row_spacing: 2.5,
            button_height: 27.0,
            button_pad_x: 3.0,
            button_spacing: 0.0,
            icon_size: 0.0,
            font_size: 8.0,
        }
    }
}

fn estimate_wrapped_lines(text: &str, max_width: f64, font_size: f64) -> usize {
    let max_width = max_width.max(40.0);
    let mut lines = 0usize;
    for raw_line in text.split('\n') {
        if raw_line.trim().is_empty() {
            lines += 1;
            continue;
        }
        let width: f64 = raw_line
            .chars()
            .map(|ch| {
                if ch.is_ascii() {
                    font_size * 0.65
                } else {
                    font_size * 1.28
                }
            })
            .sum();
        lines += (width / max_width).ceil().max(1.0) as usize;
    }
    lines.max(1)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn word_card_content_height(
    viewport: Rect,
    card_width: f64,
    senses: &[String],
    phonetic_visible: bool,
    context: &str,
    hint_visible: bool,
    body_font_size: f32,
    action_style: WordCardActionStyle,
) -> f64 {
    let max_height = word_card_height(viewport);
    let narrow = card_width < 400.0;
    let pad_x = if narrow { 14.0 } else { 18.0 };
    let head_pad_y = if narrow { 16.0 } else { 18.0 };
    let head_height = head_pad_y
        + 32.0
        + if phonetic_visible {
            3.0 + (body_font_size as f64) * 1.45
        } else {
            0.0
        };
    let body_inner_w = (card_width - pad_x * 2.0).max(120.0);
    let gloss_font = (body_font_size as f64) * 1.05;
    // Each numbered sense row reserves 18px for the number + 4px gap so wrapped
    // lines align with the sense text rather than the leading number.
    let sense_text_w = (body_inner_w - 22.0).max(80.0);
    let gloss_lines: usize = if senses.is_empty() {
        1
    } else {
        senses
            .iter()
            .map(|sense| estimate_wrapped_lines(sense, sense_text_w, gloss_font))
            .sum()
    };
    let sense_gaps = senses.len().saturating_sub(1) as f64 * 10.0;
    let mut body_height = 4.0 + 10.0 + (gloss_lines as f64) * (gloss_font * 1.65) + sense_gaps;
    if !context.trim().is_empty() {
        let ctx_font = (body_font_size as f64) * 0.95;
        let ctx_lines = estimate_wrapped_lines(context, body_inner_w, ctx_font);
        body_height += 8.0 + 15.0 + 3.0 + (ctx_lines as f64) * (ctx_font * 1.55);
    }
    // Small cushion prevents an unnecessary scrollbar from subpixel text height differences.
    body_height += 16.0;
    let foot_height = action_style.foot_pad_y * 2.0
        + action_style.button_height
        + if hint_visible { 6.0 + 16.0 } else { 0.0 };
    let desired = head_height + body_height + 1.0 + foot_height;
    desired.clamp(WORD_CARD_MIN_HEIGHT.min(max_height), max_height)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct SettingsOptionRowLayout {
    pub(in crate::app) stack_label: bool,
    pub(in crate::app) page_pad_x: f64,
    pub(in crate::app) row_spacing: f64,
    pub(in crate::app) option_spacing: f64,
    pub(in crate::app) tab_pad_x: f64,
    pub(in crate::app) tab_pad_y: f64,
    pub(in crate::app) font_size: f32,
}

/// Computes symmetric single-row sizing for Settings option rows (`阅读背景`, `翻页方式`, etc.)
/// so all 5 background choices and all 3 page-turn choices stay on one row across iOS, Android,
/// and desktop viewports.
pub(in crate::app) fn settings_option_row_layout(
    usable_width: f64,
    compact: bool,
    english: bool,
) -> SettingsOptionRowLayout {
    let page_pad_x = if compact || usable_width < 520.0 {
        if usable_width < 400.0 {
            14.0
        } else {
            16.0
        }
    } else {
        24.0
    };
    let content_width = (usable_width - page_pad_x * 2.0).max(240.0);
    if english {
        if content_width >= 560.0 {
            SettingsOptionRowLayout {
                stack_label: false,
                page_pad_x,
                row_spacing: 12.0,
                option_spacing: 8.0,
                tab_pad_x: 10.0,
                tab_pad_y: 6.0,
                font_size: 10.0,
            }
        } else if content_width >= 355.0 {
            SettingsOptionRowLayout {
                stack_label: true,
                page_pad_x,
                row_spacing: 6.0,
                option_spacing: 5.0,
                tab_pad_x: 6.5,
                tab_pad_y: 5.5,
                font_size: 9.0,
            }
        } else {
            SettingsOptionRowLayout {
                stack_label: true,
                page_pad_x,
                row_spacing: 6.0,
                option_spacing: 4.0,
                tab_pad_x: 4.5,
                tab_pad_y: 5.0,
                font_size: 8.0,
            }
        }
    } else if content_width >= 430.0 {
        SettingsOptionRowLayout {
            stack_label: false,
            page_pad_x,
            row_spacing: 12.0,
            option_spacing: 8.0,
            tab_pad_x: 10.0,
            tab_pad_y: 6.0,
            font_size: 10.0,
        }
    } else if content_width >= 345.0 {
        SettingsOptionRowLayout {
            stack_label: false,
            page_pad_x,
            row_spacing: 7.0,
            option_spacing: 5.0,
            tab_pad_x: 7.0,
            tab_pad_y: 5.5,
            font_size: 9.5,
        }
    } else {
        SettingsOptionRowLayout {
            stack_label: content_width < 305.0,
            page_pad_x,
            row_spacing: 6.0,
            option_spacing: 4.0,
            tab_pad_x: 6.0,
            tab_pad_y: 5.0,
            font_size: 9.0,
        }
    }
}
pub(in crate::app) const LIBRARY_ACTION_MENU_MAX_WIDTH: f64 = 238.0;
pub(in crate::app) const LIBRARY_ACTION_MENU_ESTIMATED_HEIGHT: f64 = 238.0;

pub(in crate::app) fn selection_popup_captures_pointer(
    popup_open: bool,
    selection_exists: bool,
    popup_rect: impl FnOnce() -> Rect,
    abs: DVec2,
) -> bool {
    popup_open && selection_exists && popup_rect().contains(abs)
}

pub(in crate::app) fn selection_popup_geometry(
    viewport: Rect,
    anchor: DVec2,
    popup_height: f64,
    max_width: f64,
) -> (DVec2, f64) {
    let horizontal_inset = SELECTION_POPUP_SIDE_INSET.min(viewport.size.x.max(0.0) * 0.25);
    let vertical_inset = SELECTION_POPUP_SIDE_INSET.min(viewport.size.y.max(0.0) * 0.25);
    let popup_width = max_width.min((viewport.size.x - horizontal_inset * 2.0).max(1.0));
    let min_x = viewport.pos.x + horizontal_inset;
    let max_x = (viewport.pos.x + viewport.size.x - horizontal_inset - popup_width).max(min_x);
    let x = (anchor.x - popup_width * 0.5).clamp(min_x, max_x);

    let popup_height = popup_height.max(1.0);
    let min_y = viewport.pos.y + vertical_inset;
    let max_y = (viewport.pos.y + viewport.size.y - vertical_inset - popup_height).max(min_y);
    let above = anchor.y - popup_height - SELECTION_POPUP_GAP;
    let below = anchor.y + SELECTION_POPUP_GAP;
    let y = if above >= min_y {
        above
    } else if below <= max_y {
        below
    } else {
        above.clamp(min_y, max_y)
    };
    (dvec2(x, y.clamp(min_y, max_y)), popup_width)
}

pub(in crate::app) fn reader_overlay_viewport(
    viewport: Rect,
    size: DVec2,
    safe: SafeAreaInsets,
) -> Rect {
    let left = viewport.pos.x.max(safe.left);
    let top = viewport.pos.y.max(safe.top);
    let right = (viewport.pos.x + viewport.size.x).min(size.x - safe.right);
    let bottom = (viewport.pos.y + viewport.size.y).min(size.y - safe.bottom);
    Rect {
        pos: dvec2(left, top),
        size: dvec2((right - left).max(0.0), (bottom - top).max(0.0)),
    }
}

pub(in crate::app) fn word_card_geometry(
    viewport: Rect,
    anchor: WordCardAnchor,
    card_height: f64,
) -> (DVec2, f64) {
    let horizontal_inset = word_card_horizontal_inset(viewport);
    let vertical_inset = WORD_CARD_SIDE_INSET.min(viewport.size.y.max(0.0) * 0.25);
    let card_width = word_card_width(viewport);
    let min_x = viewport.pos.x + horizontal_inset;
    let max_x = (viewport.pos.x + viewport.size.x - horizontal_inset - card_width).max(min_x);
    let x = (anchor.x - card_width * 0.5).clamp(min_x, max_x);

    let card_height = card_height.max(1.0);
    let min_y = viewport.pos.y + vertical_inset;
    let max_y = (viewport.pos.y + viewport.size.y - vertical_inset - card_height).max(min_y);
    let below = anchor.bottom + WORD_CARD_GAP;
    let above = anchor.top - card_height - WORD_CARD_GAP;
    let y = if below <= max_y {
        below
    } else if above >= min_y {
        above
    } else {
        let space_below = (viewport.pos.y + viewport.size.y) - anchor.bottom;
        let space_above = anchor.top - viewport.pos.y;
        if space_below >= space_above {
            below.clamp(min_y, max_y)
        } else {
            above.clamp(min_y, max_y)
        }
    };
    (dvec2(x, y.clamp(min_y, max_y)), card_width)
}

pub(in crate::app) fn word_card_arrow_layout(
    position: DVec2,
    width: f64,
    card_height: f64,
    anchor: WordCardAnchor,
) -> (f64, bool, bool) {
    let arrow_x = (anchor.x - 12.0).clamp(
        position.x + 20.0,
        (position.x + width - 44.0).max(position.x + 20.0),
    );
    // The arrow protrudes 11px outside the card border (12px view offset with tip at y=1).
    // Only display an arrow when it stays clear of the target word/gloss; never point at an
    // unrelated line when a short viewport forces the card to overlap the target.
    let show_top = position.y >= anchor.bottom + 11.0;
    let show_bottom = !show_top && position.y + card_height <= anchor.top - 11.0;
    (arrow_x, show_top, show_bottom)
}

pub(in crate::app) fn library_action_menu_geometry(
    viewport: Rect,
    anchor: Rect,
    menu_height: f64,
) -> (DVec2, f64) {
    let inset = 8.0_f64.min(viewport.size.x.max(0.0) * 0.2);
    let width = LIBRARY_ACTION_MENU_MAX_WIDTH.min((viewport.size.x - inset * 2.0).max(1.0));
    let min_x = viewport.pos.x + inset;
    let max_x = (viewport.pos.x + viewport.size.x - inset - width).max(min_x);
    let x = (anchor.pos.x + anchor.size.x - width).clamp(min_x, max_x);
    let min_y = viewport.pos.y + inset;
    let max_y = (viewport.pos.y + viewport.size.y - inset - menu_height).max(min_y);
    let below = anchor.pos.y + anchor.size.y + 6.0;
    let above = anchor.pos.y - menu_height - 6.0;
    let y = if below <= max_y {
        below
    } else if above >= min_y {
        above
    } else {
        below.clamp(min_y, max_y)
    };
    (dvec2(x, y), width)
}

pub(in crate::app) fn library_card_release_opens_reader(
    menu_was_open: bool,
    release_is_over: bool,
    release_was_tap: bool,
) -> bool {
    !menu_was_open && release_is_over && release_was_tap
}

#[cfg(test)]
mod reader_icon_tests {
    #[test]
    fn toolbar_icons_have_renderable_svg_geometry() {
        let icons = [
            include_str!("../../resources/icons/reader_back.svg"),
            include_str!("../../resources/icons/reader_contents.svg"),
            include_str!("../../resources/icons/reader_bookmarks.svg"),
            include_str!("../../resources/icons/reader_notes.svg"),
            include_str!("../../resources/icons/reader_search.svg"),
            include_str!("../../resources/icons/reader_bookmark.svg"),
            include_str!("../../resources/icons/reader_bookmark_filled.svg"),
            include_str!("../../resources/icons/reader_settings.svg"),
            include_str!("../../resources/icons/nav_reading.svg"),
            include_str!("../../resources/icons/nav_shelf.svg"),
            include_str!("../../resources/icons/nav_vocab.svg"),
            include_str!("../../resources/icons/nav_profile.svg"),
            include_str!("../../resources/icons/nav_time.svg"),
            include_str!("../../resources/icons/nav_completed.svg"),
            include_str!("../../resources/icons/nav_chat.svg"),
            include_str!("../../resources/icons/nav_skills.svg"),
        ];
        for svg in icons {
            let document = makepad_widgets::makepad_draw::svg::parse_svg(svg);
            let (left, top, right, bottom) = document.compute_bounds().expect("icon geometry");
            assert!(right > left && bottom > top);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct ThemesPageLayout {
    pub(in crate::app) page_pad_x: f64,
    pub(in crate::app) page_pad_top: f64,
    pub(in crate::app) card_cols: usize,
    pub(in crate::app) card_width: f64,
    pub(in crate::app) card_gap: f64,
    pub(in crate::app) swatch_cols: usize,
    pub(in crate::app) swatch_width: f64,
    pub(in crate::app) swatch_gap: f64,
    pub(in crate::app) hex_input_width: f64,
    pub(in crate::app) hex_row_spacing: f64,
    pub(in crate::app) hex_btn_pad_x: f64,
    pub(in crate::app) tab_pad_x: f64,
    pub(in crate::app) tab_pad_y: f64,
    pub(in crate::app) tab_font_size: f64,
    pub(in crate::app) hide_duplicate_title: bool,
}

/// Computes responsive card, swatch, and control geometry for `PageThemes`
/// across desktop, tablet, and narrow Android/iOS viewports.
pub(in crate::app) fn themes_page_layout(usable_width: f64, compact: bool) -> ThemesPageLayout {
    let page_pad_x = if !compact {
        24.0
    } else if usable_width < 360.0 {
        12.0
    } else if usable_width < 380.0 {
        14.0
    } else {
        16.0
    };
    let page_pad_top = if compact { 10.0 } else { 24.0 };
    let sidebar_width = if compact { 0.0 } else { 173.0 };
    let content_width = ((usable_width - sidebar_width) - page_pad_x * 2.0).clamp(220.0, 860.0);

    let (card_cols, card_gap): (usize, f64) = if content_width >= 760.0 {
        (4, 14.0)
    } else if content_width >= 540.0 {
        (3, 12.0)
    } else if content_width >= 312.0 {
        (2, if content_width < 350.0 { 10.0 } else { 12.0 })
    } else {
        (1, 10.0)
    };
    let card_width =
        ((content_width - card_gap * (card_cols.saturating_sub(1) as f64)) / card_cols as f64)
            .floor()
            .max(140.0);

    // 24 Chinese traditional swatches divide evenly into 12x2, 8x3, or 6x4 rows.
    let (swatch_cols, swatch_gap) = if content_width >= 720.0 {
        (12, 7.0)
    } else if content_width >= 480.0 {
        (8, 7.0)
    } else {
        (6, 6.0)
    };
    let swatch_width = ((content_width - swatch_gap * (swatch_cols - 1) as f64)
        / swatch_cols as f64)
        .floor()
        .max(42.0);

    let (hex_input_width, hex_row_spacing, hex_btn_pad_x) = if compact {
        (88.0, 6.0, 9.0)
    } else {
        (112.0, 10.0, 12.0)
    };
    let (tab_pad_x, tab_pad_y, tab_font_size) = if compact {
        (if content_width < 340.0 { 7.0 } else { 8.5 }, 5.0, 11.5)
    } else {
        (10.0, 6.0, 12.0)
    };

    ThemesPageLayout {
        page_pad_x,
        page_pad_top,
        card_cols,
        card_width,
        card_gap,
        swatch_cols,
        swatch_width,
        swatch_gap,
        hex_input_width,
        hex_row_spacing,
        hex_btn_pad_x,
        tab_pad_x,
        tab_pad_y,
        tab_font_size,
        hide_duplicate_title: compact,
    }
}

#[cfg(test)]
mod responsive_layout_tests {
    use super::*;

    #[test]
    fn compact_layout_keeps_mobile_phones_compact_in_both_orientations() {
        assert!(uses_compact_layout_for_platform(dvec2(390.0, 844.0), true));
        assert!(uses_compact_layout_for_platform(dvec2(844.0, 390.0), true));
        assert!(uses_compact_layout_for_platform(dvec2(719.0, 900.0), true));
        assert!(!uses_compact_layout_for_platform(
            dvec2(768.0, 1024.0),
            true
        ));
        assert!(!uses_compact_layout_for_platform(
            dvec2(1133.0, 744.0),
            true
        ));
        assert!(!uses_compact_layout_for_platform(
            dvec2(844.0, 390.0),
            false
        ));
        assert!(!uses_compact_layout_for_platform(
            dvec2(600.0, 900.0),
            false
        ));
        assert!(!uses_compact_layout_for_platform(dvec2(0.0, 0.0), true));
    }

    #[test]
    fn mobile_toolbar_actions_fit_phone_widths_and_cutout_insets() {
        for (width, insets) in [
            (320.0, SafeAreaInsets::default()),
            (360.0, SafeAreaInsets::default()),
            (390.0, SafeAreaInsets::default()),
            (
                844.0,
                SafeAreaInsets {
                    left: 44.0,
                    right: 44.0,
                    ..Default::default()
                },
            ),
        ] {
            let button = mobile_reader_button_size(width, insets);
            assert!(button >= 40.0);
            assert!(button <= 44.0);
            assert!(7.0 * button + 26.0 + insets.left + insets.right <= width + 0.001);
        }
        // The mobile bar is an overlay, so showing it never reduces the body.
        assert_eq!(reader_body_top_inset(true, false), 0.0);
        assert_eq!(reader_body_top_inset(true, true), 0.0);
        assert_eq!(reader_body_top_inset(false, true), 0.0);
        assert_eq!(reader_body_top_inset(false, false), 54.0);
    }

    #[test]
    fn customise_dialog_fits_the_safe_area_in_both_phone_orientations() {
        for (size, insets) in [
            (dvec2(320.0, 568.0), SafeAreaInsets::default()),
            (
                dvec2(390.0, 844.0),
                SafeAreaInsets {
                    top: 47.0,
                    bottom: 34.0,
                    ..Default::default()
                },
            ),
            (
                dvec2(844.0, 390.0),
                SafeAreaInsets {
                    left: 44.0,
                    right: 44.0,
                    bottom: 21.0,
                    ..Default::default()
                },
            ),
            (dvec2(1080.0, 720.0), SafeAreaInsets::default()),
        ] {
            let rect = reader_customise_rect(size, insets);
            assert!(rect.pos.x >= insets.left + 12.0);
            assert!(rect.pos.y >= insets.top + 12.0);
            assert!(rect.pos.x + rect.size.x <= size.x - insets.right - 12.0);
            assert!(rect.pos.y + rect.size.y <= size.y - insets.bottom - 12.0);
            assert!(rect.size.x >= 296.0);
            assert!(
                rect.size.y <= crate::reader_settings_panel::POPOVER_HEIGHT && rect.size.y >= 200.0
            );
        }
    }

    #[test]
    fn mobile_rotation_is_distinct_from_same_orientation_resize() {
        assert!(screen_orientation_changed(
            dvec2(390.0, 844.0),
            dvec2(844.0, 390.0)
        ));
        assert!(!screen_orientation_changed(
            dvec2(390.0, 844.0),
            dvec2(430.0, 932.0)
        ));
        assert!(!screen_orientation_changed(
            dvec2(0.0, 0.0),
            dvec2(844.0, 390.0)
        ));
    }

    #[test]
    fn library_portal_list_stays_mounted_behind_the_empty_state() {
        assert_eq!(library_surface_visibility(0), (true, true));
        assert_eq!(library_surface_visibility(3), (false, true));
    }

    #[test]
    fn mobile_navigation_stays_hidden_while_the_virtual_keyboard_is_open() {
        assert!(should_show_mobile_nav(true, false));
        assert!(!should_show_mobile_nav(true, true));
        assert!(!should_show_mobile_nav(false, false));
        assert!(!should_show_mobile_nav(false, true));
    }

    #[test]
    fn same_process_rebuild_restores_navigation_without_showing_sample_reader() {
        assert_eq!(
            restored_page_after_rebuild(AppPage::Reader.persisted(), true),
            AppPage::Reader
        );
        assert_eq!(
            restored_page_after_rebuild(AppPage::Reader.persisted(), false),
            AppPage::Library
        );
        assert_eq!(
            restored_page_after_rebuild(AppPage::Vocab.persisted(), false),
            AppPage::Vocab
        );
        for page in [AppPage::ReadingHome, AppPage::Profile, AppPage::Notes] {
            assert_eq!(AppPage::from_persisted(page.persisted()), page);
            assert_eq!(restored_page_after_rebuild(page.persisted(), false), page);
        }
        assert_eq!(AppPage::Settings.persisted(), 6);
        assert_eq!(
            restored_page_after_rebuild(usize::MAX, true),
            AppPage::Library
        );
    }

    #[test]
    fn long_press_and_double_click_share_word_boundaries() {
        assert_eq!(word_range_at("read wise", 2), Some((0, 4)));
        assert_eq!(word_range_at("can't stop", 3), Some((0, 5)));
        assert_eq!(word_range_at("阅读", 3), Some((0, 6)));
        assert_eq!(word_range_at("A—can’t", 7), Some((4, 11)));
        assert_eq!(word_range_at("read wise", 4), None);
        assert_eq!(word_range_at("阅读。", 6), Some((6, 9)));
        assert_eq!(word_range_at("é—word", 2), Some((2, 5)));
    }

    #[test]
    fn invalidated_or_background_session_is_finished_instead_of_kept() {
        assert!(should_keep_started_reading_session(false, true, true, true));
        assert!(!should_keep_started_reading_session(true, true, true, true));
        assert!(!should_keep_started_reading_session(
            false, false, true, true
        ));
        assert!(!should_keep_started_reading_session(
            false, true, false, true
        ));
        assert!(!should_keep_started_reading_session(
            false, true, true, false
        ));
    }

    #[test]
    fn horizontal_reader_swipes_have_direction_and_reject_scrolls() {
        assert_eq!(
            reader_swipe_direction(dvec2(300.0, 400.0), dvec2(210.0, 410.0), 0.4),
            Some(ReaderSwipeDirection::Next)
        );
        assert_eq!(
            reader_swipe_direction(dvec2(100.0, 400.0), dvec2(180.0, 390.0), 0.4),
            Some(ReaderSwipeDirection::Previous)
        );
        assert_eq!(
            reader_swipe_direction(dvec2(300.0, 400.0), dvec2(260.0, 300.0), 0.4),
            None
        );
        assert_eq!(
            reader_swipe_direction(dvec2(300.0, 400.0), dvec2(220.0, 400.0), 1.2),
            None
        );
    }

    #[test]
    fn vertical_swipes_cross_only_the_edge_where_the_gesture_started() {
        let stop = |x, y| TouchPoint {
            state: TouchState::Stop,
            abs: dvec2(x, y),
            time: 1.4,
            uid: 1,
            rotation_angle: 0.0,
            force: 1.0,
            radius: dvec2(1.0, 1.0),
            handled: Default::default(),
            sweep_lock: Default::default(),
        };
        for (previous, next, end, expected) in [
            (false, false, stop(200.0, 300.0), None),
            (
                false,
                true,
                stop(200.0, 300.0),
                Some(ReaderSwipeDirection::Next),
            ),
            (false, true, stop(200.0, 500.0), None),
            (
                true,
                false,
                stop(200.0, 500.0),
                Some(ReaderSwipeDirection::Previous),
            ),
            (true, true, stop(100.0, 400.0), None),
        ] {
            let mut gesture = ReaderSwipeGesture::default();
            gesture.begin(1, dvec2(200.0, 400.0), 1.0);
            gesture.vertical = true;
            gesture.allow_previous = previous;
            gesture.allow_next = next;
            assert_eq!(gesture.update(&end, 1.4), expected);
            assert_eq!(gesture.update(&end, 1.5), None);
        }
    }

    #[test]
    fn long_press_cancel_prevents_both_horizontal_and_vertical_page_turns() {
        for vertical in [false, true] {
            let mut gesture = ReaderSwipeGesture::default();
            gesture.begin(1, dvec2(200.0, 400.0), 1.0);
            gesture.vertical = vertical;
            gesture.cancel();
            let end = TouchPoint {
                state: TouchState::Stop,
                abs: dvec2(100.0, 300.0),
                time: 1.4,
                uid: 1,
                rotation_angle: 0.0,
                force: 1.0,
                radius: dvec2(1.0, 1.0),
                handled: Default::default(),
                sweep_lock: Default::default(),
            };
            assert_eq!(gesture.update(&end, 1.4), None);
        }
    }
}

#[cfg(test)]
mod selection_popup_tests {
    use super::*;

    #[test]
    fn hidden_popup_never_reads_its_stale_draw_rect() {
        use std::cell::Cell;

        let stale_rect = Rect {
            pos: dvec2(100.0, 100.0),
            size: dvec2(520.0, 56.0),
        };
        let pointer = dvec2(200.0, 120.0);
        let area_read = Cell::new(false);
        assert!(!selection_popup_captures_pointer(
            false,
            true,
            || {
                area_read.set(true);
                stale_rect
            },
            pointer,
        ));
        assert!(!area_read.get());
        assert!(selection_popup_captures_pointer(
            true,
            true,
            || stale_rect,
            pointer,
        ));
        assert!(!selection_popup_captures_pointer(
            true,
            false,
            || stale_rect,
            pointer,
        ));
    }

    #[test]
    fn popup_prefers_above_selection_and_stays_inside_viewport() {
        let viewport = Rect {
            pos: dvec2(100.0, 80.0),
            size: dvec2(800.0, 600.0),
        };
        let (position, width) = selection_popup_geometry(
            viewport,
            dvec2(500.0, 400.0),
            76.0,
            SELECTION_POPUP_MAX_WIDTH,
        );
        assert_eq!(width, 560.0);
        assert_eq!(position, dvec2(220.0, 314.0));
    }

    #[test]
    fn popup_flips_below_and_shrinks_for_a_narrow_viewport() {
        let viewport = Rect {
            pos: dvec2(20.0, 40.0),
            size: dvec2(320.0, 500.0),
        };
        let (position, width) =
            selection_popup_geometry(viewport, dvec2(28.0, 55.0), 76.0, SELECTION_POPUP_MAX_WIDTH);
        assert_eq!(width, 296.0);
        assert_eq!(position, dvec2(32.0, 65.0));
    }

    #[test]
    fn popup_clamps_to_bottom_when_neither_side_has_enough_space() {
        let viewport = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(260.0, 100.0),
        };
        let (position, _) = selection_popup_geometry(
            viewport,
            dvec2(130.0, 50.0),
            90.0,
            SELECTION_POPUP_MAX_WIDTH,
        );
        assert_eq!(position.y, 12.0);
    }

    #[test]
    fn wrapped_selection_actions_stay_inside_mobile_safe_areas() {
        for (size, safe) in [
            (
                dvec2(320.0, 568.0),
                SafeAreaInsets {
                    top: 24.0,
                    bottom: 34.0,
                    ..SafeAreaInsets::default()
                },
            ),
            (
                dvec2(844.0, 390.0),
                SafeAreaInsets {
                    left: 44.0,
                    right: 44.0,
                    bottom: 21.0,
                    ..SafeAreaInsets::default()
                },
            ),
        ] {
            let viewport = reader_overlay_viewport(
                Rect {
                    pos: dvec2(0.0, 0.0),
                    size,
                },
                size,
                safe,
            );
            for anchor in [dvec2(0.0, 0.0), size * 0.5, size, size + dvec2(20.0, 20.0)] {
                for height in [88.0, 126.0] {
                    let (position, width) = selection_popup_geometry(
                        viewport,
                        anchor,
                        height,
                        SELECTION_POPUP_MAX_WIDTH,
                    );
                    assert!(position.x >= safe.left);
                    assert!(position.y >= safe.top);
                    assert!(position.x + width <= size.x - safe.right);
                    assert!(position.y + height <= size.y - safe.bottom);
                }
            }
        }
    }

    #[test]
    fn tall_selection_content_scrolls_inside_short_safe_viewport() {
        let viewport = reader_overlay_viewport(
            Rect {
                pos: dvec2(0.0, 0.0),
                size: dvec2(568.0, 240.0),
            },
            dvec2(568.0, 240.0),
            SafeAreaInsets {
                top: 24.0,
                bottom: 21.0,
                ..Default::default()
            },
        );
        let height = selection_popup_height(viewport, 400.0);
        let (pos, width) = selection_popup_geometry(
            viewport,
            dvec2(280.0, 210.0),
            height,
            SELECTION_POPUP_MAX_WIDTH,
        );
        assert_eq!(height, viewport.size.y - 24.0);
        assert!(pos.y >= 24.0);
        assert!(pos.y + height <= 219.0);
        assert!(pos.x + width <= 568.0);
    }

    #[test]
    fn word_card_stays_near_the_clicked_word() {
        let viewport = Rect {
            pos: dvec2(100.0, 80.0),
            size: dvec2(800.0, 600.0),
        };
        let anchor = WordCardAnchor::from_rect(Rect {
            pos: dvec2(470.0, 385.0),
            size: dvec2(60.0, 33.0),
        });
        let (position, width) = word_card_geometry(viewport, anchor, 116.0);
        assert_eq!(width, 480.0);
        assert_eq!(position, dvec2(260.0, 433.0));
        let (arrow_x, show_top, show_bottom) =
            word_card_arrow_layout(position, width, 116.0, anchor);
        assert_eq!(arrow_x, 488.0);
        assert!(show_top && !show_bottom);
        // Top arrow tip (position.y - 11) stays strictly below the word's bottom edge.
        assert!(position.y - 11.0 > anchor.bottom);
    }

    #[test]
    fn word_card_flips_below_and_shrinks_on_mobile() {
        let viewport = Rect {
            pos: dvec2(20.0, 40.0),
            size: dvec2(320.0, 500.0),
        };
        let anchor = WordCardAnchor::from_point(dvec2(28.0, 55.0), 0.0);
        let (position, width) = word_card_geometry(viewport, anchor, 116.0);
        assert_eq!(width, 304.0);
        assert_eq!(position, dvec2(28.0, 70.0));
    }

    #[test]
    fn word_card_flips_above_the_last_line_and_clears_gloss() {
        let viewport = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(800.0, 700.0),
        };
        // Word at y=650..670 with gloss above it at y=635..650.
        let anchor = WordCardAnchor {
            x: 400.0,
            top: 635.0,
            bottom: 670.0,
        };
        let (position, width) = word_card_geometry(viewport, anchor, 320.0);
        assert_eq!(position.y, 300.0);
        let (arrow_x, show_top, show_bottom) =
            word_card_arrow_layout(position, width, 320.0, anchor);
        assert_eq!(arrow_x, 388.0);
        assert!(!show_top && show_bottom);
        // Bottom arrow tip (position.y + height + 11) stays strictly above the gloss top.
        assert!(position.y + 320.0 + 11.0 < anchor.top);
    }

    #[test]
    fn word_card_hides_arrow_when_short_viewport_forces_overlap() {
        let viewport = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(800.0, 300.0),
        };
        let anchor = WordCardAnchor {
            x: 400.0,
            top: 130.0,
            bottom: 165.0,
        };
        let height = word_card_height(viewport);
        let (position, width) = word_card_geometry(viewport, anchor, height);
        let (_, show_top, show_bottom) = word_card_arrow_layout(position, width, height, anchor);
        assert!(!show_top && !show_bottom);
    }

    #[test]
    fn word_card_content_height_is_compact_for_short_entries_and_grows_for_rich_entries() {
        let desktop = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(1280.0, 800.0),
        };
        let width = word_card_width(desktop);
        let style = word_card_action_style(width, false);
        let short_senses = vec!["网站（全球资讯网的主机站）".to_string()];
        let short = word_card_content_height(
            desktop,
            width,
            &short_senses,
            false,
            "Visit the official Zig website.",
            false,
            11.5,
            style,
        );
        // Short single-sense cards must stay compact instead of padding out to 340px.
        assert!((160.0..=215.0).contains(&short), "short height={short}");

        let rich_senses = vec![
            "(摩尔斯讯号的)点".to_string(),
            "[化] 小沙眼；小孔沙眼".to_string(),
            "补充释义示例条目，包含足够长的中文释义文本以触发多行悬挂缩进换行排版".to_string(),
        ];
        let rich = word_card_content_height(
            desktop,
            width,
            &rich_senses,
            true,
            "one dit. The result is that every character takes nine dits of time to send.",
            true,
            11.5,
            style,
        );
        assert!(rich > short + 60.0, "rich={rich}, short={short}");
        assert!(rich <= WORD_CARD_MAX_HEIGHT);
    }

    #[test]
    fn word_card_four_actions_fit_one_row_across_phone_and_desktop_widths() {
        let estimated_row_width = |style: WordCardActionStyle, english: bool| -> f64 {
            let text_w = if english {
                // "Mark as Known" + "Add to Vocabulary" + "Dictionary" + "Copy Word" = 49 chars
                49.0 * (style.font_size as f64) * 0.78
            } else {
                // "标为已认识" + "加入生词本" + "在词典中查看" + "复制单词" = 20 CJK chars
                20.0 * (style.font_size as f64) * 1.45
            };
            let icons_w = if style.icon_size > 0.0 {
                3.0 * (style.icon_size + style.button_spacing)
            } else {
                0.0
            };
            let pads_w = 4.0 * style.button_pad_x * 2.0;
            let gaps_w = 3.0 * style.row_spacing;
            text_w + icons_w + pads_w + gaps_w
        };

        for screen_w in [320.0, 360.0, 375.0, 390.0, 430.0, 1280.0] {
            let viewport = Rect {
                pos: dvec2(0.0, 0.0),
                size: dvec2(screen_w, 800.0),
            };
            let card_w = word_card_width(viewport);
            for english in [false, true] {
                let style = word_card_action_style(card_w, english);
                let inner_w = card_w - style.foot_pad_x * 2.0;
                let row_w = estimated_row_width(style, english);
                assert!(
                    row_w <= inner_w,
                    "screen={screen_w} english={english} card_w={card_w} row_w={row_w:.1} > inner_w={inner_w:.1}"
                );
            }
        }

        // Structural guard: card_actions must stay single-row (`flow: Right`), never `wrap: true`,
        // and expose `card_copy_btn` directly without an extra "More" submenu.
        let reader_ui = include_str!("ui/pages_reader.rs");
        let actions_block = reader_ui
            .split("card_actions := View{")
            .nth(1)
            .unwrap()
            .split("card_hint :=")
            .next()
            .unwrap();
        assert!(actions_block.contains("flow: Right"));
        assert!(!actions_block.contains("wrap: true"));
        assert!(actions_block.contains("card_copy_btn :="));
        assert!(actions_block.contains("card_copied_btn :="));
        assert!(actions_block.contains("word_copied.svg"));
        assert!(!reader_ui.contains("card_more_btn"));
        assert!(!reader_ui.contains("card_more_menu"));

        // Structural guard: card_gloss renders hanging-indented numbered sense rows
        // (number column + wrapping meaning column) so wrapped lines align under the text.
        assert!(reader_ui.contains("let WordCardSenseRow = View{"));
        let sense_row_block = reader_ui
            .split("let WordCardSenseRow = View{")
            .nth(1)
            .unwrap()
            .split("let WordCardArrow")
            .next()
            .unwrap();
        assert!(sense_row_block.contains("flow: Right"));
        assert!(sense_row_block.contains("num := Label{"));
        assert!(sense_row_block.contains("meaning := Label{"));
        assert!(sense_row_block.contains("wrap: true"));
        assert_eq!(
            sense_row_block.matches("padding: 0.").count(),
            2,
            "both num and meaning labels must zero default Label padding to stay baseline-aligned"
        );
        let gloss_block = reader_ui
            .split("card_gloss := View{")
            .nth(1)
            .unwrap()
            .split("card_context_group :=")
            .next()
            .unwrap();
        assert!(gloss_block.contains("card_gloss_row_0 := WordCardSenseRow{}"));
        assert!(gloss_block.contains("card_gloss_row_7 := WordCardSenseRow{}"));

        // Structural guard: card_body defines a compact, capped scrollbar and
        // reader_scene_paint keeps its colors synced with the selected reading theme.
        let body_block = reader_ui
            .split("card_body := ScrollYView{")
            .nth(1)
            .unwrap()
            .split("card_gloss :=")
            .next()
            .unwrap();
        assert!(body_block.contains("scroll_bar_y"));
        assert!(body_block.contains("max_len"));
        let scene_paint = include_str!("controllers/reader_scene_paint.rs");
        assert!(scene_paint.contains("apply_scroll_view_bar_palette"));
        assert!(scene_paint.contains("ids!(card_body)"));
    }

    #[test]
    fn settings_background_and_turn_mode_rows_fit_one_row_on_ios_android_and_desktop() {
        let estimated_zh_row_width =
            |layout: SettingsOptionRowLayout, tabs: usize, total_cjk: usize| -> f64 {
                let cjk = (layout.font_size as f64) * 1.45;
                let options_w = (total_cjk - 4) as f64 * cjk
                    + (tabs as f64) * (layout.tab_pad_x * 2.0)
                    + ((tabs - 1) as f64) * layout.option_spacing;
                if layout.stack_label {
                    options_w
                } else {
                    4.0 * cjk + 6.0 + layout.row_spacing + options_w
                }
            };

        for (width, compact) in [
            (360.0, true),   // Android compact portrait
            (375.0, true),   // iPhone SE / mini
            (390.0, true),   // iPhone 14/15/16
            (430.0, true),   // iPhone Pro Max
            (1280.0, false), // Desktop
        ] {
            let zh = settings_option_row_layout(width, compact, false);
            assert!(
                !zh.stack_label,
                "Chinese settings rows should stay inline on width={width}"
            );
            let content_w = width - zh.page_pad_x * 2.0;
            // 阅读背景(4) + 纸白(2)+米黄(2)+浅绿(2)+夜间(2)+跟随主题(4) = 16 CJK chars, 5 tabs
            let bg_w = estimated_zh_row_width(zh, 5, 16);
            // 翻页方式(4) + 仿真翻页(4)+左右滑动(4)+上下滚动(4) = 16 CJK chars, 3 tabs
            let turn_w = estimated_zh_row_width(zh, 3, 16);
            assert!(
                bg_w <= content_w,
                "width={width}: background row {bg_w:.1} exceeds content_w={content_w:.1}"
            );
            assert!(
                turn_w <= content_w,
                "width={width}: turn-mode row {turn_w:.1} exceeds content_w={content_w:.1}"
            );

            let en = settings_option_row_layout(width, compact, true);
            let en_content_w = width - en.page_pad_x * 2.0;
            let en_bg_opts = 33.0 * (en.font_size as f64) * 0.78
                + 5.0 * (en.tab_pad_x * 2.0)
                + 4.0 * en.option_spacing;
            let en_turn_opts = 40.0 * (en.font_size as f64) * 0.78
                + 3.0 * (en.tab_pad_x * 2.0)
                + 2.0 * en.option_spacing;
            assert!(
                en_bg_opts <= en_content_w,
                "EN width={width}: bg options {en_bg_opts:.1} > {en_content_w:.1}"
            );
            assert!(
                en_turn_opts <= en_content_w,
                "EN width={width}: turn options {en_turn_opts:.1} > {en_content_w:.1}"
            );
        }

        // Structural guard: selection_actions stays single-row (`flow: Right`), never `wrap: true`,
        // and all 10 actions + divider fit inside the popup across mobile and desktop widths.
        let reader_ui = include_str!("ui/pages_reader.rs");
        let sel_actions_block = reader_ui
            .split("selection_actions := View{")
            .nth(1)
            .unwrap()
            .split("ask_ai_sel_btn :=")
            .next()
            .unwrap();
        assert!(sel_actions_block.contains("flow: Right"));
        assert!(!sel_actions_block.contains("wrap: true"));
        for screen_w in [320.0, 360.0, 375.0, 390.0, 430.0, 1280.0] {
            let viewport = Rect {
                pos: dvec2(0.0, 0.0),
                size: dvec2(screen_w, 800.0),
            };
            for english in [false, true] {
                let max_w = if english { 500.0 } else { 460.0 };
                let (_, popup_w) =
                    selection_popup_geometry(viewport, dvec2(screen_w * 0.5, 400.0), 44.0, max_w);
                let style = selection_action_style(popup_w, english);
                let inner_w = popup_w - style.popup_pad * 2.0;
                let text_w = if english {
                    // "Ask AI"(6) + "Explain"(7) + "Define"(6) = 19 ASCII chars
                    19.0 * (style.font_size as f64) * 0.78
                } else {
                    // "问"(1) + "解释"(2) + "释义"(2) = 5 CJK chars, " AI"(3) = 3 ASCII chars
                    5.0 * (style.font_size as f64) * 1.45 + 3.0 * (style.font_size as f64) * 0.78
                };
                let text_icons_w = if style.text_icon_size > 0.0 {
                    2.0 * (style.text_icon_size + style.text_spacing)
                } else {
                    0.0
                };
                let row_w = text_w
                    + text_icons_w
                    + 3.0 * (style.text_pad_x * 2.0)
                    + (1.0 + style.divider_margin_x * 2.0)
                    + 3.0 * style.icon_btn_w
                    + 4.0 * style.swatch_size
                    + 10.0 * style.row_spacing;
                assert!(
                    row_w <= inner_w,
                    "screen={screen_w} english={english} popup_w={popup_w} row_w={row_w:.1} > inner_w={inner_w:.1}"
                );
            }
        }

        // Structural guards in page_settings.rs
        let settings_ui = include_str!("ui/page_settings.rs");
        assert!(settings_ui.contains("active_theme_row := View{"));
        assert!(settings_ui.contains("reader_turn_mode_options := View{"));
        assert!(!settings_ui.contains("english_level_hint"));
    }

    #[test]
    fn word_card_bounds_respect_safe_areas_in_narrow_and_short_viewports() {
        for size in [dvec2(320.0, 568.0), dvec2(844.0, 260.0)] {
            let safe = SafeAreaInsets {
                top: 24.0,
                bottom: 18.0,
                left: 12.0,
                right: 16.0,
            };
            let viewport = reader_overlay_viewport(
                Rect {
                    pos: dvec2(0.0, 0.0),
                    size,
                },
                size,
                safe,
            );
            let height = word_card_height(viewport);
            for point in [dvec2(0.0, 0.0), size * 0.5, size] {
                let anchor = WordCardAnchor::from_point(point, 10.0);
                let (pos, width) = word_card_geometry(viewport, anchor, height);
                assert!(pos.x >= safe.left && pos.y >= safe.top);
                assert!(pos.x + width <= size.x - safe.right);
                assert!(pos.y + height <= size.y - safe.bottom);
            }
        }
    }

    #[test]
    fn library_menu_aligns_to_more_button_and_flips_above_near_bottom() {
        let viewport = Rect {
            pos: dvec2(100.0, 80.0),
            size: dvec2(700.0, 560.0),
        };
        let anchor = Rect {
            pos: dvec2(720.0, 590.0),
            size: dvec2(36.0, 30.0),
        };
        let (position, width) = library_action_menu_geometry(viewport, anchor, 238.0);
        assert_eq!(width, 238.0);
        assert_eq!(position, dvec2(518.0, 346.0));
    }

    #[test]
    fn library_menu_shrinks_and_stays_inside_narrow_viewport() {
        let viewport = Rect {
            pos: dvec2(20.0, 40.0),
            size: dvec2(220.0, 500.0),
        };
        let anchor = Rect {
            pos: dvec2(190.0, 100.0),
            size: dvec2(34.0, 30.0),
        };
        let (position, width) = library_action_menu_geometry(viewport, anchor, 238.0);
        assert_eq!(width, 204.0);
        assert_eq!(position, dvec2(28.0, 136.0));
    }

    #[test]
    fn an_open_library_menu_blocks_card_release_from_opening_the_reader() {
        assert!(!library_card_release_opens_reader(true, true, true));
        assert!(!library_card_release_opens_reader(false, false, true));
        assert!(!library_card_release_opens_reader(false, true, false));
        assert!(library_card_release_opens_reader(false, true, true));
    }

    #[test]
    fn themes_page_layout_fills_mobile_two_up_and_even_swatch_rows() {
        for (usable_width, compact, expected_cards, expected_swatches) in [
            (320.0, true, 1, 6),
            (360.0, true, 2, 6),
            (390.0, true, 2, 6),
            (430.0, true, 2, 6),
            (756.0, true, 3, 12),
            (1100.0, false, 4, 12),
        ] {
            let layout = themes_page_layout(usable_width, compact);
            assert_eq!(
                layout.card_cols, expected_cards,
                "width={usable_width} compact={compact}"
            );
            assert_eq!(
                layout.swatch_cols, expected_swatches,
                "width={usable_width} compact={compact}"
            );
            assert_eq!(24 % layout.swatch_cols, 0);
            let sidebar = if compact { 0.0 } else { 173.0 };
            let content = ((usable_width - sidebar) - layout.page_pad_x * 2.0).clamp(220.0, 860.0);
            let total_cards = layout.card_width * layout.card_cols as f64
                + layout.card_gap * (layout.card_cols - 1) as f64;
            assert!(
                total_cards <= content + 0.5,
                "cards overflow width={usable_width}: {total_cards} > {content}"
            );
            let total_swatches = layout.swatch_width * layout.swatch_cols as f64
                + layout.swatch_gap * (layout.swatch_cols - 1) as f64;
            assert!(
                total_swatches <= content + 0.5,
                "swatches overflow width={usable_width}: {total_swatches} > {content}"
            );
            assert_eq!(layout.hide_duplicate_title, compact);
        }
    }
}
