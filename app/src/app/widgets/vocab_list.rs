//! Vocabulary book list widget (`VocabList`) and card template.

use crate::app::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let VocabCardButton = ButtonFlatter{
        padding: Inset{left: 7 right: 7 top: 5 bottom: 5}
        margin: 0
        draw_text.text_style.font_size: 10
    }

    let VocabCardTemplate = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 6 padding: Inset{left: 12 right: 12 top: 10 bottom: 10}
        new_batch: true
        draw_bg.color: theme.color_bg_container
        draw_bg.border_radius: 8.0
        vocab_card_top := View{
            width: Fill height: Fit
            flow: Right spacing: 10
            align: Align{y: 0.5}
            vocab_word := Label{
                width: Fill height: Fit
                text: ""
                draw_text.text_style.font_size: 15
            }
            vocab_status := Label{
                width: Fit height: Fit
                text: ""
                draw_text.color: theme.color_highlight
                draw_text.text_style.font_size: 9
            }
        }
        vocab_gloss := Label{
            width: Fill height: Fit
            text: ""
            draw_text.color: theme.color_text
            draw_text.text_style.font_size: 11
        }
        vocab_context := Label{
            width: Fill height: Fit
            text: ""
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
        vocab_card_bottom := View{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true} spacing: 6
            align: Align{y: 0.5}
            vocab_meta := Label{
                width: Fit height: Fit
                text: ""
                draw_text.color: theme.color_label_inner_disabled
                draw_text.text_style.font_size: 9.5
            }
            vocab_actions := View{
                width: Fit height: Fit
                flow: Right spacing: 5
                align: Align{y: 0.5}
                vocab_speak := VocabCardButton{text: "发音"}
                vocab_review := VocabCardButton{text: "复习"}
                vocab_toggle := VocabCardButton{text: "标为掌握"}
                vocab_remove := VocabCardButton{text: "移除"}
            }
        }
    }

    mod.widgets.VocabListBase = #(VocabList::register_widget(vm))
    mod.widgets.VocabList = set_type_default() do mod.widgets.VocabListBase{
        width: Fill height: Fill
        list := PortalList{
            width: Fill height: Fill
            spacing: 8
            padding: Inset{right: 4 bottom: 12}
            scroll_bar: ScrollBar{
                draw_bg +: {
                    // The default scrollbar track is an opaque light gray;
                    // let the reading surface show through instead.
                    color: #0000
                    color_hover: #x66877c88
                    color_drag: #x4f776cbb
                    border_color: #0000
                    border_color_hover: #0000
                    border_color_drag: #0000
                }
            }
            VocabCard := VocabCardTemplate{}
            VocabCardAlternate := VocabCardTemplate{}
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct VocabList {
    #[deref]
    pub view: View,
    #[rust]
    pub projection_revision: usize,
    #[rust]
    pub alternate_template: bool,
    #[rust]
    pub last_style: Option<(AppLanguage, ReaderBackground, ReaderTheme, u64)>,
}

impl Widget for VocabList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let projection = VOCAB_VISIBLE.read().unwrap();
        let language = *APP_LANGUAGE.read().unwrap();
        let background = *READER_BACKGROUND.read().unwrap();
        let theme = *READER_THEME.read().unwrap();
        let theme_version = ACTIVE_THEME_VERSION.load(Ordering::Relaxed);
        let style = (language, background, theme, theme_version);
        let style_changed = self.last_style != Some(style);
        let palette = current_scene_palette();
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, projection.entries.len());
                let projection_changed = self.projection_revision != projection.revision;
                if projection_changed {
                    list.set_first_id_and_scroll(0, 0.0);
                    self.projection_revision = projection.revision;
                }
                if projection_changed || style_changed {
                    // Script reload can reset a cached card's measured height.
                    // Recreate visible cards on the next draw.
                    self.alternate_template = !self.alternate_template;
                }
                let template = if self.alternate_template {
                    id!(VocabCardAlternate)
                } else {
                    id!(VocabCard)
                };
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(entry) = projection.entry_for_item_id(item_id) else {
                        continue;
                    };
                    let (item, existed) = list.item_with_existed(cx, item_id, template);
                    if !existed || style_changed {
                        let heading = if entry.word.eq_ignore_ascii_case(&entry.lemma) {
                            entry.word.clone()
                        } else {
                            format!("{} · {}", entry.word, entry.lemma)
                        };
                        item.label(cx, ids!(vocab_word)).set_text(cx, &heading);
                        item.label(cx, ids!(vocab_status)).set_text(
                            cx,
                            if entry.status == "mastered" {
                                crate::i18n::text(language, "mastered")
                            } else {
                                crate::i18n::text(language, "learning")
                            },
                        );
                        item.label(cx, ids!(vocab_gloss)).set_text(
                            cx,
                            entry
                                .gloss
                                .as_deref()
                                .filter(|gloss| !gloss.trim().is_empty())
                                .unwrap_or(if language == AppLanguage::English {
                                    "No definition"
                                } else {
                                    "暂无释义"
                                }),
                        );
                        let context = entry
                            .context_sentence
                            .as_deref()
                            .filter(|context| !context.trim().is_empty());
                        item.widget(cx, ids!(vocab_context))
                            .set_visible(cx, context.is_some());
                        item.label(cx, ids!(vocab_context))
                            .set_text(cx, context.unwrap_or(""));
                        let level = entry
                            .level
                            .filter(|level| *level > 0)
                            .map(|level| format!("L{level}"))
                            .unwrap_or_else(|| {
                                if language == AppLanguage::English {
                                    "Unlisted".to_string()
                                } else {
                                    "词表外".to_string()
                                }
                            });
                        item.label(cx, ids!(vocab_meta)).set_text(
                            cx,
                            &if language == AppLanguage::English {
                                format!("{level} · Reviewed {} times", entry.review_count)
                            } else {
                                format!("{level} · 已复习 {} 次", entry.review_count)
                            },
                        );
                        item.button(cx, ids!(vocab_toggle)).set_text(
                            cx,
                            if entry.status == "mastered" {
                                crate::i18n::text(language, "keep_learning")
                            } else {
                                crate::i18n::text(language, "mark_mastered")
                            },
                        );
                        item.widget(cx, ids!(vocab_speak))
                            .set_text(cx, crate::i18n::text(language, "speak"));
                        item.widget(cx, ids!(vocab_review))
                            .set_text(cx, crate::i18n::text(language, "review"));
                        item.widget(cx, ids!(vocab_remove))
                            .set_text(cx, crate::i18n::text(language, "remove"));
                        item.widget(cx, ids!(vocab_card_bottom))
                            .set_visible(cx, true);
                        apply_reader_surface_palette(
                            cx,
                            item.clone(),
                            palette.surface,
                            palette.border,
                        );
                        let vocab_word = item.widget(cx, ids!(vocab_word));
                        let vocab_status = item.widget(cx, ids!(vocab_status));
                        let vocab_gloss = item.widget(cx, ids!(vocab_gloss));
                        let vocab_context = item.widget(cx, ids!(vocab_context));
                        let vocab_meta = item.widget(cx, ids!(vocab_meta));
                        apply_reader_label_palette(cx, vocab_word, palette.text);
                        apply_reader_label_palette(cx, vocab_status, palette.accent);
                        apply_reader_label_palette(cx, vocab_gloss, palette.text);
                        apply_reader_label_palette(cx, vocab_context, palette.muted);
                        apply_reader_label_palette(cx, vocab_meta, palette.muted);
                        for id in [
                            id!(vocab_speak),
                            id!(vocab_review),
                            id!(vocab_toggle),
                            id!(vocab_remove),
                        ] {
                            let button = item.widget(cx, &[id]);
                            apply_reader_button_palette(cx, button, palette);
                        }
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        self.last_style = Some(style);
        if style_changed {
            cx.cx.redraw_all();
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if matches!(event, Event::LiveEdit | Event::ScriptReapply) {
            self.last_style = None;
        }
        self.view.handle_event(cx, event, scope);
    }
}
