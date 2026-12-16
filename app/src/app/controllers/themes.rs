//! Chinese Traditional Color Themes Gallery & Custom Theme Studio controller.

use crate::app::*;
use readwise_core::themes::{quick_favorite_themes, CHINESE_SWATCH_PALETTE};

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
    Highlight,
    Selection,
}

impl ThemeColorTarget {
    fn get<'a>(self, theme: &'a ColorTheme) -> &'a str {
        match self {
            Self::Surface => &theme.surface,
            Self::Text => &theme.text,
            Self::Accent => &theme.accent,
            Self::Gloss => &theme.gloss,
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
            Self::Highlight => theme.highlight = hex,
            Self::Selection => theme.selection = hex,
        }
    }
}

pub(in crate::app) struct ThemesState {
    pub(in crate::app) filter: ThemeFilter,
    pub(in crate::app) target: ThemeColorTarget,
    pub(in crate::app) editing_id: Option<String>,
    pub(in crate::app) base_label: String,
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
        let base_label = first.name.clone();
        Self {
            filter: ThemeFilter::All,
            target: ThemeColorTarget::Surface,
            editing_id: None,
            base_label,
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

pub(in crate::app) fn theme_swatch_ids() -> [LiveId; 24] {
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
        id!(theme_swatch_12),
        id!(theme_swatch_13),
        id!(theme_swatch_14),
        id!(theme_swatch_15),
        id!(theme_swatch_16),
        id!(theme_swatch_17),
        id!(theme_swatch_18),
        id!(theme_swatch_19),
        id!(theme_swatch_20),
        id!(theme_swatch_21),
        id!(theme_swatch_22),
        id!(theme_swatch_23),
    ]
}

fn vec4_from_hex(hex: &str, alpha: u8, fallback: u32) -> Vec4f {
    let rgba = ColorTheme::normalize_hex(hex)
        .map(|h| ColorTheme::hex_to_rgba_u32(&h, alpha))
        .unwrap_or(fallback);
    Vec4f::from_u32(rgba)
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
            self.themes.base_label = theme.display_name(app_language() == AppLanguage::English).to_string();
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

    pub(in crate::app) fn refresh_themes_page(&mut self, cx: &mut Cx, sync_inputs: bool) {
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
            .widget(cx, ids!(themes_empty_hint))
            .set_visible(cx, filtered.is_empty());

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
            apply_widget_paint(
                cx,
                card.clone(),
                &[
                    (ids!(draw_bg.color), card_palette.surface),
                    (ids!(draw_bg.border_color), border_color),
                ],
                &[(ids!(draw_bg.border_size), border_size)],
            );

            let title = theme.display_name(english);
            let sub = if theme.builtin {
                if theme.favorite {
                    format!("{} · ★", theme.pinyin)
                } else {
                    theme.pinyin.clone()
                }
            } else if english {
                if theme.favorite {
                    "Custom · ★".to_string()
                } else {
                    "Custom".to_string()
                }
            } else if theme.favorite {
                "自定义 · ★".to_string()
            } else {
                "自定义".to_string()
            };
            card.label(cx, ids!(card_name)).set_text(cx, title);
            card.label(cx, ids!(card_sub)).set_text(cx, &sub);
            apply_reader_label_palette(cx, card.widget(cx, ids!(card_name)), card_palette.text);
            apply_reader_label_palette(cx, card.widget(cx, ids!(card_sub)), card_palette.muted);

            let fav_btn = card.widget(cx, ids!(card_fav_btn));
            fav_btn.set_text(cx, if theme.favorite { "★" } else { "☆" });
            let fav_color = if theme.favorite {
                card_palette.accent
            } else {
                card_palette.muted
            };
            let fav_clear = vec4(0.0, 0.0, 0.0, 0.0);
            apply_widget_paint(
                cx,
                fav_btn,
                &[
                    (ids!(draw_bg.color), fav_clear),
                    (ids!(draw_bg.color_hover), card_palette.hover),
                    (ids!(draw_bg.color_down), card_palette.pressed),
                    (ids!(draw_bg.color_focus), fav_clear),
                    (ids!(draw_text.color), fav_color),
                    (ids!(draw_text.color_hover), card_palette.accent),
                    (ids!(draw_text.color_down), card_palette.accent),
                    (ids!(draw_text.color_focus), fav_color),
                ],
                &[],
            );

            // Specimen preview
            let gloss_color = vec4_from_hex(&theme.gloss, 0xff, 0x3b7a_68ff);
            let hl_alpha = if theme.dark { 0x66 } else { 0x6b };
            let hl_wash = vec4_from_hex(&theme.highlight, hl_alpha, 0xf3e4_b26b);
            card.label(cx, ids!(card_ruby)).set_text(
                cx,
                if english {
                    "quiet · solitude"
                } else {
                    "静谧 · 独处"
                },
            );
            apply_reader_label_palette(cx, card.widget(cx, ids!(card_ruby)), gloss_color);
            apply_reader_label_palette(
                cx,
                card.widget(cx, ids!(card_sample_pre)),
                card_palette.text,
            );
            apply_reader_surface_palette(
                cx,
                card.widget(cx, ids!(card_sample_hl)),
                hl_wash,
                hl_wash,
            );
            apply_reader_label_palette(
                cx,
                card.widget(cx, ids!(card_sample_hl_text)),
                card_palette.text,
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

            let edit_btn = card.widget(cx, ids!(card_edit_btn));
            edit_btn.set_text(
                cx,
                if theme.builtin {
                    if english { "Remix" } else { "调色" }
                } else if english {
                    "Edit"
                } else {
                    "编辑"
                },
            );
            apply_widget_paint(
                cx,
                edit_btn,
                &[
                    (ids!(draw_bg.color), fav_clear),
                    (ids!(draw_bg.color_hover), card_palette.hover),
                    (ids!(draw_bg.color_down), card_palette.pressed),
                    (ids!(draw_bg.color_focus), fav_clear),
                    (ids!(draw_text.color), card_palette.muted),
                    (ids!(draw_text.color_hover), card_palette.text),
                    (ids!(draw_text.color_down), card_palette.text),
                    (ids!(draw_text.color_focus), card_palette.muted),
                ],
                &[],
            );

            let apply_btn = card.widget(cx, ids!(card_apply_btn));
            apply_btn.set_text(
                cx,
                if is_active {
                    if english { "Active" } else { "使用中" }
                } else if english {
                    "Use"
                } else {
                    "启用"
                },
            );
            if is_active {
                apply_primary_button_palette(cx, apply_btn, card_palette);
            } else {
                apply_reader_button_palette(cx, apply_btn, card_palette);
            }
        }

        self.refresh_theme_customizer(cx, sync_inputs, scene);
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
        let hl_alpha = if draft.dark { 0x66 } else { 0x70 };
        let hl_wash = vec4_from_hex(&draft.highlight, hl_alpha, 0xf3e4_b270);
        let sel_wash = vec4_from_hex(&draft.selection, 0x88, 0x7fb2_a688);

        let badge = if self.themes.editing_id.is_some() {
            if english {
                format!("Editing: {}", self.themes.base_label)
            } else {
                format!("正在编辑：{}", self.themes.base_label)
            }
        } else if english {
            format!("Based on: {}", self.themes.base_label)
        } else {
            format!("基于：{}", self.themes.base_label)
        };
        self.ui
            .label(cx, ids!(theme_editing_badge))
            .set_text(cx, &badge);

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
        apply_reader_label_palette(
            cx,
            self.ui.widget(cx, ids!(theme_preview_gloss)),
            gloss_color,
        );
        for id in [
            id!(theme_preview_text_a),
            id!(theme_preview_hl_text),
            id!(theme_preview_text_b),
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

        // Current target color, hex input, and RGB sliders
        let target_hex = self.themes.target.get(draft);
        let target_vec = vec4_from_hex(target_hex, 0xff, 0xf7f4_eaff);
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(theme_active_swatch)),
            target_vec,
            scene.border,
        );
        if sync_inputs {
            self.ui
                .text_input(cx, ids!(theme_hex_input))
                .set_text(cx, target_hex);
        }
        let (r, g, b) = ColorTheme::parse_rgb(target_hex);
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

        // 24 Chinese traditional color quick chips
        for (swatch_id, &(zh_name, en_name, swatch_hex)) in theme_swatch_ids()
            .into_iter()
            .zip(CHINESE_SWATCH_PALETTE.iter())
        {
            let chip = self.ui.widget(cx, &[swatch_id]);
            chip.set_text(cx, if english { en_name } else { zh_name });
            let bg = vec4_from_hex(swatch_hex, 0xff, 0xf7f4_eaff);
            let fg = contrast_fg(swatch_hex);
            let selected = swatch_hex.eq_ignore_ascii_case(target_hex);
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
            self.refresh_themes_page(cx, false);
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
                4 => ThemeColorTarget::Highlight,
                5 => ThemeColorTarget::Selection,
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
            if card.button(cx, ids!(card_fav_btn)).clicked(actions) {
                let next_fav = {
                    let mut all = ALL_THEMES.write().unwrap();
                    if let Some(item) = all.iter_mut().find(|t| t.id == theme_id) {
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
            if card.button(cx, ids!(card_apply_btn)).clicked(actions) {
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
                    self.themes.base_label = theme.display_name(english).to_string();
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
            if card.button(cx, ids!(card_edit_btn)).clicked(actions) {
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
                    self.themes.base_label = theme.display_name(english).to_string();
                    self.ui.text_input(cx, ids!(theme_name_input)).set_text(
                        cx,
                        if theme.builtin { "" } else { &theme.name },
                    );
                    self.themes.status = if theme.builtin {
                        if english {
                            format!(
                                "Loaded \"{}\" into customizer — adjust colors and save as your own theme.",
                                theme.display_name(true)
                            )
                        } else {
                            format!(
                                "已将「{}」载入调色板，微调色彩并起名后即可保存收藏。",
                                theme.display_name(false)
                            )
                        }
                    } else if english {
                        format!("Editing custom theme \"{}\".", theme.name)
                    } else {
                        format!("正在编辑自定义主题「{}」。", theme.name)
                    };
                    self.refresh_themes_page(cx, true);
                }
                return;
            }
        }

        // 4. 24 Chinese traditional color quick swatches
        for (swatch_id, &(zh_name, en_name, swatch_hex)) in theme_swatch_ids()
            .into_iter()
            .zip(CHINESE_SWATCH_PALETTE.iter())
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
        let current_rgb = ColorTheme::parse_rgb(self.themes.target.get(&self.themes.draft));
        let mut next_rgb = current_rgb;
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

        // 6. Hex input apply / return
        let hex_apply = controls.button(cx, ids!(theme_hex_apply)).clicked(actions)
            || controls
                .text_input(cx, ids!(theme_hex_input))
                .returned(actions)
                .is_some();
        if hex_apply {
            let raw = controls.text_input(cx, ids!(theme_hex_input)).text();
            if let Some(hex) = ColorTheme::normalize_hex(&raw) {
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
            self.themes.base_label = saved.name.clone();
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
            self.themes.base_label = active.display_name(english).to_string();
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
                    self.themes.base_label = fallback.display_name(english).to_string();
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
