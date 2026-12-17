//! Chinese Traditional Color Themes Gallery & Custom Theme Studio controller.

use crate::app::*;
use readwise_core::themes::{quick_favorite_themes, swatches_for_slot, ThemeColorSlot};

pub(in crate::app) const THEME_CARD_SLOTS: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum ThemeFilter {
    #[default]
    All,
    Builtin,
    Favorites,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum ThemeColorTarget {
    #[default]
    Surface,
    Text,
    Accent,
    Gloss,
    GlossBg,
    WordColor,
    Highlight,
    Selection,
}

impl ThemeColorTarget {
    fn slot(self) -> ThemeColorSlot {
        match self {
            Self::Surface => ThemeColorSlot::Surface,
            Self::Text => ThemeColorSlot::Text,
            Self::Accent => ThemeColorSlot::Accent,
            Self::Gloss => ThemeColorSlot::Gloss,
            Self::GlossBg => ThemeColorSlot::GlossBg,
            Self::WordColor => ThemeColorSlot::WordColor,
            Self::Highlight => ThemeColorSlot::Highlight,
            Self::Selection => ThemeColorSlot::Selection,
        }
    }

    fn is_optional(self) -> bool {
        matches!(self, Self::GlossBg | Self::WordColor)
    }

    fn get<'a>(self, theme: &'a ColorTheme) -> &'a str {
        match self {
            Self::Surface => &theme.surface,
            Self::Text => &theme.text,
            Self::Accent => &theme.accent,
            Self::Gloss => &theme.gloss,
            Self::GlossBg => &theme.gloss_bg,
            Self::WordColor => &theme.word_color,
            Self::Highlight => &theme.highlight,
            Self::Selection => &theme.selection,
        }
    }

    fn set(self, theme: &mut ColorTheme, hex: String) {
        match self {
            Self::Surface => {
                theme.dark = ColorTheme::is_dark_hex(&hex);
                theme.surface = hex;
                theme.card = None;
                theme.field = None;
                theme.border = None;
                theme.muted = None;
            }
            Self::Text => {
                theme.text = hex;
                theme.muted = None;
            }
            Self::Accent => theme.accent = hex,
            Self::Gloss => theme.gloss = hex,
            Self::GlossBg => theme.gloss_bg = hex,
            Self::WordColor => theme.word_color = hex,
            Self::Highlight => theme.highlight = hex,
            Self::Selection => theme.selection = hex,
        }
    }
}

pub(in crate::app) struct ThemesState {
    pub(in crate::app) filter: ThemeFilter,
    pub(in crate::app) target: ThemeColorTarget,
    pub(in crate::app) editing_id: Option<String>,
    pub(in crate::app) draft: ColorTheme,
    pub(in crate::app) displayed_ids: Vec<String>,
    pub(in crate::app) status: String,
}

impl Default for ThemesState {
    fn default() -> Self {
        let first = ColorTheme::builtin_themes()
            .into_iter()
            .next()
            .expect("builtin themes non-empty");
        Self {
            filter: ThemeFilter::All,
            target: ThemeColorTarget::Surface,
            editing_id: None,
            draft: first,
            displayed_ids: Vec::new(),
            status: String::new(),
        }
    }
}

pub(in crate::app) fn theme_card_ids() -> [LiveId; THEME_CARD_SLOTS] {
    [
        id!(theme_card_0),
        id!(theme_card_1),
        id!(theme_card_2),
        id!(theme_card_3),
        id!(theme_card_4),
        id!(theme_card_5),
        id!(theme_card_6),
        id!(theme_card_7),
        id!(theme_card_8),
        id!(theme_card_9),
        id!(theme_card_10),
        id!(theme_card_11),
        id!(theme_card_12),
        id!(theme_card_13),
        id!(theme_card_14),
        id!(theme_card_15),
        id!(theme_card_16),
        id!(theme_card_17),
        id!(theme_card_18),
        id!(theme_card_19),
    ]
}

pub(in crate::app) fn theme_swatch_ids() -> [LiveId; 12] {
    [
        id!(theme_swatch_0),
        id!(theme_swatch_1),
        id!(theme_swatch_2),
        id!(theme_swatch_3),
        id!(theme_swatch_4),
        id!(theme_swatch_5),
        id!(theme_swatch_6),
        id!(theme_swatch_7),
        id!(theme_swatch_8),
        id!(theme_swatch_9),
        id!(theme_swatch_10),
        id!(theme_swatch_11),
    ]
}

fn vec4_from_hex(hex: &str, alpha: u8, fallback: u32) -> Vec4f {
    let rgba = ColorTheme::normalize_hex(hex)
        .map(|h| ColorTheme::hex_to_rgba_u32(&h, alpha))
        .unwrap_or(fallback);
    Vec4f::from_u32(rgba)
}

fn optional_vec4_from_hex(hex: &str, alpha: u8) -> Vec4f {
    ColorTheme::normalize_hex(hex)
        .map(|h| Vec4f::from_u32(ColorTheme::hex_to_rgba_u32(&h, alpha)))
        .unwrap_or_default()
}

fn contrast_fg(hex: &str) -> Vec4f {
    if ColorTheme::is_dark_hex(hex) {
        Vec4f::from_u32(0xf5f2_ebff)
    } else {
        Vec4f::from_u32(0x1f22_24ff)
    }
}

