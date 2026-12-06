//! AI chat SSE stream decoder, remote/local AI workers, and custom skill CRUD workers.

use crate::app::*;

#[derive(Debug)]
pub(in crate::app) enum SkillAction {
    Loaded(Vec<readwise_core::skills::models::Skill>),
    Saved(Vec<readwise_core::skills::models::Skill>),
    Toggled(Vec<readwise_core::skills::models::Skill>),
    Deleted {
        skills: Vec<readwise_core::skills::models::Skill>,
        id: String,
    },
    Error(String),
}

pub(in crate::app) fn spawn_load_skills() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        match db.list_skills() {
            Ok(skills) => Cx::post_action(SkillAction::Loaded(skills)),
            Err(error) => Cx::post_action(SkillAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_save_skill(
    id: Option<String>,
    name: String,
    content: String,
    is_active: bool,
) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        let result = match id {
            Some(id) => db.update_skill(&id, &name, &content, is_active).map(|_| ()),
            None => db.create_skill(&name, &content, is_active).map(|_| ()),
        };
        if let Err(error) = result {
            Cx::post_action(SkillAction::Error(error));
            return;
        }
        match db.list_skills() {
            Ok(skills) => Cx::post_action(SkillAction::Saved(skills)),
            Err(error) => Cx::post_action(SkillAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_toggle_skill(id: String, is_active: bool) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.set_skill_active(&id, is_active) {
            Cx::post_action(SkillAction::Error(error));
            return;
        }
        match db.list_skills() {
            Ok(skills) => Cx::post_action(SkillAction::Toggled(skills)),
            Err(error) => Cx::post_action(SkillAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_delete_skill(id: String) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.delete_skill(&id) {
            Cx::post_action(SkillAction::Error(error));
            return;
        }
        match db.list_skills() {
            Ok(skills) => Cx::post_action(SkillAction::Deleted { skills, id }),
            Err(error) => Cx::post_action(SkillAction::Error(error)),
        }
    });
}

pub(in crate::app) fn active_system_prompt() -> String {
    let prompts = SKILLS
        .read()
        .unwrap()
        .entries
        .iter()
        .filter(|skill| skill.is_system && skill.is_active)
        .map(|skill| skill.content.trim())
        .filter(|content| !content.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if prompts.is_empty() {
        "You are a concise reading assistant. Explain English text clearly, and answer in the user's language."
            .to_string()
    } else {
        prompts
    }
}

pub(in crate::app) enum AiWireOutcome {
    NonStreamComplete(String),
    Failure(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum AiSseUpdate {
    ReasoningStarted,
    Text(String),
    Done,
    Failure(String),
}

/// `HttpStreamChunk` 是任意网络分片，不保证恰好落在一个 SSE/UTF-8 边界上。
/// makepad_ai 当前逐 chunk 解析会丢掉被拆开的 JSON，因此在 App 层保留增量缓冲。
#[derive(Default)]
pub(in crate::app) struct AiSseDecoder {
    pub(in crate::app) pending: Vec<u8>,
    pub(in crate::app) saw_reasoning: bool,
    pub(in crate::app) saw_content: bool,
}

impl AiSseDecoder {
    pub(in crate::app) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(in crate::app) fn push(&mut self, bytes: &[u8]) -> Vec<AiSseUpdate> {
        self.pending.extend_from_slice(bytes);
        let mut updates = Vec::new();
        while let Some((frame_end, delimiter_len)) = sse_frame_boundary(&self.pending) {
            let mut consumed: Vec<u8> = self.pending.drain(..frame_end + delimiter_len).collect();
            consumed.truncate(frame_end);
            let Ok(frame) = String::from_utf8(consumed) else {
                updates.push(AiSseUpdate::Failure(
                    "AI 返回了无效的 UTF-8 流数据".to_string(),
                ));
                continue;
            };
            let payload = frame
                .lines()
                .filter_map(|line| line.trim_end_matches('\r').strip_prefix("data:"))
                .map(|data| data.strip_prefix(' ').unwrap_or(data))
                .collect::<Vec<_>>()
                .join("\n");
            if payload.is_empty() {
                continue;
            }
            if payload == "[DONE]" {
                updates.push(AiSseUpdate::Done);
                continue;
            }
            let json: serde_json::Value = match serde_json::from_str(&payload) {
                Ok(json) => json,
                Err(error) => {
                    updates.push(AiSseUpdate::Failure(format!(
                        "无法解析 AI 流式响应：{error}"
                    )));
                    continue;
                }
            };
            updates.extend(self.decode_json(&json));
        }
        updates
    }

    pub(in crate::app) fn finish(&mut self) -> Vec<AiSseUpdate> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        if let Ok(text) = std::str::from_utf8(&self.pending) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(text.trim()) {
                self.pending.clear();
                return self.decode_json(&json);
            }
        }
        self.pending.extend_from_slice(b"\n\n");
        self.push(&[])
    }

    pub(in crate::app) fn decode_json(&mut self, json: &serde_json::Value) -> Vec<AiSseUpdate> {
        if let Some(error) = json
            .pointer("/error/message")
            .and_then(|error| error.as_str())
            .or_else(|| json.get("error").and_then(|error| error.as_str()))
        {
            return vec![AiSseUpdate::Failure(error.to_string())];
        }
        let mut updates = Vec::new();
        let reasoning = json
            .pointer("/choices/0/delta/reasoning_content")
            .or_else(|| json.pointer("/choices/0/message/reasoning_content"))
            .and_then(|value| value.as_str())
            .filter(|text| !text.is_empty());
        if reasoning.is_some() && !self.saw_reasoning {
            self.saw_reasoning = true;
            updates.push(AiSseUpdate::ReasoningStarted);
        }
        if let Some(text) = json
            .pointer("/choices/0/delta/content")
            .or_else(|| json.pointer("/choices/0/message/content"))
            .and_then(|value| value.as_str())
            .filter(|text| !text.is_empty())
        {
            self.saw_content = true;
            updates.push(AiSseUpdate::Text(text.to_string()));
        }
        updates
    }
}

pub(in crate::app) fn sse_frame_boundary(bytes: &[u8]) -> Option<(usize, usize)> {
    let lf = bytes.windows(2).position(|window| window == b"\n\n");
    let crlf = bytes.windows(4).position(|window| window == b"\r\n\r\n");
    match (lf, crlf) {
        (Some(lf), Some(crlf)) if lf <= crlf => Some((lf, 2)),
        (Some(_), Some(crlf)) => Some((crlf, 4)),
        (Some(lf), None) => Some((lf, 2)),
        (None, Some(crlf)) => Some((crlf, 4)),
        (None, None) => None,
    }
}

pub(in crate::app) fn response_error_text(status: u16, body: Option<String>) -> String {
    let detail = body
        .as_deref()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(body).ok())
        .and_then(|json| {
            json.pointer("/error/message")
                .or_else(|| json.get("message"))
                .or_else(|| json.get("detail"))
                .and_then(|value| value.as_str())
                .map(str::to_owned)
        })
        .or_else(|| {
            body.map(|body| {
                let compact = body.split_whitespace().collect::<Vec<_>>().join(" ");
                compact.chars().take(240).collect()
            })
        })
        .filter(|detail| !detail.is_empty())
        .unwrap_or_else(|| "服务端未返回错误详情".to_string());
    format!("HTTP {status}：{detail}")
}

pub(in crate::app) fn response_message_content(body: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|json| {
            json.pointer("/choices/0/message/content")
                .and_then(|value| value.as_str())
                .map(str::to_owned)
        })
}

pub(in crate::app) fn inspect_ai_network_event(
    event: &Event,
    request: RequestId,
) -> Option<AiWireOutcome> {
    let Event::NetworkResponses(responses) = event else {
        return None;
    };
    for response in responses {
        match response {
            NetworkResponse::HttpResponse {
                request_id,
                response,
            } if *request_id == request.0 => {
                let body = response.get_string_body();
                if !(200..300).contains(&response.status_code) {
                    return Some(AiWireOutcome::Failure(response_error_text(
                        response.status_code,
                        body,
                    )));
                }
                let content = body.as_deref().and_then(response_message_content);
                return Some(match content {
                    Some(content) => AiWireOutcome::NonStreamComplete(content),
                    None => AiWireOutcome::Failure(
                        "服务端返回成功，但响应既不是 SSE，也没有 choices[0].message.content"
                            .to_string(),
                    ),
                });
            }
            NetworkResponse::HttpStreamChunk {
                request_id,
                response,
            }
            | NetworkResponse::HttpStreamComplete {
                request_id,
                response,
            } if *request_id == request.0
                && response.status_code != 0
                && !(200..300).contains(&response.status_code) =>
            {
                return Some(AiWireOutcome::Failure(response_error_text(
                    response.status_code,
                    response.get_string_body(),
                )));
            }
            NetworkResponse::HttpError { request_id, error } if *request_id == request.0 => {
                return Some(AiWireOutcome::Failure(error.message.clone()));
            }
            _ => {}
        }
    }
    None
}

#[derive(Debug)]
pub(in crate::app) enum AiStateAction {
    Loaded {
        settings: readwise_core::ai::AiSettings,
        thread_id: Option<String>,
        messages: Vec<readwise_core::threads::models::ThreadMessage>,
    },
    SettingsSaved(readwise_core::ai::AiSettings),
    ThreadSaved(String),
    Error(String),
}

#[derive(Debug)]
pub(in crate::app) enum LocalAiAction {
    Loaded(readwise_core::local_ai::LocalAiSettings),
    Saved(readwise_core::local_ai::LocalAiSettings),
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    Started {
        settings: readwise_core::local_ai::LocalAiSettings,
        session: readwise_core::local_ai::LocalAiSession,
    },
    Stopped,
    StartFailed(String),
    Error(String),
}

pub(in crate::app) fn spawn_load_local_ai_settings() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        match db.load_local_ai_settings() {
            Ok(settings) => Cx::post_action(LocalAiAction::Loaded(settings)),
            Err(error) => Cx::post_action(LocalAiAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_save_local_ai_settings(
    settings: readwise_core::local_ai::LocalAiSettings,
) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        match db.save_local_ai_settings(&settings) {
            Ok(()) => Cx::post_action(LocalAiAction::Saved(settings)),
            Err(error) => Cx::post_action(LocalAiAction::Error(error)),
        }
    });
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(in crate::app) fn spawn_start_local_ai(settings: readwise_core::local_ai::LocalAiSettings) {
    LOCAL_AI_CANCEL.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if let Err(error) = db.save_local_ai_settings(&settings) {
            Cx::post_action(LocalAiAction::StartFailed(error));
            return;
        }
        let result = LOCAL_AI_MANAGER
            .lock()
            .map_err(|_| "本地 AI 进程状态锁已损坏".to_string())
            .and_then(|mut manager| manager.start_cancellable(&settings, &LOCAL_AI_CANCEL));
        match result {
            Ok(session) => Cx::post_action(LocalAiAction::Started { settings, session }),
            Err(error) => Cx::post_action(LocalAiAction::StartFailed(error)),
        }
    });
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub(in crate::app) fn spawn_start_local_ai(_settings: readwise_core::local_ai::LocalAiSettings) {
    Cx::post_action(LocalAiAction::StartFailed(
        "移动端不支持启动 llama.cpp 子进程，请使用远程 API".to_string(),
    ));
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(in crate::app) fn spawn_stop_local_ai() {
    LOCAL_AI_CANCEL.store(true, Ordering::Relaxed);
    std::thread::spawn(|| {
        let result = LOCAL_AI_MANAGER
            .lock()
            .map_err(|_| "本地 AI 进程状态锁已损坏".to_string())
            .and_then(|mut manager| manager.stop());
        match result {
            Ok(()) => Cx::post_action(LocalAiAction::Stopped),
            Err(error) => Cx::post_action(LocalAiAction::Error(error)),
        }
    });
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub(in crate::app) fn spawn_stop_local_ai() {
    Cx::post_action(LocalAiAction::Stopped);
}

pub(in crate::app) fn spawn_load_ai_state() {
    std::thread::spawn(|| {
        let Some(db) = DB.get() else { return };
        let settings = match db.load_ai_settings() {
            Ok(settings) => settings,
            Err(error) => {
                Cx::post_action(AiStateAction::Error(error));
                return;
            }
        };
        match db.latest_thread(None) {
            Ok(thread) => Cx::post_action(AiStateAction::Loaded {
                settings,
                thread_id: thread.as_ref().map(|thread| thread.id.clone()),
                messages: thread.map(|thread| thread.messages).unwrap_or_default(),
            }),
            Err(error) => Cx::post_action(AiStateAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_save_ai_settings(settings: readwise_core::ai::AiSettings) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        match db.save_ai_settings(&settings) {
            Ok(()) => Cx::post_action(AiStateAction::SettingsSaved(settings)),
            Err(error) => Cx::post_action(AiStateAction::Error(error)),
        }
    });
}

pub(in crate::app) fn spawn_save_chat(thread_id: Option<String>, messages: Vec<ChatMessage>) {
    std::thread::spawn(move || {
        let Some(db) = DB.get() else { return };
        if messages.is_empty() {
            return;
        }
        let stored: Vec<_> = messages
            .iter()
            .map(|message| readwise_core::threads::models::ThreadMessage {
                role: match message.role {
                    ChatRole::User => readwise_core::threads::models::ThreadRole::User,
                    ChatRole::Assistant => readwise_core::threads::models::ThreadRole::Assistant,
                },
                content: message.text.clone(),
            })
            .collect();
        let title = messages
            .iter()
            .find(|message| message.role == ChatRole::User)
            .map(|message| preview_text(&message.text, 32))
            .unwrap_or_else(|| "新对话".to_string());
        match db.save_thread(thread_id.as_deref(), None, &title, "{}", &stored) {
            Ok(thread) => Cx::post_action(AiStateAction::ThreadSaved(thread.id)),
            Err(error) => Cx::post_action(AiStateAction::Error(error)),
        }
    });
}

#[cfg(test)]
mod ai_response_tests {
    use super::*;

    #[test]
    fn extracts_non_stream_reply_and_error_message() {
        assert_eq!(
            response_message_content(r#"{"choices":[{"message":{"content":"hello"}}]}"#),
            Some("hello".to_string())
        );
        assert_eq!(
            response_error_text(
                401,
                Some(r#"{"error":{"message":"invalid key"}}"#.to_string())
            ),
            "HTTP 401：invalid key"
        );
    }

    #[test]
    fn decodes_sse_across_network_and_utf8_boundaries() {
        let stream = concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"thinking\"}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n",
            "data: [DONE]\n\n"
        )
        .as_bytes();
        let split = stream
            .windows("你好".len())
            .position(|window| window == "你好".as_bytes())
            .unwrap()
            + 1;
        let mut decoder = AiSseDecoder::default();
        let mut updates = decoder.push(&stream[..split]);
        updates.extend(decoder.push(&stream[split..]));
        assert!(updates.contains(&AiSseUpdate::ReasoningStarted));
        assert!(updates.contains(&AiSseUpdate::Text("你好".to_string())));
        assert!(updates.contains(&AiSseUpdate::Done));
        assert!(decoder.saw_content);
    }

    #[test]
    fn surfaces_plain_json_errors_from_a_streaming_request() {
        let mut decoder = AiSseDecoder::default();
        assert!(decoder
            .push(br#"{"error":{"message":"invalid model"}}"#)
            .is_empty());
        assert_eq!(
            decoder.finish(),
            vec![AiSseUpdate::Failure("invalid model".to_string())]
        );
    }
}
