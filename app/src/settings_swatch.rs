//! Shared colour presentation for settings, the aA popover and its draft editor.
//! Colour/slot semantics stay in the existing reader settings and presets.
use makepad_widgets::*;
use readwise_core::settings::AppLanguage;
use std::sync::{LazyLock, RwLock};

/// Optional selection wash supplied by the active dynamic `ColorTheme`.
pub static CUSTOM_SELECTION_RGBA: LazyLock<RwLock<Option<Vec4f>>> =
    LazyLock::new(|| RwLock::new(None));

/// New Pen colours use separate slots so a saved classic selection keeps its ink.
pub const PEN_SLOTS: [usize; 4] = [4, 5, 6, 7];
const SELECTION_RGBA: [u32; 8] = [
    0x7fb2_a688,
    0x4a90_d988,
    0xe887_5a88,
    0xd9c9_6a88,
    0xc140_1b88,
    0x2c58_c988,
    0x3b7a_3d88,
    0x4b4a_4788,
];

/// The actual text-selection paint; swatches use the same RGB with preview alpha.
pub fn selection_color(slot: usize) -> Vec4f {
    Vec4f::from_u32(SELECTION_RGBA[slot.min(7)])
}

/// Active selection paint used by the reader, preferring the active dynamic `ColorTheme` when set.
pub fn active_selection_color(slot: usize) -> Vec4f {
    if let Some(color) = *CUSTOM_SELECTION_RGBA.read().unwrap() {
        return color;
    }
    selection_color(slot)
}

#[derive(Clone, Copy, Debug)]
pub enum ColorKind {
    Gloss,
    Background,
    Word,
    Selection,
    Highlight,
}

impl ColorKind {
    /// Keep the settings page on the active palette without remapping a saved
    /// classic colour. Choosing an aA marker switches that row to the new set.
    #[cfg(test)]
    pub fn option_slot(self, option: usize, selected_slot: usize) -> usize {
        let offset = if matches!(self, Self::Selection | Self::Highlight) && selected_slot >= 4 {
            4
        } else {
            0
        };
        offset + option.min(3)
    }

    pub fn name(self, slot: usize, language: AppLanguage) -> &'static str {
        if matches!(self, Self::Selection) && slot >= 4 {
            return crate::i18n::text(
                language,
                ["vermilion", "cobalt", "moss", "graphite"][slot.min(7) - 4],
            );
        }
        if matches!(self, Self::Highlight) && slot >= 4 {
            return crate::i18n::text(
                language,
                ["yellow", "green", "blue", "pink"][slot.min(7) - 4],
            );
        }
        let keys = match self {
            Self::Gloss => ["cyan", "blue", "orange", "gray"],
            Self::Background => ["none", "cream_yellow", "mint", "mist_blue"],
            Self::Word => ["default", "cyan", "blue", "orange"],
            Self::Selection => ["cyan", "blue", "orange", "yellow"],
            Self::Highlight => ["yellow", "cyan", "blue", "orange"],
        };
        crate::i18n::text(language, keys[slot.min(3)])
    }

    pub fn color(self, slot: usize, text_color: Vec4f) -> Vec4f {
        use crate::ruby_word::{BG_PRESETS, GLOSS_PRESETS, WORD_COLOR_PRESETS};
        let slot = slot.min(if matches!(self, Self::Selection | Self::Highlight) {
            7
        } else {
            3
        });
        let rgb = |(x, y, z)| Vec4f { x, y, z, w: 0.8 };
        match self {
            Self::Gloss => rgb(GLOSS_PRESETS[slot].1),
            Self::Background => BG_PRESETS[slot]
                .1
                .map(|(x, y, z, w)| Vec4f { x, y, z, w })
                .unwrap_or_default(),
            Self::Word => WORD_COLOR_PRESETS[slot].1.map(rgb).unwrap_or(Vec4f {
                w: 0.8,
                ..text_color
            }),
            Self::Selection => {
                let mut color = selection_color(slot);
                color.w = 0.8;
                color
            }
            Self::Highlight => {
                let mut color = crate::mark_span::hl_color(slot);
                color.w = 0.8;
                color
            }
        }
    }
}

