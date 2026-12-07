//! Lightweight OpenAI-compatible Chat Completions client built directly on
//! Makepad's `Cx::http_request` / `Event::NetworkResponses`.
//!
//! Replaces the removed upstream `makepad-ai` crate while feeding raw HTTP
//! stream chunks straight into `AiSseDecoder` without duplicate JSON parsing.

use makepad_widgets::{Cx, HttpMethod, HttpRequest, LiveId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) struct RequestId(pub LiveId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct AiMessage {
    pub role: &'static str,
    pub content: String,
}

impl AiMessage {
    pub(in crate::app) fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user",
            content: content.into(),
        }
    }

    pub(in crate::app) fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant",
            content: content.into(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(in crate::app) struct AiRequest {
    pub messages: Vec<AiMessage>,
    pub system_prompt: Option<String>,
}

#[derive(Clone, Debug)]
pub(in crate::app) struct OpenAiClient {
    api_key: String,
    model: String,
    endpoint: String,
}

impl OpenAiClient {
    pub(in crate::app) fn new(api_key: String, model: String, endpoint: String) -> Self {
        Self {
            api_key,
            model,
            endpoint,
        }
    }

    pub(in crate::app) fn build_http_request(&self, request: &AiRequest) -> HttpRequest {
        let mut messages = Vec::with_capacity(request.messages.len() + 1);
        if let Some(system_prompt) = request
            .system_prompt
            .as_deref()
            .map(str::trim)
            .filter(|prompt| !prompt.is_empty())
        {
            messages.push(serde_json::json!({
                "role": "system",
                "content": system_prompt,
            }));
        }
        for message in &request.messages {
            messages.push(serde_json::json!({
                "role": message.role,
                "content": message.content,
            }));
        }

        let payload = serde_json::json!({
            "model": self.model,
            "messages": messages,
            "stream": true,
        });

        let mut http = HttpRequest::new(self.endpoint.clone(), HttpMethod::POST);
        http.set_header("Content-Type".to_string(), "application/json".to_string());
        http.set_header("Accept".to_string(), "text/event-stream".to_string());
        let api_key = self.api_key.trim();
        if !api_key.is_empty() {
            http.set_header("Authorization".to_string(), format!("Bearer {api_key}"));
        }
        http.set_is_streaming();
        http.set_string_body(payload.to_string());
        http
    }

    pub(in crate::app) fn send_request(&mut self, cx: &mut Cx, request: AiRequest) -> RequestId {
        let request_id = LiveId::unique();
        let http = self.build_http_request(&request);
        cx.http_request(request_id, http);
        RequestId(request_id)
    }

    pub(in crate::app) fn cancel_request(&mut self, cx: &mut Cx, request_id: RequestId) {
        cx.cancel_http_request(request_id.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_streaming_openai_request_with_system_prompt_and_bearer_auth() {
        let client = OpenAiClient::new(
            " sk-test-123 ".to_string(),
            "gpt-4o-mini".to_string(),
            "https://api.openai.com/v1/chat/completions".to_string(),
        );
        let http = client.build_http_request(&AiRequest {
            system_prompt: Some("You are a reading tutor.".to_string()),
            messages: vec![
                AiMessage::user("Explain 'serendipity'."),
                AiMessage::assistant("It means a fortunate discovery."),
                AiMessage::user("Give an example."),
            ],
        });

        assert_eq!(http.url, "https://api.openai.com/v1/chat/completions");
        assert!(http.is_streaming);
        assert_eq!(
            http.headers
                .get("Authorization")
                .and_then(|values| values.first())
                .map(String::as_str),
            Some("Bearer sk-test-123")
        );
        let body: serde_json::Value =
            serde_json::from_slice(http.body.as_deref().expect("json body")).unwrap();
        assert_eq!(body["model"], "gpt-4o-mini");
        assert_eq!(body["stream"], true);
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0]["role"], "system");
        assert_eq!(messages[1]["role"], "user");
        assert_eq!(messages[2]["role"], "assistant");
        assert_eq!(messages[3]["role"], "user");
    }

    #[test]
    fn omits_authorization_header_and_blank_system_prompt_for_local_server() {
        let client = OpenAiClient::new(
            String::new(),
            "local-model".to_string(),
            "http://127.0.0.1:18080/v1/chat/completions".to_string(),
        );
        let http = client.build_http_request(&AiRequest {
            system_prompt: Some("   ".to_string()),
            messages: vec![AiMessage::user("Hello")],
        });

        assert!(!http.headers.contains_key("Authorization"));
        let body: serde_json::Value =
            serde_json::from_slice(http.body.as_deref().expect("json body")).unwrap();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"], "user");
    }
}
