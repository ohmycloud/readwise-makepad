//! Curated Chinese traditional color themes (`zhongguose.com` inspired) and
//! user-created custom theme definitions, color parsing, and luminance helpers.

use crate::settings::ReaderBackground;
use serde::{Deserialize, Serialize};

/// A complete, self-contained reading & UI color theme.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorTheme {
    pub id: String,
    pub name: String,
    pub name_en: String,
    pub pinyin: String,
    pub builtin: bool,
    pub favorite: bool,
    pub dark: bool,
    /// Primary paper / canvas background (`#RRGGBB`).
    pub surface: String,
    /// Primary reading ink (`#RRGGBB`).
    pub text: String,
    /// Brand / active accent (`#RRGGBB`).
    pub accent: String,
    /// Vocabulary gloss text ink (`#RRGGBB`).
    pub gloss: String,
    /// Optional vocabulary gloss background wash (`#RRGGBB`, empty = transparent/none).
    #[serde(default)]
    pub gloss_bg: String,
    /// Optional annotated word ink override (`#RRGGBB`, empty = follow body `text`).
    #[serde(default)]
    pub word_color: String,
    /// Highlight marker fill color (`#RRGGBB`, rendered translucent).
    pub highlight: String,
    /// Selection tint color (`#RRGGBB`, rendered translucent).
    pub selection: String,
    /// Optional explicit overrides for built-in themes; derived automatically when `None`.
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub border: Option<String>,
    #[serde(default)]
    pub muted: Option<String>,
}

/// Semantic color slot in the Theme Customizer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeColorSlot {
    Surface,
    Text,
    Accent,
    Gloss,
    GlossBg,
    WordColor,
    Highlight,
    Selection,
}

pub const SURFACE_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("素宣", "Rice Paper", "#F7F4EA"),
    ("凝脂", "Porcelain", "#FAF8F4"),
    ("缃叶", "Sepia Leaf", "#F1E6CF"),
    ("缥碧", "Pale Jade", "#E7EFE3"),
    ("粉杏", "Blush Apricot", "#F7EFEA"),
    ("月白", "Moon White", "#EEF3F7"),
    ("素缟", "Stone Silk", "#EFEFED"),
    ("藕荷", "Lotus Mist", "#F2EFF5"),
    ("天水", "Celadon", "#E6F0EC"),
    ("秋香", "Autumn Tea", "#F3EFE0"),
    ("黛蓝", "Night Indigo", "#1C252F"),
    ("端砚", "Inkstone", "#22211E"),
];

pub const TEXT_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("焦墨", "Warm Ink", "#2B2925"),
    ("松烟", "Pine Soot", "#1F2224"),
    ("栗壳", "Chestnut", "#33271B"),
    ("苍墨", "Forest Ink", "#27342B"),
    ("绛褐", "Warm Umber", "#332524"),
    ("玄青", "Deep Slate", "#1E2B38"),
    ("乌梅", "Plum Ink", "#2D2534"),
    ("墨玉", "Jade Ink", "#1F2F2E"),
    ("铁灰", "Iron Gray", "#3C4043"),
    ("漆黑", "Lacquer", "#141518"),
    ("宣白", "Night Cream", "#D8D4CA"),
    ("霜色", "Night Frost", "#CBD6E2"),
];

pub const ACCENT_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("赭石", "Ochre", "#9C5039"),
    ("胭脂", "Rouge", "#A34B54"),
    ("苍绿", "Pine Moss", "#386C52"),
    ("花青", "Indigo", "#2F5E8E"),
    ("铜绿", "Verdigris", "#2D6F72"),
    ("雪青", "Wisteria", "#6D4E85"),
    ("赤金", "Warm Gold", "#8E6828"),
    ("铁蓝", "Slate Blue", "#455566"),
    ("朱砂", "Cinnabar", "#B84233"),
    ("黛紫", "Dusk Plum", "#5C4B73"),
    ("琥珀", "Amber", "#B06A2B"),
    ("缃金", "Night Gold", "#D6B17D"),
];

