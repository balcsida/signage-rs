//! Public REST API: issue commands, list agents, healthz.

use crate::state::AppState;
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use protocol::{CommandKind, ControlMessage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use tokio::sync::oneshot;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/agents", get(list_agents))
        .route("/api/command", post(send_command))
        .with_state(state)
}

async fn healthz() -> &'static str {
    "ok"
}

#[derive(Serialize)]
struct AgentInfo {
    agent_id: String,
    session_id: String,
    last_seen: chrono::DateTime<chrono::Utc>,
}

async fn list_agents(State(state): State<AppState>) -> Json<Vec<AgentInfo>> {
    let mut out = Vec::new();
    for entry in state.agents.iter() {
        let last_seen = *entry.value().last_seen.lock().await;
        out.push(AgentInfo {
            agent_id: entry.key().clone(),
            session_id: entry.value().session_id.clone(),
            last_seen,
        });
    }
    Json(out)
}

#[derive(Deserialize)]
struct CommandRequest {
    agent_id: String,
    #[serde(flatten)]
    kind: CommandKind,
    #[serde(default)]
    args: Value,
}

#[derive(Serialize)]
#[serde(tag = "status")]
enum CommandResponse {
    #[serde(rename = "ok")]
    Ok { result: Value },
    #[serde(rename = "error")]
    Error { error: String },
}

async fn send_command(
    State(state): State<AppState>,
    Json(req): Json<CommandRequest>,
) -> impl IntoResponse {
    let session = match state.agents.get(&req.agent_id) {
        Some(s) => s.value().clone(),
        None => {
            return (
                StatusCode::NOT_FOUND,
                Json(CommandResponse::Error {
                    error: format!("agent {} not connected", req.agent_id),
                }),
            );
        }
    };

    let cmd_id = uuid::Uuid::new_v4().to_string();
    let (tx, rx) = oneshot::channel();
    session.pending.lock().await.insert(cmd_id.clone(), tx);

    let frame = ControlMessage::Command {
        cmd_id: cmd_id.clone(),
        kind: req.kind,
        args: req.args,
    };
    if session.outgoing.send(frame).await.is_err() {
        session.pending.lock().await.remove(&cmd_id);
        return (
            StatusCode::BAD_GATEWAY,
            Json(CommandResponse::Error {
                error: "agent session gone".into(),
            }),
        );
    }

    match tokio::time::timeout(Duration::from_secs(10), rx).await {
        Ok(Ok(Ok(v))) => (StatusCode::OK, Json(CommandResponse::Ok { result: v })),
        Ok(Ok(Err(e))) => (
            StatusCode::OK,
            Json(CommandResponse::Error { error: e }),
        ),
        Ok(Err(_)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(CommandResponse::Error {
                error: "agent dropped response".into(),
            }),
        ),
        Err(_) => {
            session.pending.lock().await.remove(&cmd_id);
            (
                StatusCode::GATEWAY_TIMEOUT,
                Json(CommandResponse::Error {
                    error: "agent did not reply within 10s".into(),
                }),
            )
        }
    }
}
