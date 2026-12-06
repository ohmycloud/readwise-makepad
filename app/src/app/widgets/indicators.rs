//! Lightweight custom visual widgets: `StatsBars` GPU chart and `ReaderPageIndicator`.

use crate::app::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.StatsBarsBase = #(StatsBars::register_widget(vm))
    mod.widgets.StatsBars = set_type_default() do mod.widgets.StatsBarsBase{
        width: Fill height: 190
        draw_bg.color: theme.color_bg_container
        draw_grid.color: theme.color_chart_grid
        draw_bar +: {
            color: theme.color_chart_reading
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(0.0, 0.0, self.rect_size.x, self.rect_size.y + 4.0, 4.0)
                sdf.fill(self.color)
                return sdf.result
            }
        }
    }

    mod.widgets.ReaderPageIndicatorBase = #(ReaderPageIndicator::register_widget(vm))
    mod.widgets.ReaderPageIndicator = set_type_default() do mod.widgets.ReaderPageIndicatorBase{
        width: Fit height: Fit
        cursor: MouseCursor.Hand
        indicator_bg := RoundedView{
            width: Fit height: 25
            new_batch: true
            padding: Inset{left: 9 right: 9 top: 4 bottom: 4}
            draw_bg.color: #0000
            draw_bg.border_radius: 8.0
            page_text := Label{
                width: Fit height: Fit
                text: "—"
                draw_text.color: theme.color_label_inner_inactive
                draw_text.text_style.font_size: 9
            }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ReaderPageIndicator {
    #[deref]
    pub view: View,
    #[rust]
    pub current: usize,
    #[rust]
    pub total: usize,
    #[rust]
    pub hovered: bool,
}

impl ReaderPageIndicator {
    pub fn refresh_text(&self, cx: &mut Cx) {
        let text = if self.current == 0 {
            "…".to_string()
        } else if self.hovered && self.total > 0 {
            format!("{} of {}", self.current, self.total)
        } else {
            self.current.to_string()
        };
        self.view.label(cx, ids!(page_text)).set_text(cx, &text);
    }

    pub fn set_pages(&mut self, cx: &mut Cx, current: usize, total: usize) {
        self.current = if total > 0 {
            current.min(total)
        } else {
            current
        };
        self.total = total;
        self.refresh_text(cx);
    }
}

impl Widget for ReaderPageIndicator {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        match event.hits(cx, self.view.area()) {
            Hit::FingerHoverIn(_) if !self.hovered => {
                self.hovered = true;
                self.refresh_text(cx);
            }
            Hit::FingerHoverOut(_) if self.hovered => {
                self.hovered = false;
                self.refresh_text(cx);
            }
            _ => {}
        }
    }
}

/// 轻量 GPU 柱状图。矩形由 Makepad 的 DrawColor shader 批量绘制，
/// 数据和坐标仍在 Rust 侧保持可测试、可更新。
#[derive(Script, ScriptHook, Widget)]
pub struct StatsBars {
    #[uid]
    pub uid: WidgetUid,
    #[source]
    pub source: ScriptObjectRef,
    #[walk]
    pub walk: Walk,
    #[redraw]
    #[live]
    pub draw_bg: DrawColor,
    #[live]
    pub draw_grid: DrawColor,
    #[live]
    pub draw_bar: DrawColor,
    #[rust]
    pub values: Vec<f64>,
}

impl StatsBars {
    pub fn set_values(&mut self, cx: &mut Cx, values: Vec<f64>) {
        self.values = values;
        self.draw_bg.redraw(cx);
    }
}

impl Widget for StatsBars {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope) {}

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let rect = cx.walk_turtle(walk);
        self.draw_bg.draw_abs(cx, rect);
        let padding = 12.0;
        let plot = Rect {
            pos: rect.pos + dvec2(padding, padding),
            size: rect.size - dvec2(padding * 2.0, padding * 2.0),
        };
        if plot.size.x <= 1.0 || plot.size.y <= 1.0 {
            return DrawStep::done();
        }
        for fraction in [0.25, 0.5, 0.75, 1.0] {
            self.draw_grid.draw_abs(
                cx,
                Rect {
                    pos: plot.pos + dvec2(0.0, plot.size.y * (1.0 - fraction)),
                    size: dvec2(plot.size.x, 1.0),
                },
            );
        }
        if self.values.is_empty() {
            return DrawStep::done();
        }
        let maximum = self.values.iter().copied().fold(0.0_f64, f64::max).max(1.0);
        let slot = plot.size.x / self.values.len() as f64;
        let bar_width = (slot * 0.56).max(3.0);
        for (index, value) in self.values.iter().enumerate() {
            let height =
                (plot.size.y * (*value / maximum)).max(if *value > 0.0 { 2.0 } else { 0.0 });
            self.draw_bar.draw_abs(
                cx,
                Rect {
                    pos: plot.pos
                        + dvec2(
                            slot * index as f64 + (slot - bar_width) * 0.5,
                            plot.size.y - height,
                        ),
                    size: dvec2(bar_width, height),
                },
            );
        }
        DrawStep::done()
    }
}
