//! Unified reader scene palette, widget tint helpers, and startup theme registration.

use super::*;

pub(in crate::app) fn reader_palette(
    background: ReaderBackground,
    theme: ReaderTheme,
) -> (Vec4f, Vec4f) {
    let (surface, text) = match background {
        ReaderBackground::FollowTheme if theme == ReaderTheme::Light => (0xd9d9_d9ff, 0x3333_33ff),
        ReaderBackground::FollowTheme => (0x4d4d_4dff, 0xd9d9_d9ff),
        ReaderBackground::Original => (0xffffff_ff, 0x2020_20ff),
        ReaderBackground::Paper => (0xf7f4_eaff, 0x2b29_25ff),
        ReaderBackground::Quiet => (0xf2e3_c6ff, 0x3b30_25ff),
        ReaderBackground::Sepia => (0xf1e6_cfff, 0x3327_1bff),
        ReaderBackground::Sage => (0xe7ef_e3ff, 0x2734_2bff),
        ReaderBackground::Blush => (0xf7ef_eaff, 0x3325_24ff),
        ReaderBackground::Stone => (0xefef_edff, 0x1f22_24ff),
        ReaderBackground::Snow => (0xffffff_ff, 0x1415_18ff),
        ReaderBackground::Night => (0x2025_2bff, 0xd8d4_caff),
    };
    (Vec4f::from_u32(surface), Vec4f::from_u32(text))
}

pub(in crate::app) fn scene_palette_for_theme(theme: &ColorTheme) -> ReaderScenePalette {
    let from_hex = |hex: &str, fallback: u32| -> Vec4f {
        let rgba = ColorTheme::normalize_hex(hex)
            .map(|h| ColorTheme::hex_to_rgba_u32(&h, 0xff))
            .unwrap_or(fallback);
        Vec4f::from_u32(rgba)
    };
    let surface = from_hex(&theme.surface, 0xf7f4_eaff);
    let text = from_hex(&theme.text, 0x2b29_25ff);
    let accent = from_hex(&theme.accent, 0x9c50_39ff);
    let card = from_hex(&theme.resolved_card_hex(), 0xfffd_f8ff);
    let field = from_hex(&theme.resolved_field_hex(), 0xeee8_daff);
    let border = from_hex(&theme.resolved_border_hex(), 0xd8d0_c0ff);
    let muted = from_hex(&theme.resolved_muted_hex(), 0x766f_64ff);
    let (hover, pressed) = if theme.dark {
        (Vec4f::from_u32(0xffffff14), Vec4f::from_u32(0xffffff28))
    } else {
        (
            vec4(text.x, text.y, text.z, 0.08),
            vec4(text.x, text.y, text.z, 0.16),
        )
    };
    ReaderScenePalette {
        surface,
        card,
        text,
        field,
        border,
        muted,
        accent,
        hover,
        pressed,
    }
}

pub(in crate::app) fn current_scene_palette() -> ReaderScenePalette {
    if let Some(theme) = ACTIVE_THEME.read().unwrap().as_ref() {
        return scene_palette_for_theme(theme);
    }
    reader_scene_palette(
        *READER_BACKGROUND.read().unwrap(),
        *READER_THEME.read().unwrap(),
    )
}

pub(in crate::app) fn current_scene_is_dark() -> bool {
    if let Some(theme) = ACTIVE_THEME.read().unwrap().as_ref() {
        return theme.dark;
    }
    let background = *READER_BACKGROUND.read().unwrap();
    let theme = *READER_THEME.read().unwrap();
    background == ReaderBackground::Night
        || (background == ReaderBackground::FollowTheme && theme == ReaderTheme::Dark)
}

pub(crate) fn current_reader_image_palette() -> (Vec4f, Vec4f) {
    let palette = current_scene_palette();
    (palette.surface, palette.text)
}

pub(crate) fn current_reader_link_color(hovered: bool, pressed: bool) -> Vec4f {
    let dark = current_scene_is_dark();
    let rgba = if dark {
        if pressed {
            0xff91_91ff
        } else if hovered {
            0xffc0_c0ff
        } else {
            0xffaa_aaff
        }
    } else if pressed {
        0x8e1c_27ff
    } else if hovered {
        0xc02a_35ff
    } else {
        0xa923_2eff
    };
    Vec4f::from_u32(rgba)
}

#[derive(Clone, Copy)]
pub(in crate::app) struct ReaderScenePalette {
    pub(in crate::app) surface: Vec4f,
    pub(in crate::app) card: Vec4f,
    pub(in crate::app) text: Vec4f,
    pub(in crate::app) field: Vec4f,
    pub(in crate::app) border: Vec4f,
    pub(in crate::app) muted: Vec4f,
    pub(in crate::app) accent: Vec4f,
    pub(in crate::app) hover: Vec4f,
    pub(in crate::app) pressed: Vec4f,
}