impl App {
    pub(in crate::app) fn init_themes_from_db(
        &mut self,
        cx: &mut Cx,
        themes: Vec<ColorTheme>,
        active_theme_id: Option<String>,
        fallback_background: ReaderBackground,
    ) {
        let themes = if themes.is_empty() {
            ColorTheme::builtin_themes()
        } else {
            themes
        };
        let fallback_id = ColorTheme::default_theme_id_for_background(fallback_background);
        let active = active_theme_id
            .as_deref()
            .and_then(|id| themes.iter().find(|t| t.id == id))
            .or_else(|| themes.iter().find(|t| t.id == fallback_id))
            .or_else(|| themes.first())
            .cloned();
        *ALL_THEMES.write().unwrap() = themes;
        if let Some(theme) = active {
            self.themes.draft = theme.clone();
            self.themes.editing_id = if theme.builtin {
                None
            } else {
                Some(theme.id.clone())
            };
            self.apply_color_theme(cx, theme, false);
        }
    }

    /// Applies a `ColorTheme` across the entire app purely in paint — zero chapter
    /// reload and zero pagination cache invalidation.
    pub(in crate::app) fn apply_color_theme(
        &mut self,
        cx: &mut Cx,
        theme: ColorTheme,
        persist: bool,
    ) {
        let theme_id = theme.id.clone();
        *ACTIVE_THEME.write().unwrap() = Some(theme.clone());
        ACTIVE_THEME_VERSION.fetch_add(1, Ordering::Relaxed);
        *READER_THEME.write().unwrap() = if theme.dark {
            ReaderTheme::Dark
        } else {
            ReaderTheme::Light
        };
        *crate::ruby_word::GLOSS_COLOR.write().unwrap() =
            ColorTheme::hex_to_rgb_f32(&theme.gloss);
        *crate::ruby_word::GLOSS_BG.write().unwrap() = theme.gloss_bg_rgba();
        *crate::ruby_word::WORD_COLOR.write().unwrap() = theme.word_color_rgb();
        *crate::mark_span::CUSTOM_HL_HEX.write().unwrap() = Some(theme.highlight.clone());
        *crate::settings_swatch::CUSTOM_SELECTION_RGBA.write().unwrap() =
            ColorTheme::normalize_hex(&theme.selection)
                .map(|h| Vec4f::from_u32(ColorTheme::hex_to_rgba_u32(&h, 0x88)));

        self.sync_theme_controls(cx, *READER_THEME.read().unwrap());
        self.apply_reader_background(cx, *READER_BACKGROUND.read().unwrap());
        self.sync_settings_active_theme_label(cx);
        if self.nav.active_page == AppPage::Themes {
            self.refresh_themes_page(cx, false);
        }
        self.ui.widget(cx, ids!(chapter_list)).redraw(cx);
        if persist {
            spawn_save_active_theme_id(theme_id);
        }
    }

    pub(in crate::app) fn sync_settings_active_theme_label(&self, cx: &mut Cx) {
        let english = app_language() == AppLanguage::English;
        let name = ACTIVE_THEME
            .read()
            .unwrap()
            .as_ref()
            .map(|theme| theme.display_name(english).to_string())
            .unwrap_or_else(|| {
                if english {
                    "Jade Hairpin".to_string()
                } else {
                    "玉簪".to_string()
                }
            });
        self.ui
            .label(cx, ids!(settings_active_theme_name))
            .set_text(cx, &name);
    }