script_mod! {
    use mod.prelude.widgets.*

    mod.widgets.SettingsColorSwatch = ButtonFlat{
        width: 44 height: 44
        margin: 0 padding: 0 text: ""
        // Colour rows also live inside scroll views: a drag/hold is not a pick.
        enable_long_press: true
        animator +: {
            time: {
                default: @off
                off: AnimatorState{
                    from: {all: Forward {duration: 0.}}
                    apply: {
                        draw_bg: {anim_time: 0.0}
                    }
                }
                on: AnimatorState{
                    from: {all: Loop {duration: 2.8, end: 1.0}}
                    apply: {
                        draw_bg: {anim_time: 1.0}
                    }
                }
            }
        }
        draw_bg +: {
            color: #d9c96a
            border_size: 0.0
            border_color: theme.color_label_inner_inactive
            pixel: fn() {
                let center = self.rect_size * 0.5
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                // Compact annotation rows narrow the hit box, not its 44px
                // height. Scale the dab and watercolor wash together so neither is clipped.
                sdf.scale(max(1.0, 44.0 / min(self.rect_size.x, self.rect_size.y)), center.x, center.y)
                let emphasis = max(self.hover, self.focus)
                let selected = step(0.5, self.border_size)
                sdf.rotate(-0.2094395, center.x, center.y)
                let width = mix(20.0 + emphasis * 1.2, 22.4, selected) - self.down * 1.5
                let height = mix(11.6 + emphasis * 0.7, 13.0, selected) - self.down * 0.8
                sdf.box(
                    center.x - width * 0.5,
                    center.y - height * 0.5,
                    width,
                    height,
                    height * 0.5
                )
                if selected > 0.5 {
                    let d_out = max(sdf.shape, 0.0)
                    let is_none = step(self.color.w, 0.01)
                    let luma = dot(self.color.xyz, vec3(0.299, 0.587, 0.114))
                    let is_pastel = smoothstep(0.74, 0.86, luma) * (1.0 - is_none)
                    let is_dark = (1.0 - smoothstep(0.20, 0.42, luma)) * (1.0 - is_none)

                    // Enrich pastel pigments away from gray so light fills (cream/mint/mist)
                    // cast a clear watercolor tint instead of a muddy shadow.
                    let gray = vec3(luma, luma, luma)
                    let sat_boost = mix(1.28, 3.1, is_pastel)
                    let darken = mix(0.94, 0.84, is_pastel)
                    let vivid_rgb = clamp(gray + (self.color.xyz - gray) * sat_boost, vec3(0.0, 0.0, 0.0), vec3(1.0, 1.0, 1.0)) * darken
                    let balanced_rgb = mix(vivid_rgb, mix(self.color.xyz, self.border_color.xyz, 0.45), is_dark)
                    let wash_rgb = mix(balanced_rgb, self.border_color.xyz, is_none)

                    let base_strength = mix(mix(0.32, 0.44, is_pastel), 0.24, is_none)
                    let wave_strength = mix(mix(0.38, 0.48, is_pastel), 0.28, is_none)

                    // Three monotonically-decaying blurred filled pills (no hollow ring):
                    // one breathing base halo + two staggered outward watercolor washes.
                    let t = self.anim_time
                    let breathe = 0.5 - 0.5 * cos(t * 6.2831853)
                    let expand0 = 2.2 + breathe * 1.6
                    let sigma0 = 2.6 + breathe * 0.5
                    let op0 = base_strength * (0.82 + 0.36 * breathe)
                    let a0 = op0 / (1.0 + exp(1.7 * (d_out - expand0) / sigma0))

                    let p1 = t
                    let e1 = 1.0 - (1.0 - p1) * (1.0 - p1)
                    let expand1 = 1.4 + e1 * 6.0
                    let sigma1 = 2.5 + e1 * 1.6
                    let op1 = wave_strength * smoothstep(0.0, 0.08, p1) * pow(max(1.0 - p1, 0.0001), 1.6)
                    let a1 = op1 / (1.0 + exp(1.7 * (d_out - expand1) / sigma1))

                    let p2 = fract(t + 0.5)
                    let e2 = 1.0 - (1.0 - p2) * (1.0 - p2)
                    let expand2 = 1.4 + e2 * 6.0
                    let sigma2 = 2.5 + e2 * 1.6
                    let op2 = wave_strength * smoothstep(0.0, 0.08, p2) * pow(max(1.0 - p2, 0.0001), 1.6)
                    let a2 = op2 / (1.0 + exp(1.7 * (d_out - expand2) / sigma2))

                    // Source-over compositing of the three translucent wash layers,
                    // softly feathered before the 44x44 quad edge so it never hard-clips.
                    let combined = 1.0 - (1.0 - a0) * (1.0 - a1) * (1.0 - a2)
                    let qd = max(abs(self.pos.x - 0.5), abs(self.pos.y - 0.5))
                    let edge_mask = 1.0 - smoothstep(0.36, 0.495, qd)
                    let none_mask = mix(1.0, smoothstep(-0.6, 1.0, sdf.shape), is_none)
                    let wash_a = combined * edge_mask * none_mask
                    sdf.result = vec4(wash_rgb * wash_a, wash_a)
                }
                if self.color.w < 0.01 {
                    // No background: an outlined, crossed-out ink dab rather
                    // than an invisible hit target or a misleading gray fill.
                    let stroke_w = mix(0.7, 0.9, selected)
                    let stroke_a = mix(0.58 + emphasis * 0.22, 0.92, selected)
                    let ink = vec4(self.border_color.xyz, stroke_a)
                    sdf.stroke(ink, stroke_w)
                    let slash_x = width * 0.36
                    let slash_y = height * 0.34
                    sdf.move_to(center.x - slash_x, center.y + slash_y)
                    sdf.line_to(center.x + slash_x, center.y - slash_y)
                    sdf.stroke(ink, stroke_w)
                } else {
                    let fill_a = mix(min(1.0, 0.78 + emphasis * 0.18), 1.0, selected)
                    sdf.fill(vec4(self.color.xyz, fill_a))
                }
                return sdf.result
            }
        }
    }

    mod.widgets.SettingsColorPicker = View{
        width: Fit height: 44
        flow: Right spacing: 4 align: Align{y: 0.5}
    }
    mod.widgets.SettingsColorTitle = Label{
        width: 88 height: Fit
        padding: 0
        draw_text.color: theme.color_label_inner_inactive
    }
    mod.widgets.SettingsColorName = Label{
        width: 68 height: Fit
        padding: 0
        draw_text.text_style.font_size: 11
        draw_text.color: theme.color_label_inner_inactive
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_preserve_all_existing_slot_orders_in_both_languages() {
        for (kind, chinese, english) in [
            (
                ColorKind::Gloss,
                ["青", "蓝", "橙", "灰"],
                ["Cyan", "Blue", "Orange", "Gray"],
            ),
            (
                ColorKind::Background,
                ["无", "奶黄", "薄荷", "雾蓝"],
                ["None", "Cream Yellow", "Mint", "Mist Blue"],
            ),
            (
                ColorKind::Word,
                ["默认", "青", "蓝", "橙"],
                ["Default", "Cyan", "Blue", "Orange"],
            ),
            (
                ColorKind::Selection,
                ["青", "蓝", "橙", "黄"],
                ["Cyan", "Blue", "Orange", "Yellow"],
            ),
            (
                ColorKind::Highlight,
                ["黄", "青", "蓝", "橙"],
                ["Yellow", "Cyan", "Blue", "Orange"],
            ),
        ] {
            for slot in 0..4 {
                assert_eq!(kind.name(slot, AppLanguage::Chinese), chinese[slot]);
                assert_eq!(kind.name(slot, AppLanguage::English), english[slot]);
            }
            let last = match kind {
                ColorKind::Highlight => "Pink",
                ColorKind::Selection => "Graphite",
                _ => english[3],
            };
            assert_eq!(kind.name(usize::MAX, AppLanguage::English), last);
        }
    }

    #[test]
    fn no_background_is_distinct_from_following_the_text_colour() {
        let ink = Vec4f::from_u32(0x302f_2aff);
        assert_eq!(ColorKind::Background.color(0, ink).w, 0.0);
        let default = ColorKind::Word.color(0, ink);
        assert_eq!((default.x, default.y, default.z), (ink.x, ink.y, ink.z));
        assert!(default.w > 0.0);
        let white = Vec4f::from_u32(0xf7f7_f7ff);
        assert_ne!(ColorKind::Word.color(0, white).x, default.x);
    }

    #[test]
    fn background_swatches_and_reader_presets_use_the_requested_pastels() {
        let ink = Vec4f::from_u32(0x302f_2aff);
        for (slot, rgba) in [0x0000_0000, 0xffe9_a8ff, 0xcfe8_d5ff, 0xd3e6_f7ff]
            .into_iter()
            .enumerate()
        {
            let expected = Vec4f::from_u32(rgba);
            assert_eq!(ColorKind::Background.color(slot, ink), expected);
            let (name, preset) = crate::ruby_word::BG_PRESETS[slot];
            assert_eq!(name, ColorKind::Background.name(slot, AppLanguage::Chinese));
            assert_eq!(
                preset,
                (slot != 0).then_some((expected.x, expected.y, expected.z, expected.w))
            );
        }
    }

    #[test]
    fn swatches_use_the_real_annotation_presets_without_mutating_them() {
        let ink = Vec4f::from_u32(0x302f_2aff);
        for slot in 0..4 {
            let gloss = ColorKind::Gloss.color(slot, ink);
            assert_eq!(
                (gloss.x, gloss.y, gloss.z),
                crate::ruby_word::GLOSS_PRESETS[slot].1
            );
            let highlight = ColorKind::Highlight.color(slot, ink);
            let actual = crate::mark_span::hl_color(slot);
            assert_eq!(
                (highlight.x, highlight.y, highlight.z),
                (actual.x, actual.y, actual.z)
            );
            assert_eq!(
                crate::mark_span::hl_slot_for_name(crate::mark_span::HL_COLOR_NAMES[slot]),
                slot
            );
        }
    }

    #[test]
    fn marker_names_and_settings_projection_keep_legacy_slots_distinct() {
        for (index, (chinese, english)) in [
            ("黄", "Yellow"),
            ("绿", "Green"),
            ("蓝", "Blue"),
            ("粉", "Pink"),
        ]
        .into_iter()
        .enumerate()
        {
            let slot = crate::mark_span::MARKER_SLOTS[index];
            assert_eq!(
                ColorKind::Highlight.name(slot, AppLanguage::Chinese),
                chinese
            );
            assert_eq!(
                ColorKind::Highlight.name(slot, AppLanguage::English),
                english
            );
            assert_eq!(ColorKind::Highlight.option_slot(index, slot), slot);
            assert_eq!(ColorKind::Highlight.option_slot(index, 3), index);
        }
        assert_eq!(ColorKind::Highlight.name(3, AppLanguage::English), "Orange");
        assert_eq!(ColorKind::Gloss.option_slot(1, 7), 1);
    }

    #[test]
    fn pen_slots_keep_classic_selection_ink_and_match_the_real_selection_paint() {
        let ink = Vec4f::from_u32(0x302f_2aff);
        for (slot, rgba) in SELECTION_RGBA.into_iter().enumerate() {
            assert_eq!(selection_color(slot), Vec4f::from_u32(rgba));
            let preview = ColorKind::Selection.color(slot, ink);
            let actual = selection_color(slot);
            assert_eq!(
                (preview.x, preview.y, preview.z),
                (actual.x, actual.y, actual.z)
            );
            assert_eq!(actual.w, 136.0 / 255.0);
        }
        for (index, (zh, en)) in [
            ("朱红", "Vermilion"),
            ("钴蓝", "Cobalt"),
            ("苔绿", "Moss"),
            ("石墨", "Graphite"),
        ]
        .into_iter()
        .enumerate()
        {
            let slot = PEN_SLOTS[index];
            assert_eq!(ColorKind::Selection.name(slot, AppLanguage::Chinese), zh);
            assert_eq!(ColorKind::Selection.name(slot, AppLanguage::English), en);
            assert_eq!(ColorKind::Selection.option_slot(index, slot), slot);
            assert_eq!(ColorKind::Selection.option_slot(index, 0), index);
        }
    }

    #[test]
    fn colour_index_clamps_like_normalized_settings() {
        let ink = Vec4f::from_u32(0x302f_2aff);
        let settings = readwise_core::settings::ReaderSettings {
            highlight_color_slot: usize::MAX,
            ..Default::default()
        }
        .normalized();
        for kind in [
            ColorKind::Gloss,
            ColorKind::Background,
            ColorKind::Word,
            ColorKind::Selection,
            ColorKind::Highlight,
        ] {
            assert_eq!(
                kind.color(usize::MAX, ink),
                kind.color(settings.highlight_color_slot, ink)
            );
        }
    }
}