pub(in crate::app) fn reader_scene_palette(
    background: ReaderBackground,
    theme: ReaderTheme,
) -> ReaderScenePalette {
    let (surface, text) = reader_palette(background, theme);
    // Quiet Ink & Air: unified signature vermilion/terracotta accent across light
    // scenes, deep moss on Sage, and warm antique gold on dark scenes.
    let values = match background {
        ReaderBackground::Original => (
            0xfafa_f7ff,
            0xefef_ecff,
            0xdcdf_dcff,
            0x666a_6eff,
            0x9c50_39ff,
            0x2222_2214,
            0x2222_2228,
        ),
        ReaderBackground::Paper => (
            0xfffd_f8ff,
            0xeee8_daff,
            0xd8d0_c0ff,
            0x766f_64ff,
            0x9c50_39ff,
            0x2b29_2514,
            0x2b29_2528,
        ),
        ReaderBackground::Quiet => (
            0xf9ee_d8ff,
            0xe2cf_acff,
            0xccb9_95ff,
            0x7562_4eff,
            0x984c_31ff,
            0x3b30_2514,
            0x3b30_2528,
        ),
        ReaderBackground::Sage => (
            0xf2f7_efff,
            0xd5e1_d0ff,
            0xbecd_b8ff,
            0x5e70_64ff,
            0x386c_52ff,
            0x2734_2b14,
            0x2734_2b28,
        ),
        ReaderBackground::Blush => (
            0xfdf9_f6ff,
            0xefe3_dcff,
            0xe0d0_c8ff,
            0x7b68_65ff,
            0xa34b_54ff,
            0x3325_2414,
            0x3325_2428,
        ),
        ReaderBackground::Stone => (
            0xf8f8_f7ff,
            0xe4e5_e3ff,
            0xd4d5_d2ff,
            0x666b_70ff,
            0x4555_66ff,
            0x1f22_2414,
            0x1f22_2428,
        ),
        ReaderBackground::Sepia => (
            0xf8f0_dfff,
            0xe4d5_b7ff,
            0xcdbe_a3ff,
            0x826e_55ff,
            0x9a48_2eff,
            0x3327_1b14,
            0x3327_1b28,
        ),
        ReaderBackground::Snow => (
            0xfafa_f7ff,
            0xefef_ecff,
            0xdcdf_dcff,
            0x6b6f_73ff,
            0x9c50_39ff,
            0x1415_1814,
            0x1415_1828,
        ),
        ReaderBackground::Night => (
            0x272d_35ff,
            0x3138_42ff,
            0x3f48_54ff,
            0x9492_8aff,
            0xd6b1_7dff,
            0xffffff14,
            0xffffff28,
        ),
        ReaderBackground::FollowTheme if theme == ReaderTheme::Light => (
            0xeaea_eaff,
            0xc7c7_c7ff,
            0xb9b9_b9ff,
            0x6868_68ff,
            0x9c50_39ff,
            0x3333_3314,
            0x3333_3328,
        ),
        ReaderBackground::FollowTheme => (
            0x5858_58ff,
            0x5959_59ff,
            0x6868_68ff,
            0xaaaa_aaff,
            0xd6b1_7dff,
            0xffffff14,
            0xffffff28,
        ),
    };
    ReaderScenePalette {
        surface,
        card: Vec4f::from_u32(values.0),
        text,
        field: Vec4f::from_u32(values.1),
        border: Vec4f::from_u32(values.2),
        muted: Vec4f::from_u32(values.3),
        accent: Vec4f::from_u32(values.4),
        hover: Vec4f::from_u32(values.5),
        pressed: Vec4f::from_u32(values.6),
    }
}

pub(in crate::app) fn navigation_palette_for_page(
    _page: AppPage,
    background: ReaderBackground,
    theme: ReaderTheme,
) -> ReaderScenePalette {
    reader_scene_palette(background, theme)
}

pub(in crate::app) fn apply_reader_button_palette_with_focus(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
    focus_background: Vec4f,
) {
    let text = palette.text;
    let field = palette.field;
    let border = palette.border;
    let hover = palette.hover;
    let pressed = palette.pressed;
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_text.color), text),
            (ids!(draw_text.color_hover), text),
            (ids!(draw_text.color_down), text),
            (ids!(draw_text.color_focus), text),
            (ids!(draw_bg.color), field),
            (ids!(draw_bg.color_hover), hover),
            (ids!(draw_bg.color_down), pressed),
            (ids!(draw_bg.color_focus), focus_background),
            (ids!(draw_bg.border_color), border),
            (ids!(draw_bg.border_color_hover), border),
            (ids!(draw_bg.border_color_down), border),
            (ids!(draw_bg.border_color_focus), border),
        ],
        &[],
    );
}

pub(in crate::app) fn apply_reader_button_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    apply_reader_button_palette_with_focus(cx, widget, palette, palette.hover);
}