    pub(in crate::app) fn sync_themes_page_layout(&self, cx: &mut Cx) {
        let size = if self.nav.responsive_window_size.x > 0.0 {
            self.nav.responsive_window_size
        } else {
            cx.display_context.screen_size
        };
        if size.x <= 0.0 {
            return;
        }
        let safe = self.nav.safe_area_insets;
        let usable_width = (size.x - safe.left - safe.right).max(240.0);
        let layout = themes_page_layout(usable_width, self.nav.compact_layout);

        let page_padding = Inset {
            left: safe.left + layout.page_pad_x,
            right: safe.right + layout.page_pad_x,
            top: layout.page_pad_top,
            bottom: 24.0,
        };
        let mut themes_page = self.ui.widget(cx, ids!(page_themes));
        script_apply_eval!(cx, themes_page, {padding: #(page_padding)});

        // Mobile profile_back_bar already renders "主题"; hide duplicate heading so
        // the 4 filter tabs get the full row width cleanly.
        self.ui
            .widget(cx, ids!(themes_title))
            .set_visible(cx, !layout.hide_duplicate_title);

        if let Some(mut grid) = self
            .ui
            .widget(cx, ids!(theme_cards_grid))
            .borrow_mut::<View>()
        {
            grid.layout.spacing = layout.card_gap;
            grid.layout.wrap_spacing = layout.card_gap;
        }
        for card_id in theme_card_ids() {
            if let Some(mut card) = self.ui.widget(cx, &[card_id]).borrow_mut::<View>() {
                card.walk.width = Size::Fixed(layout.card_width);
            }
        }

        if let Some(mut palette_grid) = self
            .ui
            .widget(cx, ids!(theme_palette_grid))
            .borrow_mut::<View>()
        {
            palette_grid.layout.spacing = layout.swatch_gap;
            palette_grid.layout.wrap_spacing = 8.0;
        }
        for swatch_id in theme_swatch_ids() {
            let mut chip = self.ui.widget(cx, &[swatch_id]);
            script_apply_eval!(cx, chip, {width: #(layout.swatch_width)});
        }

        let tab_padding = Inset {
            left: layout.tab_pad_x,
            right: layout.tab_pad_x,
            top: layout.tab_pad_y,
            bottom: layout.tab_pad_y,
        };
        for tab_id in [
            id!(theme_filter_all),
            id!(theme_filter_builtin),
            id!(theme_filter_fav),
            id!(theme_filter_custom),
            id!(theme_target_surface),
            id!(theme_target_text),
            id!(theme_target_accent),
            id!(theme_target_gloss),
            id!(theme_target_gloss_bg),
            id!(theme_target_word_color),
            id!(theme_target_hl),
            id!(theme_target_sel),
        ] {
            let mut tab = self.ui.widget(cx, &[tab_id]);
            script_apply_eval!(cx, tab, {
                padding: #(tab_padding)
                draw_text +: { text_style +: { font_size: #(layout.tab_font_size) } }
            });
        }

        if let Some(mut target_row) = self
            .ui
            .widget(cx, ids!(theme_target_row))
            .borrow_mut::<View>()
        {
            target_row.layout.flow = if self.nav.compact_layout {
                Flow::Down
            } else {
                Flow::right()
            };
            target_row.layout.spacing = if self.nav.compact_layout { 6.0 } else { 10.0 };
            target_row.layout.align = if self.nav.compact_layout {
                Align { x: 0.0, y: 0.0 }
            } else {
                Align { x: 0.0, y: 0.5 }
            };
        }

        if let Some(mut hex_row) = self.ui.widget(cx, ids!(theme_hex_row)).borrow_mut::<View>() {
            hex_row.layout.spacing = layout.hex_row_spacing;
        }
        let hex_label = if self.nav.compact_layout {
            "Hex"
        } else {
            crate::i18n::text(app_language(), "theme_hex_label")
        };
        self.ui
            .label(cx, ids!(theme_hex_label))
            .set_text(cx, hex_label);
        let mut hex_input = self.ui.widget(cx, ids!(theme_hex_input));
        script_apply_eval!(cx, hex_input, {width: #(layout.hex_input_width)});
        let hex_btn_pad = Inset {
            left: layout.hex_btn_pad_x,
            right: layout.hex_btn_pad_x,
            top: 0.0,
            bottom: 0.0,
        };
        for btn_id in [
            id!(theme_hex_apply),
            id!(theme_clear_color_btn),
            id!(theme_live_preview_btn),
        ] {
            let mut btn = self.ui.widget(cx, &[btn_id]);
            script_apply_eval!(cx, btn, {padding: #(hex_btn_pad)});
        }
    }

    pub(in crate::app) fn refresh_themes_page(&mut self, cx: &mut Cx, sync_inputs: bool) {
        self.sync_themes_page_layout(cx);
        let english = app_language() == AppLanguage::English;
        let scene = current_scene_palette();
        let active_id = ACTIVE_THEME
            .read()
            .unwrap()
            .as_ref()
            .map(|t| t.id.clone())
            .unwrap_or_default();
        let all_themes = ALL_THEMES.read().unwrap().clone();

        // Sync filter tabs
        for (tab_id, filter) in [
            (id!(theme_filter_all), ThemeFilter::All),
            (id!(theme_filter_builtin), ThemeFilter::Builtin),
            (id!(theme_filter_fav), ThemeFilter::Favorites),
            (id!(theme_filter_custom), ThemeFilter::Custom),
        ] {
            self.ui
                .radio_button(cx, &[tab_id])
                .set_active(cx, self.themes.filter == filter, Animate::No);
        }

        // Sync target slot tabs
        for (tab_id, target) in [
            (id!(theme_target_surface), ThemeColorTarget::Surface),
            (id!(theme_target_text), ThemeColorTarget::Text),
            (id!(theme_target_accent), ThemeColorTarget::Accent),
            (id!(theme_target_gloss), ThemeColorTarget::Gloss),
            (id!(theme_target_gloss_bg), ThemeColorTarget::GlossBg),
            (id!(theme_target_word_color), ThemeColorTarget::WordColor),
            (id!(theme_target_hl), ThemeColorTarget::Highlight),
            (id!(theme_target_sel), ThemeColorTarget::Selection),
        ] {
            self.ui
                .radio_button(cx, &[tab_id])
                .set_active(cx, self.themes.target == target, Animate::No);
        }

        // Filter & paint cards
        let filtered: Vec<ColorTheme> = all_themes
            .into_iter()
            .filter(|t| match self.themes.filter {
                ThemeFilter::All => true,
                ThemeFilter::Builtin => t.builtin,
                ThemeFilter::Favorites => t.favorite,
                ThemeFilter::Custom => !t.builtin,
            })
            .take(THEME_CARD_SLOTS)
            .collect();
        self.themes.displayed_ids = filtered.iter().map(|t| t.id.clone()).collect();
        self.ui
            .widget(cx, ids!(themes_gallery_section))
            .set_visible(cx, !filtered.is_empty());
        let show_customizer = self.themes.filter == ThemeFilter::Custom;
        self.ui
            .widget(cx, ids!(themes_customizer_section))
            .set_visible(cx, show_customizer);

        let clear = vec4(0.0, 0.0, 0.0, 0.0);
        for (index, card_id) in theme_card_ids().into_iter().enumerate() {
            let card = self.ui.widget(cx, &[card_id]);
            let Some(theme) = filtered.get(index) else {
                card.set_visible(cx, false);
                continue;
            };
            card.set_visible(cx, true);
            let card_palette = scene_palette_for_theme(theme);
            let is_active = theme.id == active_id;
            let border_color = if is_active {
                card_palette.accent
            } else {
                card_palette.border
            };
            let border_size = if is_active { 2.0 } else { 1.0 };

            // Click anywhere on the card surface to immediately apply this theme.
            apply_widget_paint(
                cx,
                card.widget(cx, ids!(card_click_btn)),
                &[
                    (ids!(draw_bg.color), card_palette.surface),
                    (ids!(draw_bg.color_hover), card_palette.surface),
                    (ids!(draw_bg.color_down), card_palette.field),
                    (ids!(draw_bg.color_focus), card_palette.surface),
                    (ids!(draw_bg.border_color), border_color),
                    (ids!(draw_bg.border_color_hover), card_palette.accent),
                    (ids!(draw_bg.border_color_down), card_palette.accent),
                    (ids!(draw_bg.border_color_focus), border_color),
                ],
                &[(ids!(draw_bg.border_size), border_size)],
            );

            let title = theme.display_name(english);
            card.label(cx, ids!(card_name)).set_text(cx, title);
            apply_reader_label_palette(
                cx,
                card.widget(cx, ids!(card_name)),
                if is_active {
                    card_palette.accent
                } else {
                    card_palette.text
                },
            );

            // Specimen preview (1-to-1 aligned ruby above each word)
            let gloss_color = vec4_from_hex(&theme.gloss, 0xff, 0x3b7a_68ff);
            let gloss_bg_alpha = if theme.dark { 0x58 } else { 0x4d };
            let gloss_bg_wash = optional_vec4_from_hex(&theme.gloss_bg, gloss_bg_alpha);
            let word_ink = ColorTheme::normalize_hex(&theme.word_color)
                .map(|h| Vec4f::from_u32(ColorTheme::hex_to_rgba_u32(&h, 0xff)))
                .unwrap_or(card_palette.text);
            let hl_alpha = if theme.dark { 0x66 } else { 0x6b };
            let hl_wash = vec4_from_hex(&theme.highlight, hl_alpha, 0xf3e4_b26b);
            for id in [id!(card_ruby_0), id!(card_ruby_1)] {
                apply_reader_label_palette(cx, card.widget(cx, &[id]), gloss_color);
            }
            for id in [id!(card_ruby_0_bg), id!(card_ruby_1_bg)] {
                apply_reader_surface_palette(
                    cx,
                    card.widget(cx, &[id]),
                    gloss_bg_wash,
                    gloss_bg_wash,
                );
            }
            apply_reader_label_palette(
                cx,
                card.widget(cx, ids!(card_sample_article)),
                card_palette.text,
            );
            for id in [id!(card_sample_word_0), id!(card_sample_hl_text)] {
                apply_reader_label_palette(cx, card.widget(cx, &[id]), word_ink);
            }
            apply_reader_surface_palette(
                cx,
                card.widget(cx, ids!(card_sample_hl)),
                hl_wash,
                hl_wash,
            );

            // 4 palette dots
            let dot_colors = [
                card_palette.text,
                card_palette.accent,
                gloss_color,
                vec4_from_hex(&theme.highlight, 0xff, 0xf3e4_b2ff),
            ];
            for (dot_id, color) in [
                id!(card_dot_0),
                id!(card_dot_1),
                id!(card_dot_2),
                id!(card_dot_3),
            ]
            .into_iter()
            .zip(dot_colors)
            {
                apply_reader_surface_palette(cx, card.widget(cx, &[dot_id]), color, color);
            }

            // Only custom themes inside the Custom tab can be favorited or edited.
            let allow_custom_actions =
                self.themes.filter == ThemeFilter::Custom && !theme.builtin;
            card.widget(cx, ids!(card_custom_bar))
                .set_visible(cx, allow_custom_actions);
            if allow_custom_actions {
                let fav_btn = card.widget(cx, ids!(card_fav_btn));
                fav_btn.set_text(cx, if theme.favorite { "★" } else { "☆" });
                let fav_color = if theme.favorite {
                    scene.accent
                } else {
                    scene.muted
                };
                apply_widget_paint(
                    cx,
                    fav_btn,
                    &[
                        (ids!(draw_bg.color), clear),
                        (ids!(draw_bg.color_hover), scene.hover),
                        (ids!(draw_bg.color_down), scene.pressed),
                        (ids!(draw_bg.color_focus), clear),
                        (ids!(draw_text.color), fav_color),
                        (ids!(draw_text.color_hover), scene.accent),
                        (ids!(draw_text.color_down), scene.accent),
                        (ids!(draw_text.color_focus), fav_color),
                    ],
                    &[],
                );

                let edit_btn = card.widget(cx, ids!(card_edit_btn));
                edit_btn.set_text(cx, if english { "Edit" } else { "编辑" });
                apply_widget_paint(
                    cx,
                    edit_btn,
                    &[
                        (ids!(draw_bg.color), clear),
                        (ids!(draw_bg.color_hover), scene.hover),
                        (ids!(draw_bg.color_down), scene.pressed),
                        (ids!(draw_bg.color_focus), clear),
                        (ids!(draw_text.color), scene.muted),
                        (ids!(draw_text.color_hover), scene.text),
                        (ids!(draw_text.color_down), scene.text),
                        (ids!(draw_text.color_focus), scene.muted),
                    ],
                    &[],
                );
            }
        }

        if show_customizer {
            self.refresh_theme_customizer(cx, sync_inputs, scene);
        } else {
            self.ui.widget(cx, ids!(page_themes)).redraw(cx);
        }
    }

    fn refresh_theme_customizer(
        &self,
        cx: &mut Cx,
        sync_inputs: bool,
        scene: ReaderScenePalette,
    ) {
        let english = app_language() == AppLanguage::English;
        let draft = &self.themes.draft;
        let draft_palette = scene_palette_for_theme(draft);
        let gloss_color = vec4_from_hex(&draft.gloss, 0xff, 0x3b7a_68ff);
        let gloss_bg_alpha = if draft.dark { 0x58 } else { 0x4d };
        let gloss_bg_wash = optional_vec4_from_hex(&draft.gloss_bg, gloss_bg_alpha);
        let word_ink = ColorTheme::normalize_hex(&draft.word_color)
            .map(|h| Vec4f::from_u32(ColorTheme::hex_to_rgba_u32(&h, 0xff)))
            .unwrap_or(draft_palette.text);
        let hl_alpha = if draft.dark { 0x66 } else { 0x70 };
        let hl_wash = vec4_from_hex(&draft.highlight, hl_alpha, 0xf3e4_b270);
        let sel_wash = vec4_from_hex(&draft.selection, 0x88, 0x7fb2_a688);

        // Live preview box painted with draft colors
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_box)),
            draft_palette.surface,
            draft_palette.border,
        );
        apply_reader_label_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_meta)),
            draft_palette.muted,
        );
        for id in [
            id!(theme_preview_gloss_0),
            id!(theme_preview_gloss_1),
            id!(theme_preview_gloss_2),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), gloss_color);
        }
        for id in [
            id!(theme_preview_gloss_0_bg),
            id!(theme_preview_gloss_1_bg),
            id!(theme_preview_gloss_2_bg),
        ] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                gloss_bg_wash,
                gloss_bg_wash,
            );
        }
        for id in [
            id!(theme_preview_word_0),
            id!(theme_preview_word_1),
            id!(theme_preview_word_2),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), word_ink);
        }
        for id in [
            id!(theme_preview_hl_text),
            id!(theme_preview_text_a),
            id!(theme_preview_text_b),
            id!(theme_preview_text_mid),
            id!(theme_preview_sel_text),
            id!(theme_preview_text_c),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), draft_palette.text);
        }
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_hl_pill)),
            hl_wash,
            hl_wash,
        );
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_sel_pill)),
            sel_wash,
            sel_wash,
        );
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_accent_pill)),
            draft_palette.accent,
            draft_palette.accent,
        );
        apply_reader_label_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_accent_label)),
            contrast_fg(&draft.accent),
        );
        self.ui.label(cx, ids!(theme_preview_hex_summary)).set_text(
            cx,
            &format!(
                "{} · {} · {}",
                draft.surface, draft.text, draft.accent
            ),
        );
        apply_reader_label_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_hex_summary)),
            draft_palette.muted,
        );

        // Current target color, optional clear button, hex input, and RGB sliders
        let target_hex = self.themes.target.get(draft);
        let has_target_hex = ColorTheme::normalize_hex(target_hex).is_some();
        let target_vec = if has_target_hex {
            vec4_from_hex(target_hex, 0xff, 0xf7f4_eaff)
        } else if self.themes.target == ThemeColorTarget::WordColor {
            draft_palette.text
        } else {
            draft_palette.surface
        };
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(theme_active_swatch)),
            target_vec,
            scene.border,
        );
        self.ui
            .widget(cx, ids!(theme_clear_color_btn))
            .set_visible(cx, self.themes.target.is_optional());
        if sync_inputs {
            self.ui
                .text_input(cx, ids!(theme_hex_input))
                .set_text(cx, target_hex);
        }
        let rgb_source = if has_target_hex {
            target_hex
        } else if self.themes.target == ThemeColorTarget::WordColor {
            &draft.text
        } else {
            &draft.surface
        };
        let (r, g, b) = ColorTheme::parse_rgb(rgb_source);
        self.ui.slider(cx, ids!(theme_rgb_r)).set_value(cx, r as f64);
        self.ui.slider(cx, ids!(theme_rgb_g)).set_value(cx, g as f64);
        self.ui.slider(cx, ids!(theme_rgb_b)).set_value(cx, b as f64);
        self.ui
            .label(cx, ids!(theme_rgb_r_val))
            .set_text(cx, &r.to_string());
        self.ui
            .label(cx, ids!(theme_rgb_g_val))
            .set_text(cx, &g.to_string());
        self.ui
            .label(cx, ids!(theme_rgb_b_val))
            .set_text(cx, &b.to_string());

        // 12 curated Chinese traditional color quick chips tailored to the active slot
        for (swatch_id, &(zh_name, en_name, swatch_hex)) in theme_swatch_ids()
            .into_iter()
            .zip(swatches_for_slot(self.themes.target.slot()).iter())
        {
            let chip = self.ui.widget(cx, &[swatch_id]);
            chip.set_text(cx, if english { en_name } else { zh_name });
            let bg = vec4_from_hex(swatch_hex, 0xff, 0xf7f4_eaff);
            let fg = contrast_fg(swatch_hex);
            let selected = has_target_hex && swatch_hex.eq_ignore_ascii_case(target_hex);
            let border = if selected { scene.accent } else { scene.border };
            let border_size = if selected { 2.0 } else { 1.0 };
            apply_widget_paint(
                cx,
                chip,
                &[
                    (ids!(draw_bg.color), bg),
                    (ids!(draw_bg.color_hover), bg),
                    (ids!(draw_bg.color_down), bg),
                    (ids!(draw_bg.color_focus), bg),
                    (ids!(draw_bg.border_color), border),
                    (ids!(draw_bg.border_color_hover), scene.accent),
                    (ids!(draw_bg.border_color_down), scene.accent),
                    (ids!(draw_bg.border_color_focus), border),
                    (ids!(draw_text.color), fg),
                    (ids!(draw_text.color_hover), fg),
                    (ids!(draw_text.color_down), fg),
                    (ids!(draw_text.color_focus), fg),
                ],
                &[(ids!(draw_bg.border_size), border_size)],
            );
        }

        // Delete button only for existing custom themes
        self.ui
            .widget(cx, ids!(theme_delete_btn))
            .set_visible(cx, self.themes.editing_id.is_some());
        self.ui
            .label(cx, ids!(theme_editor_status))
            .set_text(cx, &self.themes.status);
        self.ui.widget(cx, ids!(page_themes)).redraw(cx);
    }

    pub(in crate::app) fn handle_themes_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if self.nav.active_page != AppPage::Themes {
            return;
        }
        let english = app_language() == AppLanguage::English;

        // 1. Filter tabs
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(
                    theme_filter_all,
                    theme_filter_builtin,
                    theme_filter_fav,
                    theme_filter_custom
                ),
            )
            .selected(cx, actions)
        {
            self.themes.filter = match index {
                1 => ThemeFilter::Builtin,
                2 => ThemeFilter::Favorites,
                3 => ThemeFilter::Custom,
                _ => ThemeFilter::All,
            };
            self.ui
                .widget(cx, ids!(page_themes))
                .set_scroll_pos(cx, DVec2::default());
            self.refresh_themes_page(cx, self.themes.filter == ThemeFilter::Custom);
            return;
        }

        // 2. Target slot tabs
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(
                    theme_target_surface,
                    theme_target_text,
                    theme_target_accent,
                    theme_target_gloss,
                    theme_target_gloss_bg,
                    theme_target_word_color,
                    theme_target_hl,
                    theme_target_sel
                ),
            )
            .selected(cx, actions)
        {
            self.themes.target = match index {
                1 => ThemeColorTarget::Text,
                2 => ThemeColorTarget::Accent,
                3 => ThemeColorTarget::Gloss,
                4 => ThemeColorTarget::GlossBg,
                5 => ThemeColorTarget::WordColor,
                6 => ThemeColorTarget::Highlight,
                7 => ThemeColorTarget::Selection,
                _ => ThemeColorTarget::Surface,
            };
            self.refresh_themes_page(cx, true);
            return;
        }

        // 3. Preset & custom theme cards
        for (index, card_id) in theme_card_ids().into_iter().enumerate() {
            let Some(theme_id) = self.themes.displayed_ids.get(index).cloned() else {
                break;
            };
            let card = controls.widget(cx, &[card_id]);
            if card.button(cx, ids!(card_click_btn)).clicked(actions) {
                let chosen = ALL_THEMES
                    .read()
                    .unwrap()
                    .iter()
                    .find(|t| t.id == theme_id)
                    .cloned();
                if let Some(theme) = chosen {
                    self.themes.draft = theme.clone();
                    self.themes.editing_id = if theme.builtin {
                        None
                    } else {
                        Some(theme.id.clone())
                    };
                    self.themes.status.clear();
                    self.ui.text_input(cx, ids!(theme_name_input)).set_text(
                        cx,
                        if theme.builtin { "" } else { &theme.name },
                    );
                    self.apply_color_theme(cx, theme, true);
                    self.refresh_themes_page(cx, true);
                }
                return;
            }
            if self.themes.filter == ThemeFilter::Custom {
                if card.button(cx, ids!(card_fav_btn)).clicked(actions) {
                    let next_fav = {
                        let mut all = ALL_THEMES.write().unwrap();
                        if let Some(item) =
                            all.iter_mut().find(|t| t.id == theme_id && !t.builtin)
                        {
                            item.favorite = !item.favorite;
                            Some(item.favorite)
                        } else {
                            None
                        }
                    };
                    if let Some(fav) = next_fav {
                        spawn_set_theme_favorite(theme_id, fav);
                        self.reader_controls()
                            .sync_reader_mode_controls(cx, *READER_BACKGROUND.read().unwrap());
                        self.refresh_themes_page(cx, false);
                    }
                    return;
                }
                if card.button(cx, ids!(card_edit_btn)).clicked(actions) {
                    let chosen = ALL_THEMES
                        .read()
                        .unwrap()
                        .iter()
                        .find(|t| t.id == theme_id && !t.builtin)
                        .cloned();
                    if let Some(theme) = chosen {
                        self.themes.draft = theme.clone();
                        self.themes.editing_id = Some(theme.id.clone());
                        self.ui
                            .text_input(cx, ids!(theme_name_input))
                            .set_text(cx, &theme.name);
                        self.themes.status = if english {
                            format!("Editing custom theme \"{}\".", theme.name)
                        } else {
                            format!("正在编辑自定义主题「{}」。", theme.name)
                        };
                        self.refresh_themes_page(cx, true);
                    }
                    return;
                }
            }
        }

        if self.themes.filter != ThemeFilter::Custom {
            return;
        }

        // 4. 12 role-curated Chinese traditional color quick swatches
        for (swatch_id, &(zh_name, en_name, swatch_hex)) in theme_swatch_ids()
            .into_iter()
            .zip(swatches_for_slot(self.themes.target.slot()).iter())
        {
            if controls.button(cx, &[swatch_id]).clicked(actions) {
                self.themes
                    .target
                    .set(&mut self.themes.draft, swatch_hex.to_string());
                self.themes.status = if english {
                    format!("Picked {en_name} ({swatch_hex})")
                } else {
                    format!("已选传统色「{zh_name}」({swatch_hex})")
                };
                self.refresh_themes_page(cx, true);
                return;
            }
        }

        // 5. RGB sliders
        let mut rgb_changed = None;
        let current_hex = self.themes.target.get(&self.themes.draft);
        let rgb_source = if ColorTheme::normalize_hex(current_hex).is_some() {
            current_hex
        } else if self.themes.target == ThemeColorTarget::WordColor {
            &self.themes.draft.text
        } else {
            &self.themes.draft.surface
        };
        let mut next_rgb = ColorTheme::parse_rgb(rgb_source);
        for (slider_id, channel) in [
            (id!(theme_rgb_r), 0usize),
            (id!(theme_rgb_g), 1usize),
            (id!(theme_rgb_b), 2usize),
        ] {
            let slider = controls.slider(cx, &[slider_id]);
            if let Some(val) = slider.slided(actions) {
                let byte = val.round().clamp(0.0, 255.0) as u8;
                match channel {
                    0 => next_rgb.0 = byte,
                    1 => next_rgb.1 = byte,
                    _ => next_rgb.2 = byte,
                }
                rgb_changed = Some(next_rgb);
            }
        }
        if let Some((r, g, b)) = rgb_changed {
            let hex = ColorTheme::rgb_to_hex(r, g, b);
            self.themes.target.set(&mut self.themes.draft, hex);
            self.refresh_themes_page(cx, true);
            return;
        }

        // 5b. Clear optional color slot (GlossBg -> transparent, WordColor -> follow body text)
        if self.themes.target.is_optional()
            && controls
                .button(cx, ids!(theme_clear_color_btn))
                .clicked(actions)
        {
            self.themes
                .target
                .set(&mut self.themes.draft, String::new());
            self.themes.status = if english {
                "Reset to default / transparent.".to_string()
            } else {
                "已恢复默认 / 无底色。".to_string()
            };
            self.refresh_themes_page(cx, true);
            return;
        }

        // 6. Hex input apply / return
        let hex_apply = controls.button(cx, ids!(theme_hex_apply)).clicked(actions)
            || controls
                .text_input(cx, ids!(theme_hex_input))
                .returned(actions)
                .is_some();
        if hex_apply {
            let raw = controls.text_input(cx, ids!(theme_hex_input)).text();
            if raw.trim().is_empty() && self.themes.target.is_optional() {
                self.themes
                    .target
                    .set(&mut self.themes.draft, String::new());
                self.themes.status = if english {
                    "Reset to default / transparent.".to_string()
                } else {
                    "已恢复默认 / 无底色。".to_string()
                };
                self.refresh_themes_page(cx, true);
            } else if let Some(hex) = ColorTheme::normalize_hex(&raw) {
                self.themes.target.set(&mut self.themes.draft, hex.clone());
                self.themes.status = if english {
                    format!("Applied {hex}")
                } else {
                    format!("已应用色值 {hex}")
                };
                self.refresh_themes_page(cx, true);
            } else {
                self.themes.status = if english {
                    "Please enter a valid 6-digit hex color such as #F7F4EA".to_string()
                } else {
                    "请输入有效的 6 位十六进制色值，例如 #F7F4EA".to_string()
                };
                self.refresh_themes_page(cx, false);
            }
            return;
        }

        // 7. Live whole-page preview
        if controls
            .button(cx, ids!(theme_live_preview_btn))
            .clicked(actions)
        {
            let mut preview = self.themes.draft.clone();
            preview.dark = ColorTheme::is_dark_hex(&preview.surface);
            self.themes.status = if english {
                "Previewing draft colors across the app — click Save & Favorite to keep."
                    .to_string()
            } else {
                "正在整页预览当前调色方案，点击「保存并收藏」即可永久保存。".to_string()
            };
            self.apply_color_theme(cx, preview, false);
            return;
        }

        // 8. Save & Favorite
        let save_triggered = controls.button(cx, ids!(theme_save_btn)).clicked(actions)
            || controls
                .text_input(cx, ids!(theme_name_input))
                .returned(actions)
                .is_some();
        if save_triggered {
            let raw_name = controls.text_input(cx, ids!(theme_name_input)).text();
            let trimmed = raw_name.trim();
            if trimmed.is_empty() {
                self.themes.status = if english {
                    "Please give your custom theme a name first.".to_string()
                } else {
                    "请先为自定义主题起一个名字，例如「雨后书斋」。".to_string()
                };
                self.refresh_themes_page(cx, false);
                return;
            }
            let id = self.themes.editing_id.clone().unwrap_or_else(|| {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                format!("custom-{ts}")
            });
            let mut saved = self.themes.draft.clone();
            saved.id = id.clone();
            saved.name = trimmed.to_string();
            saved.name_en = trimmed.to_string();
            saved.pinyin = if english {
                "CUSTOM".to_string()
            } else {
                "自定义".to_string()
            };
            saved.builtin = false;
            saved.favorite = true;
            saved.dark = ColorTheme::is_dark_hex(&saved.surface);

            self.themes.editing_id = Some(id);
            self.themes.draft = saved.clone();
            self.themes.status = if english {
                format!("Saved & favorited \"{}\"", saved.name)
            } else {
                format!("已保存并收藏主题「{}」", saved.name)
            };
            spawn_save_custom_theme(saved.clone());
            self.apply_color_theme(cx, saved, true);
            return;
        }

        // 9. Reset
        if controls.button(cx, ids!(theme_reset_btn)).clicked(actions) {
            let active = ACTIVE_THEME
                .read()
                .unwrap()
                .clone()
                .unwrap_or_else(|| ColorTheme::builtin_themes()[0].clone());
            self.themes.draft = active.clone();
            self.themes.editing_id = if active.builtin {
                None
            } else {
                Some(active.id.clone())
            };
            self.themes.status = if english {
                "Reset customizer to current active theme.".to_string()
            } else {
                "已重置为当前启用主题。".to_string()
            };
            self.ui.text_input(cx, ids!(theme_name_input)).set_text(
                cx,
                if active.builtin { "" } else { &active.name },
            );
            self.refresh_themes_page(cx, true);
            return;
        }

        // 10. Delete custom theme
        if controls.button(cx, ids!(theme_delete_btn)).clicked(actions) {
            if let Some(editing_id) = self.themes.editing_id.take() {
                let was_active = ACTIVE_THEME
                    .read()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|t| t.id == editing_id);
                spawn_delete_custom_theme(editing_id);
                self.ui.text_input(cx, ids!(theme_name_input)).set_text(cx, "");
                self.themes.status = if english {
                    "Deleted custom theme.".to_string()
                } else {
                    "已删除自定义主题。".to_string()
                };
                if was_active {
                    let fallback = ColorTheme::builtin_themes()[0].clone();
                    self.themes.draft = fallback.clone();
                    self.apply_color_theme(cx, fallback, true);
                } else {
                    self.refresh_themes_page(cx, true);
                }
            }
        }
    }

    pub(in crate::app) fn handle_theme_action(&mut self, cx: &mut Cx, action: &ThemeAction) {
        match action {
            ThemeAction::Saved { themes, saved_id } => {
                *ALL_THEMES.write().unwrap() = themes.clone();
                if let Some(saved) = themes.iter().find(|t| &t.id == saved_id).cloned() {
                    if ACTIVE_THEME
                        .read()
                        .unwrap()
                        .as_ref()
                        .is_some_and(|t| t.id == saved.id)
                    {
                        *ACTIVE_THEME.write().unwrap() = Some(saved);
                    }
                }
                self.reader_controls()
                    .sync_reader_mode_controls(cx, *READER_BACKGROUND.read().unwrap());
                self.sync_settings_active_theme_label(cx);
                if self.nav.active_page == AppPage::Themes {
                    self.refresh_themes_page(cx, false);
                }
            }
            ThemeAction::Deleted { themes } | ThemeAction::FavoriteUpdated { themes } => {
                *ALL_THEMES.write().unwrap() = themes.clone();
                self.reader_controls()
                    .sync_reader_mode_controls(cx, *READER_BACKGROUND.read().unwrap());
                self.sync_settings_active_theme_label(cx);
                if self.nav.active_page == AppPage::Themes {
                    self.refresh_themes_page(cx, false);
                }
            }
            ThemeAction::Error(err) => {
                self.themes.status = err.clone();
                if self.nav.active_page == AppPage::Themes {
                    self.refresh_themes_page(cx, false);
                }
            }
        }
    }

    /// Returns up to 6 quick-access themes synced with the reader `aA` popup.
    pub(in crate::app) fn quick_reader_themes() -> Vec<ColorTheme> {
        let all = ALL_THEMES.read().unwrap();
        quick_favorite_themes(&all)
    }
}
