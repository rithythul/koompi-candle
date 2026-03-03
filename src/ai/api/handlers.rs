use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, Sse},
        IntoResponse, Json,
    },
};
use futures::stream::Stream;
use std::convert::Infallible;
use uuid::Uuid;

use super::{
    ChatCompletionChunk, ChatCompletionRequest, ChatCompletionResponse, ChatChoice, ChatMessage,
    ErrorDetail, ErrorResponse, HealthResponse, ModelInfo, ModelListResponse, StreamChoice,
    StreamDelta, Usage,
};
use crate::ai::batch::InferenceRequest;
use crate::ai::server::AppState;
use crate::ai::tokenizer::{self};

/// Root endpoint
pub async fn root() -> impl IntoResponse {
    Json(serde_json::json!({
        "name": "koompi AI Inference Server",
        "version": env!("CARGO_PKG_VERSION"),
        "endpoints": {
            "chat_completions": "/v1/chat/completions",
            "models": "/v1/models",
            "health": "/health",
            "metrics": "/metrics"
        }
    }))
}

/// Health check endpoint
pub async fn health_check(State(state): State<AppState>) -> impl IntoResponse {
    let uptime = state.start_time.elapsed().as_secs();
    let metrics = state.metrics.lock().clone();

    Json(HealthResponse {
        status: "ok".to_string(),
        model: state.model_name.clone(),
        uptime_seconds: uptime,
        queue_depth: metrics.queue_depth,
        total_requests: metrics.total_requests,
    })
}

/// Scheduler metrics endpoint
pub async fn scheduler_metrics(State(state): State<AppState>) -> impl IntoResponse {
    let m = state.metrics.lock().clone();
    let uptime = state.start_time.elapsed().as_secs();

    Json(serde_json::json!({
        "uptime_seconds": uptime,
        "total_requests": m.total_requests,
        "total_tokens_generated": m.total_tokens_generated,
        "total_prompt_tokens": m.total_prompt_tokens,
        "queue_depth": m.queue_depth,
        "avg_tokens_per_second": m.avg_tokens_per_second,
        "busy": m.busy,
    }))
}

/// List available models
pub async fn list_models(State(state): State<AppState>) -> impl IntoResponse {
    let model = ModelInfo {
        id: state.model_name.clone(),
        object: "model".to_string(),
        created: chrono::Utc::now().timestamp(),
        owned_by: "local".to_string(),
    };

    Json(ModelListResponse {
        object: "list".to_string(),
        data: vec![model],
    })
}

/// Chat completions endpoint (supports both streaming and non-streaming).
///
/// Requests are submitted to the [`BatchScheduler`] via the request channel.
/// The handler awaits the oneshot response, keeping the HTTP connection open.
pub async fn chat_completions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ChatCompletionRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponse>)> {
    // Validate request
    if request.messages.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: ErrorDetail {
                    message: "Messages array cannot be empty".to_string(),
                    r#type: "invalid_request_error".to_string(),
                    code: Some("invalid_messages".to_string()),
                },
            }),
        ));
    }

    // Check API key if configured
    if let Some(ref required_key) = state.api_key {
        let auth_header = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");

        let provided_key = auth_header
            .strip_prefix("Bearer ")
            .unwrap_or(auth_header);

        if provided_key != required_key.as_str() {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse {
                    error: ErrorDetail {
                        message: "Invalid API key".to_string(),
                        r#type: "authentication_error".to_string(),
                        code: Some("invalid_api_key".to_string()),
                    },
                }),
            ));
        }
    }

    // Build prompt
    let prompt = build_prompt_raw(&request.messages);

    let completion_id = format!("chatcmpl-{}", Uuid::new_v4());
    let config = crate::ai::inference::GenerationConfig::from_api(
        request.max_tokens,
        request.temperature,
        request.top_p,
        request.stop.clone(),
    );

    // Submit to scheduler
    let (resp_tx, resp_rx) = tokio::sync::oneshot::channel();
    let req = InferenceRequest {
        id: completion_id.clone(),
        prompt,
        config,
        stream: request.stream,
        response_tx: resp_tx,
    };

    state.request_tx.send(req).await.map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ErrorResponse {
                error: ErrorDetail {
                    message: "Server is shutting down".to_string(),
                    r#type: "server_error".to_string(),
                    code: Some("unavailable".to_string()),
                },
            }),
        )
    })?;

    // Await result from scheduler
    let result = resp_rx.await.map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: ErrorDetail {
                    message: "Scheduler dropped the request".to_string(),
                    r#type: "internal_error".to_string(),
                    code: None,
                },
            }),
        )
    })?;

    let resp = result.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: ErrorDetail {
                    message: e.to_string(),
                    r#type: "internal_error".to_string(),
                    code: None,
                },
            }),
        )
    })?;

    if request.stream {
        let stream = build_sse_stream(completion_id, state.model_name.clone(), resp.tokens);
        Ok(Sse::new(stream).into_response())
    } else {
        let response = ChatCompletionResponse {
            id: completion_id,
            object: "chat.completion".to_string(),
            created: chrono::Utc::now().timestamp(),
            model: state.model_name.clone(),
            choices: vec![ChatChoice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: resp.text,
                },
                finish_reason: resp.finish_reason,
            }],
            usage: Usage {
                prompt_tokens: resp.prompt_tokens,
                completion_tokens: resp.completion_tokens,
                total_tokens: resp.prompt_tokens + resp.completion_tokens,
            },
        };
        Ok(Json(response).into_response())
    }
}