pub(in crate::app) fn apply_primary_button_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let accent = palette.accent;
    let luma = 0.2126 * accent.x + 0.7152 * accent.y + 0.0722 * accent.z;
    let fg = if luma > 0.58 {
        Vec4f::from_u32(0x1b1e_22ff)
    } else {
        Vec4f::from_u32(0xfffd_f8ff)
    };
    let hover = vec4(
        (accent.x * 0.90).clamp(0.0, 1.0),
        (accent.y * 0.90).clamp(0.0, 1.0),
        (accent.z * 0.90).clamp(0.0, 1.0),
        1.0,
    );
    let pressed = vec4(
        (accent.x * 0.80).clamp(0.0, 1.0),
        (accent.y * 0.80).clamp(0.0, 1.0),
        (accent.z * 0.80).clamp(0.0, 1.0),
        1.0,
    );
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_text.color), fg),
            (ids!(draw_text.color_hover), fg),
            (ids!(draw_text.color_down), fg),
            (ids!(draw_text.color_focus), fg),
            (ids!(draw_bg.color), accent),
            (ids!(draw_bg.color_hover), hover),
            (ids!(draw_bg.color_down), pressed),
            (ids!(draw_bg.color_focus), accent),
            (ids!(draw_bg.border_color), accent),
            (ids!(draw_bg.border_color_hover), hover),
            (ids!(draw_bg.border_color_down), pressed),
            (ids!(draw_bg.border_color_focus), accent),
        ],
        &[(ids!(draw_bg.border_radius), 4.0)],
    );
}

pub(in crate::app) fn apply_destructive_button_palette(cx: &mut Cx, widget: WidgetRef) {
    let bg = Vec4f::from_u32(0xc93b_3bff);
    let hover = Vec4f::from_u32(0xb130_30ff);
    let down = Vec4f::from_u32(0x9626_26ff);
    let fg = Vec4f::from_u32(0xffff_ffff);
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_text.color), fg),
            (ids!(draw_text.color_hover), fg),
            (ids!(draw_text.color_down), fg),
            (ids!(draw_text.color_focus), fg),
            (ids!(draw_bg.color), bg),
            (ids!(draw_bg.color_hover), hover),
            (ids!(draw_bg.color_down), down),
            (ids!(draw_bg.color_focus), bg),
            (ids!(draw_bg.border_color), bg),
            (ids!(draw_bg.border_color_hover), hover),
            (ids!(draw_bg.border_color_down), down),
            (ids!(draw_bg.border_color_focus), bg),
        ],
        &[],
    );
}

pub(in crate::app) fn apply_reader_card_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let soft_border = vec4(palette.border.x, palette.border.y, palette.border.z, 0.50);
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), palette.card),
            (ids!(draw_bg.border_color), soft_border),
        ],
        &[(ids!(draw_bg.border_size), 1.0)],
    );
}

pub(in crate::app) fn apply_quiet_section_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let hairline = vec4(palette.border.x, palette.border.y, palette.border.z, 0.55);
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), palette.surface),
            (ids!(draw_bg.border_color), hairline),
        ],
        &[],
    );
}

pub(in crate::app) fn apply_segmented_container_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    // Quiet Ink & Air: transparent option strip resting on a crisp 1px bottom hairline.
    let clear = vec4(palette.surface.x, palette.surface.y, palette.surface.z, 0.0);
    let hairline = vec4(palette.border.x, palette.border.y, palette.border.z, 0.78);
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), clear),
            (ids!(draw_bg.border_color), hairline),
        ],
        &[],
    );
}

// Flat navigation/entry rows should not inherit the input-field border and fill.
pub(in crate::app) fn apply_flat_entry_background(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let hover = palette.hover;
    let pressed = palette.pressed;
    let clear = vec4(hover.x, hover.y, hover.z, 0.0);
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), clear),
            (ids!(draw_bg.color_hover), hover),
            (ids!(draw_bg.color_down), pressed),
            (ids!(draw_bg.color_focus), clear),
            (ids!(draw_bg.border_color), clear),
            (ids!(draw_bg.border_color_hover), clear),
            (ids!(draw_bg.border_color_down), clear),
            (ids!(draw_bg.border_color_focus), clear),
        ],
        &[],
    );
}

pub(in crate::app) fn reader_toolbar_ink(palette: ReaderScenePalette) -> Vec4f {
    // Calm warm ink between `muted` and `text` so the 7 reader toolbar controls
    // stay legible across all scenes without competing with the title or prose.
    vec4(
        palette.muted.x + (palette.text.x - palette.muted.x) * 0.38,
        palette.muted.y + (palette.text.y - palette.muted.y) * 0.38,
        palette.muted.z + (palette.text.z - palette.muted.z) * 0.38,
        1.0,
    )
}

/// Paper Minimal (Scheme A) borderless toolbar buttons: transparent at rest with
/// a matching-RGB clear color (preventing hover-out gray flashes), soft hover
/// pill, and subtle accent tint when active.
pub(in crate::app) fn apply_reader_toolbar_button_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
    active: bool,
) {
    let hover = palette.hover;
    let pressed = palette.pressed;
    let clear = vec4(hover.x, hover.y, hover.z, 0.0);
    let accent_tint = vec4(palette.accent.x, palette.accent.y, palette.accent.z, 0.14);
    let idle_bg = if active { accent_tint } else { clear };
    let hover_bg = if active {
        accent_tint
    } else if is_touch_platform() {
        clear
    } else {
        hover
    };
    let down_bg = if active {
        vec4(palette.accent.x, palette.accent.y, palette.accent.z, 0.22)
    } else {
        pressed
    };
    let idle_text = if active {
        palette.accent
    } else {
        reader_toolbar_ink(palette)
    };
    let hover_text = if active { palette.accent } else { palette.text };
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), idle_bg),
            (ids!(draw_bg.color_hover), hover_bg),
            (ids!(draw_bg.color_down), down_bg),
            (ids!(draw_bg.color_focus), idle_bg),
            (ids!(draw_bg.border_color), clear),
            (ids!(draw_bg.border_color_hover), clear),
            (ids!(draw_bg.border_color_down), clear),
            (ids!(draw_bg.border_color_focus), clear),
            (ids!(draw_text.color), idle_text),
            (ids!(draw_text.color_hover), hover_text),
            (ids!(draw_text.color_down), hover_text),
            (ids!(draw_text.color_focus), hover_text),
        ],
        &[
            (ids!(draw_bg.border_size), 0.0),
            // Makepad `Sdf2d::box_all` doubles the radius parameter, so 4.0
            // yields an 8px visual rounded square (matching Scheme A) instead
            // of clamping 28px titlebar buttons into a full circle.
            (ids!(draw_bg.border_radius), 4.0),
        ],
    );
}

