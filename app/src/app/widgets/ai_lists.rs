//! AI assistant list widgets: `ChatList` and `SkillList`.

use crate::app::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let SkillCardTemplate = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 7 padding: 10
        new_batch: true
        draw_bg.color: theme.color_bg_container
        draw_bg.border_radius: 8.0
        skill_top := View{
            width: Fill height: Fit
            flow: Right spacing: 8
            align: Align{y: 0.5}
            skill_name := Label{
                width: Fill height: Fit
                text: ""
                draw_text.text_style.font_size: 11
            }
            skill_kind := Label{
                width: Fit height: Fit
                text: ""
                draw_text.color: theme.color_highlight
                draw_text.text_style.font_size: 8.5
            }
        }
        skill_preview := Label{
            width: Fill height: Fit
            text: ""
            draw_text.color: theme.color_label_inner_inactive
            draw_text.text_style.font_size: 9
        }
        skill_actions := View{
            width: Fill height: Fit
            flow: Flow.Right{wrap: true} spacing: 4
            align: Align{y: 0.5}
            skill_active := CheckBox{text: "启用"}
            skill_use := ButtonFlatter{text: "下次提问使用"}
            skill_edit := ButtonFlatter{text: "编辑"}
            skill_delete := ButtonFlatter{text: "删除"}
        }
    }

    let ChatUserTemplate = RoundedView{
        width: Fill height: Fit
        margin: Inset{left: 90}
        padding: 12
        new_batch: true
        draw_bg.color: theme.color_bg_highlight_inline
        draw_bg.border_radius: 9.0
        message := Label{
            width: Fill height: Fit
            text: ""
            draw_text.text_style.font_size: 11
        }
    }
    let ChatAssistantTemplate = RoundedView{
        width: Fill height: Fit
        margin: Inset{right: 90}
        padding: 12
        new_batch: true
        draw_bg.color: theme.color_bg_container
        draw_bg.border_radius: 9.0
        message := Label{
            width: Fill height: Fit
            text: ""
            draw_text.text_style.font_size: 11
        }
    }
    mod.widgets.ChatListBase = #(ChatList::register_widget(vm))
    mod.widgets.ChatList = set_type_default() do mod.widgets.ChatListBase{
        width: Fill height: Fill
        list := PortalList{
            width: Fill height: Fill
            auto_tail: true
            // History restoration must land at the tail immediately. A smooth
            // tail makes a freshly-opened thread visibly traverse every message.
            smooth_tail: false
            spacing: 8
            padding: Inset{left: 20 right: 20 top: 12 bottom: 12}
            scroll_bar: ScrollBar{}
            User := ChatUserTemplate{}
            UserAlternate := ChatUserTemplate{}
            Assistant := ChatAssistantTemplate{}
            AssistantAlternate := ChatAssistantTemplate{}
        }
    }

    mod.widgets.SkillListBase = #(SkillList::register_widget(vm))
    mod.widgets.SkillList = set_type_default() do mod.widgets.SkillListBase{
        width: Fill height: Fill
        list := PortalList{
            width: Fill height: Fill
            spacing: 8
            padding: Inset{right: 8 bottom: 8}
            scroll_bar: ScrollBar{}
            SkillCard := SkillCardTemplate{}
            SkillCardAlternate := SkillCardTemplate{}
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ChatList {
    #[deref]
    pub view: View,
    #[live(false)]
    pub reader_style: bool,
    #[rust]
    pub last_revision: u64,
    #[rust]
    pub last_streaming_revision: u64,
    #[rust]
    pub was_streaming: bool,
    #[rust]
    pub last_style: Option<(AppLanguage, ReaderBackground, ReaderTheme)>,
    #[rust]
    pub last_width: Option<f64>,
    #[rust]
    pub alternate_template: bool,
}

impl Widget for ChatList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let width = cx.peek_walk_turtle(walk).size.x;
        let width_changed = self.last_width.is_none_or(|old| (old - width).abs() > 0.5);
        // Reading AI is also a narrow desktop sidebar. Reserve a small,
        // proportional gutter instead of the main chat's fixed 90px margin.
        let reader_message_inset = ((width - 8.0).max(0.0) * 0.06).min(24.0);
        let data = CHAT_DATA.read().unwrap();
        let language = *APP_LANGUAGE.read().unwrap();
        let background = *READER_BACKGROUND.read().unwrap();
        let theme = *READER_THEME.read().unwrap();
        let style = (language, background, theme);
        let style_changed = self.last_style != Some(style);
        let thread_changed = self.last_revision != data.revision;
        let streaming_changed = self.was_streaming != data.is_streaming
            || self.last_streaming_revision != data.streaming_revision;
        let palette = reader_scene_palette(background, theme);
        if thread_changed || style_changed || width_changed {
            // A script reload may reset a cached row's measured height to a
            // single line. Recreate only the visible rows when the whole
            // conversation, layout style or available width changes.
            self.alternate_template = !self.alternate_template;
        }
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                let message_count = data.messages.len();
                list.set_item_range(cx, 0, message_count + usize::from(data.is_streaming));
                while let Some(item_id) = list.next_visible_item(cx) {
                    if data.is_streaming && item_id == message_count {
                        let template = if self.alternate_template {
                            id!(AssistantAlternate)
                        } else {
                            id!(Assistant)
                        };
                        let (item, existed) = list.item_with_existed(cx, item_id, template);
                        if !existed
                            || thread_changed
                            || style_changed
                            || width_changed
                            || streaming_changed
                        {
                            if self.reader_style {
                                if let Some(mut row) = item.borrow_mut::<View>() {
                                    row.walk.margin = Inset {
                                        right: reader_message_inset,
                                        ..Inset::default()
                                    };
                                }
                            }
                            let text = if data.streaming_text.is_empty() {
                                if language == AppLanguage::English {
                                    "Thinking…"
                                } else {
                                    "思考中…"
                                }
                            } else {
                                &data.streaming_text
                            };
                            item.label(cx, ids!(message)).set_text(cx, text);
                            apply_reader_surface_palette(
                                cx,
                                item.clone(),
                                palette.surface,
                                palette.border,
                            );
                            let message_label = item.widget(cx, ids!(message));
                            apply_reader_label_palette(cx, message_label, palette.text);
                        }
                        item.draw_all_unscoped(cx);
                        continue;
                    }
                    let Some(message) = data.messages.get(item_id) else {
                        continue;
                    };
                    let template = match message.role {
                        ChatRole::User if self.alternate_template => id!(UserAlternate),
                        ChatRole::User => id!(User),
                        ChatRole::Assistant if self.alternate_template => id!(AssistantAlternate),
                        ChatRole::Assistant => id!(Assistant),
                    };
                    let (item, existed) = list.item_with_existed(cx, item_id, template);
                    let finished_stream_row =
                        self.was_streaming && !data.is_streaming && item_id + 1 == message_count;
                    if !existed
                        || thread_changed
                        || style_changed
                        || width_changed
                        || finished_stream_row
                    {
                        if self.reader_style {
                            if let Some(mut row) = item.borrow_mut::<View>() {
                                row.walk.margin = match message.role {
                                    ChatRole::User => Inset {
                                        left: reader_message_inset,
                                        ..Inset::default()
                                    },
                                    ChatRole::Assistant => Inset {
                                        right: reader_message_inset,
                                        ..Inset::default()
                                    },
                                };
                            }
                        }
                        item.label(cx, ids!(message)).set_text(cx, &message.text);
                        let background = match message.role {
                            ChatRole::User if self.reader_style => palette.field,
                            ChatRole::Assistant => palette.surface,
                            ChatRole::User => palette.surface,
                        };
                        apply_reader_surface_palette(cx, item.clone(), background, palette.border);
                        let message_label = item.widget(cx, ids!(message));
                        apply_reader_label_palette(cx, message_label, palette.text);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        self.last_revision = data.revision;
        self.last_streaming_revision = data.streaming_revision;
        self.was_streaming = data.is_streaming;
        self.last_style = Some(style);
        self.last_width = Some(width);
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

#[derive(Script, ScriptHook, Widget)]
pub struct SkillList {
    #[deref]
    pub view: View,
    #[rust]
    pub projection_revision: usize,
    #[rust]
    pub alternate_template: bool,
    #[rust]
    pub stacked: bool,
    #[rust]
    pub stacked_height: f64,
    #[rust]
    pub last_stacked_width: f64,
}

impl SkillList {
    pub fn set_stacked(&mut self, stacked: bool) {
        if self.stacked != stacked {
            self.stacked = stacked;
            if stacked {
                let count = SKILLS.read().unwrap().entries.len().max(1);
                self.stacked_height = (count as f64 * 180.0).max(160.0);
                self.last_stacked_width = 0.0;
            }
        }
    }
}

impl Widget for SkillList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, mut walk: Walk) -> DrawStep {
        let projection = SKILLS.read().unwrap();
        let language = *APP_LANGUAGE.read().unwrap();
        let entry_count = projection.entries.len();
        let avail_width = cx.turtle().inner_rect().size.x;
        let revision_changed = self.projection_revision != projection.revision;
        if self.stacked {
            let width_changed =
                avail_width.is_finite() && (avail_width - self.last_stacked_width).abs() > 1.0;
            if self.stacked_height <= 0.0 || revision_changed || width_changed {
                let estimate = (entry_count.max(1) as f64 * 180.0).max(160.0);
                self.stacked_height = self.stacked_height.max(estimate);
                if avail_width.is_finite() && avail_width > 0.0 {
                    self.last_stacked_width = avail_width;
                }
            }
            walk.height = Size::Fixed(self.stacked_height);
        }
        let mut drawn_count = 0usize;
        let mut measured_cards_height = 0.0f64;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, entry_count);
                if revision_changed {
                    list.set_first_id_and_scroll(0, 0.0);
                    self.projection_revision = projection.revision;
                    self.alternate_template = !self.alternate_template;
                } else if self.stacked {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                let template = if self.alternate_template {
                    id!(SkillCardAlternate)
                } else {
                    id!(SkillCard)
                };
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(skill) = projection.entry_for_item_id(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, template);
                    item.label(cx, ids!(skill_name)).set_text(cx, &skill.name);
                    item.label(cx, ids!(skill_kind)).set_text(
                        cx,
                        if skill.is_system {
                            if language == AppLanguage::English {
                                "System"
                            } else {
                                "系统"
                            }
                        } else {
                            if language == AppLanguage::English {
                                "Custom"
                            } else {
                                "自定义"
                            }
                        },
                    );
                    item.label(cx, ids!(skill_preview))
                        .set_text(cx, &preview_text(&skill.content, 100));
                    item.check_box(cx, ids!(skill_active)).set_active(
                        cx,
                        skill.is_active,
                        Animate::No,
                    );
                    item.widget(cx, ids!(skill_use))
                        .set_visible(cx, !skill.is_system && skill.is_active);
                    item.widget(cx, ids!(skill_delete))
                        .set_visible(cx, !skill.is_system);
                    item.widget(cx, ids!(skill_active))
                        .set_text(cx, crate::i18n::text(language, "enable"));
                    item.widget(cx, ids!(skill_use))
                        .set_text(cx, crate::i18n::text(language, "use_next"));
                    item.widget(cx, ids!(skill_edit))
                        .set_text(cx, crate::i18n::text(language, "edit"));
                    item.widget(cx, ids!(skill_delete))
                        .set_text(cx, crate::i18n::text(language, "delete"));
                    let skill_name = item.widget(cx, ids!(skill_name));
                    let skill_kind = item.widget(cx, ids!(skill_kind));
                    let skill_preview = item.widget(cx, ids!(skill_preview));
                    let skill_active = item.widget(cx, ids!(skill_active));
                    let skill_use = item.widget(cx, ids!(skill_use));
                    let skill_edit = item.widget(cx, ids!(skill_edit));
                    let skill_delete = item.widget(cx, ids!(skill_delete));
                    let palette = reader_scene_palette(
                        *READER_BACKGROUND.read().unwrap(),
                        *READER_THEME.read().unwrap(),
                    );
                    apply_reader_surface_palette(cx, item.clone(), palette.surface, palette.border);
                    apply_reader_label_palette(cx, skill_name, palette.text);
                    apply_reader_label_palette(cx, skill_kind, palette.accent);
                    apply_reader_label_palette(cx, skill_preview, palette.muted);
                    apply_reader_button_palette(cx, skill_active, palette);
                    apply_reader_button_palette(cx, skill_use, palette);
                    apply_reader_button_palette(cx, skill_edit, palette);
                    apply_reader_button_palette(cx, skill_delete, palette);
                    item.draw_all_unscoped(cx);
                    if self.stacked {
                        let card_h = item.area().rect(cx).size.y;
                        if card_h.is_finite() && card_h > 0.0 {
                            measured_cards_height += card_h;
                            drawn_count += 1;
                        }
                    }
                }
            }
        }
        if self.stacked {
            let target_height = if entry_count == 0 {
                48.0
            } else if drawn_count >= entry_count {
                let gaps = entry_count.saturating_sub(1) as f64 * 8.0;
                (measured_cards_height + gaps + 4.0).max(60.0)
            } else {
                // Grow until every skill card fits cleanly without an inner scrollbar.
                self.stacked_height + (entry_count - drawn_count) as f64 * 200.0
            };
            if (target_height - self.stacked_height).abs() > 1.0 {
                self.stacked_height = target_height;
                cx.cx.redraw_all();
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.stacked && matches!(event, Event::Scroll(_)) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}
