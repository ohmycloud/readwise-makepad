//! AI chat sessions, SSE streaming, custom skills editor, and local AI server management.

use crate::app::*;

impl App {
    pub(in crate::app) fn apply_local_ai_settings_to_ui(
        &self,
        cx: &mut Cx,
        settings: &readwise_core::local_ai::LocalAiSettings,
    ) {
        self.ui
            .text_input(cx, ids!(local_ai_binary))
            .set_text(cx, &settings.binary_path);
        self.ui
            .text_input(cx, ids!(local_ai_model_path))
            .set_text(cx, &settings.model_path);
        self.ui
            .text_input(cx, ids!(local_ai_port))
            .set_text(cx, &settings.port.to_string());
        self.ui
            .text_input(cx, ids!(local_ai_context))
            .set_text(cx, &settings.context_size.to_string());
        self.ui
            .text_input(cx, ids!(local_ai_threads))
            .set_text(cx, &settings.threads.to_string());
        self.ui
            .text_input(cx, ids!(local_ai_gpu_layers))
            .set_text(cx, &settings.gpu_layers.to_string());
        self.ui.check_box(cx, ids!(local_ai_auto_start)).set_active(
            cx,
            settings.auto_start,
            Animate::No,
        );
    }

    pub(in crate::app) fn local_ai_settings_from_ui(
        &self,
        cx: &Cx,
    ) -> Result<readwise_core::local_ai::LocalAiSettings, String> {
        fn number<T: std::str::FromStr>(value: String, label: &str) -> Result<T, String> {
            value
                .trim()
                .parse()
                .map_err(|_| format!("{label}必须是有效整数"))
        }

        Ok(readwise_core::local_ai::LocalAiSettings {
            binary_path: self
                .ui
                .text_input(cx, ids!(local_ai_binary))
                .text()
                .trim()
                .to_string(),
            model_path: self
                .ui
                .text_input(cx, ids!(local_ai_model_path))
                .text()
                .trim()
                .to_string(),
            port: number(self.ui.text_input(cx, ids!(local_ai_port)).text(), "端口")?,
            context_size: number(
                self.ui.text_input(cx, ids!(local_ai_context)).text(),
                "上下文长度",
            )?,
            threads: number(
                self.ui.text_input(cx, ids!(local_ai_threads)).text(),
                "线程数",
            )?,
            gpu_layers: number(
                self.ui.text_input(cx, ids!(local_ai_gpu_layers)).text(),
                "GPU 层数",
            )?,
            auto_start: self.ui.check_box(cx, ids!(local_ai_auto_start)).active(cx),
        })
    }

    pub(in crate::app) fn set_local_ai_running(&self, cx: &mut Cx, running: bool) {
        self.ui
            .widget(cx, ids!(local_ai_start))
            .set_visible(cx, !running);
        self.ui
            .widget(cx, ids!(local_ai_stop))
            .set_visible(cx, running);
    }

    pub(in crate::app) fn clear_skill_editor(&mut self, cx: &mut Cx) {
        self.ai.editing_skill_id = None;
        self.ui
            .label(cx, ids!(skill_editor_title))
            .set_text(cx, tr("new_skill_title"));
        self.ui
            .text_input(cx, ids!(skill_name_input))
            .set_text(cx, "");
        self.ui
            .text_input(cx, ids!(skill_name_input))
            .set_is_read_only(cx, false);
        self.ui
            .text_input(cx, ids!(skill_content_input))
            .set_text(cx, "");
        self.ui
            .check_box(cx, ids!(skill_active_edit))
            .set_active(cx, true, Animate::No);
        self.ui
            .label(cx, ids!(skill_editor_hint))
            .set_text(cx, tr("skill_editor_hint"));
    }