pub(in crate::app) fn apply_reader_icon_palette(cx: &mut Cx, widget: WidgetRef, color: Vec4f) {
    apply_widget_paint(cx, widget, &[(ids!(draw_icon.color), color)], &[]);
}

pub(in crate::app) fn apply_reader_input_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let text = palette.text;
    let muted = palette.muted;
    let field = palette.field;
    let surface = palette.surface;
    let border = palette.border;
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), field),
            (ids!(draw_bg.color_hover), field),
            (ids!(draw_bg.color_focus), surface),
            (ids!(draw_bg.color_down), field),
            (ids!(draw_bg.color_empty), field),
            (ids!(draw_bg.border_color), border),
            (ids!(draw_bg.border_color_hover), border),
            (ids!(draw_bg.border_color_focus), border),
            (ids!(draw_bg.border_color_down), border),
            (ids!(draw_bg.border_color_empty), border),
            (ids!(draw_text.color), text),
            (ids!(draw_text.color_hover), text),
            (ids!(draw_text.color_focus), text),
            (ids!(draw_text.color_down), text),
            (ids!(draw_text.color_empty), muted),
            (ids!(draw_text.color_empty_hover), muted),
            (ids!(draw_text.color_empty_focus), muted),
        ],
        &[],
    );
}

pub(in crate::app) fn apply_library_control_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let surface = palette.surface;
    let text = palette.text;
    let muted = palette.muted;
    let border = palette.border;
    let accent = palette.accent;
    let hover = if is_touch_platform() {
        surface
    } else {
        palette.hover
    };
    let pressed = palette.pressed;
    // Reserve the accent border strictly for `active` so hover/focus states on
    // touchscreens (where FingerHoverOut never fires) never impersonate an
    // active selection on unselected controls.
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), surface),
            (ids!(draw_bg.color_active), surface),
            (ids!(draw_bg.color_focus), surface),
            (ids!(draw_bg.color_disabled), surface),
            (ids!(draw_bg.color_hover), hover),
            (ids!(draw_bg.color_down), pressed),
            (ids!(draw_bg.border_color), border),
            (ids!(draw_bg.border_color_active), accent),
            (ids!(draw_bg.border_color_2), border),
            (ids!(draw_bg.border_color_hover), border),
            (ids!(draw_bg.border_color_2_hover), border),
            (ids!(draw_bg.border_color_focus), border),
            (ids!(draw_bg.border_color_2_focus), border),
            (ids!(draw_bg.border_color_down), border),
            (ids!(draw_bg.border_color_2_down), border),
            (ids!(draw_bg.border_color_disabled), border),
            (ids!(draw_bg.border_color_2_disabled), border),
            (ids!(draw_bg.arrow_color), text),
            (ids!(draw_bg.arrow_color_hover), text),
            (ids!(draw_bg.arrow_color_focus), text),
            (ids!(draw_bg.arrow_color_down), text),
            (ids!(draw_bg.arrow_color_disabled), muted),
            (ids!(draw_text.color), text),
            (ids!(draw_text.color_active), accent),
            (ids!(draw_text.color_hover), text),
            (ids!(draw_text.color_focus), text),
            (ids!(draw_text.color_down), text),
            (ids!(draw_text.color_disabled), muted),
        ],
        &[(ids!(draw_bg.border_radius), 3.5)],
    );
}

