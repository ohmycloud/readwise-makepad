//! Reader side-panel list widgets: `TocList`, `ReaderJumpList`, `NoteList`, `AllNotesList`.

use crate::app::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.TocListBase = #(TocList::register_widget(vm))
    mod.widgets.TocList = set_type_default() do mod.widgets.TocListBase{
        width: Fill height: Fill
        active_bg: theme.color_bg_highlight_inline
        inactive_bg: theme.color_bg_app
        text_color: theme.color_text
        list := ShelfList{
            width: Fill height: Fill
            padding: Inset{ left: 8 right: 8 top: 8 bottom: 8 }
            spacing: 2
            // The reader owns its complete color scene. Keep the idle track
            // transparent and use a restrained, theme-independent handle while
            // it is hovered or dragged instead of inheriting the app's gray.
            scroll_bar: ScrollBar{
                draw_bg +: {
                    color: #0000
                    color_hover: #x66877c88
                    color_drag: #x4f776cbb
                    border_color: #0000
                    border_color_hover: #0000
                    border_color_drag: #0000
                }
            }
            TocItem := SolidView{
                width: Fill height: Fit
                flow: Overlay
                draw_bg.color: theme.color_bg_app
                toc_item_label := Label{
                    width: Fill height: Fit
                    padding: Inset{left: 12 right: 12 top: 8 bottom: 8}
                    text: ""
                }
                toc_item_btn := ButtonFlat{
                    width: Fill height: Fill
                    text: ""
                    enable_long_press: true
                    draw_bg +: {
                        color: #0000
                        color_hover: #x66877c20
                        color_down: #x4f776c30
                        color_focus: #x66877c20
                        border_color: #0000
                        border_color_hover: #0000
                        border_color_down: #0000
                        border_color_focus: #0000
                    }
                }
            }
        }
    }

    mod.widgets.ReaderJumpListBase = #(ReaderJumpList::register_widget(vm))
    mod.widgets.ReaderJumpList = set_type_default() do mod.widgets.ReaderJumpListBase{
        width: Fill height: Fill
        text_color: theme.color_text
        list := PortalList{
            width: Fill height: Fill
            padding: Inset{left: 8 right: 8 top: 8 bottom: 8}
            spacing: 5
            scroll_bar: ScrollBar{}
            JumpItem := RoundedView{
                width: Fill height: Fit
                new_batch: true
                flow: Overlay
                draw_bg.color: theme.color_bg_container
                draw_bg.border_radius: 7.0
                jump_label := Label{
                    width: Fill height: Fit
                    padding: 10
                    max_lines: 3
                    text_overflow: Ellipsis
                    text: ""
                    draw_text.text_style.font_size: 10
                }
                jump_btn := ButtonFlatter{
                    width: Fill height: Fill
                    text: ""
                    draw_bg.color: #0000
                    draw_bg.color_hover: #x66877c20
                    draw_bg.color_down: #x66877c30
                    draw_bg.border_color: #0000
                    draw_bg.border_color_hover: #0000
                    draw_bg.border_color_down: #0000
                }
            }
        }
    }

    let NoteCardTemplate = RoundedView{
        width: Fill height: Fit
        new_batch: true
        padding: 10
        flow: Down spacing: 6
        draw_bg.color: theme.color_bg_container
        draw_bg.border_radius: 7.0
        note_bound_id := Label{visible: false text: ""}
        note_quote_title := Label{
            width: Fill
            text: "引用"
            draw_text.color: theme.color_highlight
            draw_text.text_style.font_size: 9
        }
        note_quote := TextInput{
            width: Fill
            height: Fit
            is_multiline: true
            is_read_only: true
            draw_text.text_style.font_size: 10
        }
        note_body_title := Label{
            width: Fill
            text: "笔记"
            draw_text.color: theme.color_highlight
            draw_text.text_style.font_size: 9
        }
        note_body_input := TextInput{
            width: Fill
            height: 54
            is_multiline: true
            empty_text: "补充笔记（可编辑）"
            scroll_bar: ScrollBar{
                draw_bg +: {
                    color: #0000
                    color_hover: #x66877c88
                    color_drag: #x4f776cbb
                    border_color: #0000
                    border_color_hover: #0000
                    border_color_drag: #0000
                }
            }
        }
        note_actions := View{
            width: Fill height: Fit
            flow: Right
            align: Align{x: 1.0 y: 0.5}
            note_save_btn := ButtonFlat{ text: "保存" }
            note_delete_btn := ButtonFlatter{ text: "删除" }
        }
    }

    mod.widgets.AllNotesListBase = #(AllNotesList::register_widget(vm))
    mod.widgets.AllNotesList = set_type_default() do mod.widgets.AllNotesListBase{
        width: Fill height: Fill
        list := PortalList{
            width: Fill height: Fill spacing: 12 padding: 16
            scroll_bar: ScrollBar{}
            Note := RoundedView{
                width: Fill height: Fit flow: Down spacing: 10 padding: 16
                new_batch: true draw_bg.border_radius: 12.0
                source := Label{width: Fill text: "" draw_text.text_style.font_size: 11}
                quote := Label{width: Fill height: Fit text: "" draw_text.text_style.font_size: 12}
                body := Label{width: Fill height: Fit text: "" draw_text.text_style.font_size: 12}
            }
        }
    }

    mod.widgets.NoteListBase = #(NoteList::register_widget(vm))
    mod.widgets.NoteList = set_type_default() do mod.widgets.NoteListBase{
        width: Fill height: Fill
        list := PortalList{
            width: Fill height: Fill
            spacing: 8
            // Text inputs own pointer drags on desktop; mobile needs touch drag scrolling.
            drag_scrolling: #(cfg!(any(target_os = "android", target_os = "ios")))
            scroll_bar: ScrollBar{
                draw_bg +: {
                    color: #0000
                    color_hover: #x66877c88
                    color_drag: #x4f776cbb
                    border_color: #0000
                    border_color_hover: #0000
                    border_color_drag: #0000
                }
            }
            NoteCard := NoteCardTemplate{}
            NoteCardAlternate := NoteCardTemplate{}
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct TocList {
    #[deref]
    pub view: View,
    #[live]
    pub active_bg: Vec4f,
    #[live]
    pub inactive_bg: Vec4f,
    #[live]
    pub text_color: Vec4f,
    #[rust]
    pub activation_tap: ListTap,
}

impl Widget for TocList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let requested_id = CURRENT_ITEM
            .read()
            .unwrap()
            .as_ref()
            .map(|item| item.id.clone());
        let guard = CURRENT_BOOK.read().unwrap();
        let ready_book = guard
            .as_ref()
            .filter(|book| requested_id.as_deref() == Some(book.id.as_str()));
        let toc: &[readwise_core::books::epub_meta::TocEntry] =
            ready_book.map(|b| b.toc.as_slice()).unwrap_or(&[]);
        let current = CURRENT_CHAPTER.load(std::sync::atomic::Ordering::Relaxed);
        let current_block = CURRENT_READER_BLOCK.load(Ordering::Relaxed);
        let current_chunks = ready_book
            .and_then(|book| book.chapters.get(current))
            .map(|chapter| readwise_core::books::epub_meta::split_blocks(chapter));
        let active = current_chunks.as_deref().and_then(|chunks| {
            toc.iter()
                .enumerate()
                .filter(|(_, entry)| entry.chapter == current)
                .filter_map(|(index, entry)| {
                    let block = entry
                        .fragment
                        .as_deref()
                        .map_or(0, |fragment| reader_anchor_block(chunks, fragment));
                    (block <= current_block).then_some((index, block, entry.level))
                })
                .max_by_key(|(_, block, level)| (*block, *level))
                .map(|(index, _, _)| index)
        });

        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_shelf_list().borrow_mut() {
                list.set_item_range(cx, 0, toc.len());
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(entry) = toc.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(TocItem));
                    let label = item.label(cx, ids!(toc_item_label));
                    if label.text() != entry.title {
                        label.set_text(cx, &entry.title);
                    }
                    if let Some(mut inner) = label.borrow_mut() {
                        inner.draw_text.color = self.text_color;
                        inner.walk.margin.left = entry.level as f64 * 18.0;
                    }
                    if let Some(mut inner) = item.borrow_mut::<View>() {
                        let color = if Some(item_id) == active {
                            self.active_bg
                        } else {
                            self.inactive_bg
                        };
                        inner.draw_bg.draw_vars.set_dyn_instance(
                            cx,
                            id!(color),
                            &[color.x, color.y, color.z, color.w],
                        );
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let list = self.view.shelf_list(cx, ids!(list));
        let rect = current_clipped_rect(cx, list.area());
        let mut allow_click = self.activation_tap.allows_click(event, rect);
        let mut actions = cx.capture_actions(|cx| self.view.handle_event(cx, event, scope));
        // A touch that stops an existing flick is not a chapter selection.
        if list.scrolled(&actions) || list.was_scrolling() {
            self.activation_tap.cancel();
            allow_click = false;
        }
        if !allow_click {
            actions.retain(|action| {
                !action
                    .as_widget_action()
                    .is_some_and(|action| matches!(action.cast(), ButtonAction::Clicked(_)))
            });
        }
        cx.extend_actions(actions);
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ReaderJumpList {
    #[deref]
    pub view: View,
    #[live]
    pub bookmarks: bool,
    #[live]
    pub highlights: bool,
    #[live]
    pub text_color: Vec4f,
}

impl Widget for ReaderJumpList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let labels: Vec<String> = if self.bookmarks {
            READER_BOOKMARKS
                .read()
                .unwrap()
                .iter()
                .map(|bookmark| bookmark.label.clone())
                .collect()
        } else if self.highlights {
            READER_HIGHLIGHT_JUMPS
                .read()
                .unwrap()
                .iter()
                .map(|hit| format!("{} · {}", hit.chapter + 1, hit.excerpt))
                .collect()
        } else {
            READER_SEARCH_RESULTS
                .read()
                .unwrap()
                .iter()
                .map(|hit| format!("{} · {}", hit.chapter + 1, hit.excerpt))
                .collect()
        };
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, labels.len());
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(text) = labels.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(JumpItem));
                    let label = item.label(cx, ids!(jump_label));
                    if label.text() != *text {
                        label.set_text(cx, text);
                    }
                    if let Some(mut inner) = label.borrow_mut() {
                        inner.draw_text.color = self.text_color;
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct NoteList {
    #[deref]
    pub view: View,
    #[rust]
    pub projection_revision: usize,
    #[rust]
    pub alternate_template: bool,
}

impl Widget for NoteList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let projection = NOTES.read().unwrap();
        let language = *APP_LANGUAGE.read().unwrap();
        let palette = reader_scene_palette(
            *READER_BACKGROUND.read().unwrap(),
            *READER_THEME.read().unwrap(),
        );
        let note_input_palette = ReaderScenePalette {
            field: palette.surface,
            ..palette
        };
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, projection.entries.len());
                if self.projection_revision != projection.revision {
                    list.set_first_id_and_scroll(0, 0.0);
                    self.projection_revision = projection.revision;
                    self.alternate_template = !self.alternate_template;
                }
                let template = if self.alternate_template {
                    id!(NoteCardAlternate)
                } else {
                    id!(NoteCard)
                };
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(note) = projection.entry_for_item_id(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, template);
                    let (quote, body) = split_note_content(&note.content);
                    item.label(cx, ids!(note_quote_title))
                        .set_text(cx, crate::i18n::text(language, "quote"));
                    item.label(cx, ids!(note_body_title))
                        .set_text(cx, crate::i18n::text(language, "note"));
                    let binding = format!("{}:{}", projection.revision, note.id);
                    let bound_id = item.label(cx, ids!(note_bound_id));
                    let body_input = item.text_input(cx, ids!(note_body_input));
                    let placeholder = crate::i18n::text(language, "note_placeholder");
                    if body_input.empty_text() != placeholder {
                        body_input.set_empty_text(cx, placeholder.to_string());
                    }
                    if bound_id.text() != binding {
                        item.text_input(cx, ids!(note_quote)).set_text(cx, quote);
                        body_input.set_text(cx, body);
                        bound_id.set_text(cx, &binding);
                    }
                    item.widget(cx, ids!(note_delete_btn))
                        .set_text(cx, crate::i18n::text(language, "delete"));
                    item.widget(cx, ids!(note_save_btn))
                        .set_text(cx, crate::i18n::text(language, "save"));
                    let note_quote_title = item.widget(cx, ids!(note_quote_title));
                    let note_quote = item.widget(cx, ids!(note_quote));
                    let note_body_title = item.widget(cx, ids!(note_body_title));
                    let note_body_input = item.widget(cx, ids!(note_body_input));
                    let note_save = item.widget(cx, ids!(note_save_btn));
                    let note_delete = item.widget(cx, ids!(note_delete_btn));
                    apply_reader_surface_palette(cx, item.clone(), palette.surface, palette.border);
                    apply_reader_label_palette(cx, note_quote_title, palette.accent);
                    apply_reader_input_palette(cx, note_quote, note_input_palette);
                    apply_reader_label_palette(cx, note_body_title, palette.accent);
                    apply_reader_input_palette(cx, note_body_input, note_input_palette);
                    apply_reader_button_palette(cx, note_save, palette);
                    apply_reader_button_palette(cx, note_delete, palette);
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct AllNotesList {
    #[deref]
    pub view: View,
}
impl Widget for AllNotesList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let notes = ALL_NOTES.read().unwrap();
        let palette = reader_scene_palette(
            *READER_BACKGROUND.read().unwrap(),
            *READER_THEME.read().unwrap(),
        );
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, notes.len());
                while let Some(index) = list.next_visible_item(cx) {
                    let Some(note) = notes.get(index) else {
                        continue;
                    };
                    let item = list.item(cx, index, id!(Note));
                    let (quote, body) = split_note_content(&note.content);
                    item.label(cx, ids!(source))
                        .set_text(cx, note.book_title.as_deref().unwrap_or(tr("note")));
                    item.label(cx, ids!(quote)).set_text(cx, quote);
                    item.label(cx, ids!(body)).set_text(cx, body);
                    item.widget(cx, ids!(body))
                        .set_visible(cx, !body.is_empty());
                    apply_reader_surface_palette(cx, item.clone(), palette.field, palette.border);
                    for (id, color) in [
                        (id!(source), palette.accent),
                        (id!(quote), palette.text),
                        (id!(body), palette.muted),
                    ] {
                        let label = item.widget(cx, &[id]);
                        apply_reader_label_palette(cx, label, color);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}
