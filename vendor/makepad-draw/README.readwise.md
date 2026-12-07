# Local Makepad draw patch

This crate is copied from Makepad's `draw` crate (`2.0.0`) at commit
`15cf31c3a0f67f762acf7c382b8322554b6415d3` (the same `main` revision used by
the rest of the workspace). Its relative workspace dependencies have been
changed to Git dependencies so Cargo can patch only `makepad-draw`.

ReadWise adds four small capabilities on top of upstream `makepad-draw`:

1. `Cx2d::with_force_redraw` for aligned draw lists whose temporary walk can match a previous frame.
2. `Cx2d::reserve_turtle_row_top` (`Turtle::row_top_inset`) so inline ruby annotations reserve space above visual rows consistently across runs.
3. `DrawText::{captured_ink_rows, captured_row_areas, row_top_inset}` so the reader can inspect per-row glyph ink bounds and aligned hit-testing areas.
4. `TextStyle` / `LayoutOptions` `letter_spacing`, `word_spacing`, and `justify` (wrapped-row justification for both space-delimited Latin and CJK rows) so selection geometry and line wrapping match rendered text.

The original Makepad license is preserved in `LICENSE`.
