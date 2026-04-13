//! WebSocket transport + bearer auth for agents.

use crate::state::{AgentSession, AppState};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use protocol::{AgentMessage, ControlMessage};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex};
use tracing::{info, warn};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/agent/ws", get(ws_handler))
        .with_state(state)
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> axum::response::Response {
    let agent_id = match headers.get("x-agent-id").and_then(|v| v.to_str().ok()) {
        Some(v) => v.to_string(),
        None => return (StatusCode::BAD_REQUEST, "missing x-agent-id").into_response(),
    };
    let token = match headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
    {
        Some(v) => v.to_string(),
        None => return (StatusCode::UNAUTHORIZED, "missing bearer").into_response(),
    };
    if !state.validate_token(&agent_id, &token) {
        return (StatusCode::UNAUTHORIZED, "bad token").into_response();
    }

    ws.on_upgrade(move |socket| handle_socket(socket, state, agent_id))
}

async fn handle_socket(socket: WebSocket, state: AppState, agent_id: String) {
    let session_id = uuid::Uuid::new_v4().to_string();
    info!(%agent_id, %session_id, "agent connected");

    let (mut sink, mut stream) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<ControlMessage>(64);

    let session = Arc::new(AgentSession {
        session_id: session_id.clone(),
        last_seen: Mutex::new(Utc::now()),
        outgoing: out_tx.clone(),
        pending: Mutex::new(Default::default()),
    });
    state.agents.insert(agent_id.clone(), session.clone());

    // Send Welcome
    let welcome = ControlMessage::Welcome {
        session_id: session_id.clone(),
    };
    if let Ok(s) = protocol::encode(&welcome) {
        let _ = sink.send(Message::Text(s)).await;
    }

    // Writer task
    let writer = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            match protocol::encode(&msg) {
                Ok(s) => {
                    if sink.send(Message::Text(s)).await.is_err() {
                        break;
                    }
                }
                Err(e) => warn!(error = %e, "encode failed"),
            }
        }
    });

    // Periodic ping
    let ping_tx = out_tx.clone();
    let pinger = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        interval.tick().await;
        loop {
            interval.tick().await;
            if ping_tx.send(ControlMessage::Ping).await.is_err() {
                break;
            }
        }
    });

    // Reader loop
    while let Some(frame) = stream.next().await {
        let frame = match frame {
            Ok(f) => f,
            Err(e) => {
                warn!(error = %e, "ws read error");
                break;
            }
        };
        match frame {
            Message::Text(text) => {
                *session.last_seen.lock().await = Utc::now();
                let parsed: AgentMessage = match protocol::decode(&text) {
                    Ok(v) => v,
                    Err(e) => {
                        warn!(error = %e, "bad agent frame");
                        continue;
                    }
                };
                match parsed {
                    AgentMessage::Hello { agent_id: hid, version } => {
                        info!(agent_id = %hid, version, "hello");
                    }
                    AgentMessage::Pong => {}
                    AgentMessage::Event { kind, .. } => {
                        info!(%kind, "event");
                    }
                    AgentMessage::CommandResult { cmd_id, result } => {
                        let mut pending = session.pending.lock().await;
                        if let Some(tx) = pending.remove(&cmd_id) {
                            let _ = tx.send(result);
                        } else {
                            warn!(%cmd_id, "no pending command for result");
                        }
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    info!(%agent_id, "agent disconnected");
    state.agents.remove(&agent_id);
    pinger.abort();
    writer.abort();
}
