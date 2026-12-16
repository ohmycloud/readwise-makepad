//! Global reader theme, background scene projection, typography/swatch settings, and settings-page actions.

use crate::app::*;

fn settings_swatch_ids() -> [LiveId; 24] {
    [
        id!(gc0),
        id!(gc1),
        id!(gc2),
        id!(gc3),
        id!(gb0),
        id!(gb1),
        id!(gb2),
        id!(gb3),
        id!(wc0),
        id!(wc1),
        id!(wc2),
        id!(wc3),
        id!(wb0),
        id!(wb1),
        id!(wb2),
        id!(wb3),
        id!(sc0),
        id!(sc1),
        id!(sc2),
        id!(sc3),
        id!(hc0),
        id!(hc1),
        id!(hc2),
        id!(hc3),
    ]
}

fn customise_theme_swatch_ids() -> [LiveId; 8] {
    [
        id!(reader_quick_pen_vermilion),
        id!(reader_quick_pen_cobalt),
        id!(reader_quick_pen_moss),
        id!(reader_quick_pen_graphite),
        id!(reader_customise_highlight_yellow),
        id!(reader_customise_highlight_green),
        id!(reader_customise_highlight_blue),
        id!(reader_customise_highlight_pink),
    ]
}

fn customise_gloss_swatch_ids() -> [LiveId; 16] {
    [
        id!(reader_customise_gloss_color_green),
        id!(reader_customise_gloss_color_blue),
        id!(reader_customise_gloss_color_orange),
        id!(reader_customise_gloss_color_gray),
        id!(reader_customise_gloss_bg_none),
        id!(reader_customise_gloss_bg_gray),
        id!(reader_customise_gloss_bg_green),
        id!(reader_customise_gloss_bg_blue),
        id!(reader_customise_word_color_default),
        id!(reader_customise_word_color_green),
        id!(reader_customise_word_color_blue),
        id!(reader_customise_word_color_orange),
        id!(reader_customise_word_bg_none),
        id!(reader_customise_word_bg_gray),
        id!(reader_customise_word_bg_green),
        id!(reader_customise_word_bg_blue),
    ]
}

fn set_button_ripple(cx: &mut Cx, button: ButtonRef, active: bool) {
    if let Some(mut inner) = button.borrow_mut() {
        if active {
            if !inner.animator_in_state(cx, ids!(time.on)) {
                // Seed `state_object.draw_bg.anim_time = 0.0` before starting the
                // loop so hovering/pressing beforehand cannot leave `anim_time`
                // missing from `from_snapshot`.
                inner.animator_cut(cx, ids!(time.off));
                inner.animator_play(cx, ids!(time.on));
            }
        } else {
            inner.animator_cut(cx, ids!(time.off));
        }
    }
}

fn stop_button_ripple(cx: &mut Cx, button: ButtonRef) {
    set_button_ripple(cx, button, false);
}

impl App {
    pub(in crate::app) fn sync_theme_controls(&self, cx: &mut Cx, theme: ReaderTheme) {
        self.ui.radio_button(cx, ids!(theme_dark)).set_active(
            cx,
            theme == ReaderTheme::Dark,
            Animate::No,
        );
        self.ui.radio_button(cx, ids!(theme_light)).set_active(
            cx,
            theme == ReaderTheme::Light,
            Animate::No,
        );
    }

    pub(in crate::app) fn sync_reader_columns_controls(&self, cx: &mut Cx, columns: ReaderColumns) {
        for (id, mode) in [
            (id!(reader_columns_one), ReaderColumns::One),
            (id!(reader_columns_two), ReaderColumns::Two),
            (id!(reader_columns_auto), ReaderColumns::Auto),
        ] {
            self.ui
                .radio_button(cx, &[id])
                .set_active(cx, mode == columns, Animate::No);
        }
    }

    pub(in crate::app) fn set_reader_columns(&mut self, cx: &mut Cx, columns: ReaderColumns) {
        if *READER_COLUMNS.read().unwrap() == columns {
            self.sync_reader_columns_controls(cx, columns);
            self.sync_reader_customise_controls(cx);
            return;
        }
        *READER_COLUMNS.write().unwrap() = columns;
        self.sync_reader_columns_controls(cx, columns);
        self.sync_reader_customise_controls(cx);
        self.clear_reader_selection(cx);
        self.preview_reader_layout_change(cx);
        self.invalidate_reader_pagination_layout(cx);
        self.persist_reader_settings(cx);
    }

