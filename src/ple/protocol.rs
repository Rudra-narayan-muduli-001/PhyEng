//! PLE serve protocol version 1 wire types.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
pub struct TaskFrame {
    #[serde(rename = "type")]
    pub kind: String,
    pub protocol: u32,
    pub session: String,
    pub instruction: String,
    pub workdir: String,
    #[serde(default)]
    pub limits: TaskLimits,
    #[serde(default)]
    pub mcp_servers: Vec<McpServer>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TaskLimits {
    pub agent_timeout_sec: Option<u64>,
    pub exec_timeout_sec: Option<u64>,
    pub max_output_bytes: Option<usize>,
    pub max_write_bytes: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpServer {
    pub name: String,
    pub url: String,
    pub transport: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RequestFrame {
    #[serde(flatten)]
    pub fields: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResultFrame {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub ok: Option<bool>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub exit_code: Option<i64>,
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub timed_out: Option<bool>,
    #[serde(default)]
    pub truncated: Option<bool>,
    #[serde(default)]
    pub content_b64: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub headers: Option<Map<String, Value>>,
    #[serde(default)]
    pub body_b64: Option<String>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OneWayFrame {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub final_message: String,
}

impl TaskFrame {
    pub fn validate(&self) -> Result<(), String> {
        if self.kind != "task" {
            return Err("first frame must have type 'task'".into());
        }
        if self.protocol != PROTOCOL_VERSION {
            return Err(format!("unsupported protocol version {}", self.protocol));
        }
        if self.session.is_empty() || self.instruction.is_empty() || self.workdir.is_empty() {
            return Err("task session, instruction, and workdir must be non-empty".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_frame_captures_limits_and_mcp_descriptors() {
        let task: TaskFrame = serde_json::from_value(serde_json::json!({
            "type":"task", "protocol":1, "session":"s", "instruction":"do work", "workdir":"/app",
            "limits":{"agent_timeout_sec":30,"exec_timeout_sec":9,"max_output_bytes":1000,"max_write_bytes":10000},
            "mcp_servers":[{"name":"apps","url":"http://127.0.0.1:8000/mcp/","transport":"streamable-http"}]
        })).unwrap();
        task.validate().unwrap();
        assert_eq!(task.limits.agent_timeout_sec, Some(30));
        assert_eq!(task.mcp_servers[0].name, "apps");
    }

    #[test]
    fn result_frame_preserves_all_operation_fields() {
        let exec: ResultFrame = serde_json::from_value(serde_json::json!({
            "type":"result","id":"1","exit_code":124,"output":"partial","timed_out":true,"truncated":true
        })).unwrap();
        let read: ResultFrame = serde_json::from_value(serde_json::json!({
            "type":"result","id":"2","ok":true,"content_b64":"YWJj","size":3,"truncated":false
        }))
        .unwrap();
        let write: ResultFrame = serde_json::from_value(serde_json::json!({
            "type":"result","id":"3","ok":false,"error":"denied","size":0
        }))
        .unwrap();
        let http: ResultFrame = serde_json::from_value(serde_json::json!({
            "type":"result","id":"4","ok":true,"status":200,"headers":{"content-type":"application/json"},"body_b64":"e30=","truncated":true
        })).unwrap();
        assert_eq!(exec.exit_code, Some(124));
        assert_eq!(exec.timed_out, Some(true));
        assert_eq!(read.content_b64.as_deref(), Some("YWJj"));
        assert_eq!(write.error.as_deref(), Some("denied"));
        assert_eq!(http.status, Some(200));
        assert_eq!(http.truncated, Some(true));
    }
}