/// Build SSE stream from pre-collected token strings.
fn build_sse_stream(
    completion_id: String,
    model_name: String,
    tokens: Vec<String>,
) -> impl Stream<Item = Result<Event, Infallible>> + Send {
    async_stream::stream! {
        // Role delta
        let chunk = ChatCompletionChunk {
            id: completion_id.clone(),
            object: "chat.completion.chunk".to_string(),
            created: chrono::Utc::now().timestamp(),
            model: model_name.clone(),
            choices: vec![StreamChoice {
                index: 0,
                delta: StreamDelta {
                    role: Some("assistant".to_string()),
                    content: None,
                },
                finish_reason: None,
            }],
        };
        yield Ok(Event::default().json_data(&chunk).unwrap());

        // Content deltas
        for token in tokens {
            let chunk = ChatCompletionChunk {
                id: completion_id.clone(),
                object: "chat.completion.chunk".to_string(),
                created: chrono::Utc::now().timestamp(),
                model: model_name.clone(),
                choices: vec![StreamChoice {
                    index: 0,
                    delta: StreamDelta {
                        role: None,
                        content: Some(token),
                    },
                    finish_reason: None,
                }],
            };
            yield Ok(Event::default().json_data(&chunk).unwrap());
        }

        // Final chunk
        let final_chunk = ChatCompletionChunk {
            id: completion_id.clone(),
            object: "chat.completion.chunk".to_string(),
            created: chrono::Utc::now().timestamp(),
            model: model_name.clone(),
            choices: vec![StreamChoice {
                index: 0,
                delta: StreamDelta { role: None, content: None },
                finish_reason: Some("stop".to_string()),
            }],
        };
        yield Ok(Event::default().json_data(&final_chunk).unwrap());

        // [DONE] sentinel
        yield Ok(Event::default().data("[DONE]"));
    }
}

/// Build a prompt from chat messages (raw concatenation for scheduler path).
///
/// Chat template detection requires tokenizer access which lives inside the
/// engine.  The scheduler applies the template before forwarding.
fn build_prompt_raw(messages: &[ChatMessage]) -> String {
    // We format using a generic approach here; the ideal path would detect
    // the template inside the scheduler worker, but that would require a
    // two-phase submit.  For now, use ChatML as a safe default for the
    // scheduler path — most modern models handle it.
    let mut prompt = String::new();
    for msg in messages {
        prompt.push_str(&format!(
            "<|im_start|>{}\n{}<|im_end|>\n",
            msg.role, msg.content
        ));
    }
    prompt.push_str("<|im_start|>assistant\n");
    prompt
}