pub(in crate::app) fn apply_radio_tab_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let surface = palette.surface;
    let text = reader_toolbar_ink(palette);
    let hover_text = palette.text;
    let muted = palette.muted;
    let border = palette.border;
    let accent = palette.accent;
    let clear = vec4(surface.x, surface.y, surface.z, 0.0);
    let soft_border = vec4(border.x, border.y, border.z, 0.55);
    let hover = if is_touch_platform() {
        surface
    } else {
        palette.hover
    };
    let pressed = palette.pressed;
    // Quiet Ink & Air: borderless pill with a soft accent wash when active,
    // resting on the strip's bottom hairline without any enclosing stroke.
    let active_fill = vec4(
        surface.x + (accent.x - surface.x) * 0.13,
        surface.y + (accent.y - surface.y) * 0.13,
        surface.z + (accent.z - surface.z) * 0.13,
        1.0,
    );
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), surface),
            (ids!(draw_bg.color_active), active_fill),
            (ids!(draw_bg.color_focus), surface),
            (ids!(draw_bg.color_disabled), surface),
            (ids!(draw_bg.color_hover), hover),
            (ids!(draw_bg.color_down), pressed),
            (ids!(draw_bg.border_color), clear),
            (ids!(draw_bg.border_color_active), accent),
            (ids!(draw_bg.border_color_hover), soft_border),
            (ids!(draw_bg.border_color_focus), clear),
            (ids!(draw_bg.border_color_down), soft_border),
            (ids!(draw_bg.border_color_disabled), clear),
            (ids!(draw_text.color), text),
            (ids!(draw_text.color_active), accent),
            (ids!(draw_text.color_hover), hover_text),
            (ids!(draw_text.color_focus), text),
            (ids!(draw_text.color_down), hover_text),
            (ids!(draw_text.color_disabled), muted),
        ],
        &[
            (ids!(draw_bg.border_size), 0.0),
            (ids!(draw_bg.border_radius), 3.5),
        ],
    );
}

pub(in crate::app) fn apply_slider_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    palette: ReaderScenePalette,
) {
    let track = vec4(palette.border.x, palette.border.y, palette.border.z, 0.90);
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), track),
            (ids!(draw_bg.val_color), palette.accent),
            (ids!(draw_bg.handle_color), palette.accent),
        ],
        &[],
    );
}

pub(in crate::app) fn apply_reader_surface_palette(
    cx: &mut Cx,
    widget: WidgetRef,
    color: Vec4f,
    border: Vec4f,
) {
    apply_widget_paint(
        cx,
        widget,
        &[
            (ids!(draw_bg.color), color),
            (ids!(draw_bg.border_color), border),
        ],
        &[],
    );
}

pub(in crate::app) fn apply_reader_label_palette(cx: &mut Cx, widget: WidgetRef, color: Vec4f) {
    apply_widget_paint(cx, widget, &[(ids!(draw_text.color), color)], &[]);
}

// DropDown caches its detached popup by template identity. Reuse templates
// by scene and item geometry so reopening never retains an old palette,
// mixes font/column menu layouts, or creates unbounded popup instances.
#[derive(Clone, Default)]
pub(in crate::app) struct ReaderDropdownPopupPalettes(
    Rc<RefCell<HashMap<Vec<u32>, ScriptObjectRef>>>,
);