    pub(in crate::app) fn edit_skill(
        &mut self,
        cx: &mut Cx,
        skill: &readwise_core::skills::models::Skill,
    ) {
        self.ai.editing_skill_id = Some(skill.id.clone());
        self.ui.label(cx, ids!(skill_editor_title)).set_text(
            cx,
            if skill.is_system {
                if app_language() == AppLanguage::English {
                    "Edit System Skill"
                } else {
                    "编辑系统技能"
                }
            } else if app_language() == AppLanguage::English {
                "Edit Skill"
            } else {
                "编辑技能"
            },
        );
        self.ui
            .text_input(cx, ids!(skill_name_input))
            .set_text(cx, &skill.name);
        self.ui
            .text_input(cx, ids!(skill_name_input))
            .set_is_read_only(cx, skill.is_system);
        self.ui
            .text_input(cx, ids!(skill_content_input))
            .set_text(cx, &skill.content);
        self.ui
            .check_box(cx, ids!(skill_active_edit))
            .set_active(cx, skill.is_active, Animate::No);
        self.ui.label(cx, ids!(skill_editor_hint)).set_text(
            cx,
            if skill.is_system {
                tr("system_skill_hint")
            } else {
                tr("custom_skill_hint")
            },
        );
    }

    pub(in crate::app) fn refresh_pending_skill_indicator(&self, cx: &mut Cx) {
        let selected = self.ai.pending_skill_id.as_ref().and_then(|id| {
            SKILLS
                .read()
                .unwrap()
                .entries
                .iter()
                .find(|skill| &skill.id == id && skill.is_active && !skill.is_system)
                .map(|skill| skill.name.clone())
        });
        match selected {
            Some(name) => {
                let status = if app_language() == AppLanguage::English {
                    format!("Next message will use: {name}")
                } else {
                    format!("下一条消息将使用技能：{name}")
                };
                self.ui
                    .label(cx, ids!(chat_skill_status))
                    .set_text(cx, &status);
                self.ui
                    .widget(cx, ids!(chat_skill_clear))
                    .set_visible(cx, true);
            }
            None => {
                self.ui
                    .label(cx, ids!(chat_skill_status))
                    .set_text(cx, tr("no_skill_selected"));
                self.ui
                    .widget(cx, ids!(chat_skill_clear))
                    .set_visible(cx, false);
            }
        }
    }