pub const GLOSS_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("竹青", "Bamboo", "#4E7E74"),
    ("翠微", "Jade Mist", "#3B7A62"),
    ("晴岚", "Azure Mist", "#3F6E94"),
    ("丁香", "Lilac", "#7A5B8E"),
    ("檀褐", "Sandalwood", "#8C5D4A"),
    ("苔绿", "Moss", "#567A52"),
    ("藕灰", "Lotus Ash", "#7B6B73"),
    ("青灰", "Celadon Ash", "#576F78"),
    ("梅染", "Plum Dye", "#9B5962"),
    ("姜黄", "Ginger", "#8E7234"),
    ("碧玉", "Night Jade", "#6BB3A8"),
    ("浅蓝", "Night Sky", "#7BAAD4"),
];

pub const GLOSS_BG_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("淡鹅", "Cream", "#F4E6B8"),
    ("浅青", "Mint", "#D8ECE4"),
    ("雾蓝", "Mist Blue", "#D8E8F4"),
    ("杏云", "Apricot", "#F4DFDC"),
    ("藕丝", "Soft Lilac", "#E8E0F0"),
    ("嫩芽", "Spring Bud", "#DFECCF"),
    ("宣灰", "Paper Gray", "#E5E4DF"),
    ("浅琥", "Soft Amber", "#F2DFC6"),
    ("冰青", "Ice Teal", "#D5ECEB"),
    ("梅粉", "Blossom", "#F3DCE4"),
    ("夜蓝", "Night Blue", "#324A60"),
    ("夜绿", "Night Pine", "#2E4D45"),
];

pub const WORD_COLOR_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("墨青", "Deep Teal", "#2E665E"),
    ("靛青", "Deep Indigo", "#2B5682"),
    ("绛红", "Deep Rouge", "#8F3D46"),
    ("赭棕", "Ochre Ink", "#8C4B32"),
    ("紫檀", "Rosewood", "#5F4378"),
    ("松绿", "Deep Pine", "#2F6147"),
    ("铁青", "Slate Teal", "#3D5266"),
    ("焦茶", "Dark Tea", "#6E4F33"),
    ("黛墨", "Ink Black", "#2B2925"),
    ("铜青", "Bronze Teal", "#286168"),
    ("玉青", "Night Jade", "#85C4B6"),
    ("浅金", "Night Gold", "#DFBE82"),
];

pub const HIGHLIGHT_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("藤黄", "Gamboge", "#E8C96A"),
    ("鹅黄", "Gosling", "#F2D874"),
    ("嫩柳", "Willow", "#94CC8E"),
    ("晴山", "Clear Sky", "#8BBBE8"),
    ("海棠", "Begonia", "#EBA3B8"),
    ("杏橙", "Apricot", "#EDB07A"),
    ("淡紫", "Wisteria", "#C4A8E0"),
    ("碧青", "Aqua", "#7EC8BE"),
    ("珊瑚", "Coral", "#F09E8C"),
    ("苔青", "Olive", "#B8CC82"),
    ("暗金", "Night Gold", "#9E824D"),
    ("幽蓝", "Night Blue", "#4B749F"),
];

pub const SELECTION_SWATCHES: &[(&str, &str, &str); 12] = &[
    ("苔绿", "Moss", "#457252"),
    ("花青", "Indigo", "#3E72A8"),
    ("赭红", "Ochre", "#B05A42"),
    ("胭脂", "Rouge", "#B85C68"),
    ("铜绿", "Verdigris", "#367C7A"),
    ("雪青", "Wisteria", "#7D619B"),
    ("琥珀", "Amber", "#C48A3E"),
    ("墨灰", "Graphite", "#5E646B"),
    ("晴蓝", "Sky Blue", "#5591C4"),
    ("豆绿", "Pea Green", "#6D945E"),
    ("雾蓝", "Night Mist", "#6A9BC3"),
    ("暖金", "Night Gold", "#D6B17D"),
];

/// Returns 12 curated Chinese traditional swatches tailored to a specific color slot.
pub fn swatches_for_slot(slot: ThemeColorSlot) -> &'static [(&'static str, &'static str, &'static str); 12] {
    match slot {
        ThemeColorSlot::Surface => SURFACE_SWATCHES,
        ThemeColorSlot::Text => TEXT_SWATCHES,
        ThemeColorSlot::Accent => ACCENT_SWATCHES,
        ThemeColorSlot::Gloss => GLOSS_SWATCHES,
        ThemeColorSlot::GlossBg => GLOSS_BG_SWATCHES,
        ThemeColorSlot::WordColor => WORD_COLOR_SWATCHES,
        ThemeColorSlot::Highlight => HIGHLIGHT_SWATCHES,
        ThemeColorSlot::Selection => SELECTION_SWATCHES,
    }
}

