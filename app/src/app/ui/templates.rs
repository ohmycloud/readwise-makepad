//! Shared UI DSL templates and script APIs exported to `mod.widgets.*`.

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.PopupMenuPosition = #(PopupMenuPosition::script_api(vm))

    // Radio tab whose `active` state always takes precedence over `hover`/`down`
    // and ignores keyboard `focus` borders. Upstream `RadioButton` plays
    // `hover.on` on every `FingerUp` (even on touchscreens without `FingerHoverOut`)
    // and mixes `hover` after `active`, which caused every tapped tab on
    // Android/iOS to retain an active-looking border forever.
    mod.widgets.AppRadioTab = RadioButtonTabFlat{
        height: Fit
        margin: 0
        padding: Inset{left: 10 right: 10 top: 6 bottom: 6}
        label_walk +: {
            margin: Inset{left: 0 right: 0 top: 0 bottom: 0}
        }
        align: Align{x: 0.5 y: 0.5}

        draw_bg +: {
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)

                sdf.box(
                    self.border_size
                    self.border_size
                    self.rect_size.x - self.border_size * 2.
                    self.rect_size.y - self.border_size * 2.
                    self.border_radius
                )

                let color_fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                    .mix(self.color_active, self.active)
                    .mix(self.color_disabled, self.disabled)

                let color_stroke = self.border_color
                    .mix(self.border_color_hover, self.hover)
                    .mix(self.border_color_down, self.down)
                    .mix(self.border_color_active, self.active)
                    .mix(self.border_color_disabled, self.disabled)

                sdf.fill_keep(color_fill)
                if self.border_size > 0.0 {
                    sdf.stroke(color_stroke, self.border_size)
                }
                return sdf.result
            }
        }

        draw_text +: {
            get_color: fn() {
                return self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                    .mix(self.color_active, self.active)
                    .mix(self.color_disabled, self.disabled)
            }
        }
    }

    // De-carded editorial section (Quiet Ink & Air): seamless canvas fill with
    // a single 1px top hairline and zero enclosing side/bottom borders.
    mod.widgets.QuietSection = View{
        show_bg: true
        draw_bg +: {
            color: theme.color_bg_app
            border_color: theme.color_bevel
            pixel: fn() {
                let p = self.pos * self.rect_size
                let line = step(p.y, 1.0)
                let bg = Pal.premul(self.color)
                let stroke = Pal.premul(self.border_color)
                return mix(bg, stroke, line)
            }
        }
    }

    // Quiet Ink & Air option strip: buttons sit cleanly above a single 1px
    // bottom hairline with zero enclosing frame.
    mod.widgets.QuietTabStrip = View{
        width: Fit height: Fit
        flow: Right spacing: 4
        align: Align{y: 0.5}
        padding: Inset{bottom: 1}
        show_bg: true
        draw_bg +: {
            color: #0000
            border_color: theme.color_bevel
            pixel: fn() {
                let p = self.pos * self.rect_size
                let line = step(self.rect_size.y - 1.0, p.y)
                return Pal.premul(self.border_color) * line
            }
        }
    }

    // Theme-synced slider: slim neutral track, scene-accent progress fill, and
    // understated circular scene-accent thumb.
    mod.widgets.ThemeSlider = SliderMinimal{
        width: Fill height: 22
        margin: 0
        label_walk: Walk{width: 0 height: 0 margin: 0}
        text_input: TextInput{width: 0 height: 0}
        draw_bg +: {
            label_size: 0.
            color: #b9b5aa
            val_color: #9c5039
            handle_color: #9c5039
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                let pad = 6.0
                let radius = mix(5.0, 5.8, max(self.hover, self.drag))
                let cy = self.rect_size.y * 0.5
                let tw = max(0.0, self.rect_size.x - pad * 2.0)
                let tx = pad + tw * self.slide_pos
                sdf.box(pad, cy - 1.0, tw, 2.0, 1.0)
                sdf.fill(self.color)
                sdf.box(pad, cy - 1.0, tw * self.slide_pos, 2.0, 1.0)
                sdf.fill(self.val_color)
                sdf.circle(tx, cy, radius)
                sdf.fill(self.handle_color)
                return sdf.result
            }
        }
    }

    mod.widgets.ReaderPopoverArrow = View{
        width: 16 height: 10
        show_bg: true
        draw_bg +: {
            color: theme.color_bg_container
            border_color: theme.color_bg_container
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                // An open, softly curved outline joins the panel without
                // drawing a horizontal line across the pointer's base.
                sdf.move_to(0.8, self.rect_size.y + 0.8)
                sdf.line_to(5.4, 3.2)
                sdf.line_to(6.5, 1.9)
                sdf.line_to(7.15, 1.3)
                sdf.line_to(7.75, 1.05)
                sdf.line_to(8.25, 1.05)
                sdf.line_to(8.85, 1.3)
                sdf.line_to(9.5, 1.9)
                sdf.line_to(10.6, 3.2)
                sdf.line_to(self.rect_size.x - 0.8, self.rect_size.y + 0.8)
                sdf.stroke(self.border_color, 1.2)
                return sdf.result
            }
        }
    }
}