    pub(in crate::app) fn use_skill_next(
        &mut self,
        cx: &mut Cx,
        skill: &readwise_core::skills::models::Skill,
    ) {
        if skill.is_system || !skill.is_active {
            return;
        }
        self.ai.pending_skill_id = Some(skill.id.clone());
        self.refresh_pending_skill_indicator(cx);
        self.activate_page(cx, AppPage::Chat);
        self.set_chat_status(
            cx,
            &if app_language() == AppLanguage::English {
                format!("Selected “{}”; enter the content to process", skill.name)
            } else {
                format!("已选择「{}」，请输入要处理的内容", skill.name)
            },
        );
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn stop_ai_timeout(&mut self, cx: &mut Cx) {
        if self.ai.timeout.0 != 0 {
            cx.stop_timer(self.ai.timeout);
            self.ai.timeout = Timer::default();
        }
    }

    pub(in crate::app) fn decode_ai_stream_event(
        &mut self,
        event: &Event,
        request: RequestId,
    ) -> Vec<AiSseUpdate> {
        let Event::NetworkResponses(responses) = event else {
            return Vec::new();
        };
        let mut updates = Vec::new();
        for response in responses {
            match response {
                NetworkResponse::HttpStreamChunk {
                    request_id,
                    response,
                } if *request_id == request.0 => {
                    if let Some(bytes) = response.get_body() {
                        updates.extend(self.ai.stream.push(bytes));
                    }
                }
                NetworkResponse::HttpStreamComplete { request_id, .. }
                    if *request_id == request.0 =>
                {
                    updates.extend(self.ai.stream.finish());
                    updates.push(AiSseUpdate::Done);
                }
                _ => {}
            }
        }
        updates
    }

    pub(in crate::app) fn set_chat_status(&self, cx: &mut Cx, text: &str) {
        self.ui.label(cx, ids!(chat_status)).set_text(cx, text);
        self.ui
            .label(cx, ids!(reader_chat_status))
            .set_text(cx, text);
    }

    pub(in crate::app) fn set_chat_streaming_controls(&self, cx: &mut Cx, visible: bool) {
        self.ui
            .widget(cx, ids!(chat_cancel))
            .set_visible(cx, visible);
        self.ui
            .widget(cx, ids!(reader_chat_cancel))
            .set_visible(cx, visible);
    }

    pub(in crate::app) fn set_reader_ai_visible(&mut self, cx: &mut Cx, visible: bool) {
        self.reader.ai_open = visible;
        if visible {
            self.reader.toc_open = false;
            self.reader.note_open = false;
            self.reader.bookmarks_open = false;
            self.reader.search_open = false;
        }
        self.sync_reader_panel_layout(cx);
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn configure_ai_backend(&mut self, cx: &mut Cx) {
        if self.ai.request.is_some() {
            self.cancel_chat(cx);
        }
        let (endpoint, model, api_key, is_local) = if let Some(session) = &self.ai.local_session {
            (
                session.endpoint(),
                readwise_core::local_ai::LOCAL_MODEL_ALIAS.to_string(),
                String::new(),
                true,
            )
        } else {
            let endpoint =
                match readwise_core::ai::normalize_chat_endpoint(&self.ai.settings.endpoint) {
                    Ok(endpoint) => endpoint,
                    Err(error) => {
                        self.ai.backend = None;
                        self.set_chat_status(cx, &error);
                        return;
                    }
                };
            (
                endpoint,
                self.ai.settings.model.trim().to_string(),
                self.ai.settings.api_key.clone(),
                false,
            )
        };
        if model.is_empty() {
            self.ai.backend = None;
            self.set_chat_status(cx, tr("model_name_required"));
            return;
        }
        self.ai.backend = Some(OpenAiClient::new(api_key, model.clone(), endpoint.clone()));
        let model_kind = if is_local {
            if app_language() == AppLanguage::English {
                "Local model"
            } else {
                "本地模型"
            }
        } else if app_language() == AppLanguage::English {
            "Remote model"
        } else {
            "远程模型"
        };
        self.set_chat_status(
            cx,
            &if app_language() == AppLanguage::English {
                format!("{model_kind} ready · {model} · {endpoint}")
            } else {
                format!("{model_kind}已就绪 · {model} · {endpoint}")
            },
        );
    }

    pub(in crate::app) fn redraw_chat(&self, cx: &mut Cx) {
        let main_widget = self.ui.widget(cx, ids!(chat_list));
        let reader_widget = self.ui.widget(cx, ids!(reader_chat_list));
        let main_list = main_widget.portal_list(cx, ids!(list));
        let reader_list = reader_widget.portal_list(cx, ids!(list));
        let items = {
            let data = CHAT_DATA.read().unwrap();
            data.messages.len() + usize::from(data.is_streaming)
        };
        if items > 0 {
            main_list.set_tail_range(true);
            main_list.set_first_id_and_scroll(items - 1, 0.0);
            reader_list.set_tail_range(true);
            reader_list.set_first_id_and_scroll(items - 1, 0.0);
        }
        main_widget.redraw(cx);
        reader_widget.redraw(cx);
    }

    pub(in crate::app) fn send_chat(&mut self, cx: &mut Cx) {
        let text = self.ui.text_input(cx, ids!(chat_input)).text();
        if self.send_chat_text(cx, text) {
            self.ui.text_input(cx, ids!(chat_input)).set_text(cx, "");
        }
    }

    pub(in crate::app) fn send_reader_chat(&mut self, cx: &mut Cx) {
        let text = self.ui.text_input(cx, ids!(reader_chat_input)).text();
        if self.send_chat_text(cx, text) {
            self.ui
                .text_input(cx, ids!(reader_chat_input))
                .set_text(cx, "");
        }
    }

    pub(in crate::app) fn send_chat_text(&mut self, cx: &mut Cx, text: String) -> bool {
        if self.ai.request.is_some() {
            self.set_chat_status(cx, tr("answer_in_progress"));
            return false;
        }
        if text.trim().is_empty() {
            return false;
        }
        if self.ai.backend.is_none() {
            self.set_chat_status(cx, tr("ai_not_configured"));
            return false;
        }
        if self.ai.chat_thread_id.is_none() {
            self.ai.chat_thread_id = Some(readwise_core::threads::new_thread_id());
        }

        let pending_skill = self.ai.pending_skill_id.as_ref().and_then(|id| {
            SKILLS
                .read()
                .unwrap()
                .entries
                .iter()
                .find(|skill| &skill.id == id && skill.is_active && !skill.is_system)
                .cloned()
        });
        let system_prompt = active_system_prompt();
        let visible_text = text.trim().to_string();
        let request_text = pending_skill.as_ref().map_or_else(
            || visible_text.clone(),
            |skill| {
                if app_language() == AppLanguage::English {
                    format!(
                        "Follow the skill template below when completing the request.\n\n[Skill: {}]\n{}\n\n[User request]\n{}",
                        skill.name, skill.content, visible_text
                    )
                } else {
                    format!(
                        "请严格按照下面的技能模板完成用户请求。\n\n【技能：{}】\n{}\n\n【用户请求】\n{}",
                        skill.name, skill.content, visible_text
                    )
                }
            },
        );

        let request_messages = {
            let mut data = CHAT_DATA.write().unwrap();
            data.messages.push(ChatMessage {
                role: ChatRole::User,
                text: visible_text,
            });
            data.streaming_text.clear();
            data.is_streaming = true;
            data.messages
                .iter()
                .enumerate()
                .map(|(index, message)| match message.role {
                    ChatRole::User if index + 1 == data.messages.len() => {
                        AiMessage::user(&request_text)
                    }
                    ChatRole::User => AiMessage::user(&message.text),
                    ChatRole::Assistant => AiMessage::assistant(&message.text),
                })
                .collect()
        };
        self.ai.stream.reset();
        let backend = self.ai.backend.as_mut().unwrap();
        self.ai.request = Some(backend.send_request(
            cx,
            AiRequest {
                messages: request_messages,
                system_prompt: Some(system_prompt),
            },
        ));
        if pending_skill.is_some() {
            self.ai.pending_skill_id = None;
            self.refresh_pending_skill_indicator(cx);
        }
        self.ai.timeout = cx.start_timeout(60.0);
        self.set_chat_streaming_controls(cx, true);
        self.set_chat_status(cx, tr("generating"));
        self.redraw_chat(cx);
        true
    }

    pub(in crate::app) fn cancel_chat(&mut self, cx: &mut Cx) {
        self.stop_ai_timeout(cx);
        let Some(request_id) = self.ai.request.take() else {
            return;
        };
        if let Some(backend) = &mut self.ai.backend {
            backend.cancel_request(cx, request_id);
        }
        let messages = {
            let mut data = CHAT_DATA.write().unwrap();
            let partial = std::mem::take(&mut data.streaming_text);
            if !partial.is_empty() {
                data.messages.push(ChatMessage {
                    role: ChatRole::Assistant,
                    text: partial,
                });
            }
            data.is_streaming = false;
            data.messages.clone()
        };
        spawn_save_chat(self.ai.chat_thread_id.clone(), messages);
        self.set_chat_streaming_controls(cx, false);
        self.set_chat_status(cx, tr("answer_stopped"));
        self.ai.stream.reset();
        self.redraw_chat(cx);
    }

    pub(in crate::app) fn clear_chat(&mut self, cx: &mut Cx) {
        self.cancel_chat(cx);
        let mut data = CHAT_DATA.write().unwrap();
        let revision = data.revision.wrapping_add(1);
        *data = ChatData {
            revision,
            ..Default::default()
        };
        drop(data);
        self.ai.chat_thread_id = None;
        self.set_chat_status(cx, tr("new_chat_ready"));
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn finish_chat(&mut self, cx: &mut Cx, fallback_text: String) {
        self.stop_ai_timeout(cx);
        let messages = {
            let mut data = CHAT_DATA.write().unwrap();
            let mut answer = std::mem::take(&mut data.streaming_text);
            if answer.is_empty() {
                answer = fallback_text;
            }
            if !answer.is_empty() {
                data.messages.push(ChatMessage {
                    role: ChatRole::Assistant,
                    text: answer,
                });
            }
            data.is_streaming = false;
            data.messages.clone()
        };
        self.ai.request = None;
        self.ai.stream.reset();
        self.set_chat_streaming_controls(cx, false);
        self.set_chat_status(cx, tr("answer_saving"));
        spawn_save_chat(self.ai.chat_thread_id.clone(), messages);
        self.redraw_chat(cx);
    }

    pub(in crate::app) fn fail_chat(&mut self, cx: &mut Cx, error: String) {
        self.stop_ai_timeout(cx);
        if let Some(request_id) = self.ai.request.take() {
            if let Some(backend) = &mut self.ai.backend {
                backend.cancel_request(cx, request_id);
            }
        }
        let messages = {
            let mut data = CHAT_DATA.write().unwrap();
            let partial = std::mem::take(&mut data.streaming_text);
            if !partial.is_empty() {
                data.messages.push(ChatMessage {
                    role: ChatRole::Assistant,
                    text: partial,
                });
            }
            data.is_streaming = false;
            data.messages.clone()
        };
        self.set_chat_streaming_controls(cx, false);
        self.set_chat_status(
            cx,
            &if app_language() == AppLanguage::English {
                format!("Request failed: {error}")
            } else {
                format!("请求失败：{error}")
            },
        );
        self.ai.stream.reset();
        spawn_save_chat(self.ai.chat_thread_id.clone(), messages);
        self.redraw_chat(cx);
    }

    pub(in crate::app) fn handle_skill_action(&mut self, cx: &mut Cx, skill_action: &SkillAction) {
        match skill_action {
            SkillAction::Loaded(skills) => {
                let count = skills.len();
                SKILLS.write().unwrap().replace(skills.clone());
                self.ui.label(cx, ids!(skills_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!(
                            "{count} skills · System skills apply automatically; custom skills can be used for the next request"
                        )
                    } else {
                        format!(
                            "共 {count} 个技能 · 系统技能自动生效，自定义技能可用于下一次提问"
                        )
                    },
                );
            }
            SkillAction::Saved(skills) => {
                SKILLS.write().unwrap().replace(skills.clone());
                let pending_still_available = self.ai.pending_skill_id.as_ref().is_some_and(|id| {
                    skills
                        .iter()
                        .any(|skill| &skill.id == id && skill.is_active && !skill.is_system)
                });
                if !pending_still_available {
                    self.ai.pending_skill_id = None;
                }
                self.refresh_pending_skill_indicator(cx);
                self.clear_skill_editor(cx);
                self.ui.label(cx, ids!(skills_status)).set_text(
                    cx,
                    if app_language() == AppLanguage::English {
                        "Skill saved ✓"
                    } else {
                        "技能已保存 ✓"
                    },
                );
            }
            SkillAction::Toggled(skills) => {
                SKILLS.write().unwrap().replace(skills.clone());
                let pending_still_available = self.ai.pending_skill_id.as_ref().is_some_and(|id| {
                    skills
                        .iter()
                        .any(|skill| &skill.id == id && skill.is_active && !skill.is_system)
                });
                if !pending_still_available {
                    self.ai.pending_skill_id = None;
                }
                self.refresh_pending_skill_indicator(cx);
                self.ui.label(cx, ids!(skills_status)).set_text(
                    cx,
                    if app_language() == AppLanguage::English {
                        "Skill status updated ✓"
                    } else {
                        "技能状态已更新 ✓"
                    },
                );
            }
            SkillAction::Deleted { skills, id } => {
                SKILLS.write().unwrap().replace(skills.clone());
                if self.ai.editing_skill_id.as_deref() == Some(id.as_str()) {
                    self.clear_skill_editor(cx);
                }
                if self.ai.pending_skill_id.as_deref() == Some(id.as_str()) {
                    self.ai.pending_skill_id = None;
                    self.refresh_pending_skill_indicator(cx);
                }
                self.ui.label(cx, ids!(skills_status)).set_text(
                    cx,
                    if app_language() == AppLanguage::English {
                        "Skill deleted"
                    } else {
                        "技能已删除"
                    },
                );
            }
            SkillAction::Error(error) => {
                self.ui.label(cx, ids!(skills_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Skill operation failed: {error}")
                    } else {
                        format!("技能操作失败：{error}")
                    },
                );
            }
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn handle_local_ai_action(&mut self, cx: &mut Cx, local_ai: &LocalAiAction) {
        match local_ai {
            LocalAiAction::Loaded(settings) => {
                self.ai.local_settings = settings.clone();
                self.apply_local_ai_settings_to_ui(cx, settings);
                self.ui
                    .widget(cx, ids!(local_ai_section))
                    .set_visible(cx, readwise_core::local_ai::LOCAL_AI_SUPPORTED);
                if settings.auto_start
                    && readwise_core::local_ai::LOCAL_AI_SUPPORTED
                    && !settings.model_path.trim().is_empty()
                {
                    self.ui.label(cx, ids!(local_ai_status)).set_text(
                        cx,
                        localized(
                            "正在自动加载本地模型…",
                            "Loading the local model automatically…",
                        ),
                    );
                    self.set_local_ai_running(cx, true);
                    spawn_start_local_ai(settings.clone());
                }
            }
            LocalAiAction::Saved(settings) => {
                self.ai.local_settings = settings.clone();
                self.apply_local_ai_settings_to_ui(cx, settings);
                self.ui.label(cx, ids!(local_ai_status)).set_text(
                    cx,
                    localized("本地 AI 设置已保存 ✓", "Local AI settings saved ✓"),
                );
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            LocalAiAction::Started { settings, session } => {
                self.ai.local_settings = settings.clone();
                self.ai.local_session = Some(session.clone());
                self.apply_local_ai_settings_to_ui(cx, settings);
                self.set_local_ai_running(cx, true);
                if self.ai.local_poll_timer.0 != 0 {
                    cx.stop_timer(self.ai.local_poll_timer);
                }
                self.ai.local_poll_timer = cx.start_interval(2.0);
                self.ui.label(cx, ids!(local_ai_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!(
                            "Local model running · PID {} · Port {} · Chat switched to the local service",
                            session.pid, session.port
                        )
                    } else {
                        format!(
                            "本地模型运行中 · PID {} · 端口 {} · 聊天已切换到本地服务",
                            session.pid, session.port
                        )
                    },
                );
                self.configure_ai_backend(cx);
            }
            LocalAiAction::Stopped => {
                if self.ai.local_poll_timer.0 != 0 {
                    cx.stop_timer(self.ai.local_poll_timer);
                    self.ai.local_poll_timer = Timer::default();
                }
                self.ai.local_session = None;
                self.set_local_ai_running(cx, false);
                self.ui.label(cx, ids!(local_ai_status)).set_text(
                    cx,
                    localized(
                        "本地服务已停止，聊天已恢复远程 API",
                        "Local service stopped; chat switched back to the remote API",
                    ),
                );
                self.configure_ai_backend(cx);
            }
            LocalAiAction::StartFailed(error) => {
                self.set_local_ai_running(cx, self.ai.local_session.is_some());
                self.ui.label(cx, ids!(local_ai_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Failed to start local model: {error}")
                    } else {
                        format!("本地模型启动失败：{error}")
                    },
                );
            }
            LocalAiAction::Error(error) => {
                self.ui.label(cx, ids!(local_ai_status)).set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("Local AI operation failed: {error}")
                    } else {
                        format!("本地 AI 操作失败：{error}")
                    },
                );
            }
        }
        self.ui.redraw(cx);
    }

    pub(in crate::app) fn handle_ai_state_action(&mut self, cx: &mut Cx, ai_state: &AiStateAction) {
        match ai_state {
            AiStateAction::Loaded {
                settings,
                thread_id,
                messages,
            } => {
                self.ai.settings = settings.clone();
                self.ai.chat_thread_id = thread_id.clone();
                self.ui
                    .text_input(cx, ids!(ai_endpoint))
                    .set_text(cx, &settings.endpoint);
                self.ui
                    .text_input(cx, ids!(ai_model))
                    .set_text(cx, &settings.model);
                self.ui
                    .text_input(cx, ids!(ai_api_key))
                    .set_text(cx, &settings.api_key);
                let mut data = CHAT_DATA.write().unwrap();
                let revision = data.revision.wrapping_add(1);
                *data = ChatData {
                    messages: messages
                        .iter()
                        .map(|message| ChatMessage {
                            role: match message.role {
                                readwise_core::threads::models::ThreadRole::User => ChatRole::User,
                                readwise_core::threads::models::ThreadRole::Assistant => {
                                    ChatRole::Assistant
                                }
                            },
                            text: message.content.clone(),
                        })
                        .collect(),
                    revision,
                    ..Default::default()
                };
                drop(data);
                self.configure_ai_backend(cx);
                // Restore the thread at its tail before the chat page's
                // first visible draw instead of animating from item zero.
                self.redraw_chat(cx);
            }
            AiStateAction::SettingsSaved(settings) => {
                self.ai.settings = settings.clone();
                self.ui
                    .text_input(cx, ids!(ai_endpoint))
                    .set_text(cx, &settings.endpoint);
                self.configure_ai_backend(cx);
                let status = self.ui.label(cx, ids!(ai_settings_status));
                status.set_text(cx, localized("AI 设置已保存 ✓", "AI settings saved ✓"));
                status.set_visible(cx, true);
            }
            AiStateAction::ThreadSaved(thread_id) => {
                if self.ai.chat_thread_id.as_deref() == Some(thread_id.as_str()) {
                    self.set_chat_status(cx, tr("answer_saved"));
                }
            }
            AiStateAction::Error(error) => {
                let status = self.ui.label(cx, ids!(ai_settings_status));
                status.set_text(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("AI data operation failed: {error}")
                    } else {
                        format!("AI 数据操作失败：{error}")
                    },
                );
                status.set_visible(cx, true);
                self.set_chat_status(
                    cx,
                    &if app_language() == AppLanguage::English {
                        format!("AI data operation failed: {error}")
                    } else {
                        format!("AI 数据操作失败：{error}")
                    },
                );
            }
        }
    }

    pub(in crate::app) fn handle_skill_list_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        let skill_list = controls
            .widget(cx, ids!(skill_list))
            .portal_list(cx, ids!(list));
        for (item_id, item) in skill_list.items_with_actions(actions) {
            let skill = SKILLS.read().unwrap().entry_for_item_id(item_id).cloned();
            let Some(skill) = skill else { continue };
            if let Some(is_active) = item.check_box(cx, ids!(skill_active)).changed(actions) {
                controls
                    .label(cx, ids!(skills_status))
                    .set_text(cx, localized("正在更新技能状态…", "Updating skill status…"));
                spawn_toggle_skill(skill.id.clone(), is_active);
            }
            if item.button(cx, ids!(skill_use)).clicked(actions) {
                self.use_skill_next(cx, &skill);
            }
            if item.button(cx, ids!(skill_edit)).clicked(actions) {
                self.edit_skill(cx, &skill);
            }
            if item.button(cx, ids!(skill_delete)).clicked(actions) && !skill.is_system {
                controls
                    .label(cx, ids!(skills_status))
                    .set_text(cx, localized("正在删除技能…", "Deleting skill…"));
                spawn_delete_skill(skill.id.clone());
            }
        }
    }

    pub(in crate::app) fn handle_skill_editor_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(skill_new)).clicked(actions)
            || controls.button(cx, ids!(skill_cancel)).clicked(actions)
        {
            self.clear_skill_editor(cx);
        }
        if controls.button(cx, ids!(skill_save)).clicked(actions) {
            let name = controls.text_input(cx, ids!(skill_name_input)).text();
            let content = controls.text_input(cx, ids!(skill_content_input)).text();
            if name.trim().is_empty() {
                controls.label(cx, ids!(skills_status)).set_text(
                    cx,
                    localized("技能名称不能为空", "Skill name cannot be empty"),
                );
            } else if content.trim().is_empty() {
                controls.label(cx, ids!(skills_status)).set_text(
                    cx,
                    localized("技能内容不能为空", "Skill prompt cannot be empty"),
                );
            } else {
                let is_active = controls.check_box(cx, ids!(skill_active_edit)).active(cx);
                controls
                    .label(cx, ids!(skills_status))
                    .set_text(cx, localized("正在保存技能…", "Saving skill…"));
                spawn_save_skill(self.ai.editing_skill_id.clone(), name, content, is_active);
            }
        }
        if controls.button(cx, ids!(chat_skill_clear)).clicked(actions) {
            self.ai.pending_skill_id = None;
            self.refresh_pending_skill_indicator(cx);
        }
    }