/// Curated Chinese traditional color swatches for the built-in customizer picker.
/// Each tuple is `(chinese_name, english_name, hex)`.
pub const CHINESE_SWATCH_PALETTE: &[(&str, &str, &str)] = &[
    // Papers & light washes (8)
    ("素宣", "Rice Paper", "#F7F4EA"),
    ("缃叶", "Sepia Leaf", "#F1E6CF"),
    ("缥碧", "Pale Jade", "#E7EFE3"),
    ("粉杏", "Blush Apricot", "#F7EFEA"),
    ("月白", "Moon White", "#EEF3F7"),
    ("素缟", "Stone Silk", "#EFEFED"),
    ("藕荷", "Lotus Mist", "#F2EFF5"),
    ("秋香", "Autumn Gold", "#F3EFE0"),
    // Editorial inks & accents (8)
    ("赭石", "Ochre", "#9C5039"),
    ("胭脂", "Rouge", "#A34B54"),
    ("苍绿", "Pine Moss", "#386C52"),
    ("花青", "Indigo", "#2F5E8E"),
    ("雪青", "Wisteria", "#6D4E85"),
    ("铜绿", "Verdigris", "#2D6F72"),
    ("赤金", "Warm Gold", "#8E6828"),
    ("铁蓝", "Slate Ink", "#455566"),
    // Glosses, highlights & deep night inks (8)
    ("竹青", "Bamboo Teal", "#4E7E74"),
    ("藤黄", "Gamboge", "#E8C96A"),
    ("嫩柳", "Willow", "#8CBF8A"),
    ("晴山", "Sky Blue", "#83B2DC"),
    ("海棠", "Begonia", "#E39AA8"),
    ("焦墨", "Charcoal Ink", "#2B2925"),
    ("黛蓝", "Midnight Blue", "#1D2630"),
    ("端砚", "Inkstone", "#22211F"),
];