pub(in crate::app) fn apply_reader_dropdown_popup_palette(
    cx: &mut Cx,
    mut widget: WidgetRef,
    palette: ReaderScenePalette,
    width: f64,
    item_height: f64,
    item_padding: Inset,
) {
    if widget.is_empty() {
        return;
    }
    let ReaderScenePalette {
        surface,
        text,
        field,
        border,
        accent,
        hover,
        ..
    } = palette;
    let mut key = [surface, text, field, border, accent, hover]
        .into_iter()
        .flat_map(|c| [c.x.to_bits(), c.y.to_bits(), c.z.to_bits(), c.w.to_bits()])
        .collect::<Vec<_>>();
    key.extend(
        [
            width as f32,
            item_height as f32,
            item_padding.left as f32,
            item_padding.right as f32,
            item_padding.top as f32,
            item_padding.bottom as f32,
        ]
        .map(f32::to_bits),
    );
    let cache = cx.global::<ReaderDropdownPopupPalettes>().0.clone();
    let cached = cache.borrow().get(&key).cloned();
    let template = if let Some(template) = cached {
        template
    } else {
        let value = script_eval!(cx, {
            mod.widgets.PopupMenuFlat{
                width: #(width)
                draw_bg +: {color: #(surface) border_color: #(border)}
                menu_item: mod.widgets.PopupMenuItem{
                    height: #(item_height)
                    padding: #(item_padding)
                    draw_bg +: {
                        color: #(surface) color_hover: #(hover) color_active: #(field)
                        mark_color_active: #(accent)
                    }
                    draw_text +: {color: #(text) color_hover: #(text) color_active: #(text)}
                }
            }
        });
        let Some(object) = value.as_object() else {
            return;
        };
        let template = cx.with_vm(|vm| vm.bx.heap.new_object_ref(object));
        cache.borrow_mut().insert(key, template.clone());
        template
    };
    cx.with_vm(|vm| {
        let packet = vm.bx.heap.new_object();
        vm.bx
            .heap
            .set_value_def(packet, id!(popup_menu).into(), template.as_object().into());
        widget.script_apply(vm, &Apply::Animate, &mut Scope::empty(), packet.into());
    });
}

/// Registers ReadWise theme fonts and scene color tokens into the Splash VM.
pub(in crate::app) fn register_theme_mod(vm: &mut ScriptVm) {
    makepad_widgets::theme_mod(vm);
    script_eval!(vm, {
        use mod.text.*
        use mod.res.*
        // Share a single CJK fallback font across weights and omit NotoColorEmoji
        // (~29 MiB raw saved in mobile packages) while keeping genuine Latin weights.
        let font_regular = TextStyle{
            font_family: FontFamily{
                latin := FontMember{res: crate_resource("makepad_widgets:resources/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
                chinese := FontMember{res: crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf") asc: 0.0 desc: 0.0}
            }
            line_spacing: 1.2
        }
        let font_bold = TextStyle{
            font_family: FontFamily{
                latin := FontMember{res: crate_resource("makepad_widgets:resources/IBMPlexSans-SemiBold.ttf") asc: -0.1 desc: 0.0}
                chinese := FontMember{res: crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf") asc: 0.0 desc: 0.0}
            }
            line_spacing: 1.2
        }
        let font_italic = TextStyle{
            font_family: FontFamily{
                latin := FontMember{res: crate_resource("makepad_widgets:resources/IBMPlexSans-Italic.ttf") asc: -0.1 desc: 0.0}
                chinese := FontMember{res: crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf") asc: 0.0 desc: 0.0}
            }
            line_spacing: 1.2
        }
        let font_bold_italic = TextStyle{
            font_family: FontFamily{
                latin := FontMember{res: crate_resource("makepad_widgets:resources/IBMPlexSans-BoldItalic.ttf") asc: -0.1 desc: 0.0}
                chinese := FontMember{res: crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf") asc: 0.0 desc: 0.0}
            }
            line_spacing: 1.2
        }
        mod.themes.dark = mod.themes.dark{
            font_label: font_regular
            font_regular: font_regular
            font_bold: font_bold
            font_italic: font_italic
            font_bold_italic: font_bold_italic
            color_chart_grid: #xFFFFFF18
            color_chart_reading: #x62B6FF
            color_chart_vocab: #x7FB2A6
        }
        mod.themes.light = mod.themes.light{
            font_label: font_regular
            font_regular: font_regular
            font_bold: font_bold
            font_italic: font_italic
            font_bold_italic: font_bold_italic
            color_chart_grid: #x00000018
            color_chart_reading: #x236EAD
            color_chart_vocab: #x397F70
        }
    });
    let palette = current_scene_palette();
    let surface = palette.surface;
    let text = palette.text;
    let field = palette.field;
    let border = palette.border;
    let muted = palette.muted;
    let accent = palette.accent;
    let hover = palette.hover;
    let pressed = palette.pressed;
    let uses_dark_controls = current_scene_is_dark();
    let chart_vocab = if uses_dark_controls {
        Vec4f::from_u32(0x7fb2_a6ff)
    } else {
        Vec4f::from_u32(0x397f_70ff)
    };

    script_eval!(vm, {
        mod.readwise_theme_dark = mod.themes.dark{}
        mod.readwise_theme_light = mod.themes.light{}
    });
    if uses_dark_controls {
        script_eval!(vm, {
            mod.readwise_theme_scene = mod.readwise_theme_dark{}
        });
    } else {
        script_eval!(vm, {
            mod.readwise_theme_scene = mod.readwise_theme_light{}
        });
    }
    script_eval!(vm, {
        // 阅读背景是整个应用场景的单一颜色来源。这里覆盖组件模板实际
        // 消费的启动 token；运行时换色与重载恢复由阅读场景投影负责。
        // ScriptReapply 只重放已有模板，不会重新执行本函数。
        mod.readwise_theme_scene = mod.readwise_theme_scene{
            color_bg_app: #(surface)
            color_fg_app: #(surface)
            color_app_caption_bar: #(surface)
            color_bg_container: #(surface)
            color_bg_even: #(surface)
            color_bg_odd: #(surface)
            color_bg_highlight: #(hover)
            color_bg_unfocussed: #(hover)
            color_bg_highlight_inline: #(field)
            color_highlight: #(accent)

            color_text: #(text)
            color_text_val: #(muted)
            color_text_hl: #(text)
            color_text_hover: #(text)
            color_text_focus: #(text)
            color_text_down: #(text)
            color_text_disabled: #(muted)
            color_text_placeholder: #(muted)
            color_text_placeholder_hover: #(muted)
            color_text_meta: #(muted)
            color_text_cursor: #(accent)

            color_label_inner: #(text)
            color_label_inner_down: #(text)
            color_label_inner_drag: #(text)
            color_label_inner_hover: #(text)
            color_label_inner_focus: #(text)
            color_label_inner_active: #(text)
            color_label_inner_inactive: #(muted)
            color_label_inner_disabled: #(muted)
            color_label_outer: #(text)
            color_label_outer_off: #(muted)
            color_label_outer_down: #(text)
            color_label_outer_drag: #(text)
            color_label_outer_hover: #(text)
            color_label_outer_focus: #(text)
            color_label_outer_active: #(text)
            color_label_outer_active_focus: #(text)
            color_label_outer_disabled: #(muted)

            color_bevel: #(border)
            color_bevel_hover: #(border)
            color_bevel_focus: #(accent)
            color_bevel_active: #(border)
            color_bevel_empty: #(border)
            color_bevel_down: #(border)
            color_bevel_drag: #(border)
            color_bevel_disabled: #(border)
            color_bevel_inset_1: #(border)
            color_bevel_inset_1_hover: #(border)
            color_bevel_inset_1_focus: #(accent)
            color_bevel_inset_1_active: #(border)
            color_bevel_inset_1_empty: #(border)
            color_bevel_inset_1_down: #(border)
            color_bevel_inset_1_drag: #(border)
            color_bevel_inset_1_disabled: #(border)
            color_bevel_inset_2: #(border)
            color_bevel_inset_2_hover: #(border)
            color_bevel_inset_2_focus: #(accent)
            color_bevel_inset_2_active: #(border)
            color_bevel_inset_2_empty: #(border)
            color_bevel_inset_2_down: #(border)
            color_bevel_inset_2_drag: #(border)
            color_bevel_inset_2_disabled: #(border)
            color_bevel_outset_1: #(border)
            color_bevel_outset_1_hover: #(border)
            color_bevel_outset_1_focus: #(accent)
            color_bevel_outset_1_active: #(border)
            color_bevel_outset_1_down: #(border)
            color_bevel_outset_1_drag: #(border)
            color_bevel_outset_1_disabled: #(border)
            color_bevel_outset_2: #(border)
            color_bevel_outset_2_hover: #(border)
            color_bevel_outset_2_focus: #(accent)
            color_bevel_outset_2_active: #(border)
            color_bevel_outset_2_down: #(border)
            color_bevel_outset_2_drag: #(border)
            color_bevel_outset_2_disabled: #(border)

            color_inset: #(surface)
            color_inset_hover: #(surface)
            color_inset_down: #(pressed)
            color_inset_active: #(field)
            color_inset_focus: #(surface)
            color_inset_drag: #(surface)
            color_inset_disabled: #(surface)
            color_inset_empty: #(surface)
            color_inset_1: #(surface)
            color_inset_1_hover: #(surface)
            color_inset_1_down: #(pressed)
            color_inset_1_active: #(field)
            color_inset_1_focus: #(surface)
            color_inset_1_drag: #(surface)
            color_inset_1_disabled: #(surface)
            color_inset_1_empty: #(surface)
            color_inset_2: #(surface)
            color_inset_2_hover: #(surface)
            color_inset_2_down: #(pressed)
            color_inset_2_active: #(field)
            color_inset_2_focus: #(surface)
            color_inset_2_drag: #(surface)
            color_inset_2_disabled: #(surface)
            color_inset_2_empty: #(surface)

            color_outset: #(surface)
            color_outset_hover: #(hover)
            color_outset_down: #(pressed)
            color_outset_active: #(surface)
            color_outset_focus: #(surface)
            color_outset_drag: #(hover)
            color_outset_disabled: #(surface)
            color_outset_inactive: #(surface)
            color_outset_1: #(surface)
            color_outset_1_hover: #(hover)
            color_outset_1_down: #(pressed)
            color_outset_1_active: #(surface)
            color_outset_1_focus: #(surface)
            color_outset_1_drag: #(hover)
            color_outset_1_disabled: #(surface)
            color_outset_2: #(surface)
            color_outset_2_hover: #(hover)
            color_outset_2_down: #(pressed)
            color_outset_2_active: #(surface)
            color_outset_2_focus: #(surface)
            color_outset_2_drag: #(hover)
            color_outset_2_disabled: #(surface)

            color_icon: #(muted)
            color_icon_inactive: #(muted)
            color_icon_active: #(text)
            color_icon_disabled: #(muted)
            color_mark: #(accent)
            color_mark_empty: #(field)
            color_mark_off: #(muted)
            color_mark_hover: #(accent)
            color_mark_active: #(accent)
            color_mark_active_hover: #(accent)
            color_mark_focus: #(accent)
            color_mark_down: #(accent)
            color_mark_disabled: #(muted)
            color_selection: #(hover)
            color_selection_hover: #(hover)
            color_selection_down: #(pressed)
            color_selection_focus: #(pressed)

            color_chart_grid: #(border)
            color_chart_reading: #(accent)
            color_chart_vocab: #(chart_vocab)
        }
        mod.theme = mod.readwise_theme_scene
    });
}

#[cfg(test)]
mod reader_scene_palette_tests {
    use super::*;

    #[test]
    fn centered_search_excerpt_keeps_late_matches_visible() {
        let plain = format!("{} targetword {}", "alpha ".repeat(40), "omega ".repeat(20));
        let excerpt = centered_search_excerpt(&plain, "targetword", 120);
        assert!(excerpt.contains("targetword"), "{excerpt}");
        assert!(excerpt.starts_with('…'), "{excerpt}");
    }

    #[test]
    fn reader_paged_tap_zones_divide_left_center_and_right() {
        let rect = Rect {
            pos: dvec2(10.0, 20.0),
            size: dvec2(400.0, 700.0),
        };
        assert_eq!(reader_paged_tap_turn(rect, dvec2(50.0, 200.0)), Some(false));
        assert_eq!(reader_paged_tap_turn(rect, dvec2(210.0, 200.0)), None);
        assert_eq!(reader_paged_tap_turn(rect, dvec2(380.0, 200.0)), Some(true));
    }

    #[test]
    fn scene_surface_and_text_share_the_canonical_reader_palette() {
        for theme in [ReaderTheme::Dark, ReaderTheme::Light] {
            for background in [
                ReaderBackground::FollowTheme,
                ReaderBackground::Paper,
                ReaderBackground::Sepia,
                ReaderBackground::Sage,
                ReaderBackground::Blush,
                ReaderBackground::Stone,
                ReaderBackground::Night,
            ] {
                let (surface, text) = reader_palette(background, theme);
                let scene = reader_scene_palette(background, theme);
                assert_eq!(scene.surface, surface);
                assert_eq!(scene.text, text);
            }
        }
    }

    #[test]
    fn floating_field_surface_is_distinct_from_reader_page() {
        for theme in [ReaderTheme::Dark, ReaderTheme::Light] {
            for background in [
                ReaderBackground::FollowTheme,
                ReaderBackground::Paper,
                ReaderBackground::Sepia,
                ReaderBackground::Sage,
                ReaderBackground::Blush,
                ReaderBackground::Stone,
                ReaderBackground::Night,
            ] {
                let scene = reader_scene_palette(background, theme);
                assert_ne!(scene.field, scene.surface);
                assert_ne!(scene.border, scene.surface);
            }
        }
    }

    #[test]
    fn sepia_and_snow_match_the_reference_and_share_scene_paints() {
        for theme in [ReaderTheme::Dark, ReaderTheme::Light] {
            for (background, surface, text, accent) in [
                (
                    ReaderBackground::Sepia,
                    0xf1e6_cfff,
                    0x3327_1bff,
                    0x9a48_2eff,
                ),
                (
                    ReaderBackground::Stone,
                    0xefef_edff,
                    0x1f22_24ff,
                    0x4555_66ff,
                ),
                (
                    ReaderBackground::Snow,
                    0xffffff_ff,
                    0x1415_18ff,
                    0x9c50_39ff,
                ),
            ] {
                let expected = (Vec4f::from_u32(surface), Vec4f::from_u32(text));
                assert_eq!(reader_palette(background, theme), expected);
                let scene = reader_scene_palette(background, theme);
                assert_eq!((scene.surface, scene.text), expected);
                assert_ne!(scene.card, scene.surface);
                assert_ne!(scene.field, scene.surface);
                assert_eq!(scene.accent, Vec4f::from_u32(accent));
            }
        }
    }

    #[test]
    fn every_page_uses_the_same_scene_palette() {
        let expected = reader_palette(ReaderBackground::Sepia, ReaderTheme::Dark).0;
        for page in [
            AppPage::Library,
            AppPage::Reader,
            AppPage::Chat,
            AppPage::Skills,
            AppPage::Vocab,
            AppPage::Statistics,
            AppPage::Settings,
            AppPage::ReadingHome,
            AppPage::Profile,
            AppPage::Notes,
        ] {
            assert_eq!(
                navigation_palette_for_page(page, ReaderBackground::Sepia, ReaderTheme::Dark)
                    .surface,
                expected
            );
        }
    }

    #[test]
    fn radio_tabs_reserve_accent_border_for_active_and_mix_active_after_hover() {
        // Every selectable radio tab across Settings, Library, and Vocabulary
        // must use AppRadioTab rather than raw RadioButtonTabFlat.
        for (name, source) in [
            ("page_settings.rs", include_str!("ui/page_settings.rs")),
            ("pages_library.rs", include_str!("ui/pages_library.rs")),
            ("pages_study.rs", include_str!("ui/pages_study.rs")),
        ] {
            assert!(
                !source.contains("RadioButtonTabFlat"),
                "{name} must use mod.widgets.AppRadioTab instead of raw RadioButtonTabFlat"
            );
            assert!(
                source.contains("mod.widgets.AppRadioTab"),
                "{name} should reference mod.widgets.AppRadioTab"
            );
        }

        // AppRadioTab must mix `active` AFTER `hover` and `down` in both
        // draw_bg and draw_text so touch-retained hover never overrides active.
        let templates = include_str!("ui/templates.rs");
        let app_radio = templates
            .split("mod.widgets.AppRadioTab = RadioButtonTabFlat{")
            .nth(1)
            .unwrap();
        let draw_bg = app_radio.split("draw_text +:").next().unwrap();
        let draw_text = app_radio.split("draw_text +:").nth(1).unwrap();
        assert!(
            draw_bg
                .find(".mix(self.border_color_hover, self.hover)")
                .unwrap()
                < draw_bg
                    .find(".mix(self.border_color_active, self.active)")
                    .unwrap()
        );
        assert!(
            draw_text
                .find(".mix(self.color_hover, self.hover)")
                .unwrap()
                < draw_text
                    .find(".mix(self.color_active, self.active)")
                    .unwrap()
        );

        // Hover/focus borders must never use `accent` (which mimics active).
        let palette_src = include_str!("palette.rs");
        let control_fn = palette_src
            .split("pub(in crate::app) fn apply_library_control_palette(")
            .nth(1)
            .unwrap()
            .split("pub(in crate::app) fn apply_reader_surface_palette(")
            .next()
            .unwrap();
        for forbidden in [
            "(ids!(draw_bg.border_color_hover), accent)",
            "(ids!(draw_bg.border_color_focus), accent)",
            "(ids!(draw_bg.border_color_down), accent)",
        ] {
            assert!(
                !control_fn.contains(forbidden),
                "control palette must not paint hover/focus/down with accent: {forbidden}"
            );
        }
        assert!(control_fn.contains("(ids!(draw_bg.border_color_active), accent)"));
    }
}
