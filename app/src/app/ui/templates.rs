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
                sdf.stroke(color_stroke, self.border_size)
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