impl ColorTheme {
    /// Returns the 12 curated Chinese traditional color themes (10 light + 2 dark).
    pub fn builtin_themes() -> Vec<Self> {
        vec![
            Self {
                id: "yuzan".into(),
                name: "玉簪 · 宣纸".into(),
                name_en: "Yuzan Paper".into(),
                pinyin: "Yù Zān · 素宣".into(),
                builtin: true,
                favorite: true,
                dark: false,
                surface: "#F7F4EA".into(),
                text: "#2B2925".into(),
                accent: "#9C5039".into(),
                gloss: "#4E7E74".into(),
                highlight: "#E8C96A".into(),
                selection: "#457252".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#FFFDF8".into()),
                field: Some("#EEE8DA".into()),
                border: Some("#D8D0C0".into()),
                muted: Some("#766F64".into()),
            },
            Self {
                id: "xiangye".into(),
                name: "缃叶 · 秘笈".into(),
                name_en: "Xiangye Sepia".into(),
                pinyin: "Xiāng Yè · 古籍".into(),
                builtin: true,
                favorite: true,
                dark: false,
                surface: "#F1E6CF".into(),
                text: "#33271B".into(),
                accent: "#9A482E".into(),
                gloss: "#4B7A6B".into(),
                highlight: "#E3B962".into(),
                selection: "#9A482E".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#F8F0DF".into()),
                field: Some("#E4D5B7".into()),
                border: Some("#CDBEA3".into()),
                muted: Some("#826E55".into()),
            },
            Self {
                id: "piaobi".into(),
                name: "缥碧 · 竹林".into(),
                name_en: "Piaobi Sage".into(),
                pinyin: "Piǎo Bì · 竹宣".into(),
                builtin: true,
                favorite: true,
                dark: false,
                surface: "#E7EFE3".into(),
                text: "#27342B".into(),
                accent: "#386C52".into(),
                gloss: "#3B6E5C".into(),
                highlight: "#97C68E".into(),
                selection: "#386C52".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#F2F7EF".into()),
                field: Some("#D5E1D0".into()),
                border: Some("#BECDB8".into()),
                muted: Some("#5E7064".into()),
            },
            Self {
                id: "taoyao".into(),
                name: "桃夭 · 杏笺".into(),
                name_en: "Taoyao Blush".into(),
                pinyin: "Táo Yāo · 杏粉".into(),
                builtin: true,
                favorite: true,
                dark: false,
                surface: "#F7EFEA".into(),
                text: "#332524".into(),
                accent: "#A34B54".into(),
                gloss: "#4E7A72".into(),
                highlight: "#E6A79C".into(),
                selection: "#A34B54".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#FDF9F6".into()),
                field: Some("#EFE3DC".into()),
                border: Some("#E0D0C8".into()),
                muted: Some("#7B6865".into()),
            },
            Self {
                id: "yuebai".into(),
                name: "月白 · 晴窗".into(),
                name_en: "Yuebai Mist".into(),
                pinyin: "Yuè Bái · 雾蓝".into(),
                builtin: true,
                favorite: false,
                dark: false,
                surface: "#EEF3F7".into(),
                text: "#22303C".into(),
                accent: "#2F5E8E".into(),
                gloss: "#3D7588".into(),
                highlight: "#8BBCE0".into(),
                selection: "#2F5E8E".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#F7FAFC".into()),
                field: Some("#DEE7EF".into()),
                border: Some("#CBD6E0".into()),
                muted: Some("#5E6E7C".into()),
            },
            Self {
                id: "sugao".into(),
                name: "素缟 · 墨屏".into(),
                name_en: "Sugao Stone".into(),
                pinyin: "Sù Gǎo · 素灰".into(),
                builtin: true,
                favorite: true,
                dark: false,
                surface: "#EFEFED".into(),
                text: "#1F2224".into(),
                accent: "#455566".into(),
                gloss: "#4C6E6A".into(),
                highlight: "#DDD084".into(),
                selection: "#455566".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#F8F8F7".into()),
                field: Some("#E4E5E3".into()),
                border: Some("#D4D5D2".into()),
                muted: Some("#666B70".into()),
            },
            Self {
                id: "ouhe".into(),
                name: "藕荷 · 烟霞".into(),
                name_en: "Ouhe Lavender".into(),
                pinyin: "Ǒu Hé · 烟紫".into(),
                builtin: true,
                favorite: false,
                dark: false,
                surface: "#F2EFF5".into(),
                text: "#2C2534".into(),
                accent: "#6D4E85".into(),
                gloss: "#4E7878".into(),
                highlight: "#C5AED9".into(),
                selection: "#6D4E85".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#FAF8FC".into()),
                field: Some("#E5E0EC".into()),
                border: Some("#D6CEE0".into()),
                muted: Some("#6D647B".into()),
            },
            Self {
                id: "tianshui".into(),
                name: "天水 · 江南".into(),
                name_en: "Tianshui Teal".into(),
                pinyin: "Tiān Shuǐ · 烟雨".into(),
                builtin: true,
                favorite: false,
                dark: false,
                surface: "#EAF2F0".into(),
                text: "#203233".into(),
                accent: "#2D6F72".into(),
                gloss: "#9A5F40".into(),
                highlight: "#8EC6BA".into(),
                selection: "#2D6F72".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#F4FAF8".into()),
                field: Some("#D9E7E4".into()),
                border: Some("#C2D6D2".into()),
                muted: Some("#577070".into()),
            },
            Self {
                id: "qiuxiang".into(),
                name: "秋香 · 银杏".into(),
                name_en: "Qiuxiang Ginkgo".into(),
                pinyin: "Qiū Xiāng · 秋笺".into(),
                builtin: true,
                favorite: false,
                dark: false,
                surface: "#F3EFE0".into(),
                text: "#322D21".into(),
                accent: "#8E6828".into(),
                gloss: "#4B7566".into(),
                highlight: "#E5CB73".into(),
                selection: "#8E6828".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#FAF7EC".into()),
                field: Some("#E6E0CB".into()),
                border: Some("#D8D0B6".into()),
                muted: Some("#7B7259".into()),
            },
            Self {
                id: "ningzhi".into(),
                name: "凝脂 · 澄心".into(),
                name_en: "Ningzhi Ivory".into(),
                pinyin: "Níng Zhī · 素白".into(),
                builtin: true,
                favorite: false,
                dark: false,
                surface: "#FCFBF7".into(),
                text: "#1E1D1B".into(),
                accent: "#9C4537".into(),
                gloss: "#3E6F8E".into(),
                highlight: "#EED479".into(),
                selection: "#3E6F8E".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#FFFFFF".into()),
                field: Some("#F0EEE8".into()),
                border: Some("#DFDDD6".into()),
                muted: Some("#6B6964".into()),
            },
            Self {
                id: "dailan".into(),
                name: "黛蓝 · 寒夜".into(),
                name_en: "Dailan Night".into(),
                pinyin: "Dài Lán · 暗色".into(),
                builtin: true,
                favorite: true,
                dark: true,
                surface: "#1D2630".into(),
                text: "#D8DFE6".into(),
                accent: "#6DA8B8".into(),
                gloss: "#7EC4B2".into(),
                highlight: "#4D8599".into(),
                selection: "#6DA8B8".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#25313E".into()),
                field: Some("#2D3B4A".into()),
                border: Some("#3B4D60".into()),
                muted: Some("#8D9CA9".into()),
            },
            Self {
                id: "xuanqing".into(),
                name: "玄青 · 砚墨".into(),
                name_en: "Xuanqing Ink".into(),
                pinyin: "Xuán Qīng · 暗色".into(),
                builtin: true,
                favorite: false,
                dark: true,
                surface: "#22211F".into(),
                text: "#DDD7CC".into(),
                accent: "#D6B17D".into(),
                gloss: "#83B8A8".into(),
                highlight: "#9E824D".into(),
                selection: "#D6B17D".into(),
                gloss_bg: String::new(),
                word_color: String::new(),
                card: Some("#2C2B28".into()),
                field: Some("#353430".into()),
                border: Some("#45433E".into()),
                muted: Some("#9B958A".into()),
            },
        ]
    }

