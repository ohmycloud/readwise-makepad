//! OpenAPI 3.x specification generation and shared `/api` operation defaults.
use topcoat::{
    Result,
    context::Cx,
    openapi::{
        Content, Document, OpenApi, Operation, SecurityScheme,
        schemars::{Schema, SchemaGenerator, json_schema},
    },
    router::{
        Body, Next, Router, StatusCode, content::Json, layer, response::Response, route, router,
    },
};

/// OpenAPI security scheme name for the `X-ReadWise-Request: 1` CSRF guard.
pub const CSRF_SECURITY: &str = "readwise_csrf_header";

/// Multipart upload request body schema for `POST /api/import`.
pub struct MultipartUpload;

impl Content for MultipartUpload {
    const MEDIA_TYPE: &'static str = "multipart/form-data";

    fn schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "required": ["file"],
            "properties": {
                "file": {
                    "type": "string",
                    "format": "binary",
                    "description": "EPUB 或 PDF 书籍文件（单本上限 200 MB）"
                }
            }
        })
    }
}

/// Server-Sent Events response stream schema for streaming AI chat replies.
pub struct EventStream;

impl Content for EventStream {
    const MEDIA_TYPE: &'static str = "text/event-stream";

    fn schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "SSE 事件流：依次发送 delta、done 或 error 事件"
        })
    }
}

/// Attaches shared OpenAPI metadata to all `/api/*` endpoints via route context.
/// Actual Host and `X-ReadWise-Request` enforcement remains in `main::security`.
#[layer(
    "/api",
    with(Operation::new()
        .security(CSRF_SECURITY)
        .response(
            StatusCode::FORBIDDEN,
            "Host 不在允许列表，或非 GET 请求缺少 X-ReadWise-Request: 1 请求头",
        ))
)]
async fn api_openapi_defaults(cx: &Cx, body: Body, next: Next<'_>) -> Result<Response> {
    next.run(cx, body).await
}

/// Builds the OpenAPI 3.x document from all documented routes registered on `router`.
pub fn document(router: &Router) -> Document {
    OpenApi::new("ReadWise Web API", env!("CARGO_PKG_VERSION"))
        .description("ReadWise 本地 Web 客户端 JSON / SSE 接口（仅限本机回环访问）。")
        .tag("system", "服务健康检查与 OpenAPI 规范")
        .tag("books", "书籍导入、书架管理与阅读进度")
        .tag("preferences", "阅读外观、偏好设置与桌面只读快照")
        .tag("vocabulary", "已认识词与词汇本管理")
        .tag("reading", "正文高亮、书签、书内搜索与阅读计时")
        .tag("notes", "摘录与全局笔记管理")
        .tag("ai", "AI 接口配置、选文问答、多轮对话与技能管理")
        .security_scheme(
            CSRF_SECURITY,
            SecurityScheme::api_key_header("x-readwise-request")
                .description("所有非 GET 的 /api/* 写接口均需携带请求头 X-ReadWise-Request: 1"),
        )
        .generate(router)
}

#[route(
    GET "/api/openapi.json",
    with(Operation::new()
        .tag("system")
        .summary("获取 OpenAPI 3.x 接口文档")
        .no_security()
        .response_with::<Json<serde_json::Value>>(
            StatusCode::OK,
            "OpenAPI 3.x JSON 规范",
        ))
)]
async fn openapi_spec(cx: &Cx) -> Result<Document> {
    Ok(document(&router(cx)))
}
