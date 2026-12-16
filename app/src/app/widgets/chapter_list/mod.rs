//! `ChapterList` widget: scrolling and paged reader body surface.

mod draw;
mod geometry;
mod paragraph;
mod selection;

pub use geometry::*;

use crate::app::*;
#[cfg(test)]
pub(in crate::app) use draw::{alternate_reader_column_layout, resolve_reader_column_layout};

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let ReaderCodeView = mod.widgets.CodeView{
        editor +: {
            width: Fill
            height: Fit
            word_wrap: true
            show_gutter: false
            // Keep horizontal scrolling active without painting its handle.
            scroll_bars +: {scroll_bar_x +: {bar_size: 0.0}}
            draw_bg +: {color: #0000}
            draw_text +: {
                text_style +: {font_size: 10.5 line_spacing: 1.35}
            }
            // CodeView is read-only in the reader. Its upstream insertion caret
            // is always white, so suppress that editing affordance while retaining
            // the normal text pointer and selection interaction.
            draw_cursor +: {color: #0000}
            // Upstream mixes generic app-theme uniforms here; those can be too
            // close to an EPUB code surface. Preserve its connected-row geometry
            // but give it an explicit reader-grade contrast.
            draw_selection +: {
                color: uniform(#x6aa9ff88)
                pixel: fn() {
                    let sdf = Sdf2d.viewport(self.rect_pos + self.pos * self.rect_size)
                    sdf.box(
                        self.rect_pos.x,
                        self.rect_pos.y,
                        self.rect_size.x,
                        self.rect_size.y,
                        self.border_radius
                    )
                    if self.prev_w > 0.0 {
                        sdf.box(
                            self.prev_x,
                            self.rect_pos.y - self.rect_size.y,
                            self.prev_w,
                            self.rect_size.y,
                            self.border_radius
                        )
                        sdf.gloop(self.gloopiness)
                    }
                    if self.next_w > 0.0 {
                        sdf.box(
                            self.next_x,
                            self.rect_pos.y + self.rect_size.y,
                            self.next_w,
                            self.rect_size.y,
                            self.border_radius
                        )
                        sdf.gloop(self.gloopiness)
                    }
                    return sdf.fill(self.color)
                }
            }
        }
    }

    let ReaderCodeViewLight = ReaderCodeView{
        editor +: {
            draw_selection +: {color: uniform(#x3478c988)}
            token_colors +: {
                whitespace: #7b746b
                delimiter: #2b2925
                delimiter_highlight: #111
                unknown: #2b2925
                branch_keyword: #7b3f8c
                constant: #9a3f35
                identifier: #2b2925
                loop_keyword: #a34f00
                number: #3c6e34
                other_keyword: #295f9e
                punctuator: #2b2925
                string: #9a3f35
                function: #6f5600
                typename: #00736d
                comment: #4f7250
            }
        }
    }

    // Style the CodeEditor's vertical scrollbar in the source-backed templates.
    // Applying this dynamically to portal-list items loses the script source
    // when the list recycles a row and can crash the renderer.
    let ReaderCodeViewPaper = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#d5cdbd color_hover:#716a60 color_drag:#805d35}}
    }}}
    let ReaderCodeViewQuiet = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#ccb995 color_hover:#x75624e color_drag:#85562f}}
    }}}
    let ReaderCodeViewSepia = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#cbbda2 color_hover:#8c785b color_drag:#3b7a3d}}
    }}}
    let ReaderCodeViewSnow = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#d8dcd8 color_hover:#6b706b color_drag:#3b7a3d}}
    }}}
    let ReaderCodeViewSage = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#becdb8 color_hover:#607065 color_drag:#3e6850}}
    }}}
    let ReaderCodeViewBlush = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#e0d0c8 color_hover:#7b6865 color_drag:#a34b54}}
    }}}
    let ReaderCodeViewStone = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#d4d5d2 color_hover:#666b70 color_drag:#455566}}
    }}}
    let ReaderCodeViewNight = ReaderCodeView{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#46505a color_hover:#9a9b99 color_drag:#b7c9a6}}
    }}}
    let ReaderCodeViewThemeLight = ReaderCodeViewLight{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#b9b9b9 color_hover:#686868 color_drag:#365f8d}}
    }}}
    let ReaderCodeViewThemeDark = ReaderCodeView{editor +:{scroll_bars +:{
        scroll_bar_y +:{draw_bg +:{color:#686868 color_hover:#aaaaaa color_drag:#b8c8dc}}
    }}}

    let ReaderCodePara = RoundedView{
        width: Fill height: Fit
        new_batch: true
        margin: Inset{top: 4 bottom: 4 left: 2 right: 2}
        padding: Inset{top: 10 bottom: 10 left: 12 right: 12}
        draw_bg +: {
            border_radius: 7.0
            border_size: 1.0
        }
    }

    mod.widgets.ChapterListBase = #(ChapterList::register_widget(vm))
    mod.widgets.ChapterList = set_type_default() do mod.widgets.ChapterListBase{
        width: Fill height: Fill
        font_default_size: theme.font_size_p
        font_standard_normal: theme.font_regular{}
        font_standard_italic: theme.font_italic{}
        font_standard_bold: theme.font_bold{}
        font_standard_bold_italic: theme.font_bold_italic{}
        font_preview_normal: theme.font_regular{}
        font_preview_italic: theme.font_italic{}
        font_preview_bold: theme.font_bold{}
        font_preview_bold_italic: theme.font_bold_italic{}
        font_active_normal: theme.font_regular{}
        font_active_italic: theme.font_italic{}
        font_active_bold: theme.font_bold{}
        font_active_bold_italic: theme.font_bold_italic{}
        html_default_inset: theme.space_1
        draw_reader_selection.color: #0000
        draw_page_turn: mod.draw.DrawReaderPageTurn{}
        list_host := View{
        width: Fill height: Fill
        list := mod.widgets.ReaderList{
            width: Fill height: Fill
            selectable: true
            // Paragraph/ruby/mark items are resolved from their owning list item,
            // never by global control IDs. Keep measured/offscreen paragraphs out
            // of every app-wide button/palette lookup as the book cache grows.
            skip_widget_tree_search: true
            // Desktop text selection owns pointer drags. Wheel/scrollbar
            // scrolling remains available; mobile devices enable touch drag.
            drag_scrolling: #(cfg!(any(target_os = "android", target_os = "ios")))
            padding: Inset{ left: 32 right: 32 top: 8 bottom: 8 }
            spacing: 6
            // Keep the full native track and a compact, matching drag handle.
            scroll_bar: mod.widgets.ReaderScrollBar{
                bar_size: 10.0
                min_handle_size: 24.0
                max_handle_size: 40.0
                draw_bg +: {
                    size: 4.0
                    border_radius: 2.0
                    color: theme.color_text_meta
                    color_hover: theme.color_text
                    color_drag: theme.color_text
                    border_size: 0.0
                }
            }
            Para := View{
                width: Fill height: Fit
                para_html := Html{
                    width: Fill height: Fit
                    selectable: true
                    reader_math := mod.widgets.ReaderMath{}
                    reader_math_hidden := mod.widgets.ReaderMathHidden{}
                    a := mod.widgets.ReaderLink{}
                    img := mod.widgets.ChapterImage{}
                    mark := mod.widgets.MarkSpan{}
                    reader_run := mod.widgets.ReaderRun{}
                    reader_code := mod.widgets.ReaderInlineCode{}
                    reader_indent := mod.widgets.ReaderParagraphIndent{}
                    readeralignon := mod.widgets.ReaderTextAlignOn{}
                    readeralignoff := mod.widgets.ReaderTextAlignOff{}
                }
            }
            GlossPara := View{
                width: Fill height: Fit
                para_html := Html{
                    width: Fill height: Fit
                    selectable: true
                    reader_math := mod.widgets.ReaderMath{}
                    reader_math_hidden := mod.widgets.ReaderMathHidden{}
                    a := mod.widgets.ReaderLink{}
                    ruby := mod.widgets.RubyWord{}
                    reader_indent := mod.widgets.ReaderParagraphIndent{}
                    reader_run := mod.widgets.ReaderRun{}
                    reader_code := mod.widgets.ReaderInlineCode{}
                    readeralignon := mod.widgets.ReaderTextAlignOn{}
                    readeralignoff := mod.widgets.ReaderTextAlignOff{}
                    img := mod.widgets.ChapterImage{}
                    mark := mod.widgets.MarkSpan{}
                }
            }
            TablePara := View{
                width: Fill height: Fit
                flow: Down
                align: HCenter
                margin: Inset{top: 8 bottom: 10}
                para_html := Html{
                    width: Fill{max: 960} height: Fit
                    selectable: true
                    reader_math := mod.widgets.ReaderMath{}
                    reader_math_hidden := mod.widgets.ReaderMathHidden{}
                    a := mod.widgets.ReaderLink{}
                    img := mod.widgets.ChapterImage{}
                    mark := mod.widgets.MarkSpan{}
                    reader_code := mod.widgets.ReaderInlineCode{}
                    readeralignon := mod.widgets.ReaderTextAlignOn{}
                    readeralignoff := mod.widgets.ReaderTextAlignOff{}
                }
            }
            TableGlossPara := View{
                width: Fill height: Fit
                flow: Down
                align: HCenter
                margin: Inset{top: 8 bottom: 10}
                para_html := Html{
                    width: Fill{max: 960} height: Fit
                    selectable: true
                    reader_math := mod.widgets.ReaderMath{}
                    reader_math_hidden := mod.widgets.ReaderMathHidden{}
                    a := mod.widgets.ReaderLink{}
                    ruby := mod.widgets.RubyWord{}
                    img := mod.widgets.ChapterImage{}
                    mark := mod.widgets.MarkSpan{}
                    reader_code := mod.widgets.ReaderInlineCode{}
                    readeralignon := mod.widgets.ReaderTextAlignOn{}
                    readeralignoff := mod.widgets.ReaderTextAlignOff{}
                }
            }
            CodePaper := ReaderCodePara{
                draw_bg +: {color: #f7f4ea border_color: #d8d1c2}
                code_view := ReaderCodeViewPaper{}
            }
            CodeQuiet := ReaderCodePara{
                draw_bg +: {color: #f2e3c6 border_color: #ccb995}
                code_view := ReaderCodeViewQuiet{}
            }
            CodeSepia := ReaderCodePara{
                draw_bg +: {color: #xf1e6cf border_color: #cbbda2}
                code_view := ReaderCodeViewSepia{}
            }
            CodeSnow := ReaderCodePara{
                draw_bg +: {color: #fff border_color: #d8dcd8}
                code_view := ReaderCodeViewSnow{}
            }
            CodeSage := ReaderCodePara{
                draw_bg +: {color: #e7efe3 border_color: #becdb8}
                code_view := ReaderCodeViewSage{}
            }
            CodeBlush := ReaderCodePara{
                draw_bg +: {color: #f7efea border_color: #e0d0c8}
                code_view := ReaderCodeViewBlush{}
            }
            CodeStone := ReaderCodePara{
                draw_bg +: {color: #efefed border_color: #d4d5d2}
                code_view := ReaderCodeViewStone{}
            }
            CodeNight := ReaderCodePara{
                draw_bg +: {color: #20252b border_color: #46505a}
                code_view := ReaderCodeViewNight{}
            }
            CodeThemeLight := ReaderCodePara{
                draw_bg +: {color: #d9d9d9 border_color: #b9b9b9}
                code_view := ReaderCodeViewThemeLight{}
            }
            CodeThemeDark := ReaderCodePara{
                draw_bg +: {color: #4d4d4d border_color: #686868}
                code_view := ReaderCodeViewThemeDark{}
            }
        }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ChapterList {
    #[source]
    pub source: ScriptObjectRef,
    #[deref]
    pub view: View,
    #[live]
    pub font_default_size: f32,
    #[live]
    pub font_standard_normal: TextStyle,
    #[live]
    pub font_standard_italic: TextStyle,
    #[live]
    pub font_standard_bold: TextStyle,
    #[live]
    pub font_standard_bold_italic: TextStyle,
    #[live]
    pub font_preview_normal: TextStyle,
    #[live]
    pub font_preview_italic: TextStyle,
    #[live]
    pub font_preview_bold: TextStyle,
    #[live]
    pub font_preview_bold_italic: TextStyle,
    #[live]
    pub font_active_normal: TextStyle,
    #[live]
    pub font_active_italic: TextStyle,
    #[live]
    pub font_active_bold: TextStyle,
    #[live]
    pub font_active_bold_italic: TextStyle,
    #[live]
    pub html_default_inset: f64,
    #[live]
    pub draw_reader_selection: DrawColor,
    #[rust]
    pub paragraph_cache: ParagraphCache,
    /// Separate display-HTML cache for offscreen background / pre-warm
    /// measurement so measuring other chapters never evicts the active chapter.
    #[rust]
    pub measure_paragraph_cache: ParagraphCache,
    #[rust]
    pub scrollbar_pointer: ScrollbarPointer,
    #[live]
    pub draw_page_turn: DrawReaderPageTurn,
    #[rust]
    pub page_turn: PageTurn,
    /// 选区自跟踪（ReaderList 未暴露区间 API，用公开的命中接口镜像）。
    /// 普通文字与原生选区同步；注音词/链接等交互内联文字由镜像投影绘制。
    #[rust]
    pub sel_anchor: Option<(usize, usize)>,
    #[rust]
    pub sel_cursor: Option<(usize, usize)>,
    #[rust]
    pub selecting: bool,
    #[rust]
    pub last_abs: Option<DVec2>,
    #[rust]
    pub touch_selection: Option<crate::reader_touch::TouchSelection>,
    #[rust]
    pub toolbar_tap: ToolbarTap,
    #[rust]
    pub word_tap: DoubleTap,
    #[rust]
    pub pending_reader_tap: ActionsBuf,
    #[rust]
    pub reader_tap_timer: Timer,
    #[rust]
    pub pending_tap_context: Option<(u64, usize)>,
    #[rust]
    pub compact_layout: bool,
    /// TextFlow 本帧真实选区矩形，按正文块/范围/排版签名缓存为 item 相对坐标。
    /// 当前选区与保存后的永久高亮共用它，禁止再用另一套纯文本重排几何。
    #[rust]
    pub range_geometry_cache: HashMap<ReaderRangeGeometryKey, Vec<Rect>>,
    /// 上一次完成绘制后各段落的真实宽度。ReaderList 当前重绘开始后，旧 Area
    /// 可能暂时失效，因此不能直接把 Area 当作可靠的上一帧宽度来源。
    #[rust]
    pub item_layout_widths: HashMap<(usize, usize), f64>,
    #[rust]
    // A paragraph can be drawn in both columns by two different portal slots.
    // Their glyph origins differ even though the source block is identical.
    pub hit_runs: HashMap<WidgetUid, (usize, u64, Vec<crate::reader_hit::HitRun>)>,
    #[rust]
    pub text_maps: HashMap<usize, (u64, crate::reader_text::TextMap)>,
    #[rust]
    pub pager: ReaderPagedState,
    #[rust]
    pub book_pages: BookPages,
    #[rust]
    pub turn_mode: ReaderTurnMode,
    #[rust]
    pub last_viewport_size: DVec2,
    #[rust]
    pub last_dpi_factor: f64,
}

impl Widget for ChapterList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let viewport = cx.peek_walk_turtle(walk);
        if !viewport.size.x.is_finite()
            || !viewport.size.y.is_finite()
            || viewport.size.x <= 0.0
            || viewport.size.y <= 0.0
        {
            // Hidden reader surfaces must not render paragraphs or replace
            // their measured geometry with a zero-width scrolling layout.
            return DrawStep::done();
        }
        let mode = *READER_TURN_MODE.read().unwrap();
        if self.turn_mode != mode {
            self.page_turn.cancel();
            self.pager.pending_turn = None;
            if self.turn_mode.is_paged() != mode.is_paged() {
                let list = self.view.reader_list(cx, ids!(list));
                self.pager.requested_source =
                    self.source_anchor(list.first_id(), list.scroll_position());
            }
            self.turn_mode = mode;
        }
        if !mode.is_paged() {
            self.page_turn.release_textures(cx);
            return crate::ruby_word::with_frame_state(|| {
                self.draw_scrolling(cx, scope, walk, viewport)
            });
        }
        if viewport.size.x > 0.0 && viewport.size.y > 0.0 && viewport.size.y.is_finite() {
            self.draw_page_turn.slide = if mode == ReaderTurnMode::Slide {
                1.0
            } else {
                0.0
            };
            let paper = current_reader_image_palette().0;
            let appearance = {
                use std::hash::Hash;
                let dpi = cx.current_dpi_factor();
                let columns = *READER_COLUMNS.read().unwrap();
                let font = *READER_FONT.read().unwrap();
                let font_size = *READER_FONT_SIZE.read().unwrap();
                let bold_text = *READER_BOLD_TEXT.read().unwrap();
                let spacing = *READER_SPACING.read().unwrap();
                let margin = *READER_MARGIN.read().unwrap();
                let text_width = *READER_TEXT_WIDTH.read().unwrap();
                let char_spacing = *READER_CHARACTER_SPACING.read().unwrap();
                let word_spacing = *READER_WORD_SPACING.read().unwrap();
                let justify = *READER_JUSTIFY_TEXT.read().unwrap();
                let indent = *READER_INDENT_PARAGRAPHS.read().unwrap();
                let gloss_size = *crate::ruby_word::GLOSS_FONT_SIZE.read().unwrap();
                let gloss_enabled = *GLOSS_ENABLED.read().unwrap();
                hash_u64(|h| {
                    viewport.pos.x.to_bits().hash(h);
                    viewport.pos.y.to_bits().hash(h);
                    viewport.size.x.to_bits().hash(h);
                    viewport.size.y.to_bits().hash(h);
                    dpi.to_bits().hash(h);
                    paper.x.to_bits().hash(h);
                    paper.y.to_bits().hash(h);
                    paper.z.to_bits().hash(h);
                    paper.w.to_bits().hash(h);
                    columns.as_str().hash(h);
                    font.as_str().hash(h);
                    font_size.map(f32::to_bits).hash(h);
                    bold_text.hash(h);
                    spacing.plain_line_spacing().to_bits().hash(h);
                    margin.to_bits().hash(h);
                    text_width.as_str().hash(h);
                    char_spacing.to_bits().hash(h);
                    word_spacing.to_bits().hash(h);
                    justify.hash(h);
                    indent.hash(h);
                    gloss_size.to_bits().hash(h);
                    gloss_enabled.hash(h);
                })
            };
            if self.page_turn.can_draw_cached(appearance) {
                // Native paragraph areas stay valid in their retained pass.
                // Only the empty host and the snapshot quad need drawing.
                let _ = self.view.draw_walk(cx, scope, walk);
                self.page_turn.draw_cached(
                    cx,
                    &mut self.draw_page_turn,
                    viewport,
                    paper,
                    true,
                    true,
                );
                if let Some(forward) = self.pager.take_pending_turn(self.page_turn.busy()) {
                    Cx::post_action(ReaderPageTurn(forward));
                }
                return DrawStep::done();
            }
            let snapshot = self.page_turn.begin(cx, viewport, appearance, paper);
            let pending_glyphs_before = cx.pending_glyph_draws();
            let result =
                crate::ruby_word::with_frame_state(|| self.draw_pages(cx, scope, walk, viewport));
            if snapshot {
                let ready = self.pager.page_ready();
                let glyphs_ready =
                    cx.pending_glyph_draws() == pending_glyphs_before && !cx.has_pending_glyphs();
                self.page_turn.end(
                    cx,
                    &mut self.draw_page_turn,
                    viewport,
                    paper,
                    ready,
                    glyphs_ready,
                );
            }
            if let Some(forward) = self.pager.take_pending_turn(self.page_turn.busy()) {
                Cx::post_action(ReaderPageTurn(forward));
            }
            return result;
        }
        self.page_turn.cancel();
        // Hidden/zero-size reader surfaces must not change the active layout
        // or overwrite its reading anchor with a fallback rendering pass.
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.reader_tap_timer.is_event(event).is_some() {
            self.reader_tap_timer = Timer::empty();
            let context = (
                READER_CONTENT_VERSION.load(Ordering::Relaxed),
                CURRENT_CHAPTER.load(Ordering::Relaxed),
            );
            if self.pending_tap_context.take() == Some(context)
                && ACTIVE_PAGE.load(Ordering::Relaxed) == AppPage::Reader.persisted()
            {
                cx.extend_actions(std::mem::take(&mut self.pending_reader_tap));
            } else {
                self.pending_reader_tap.clear();
            }
            return;
        }
        if matches!(
            event,
            Event::Scroll(_)
                | Event::LiveEdit
                | Event::ScriptReapply
                | Event::WindowLostFocus(_)
                | Event::MouseLeave(_)
        ) {
            self.cancel_reader_tap(cx);
        }
        if reader_colour_panel_blocks_event(READER_CUSTOMISE_OPEN.load(Ordering::Acquire), event) {
            self.cancel_reader_tap(cx);
            if let Event::Scroll(scroll) = event {
                self.pager.scroll_gesture.block_scroll(scroll);
            }
            return;
        }
        self.page_turn.handle_event(cx, event, self.view.area());
        if matches!(event, Event::WindowGeomChange(_)) {
            self.cancel_reader_tap(cx);
            self.page_turn.cancel();
            self.pager.pending_turn = None;
        }
        if self.pager.measure_frame.is_event(event).is_some() {
            self.view.redraw(cx);
        }
        // While pixels are curled they no longer coincide with text hit areas.
        // A completed turn restores the unmodified native selection path.
        if self.page_turn.busy()
            && matches!(
                event,
                Event::MouseDown(_)
                    | Event::MouseMove(_)
                    | Event::MouseUp(_)
                    | Event::TouchUpdate(_)
                    | Event::LongPress(_)
            )
        {
            self.cancel_reader_tap(cx);
            return;
        }
        let reader_info_open = READER_INFO_POPUP_OPEN.load(Ordering::Relaxed);
        if ((reader_info_open || SELECTION_POPUP_POINTER.load(Ordering::Relaxed))
            && matches!(
                event,
                Event::MouseDown(_)
                    | Event::MouseMove(_)
                    | Event::MouseUp(_)
                    | Event::TouchUpdate(_)
                    | Event::LongPress(_)
            ))
            || (matches!(event, Event::Scroll(_))
                && (reader_info_open
                    || SELECTION_POPUP_POINTER.load(Ordering::Relaxed)
                    || !cx.is_scrolling_allowed_within(&self.view.area())))
        {
            self.cancel_reader_tap(cx);
            if let Event::Scroll(scroll) = event {
                // Observe every blocked packet so a trackpad gesture cannot
                // re-arm when its pointer/inertia leaves the overlay.
                self.pager.scroll_gesture.block_scroll(scroll);
            }
            return;
        }
        if !self.pager.active && self.scrollbar_pointer.track(event, self.reader_rect(cx)) {
            self.cancel_reader_tap(cx);
            self.reset_selection_gesture();
            self.handle_child_event(cx, event, scope, false);
            return;
        }
        let mut tap_outcome = self.word_tap.track(event, self.reader_rect(cx));
        if self.word_tap.second_press() {
            // Hold the second press locally; never open the first tap's card.
            self.cancel_pending_reader_tap(cx);
        }
        if tap_outcome == TapOutcome::Double {
            self.toolbar_tap.cancel();
            self.cancel_pending_reader_tap(cx);
            self.handle_child_event(cx, event, scope, true);
            let abs = match event {
                Event::MouseUp(e) => e.abs,
                Event::TouchUpdate(e) => e.touches[0].abs,
                _ => unreachable!(),
            };
            self.select_pointer_word(cx, abs);
            return;
        }
        if !self.pager.active && !self.selecting {
            if let Event::Scroll(e) = event {
                if self.reader_rect(cx).contains(e.abs)
                    && e.scroll.y.abs() > e.scroll.x.abs()
                    && !e.handled_y.get()
                {
                    let chapter = CURRENT_CHAPTER.load(Ordering::Relaxed);
                    let content_version = READER_CONTENT_VERSION.load(Ordering::Relaxed);
                    if self.pager.scroll_chapter != Some(chapter)
                        || self.pager.content_version != content_version
                    {
                        // The boundary action already changed chapter; wait
                        // for its first draw instead of reading the old list's
                        // at_end flag and queuing another chapter jump.
                        e.handled_y.set(true);
                        return;
                    }
                    let list = self.view.reader_list(cx, ids!(list));
                    let down = e.scroll.y > 0.0;
                    let boundary = if down {
                        list.is_at_end()
                    } else {
                        list.first_id() == 0 && list.scroll_position() >= -0.5
                    };
                    let turn = self.pager.scroll_gesture.on_continuous_scroll(e, boundary);
                    if boundary {
                        e.handled_y.set(true);
                        if let Some(forward) = turn {
                            Cx::post_action(ScrollBoundaryTurn {
                                chapter,
                                content_version,
                                forward,
                            });
                        }
                        return;
                    }
                }
            }
        }
        if self.pager.active {
            if let Event::Scroll(e) = event {
                let turn = self.pager.scroll_gesture.on_scroll(e);
                // Code and tables retain horizontal scrolling inside a page.
                if !self.page_turn.busy() && e.scroll.x.abs() > e.scroll.y.abs() {
                    for (_, item, clip) in self.active_items(cx) {
                        if clip.contains(e.abs) {
                            item.handle_event(cx, event, scope);
                        }
                    }
                    if e.handled_x.get() {
                        self.pager.scroll_gesture.consume();
                        return;
                    }
                }
                if self.reader_rect(cx).contains(e.abs) && !e.handled_y.get() {
                    e.handled_y.set(true);
                    if let Some(forward) = turn {
                        Cx::post_action(ReaderPageTurn(forward));
                    }
                    return;
                }
                self.pager.scroll_gesture.consume();
            }
        }
        if matches!(event, Event::LongPress(_)) {
            self.cancel_reader_tap(cx);
            self.track_selection(cx, event);
            self.handle_child_event(cx, event, scope, self.touch_selection.is_some());
            return;
        }
        if self.touch_selection.is_some() && matches!(event, Event::TouchUpdate(_)) {
            self.cancel_reader_tap(cx);
            let released = matches!(event, Event::TouchUpdate(event) if event.touches.iter().any(|touch| {
                self.touch_selection.as_ref().is_some_and(|selection| selection.uid == touch.uid)
                    && touch.state == TouchState::Stop
            }));
            self.track_selection(cx, event);
            // Let ReaderList observe the final release so its pre-long-press drag
            // state cannot leak into the next gesture. Selection moves stay local.
            if released {
                self.handle_child_event(cx, event, scope, true);
            }
            return;
        }
        let mut toolbar_tap = self.track_toolbar_tap(cx, event);
        if let Event::TouchUpdate(e) = event {
            let rect = self.reader_rect(cx);
            if e.touches
                .iter()
                .any(|touch| touch.state == TouchState::Start && rect.contains(touch.abs))
            {
                self.reset_selection_gesture();
                *SEL_RANGE.write().unwrap() = None;
                SELECTED_TEXT.write().unwrap().clear();
                self.apply_visible_selection(cx);
                Cx::post_action(SelAction::Hide);
                cx.hide_clipboard_actions();
            }
        }
        let actions = cx.capture_actions(|cx| self.handle_child_event(cx, event, scope, false));
        let list = self.view.reader_list(cx, ids!(list));
        if !self.pager.active && (list.was_scrolling() || list.scrolled(&actions)) {
            // A finger that stops inertia is not the first half of a double tap.
            self.cancel_reader_tap(cx);
            tap_outcome = TapOutcome::None;
            toolbar_tap = None;
        }
        let inline_activated = actions.iter().any(reader_tap_opens_inline);
        let mut delayed = Vec::new();
        let mut immediate = Vec::new();
        for action in actions {
            if tap_outcome == TapOutcome::Single && reader_tap_selectable_inline(&action) {
                delayed.push(action);
            } else {
                immediate.push(action);
            }
        }
        cx.extend_actions(immediate);
        if let Some(tap_pos) = toolbar_tap {
            if !inline_activated {
                if self.pager.active {
                    if let Some(forward) = reader_paged_tap_turn(self.reader_rect(cx), tap_pos) {
                        delayed.push(Box::new(ReaderPageTurn(forward)));
                    } else {
                        delayed.push(Box::new(ReaderToolbarTap));
                    }
                } else {
                    delayed.push(Box::new(ReaderToolbarTap));
                }
            }
        }
        self.defer_reader_tap(cx, delayed);
        self.track_selection(cx, event);
    }
}
