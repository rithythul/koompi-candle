use axum::{
    routing::{get, post},
    Router,
};

use super::handlers;
use crate::ai::server::AppState;

/// Build the API router with all routes
pub fn build_router(state: AppState) -> Router {
    Router::new()
        // OpenAI-compatible endpoints
        .route("/v1/chat/completions", post(handlers::chat_completions))
        .route("/v1/models", get(handlers::list_models))
        // Health check
        .route("/health", get(handlers::health_check))
        // Scheduler metrics
        .route("/metrics", get(handlers::scheduler_metrics))
        // Root info
        .route("/", get(handlers::root))
        .with_state(state)
}
