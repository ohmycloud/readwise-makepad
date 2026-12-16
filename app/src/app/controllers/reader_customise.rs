//! Reader customise (aA) popover: layout, anchoring, tabs, font picker, swatches, and live apply.

use crate::app::*;

impl App {
    /// Load a macOS font into the separate preview or saved-reading style.
    /// The preview slots never change the active chapter's font before Save.
    pub(in crate::app) fn load_reader_font(
        &mut self,
        cx: &mut Cx,
        font: ReaderFont,
        preview: bool,
    ) {
        if (if preview {
            self.customise.preview_font_applied
        } else {
            self.customise.active_font_applied
        }) == Some(font)
        {
            return;
        }
        if font == ReaderFont::Original {
            if preview {
                self.customise.preview_font_applied = Some(font);
            } else {
                self.customise.active_font_applied = Some(font);
            }
            return;
        }
        let Some(files) = crate::reader_fonts::prepare_reader_font(font) else {
            ::log::warn!("Reader font {} is unavailable", font.label());
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                let normal = reader.font_standard_normal.font_family.clone();
                let italic = reader.font_standard_italic.font_family.clone();
                let bold = reader.font_standard_bold.font_family.clone();
                let bold_italic = reader.font_standard_bold_italic.font_family.clone();
                if preview {
                    reader.font_preview_normal.font_family = normal;
                    reader.font_preview_italic.font_family = italic;
                    reader.font_preview_bold.font_family = bold;
                    reader.font_preview_bold_italic.font_family = bold_italic;
                } else {
                    reader.font_active_normal.font_family = normal;
                    reader.font_active_italic.font_family = italic;
                    reader.font_active_bold.font_family = bold;
                    reader.font_active_bold_italic.font_family = bold_italic;
                }
                if !preview {
                    reader.view.redraw(cx);
                }
            }
            if preview {
                self.customise.preview_font_applied = Some(font);
            } else {
                self.customise.active_font_applied = Some(font);
            }
            return;
        };
        let regular_path = files.regular.path;
        let italic_path = files.italic.path;
        let bold_path = files.bold.path;
        let bold_italic_path = files.bold_italic.path;
        let regular_weight = files.regular.weight;
        let italic_weight = files.italic.weight;
        let bold_weight = files.bold.weight;
        let bold_italic_weight = files.bold_italic.weight;
        let mut reader = self.ui.widget(cx, ids!(chapter_list));
        if reader.borrow::<ChapterList>().is_none() {
            return;
        }
        if preview {
            script_apply_eval!(cx, reader, {
                font_preview_normal +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(regular_path)) weight: #(regular_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
                font_preview_italic +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(italic_path)) weight: #(italic_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
                font_preview_bold +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(bold_path)) weight: #(bold_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
                font_preview_bold_italic +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(bold_italic_path)) weight: #(bold_italic_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
            });
        } else {
            script_apply_eval!(cx, reader, {
                font_active_normal +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(regular_path)) weight: #(regular_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
                font_active_italic +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(italic_path)) weight: #(italic_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
                font_active_bold +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(bold_path)) weight: #(bold_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
                font_active_bold_italic +: {font_family: mod.prelude.widgets.FontFamily{
                    latin := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.file_resource(#(bold_italic_path)) weight: #(bold_italic_weight)}
                    chinese := mod.prelude.widgets.FontMember{res: mod.prelude.widgets.crate_resource("makepad_widgets:resources/LXGWWenKaiRegular.ttf")}
                }}
            });
        }
        if !preview {
            reader.redraw(cx);
        }
        if preview {
            self.customise.preview_font_applied = Some(font);
        } else {
            self.customise.active_font_applied = Some(font);
        }
    }

    fn sync_reader_appearance_button_state(&self, cx: &mut Cx, active: bool) {
        let palette = reader_scene_palette(
            *READER_BACKGROUND.read().unwrap(),
            *READER_THEME.read().unwrap(),
        );
        for id in [id!(reader_appearance_btn), id!(titlebar_appearance_btn)] {
            let widget = self.ui.widget(cx, &[id]);
            apply_reader_toolbar_button_palette(cx, widget.clone(), palette, active);
            if let Some(mut inner) = widget.as_button().borrow_mut() {
                // Modal overlay swallows FingerHoverOut when the pointer moves from
                // `aA` onto Search or elsewhere, so clear hover/focus explicitly.
                inner.animator_cut(cx, ids!(hover.off));
                inner.animator_cut(cx, ids!(focus.off));
                inner.draw_bg.redraw(cx);
            }
        }
        self.ui.widget(cx, ids!(main_window.caption_bar)).redraw(cx);
        self.ui.widget(cx, ids!(header)).redraw(cx);
    }

    pub(in crate::app) fn open_reader_customise(&mut self, cx: &mut Cx) {
        self.customise.open_dropdown = None;
        self.customise.draft = Some(current_reader_settings());
        self.customise.pending_preview_after_draw = true;
        READER_CUSTOMISE_OPEN.store(true, Ordering::Release);
        self.reader.swipe.cancel();
        if let Some(mut reader) = self
            .ui
            .widget(cx, ids!(chapter_list))
            .borrow_mut::<ChapterList>()
        {
            reader.page_turn.cancel();
            reader.pager.pending_turn = None;
        }
        self.configure_reader_customise_layout(cx);
        self.ui
            .widget(cx, ids!(reader_customise_scroll))
            .set_scroll_pos(cx, DVec2::default());
        self.ui.modal(cx, ids!(reader_customise_modal)).open(cx);
        self.sync_reader_appearance_button_state(cx, true);
        self.load_reader_font(cx, self.customise.draft.as_ref().unwrap().font, true);
        self.sync_reader_customise_controls(cx);
    }

    pub(in crate::app) fn reader_customise_popover_layout(&self, cx: &mut Cx) -> (Rect, f64) {
        let trigger_id = if self.ui.widget(cx, ids!(reader_titlebar)).visible() {
            id!(titlebar_appearance_btn)
        } else {
            id!(reader_appearance_btn)
        };
        let trigger = current_clipped_rect(cx, self.ui.widget(cx, &[trigger_id]).area());
        crate::reader_settings_panel::popover_layout(
            self.nav.responsive_window_size,
            self.nav.safe_area_insets,
            Some(trigger),
            self.customise.tab,
        )
    }

    pub(in crate::app) fn sync_reader_customise_anchor(&self, cx: &mut Cx) {
        use crate::reader_settings_panel::{font_menu_rect, ARROW_HEIGHT};
        let (rect, arrow) = self.reader_customise_popover_layout(cx);
        let arrow_rect = Rect {
            pos: rect.pos - dvec2(0.0, ARROW_HEIGHT),
            size: dvec2(rect.size.x, ARROW_HEIGHT),
        };
        let font_menu = (self.customise.open_dropdown == Some(id!(reader_customise_font_choice))
            && self
                .ui
                .widget(cx, ids!(reader_customise_font_menu))
                .visible())
        .then(|| {
            let input = current_clipped_rect(
                cx,
                self.ui
                    .widget(cx, ids!(reader_customise_font_choice))
                    .area(),
            );
            font_menu_rect(
                self.nav.responsive_window_size,
                self.nav.safe_area_insets,
                input,
            )
        });
        // Capture includes an open submenu without stretching the section card.
        let top = font_menu.map_or(arrow_rect.pos.y, |m| m.pos.y.min(arrow_rect.pos.y));
        let bottom = font_menu.map_or(rect.pos.y + rect.size.y, |m| {
            (m.pos.y + m.size.y).max(rect.pos.y + rect.size.y)
        });
        let frames: [(&[LiveId], Option<Rect>); 4] = [
            (
                ids!(reader_customise_modal.content),
                Some(Rect {
                    pos: dvec2(rect.pos.x, top),
                    size: dvec2(rect.size.x, bottom - top),
                }),
            ),
            (ids!(reader_settings_arrow_row), Some(arrow_rect)),
            (ids!(reader_customise_card), Some(rect)),
            (ids!(reader_customise_font_menu), font_menu),
        ];
        let mut changed = false;
        for (path, frame) in frames {
            let Some(frame) = frame else {
                continue;
            };
            let widget = self.ui.widget(cx, path);
            if let Some(mut view) = widget.borrow_mut::<View>() {
                if view.walk.abs_pos != Some(frame.pos)
                    || !matches!(view.walk.width, Size::Fixed(value) if value == frame.size.x)
                    || !matches!(view.walk.height, Size::Fixed(value) if value == frame.size.y)
                {
                    view.walk.abs_pos = Some(frame.pos);
                    view.walk.width = Size::Fixed(frame.size.x);
                    view.walk.height = Size::Fixed(frame.size.y);
                    view.redraw(cx);
                    changed = true;
                }
            };
        }
        let row = self.ui.widget(cx, ids!(reader_settings_arrow_row));
        if let Some(mut view) = row.borrow_mut::<View>() {
            if view.layout.padding.left != arrow - 8.0 {
                view.layout.padding.left = arrow - 8.0;
                view.redraw(cx);
                changed = true;
            }
        }
        if changed {
            let mut modal = self.ui.widget(cx, ids!(reader_customise_modal));
            script_apply_eval!(cx, modal, {});
        }
    }

    pub(in crate::app) fn configure_reader_customise_layout(&self, cx: &mut Cx) {
        if self.nav.responsive_window_size.x <= 0.0 || self.nav.responsive_window_size.y <= 0.0 {
            return;
        }
        let (rect, _) = self.reader_customise_popover_layout(cx);
        let stacked = rect.size.x < 500.0;
        self.sync_reader_customise_anchor(cx);
        let mut card = self.ui.widget(cx, ids!(reader_customise_card));
        let padding = 16.0;
        let spacing = 8.0;
        script_apply_eval!(cx, card, {padding: #(padding) spacing: #(spacing)});
        let mode_width = ((rect.size.x - padding * 2.0 - 16.0) / 3.0).max(44.0);
        for id in [
            id!(reader_mode_original),
            id!(reader_mode_quiet),
            id!(reader_mode_paper),
            id!(reader_mode_sepia),
            id!(reader_mode_calm),
            id!(reader_mode_snow),
        ] {
            let mut button = self.ui.widget(cx, &[id]);
            script_apply_eval!(cx, button, {width: #(mode_width) draw_text +: {text_style +: {font_size: 12.0}}});
        }
        let mut preview = self.ui.widget(cx, ids!(reader_preview));
        let preview_height = 140.0;
        script_apply_eval!(cx, preview, {height: #(preview_height)});
        for id in [
            id!(reader_customise_font_row),
            id!(reader_customise_size_row),
            id!(reader_quick_pen_row),
            id!(reader_customise_highlight_row),
            id!(reader_customise_line_row),
            id!(reader_customise_margin_row),
            id!(reader_customise_columns_row),
        ] {
            let row = self.ui.widget(cx, &[id]);
            if let Some(mut view) = row.borrow_mut::<View>() {
                let dropdown_row = id == id!(reader_customise_font_row);
                view.layout.flow = if stacked && !dropdown_row {
                    Flow::Down
                } else {
                    Flow::right()
                };
                view.layout.spacing = if stacked && !dropdown_row { 6.0 } else { 8.0 };
            };
        }
        for id in [
            id!(reader_quick_pen_options),
            id!(reader_customise_highlight_options),
        ] {
            let options = self.ui.widget(cx, &[id]);
            if let Some(mut view) = options.borrow_mut::<View>() {
                view.walk.width = if stacked { Size::fill() } else { Size::fit() };
                view.layout.flow = if stacked {
                    // Keep the current colour name on the swatches' centre line.
                    Flow::Right {
                        wrap: true,
                        row_align: RowAlign::Center,
                    }
                } else {
                    Flow::right()
                };
            };
        }
        for id in [
            id!(reader_customise_gloss_title),
            id!(reader_customise_size_label),
            id!(reader_quick_pen_label),
            id!(reader_customise_highlight_label),
            id!(reader_customise_line_label),
            id!(reader_customise_margin_label),
            id!(reader_customise_columns_title),
        ] {
            let mut label = self.ui.widget(cx, &[id]);
            let width = if stacked {
                Size::fill()
            } else {
                Size::Fixed(164.0)
            };
            script_apply_eval!(cx, label, {width: #(width) height: 20 padding: 0 draw_text +: {text_style +: {font_size: 11.0}}});
        }
        // Annotation controls stay beside their labels, even on phone cards.
        // Only the four swatches shrink; names retain a readable fixed column.
        let annotation = crate::reader_settings_panel::AnnotationRowLayout::new(
            rect.size.x - padding * 2.0,
            app_language() == AppLanguage::English,
        );
        let annotation_gap = crate::reader_settings_panel::AnnotationRowLayout::GAP;
        let swatch_gap = crate::reader_settings_panel::AnnotationRowLayout::SWATCH_GAP;
        for (row_id, label_id, key) in crate::reader_settings_panel::annotation_rows() {
            if let Some(mut row) = self.ui.widget(cx, &[row_id]).borrow_mut::<View>() {
                row.layout.flow = Flow::right();
                row.layout.spacing = annotation_gap;
                row.layout.align.y = 0.5;
            }
            let mut label = self.ui.widget(cx, &[label_id]);
            script_apply_eval!(cx, label, {width: #(annotation.label_width) height: #(Size::fit()) flow: #(Flow::right_wrap()) padding: 0 draw_text +: {text_style +: {font_size: 11.0}}});
            label.set_text(
                cx,
                &crate::reader_settings_panel::annotation_title(app_language(), key),
            );
        }
        for (options_id, name_id, cells) in [
            (
                id!(reader_customise_gloss_color_options),
                id!(reader_customise_gloss_color_name),
                [
                    id!(reader_customise_gloss_color_green),
                    id!(reader_customise_gloss_color_blue),
                    id!(reader_customise_gloss_color_orange),
                    id!(reader_customise_gloss_color_gray),
                ],
            ),
            (
                id!(reader_customise_gloss_bg_options),
                id!(reader_customise_gloss_bg_name),
                [
                    id!(reader_customise_gloss_bg_none),
                    id!(reader_customise_gloss_bg_gray),
                    id!(reader_customise_gloss_bg_green),
                    id!(reader_customise_gloss_bg_blue),
                ],
            ),
            (
                id!(reader_customise_word_color_options),
                id!(reader_customise_word_color_name),
                [
                    id!(reader_customise_word_color_default),
                    id!(reader_customise_word_color_green),
                    id!(reader_customise_word_color_blue),
                    id!(reader_customise_word_color_orange),
                ],
            ),
            (
                id!(reader_customise_word_bg_options),
                id!(reader_customise_word_bg_name),
                [
                    id!(reader_customise_word_bg_none),
                    id!(reader_customise_word_bg_gray),
                    id!(reader_customise_word_bg_green),
                    id!(reader_customise_word_bg_blue),
                ],
            ),
        ] {
            let mut options = self.ui.widget(cx, &[options_id]);
            script_apply_eval!(cx, options, {width: #(Size::fill()) flow: #(Flow::right()) spacing: #(swatch_gap) align: #(Align {x: 0.0, y: 0.5})});
            let mut name = self.ui.widget(cx, &[name_id]);
            script_apply_eval!(cx, name, {width: #(annotation.name_width) height: #(Size::fit()) flow: #(Flow::right_wrap())});
            for cell_id in cells {
                let mut cell = self.ui.widget(cx, &[cell_id]);
                script_apply_eval!(cx, cell, {width: #(annotation.swatch_width) height: 44});
            }
        }
        let mut value = self.ui.widget(cx, ids!(reader_customise_gloss_size_value));
        script_apply_eval!(cx, value, {width: 28 padding: 0});
        // Text controls keep the reference's label/control rows even in the
        // compact popover. At very narrow widths stack the label, not the options.
        for (row_id, label_id) in [
            (
                id!(reader_customise_size_row),
                id!(reader_customise_size_label),
            ),
            (
                id!(reader_customise_line_row),
                id!(reader_customise_line_label),
            ),
            (
                id!(reader_customise_margin_row),
                id!(reader_customise_margin_label),
            ),
            (
                id!(reader_customise_align_row),
                id!(reader_customise_align_label),
            ),
            (
                id!(reader_customise_paragraph_row),
                id!(reader_customise_paragraph_label),
            ),
            (
                id!(reader_customise_columns_row),
                id!(reader_customise_columns_title),
            ),
        ] {
            let narrow = rect.size.x < 290.0;
            if let Some(mut row) = self.ui.widget(cx, &[row_id]).borrow_mut::<View>() {
                row.layout.flow = if narrow { Flow::Down } else { Flow::right() };
                row.layout.spacing = 6.0;
            }
            let mut label = self.ui.widget(cx, &[label_id]);
            let width = if narrow {
                Size::fill()
            } else {
                Size::Fixed(64.0)
            };
            script_apply_eval!(cx, label, {width: #(width) height: 20 padding: 0 draw_text +: {text_style +: {font_size: 11.0}}});
        }
        for id in [id!(reader_customise_font_field)] {
            let mut choice = self.ui.widget(cx, &[id]);
            let width = Size::Fixed(180.0);
            script_apply_eval!(cx, choice, {width: #(width)});
        }
        // Modal owns a separate overlay draw list; invalidate it after rotation.
        let mut modal = self.ui.widget(cx, ids!(reader_customise_modal));
        script_apply_eval!(cx, modal, {});
    }

    pub(in crate::app) fn select_reader_settings_tab(
        &mut self,
        cx: &mut Cx,
        tab: ReaderSettingsTab,
    ) {
        if self.customise.draft.is_none() || self.customise.tab == tab {
            return;
        }
        if self.customise.open_dropdown.is_some() {
            self.close_reader_customise_dropdowns(cx);
        }
        // Scoped lookups only. A tab click must not build an index of every app
        // page, reapply layout scripts, load fonts, save settings or rebuild HTML.
        let panel = self.ui.widget(cx, ids!(reader_customise_card));
        self.customise.tab = tab;
        let enabled = self.customise.draft.as_ref().unwrap().gloss_enabled;
        for (id, owner) in crate::reader_settings_panel::section_widgets() {
            panel.widget(cx, &[id]).set_visible(
                cx,
                crate::reader_settings_panel::section_visible(tab, owner, id, enabled),
            );
        }
        panel
            .widget(cx, ids!(reader_customise_scroll))
            .set_scroll_pos(cx, DVec2::default());
        let settings = self.customise.draft.as_ref().unwrap();
        let palette = reader_scene_palette(settings.background, settings.theme);
        for candidate in ReaderSettingsTab::ALL {
            let selected = candidate == tab;
            let text = if selected {
                palette.text
            } else {
                palette.muted
            };
            apply_widget_paint(
                cx,
                panel.widget(cx, &[candidate.button()]),
                &[
                    (ids!(draw_text.color), text),
                    (ids!(draw_text.color_hover), text),
                    (ids!(draw_text.color_focus), text),
                    (ids!(draw_text.color_down), text),
                ],
                &[(ids!(draw_bg.border_size), if selected { 1.0 } else { 0.0 })],
            );
        }
        // Restore each tab's compact height without reapplying all control layouts.
        self.sync_customise_swatch_ripples_for_tab(cx);
        self.sync_reader_customise_anchor(cx);
        panel.redraw(cx);
    }

    pub(in crate::app) fn close_reader_customise_dropdowns(&mut self, cx: &mut Cx) {
        self.customise.font_tap.cancel();
        self.customise.open_dropdown = None;
        self.ui
            .widget(cx, ids!(reader_customise_font_menu))
            .set_visible(cx, false);
        self.sync_reader_customise_anchor(cx);
    }

    pub(in crate::app) fn close_reader_customise(&mut self, cx: &mut Cx) {
        self.close_reader_customise_dropdowns(cx);
        self.stop_customise_swatch_ripples(cx);
        READER_CUSTOMISE_OPEN.store(false, Ordering::Release);
        self.customise.draft = None;
        self.customise.pending_preview_after_draw = false;
        self.sync_reader_appearance_button_state(cx, false);
        self.ui.modal(cx, ids!(reader_customise_modal)).close(cx);
    }

    /// The aA popover is a live settings surface, not a cancel/save editor.
    pub(in crate::app) fn apply_reader_customise_live(&mut self, cx: &mut Cx) {
        let Some(settings) = self.customise.draft.clone() else {
            return;
        };
        let current = current_reader_settings();
        if settings == current {
            return;
        }
        if reader_customise_change_is_paint_only(&current, &settings) {
            *SELECTION_SLOT.write().unwrap() = settings.selection_color_slot;
            *crate::mark_span::HL_SLOT.write().unwrap() = settings.highlight_color_slot;
            self.refresh_swatches(cx);
            self.ui.redraw(cx);
        } else {
            self.apply_reader_settings_live(cx, settings);
        }
        // Keep the working projection synchronized with normalization and reload.
        self.customise.draft = Some(current_reader_settings());
        self.persist_reader_settings(cx);
        self.sync_reader_customise_controls(cx);
    }

    pub(in crate::app) fn dismiss_reader_customise_dropdowns_outside(
        &mut self,
        cx: &mut Cx,
        abs: DVec2,
    ) -> bool {
        if self.customise.draft.is_none() || self.customise.tab != ReaderSettingsTab::Text {
            return false;
        }
        // Only the owned font menu remains. Consume an outside press so
        // dismissing it cannot also activate a text-setting capsule beneath it.
        if let Some(active_id) = self.customise.open_dropdown {
            let control = self.ui.widget(cx, &[active_id]).area().rect(cx);
            let menu = current_clipped_rect(
                cx,
                self.ui.widget(cx, ids!(reader_customise_font_menu)).area(),
            );
            if control.contains(abs) {
                self.close_reader_customise_dropdowns(cx);
                return true;
            }
            if menu.contains(abs) {
                return false;
            }
            self.close_reader_customise_dropdowns(cx);
            // Segment taps intentionally dismiss the popup AND switch sections.
            // Other outside presses still only dismiss, preserving touch safety.
            if ReaderSettingsTab::ALL.into_iter().any(|tab| {
                current_clipped_rect(cx, self.ui.widget(cx, &[tab.button()]).area()).contains(abs)
            }) {
                return false;
            }
            return true;
        }
        // The owned font menu opens on a completed tap, not on pointer-down.
        false
    }

    pub(in crate::app) fn sync_reader_customise_highlighter(
        &self,
        cx: &mut Cx,
        settings: &ReaderSettings,
    ) {
        self.reader_controls()
            .sync_reader_customise_highlighter(cx, settings);
    }
    pub(in crate::app) fn sync_reader_customise_controls(&self, cx: &mut Cx) {
        self.reader_controls().sync_reader_customise_controls(cx);
    }

    pub(in crate::app) fn handle_reader_text_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.customise.tab != ReaderSettingsTab::Text || self.customise.draft.is_none() {
            return;
        }
        let mut changed = false;
        for (id, _, choice) in crate::reader_settings_panel::text_choices() {
            if self.ui.button(cx, &[id]).clicked(actions) {
                choice.apply(self.customise.draft.as_mut().unwrap());
                changed = true;
            }
        }
        for (id, delta) in [
            (id!(reader_customise_size_minus), -1.0),
            (id!(reader_customise_size_plus), 1.0),
        ] {
            if self.ui.button(cx, &[id]).clicked(actions) {
                let draft = self.customise.draft.as_mut().unwrap();
                draft.font_size = Some(
                    (draft.font_size.unwrap_or(READER_FONT_DEFAULT) + delta)
                        .clamp(READER_FONT_MIN, READER_FONT_MAX),
                );
                changed = true;
            }
        }
        if self
            .ui
            .button(cx, ids!(reader_customise_text_reset))
            .clicked(actions)
        {
            self.customise.draft.as_mut().unwrap().reset_text();
            changed = true;
        }
        if changed {
            self.sync_reader_customise_controls(cx);
        }
    }

    pub(in crate::app) fn handle_reader_entry_and_customise_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(nav_library)).clicked(actions)
            || controls
                .button(cx, ids!(mobile_nav_library))
                .clicked(actions)
            || controls.button(cx, ids!(reading_browse)).clicked(actions)
        {
            if self.nav.on_reader_page {
                self.stop_reading_timer(cx, false);
            }
            self.library.tag_filter = None;
            self.activate_page(cx, AppPage::Library);
            // The library page or its PortalList may only be instantiated when
            // entering it after a mobile responsive transition.
            self.refresh_shelf_projection(cx);
            if cfg!(any(target_os = "android", target_os = "ios")) {
                self.nav.pending_ui_projection_after_draw = true;
            }
        }
        if controls.button(cx, ids!(reader_back_btn)).clicked(actions)
            || controls
                .button(cx, ids!(titlebar_back_btn))
                .clicked(actions)
        {
            self.stop_reading_timer(cx, false);
            self.activate_page(cx, AppPage::Library);
            self.refresh_shelf_projection(cx);
        }
        if controls
            .button(cx, ids!(reader_appearance_btn))
            .clicked(actions)
            || controls
                .button(cx, ids!(titlebar_appearance_btn))
                .clicked(actions)
        {
            self.close_reader_info_popup(cx);
            self.open_reader_customise(cx);
        }
        if controls
            .button(cx, ids!(reader_bookmark_btn))
            .clicked(actions)
            || controls
                .button(cx, ids!(reader_bookmark_filled_btn))
                .clicked(actions)
            || controls
                .button(cx, ids!(titlebar_bookmark_btn))
                .clicked(actions)
            || controls
                .button(cx, ids!(titlebar_bookmark_filled_btn))
                .clicked(actions)
        {
            self.toggle_reader_bookmark(cx);
        }
        for (id, background) in crate::reader_settings_panel::theme_modes() {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.background = background;
                }
            }
        }
        for tab in crate::reader_settings_panel::ReaderSettingsTab::ALL {
            if controls.button(cx, &[tab.button()]).clicked(actions)
                && self.customise.draft.is_some()
                && self.customise.tab != tab
            {
                self.select_reader_settings_tab(cx, tab);
            }
        }
        for (id, slot) in [
            id!(reader_quick_pen_vermilion),
            id!(reader_quick_pen_cobalt),
            id!(reader_quick_pen_moss),
            id!(reader_quick_pen_graphite),
        ]
        .into_iter()
        .zip(crate::settings_swatch::PEN_SLOTS)
        {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.selection_color_slot = slot;
                    self.sync_reader_customise_controls(cx);
                }
            }
        }
        if controls.modal(cx, ids!(reader_customise_modal)).dismissed(actions)
            // The pinned Modal emits Dismissed on its content UID. Reconcile
            // native closure too, so overlay/Back/Escape dismissal cannot
            // leave a detached live projection and a locked reading surface.
            || (self.customise.draft.is_some()
                && !controls.modal(cx, ids!(reader_customise_modal)).is_open())
        {
            self.close_reader_customise(cx);
        }
        if controls
            .button(cx, ids!(reader_customise_font_choice))
            .clicked(actions)
            && self.customise.font_tap.allows_click()
            && self.customise.draft.is_some()
        {
            self.customise.open_dropdown = Some(id!(reader_customise_font_choice));
            controls
                .widget(cx, ids!(reader_customise_font_menu))
                .set_visible(cx, true);
            controls
                .widget(cx, ids!(reader_customise_font_scroll))
                .set_scroll_pos(cx, DVec2::default());
            self.sync_reader_customise_anchor(cx);
        }
        for (id, font) in crate::reader_settings_panel::font_option_ids()
            .into_iter()
            .zip(ReaderFont::ALL)
        {
            if controls.button(cx, &[id]).clicked(actions)
                && self.customise.font_tap.allows_click()
                && self.customise.open_dropdown == Some(id!(reader_customise_font_choice))
            {
                self.close_reader_customise_dropdowns(cx);
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.font = font;
                    self.load_reader_font(cx, font, true);
                    self.sync_reader_customise_controls(cx);
                }
            }
        }
        let mut highlight_changed = false;
        for (id, slot) in [
            id!(reader_customise_highlight_yellow),
            id!(reader_customise_highlight_green),
            id!(reader_customise_highlight_blue),
            id!(reader_customise_highlight_pink),
        ]
        .into_iter()
        .zip(crate::mark_span::MARKER_SLOTS)
        {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.highlight_color_slot = slot;
                    highlight_changed = true;
                }
            }
        }
        if highlight_changed {
            if let Some(draft) = self.customise.draft.as_ref() {
                self.sync_reader_customise_highlighter(cx, draft);
            }
        }
        let mut gloss_preview_changed = false;
        if let Some(enabled) = controls
            .check_box(cx, ids!(reader_customise_gloss_enable))
            .changed(actions)
        {
            if let Some(draft) = self.customise.draft.as_mut() {
                draft.gloss_enabled = enabled;
                gloss_preview_changed = true;
            }
        }
        for (id, slot) in [
            (id!(reader_customise_gloss_color_green), 0),
            (id!(reader_customise_gloss_color_blue), 1),
            (id!(reader_customise_gloss_color_orange), 2),
            (id!(reader_customise_gloss_color_gray), 3),
        ] {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.gloss_color_slot = slot;
                    gloss_preview_changed = true;
                }
            }
        }
        for (id, slot) in [
            (id!(reader_customise_gloss_bg_none), 0),
            (id!(reader_customise_gloss_bg_gray), 1),
            (id!(reader_customise_gloss_bg_green), 2),
            (id!(reader_customise_gloss_bg_blue), 3),
        ] {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.gloss_background_slot = slot;
                    gloss_preview_changed = true;
                }
            }
        }
        for (id, slot) in [
            (id!(reader_customise_word_color_default), 0),
            (id!(reader_customise_word_color_green), 1),
            (id!(reader_customise_word_color_blue), 2),
            (id!(reader_customise_word_color_orange), 3),
        ] {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.word_color_slot = slot;
                    gloss_preview_changed = true;
                }
            }
        }
        for (id, slot) in [
            (id!(reader_customise_word_bg_none), 0),
            (id!(reader_customise_word_bg_gray), 1),
            (id!(reader_customise_word_bg_green), 2),
            (id!(reader_customise_word_bg_blue), 3),
        ] {
            if controls.button(cx, &[id]).clicked(actions) {
                if let Some(draft) = self.customise.draft.as_mut() {
                    draft.word_background_slot = slot;
                    gloss_preview_changed = true;
                }
            }
        }
        if gloss_preview_changed {
            self.sync_reader_customise_controls(cx);
        }
        let size_value = controls
            .slider(cx, ids!(reader_customise_size_slider))
            .slided(actions);
        let gloss_size_value = controls
            .slider(cx, ids!(reader_customise_gloss_size_slider))
            .slided(actions);
        if let Some(draft) = self.customise.draft.as_mut() {
            let mut changed = false;
            if let Some(value) = size_value {
                // The drawn thumb stops short of the widget edge; keep both
                // endpoints reachable without swallowing the first step.
                let edge = (READER_FONT_MAX - READER_FONT_MIN) as f64 * 0.05;
                let size = if value <= READER_FONT_MIN as f64 + edge {
                    READER_FONT_MIN
                } else if value >= READER_FONT_MAX as f64 - edge {
                    READER_FONT_MAX
                } else {
                    value.round() as f32
                };
                draft.font_size = Some(size.clamp(READER_FONT_MIN, READER_FONT_MAX));
                changed = true;
            }
            if let Some(value) = gloss_size_value {
                let edge = (12.0 - 6.0) * 0.05;
                let size = if value <= 6.0 + edge {
                    6.0
                } else if value >= 12.0 - edge {
                    12.0
                } else {
                    (value * 2.0).round() / 2.0
                };
                draft.gloss_font_size = (size as f32).clamp(6.0, 12.0);
                changed = true;
            }
            if changed {
                self.sync_reader_customise_controls(cx);
            }
        }
        if controls
            .button(cx, ids!(reader_customise_reset))
            .clicked(actions)
        {
            if let Some(draft) = self.customise.draft.as_mut() {
                let default = ReaderSettings::default();
                draft.theme = default.theme;
                draft.background = default.background;
                draft.columns = default.columns;
                draft.font = default.font;
                draft.bold_text = default.bold_text;
                draft.spacing = default.spacing;
                draft.character_spacing = default.character_spacing;
                draft.word_spacing = default.word_spacing;
                draft.margin = default.margin;
                draft.justify_text = default.justify_text;
                draft.text_width = default.text_width;
                draft.indent_paragraphs = default.indent_paragraphs;
                draft.font_size = default.font_size;
                draft.gloss_enabled = default.gloss_enabled;
                draft.gloss_font_size = default.gloss_font_size;
                draft.gloss_color_slot = default.gloss_color_slot;
                draft.gloss_background_slot = default.gloss_background_slot;
                draft.word_color_slot = default.word_color_slot;
                draft.word_background_slot = default.word_background_slot;
                draft.highlight_color_slot = default.highlight_color_slot;
                self.sync_reader_customise_controls(cx);
            }
        }
        if self.customise.tab == ReaderSettingsTab::Annotations
            && controls
                .button(cx, ids!(reader_customise_annotations_reset))
                .clicked(actions)
        {
            if let Some(draft) = self.customise.draft.as_mut() {
                draft.reset_annotations();
                self.sync_reader_customise_controls(cx);
            }
        }
        self.handle_reader_text_actions(cx, actions);
        self.apply_reader_customise_live(cx);
    }
}
