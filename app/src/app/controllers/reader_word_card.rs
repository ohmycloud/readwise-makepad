//! Offline word card, in-place mark-known gloss hiding, note composer, and inline ruby/link/image actions.

use crate::app::*;

pub(in crate::app) fn word_card_gloss_row_ids() -> [LiveId; 8] {
    [
        id!(card_gloss_row_0),
        id!(card_gloss_row_1),
        id!(card_gloss_row_2),
        id!(card_gloss_row_3),
        id!(card_gloss_row_4),
        id!(card_gloss_row_5),
        id!(card_gloss_row_6),
        id!(card_gloss_row_7),
    ]
}

impl App {
    pub(in crate::app) fn refresh_current_chapter(&mut self, cx: &mut Cx) {
        let location = self
            .current_reader_progress_snapshot(cx)
            .map(|snapshot| snapshot.location);
        let source_text = location.and_then(|location| {
            PARAGRAPHS
                .read()
                .unwrap()
                .get(location.block)
                .map(|text| readwise_core::vocab::annotate::rendered_text(text))
        });
        let chunks = {
            let mut guard = CURRENT_BOOK.write().unwrap();
            guard
                .as_mut()
                .and_then(|b| build_chapter_chunks(b, self.reader.chapter_idx))
        };
        if let Some(chunks) = chunks {
            let resume = location.filter(|location| {
                chunks.get(location.block).is_some_and(|text| {
                    source_text.as_deref()
                        == Some(readwise_core::vocab::annotate::rendered_text(text).as_str())
                })
            });
            replace_paragraphs(chunks);
            if let Some(mut reader) = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow_mut::<ChapterList>()
            {
                reader.page_turn.cancel();
                reader.pager.requested_source = resume
                    .and_then(|location| location.source.map(|source| (location.block, source)));
            }
        }
        self.invalidate_reader_pagination_layout(cx);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn hide_current_word_gloss(&mut self, cx: &mut Cx, lemma: &str) {
        if !silence_current_paragraph_glosses(lemma) {
            return;
        }
        self.redraw_reader_annotations(cx);
    }

    pub(in crate::app) fn open_offline_word_card(
        &mut self,
        cx: &mut Cx,
        word: String,
        lemma: String,
        gloss: String,
        anchor: WordCardAnchor,
        context: String,
        active_uid: Option<WidgetUid>,
    ) {
        self.overlays.word_card_context = context;
        self.overlays.word_card_copied = false;
        self.overlays.card = Some((word, lemma, gloss));
        self.overlays.word_card_anchor = Some(anchor);
        *crate::ruby_word::ACTIVE_WORD.write().unwrap() = active_uid;
        self.project_word_card(cx);
        self.ui.label(cx, ids!(card_hint)).set_text(cx, "");
        self.ui.widget(cx, ids!(card_hint)).set_visible(cx, false);
        self.ui
            .view(cx, ids!(card_body))
            .set_scroll_pos(cx, DVec2::default());
        self.position_word_card(cx);
        self.overlays.pending_word_card_layout = false;
        self.ui.widget(cx, ids!(chapter_list)).redraw(cx);
        self.ui.widget(cx, ids!(word_card_layer)).redraw(cx);
    }

    pub(in crate::app) fn project_word_card(&mut self, cx: &mut Cx) {
        let Some((word, lemma, gloss)) = self.overlays.card.clone() else {
            return;
        };
        let content = crate::reader_word_card::content(&word, &lemma, &gloss);
        self.ui.label(cx, ids!(card_word)).set_text(cx, &word);
        let row_ids = word_card_gloss_row_ids();
        let last_row = row_ids.len() - 1;
        let size = (READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(READER_FONT_DEFAULT)
            * 0.82)
            .clamp(10.5, 12.0);
        let gloss_font_size = size * 1.05;
        for (idx, row_id) in row_ids.iter().enumerate() {
            let row = self.ui.widget(cx, &[*row_id]);
            if idx < content.senses.len() {
                let text = if idx == last_row && content.senses.len() > row_ids.len() {
                    content.senses[idx..].join("；")
                } else {
                    content.senses[idx].clone()
                };
                row.set_visible(cx, true);
                row.label(cx, ids!(num))
                    .set_text(cx, &format!("{}.", idx + 1));
                row.label(cx, ids!(meaning)).set_text(cx, &text);
                for label_id in [id!(num), id!(meaning)] {
                    if let Some(mut label) = row.label(cx, &[label_id]).borrow_mut() {
                        label.draw_text.text_style.font_size = gloss_font_size;
                    }
                }
            } else {
                row.set_visible(cx, false);
                row.label(cx, ids!(num)).set_text(cx, "");
                row.label(cx, ids!(meaning)).set_text(cx, "");
            }
        }
        self.ui
            .label(cx, ids!(card_phonetic))
            .set_text(cx, &content.phonetic);
        self.ui
            .widget(cx, ids!(card_phonetic))
            .set_visible(cx, !content.phonetic.is_empty());
        self.ui
            .label(cx, ids!(card_pos))
            .set_text(cx, &content.part_of_speech);
        self.ui
            .widget(cx, ids!(card_pos_badge))
            .set_visible(cx, !content.part_of_speech.is_empty());
        self.overlays.word_card_content = Some(content);
        self.ui
            .label(cx, ids!(card_context))
            .set_text(cx, &self.overlays.word_card_context);
        let has_context = !self.overlays.word_card_context.is_empty();
        self.ui
            .widget(cx, ids!(card_context_group))
            .set_visible(cx, has_context);
        self.ui
            .widget(cx, ids!(card_speak_context_btn))
            .set_visible(cx, has_context);
        self.sync_pronunciation_accent_labels(cx);
        self.ui
            .widget(cx, ids!(card_copy_btn))
            .set_visible(cx, !self.overlays.word_card_copied);
        self.ui
            .widget(cx, ids!(card_copied_btn))
            .set_visible(cx, self.overlays.word_card_copied);
        self.ui.widget(cx, ids!(word_card)).set_visible(cx, true);
        for (id, font_size) in [
            (id!(card_word), (size * 1.9).clamp(20.0, 23.0)),
            (id!(card_context), size * 0.95),
            (id!(card_phonetic), size * 1.0),
        ] {
            if let Some(mut label) = self.ui.label(cx, &[id]).borrow_mut() {
                label.draw_text.text_style.font_size = font_size;
            }
        }
    }

    /// Fixed outer bounds on the very first frame; only the body scrolls.
    /// No measured-height correction that would move the card under a pointer.
    pub(in crate::app) fn position_word_card(&mut self, cx: &mut Cx) -> bool {
        let Some(anchor) = self.overlays.word_card_anchor else {
            return false;
        };
        let viewport = self
            .ui
            .widget(cx, ids!(chapter_list))
            .area()
            .clipped_rect(cx);
        if viewport.size.x <= 0.0 || viewport.size.y <= 0.0 {
            return false;
        }
        let viewport = reader_overlay_viewport(
            viewport,
            self.nav.responsive_window_size,
            self.nav.safe_area_insets,
        );
        let card = self.ui.view(cx, ids!(word_card));
        let width = word_card_width(viewport);
        let narrow = width < 400.0;
        let is_english = app_language() == AppLanguage::English;
        let action_style = word_card_action_style(width, is_english);
        let body_font_size = (READER_FONT_SIZE
            .read()
            .unwrap()
            .unwrap_or(READER_FONT_DEFAULT)
            * 0.82)
            .clamp(10.5, 12.0);
        let mut senses: Vec<String> = Vec::new();
        let mut phonetic_visible = false;
        let content = self.overlays.word_card_content.clone().or_else(|| {
            let (word, lemma, gloss) = self.overlays.card.as_ref()?;
            let resolved = crate::reader_word_card::content(word, lemma, gloss);
            self.overlays.word_card_content = Some(resolved.clone());
            Some(resolved)
        });
        if let Some(content) = content {
            senses = content.senses;
            self.ui
                .widget(cx, ids!(card_pos_badge))
                .set_visible(cx, !narrow && !content.part_of_speech.is_empty());
            let phonetic = if narrow && !content.part_of_speech.is_empty() {
                format!("{}  {}", content.phonetic, content.part_of_speech)
                    .trim()
                    .to_string()
            } else {
                content.phonetic
            };
            phonetic_visible = !phonetic.is_empty();
            self.ui
                .label(cx, ids!(card_phonetic))
                .set_text(cx, &phonetic);
            self.ui
                .widget(cx, ids!(card_phonetic))
                .set_visible(cx, phonetic_visible);
        }
        let hint_visible = self.ui.widget(cx, ids!(card_hint)).visible();
        let card_height = word_card_content_height(
            viewport,
            width,
            &senses,
            phonetic_visible,
            &self.overlays.word_card_context,
            hint_visible,
            body_font_size,
            action_style,
        );
        let (position, width) = word_card_geometry(viewport, anchor, card_height);
        let pad_x = if narrow { 14.0 } else { 18.0 };
        if let Some(mut head) = self.ui.view(cx, ids!(card_head)).borrow_mut() {
            head.layout.padding = Inset {
                left: pad_x,
                right: if narrow { 10.0 } else { 12.0 },
                top: if narrow { 11.0 } else { 12.0 },
                bottom: if narrow { 5.0 } else { 6.0 },
            };
        }
        if let Some(mut body) = self.ui.view(cx, ids!(card_body)).borrow_mut() {
            body.layout.padding = Inset {
                left: pad_x,
                right: pad_x,
                top: 4.0,
                bottom: 10.0,
            };
        }
        if let Some(mut foot) = self.ui.view(cx, ids!(card_foot)).borrow_mut() {
            foot.layout.padding = Inset {
                left: action_style.foot_pad_x,
                right: action_style.foot_pad_x,
                top: action_style.foot_pad_y,
                bottom: action_style.foot_pad_y,
            };
        }
        if let Some(mut actions_row) = self.ui.view(cx, ids!(card_actions)).borrow_mut() {
            actions_row.layout.spacing = action_style.row_spacing;
        }
        let style_key = (width.to_bits(), is_english);
        if self.overlays.word_card_action_style_key != Some(style_key) {
            let button_padding = Inset {
                left: action_style.button_pad_x,
                right: action_style.button_pad_x,
                top: 4.0,
                bottom: 4.0,
            };
            let icon_walk = Walk {
                width: Size::Fixed(action_style.icon_size),
                height: Size::Fixed(action_style.icon_size),
                ..Walk::default()
            };
            for id in [
                id!(add_vocab_btn),
                id!(card_dictionary_btn),
                id!(card_copy_btn),
                id!(card_copied_btn),
                id!(know_btn),
            ] {
                let mut button = self.ui.widget(cx, &[id]);
                script_apply_eval!(cx, button, {
                    height: #(action_style.button_height)
                    padding: #(button_padding)
                    spacing: #(action_style.button_spacing)
                    icon_walk: #(icon_walk)
                    draw_text +: { text_style +: { font_size: #(action_style.font_size) } }
                });
            }
            self.overlays.word_card_action_style_key = Some(style_key);
        }
        if let Some(mut label) = self.ui.label(cx, ids!(card_word)).borrow_mut() {
            label.walk.width = Size::Fit {
                min: None,
                max: Some(FitBound::Abs(
                    (width - if narrow { 112.0 } else { 200.0 }).max(40.0),
                )),
            };
            label.draw_text.text_style.font_size = if narrow {
                20.0
            } else {
                (body_font_size * 1.9).clamp(20.0, 23.0)
            };
        }
        let Some(mut inner) = card.borrow_mut() else {
            return false;
        };
        let old_position = inner.walk.abs_pos;
        let old_width = match inner.walk.width {
            Size::Fixed(value) => value,
            _ => -1.0,
        };
        let old_height = match inner.walk.height {
            Size::Fixed(value) => value,
            _ => -1.0,
        };
        let changed = old_position
            .map(|old| (old.x - position.x).abs() > 0.5 || (old.y - position.y).abs() > 0.5)
            .unwrap_or(true)
            || (old_width - width).abs() > 0.5
            || (old_height - card_height).abs() > 0.5;
        inner.walk.abs_pos = Some(position);
        inner.walk.width = Size::Fixed(width);
        inner.walk.height = Size::Fixed(card_height);
        drop(inner);
        let (arrow_x, show_top, show_bottom) =
            word_card_arrow_layout(position, width, card_height, anchor);
        for (id, visible, y) in [
            (id!(word_card_arrow), show_top, position.y - 12.0),
            (
                id!(word_card_arrow_bottom),
                show_bottom,
                position.y + card_height - 1.0,
            ),
        ] {
            let arrow = self.ui.view(cx, &[id]);
            if let Some(mut inner) = arrow.borrow_mut() {
                inner.walk.abs_pos = Some(dvec2(arrow_x, y));
            }
            arrow.set_visible(cx, visible);
        }
        changed
    }

    pub(in crate::app) fn close_word_card(&mut self, cx: &mut Cx) {
        self.overlays.card = None;
        self.overlays.word_card_content = None;
        self.overlays.word_card_anchor = None;
        self.overlays.pending_word_card_layout = false;
        self.overlays.word_card_context.clear();
        self.overlays.word_card_copied = false;
        *crate::ruby_word::ACTIVE_WORD.write().unwrap() = None;
        self.ui.widget(cx, ids!(chapter_list)).redraw(cx);
        for id in [
            id!(word_card),
            id!(word_card_arrow),
            id!(word_card_arrow_bottom),
        ] {
            self.ui.widget(cx, &[id]).set_visible(cx, false);
        }
        self.ui.widget(cx, ids!(word_card_layer)).redraw(cx);
    }

    pub(in crate::app) fn replace_notes(
        &self,
        cx: &mut Cx,
        notes: Vec<readwise_core::notes::models::Note>,
    ) {
        let is_empty = notes.is_empty();
        NOTES.write().unwrap().replace(notes);
        self.ui
            .widget(cx, ids!(note_empty))
            .set_visible(cx, is_empty);
        let note_list = self.ui.widget(cx, ids!(note_list));
        note_list.set_visible(cx, !is_empty);
        note_list
            .portal_list(cx, ids!(list))
            .set_first_id_and_scroll(0, 0.0);
        note_list.redraw(cx);
    }

    pub(in crate::app) fn open_note_composer(&mut self, cx: &mut Cx) {
        let quote = SELECTED_TEXT.read().unwrap().trim().to_string();
        if quote.is_empty() {
            return;
        }
        self.reader.note_quote_text = quote;
        self.reader.note_open = true;
        self.reader.toc_open = false;
        self.reader.bookmarks_open = false;
        self.reader.ai_open = false;
        self.reader.search_open = false;
        self.sync_reader_panel_layout(cx);
        self.ui
            .widget(cx, ids!(note_composer))
            .set_visible(cx, true);
        self.ui
            .text_input(cx, ids!(note_quote))
            .set_text(cx, &self.reader.note_quote_text);
        self.ui.text_input(cx, ids!(note_extra)).set_text(cx, "");
        self.ui.label(cx, ids!(note_hint)).set_text(
            cx,
            localized(
                "补充内容可留空；保存后引用会一并进入笔记。",
                "Extra text is optional; the quote is saved with the note.",
            ),
        );
        self.reset_selection_action_hover(cx);
        self.ui.widget(cx, ids!(sel_bar)).set_visible(cx, false);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn close_note_composer(&mut self, cx: &mut Cx) {
        self.reader.note_quote_text.clear();
        self.ui
            .widget(cx, ids!(note_composer))
            .set_visible(cx, false);
        self.ui.text_input(cx, ids!(note_extra)).set_text(cx, "");
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn save_note_from_composer(&mut self, cx: &mut Cx, extra: String) {
        let Some(item) = CURRENT_ITEM.read().unwrap().clone() else {
            self.ui.label(cx, ids!(note_hint)).set_text(
                cx,
                localized("请先从书库打开一本书", "Open a book from the Library first"),
            );
            return;
        };
        if self.reader.note_quote_text.trim().is_empty() && extra.trim().is_empty() {
            return;
        }
        self.ui
            .label(cx, ids!(note_hint))
            .set_text(cx, localized("保存中…", "Saving…"));
        let selection_range = *SEL_RANGE.read().unwrap();
        let book_id = CURRENT_BOOK
            .read()
            .unwrap()
            .as_ref()
            .map(|book| book.id.clone());
        if let (Some(range), Some(book_id)) = (selection_range, book_id) {
            if self.selected_highlight_ids().is_empty() {
                spawn_add_highlight(book_id, self.reader.chapter_idx, range);
            }
        }
        spawn_create_note(item, self.reader.note_quote_text.clone(), extra);
    }

    /// 注音相关配置行的显隐（跟随总开关）。

    pub(in crate::app) fn handle_card_action(&mut self, cx: &mut Cx, card: &CardAction) {
        match card {
            CardAction::VocabAdded(added) => {
                let hint = if *added {
                    localized("已加入生词本 ✓", "Added to Vocabulary ✓")
                } else {
                    localized("生词本里已有这个词", "This word is already in Vocabulary")
                };
                self.ui.label(cx, ids!(card_hint)).set_text(cx, hint);
                self.ui.widget(cx, ids!(card_hint)).set_visible(cx, true);
                if self.overlays.word_card_anchor.is_some() {
                    self.position_word_card(cx);
                    self.ui.widget(cx, ids!(word_card_layer)).redraw(cx);
                }
                self.set_selection_hint(cx, hint);
                if *added {
                    spawn_load_vocab();
                }
            }
            CardAction::MarkKnownSaved { lemma, known_count } => {
                if let Some(known_count) = known_count {
                    self.project_known_word_count(cx, *known_count);
                }
                let changed = CURRENT_BOOK
                    .write()
                    .unwrap()
                    .as_mut()
                    .filter(|book| !book.known_words.contains(lemma))
                    .map(|book| book.mark_word_known(lemma))
                    .is_some();
                if changed {
                    self.hide_current_word_gloss(cx, lemma);
                }
            }
            CardAction::MarkKnownFailed {
                lemma,
                book_id,
                error,
            } => {
                let restored = CURRENT_BOOK
                    .write()
                    .unwrap()
                    .as_mut()
                    .filter(|book| book_id.as_deref() == Some(book.id.as_str()))
                    .map(|book| book.unmark_word_known(lemma))
                    .is_some();
                if restored {
                    self.refresh_current_chapter(cx);
                }
                self.ui.label(cx, ids!(status)).set_text(
                    cx,
                    &format!(
                        "{}: {error}",
                        localized("标记已认识失败", "Could not mark word known")
                    ),
                );
            }
        }
    }

    pub(in crate::app) fn handle_note_action(&mut self, cx: &mut Cx, note: &NoteAction) {
        match note {
            NoteAction::Refreshed {
                book_id,
                notes,
                message,
                finish_composer,
            } => {
                let is_current = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .map(|book| book.id.as_str() == book_id.as_str())
                    .unwrap_or(false);
                if !is_current {
                    return;
                }
                let count = notes.len();
                self.replace_notes(cx, notes.clone());
                let text = message.clone().unwrap_or_else(|| {
                    if app_language() == AppLanguage::English {
                        format!("{count} notes")
                    } else {
                        format!("共 {count} 条笔记")
                    }
                });
                self.ui.label(cx, ids!(note_hint)).set_text(cx, &text);
                if *finish_composer {
                    self.close_note_composer(cx);
                    self.clear_reader_selection(cx);
                }
                self.ui.redraw(cx);
            }
            NoteAction::Error(e) => {
                self.ui.label(cx, ids!(note_hint)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Note operation failed: {e}")
                    } else {
                        format!("笔记操作失败：{e}")
                    },
                );
            }
        }
    }

    pub(in crate::app) fn handle_reader_inline_widget_action(
        &mut self,
        cx: &mut Cx,
        action: &WidgetAction,
    ) {
        match action.cast() {
            ChapterImageAction::Open(path) => {
                self.open_reader_image_viewer(cx, &path);
                return;
            }
            ChapterImageAction::OpenData(png) => {
                self.open_reader_figure_viewer(cx, &png);
                return;
            }
            ChapterImageAction::None => {}
        }
        if let HtmlLinkAction::Clicked { url, .. } = action.cast() {
            if let Some(word) = url.strip_prefix("w:") {
                let status = if app_language() == AppLanguage::English {
                    format!("Word: {word}")
                } else {
                    format!("点词：{word}")
                };
                self.ui.label(cx, ids!(status)).set_text(cx, &status);
            } else {
                let target = CURRENT_BOOK
                    .read()
                    .unwrap()
                    .as_ref()
                    .map(|book| resolve_reader_link(book, self.reader.chapter_idx, &url));
                match target {
                    Some(ReaderLinkTarget::External(url)) => cx.open_url(&url, OpenUrlInPlace::No),
                    Some(ReaderLinkTarget::Image(path)) => self.open_reader_image_viewer(cx, &path),
                    Some(ReaderLinkTarget::Chapter { index, fragment }) => {
                        let block = CURRENT_BOOK
                            .write()
                            .unwrap()
                            .as_mut()
                            .and_then(|book| build_chapter_chunks(book, index))
                            .map(|chunks| {
                                fragment
                                    .as_deref()
                                    .map_or(0, |id| reader_anchor_block(&chunks, id))
                            })
                            .unwrap_or(0);
                        self.set_chapter_at(cx, index, block, 0.0, true);
                    }
                    _ => self
                        .ui
                        .label(cx, ids!(status))
                        .set_text(cx, localized("无法打开此链接", "Cannot open this link")),
                }
            }
        }
        if let RubyWordAction::Clicked {
            word,
            gloss,
            anchor,
            bounds,
        } = action.cast()
        {
            let word = word
                .trim_end_matches(['.', ',', ';', ':', '!', '?'])
                .to_string();
            let lemma = readwise_core::vocab::lemma::lemmatize(&word);
            let context = self
                .ui
                .widget(cx, ids!(chapter_list))
                .borrow::<ChapterList>()
                .and_then(|reader| reader.hit_block_char(cx, anchor))
                .and_then(|(block, offset)| {
                    PARAGRAPHS.read().unwrap().get(block).map(|html| {
                        crate::reader_word_card::context_sentence(
                            &readwise_core::vocab::annotate::rendered_text(html),
                            offset,
                        )
                    })
                })
                .unwrap_or_default();
            self.open_offline_word_card(
                cx,
                word,
                lemma,
                gloss,
                WordCardAnchor::from_rect(bounds),
                context,
                Some(action.widget_uid),
            );
        }
    }

    pub(in crate::app) fn handle_note_and_word_card_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(note_save_btn)).clicked(actions) {
            let extra = controls.text_input(cx, ids!(note_extra)).text();
            self.save_note_from_composer(cx, extra);
        }
        if let Some((extra, _)) = controls.text_input(cx, ids!(note_extra)).returned(actions) {
            self.save_note_from_composer(cx, extra);
        }
        if controls.button(cx, ids!(note_cancel_btn)).clicked(actions) {
            self.close_note_composer(cx);
        }
        if controls.button(cx, ids!(note_close_btn)).clicked(actions) {
            self.reader.note_open = false;
            self.close_note_composer(cx);
            self.sync_reader_panel_layout(cx);
        }
        if controls.button(cx, ids!(card_speak_btn)).clicked(actions) {
            if let Some((word, _, _)) = &self.overlays.card {
                if cfg!(any(
                    target_os = "macos",
                    target_os = "windows",
                    target_os = "linux",
                    target_os = "ios",
                    target_os = "android"
                )) {
                    speak_text(word.clone());
                } else {
                    controls.label(cx, ids!(card_hint)).set_text(
                        cx,
                        localized(
                            "此平台暂不支持发音，可在词典中收听",
                            "Audio is not supported here; listen in the dictionary",
                        ),
                    );
                    controls.widget(cx, ids!(card_hint)).set_visible(cx, true);
                }
            }
        }
        if controls.button(cx, ids!(card_accent_btn)).clicked(actions) {
            self.toggle_pronunciation_accent(cx);
            if let Some((word, _, _)) = &self.overlays.card {
                speak_text(word.clone());
            }
        }
        if controls
            .button(cx, ids!(card_speak_context_btn))
            .clicked(actions)
        {
            if !self.overlays.word_card_context.trim().is_empty() {
                speak_text(self.overlays.word_card_context.clone());
            }
        }
        if controls
            .button(cx, ids!(card_dictionary_btn))
            .clicked(actions)
        {
            if let Some((word, _, _)) = &self.overlays.card {
                cx.open_url(
                    &format!(
                        "https://www.youdao.com/result?word={}&lang=en",
                        percent_encode_query(word)
                    ),
                    OpenUrlInPlace::No,
                );
            }
        }
        if controls.button(cx, ids!(card_copy_btn)).clicked(actions)
            || controls.button(cx, ids!(card_copied_btn)).clicked(actions)
        {
            if let Some((word, _, _)) = &self.overlays.card {
                cx.copy_to_clipboard(word);
                self.overlays.word_card_copied = true;
                controls.widget(cx, ids!(card_copy_btn)).set_visible(cx, false);
                controls
                    .widget(cx, ids!(card_copied_btn))
                    .set_visible(cx, true);
                controls.widget(cx, ids!(word_card_layer)).redraw(cx);
            }
        }
        if controls.button(cx, ids!(close_card_btn)).clicked(actions) {
            self.close_word_card(cx);
            controls.redraw(cx);
        }
        if controls.button(cx, ids!(add_vocab_btn)).clicked(actions) {
            if let Some((word, lemma, gloss)) = self.overlays.card.clone() {
                let book_id = CURRENT_ITEM.read().unwrap().as_ref().map(|i| i.id.clone());
                let context = (!self.overlays.word_card_context.trim().is_empty())
                    .then(|| self.overlays.word_card_context.clone());
                controls
                    .label(cx, ids!(card_hint))
                    .set_text(cx, localized("加入中…", "Adding…"));
                controls.widget(cx, ids!(card_hint)).set_visible(cx, true);
                self.position_word_card(cx);
                controls.widget(cx, ids!(word_card_layer)).redraw(cx);
                spawn_add_vocab(lemma, word, gloss, book_id, context);
            }
        }
        if controls.button(cx, ids!(know_btn)).clicked(actions) {
            if let Some((_, lemma, _)) = self.overlays.card.clone() {
                self.close_word_card(cx);
                let book_id = CURRENT_BOOK.write().unwrap().as_mut().map(|book| {
                    book.mark_word_known(&lemma);
                    book.id.clone()
                });
                if book_id.is_some() {
                    self.hide_current_word_gloss(cx, &lemma);
                }
                spawn_mark_known(lemma, book_id);
            }
        }
    }
}
