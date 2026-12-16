//! `ReaderControls` UI projection sync for the reader customise (aA) popover.

use crate::app::*;

impl ReaderControls<'_> {
    pub(in crate::app) fn sync_reader_customise_annotation_colors(
        &self,
        cx: &mut Cx,
        settings: &ReaderSettings,
    ) {
        let palette = reader_scene_palette(settings.background, settings.theme);
        for (cells, name, label, kind, selected) in [
            (
                [
                    id!(reader_customise_gloss_color_green),
                    id!(reader_customise_gloss_color_blue),
                    id!(reader_customise_gloss_color_orange),
                    id!(reader_customise_gloss_color_gray),
                ],
                id!(reader_customise_gloss_color_name),
                id!(reader_customise_gloss_color_label),
                ColorKind::Gloss,
                settings.gloss_color_slot,
            ),
            (
                [
                    id!(reader_customise_gloss_bg_none),
                    id!(reader_customise_gloss_bg_gray),
                    id!(reader_customise_gloss_bg_green),
                    id!(reader_customise_gloss_bg_blue),
                ],
                id!(reader_customise_gloss_bg_name),
                id!(reader_customise_gloss_bg_label),
                ColorKind::Background,
                settings.gloss_background_slot,
            ),
            (
                [
                    id!(reader_customise_word_color_default),
                    id!(reader_customise_word_color_green),
                    id!(reader_customise_word_color_blue),
                    id!(reader_customise_word_color_orange),
                ],
                id!(reader_customise_word_color_name),
                id!(reader_customise_word_color_label),
                ColorKind::Word,
                settings.word_color_slot,
            ),
            (
                [
                    id!(reader_customise_word_bg_none),
                    id!(reader_customise_word_bg_gray),
                    id!(reader_customise_word_bg_green),
                    id!(reader_customise_word_bg_blue),
                ],
                id!(reader_customise_word_bg_name),
                id!(reader_customise_word_bg_label),
                ColorKind::Background,
                settings.word_background_slot,
            ),
        ] {
            for (slot, cell) in cells.into_iter().enumerate() {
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

    pub(in crate::app) fn sync_reader_customise_tabs(
        &self,
        cx: &mut Cx,
        settings: &ReaderSettings,
    ) {
        use crate::reader_settings_panel::{section_visible, section_widgets, ReaderSettingsTab};
        let palette = reader_scene_palette(settings.background, settings.theme);
        for (id, owner) in section_widgets() {
            self.ui.widget(cx, &[id]).set_visible(
                cx,
                section_visible(self.customise.tab, owner, id, settings.gloss_enabled),
            );
        }
        // Draft theme previews belong to the panel, never the underlying book.
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(reader_settings_arrow)),
            palette.surface,
            palette.border,
        );
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(reader_customise_card)),
            palette.surface,
            palette.border,
        );
        for id in [
            id!(reader_customise_gloss_title),
            id!(reader_customise_gloss_enable),
            id!(reader_customise_size_value),
            id!(reader_customise_gloss_size_value),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.text);
        }
        for id in [
            id!(reader_customise_columns_title),
            id!(reader_customise_font_label),
            id!(reader_customise_size_label),
            id!(reader_customise_gloss_size_label),
            id!(reader_customise_line_label),
            id!(reader_customise_margin_label),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
        for id in [
            id!(reader_customise_reset),
            id!(reader_customise_font_choice),
        ] {
            apply_reader_button_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        for id in [
            id!(reader_customise_size_slider),
            id!(reader_customise_gloss_size_slider),
        ] {
            apply_slider_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        // CheckBox mixes active colours after its ordinary label/background.
        // Project those too when previewing a draft theme without scene reload.
        let text = palette.text;
        let field = palette.field;
        let hover = palette.hover;
        let border = palette.border;
        let accent = palette.accent;
        for id in [id!(reader_customise_gloss_enable)] {
            apply_widget_paint(
                cx,
                self.ui.widget(cx, &[id]),
                &[
                    (ids!(draw_text.color_active), text),
                    (ids!(draw_bg.color), field),
                    (ids!(draw_bg.color_active), field),
                    (ids!(draw_bg.color_hover), hover),
                    (ids!(draw_bg.color_focus), hover),
                    (ids!(draw_bg.color_down), hover),
                    (ids!(draw_bg.border_color), border),
                    (ids!(draw_bg.border_color_active), accent),
                    (ids!(draw_bg.border_color_hover), border),
                    (ids!(draw_bg.border_color_focus), border),
                    (ids!(draw_bg.border_color_down), border),
                    (ids!(draw_bg.mark_color_active), accent),
                ],
                &[],
            );
        }
        let dark = palette.text.x + palette.text.y + palette.text.z > 1.5;
        let track = if dark {
            palette.field
        } else {
            Vec4f::from_u32(0xf0f0_eeff)
        };
        let capsule = if dark {
            palette.hover
        } else {
            Vec4f::from_u32(0xffff_ffff)
        };
        apply_widget_paint(
            cx,
            self.ui.widget(cx, ids!(reader_settings_segments)),
            &[(ids!(draw_bg.color), track)],
            &[],
        );
        for tab in ReaderSettingsTab::ALL {
            let selected = if self.customise.tab == tab { 1.0 } else { 0.0 };
            let text = if selected > 0.5 {
                palette.text
            } else {
                palette.muted
            };
            let focus = palette.accent;
            let button = self.ui.widget(cx, &[tab.button()]);
            button.set_text(cx, tr(tab.label_key()));
            apply_widget_paint(
                cx,
                button,
                &[
                    (ids!(draw_bg.color), capsule),
                    (ids!(draw_bg.border_color), focus),
                    (ids!(draw_text.color), text),
                    (ids!(draw_text.color_hover), text),
                    (ids!(draw_text.color_focus), text),
                    (ids!(draw_text.color_down), text),
                ],
                &[(ids!(draw_bg.border_size), selected)],
            );
        }
        self.ui.widget(cx, ids!(reader_customise_card)).redraw(cx);
    }

    pub(in crate::app) fn sync_reader_customise_font_labels(&self, cx: &mut Cx, font: ReaderFont) {
        self.ui
            .widget(cx, ids!(reader_customise_font_choice))
            .set_text(cx, font.label());
        let settings = self
            .customise
            .draft
            .clone()
            .unwrap_or_else(current_reader_settings);
        let palette = reader_scene_palette(settings.background, settings.theme);
        apply_reader_button_palette(
            cx,
            self.ui.widget(cx, ids!(reader_customise_font_choice)),
            palette,
        );
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(reader_customise_font_caret)),
            palette.text,
            palette.text,
        );
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(reader_customise_font_menu)),
            palette.surface,
            palette.border,
        );
        for (id, option) in crate::reader_settings_panel::font_option_ids()
            .into_iter()
            .zip(ReaderFont::ALL)
        {
            let button = self.ui.widget(cx, &[id]);
            button.set_text(cx, option.label());
            let selected = if font == option { 1.0 } else { 0.0 };
            apply_widget_paint(
                cx,
                button,
                &[
                    (ids!(draw_bg.color), palette.surface),
                    (ids!(draw_bg.color_hover), palette.hover),
                    (ids!(draw_bg.color_down), palette.pressed),
                    (ids!(draw_bg.border_color), palette.accent),
                    (ids!(draw_text.color), palette.text),
                    (ids!(draw_text.color_hover), palette.text),
                    (ids!(draw_text.color_down), palette.text),
                    (ids!(draw_text.color_focus), palette.text),
                ],
                &[(ids!(draw_bg.border_size), selected)],
            );
        }
    }

    pub(in crate::app) fn sync_reader_customise_highlighter(
        &self,
        cx: &mut Cx,
        settings: &ReaderSettings,
    ) {
        let palette = reader_scene_palette(settings.background, settings.theme);
        let cells = [
            id!(reader_customise_highlight_yellow),
            id!(reader_customise_highlight_green),
            id!(reader_customise_highlight_blue),
            id!(reader_customise_highlight_pink),
        ];
        for (id, slot) in cells.into_iter().zip(crate::mark_span::MARKER_SLOTS) {
            self.paint_color_swatch(
                cx,
                id,
                ColorKind::Highlight.color(slot, palette.text),
                settings.highlight_color_slot == slot,
                palette,
            );
        }
        self.ui
            .widget(cx, ids!(reader_customise_highlight_name))
            .set_text(
                cx,
                ColorKind::Highlight.name(settings.highlight_color_slot, app_language()),
            );
        for id in [
            id!(reader_customise_highlight_label),
            id!(reader_customise_highlight_name),
        ] {
            apply_reader_label_palette(cx, self.ui.widget(cx, &[id]), palette.muted);
        }
    }

    pub(in crate::app) fn sync_reader_text_segments(&self, cx: &mut Cx, settings: &ReaderSettings) {
        let palette = reader_scene_palette(settings.background, settings.theme);
        for id in [
            id!(reader_customise_line_controls),
            id!(reader_customise_margin_controls),
            id!(reader_customise_align_controls),
            id!(reader_customise_paragraph_controls),
            id!(reader_customise_columns_controls),
        ] {
            apply_reader_surface_palette(
                cx,
                self.ui.widget(cx, &[id]),
                palette.field,
                palette.field,
            );
        }
        for (id, key, choice) in crate::reader_settings_panel::text_choices() {
            let selected = choice.selected(settings);
            let text = if selected {
                palette.text
            } else {
                palette.muted
            };
            let widget = self.ui.widget(cx, &[id]);
            widget.set_text(cx, tr(key));
            apply_widget_paint(
                cx,
                widget,
                &[
                    (ids!(draw_bg.color), palette.surface),
                    (ids!(draw_bg.border_color), palette.accent),
                    (ids!(draw_text.color), text),
                    (ids!(draw_text.color_hover), text),
                    (ids!(draw_text.color_focus), text),
                    (ids!(draw_text.color_down), text),
                ],
                &[(ids!(draw_bg.border_size), if selected { 1.0 } else { 0.0 })],
            );
        }
        for (id, key) in [
            (id!(reader_customise_line_label), "reader_line_spacing"),
            (id!(reader_customise_margin_label), "reader_text_width"),
            (id!(reader_customise_align_label), "reader_text_align"),
            (id!(reader_customise_columns_title), "reader_columns"),
            (
                id!(reader_customise_paragraph_label),
                "reader_text_paragraphs",
            ),
        ] {
            let widget = self.ui.widget(cx, &[id]);
            widget.set_text(cx, tr(key));
            apply_reader_label_palette(cx, widget, palette.muted);
        }
        for id in [
            id!(reader_customise_size_minus),
            id!(reader_customise_size_plus),
            id!(reader_customise_text_reset),
            id!(reader_customise_annotations_reset),
        ] {
            apply_reader_button_palette(cx, self.ui.widget(cx, &[id]), palette);
        }
        for id in [
            id!(reader_customise_size_minus),
            id!(reader_customise_size_plus),
            id!(reader_customise_text_reset),
            id!(reader_customise_annotations_reset),
        ] {
            apply_widget_paint(
                cx,
                self.ui.widget(cx, &[id]),
                &[
                    (ids!(draw_bg.color), palette.surface),
                    (ids!(draw_bg.border_color), palette.surface),
                ],
                &[],
            );
        }
        self.ui
            .widget(cx, ids!(reader_customise_text_reset))
            .set_text(cx, tr("reader_text_reset"));
        self.ui
            .widget(cx, ids!(reader_customise_annotations_reset))
            .set_text(cx, tr("reader_annotations_reset"));
    }

    pub(in crate::app) fn sync_reader_customise_controls(&self, cx: &mut Cx) {
        let settings = self
            .customise
            .draft
            .clone()
            .unwrap_or_else(current_reader_settings);
        let background = settings.background;
        let palette = reader_scene_palette(background, settings.theme);
        self.sync_reader_customise_tabs(cx, &settings);
        self.sync_reader_mode_controls(cx, settings.background);
        self.sync_reader_quick_colors(cx);
        self.sync_reader_customise_highlighter(cx, &settings);
        self.sync_reader_customise_annotation_colors(cx, &settings);
        let font = settings.font;
        let columns = settings.columns;
        let spacing = settings.spacing;
        let size = settings.font_size.unwrap_or(READER_FONT_DEFAULT);
        let character = settings.character_spacing;
        let word = settings.word_spacing;
        let margin = settings.margin;
        self.ui
            .label(cx, ids!(reader_customise_size_value))
            .set_text(cx, &format!("{size:.0}"));
        self.ui
            .slider(cx, ids!(reader_customise_size_slider))
            .set_value(cx, size as f64);
        self.ui
            .check_box(cx, ids!(reader_customise_gloss_enable))
            .set_active(cx, settings.gloss_enabled, Animate::No);
        self.ui
            .label(cx, ids!(reader_customise_gloss_size_value))
            .set_text(cx, &format!("{:.1}", settings.gloss_font_size));
        self.ui
            .slider(cx, ids!(reader_customise_gloss_size_slider))
            .set_value(cx, settings.gloss_font_size as f64);
        self.sync_reader_text_segments(cx, &settings);
        self.sync_reader_customise_font_labels(cx, font);
        apply_reader_surface_palette(
            cx,
            self.ui.widget(cx, ids!(reader_preview)),
            palette.surface,
            palette.border,
        );
        apply_reader_label_palette(
            cx,
            self.ui.widget(cx, ids!(reader_preview_heading)),
            palette.text,
        );
        let two_columns =
            reader_customise_rect(self.nav.responsive_window_size, self.nav.safe_area_insets)
                .size
                .x
                >= 500.0
                && match columns {
                    ReaderColumns::One => false,
                    ReaderColumns::Two => true,
                    ReaderColumns::Auto => self
                        .ui
                        .widget(cx, ids!(chapter_list))
                        .borrow::<ChapterList>()
                        .is_some_and(|reader| reader.pager.layout.count > 1),
                };
        self.ui
            .widget(cx, ids!(reader_preview_second_column))
            .set_visible(cx, two_columns);
        crate::ruby_word::set_preview_appearance(&settings);
        let (first_body, second_body) = if two_columns {
            sample_chapter::build_glossed_preview(settings.gloss_enabled, true)
        } else {
            (
                crate::reader_settings_panel::gloss_preview(settings.gloss_enabled),
                String::new(),
            )
        };
        if let Some(mut columns_view) = self
            .ui
            .widget(cx, ids!(reader_preview_columns))
            .borrow_mut::<View>()
        {
            columns_view.layout.padding.top = 0.0;
            columns_view.redraw(cx);
        }
        if let Some(mut preview) = self
            .ui
            .widget(cx, ids!(reader_preview))
            .borrow_mut::<View>()
        {
            let inset = (ReaderSettings::margin_pixels(margin) * 0.3).clamp(8.0, 24.0) as f64;
            preview.layout.padding = Inset {
                left: inset,
                right: inset,
                top: 12.0,
                bottom: 12.0,
            };
            preview.redraw(cx);
        }
        let preview_families = self
            .ui
            .widget(cx, ids!(chapter_list))
            .borrow::<ChapterList>()
            .map(|reader| match font == ReaderFont::Original {
                false => [
                    reader.font_preview_normal.font_family.clone(),
                    reader.font_preview_bold.font_family.clone(),
                    reader.font_preview_italic.font_family.clone(),
                    reader.font_preview_bold_italic.font_family.clone(),
                ],
                true => [
                    reader.font_standard_normal.font_family.clone(),
                    reader.font_standard_bold.font_family.clone(),
                    reader.font_standard_italic.font_family.clone(),
                    reader.font_standard_bold_italic.font_family.clone(),
                ],
            });
        for (id, body) in [
            (id!(reader_preview_text), first_body.as_str()),
            (id!(reader_preview_text_second), second_body.as_str()),
        ] {
            if let Some(mut html) = self.ui.widget(cx, &[id]).borrow_mut::<Html>() {
                if html.body.as_ref() != body {
                    html.text_flow.clear_items();
                    html.set_text(cx, body);
                }
                let flow = &mut html.text_flow;
                flow.font_size = size;
                flow.font_color = palette.text;
                flow.draw_text.color = palette.text;
                let line_spacing = spacing.plain_line_spacing();
                for (index, style) in [
                    &mut flow.text_style_normal,
                    &mut flow.text_style_bold,
                    &mut flow.text_style_italic,
                    &mut flow.text_style_bold_italic,
                ]
                .into_iter()
                .enumerate()
                {
                    style.line_spacing = line_spacing;
                    style.letter_spacing = character;
                    style.word_spacing = word;
                    style.justify = settings.justify_text;
                    if let Some(families) = &preview_families {
                        let index = if settings.bold_text && index == 0 {
                            1
                        } else if settings.bold_text && index == 2 {
                            3
                        } else {
                            index
                        };
                        style.font_family = families[index].clone();
                    }
                }
                html.redraw(cx);
            }
        }
    }
}
