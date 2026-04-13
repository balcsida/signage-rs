//! Wire protocol for signage-rs: agent <-> control-plane messages.
//!
//! All messages are framed as JSON text WebSocket frames. The top-level
//! enums use serde's internally-tagged `type` field so a frame looks like:
//! `{ "type": "Hello", "agent_id": "...", "version": "..." }`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type CmdId = String;

/// Command kinds the control-plane can ask the agent to execute.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind")]
pub enum CommandKind {
    Ping,
    PowerOff { device_id: String },
    SetVolume { device_id: String, level: u8 },
    GetVolume { device_id: String },
}

/// Messages sent from the agent to the control-plane.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum AgentMessage {
    Hello {
        agent_id: String,
        version: String,
    },
    CommandResult {
        cmd_id: CmdId,
        #[serde(with = "result_serde")]
        result: Result<Value, String>,
    },
    Event {
        kind: String,
        data: Value,
    },
    Pong,
}

/// Messages sent from the control-plane to an agent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum ControlMessage {
    Welcome {
        session_id: String,
    },
    Command {
        cmd_id: CmdId,
        #[serde(flatten)]
        kind: CommandKind,
        #[serde(default)]
        args: Value,
    },
    Ping,
}

/// Serde adapter so `Result<Value, String>` is emitted as `{ "ok": ... }`
/// or `{ "err": "..." }`.
mod result_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use serde_json::Value;

    #[derive(Serialize, Deserialize)]
    enum Repr {
        #[serde(rename = "ok")]
        Ok(Value),
        #[serde(rename = "err")]
        Err(String),
    }

    pub fn serialize<S: Serializer>(
        r: &Result<Value, String>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match r {
            Ok(v) => Repr::Ok(v.clone()).serialize(s),
            Err(e) => Repr::Err(e.clone()).serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Result<Value, String>, D::Error> {
        Ok(match Repr::deserialize(d)? {
            Repr::Ok(v) => Ok(v),
            Repr::Err(e) => Err(e),
        })
    }
}

/// Serialize any serializable message to a JSON frame string.
pub fn encode<T: Serialize>(msg: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string(msg)
}

/// Deserialize a JSON frame into a message type.
pub fn decode<'a, T: Deserialize<'a>>(s: &'a str) -> Result<T, serde_json::Error> {
    serde_json::from_str(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn roundtrip_agent(m: AgentMessage) {
        let s = encode(&m).unwrap();
        let back: AgentMessage = decode(&s).unwrap();
        assert_eq!(m, back, "roundtrip failed for frame: {}", s);
    }

    fn roundtrip_control(m: ControlMessage) {
        let s = encode(&m).unwrap();
        let back: ControlMessage = decode(&s).unwrap();
        assert_eq!(m, back, "roundtrip failed for frame: {}", s);
    }

    #[test]
    fn agent_hello_roundtrip() {
        roundtrip_agent(AgentMessage::Hello {
            agent_id: "office-a".into(),
            version: "0.1.0".into(),
        });
    }

    #[test]
    fn agent_cmd_result_ok_roundtrip() {
        roundtrip_agent(AgentMessage::CommandResult {
            cmd_id: "abc".into(),
            result: Ok(json!({"volume": 12})),
        });
    }

    #[test]
    fn agent_cmd_result_err_roundtrip() {
        roundtrip_agent(AgentMessage::CommandResult {
            cmd_id: "abc".into(),
            result: Err("boom".into()),
        });
    }

    #[test]
    fn agent_event_roundtrip() {
        roundtrip_agent(AgentMessage::Event {
            kind: "device-offline".into(),
            data: json!({"device_id": "tv1"}),
        });
    }

    #[test]
    fn agent_pong_roundtrip() {
        roundtrip_agent(AgentMessage::Pong);
    }

    #[test]
    fn control_welcome_roundtrip() {
        roundtrip_control(ControlMessage::Welcome {
            session_id: "sess-1".into(),
        });
    }

    #[test]
    fn control_ping_roundtrip() {
        roundtrip_control(ControlMessage::Ping);
    }

    #[test]
    fn control_command_ping_roundtrip() {
        roundtrip_control(ControlMessage::Command {
            cmd_id: "1".into(),
            kind: CommandKind::Ping,
            args: Value::Null,
        });
    }

    #[test]
    fn control_command_setvolume_roundtrip() {
        roundtrip_control(ControlMessage::Command {
            cmd_id: "1".into(),
            kind: CommandKind::SetVolume {
                device_id: "tv1".into(),
                level: 25,
            },
            args: Value::Null,
        });
    }

    #[test]
    fn control_command_getvolume_roundtrip() {
        roundtrip_control(ControlMessage::Command {
            cmd_id: "1".into(),
            kind: CommandKind::GetVolume {
                device_id: "tv1".into(),
            },
            args: Value::Null,
        });
    }

    #[test]
    fn control_command_poweroff_roundtrip() {
        roundtrip_control(ControlMessage::Command {
            cmd_id: "1".into(),
            kind: CommandKind::PowerOff {
                device_id: "tv1".into(),
            },
            args: Value::Null,
        });
    }
}
