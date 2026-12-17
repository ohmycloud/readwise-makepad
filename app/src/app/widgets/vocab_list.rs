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

    mod.draw.DrawGlossVeil = set_type_default() do #(DrawGlossVeil::script_shader(vm)){
        ..mod.draw.DrawQuad
        color: #f7f4ea
        stripe_color: #d8d1c2
        accent_color: #9c5039
        reveal: 0.0

        pixel: fn() {
            let px = self.pos * self.rect_size
            let t = clamp(self.reveal, 0.0, 1.0)
            if t >= 0.999 {
                return vec4(0.0, 0.0, 0.0, 0.0)
            }

            let sdf = Sdf2d.viewport(px)
            sdf.box(
                1.0,
                1.0,
                max(self.rect_size.x - 2.0, 1.0),
                max(self.rect_size.y - 2.0, 1.0),
                7.0
            )
            let box_mask = 1.0 - smoothstep(-0.75, 0.75, sdf.shape)
            if box_mask <= 0.001 {
                return vec4(0.0, 0.0, 0.0, 0.0)
            }

            // Crisp 45-degree diagonal hatching (bottom-left to top-right), harmonized with theme surface.
            let period = 8.5
            let phase = fract((px.x + px.y) / period)
            let dist_line = min(phase, 1.0 - phase) * period
            let stripe = 1.0 - smoothstep(0.55, 1.35, dist_line)
            let hatch_rgb = mix(self.color.xyz, self.stripe_color.xyz, stripe)

            if t <= 0.001 {
                return Pal.premul(vec4(hatch_rgb, box_mask))
            }

            // Stochastic left-to-right cellular dissolve revealing the gloss underneath.
            let cell_v = floor(px / 3.5)
            let hv = Math.random_2d(cell_v)
            let t0 = self.pos.x * 0.34 + (1.0 - self.pos.y) * 0.10 + hv * 0.36
            let veil_a = (1.0 - smoothstep(t0, t0 + 0.14, t)) * box_mask

            // Layer 1: Primary stripe particles peeling off the diagonal hatch and drifting upward-right.
            let p1_cell_sz = 5.0
            let drift1 = vec2(t * 28.0, -t * 14.0)
            let src1 = px - drift1
            let c1 = floor(src1 / p1_cell_sz)
            let f1 = fract(src1 / p1_cell_sz) - vec2(0.5, 0.5)
            let h1a = Math.random_2d(c1)
            let h1b = Math.random_2d(c1 + vec2(19.7, 43.1))
            let orig1 = (c1 + vec2(0.5, 0.5)) * p1_cell_sz
            let orig1_u = clamp(orig1.x / max(self.rect_size.x, 1.0), 0.0, 1.0)
            let orig1_v = clamp(orig1.y / max(self.rect_size.y, 1.0), 0.0, 1.0)
            let orig1_in = step(0.0, orig1.x) * step(orig1.x, self.rect_size.x)
                * step(0.0, orig1.y) * step(orig1.y, self.rect_size.y)
            let orig1_phase = fract((orig1.x + orig1.y) / period)
            let orig1_on_stripe = 1.0 - smoothstep(1.2, 2.5, min(orig1_phase, 1.0 - orig1_phase) * period)
            let birth1 = orig1_u * 0.34 + (1.0 - orig1_v) * 0.10 + h1a * 0.36
            let age1 = clamp((t - birth1) / 0.42, 0.0, 1.0)
            let life1 = smoothstep(0.0, 0.12, age1) * (1.0 - smoothstep(0.35, 1.0, age1))
            let j1 = vec2((h1a - 0.5) * 0.44, (h1b - 0.5) * 0.44)
            let r1 = mix(0.34, 0.08, age1)
            let dot1 = (1.0 - smoothstep(r1 * 0.35, r1, length(f1 - j1)))
                * life1 * orig1_in * mix(0.28, 1.0, orig1_on_stripe)

            // Layer 2: Finer, faster micro-dust motes scattering along the dissolve edge.
            let p2_cell_sz = 3.6
            let drift2 = vec2(t * 42.0, -t * 24.0)
            let src2 = px - drift2
            let c2 = floor(src2 / p2_cell_sz)
            let f2 = fract(src2 / p2_cell_sz) - vec2(0.5, 0.5)
            let h2a = Math.random_2d(c2 + vec2(7.3, 13.9))
            let h2b = Math.random_2d(c2 + vec2(53.1, 29.3))
            let orig2 = (c2 + vec2(0.5, 0.5)) * p2_cell_sz
            let orig2_u = clamp(orig2.x / max(self.rect_size.x, 1.0), 0.0, 1.0)
            let orig2_v = clamp(orig2.y / max(self.rect_size.y, 1.0), 0.0, 1.0)
            let orig2_in = step(0.0, orig2.x) * step(orig2.x, self.rect_size.x)
                * step(0.0, orig2.y) * step(orig2.y, self.rect_size.y)
            let orig2_phase = fract((orig2.x + orig2.y) / period)
            let orig2_on_stripe = 1.0 - smoothstep(1.0, 2.2, min(orig2_phase, 1.0 - orig2_phase) * period)
            let birth2 = orig2_u * 0.34 + (1.0 - orig2_v) * 0.10 + h2a * 0.34
            let age2 = clamp((t - birth2) / 0.36, 0.0, 1.0)
            let life2 = smoothstep(0.0, 0.10, age2) * (1.0 - smoothstep(0.30, 1.0, age2))
            let j2 = vec2((h2a - 0.5) * 0.48, (h2b - 0.5) * 0.48)
            let r2 = mix(0.28, 0.06, age2)
            let dot2 = (1.0 - smoothstep(r2 * 0.3, r2, length(f2 - j2)))
                * life2 * orig2_in * orig2_on_stripe

            let p_rgb = mix(self.stripe_color.xyz, self.accent_color.xyz, 0.25)
            let p_alpha = clamp(dot1 * 0.85 + dot2 * 0.72, 0.0, 1.0) * box_mask
            let out_a = clamp(veil_a + p_alpha * (1.0 - veil_a), 0.0, 1.0)
            let out_rgb = mix(p_rgb, hatch_rgb, veil_a / max(out_a, 0.0001))
            return Pal.premul(vec4(out_rgb, out_a))
        }
    }

    mod.widgets.VocabGlossVeilBase = #(VocabGlossVeil::register_widget(vm))
    mod.widgets.VocabGlossVeil = set_type_default() do mod.widgets.VocabGlossVeilBase{
        width: Fill height: 112
        flow: Down
        padding: Inset{left: 14 right: 8 top: 12 bottom: 12}
        align: Align{x: 0.0 y: 0.0}
        show_bg: true
        draw_bg +: {
            color: instance(theme.color_bg_container)
            border_color: instance(theme.color_bevel)
            border_size: uniform(1.0)
            border_radius: uniform(8.0)
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(
                    0.5,
                    0.5,
                    max(self.rect_size.x - 1.0, 1.0),
                    max(self.rect_size.y - 1.0, 1.0),
                    self.border_radius
                )
                sdf.fill_keep(self.color)
                sdf.stroke(self.border_color, self.border_size)
                return sdf.result
            }
        }
    }

    mod.draw.DrawReviewProgress = set_type_default() do #(DrawReviewProgress::script_shader(vm)){
        ..mod.draw.DrawQuad
        track_color: #e5ded0
        fill_color: #9c5039
        progress: 0.0

        pixel: fn() {
            let sdf = Sdf2d.viewport(self.pos * self.rect_size)
            let h = max(self.rect_size.y, 1.0)
            let r = h * 0.5
            sdf.box(0.0, 0.0, self.rect_size.x, h, r)
            sdf.fill(self.track_color)
            let fill_w = clamp(self.progress, 0.0, 1.0) * self.rect_size.x
            if fill_w > 0.5 {
                let w = max(fill_w, h)
                sdf.box(0.0, 0.0, min(w, self.rect_size.x), h, r)
                sdf.fill(self.fill_color)
            }
            return sdf.result
        }
    }

    mod.widgets.VocabReviewProgressBarBase = #(VocabReviewProgressBar::register_widget(vm))
    mod.widgets.VocabReviewProgressBar = set_type_default() do mod.widgets.VocabReviewProgressBarBase{
        width: Fill{max: 320} height: 4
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

#[derive(Clone, Debug, Default)]
pub enum VocabVeilAction {
    RevealRequested,
    #[default]
    None,
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawGlossVeil {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub color: Vec4f,
    #[live]
    pub stripe_color: Vec4f,
    #[live]
    pub accent_color: Vec4f,
    #[live(0.0_f32)]
    pub reveal: f32,
}

const VEIL_DISSOLVE_DURATION: f64 = 0.68;

/// Definition container that masks its child text behind a theme-matched diagonal
/// hatch pattern and dissolves it into drifting particles when revealed.
#[derive(Script, ScriptHook, Widget)]
pub struct VocabGlossVeil {
    #[deref]
    pub view: View,
    #[live]
    pub draw_veil: DrawGlossVeil,
    #[rust]
    pub reveal: f32,
    #[rust]
    pub dissolving: bool,
    #[rust]
    pub anim_start: Option<f64>,
    #[rust]
    pub next_frame: NextFrame,
}

impl VocabGlossVeil {
    pub fn reset_hidden(&mut self, cx: &mut Cx) {
        self.reveal = 0.0;
        self.dissolving = false;
        self.anim_start = None;
        self.draw_veil.reveal = 0.0;
        self.view.redraw(cx);
    }

    pub fn start_dissolve(&mut self, cx: &mut Cx) {
        if self.reveal >= 0.999 && !self.dissolving {
            return;
        }
        self.dissolving = true;
        self.anim_start = None;
        self.next_frame = cx.new_next_frame();
        self.view.redraw(cx);
    }
}

impl Widget for VocabGlossVeil {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let palette = current_scene_palette();
        let step = self.view.draw_walk(cx, scope, walk);
        if self.reveal < 0.999 {
            let rect = self.view.area().rect(cx);
            if rect.size.x > 0.0 && rect.size.y > 0.0 {
                let surface = palette.card;
                let luma = surface.x * 0.299 + surface.y * 0.587 + surface.z * 0.114;
                let stripe_mix = if luma < 0.35 { 0.34 } else { 0.26 };
                let stripe = vec4(
                    surface.x + (palette.muted.x - surface.x) * stripe_mix,
                    surface.y + (palette.muted.y - surface.y) * stripe_mix,
                    surface.z + (palette.muted.z - surface.z) * stripe_mix,
                    1.0,
                );
                self.draw_veil.color = surface;
                self.draw_veil.stripe_color = stripe;
                self.draw_veil.accent_color = palette.accent;
                self.draw_veil.reveal = self.reveal;
                self.draw_veil.new_draw_call(cx);
                self.draw_veil.draw_abs(cx, rect);
            }
        }
        step
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if let Event::NextFrame(ne) = event {
            if self.dissolving {
                let start = *self.anim_start.get_or_insert(ne.time);
                let progress = ((ne.time - start) / VEIL_DISSOLVE_DURATION).clamp(0.0, 1.0) as f32;
                self.reveal = progress;
                self.draw_veil.reveal = progress;
                if progress >= 1.0 {
                    self.dissolving = false;
                } else {
                    self.next_frame = cx.new_next_frame();
                }
                self.view.redraw(cx);
            }
        }
        self.view.handle_event(cx, event, scope);
        if self.reveal < 0.01 && !self.dissolving {
            match event.hits(cx, self.view.area()) {
                Hit::FingerHoverIn(_) => cx.set_cursor(MouseCursor::Hand),
                Hit::FingerUp(fe) if fe.is_over => {
                    cx.widget_action(self.widget_uid(), VocabVeilAction::RevealRequested);
                }
                _ => {}
            }
        }
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawReviewProgress {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub track_color: Vec4f,
    #[live]
    pub fill_color: Vec4f,
    #[live(0.0_f32)]
    pub progress: f32,
}

#[derive(Script, ScriptHook, Widget)]
pub struct VocabReviewProgressBar {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    pub walk: Walk,
    #[redraw]
    #[live]
    pub draw_bar: DrawReviewProgress,
    #[rust]
    pub progress: f32,
}

impl VocabReviewProgressBar {
    pub fn set_progress(&mut self, cx: &mut Cx, value: f32) {
        self.progress = value.clamp(0.0, 1.0);
        self.draw_bar.progress = self.progress;
        self.draw_bar.redraw(cx);
    }
}

impl Widget for VocabReviewProgressBar {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let palette = current_scene_palette();
        self.draw_bar.track_color = palette.border;
        self.draw_bar.fill_color = palette.accent;
        self.draw_bar.progress = self.progress;
        self.draw_bar.draw_walk(cx, walk);
        DrawStep::done()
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
                        let now_ms = readwise_core::vocab::fsrs::now_epoch_ms();
                        let english = language == AppLanguage::English;
                        let heading = if entry.word.eq_ignore_ascii_case(&entry.lemma) {
                            entry.word.clone()
                        } else {
                            format!("{} · {}", entry.word, entry.lemma)
                        };
                        item.label(cx, ids!(vocab_word)).set_text(cx, &heading);
                        let badge = readwise_core::vocab::fsrs::format_schedule_badge(
                            entry, now_ms, english,
                        );
                        item.label(cx, ids!(vocab_status)).set_text(cx, &badge);
                        item.label(cx, ids!(vocab_gloss)).set_text(
                            cx,
                            entry
                                .gloss
                                .as_deref()
                                .filter(|gloss| !gloss.trim().is_empty())
                                .unwrap_or(if english {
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
                                if english {
                                    "Unlisted".to_string()
                                } else {
                                    "词表外".to_string()
                                }
                            });
                        let book_suffix = entry
                            .book_title
                            .as_deref()
                            .map(str::trim)
                            .filter(|title| !title.is_empty())
                            .map(|title| format!(" · {title}"))
                            .unwrap_or_default();
                        item.label(cx, ids!(vocab_meta)).set_text(
                            cx,
                            &if english {
                                format!("{level} · Reviewed {} times{book_suffix}", entry.review_count)
                            } else {
                                format!("{level} · 已复习 {} 次{book_suffix}", entry.review_count)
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