    pub(in crate::app) fn sync_reader_turn_controls(&self, cx: &mut Cx, mode: ReaderTurnMode) {
        for (id, option) in [
            (id!(reader_turn_curl), ReaderTurnMode::Curl),
            (id!(reader_turn_slide), ReaderTurnMode::Slide),
            (id!(reader_turn_scroll), ReaderTurnMode::Scroll),
        ] {
            self.ui
                .radio_button(cx, &[id])
                .set_active(cx, mode == option, Animate::No);
        }
        self.ui
            .view(cx, ids!(reader_columns_row))
            .set_visible(cx, mode.is_paged());
    }

    pub(in crate::app) fn handle_reader_settings_notice(
        &self,
        cx: &mut Cx,
        notice: &ReaderSettingsAction,
    ) {
        let hint = self.ui.label(cx, ids!(settings_hint));
        match notice {
            ReaderSettingsAction::Saved => {
                hint.set_text(cx, "");
                hint.set_visible(cx, false);
            }
            ReaderSettingsAction::Error(error) => {
                let text = if app_language() == AppLanguage::English {
                    format!("Failed to save reading settings: {error}")
                } else {
                    format!("阅读设置保存失败：{error}")
                };
                hint.set_text(cx, &text);
                hint.set_visible(cx, true);
            }
        }
    }

