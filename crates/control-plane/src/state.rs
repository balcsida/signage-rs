use chrono::{DateTime, Utc};
use dashmap::DashMap;
use protocol::ControlMessage;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot, Mutex};

pub type AgentId = String;
pub type CmdId = String;

/// A live agent session. Commands are sent via `outgoing`; replies are
/// routed by `cmd_id` using the `pending` map.
pub struct AgentSession {
    pub session_id: String,
    pub last_seen: Mutex<DateTime<Utc>>,
    pub outgoing: mpsc::Sender<ControlMessage>,
    pub pending: Mutex<HashMap<CmdId, oneshot::Sender<Result<Value, String>>>>,
}

#[derive(Clone)]
pub struct AppState {
    pub agents: Arc<DashMap<AgentId, Arc<AgentSession>>>,
    pub tokens: Arc<HashMap<AgentId, String>>,
}

impl AppState {
    pub fn new(tokens: HashMap<AgentId, String>) -> Self {
        Self {
            agents: Arc::new(DashMap::new()),
            tokens: Arc::new(tokens),
        }
    }

    pub fn validate_token(&self, agent_id: &str, token: &str) -> bool {
        self.tokens
            .get(agent_id)
            .map(|t| t == token)
            .unwrap_or(false)
    }
}