    pub fn builtin_by_id(id: &str) -> Option<Self> {
        Self::builtin_themes().into_iter().find(|t| t.id == id)
    }

    /// Maps a legacy `ReaderBackground` preset to its matching built-in theme ID.
    pub fn default_theme_id_for_background(bg: ReaderBackground) -> &'static str {
        match bg {
            ReaderBackground::Paper => "yuzan",
            ReaderBackground::Sepia | ReaderBackground::Quiet => "xiangye",
            ReaderBackground::Sage => "piaobi",
            ReaderBackground::Blush => "taoyao",
            ReaderBackground::Stone => "sugao",
            ReaderBackground::Original | ReaderBackground::Snow => "ningzhi",
            ReaderBackground::Night => "dailan",
            ReaderBackground::FollowTheme => "yuzan",
        }
    }

    /// Short display label for compact quick-switch buttons (e.g. reader `aA` popover).
    pub fn short_label(&self, english: bool) -> String {
        if english && self.builtin {
            self.name_en
                .split_whitespace()
                .last()
                .unwrap_or(&self.name_en)
                .to_string()
        } else if let Some((first, _)) = self.name.split_once('·') {
            first.trim().to_string()
        } else {
            self.name.chars().take(6).collect()
        }
    }

    /// Display name localized for built-ins, or exact user name for custom themes.
    pub fn display_name(&self, english: bool) -> &str {
        if english && self.builtin {
            &self.name_en
        } else {
            &self.name
        }
    }

    /// Normalizes `#RGB`, `RGB`, `#RRGGBB`, or `RRGGBB` into uppercase `#RRGGBB`.
    pub fn normalize_hex(input: &str) -> Option<String> {
        let s = input.trim().trim_start_matches('#');
        if s.len() == 3 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            let bytes = s.as_bytes();
            let expanded = format!(
                "#{}{}{}{}{}{}",
                bytes[0] as char,
                bytes[0] as char,
                bytes[1] as char,
                bytes[1] as char,
                bytes[2] as char,
                bytes[2] as char
            );
            return Some(expanded.to_ascii_uppercase());
        }
        if s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(format!("#{}", s.to_ascii_uppercase()));
        }
        None
    }

    pub fn parse_rgb(hex: &str) -> (u8, u8, u8) {
        let norm = Self::normalize_hex(hex).unwrap_or_else(|| "#808080".into());
        let r = u8::from_str_radix(&norm[1..3], 16).unwrap_or(128);
        let g = u8::from_str_radix(&norm[3..5], 16).unwrap_or(128);
        let b = u8::from_str_radix(&norm[5..7], 16).unwrap_or(128);
        (r, g, b)
    }

    pub fn rgb_to_hex(r: u8, g: u8, b: u8) -> String {
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    pub fn hex_to_rgba_u32(hex: &str, alpha: u8) -> u32 {
        let (r, g, b) = Self::parse_rgb(hex);
        ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (alpha as u32)
    }

    pub fn hex_to_rgb_f32(hex: &str) -> (f32, f32, f32) {
        let (r, g, b) = Self::parse_rgb(hex);
        (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    pub fn gloss_bg_rgba(&self) -> Option<(f32, f32, f32, f32)> {
        let hex = Self::normalize_hex(&self.gloss_bg)?;
        let (r, g, b) = Self::hex_to_rgb_f32(&hex);
        Some((r, g, b, if self.dark { 0.34 } else { 0.30 }))
    }

    pub fn word_color_rgb(&self) -> Option<(f32, f32, f32)> {
        let hex = Self::normalize_hex(&self.word_color)?;
        Some(Self::hex_to_rgb_f32(&hex))
    }

    pub fn is_dark_hex(hex: &str) -> bool {
        let (r, g, b) = Self::parse_rgb(hex);
        (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) < 128.0
    }

    pub fn mix_hex(a: &str, b: &str, t: f32) -> String {
        let (ar, ag, ab) = Self::parse_rgb(a);
        let (br, bg, bb) = Self::parse_rgb(b);
        let t = t.clamp(0.0, 1.0);
        let lerp = |x: u8, y: u8| -> u8 {
            (x as f32 + (y as f32 - x as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self::rgb_to_hex(lerp(ar, br), lerp(ag, bg), lerp(ab, bb))
    }

    pub fn resolved_card_hex(&self) -> String {
        if let Some(card) = &self.card {
            return card.clone();
        }
        if self.dark {
            Self::mix_hex(&self.surface, "#FFFFFF", 0.06)
        } else {
            Self::mix_hex(&self.surface, "#FFFFFF", 0.55)
        }
    }

    pub fn resolved_field_hex(&self) -> String {
        if let Some(field) = &self.field {
            return field.clone();
        }
        if self.dark {
            Self::mix_hex(&self.surface, "#FFFFFF", 0.10)
        } else {
            Self::mix_hex(&self.surface, &self.text, 0.06)
        }
    }

    pub fn resolved_border_hex(&self) -> String {
        if let Some(border) = &self.border {
            return border.clone();
        }
        if self.dark {
            Self::mix_hex(&self.surface, "#FFFFFF", 0.16)
        } else {
            Self::mix_hex(&self.surface, &self.text, 0.14)
        }
    }

    pub fn resolved_muted_hex(&self) -> String {
        if let Some(muted) = &self.muted {
            return muted.clone();
        }
        Self::mix_hex(&self.text, &self.surface, 0.38)
    }

    /// Normalizes all hex fields and recomputes `dark` from `surface` luminance.
    pub fn normalized(mut self) -> Self {
        let fallback = Self::builtin_themes().into_iter().next().unwrap();
        self.surface = Self::normalize_hex(&self.surface).unwrap_or(fallback.surface);
        self.text = Self::normalize_hex(&self.text).unwrap_or(fallback.text);
        self.accent = Self::normalize_hex(&self.accent).unwrap_or(fallback.accent);
        self.gloss = Self::normalize_hex(&self.gloss).unwrap_or(fallback.gloss);
        self.gloss_bg = Self::normalize_hex(&self.gloss_bg).unwrap_or_default();
        self.word_color = Self::normalize_hex(&self.word_color).unwrap_or_default();
        self.highlight = Self::normalize_hex(&self.highlight).unwrap_or(fallback.highlight);
        self.selection = Self::normalize_hex(&self.selection).unwrap_or(fallback.selection);
        self.dark = Self::is_dark_hex(&self.surface);
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            self.name = "自定义主题".into();
        }
        if self.name_en.trim().is_empty() {
            self.name_en = self.name.clone();
        }
        if self.pinyin.trim().is_empty() {
            self.pinyin = if self.builtin {
                String::new()
            } else {
                "自定义收藏".into()
            };
        }
        self
    }
}

/// Returns up to 6 themes for the reader's `aA` quick-switch panel:
/// favorited custom themes first, then favorited built-ins, then remaining built-ins if fewer than 6.
pub fn quick_favorite_themes(all: &[ColorTheme]) -> Vec<ColorTheme> {
    let mut out = Vec::with_capacity(6);
    for t in all.iter().filter(|t| !t.builtin && t.favorite) {
        if out.len() < 6 {
            out.push(t.clone());
        }
    }
    for t in all.iter().filter(|t| t.builtin && t.favorite) {
        if out.len() < 6 && !out.iter().any(|x| x.id == t.id) {
            out.push(t.clone());
        }
    }
    for t in all.iter().filter(|t| t.builtin) {
        if out.len() < 6 && !out.iter().any(|x| x.id == t.id) {
            out.push(t.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_builtin_chinese_themes_have_unique_ids_and_valid_hex() {
        let themes = ColorTheme::builtin_themes();
        assert_eq!(themes.len(), 12);
        let mut ids = std::collections::HashSet::new();
        for theme in &themes {
            assert!(ids.insert(theme.id.clone()), "duplicate id {}", theme.id);
            for hex in [
                &theme.surface,
                &theme.text,
                &theme.accent,
                &theme.gloss,
                &theme.highlight,
                &theme.selection,
            ] {
                assert_eq!(
                    ColorTheme::normalize_hex(hex).as_deref(),
                    Some(hex.as_str()),
                    "invalid hex {hex} in theme {}",
                    theme.id
                );
            }
            assert_eq!(theme.dark, ColorTheme::is_dark_hex(&theme.surface));
        }
        assert_eq!(themes.iter().filter(|t| t.favorite).count(), 6);
    }

    #[test]
    fn hex_normalization_and_quick_favorites_prioritize_custom_themes() {
        assert_eq!(ColorTheme::normalize_hex("f7f4ea").as_deref(), Some("#F7F4EA"));
        assert_eq!(ColorTheme::normalize_hex("#abc").as_deref(), Some("#AABBCC"));
        assert_eq!(ColorTheme::normalize_hex("xyz"), None);

        let mut all = ColorTheme::builtin_themes();
        let mut custom = all[0].clone();
        custom.id = "custom-1".into();
        custom.name = "雨后书斋".into();
        custom.builtin = false;
        custom.favorite = true;
        all.push(custom);

        let quick = quick_favorite_themes(&all);
        assert_eq!(quick.len(), 6);
        assert_eq!(quick[0].id, "custom-1");
    }

    #[test]
    fn slot_swatches_are_curated_valid_and_role_appropriate() {
        let all_slots = [
            ThemeColorSlot::Surface,
            ThemeColorSlot::Text,
            ThemeColorSlot::Accent,
            ThemeColorSlot::Gloss,
            ThemeColorSlot::GlossBg,
            ThemeColorSlot::WordColor,
            ThemeColorSlot::Highlight,
            ThemeColorSlot::Selection,
        ];
        for slot in all_slots {
            let swatches = swatches_for_slot(slot);
            assert_eq!(swatches.len(), 12);
            let mut seen = std::collections::HashSet::new();
            for &(zh, en, hex) in swatches {
                assert!(!zh.is_empty() && !en.is_empty());
                assert_eq!(ColorTheme::normalize_hex(hex).as_deref(), Some(hex));
                assert!(seen.insert(hex), "duplicate {hex} in {slot:?}");
            }
        }
        // First 10 paper surfaces must be light; first 10 body inks must be dark.
        for &(_, _, hex) in &SURFACE_SWATCHES[..10] {
            assert!(!ColorTheme::is_dark_hex(hex), "surface {hex} should be light");
        }
        for &(_, _, hex) in &TEXT_SWATCHES[..10] {
            assert!(ColorTheme::is_dark_hex(hex), "body ink {hex} should be dark");
        }
    }
}