    pub(in crate::app) fn reader_controls(&self) -> ReaderControls<'_> {
        let mut ui = AppUiIndex::default();
        ui.begin_projection(&self.ui);
        ReaderControls { app: self, ui }
    }

    pub(in crate::app) fn stop_settings_swatch_ripples(&self, cx: &mut Cx) {
        let page = self.ui.widget(cx, ids!(page_settings));
        for id in settings_swatch_ids() {
            stop_button_ripple(cx, page.button(cx, &[id]));
        }
    }

    pub(in crate::app) fn stop_customise_swatch_ripples(&self, cx: &mut Cx) {
        let panel = self.ui.widget(cx, ids!(reader_customise_card));
        for id in customise_theme_swatch_ids()
            .into_iter()
            .chain(customise_gloss_swatch_ids())
        {
            stop_button_ripple(cx, panel.button(cx, &[id]));
        }
    }

    pub(in crate::app) fn sync_customise_swatch_ripples_for_tab(&self, cx: &mut Cx) {
        let panel = self.ui.widget(cx, ids!(reader_customise_card));
        let Some(settings) = self.customise.draft.as_ref() else {
            self.stop_customise_swatch_ripples(cx);
            return;
        };
        let theme_active = self.customise.tab == ReaderSettingsTab::Theme;
        let gloss_active = self.customise.tab == ReaderSettingsTab::Annotations && settings.gloss_enabled;
        for (id, slot) in [
            (
                id!(reader_quick_pen_vermilion),
                crate::settings_swatch::PEN_SLOTS[0],
            ),
            (
                id!(reader_quick_pen_cobalt),
                crate::settings_swatch::PEN_SLOTS[1],
            ),
            (
                id!(reader_quick_pen_moss),
                crate::settings_swatch::PEN_SLOTS[2],
            ),
            (
                id!(reader_quick_pen_graphite),
                crate::settings_swatch::PEN_SLOTS[3],
            ),
        ] {
            set_button_ripple(
                cx,
                panel.button(cx, &[id]),
                theme_active && settings.selection_color_slot == slot,
            );
        }
        for (id, slot) in [
            id!(reader_customise_highlight_yellow),
            id!(reader_customise_highlight_green),
            id!(reader_customise_highlight_blue),
            id!(reader_customise_highlight_pink),
        ]
        .into_iter()
        .zip(crate::mark_span::MARKER_SLOTS)
        {
            set_button_ripple(
                cx,
                panel.button(cx, &[id]),
                theme_active && settings.highlight_color_slot == slot,
            );
        }
        for (cells, selected) in [
            (
                [
                    id!(reader_customise_gloss_color_green),
                    id!(reader_customise_gloss_color_blue),
                    id!(reader_customise_gloss_color_orange),
                    id!(reader_customise_gloss_color_gray),
                ],
                settings.gloss_color_slot,
            ),
            (
                [
                    id!(reader_customise_gloss_bg_none),
                    id!(reader_customise_gloss_bg_gray),
                    id!(reader_customise_gloss_bg_green),
                    id!(reader_customise_gloss_bg_blue),
                ],
                settings.gloss_background_slot,
            ),
            (
                [
                    id!(reader_customise_word_color_default),
                    id!(reader_customise_word_color_green),
                    id!(reader_customise_word_color_blue),
                    id!(reader_customise_word_color_orange),
                ],
                settings.word_color_slot,
            ),
            (
                [
                    id!(reader_customise_word_bg_none),
                    id!(reader_customise_word_bg_gray),
                    id!(reader_customise_word_bg_green),
                    id!(reader_customise_word_bg_blue),
                ],
                settings.word_background_slot,
            ),
        ] {
            for (slot, id) in cells.into_iter().enumerate() {
                set_button_ripple(cx, panel.button(cx, &[id]), gloss_active && selected == slot);
            }
        }
    }

    pub(in crate::app) fn sync_reader_background_controls(
        &self,
        cx: &mut Cx,
        background: ReaderBackground,
    ) {
        self.reader_controls()
            .sync_reader_background_controls(cx, background);
    }
    pub(in crate::app) fn paint_color_swatch(
        &self,
        cx: &mut Cx,
        id: LiveId,
        color: Vec4f,
        selected: bool,
        palette: ReaderScenePalette,
    ) {
        self.reader_controls()
            .paint_color_swatch(cx, id, color, selected, palette);
    }
    pub(in crate::app) fn sync_reader_quick_colors(&self, cx: &mut Cx) {
        self.reader_controls().sync_reader_quick_colors(cx);
    }

    pub(in crate::app) fn apply_reader_background(
        &self,
        cx: &mut Cx,
        background: ReaderBackground,
    ) {
        self.reader_controls()
            .apply_reader_background(cx, background);
    }

    pub(in crate::app) fn set_reader_background(
        &mut self,
        cx: &mut Cx,
        background: ReaderBackground,
    ) {
        if *READER_BACKGROUND.read().unwrap() == background {
            self.sync_reader_background_controls(cx, background);
            self.apply_reader_background(cx, background);
            return;
        }
        *READER_BACKGROUND.write().unwrap() = background;
        self.sync_reader_background_controls(cx, background);
        self.apply_reader_background(cx, background);
        self.persist_reader_settings(cx);
        self.apply_runtime_theme(cx, *READER_THEME.read().unwrap());
    }

    pub(in crate::app) fn sync_reader_font_controls(&self, cx: &mut Cx, font: ReaderFont) {
        let choice = self.ui.drop_down(cx, ids!(reader_font_choice));
        choice.set_labels(
            cx,
            ReaderFont::ALL
                .iter()
                .map(|font| font.label().to_string())
                .collect(),
        );
        choice.set_selected_item(cx, font.index());
    }

    pub(in crate::app) fn set_reader_font(&mut self, cx: &mut Cx, font: ReaderFont) {
        if *READER_FONT.read().unwrap() == font {
            self.sync_reader_font_controls(cx, font);
            return;
        }
        *READER_FONT.write().unwrap() = font;
        self.load_reader_font(cx, font, false);
        self.sync_reader_font_controls(cx, font);
        self.preview_reader_layout_change(cx);
        self.invalidate_reader_pagination_layout(cx);
        self.sync_reader_customise_controls(cx);
        self.persist_reader_settings(cx);
    }

    pub(in crate::app) fn sync_reader_spacing_controls(&self, cx: &mut Cx, spacing: ReaderSpacing) {
        self.ui
            .radio_button(cx, ids!(reader_spacing_default))
            .set_active(cx, spacing == ReaderSpacing::Default, Animate::No);
        self.ui
            .radio_button(cx, ids!(reader_spacing_comfortable))
            .set_active(cx, spacing == ReaderSpacing::Comfortable, Animate::No);
        self.ui
            .radio_button(cx, ids!(reader_spacing_relaxed))
            .set_active(cx, spacing == ReaderSpacing::Relaxed, Animate::No);
    }

    pub(in crate::app) fn set_reader_spacing(&mut self, cx: &mut Cx, spacing: ReaderSpacing) {
        if *READER_SPACING.read().unwrap() == spacing {
            self.sync_reader_spacing_controls(cx, spacing);
            return;
        }
        *READER_SPACING.write().unwrap() = spacing;
        self.sync_reader_spacing_controls(cx, spacing);
        self.preview_reader_layout_change(cx);
        self.invalidate_reader_pagination_layout(cx);
        self.sync_reader_customise_controls(cx);
        self.persist_reader_settings(cx);
    }

    pub(in crate::app) fn set_reader_theme(&mut self, cx: &mut Cx, theme: ReaderTheme) {
        if *READER_THEME.read().unwrap() == theme {
            self.sync_theme_controls(cx, theme);
            return;
        }
        *READER_THEME.write().unwrap() = theme;
        self.sync_theme_controls(cx, theme);
        self.apply_reader_background(cx, *READER_BACKGROUND.read().unwrap());
        self.persist_reader_settings(cx);
        self.apply_runtime_theme(cx, theme);
    }

    pub(in crate::app) fn apply_runtime_theme(&mut self, cx: &mut Cx, _theme: ReaderTheme) {
        // apply_reader_background projects the live controls; paragraph/link/list
        // widgets read the saved scene while drawing. ScriptReapply only reapplies
        // the original app value (it does NOT rerun AppMain::script_mod), resetting
        // colours and forcing a costly full UI restoration before the first frame.
        // Invalidate GPU batches/snapshots, not chapter geometry or widget state.
        self.redraw_reader_annotations(cx);
        cx.redraw_all();
    }

    /// 安全区变化触发 LiveEdit，开发重载可能触发 ScriptReapply；两者都可能
    /// 覆盖运行时布局。恢复安全区、当前页面和控件投影，业务状态仍由 Rust 持有。

    pub(in crate::app) fn set_font_size(&mut self, cx: &mut Cx, size: f32) {
        let new_size = size.clamp(READER_FONT_MIN, READER_FONT_MAX);
        *READER_FONT_SIZE.write().unwrap() = Some(new_size);
        self.ui
            .label(cx, ids!(font_size_label))
            .set_text(cx, &format!("{:.0}", new_size));
        self.ui
            .slider(cx, ids!(font_size_slider))
            .set_value(cx, new_size as f64);
        self.preview_reader_layout_change(cx);
        self.invalidate_reader_pagination_layout(cx);
        self.sync_reader_customise_controls(cx);
        self.persist_reader_settings(cx);
    }

    pub(in crate::app) fn refresh_swatch_names(&self, cx: &mut Cx, language: AppLanguage) {
        // Chinese titles fit a compact column; keep room for longer English names.
        let title_width = if language == AppLanguage::English {
            136.0
        } else {
            88.0
        };
        for id in [
            id!(gloss_color_title),
            id!(gloss_bg_title),
            id!(word_color_title),
            id!(word_bg_title),
            id!(selection_color_title),
            id!(highlight_color_title),
        ] {
            let mut title = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, title, {width: #(title_width)});
        }
        for (_, name, kind, slot) in settings_swatch_rows(&current_reader_settings()) {
            self.ui
                .widget(cx, &[name])
                .set_text(cx, kind.name(slot, language));
        }
        self.sync_reader_quick_colors(cx);
    }

    /// Only project the saved colours and selected slots; never reflow a chapter.
    pub(in crate::app) fn refresh_swatches(&self, cx: &mut Cx) {
        let palette = reader_scene_palette(
            *READER_BACKGROUND.read().unwrap(),
            *READER_THEME.read().unwrap(),
        );
        for (cells, name, kind, slot) in settings_swatch_rows(&current_reader_settings()) {
            for (index, cell) in cells.into_iter().enumerate() {
                let option_slot = kind.option_slot(index, slot);
                self.paint_color_swatch(
                    cx,
                    cell,
                    kind.color(option_slot, palette.text),
                    option_slot == slot,
                    palette,
                );
            }
            self.ui
                .widget(cx, &[name])
                .set_text(cx, kind.name(slot, app_language()));
        }
        self.sync_reader_quick_colors(cx);
        if SEL_RANGE.read().unwrap().is_some() {
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                // Repaint an already-visible selection in its existing geometry.
                // The aA input shield prevents incidental text events from doing
                // this for us; do not invalidate page metrics or reload content.
                reader.page_turn.cancel();
                reader.apply_visible_selection(cx);
            }
        }
    }

    pub(in crate::app) fn apply_reader_settings(&mut self, cx: &mut Cx, settings: ReaderSettings) {
        self.apply_reader_settings_inner(cx, settings, true);
    }

    pub(in crate::app) fn apply_reader_settings_live(
        &mut self,
        cx: &mut Cx,
        settings: ReaderSettings,
    ) {
        self.apply_reader_settings_inner(cx, settings, false);
    }

    fn apply_reader_settings_inner(
        &mut self,
        cx: &mut Cx,
        settings: ReaderSettings,
        full_projection: bool,
    ) {
        use crate::ruby_word::*;

        let previous = current_reader_settings();
        let settings = settings.normalized();
        let layout_changed = reader_settings_change_requires_layout(&previous, &settings);
        let content_changed = reader_settings_change_requires_chapter_rebuild(&previous, &settings);
        let scene_changed =
            previous.theme != settings.theme || previous.background != settings.background;
        let language_changed = previous.language != settings.language;
        let margin_changed =
            previous.margin != settings.margin || previous.text_width != settings.text_width;
        let swatch_changed = previous.gloss_color_slot != settings.gloss_color_slot
            || previous.gloss_background_slot != settings.gloss_background_slot
            || previous.word_color_slot != settings.word_color_slot
            || previous.word_background_slot != settings.word_background_slot
            || previous.selection_color_slot != settings.selection_color_slot
            || previous.highlight_color_slot != settings.highlight_color_slot;
        let shelf_changed = scene_changed
            || language_changed
            || previous.library_view_mode != settings.library_view_mode;

        self.load_reader_font(cx, settings.font, false);
        *APP_LANGUAGE.write().unwrap() = settings.language;
        *ENGLISH_LEVEL.write().unwrap() = settings.english_level;
        if let Some(book) = CURRENT_BOOK.write().unwrap().as_mut() {
            book.set_english_level(settings.english_level);
        }
        *LIBRARY_VIEW_MODE.write().unwrap() = settings.library_view_mode;
        *READER_THEME.write().unwrap() = settings.theme;
        *READER_BACKGROUND.write().unwrap() = settings.background;
        *READER_COLUMNS.write().unwrap() = settings.columns;
        *READER_TURN_MODE.write().unwrap() = settings.turn_mode;
        *READER_FONT.write().unwrap() = settings.font;
        *READER_BOLD_TEXT.write().unwrap() = settings.bold_text;
        *READER_SPACING.write().unwrap() = settings.spacing;
        *READER_CHARACTER_SPACING.write().unwrap() = settings.character_spacing;
        *READER_WORD_SPACING.write().unwrap() = settings.word_spacing;
        *READER_MARGIN.write().unwrap() = settings.margin;
        *READER_JUSTIFY_TEXT.write().unwrap() = settings.justify_text;
        *READER_TEXT_WIDTH.write().unwrap() = settings.text_width;
        *READER_INDENT_PARAGRAPHS.write().unwrap() = settings.indent_paragraphs;
        if full_projection || margin_changed {
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                reader.apply_reader_margin(cx);
            }
        }
        *READER_FONT_SIZE.write().unwrap() = settings.font_size;
        *GLOSS_ENABLED.write().unwrap() = settings.gloss_enabled;
        *GLOSS_FONT_SIZE.write().unwrap() = settings.gloss_font_size;
        *GLOSS_COLOR.write().unwrap() = GLOSS_PRESETS[settings.gloss_color_slot].1;
        *GLOSS_BG.write().unwrap() = BG_PRESETS[settings.gloss_background_slot].1;
        *WORD_COLOR.write().unwrap() = WORD_COLOR_PRESETS[settings.word_color_slot].1;
        *WORD_BG.write().unwrap() = BG_PRESETS[settings.word_background_slot].1;
        *SELECTION_SLOT.write().unwrap() = settings.selection_color_slot;
        *crate::mark_span::HL_SLOT.write().unwrap() = settings.highlight_color_slot;

        if full_projection || previous.font_size != settings.font_size || language_changed {
            let display_size = settings.font_size.unwrap_or(READER_FONT_DEFAULT);
            self.ui
                .label(cx, ids!(font_size_label))
                .set_text(cx, &format!("{display_size:.0}"));
            self.ui
                .slider(cx, ids!(font_size_slider))
                .set_value(cx, display_size as f64);
        }
        if full_projection || previous.gloss_font_size != settings.gloss_font_size {
            self.ui
                .label(cx, ids!(gloss_size_label))
                .set_text(cx, &format!("{:.1}", settings.gloss_font_size));
            self.ui
                .slider(cx, ids!(gloss_size_slider))
                .set_value(cx, settings.gloss_font_size as f64);
        }
        if full_projection || previous.gloss_enabled != settings.gloss_enabled {
            self.ui.check_box(cx, ids!(gloss_enable)).set_active(
                cx,
                settings.gloss_enabled,
                Animate::No,
            );
            self.set_gloss_rows_visible(cx, settings.gloss_enabled);
        }
        if full_projection || previous.theme != settings.theme {
            self.sync_theme_controls(cx, settings.theme);
        }
        if full_projection || previous.library_view_mode != settings.library_view_mode {
            self.sync_library_view_controls(cx, settings.library_view_mode);
        }
        if full_projection || previous.background != settings.background {
            self.sync_reader_background_controls(cx, settings.background);
        }
        if full_projection || previous.columns != settings.columns {
            self.sync_reader_columns_controls(cx, settings.columns);
        }
        if full_projection || previous.turn_mode != settings.turn_mode {
            self.sync_reader_turn_controls(cx, settings.turn_mode);
        }
        if full_projection || scene_changed {
            self.apply_reader_background(cx, settings.background);
        }
        if full_projection || language_changed {
            self.sync_app_language_controls(cx, settings.language);
            self.apply_ui_language(cx, settings.language);
        }
        if full_projection || previous.english_level != settings.english_level || language_changed {
            self.reader_controls()
                .sync_english_level_controls(cx, settings.english_level);
        }
        if full_projection || previous.font != settings.font {
            self.sync_reader_font_controls(cx, settings.font);
        }
        if full_projection || previous.spacing != settings.spacing {
            self.sync_reader_spacing_controls(cx, settings.spacing);
        }
        if full_projection || scene_changed || swatch_changed {
            self.refresh_swatches(cx);
        }

        if content_changed {
            self.refresh_current_chapter(cx);
        } else if layout_changed {
            if SEL_RANGE.read().unwrap().is_some() || !SELECTED_TEXT.read().unwrap().is_empty() {
                self.clear_reader_selection(cx);
            }
            self.preview_reader_layout_change(cx);
            self.invalidate_reader_pagination_layout(cx);
        } else {
            self.redraw_reader_annotations(cx);
        }
        if full_projection || shelf_changed {
            self.ui.widget(cx, ids!(book_shelf)).redraw(cx);
        }
        if scene_changed {
            self.apply_runtime_theme(cx, settings.theme);
        }
    }

    pub(in crate::app) fn persist_reader_settings(&mut self, cx: &mut Cx) {
        let _ = cx;
        spawn_save_reader_settings(current_reader_settings());
    }

    /// 用当前章内容重建 PortalList 块（保滚动位置：块数不变时 first_id 不动）。

    pub(in crate::app) fn set_gloss_rows_visible(&mut self, cx: &mut Cx, visible: bool) {
        for row in [
            ids!(gloss_row),
            ids!(gloss_color_row),
            ids!(gloss_bg_row),
            ids!(word_color_row),
            ids!(word_bg_row),
        ] {
            self.ui.widget(cx, row).set_visible(cx, visible);
        }
    }

    /// 注音总开关切换：保留原始章节，打开时只惰性生成当前章注音。
    pub(in crate::app) fn toggle_gloss(&mut self, cx: &mut Cx, on: bool) {
        *GLOSS_ENABLED.write().unwrap() = on;
        self.set_gloss_rows_visible(cx, on);
        self.refresh_current_chapter(cx);
        self.ui.redraw(cx);
        self.persist_reader_settings(cx);
    }

    /// 四行色板的点击分发。
    pub(in crate::app) fn handle_swatch_rows(&mut self, cx: &mut Cx, actions: &Actions) {
        use crate::ruby_word::*;
        let mut changed = false;
        let gc = [ids!(gc0), ids!(gc1), ids!(gc2), ids!(gc3)];
        for (i, cell) in gc.into_iter().enumerate() {
            if self.ui.button(cx, cell).clicked(actions) {
                *GLOSS_COLOR.write().unwrap() = GLOSS_PRESETS[i].1;
                changed = true;
            }
        }
        let gb = [ids!(gb0), ids!(gb1), ids!(gb2), ids!(gb3)];
        for (i, cell) in gb.into_iter().enumerate() {
            if self.ui.button(cx, cell).clicked(actions) {
                *GLOSS_BG.write().unwrap() = BG_PRESETS[i].1;
                changed = true;
            }
        }
        let wc = [ids!(wc0), ids!(wc1), ids!(wc2), ids!(wc3)];
        for (i, cell) in wc.into_iter().enumerate() {
            if self.ui.button(cx, cell).clicked(actions) {
                *WORD_COLOR.write().unwrap() = WORD_COLOR_PRESETS[i].1;
                changed = true;
            }
        }
        let wb = [ids!(wb0), ids!(wb1), ids!(wb2), ids!(wb3)];
        for (i, cell) in wb.into_iter().enumerate() {
            if self.ui.button(cx, cell).clicked(actions) {
                *WORD_BG.write().unwrap() = BG_PRESETS[i].1;
                changed = true;
            }
        }
        let sc = [ids!(sc0), ids!(sc1), ids!(sc2), ids!(sc3)];
        for (i, cell) in sc.into_iter().enumerate() {
            if self.ui.button(cx, cell).clicked(actions) {
                let selected = *SELECTION_SLOT.read().unwrap();
                *SELECTION_SLOT.write().unwrap() = ColorKind::Selection.option_slot(i, selected);
                changed = true;
            }
        }
        let hc = [ids!(hc0), ids!(hc1), ids!(hc2), ids!(hc3)];
        for (i, cell) in hc.into_iter().enumerate() {
            if self.ui.button(cx, cell).clicked(actions) {
                let selected = *crate::mark_span::HL_SLOT.read().unwrap();
                *crate::mark_span::HL_SLOT.write().unwrap() =
                    ColorKind::Highlight.option_slot(i, selected);
                changed = true;
            }
        }
        if changed {
            self.refresh_swatches(cx);
            self.ui.redraw(cx);
            self.persist_reader_settings(cx);
        }
    }

    /// 调整注音字号（clamp 到 [6, 12]）。
    pub(in crate::app) fn set_gloss_font_size(&mut self, cx: &mut Cx, size: f32) {
        let new_size = size.clamp(6.0, 12.0);
        *crate::ruby_word::GLOSS_FONT_SIZE.write().unwrap() = new_size;
        self.ui
            .label(cx, ids!(gloss_size_label))
            .set_text(cx, &format!("{:.1}", new_size));
        self.ui
            .slider(cx, ids!(gloss_size_slider))
            .set_value(cx, new_size as f64);
        self.preview_reader_layout_change(cx);
        self.invalidate_reader_pagination_layout(cx);
        self.sync_reader_customise_controls(cx);
        self.persist_reader_settings(cx);
    }

    pub(in crate::app) fn handle_settings_page_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if let Some(index) = controls
            .radio_button_set(cx, ids_array!(language_chinese, language_english))
            .selected(cx, actions)
        {
            self.set_app_language(
                cx,
                if index == 0 {
                    AppLanguage::Chinese
                } else {
                    AppLanguage::English
                },
            );
        }
        if let Some(index) = controls
            .drop_down(cx, ids!(english_level_choice))
            .selected(actions)
        {
            if let Some(level) = EnglishLevel::ALL.get(index).copied() {
                self.set_english_level(cx, level);
            }
        }
        if let Some(index) = controls
            .radio_button_set(cx, ids_array!(theme_dark, theme_light))
            .selected(cx, actions)
        {
            self.set_reader_theme(
                cx,
                if index == 0 {
                    ReaderTheme::Dark
                } else {
                    ReaderTheme::Light
                },
            );
        }
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(
                    reader_background_paper,
                    reader_background_sepia,
                    reader_background_sage,
                    reader_background_night,
                    reader_background_theme
                ),
            )
            .selected(cx, actions)
        {
            self.set_reader_background(
                cx,
                match index {
                    1 => ReaderBackground::Sepia,
                    2 => ReaderBackground::Sage,
                    3 => ReaderBackground::Night,
                    4 => ReaderBackground::FollowTheme,
                    _ => ReaderBackground::Paper,
                },
            );
        }
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(reader_columns_one, reader_columns_two, reader_columns_auto),
            )
            .selected(cx, actions)
        {
            let mode = match index {
                0 => ReaderColumns::One,
                1 => ReaderColumns::Two,
                _ => ReaderColumns::Auto,
            };
            self.set_reader_columns(cx, mode);
        }
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(reader_turn_curl, reader_turn_slide, reader_turn_scroll),
            )
            .selected(cx, actions)
        {
            let mode = match index {
                1 => ReaderTurnMode::Slide,
                2 => ReaderTurnMode::Scroll,
                _ => ReaderTurnMode::Curl,
            };
            *READER_TURN_MODE.write().unwrap() = mode;
            self.reader.swipe.cancel();
            self.clear_reader_selection(cx);
            self.close_word_card(cx);
            self.sync_reader_turn_controls(cx, mode);
            self.preview_reader_layout_change(cx);
            self.invalidate_reader_pagination_layout(cx);
            self.persist_reader_settings(cx);
        }
        if let Some(index) = controls
            .drop_down(cx, ids!(reader_font_choice))
            .selected(actions)
        {
            if let Some(font) = ReaderFont::from_index(index) {
                self.set_reader_font(cx, font);
            }
        }
        if let Some(index) = controls
            .radio_button_set(
                cx,
                ids_array!(
                    reader_spacing_default,
                    reader_spacing_comfortable,
                    reader_spacing_relaxed
                ),
            )
            .selected(cx, actions)
        {
            self.set_reader_spacing(
                cx,
                match index {
                    1 => ReaderSpacing::Comfortable,
                    2 => ReaderSpacing::Relaxed,
                    _ => ReaderSpacing::Default,
                },
            );
        }
        if let Some(value) = controls.slider(cx, ids!(font_size_slider)).slided(actions) {
            let edge = (READER_FONT_MAX - READER_FONT_MIN) as f64 * 0.05;
            let size = if value <= READER_FONT_MIN as f64 + edge {
                READER_FONT_MIN
            } else if value >= READER_FONT_MAX as f64 - edge {
                READER_FONT_MAX
            } else {
                value.round() as f32
            }
            .clamp(READER_FONT_MIN, READER_FONT_MAX);
            let current = READER_FONT_SIZE
                .read()
                .unwrap()
                .unwrap_or(READER_FONT_DEFAULT);
            if (size - current).abs() > f32::EPSILON {
                self.set_font_size(cx, size);
            }
        }
        if let Some(value) = controls.slider(cx, ids!(gloss_size_slider)).slided(actions) {
            let edge = (12.0 - 6.0) * 0.05;
            let size = if value <= 6.0 + edge {
                6.0
            } else if value >= 12.0 - edge {
                12.0
            } else {
                ((value * 2.0).round() / 2.0) as f32
            }
            .clamp(6.0, 12.0);
            let current = *crate::ruby_word::GLOSS_FONT_SIZE.read().unwrap();
            if (size - current).abs() > f32::EPSILON {
                self.set_gloss_font_size(cx, size);
            }
        }
        self.handle_swatch_rows(cx, actions);
        if let Some(on) = controls.check_box(cx, ids!(gloss_enable)).changed(actions) {
            self.toggle_gloss(cx, on);
        }
    }
}