    pub(in crate::app) fn handle_chat_and_ai_settings_widget_actions(
        &mut self,
        cx: &mut Cx,
        controls: &AppUiIndex,
        actions: &Actions,
    ) {
        if controls.button(cx, ids!(chat_send)).clicked(actions)
            || controls
                .text_input(cx, ids!(chat_input))
                .returned(actions)
                .is_some()
        {
            self.send_chat(cx);
        }
        if controls.button(cx, ids!(reader_chat_send)).clicked(actions)
            || controls
                .text_input(cx, ids!(reader_chat_input))
                .returned(actions)
                .is_some()
        {
            self.send_reader_chat(cx);
        }
        if controls.button(cx, ids!(chat_cancel)).clicked(actions)
            || controls
                .button(cx, ids!(reader_chat_cancel))
                .clicked(actions)
            || controls.text_input(cx, ids!(chat_input)).escaped(actions)
            || controls
                .text_input(cx, ids!(reader_chat_input))
                .escaped(actions)
        {
            self.cancel_chat(cx);
        }
        if controls.button(cx, ids!(chat_clear)).clicked(actions)
            || controls
                .button(cx, ids!(reader_chat_clear))
                .clicked(actions)
        {
            self.clear_chat(cx);
        }
        if controls.button(cx, ids!(local_ai_save)).clicked(actions) {
            match self.local_ai_settings_from_ui(cx) {
                Ok(settings) => {
                    controls.label(cx, ids!(local_ai_status)).set_text(
                        cx,
                        localized("正在保存本地 AI 设置…", "Saving local AI settings…"),
                    );
                    spawn_save_local_ai_settings(settings);
                }
                Err(error) => controls
                    .label(cx, ids!(local_ai_status))
                    .set_text(cx, &error),
            }
        }
        if controls.button(cx, ids!(local_ai_start)).clicked(actions) {
            match self.local_ai_settings_from_ui(cx) {
                Ok(settings) => match settings.validate() {
                    Ok(()) => {
                        controls.label(cx, ids!(local_ai_status)).set_text(
                            cx,
                            localized(
                                "正在加载 GGUF 模型，首次启动可能需要几分钟…",
                                "Loading the GGUF model; the first start may take a few minutes…",
                            ),
                        );
                        self.set_local_ai_running(cx, true);
                        spawn_start_local_ai(settings);
                    }
                    Err(error) => controls
                        .label(cx, ids!(local_ai_status))
                        .set_text(cx, &error),
                },
                Err(error) => controls
                    .label(cx, ids!(local_ai_status))
                    .set_text(cx, &error),
            }
        }
        if controls.button(cx, ids!(local_ai_stop)).clicked(actions) {
            controls.label(cx, ids!(local_ai_status)).set_text(
                cx,
                localized("正在停止本地服务…", "Stopping local service…"),
            );
            spawn_stop_local_ai();
        }
        if controls.button(cx, ids!(ai_save)).clicked(actions) {
            let endpoint_input = controls.text_input(cx, ids!(ai_endpoint)).text();
            let endpoint = readwise_core::ai::normalize_chat_endpoint(&endpoint_input);
            let settings = endpoint.map(|endpoint| readwise_core::ai::AiSettings {
                endpoint,
                model: controls
                    .text_input(cx, ids!(ai_model))
                    .text()
                    .trim()
                    .to_string(),
                api_key: controls.text_input(cx, ids!(ai_api_key)).text(),
            });
            if let Err(error) = &settings {
                let status = controls.label(cx, ids!(ai_settings_status));
                status.set_text(cx, error);
                status.set_visible(cx, true);
            } else if let Ok(settings) = settings {
                if settings.model.is_empty() {
                    let status = controls.label(cx, ids!(ai_settings_status));
                    status.set_text(
                        cx,
                        localized("模型名称不能为空", "Model name cannot be empty"),
                    );
                    status.set_visible(cx, true);
                    return;
                }
                let status = controls.label(cx, ids!(ai_settings_status));
                status.set_text(cx, localized("正在保存…", "Saving…"));
                status.set_visible(cx, true);
                spawn_save_ai_settings(settings);
            }
        }
    }
}
