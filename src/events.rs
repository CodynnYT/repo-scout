use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::chats::ChatSummary;

/// What the browser receives while the agent works.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    Chat {
        chat: ChatSummary,
    },
    Thinking,
    ToolCall {
        id: usize,
        name: String,
        args: Value,
    },
    ToolResult {
        id: usize,
        ok: bool,
        output: String,
    },
    Token {
        text: String,
    },
    Done,
    Error(Problem),
}

/// An error worded for the person using the app.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Problem {
    pub title: String,
    pub message: String,
}

impl Problem {
    pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
        }
    }
}