impl ReaderControls<'_> {
    pub(in crate::app) fn sync_reader_background_controls(
        &self,
        cx: &mut Cx,
        background: ReaderBackground,
    ) {
        for (id, option) in [
            (id!(reader_background_paper), ReaderBackground::Paper),
            (id!(reader_background_sepia), ReaderBackground::Sepia),
            (id!(reader_background_sage), ReaderBackground::Sage),
            (id!(reader_background_night), ReaderBackground::Night),
            (id!(reader_background_theme), ReaderBackground::FollowTheme),
        ] {
            self.ui
                .radio_button(cx, &[id])
                .set_active(cx, background == option, Animate::No);
        }
    }

    pub(in crate::app) fn sync_reader_mode_controls(
        &self,
        cx: &mut Cx,
        background: ReaderBackground,
    ) {
        let accent = reader_scene_palette(background, *READER_THEME.read().unwrap()).accent;
        for (id, mode) in crate::reader_settings_panel::theme_modes() {
            let button = self.ui.widget(cx, &[id]);
            let (surface, text) = reader_palette(mode, *READER_THEME.read().unwrap());
            let border = if mode == background { accent } else { surface };
            apply_widget_paint(
                cx,
                button,
                &[
                    (ids!(draw_bg.color), surface),
                    (ids!(draw_bg.color_hover), surface),
                    (ids!(draw_bg.color_down), surface),
                    (ids!(draw_bg.color_focus), surface),
                    (ids!(draw_bg.border_color), border),
                    (ids!(draw_bg.border_color_focus), border),
                    (ids!(draw_bg.border_color_hover), border),
                    (ids!(draw_bg.border_color_down), border),
                    (ids!(draw_text.color), text),
                    (ids!(draw_text.color_focus), text),
                    (ids!(draw_text.color_hover), text),
                    (ids!(draw_text.color_down), text),
                ],
                &[(ids!(draw_bg.border_size), 2.0)],
            );
        }
    }

    pub(in crate::app) fn paint_color_swatch(
        &self,
        cx: &mut Cx,
        id: LiveId,
        color: Vec4f,
        selected: bool,
        palette: ReaderScenePalette,
    ) {
        let selected_flag = if selected { 1.0 } else { 0.0 };
        let ring_color = palette.muted;
        let widget = self.ui.widget(cx, &[id]);
        apply_widget_paint(
            cx,
            widget.clone(),
            &[
                (ids!(draw_bg.color), color),
                (ids!(draw_bg.border_color), ring_color),
            ],
            &[(ids!(draw_bg.border_size), selected_flag)],
        );
        let animate = selected && self.swatch_surface_is_active(id);
        set_button_ripple(cx, widget.as_button(), animate);
    }

    fn swatch_surface_is_active(&self, id: LiveId) -> bool {
        if settings_swatch_ids().contains(&id) {
            return self.app.nav.active_page == AppPage::Settings;
        }
        if customise_theme_swatch_ids().contains(&id) {
            return self.app.customise.draft.is_some()
                && self.app.customise.tab == ReaderSettingsTab::Theme;
        }
        if customise_gloss_swatch_ids().contains(&id) {
            return self.app.customise.draft.is_some()
                && self.app.customise.tab == ReaderSettingsTab::Annotations
                && self
                    .app
                    .customise
                    .draft
                    .as_ref()
                    .is_some_and(|draft| draft.gloss_enabled);
        }
        false
    }

    pub(in crate::app) fn sync_reader_quick_colors(&self, cx: &mut Cx) {
        let settings = self
            .customise
            .draft
            .clone()
            .unwrap_or_else(current_reader_settings);
        let palette = reader_scene_palette(settings.background, settings.theme);
        for (cells, name, label, kind, selected, slots) in [(
            [
                id!(reader_quick_pen_vermilion),
                id!(reader_quick_pen_cobalt),
                id!(reader_quick_pen_moss),
                id!(reader_quick_pen_graphite),
            ],
            id!(reader_quick_pen_name),
            id!(reader_quick_pen_label),
            ColorKind::Selection,
            settings.selection_color_slot,
            crate::settings_swatch::PEN_SLOTS,
        )] {
            for (cell, slot) in cells.into_iter().zip(slots) {
                self.paint_color_swatch(
                    cx,
                    cell,
                    kind.color(slot, palette.text),
                    selected == slot,
                    palette,
                );
            }
            self.ui
                .widget(cx, &[name])
                .set_text(cx, kind.name(selected, app_language()));
            for id in [name, label] {
                apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
            }
        }
    }
}
