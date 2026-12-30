use serde::Serialize;
use serde_json::Value;

/// One thing a turn did, as the page sees it on `/events` under `event: chat`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatEvent {
    Session {
        turn: String,
        session_id: String,
    },
    Text {
        turn: String,
        text: String,
    },
    ToolUse {
        turn: String,
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        turn: String,
        id: String,
        content: Value,
        is_error: bool,
    },
    Result {
        turn: String,
        is_error: bool,
        text: String,
    },
    Error {
        turn: String,
        message: String,
    },
    Exit {
        turn: String,
        code: Option<i32>,
        signal: Option<i32>,
        stderr: String,
    },
}

impl ChatEvent {
    pub fn error(turn: &str, message: impl Into<String>) -> Self {
        Self::Error {
            turn: turn.to_string(),
            message: message.into(),
        }
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|e| {
            format!(r#"{{"type":"error","message":"event not serialisable: {e}"}}"#)
        })
    }
}

fn text_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn blocks<'a>(value: &'a Value, what: &str) -> Result<&'a [Value], String> {
    value
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("malformed {what} event: no message.content list"))
}

fn assistant(turn: &str, value: &Value) -> Result<Vec<ChatEvent>, String> {
    let mut events = Vec::new();
    for block in blocks(value, "assistant")? {
        match text_of(block, "type") {
            Some("text") => {
                let text = text_of(block, "text")
                    .ok_or("malformed assistant event: text block without text")?;
                events.push(ChatEvent::Text {
                    turn: turn.to_string(),
                    text: text.to_string(),
                });
            }
            Some("tool_use") => {
                let (Some(id), Some(name)) = (text_of(block, "id"), text_of(block, "name")) else {
                    return Err("malformed assistant event: tool_use without id or name".into());
                };
                events.push(ChatEvent::ToolUse {
                    turn: turn.to_string(),
                    id: id.to_string(),
                    name: name.to_string(),
                    input: block.get("input").cloned().unwrap_or(Value::Null),
                });
            }
            _ => {}
        }
    }
    Ok(events)
}

fn user(turn: &str, value: &Value) -> Result<Vec<ChatEvent>, String> {
    let mut events = Vec::new();
    for block in blocks(value, "user")? {
        if text_of(block, "type") != Some("tool_result") {
            continue;
        }
        let id = text_of(block, "tool_use_id")
            .ok_or("malformed user event: tool_result without tool_use_id")?;
        events.push(ChatEvent::ToolResult {
            turn: turn.to_string(),
            id: id.to_string(),
            content: block.get("content").cloned().unwrap_or(Value::Null),
            is_error: block
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    Ok(events)
}

fn typed(turn: &str, value: &Value) -> Result<Vec<ChatEvent>, String> {
    let Some(kind) = text_of(value, "type") else {
        return Err("malformed line: no type".into());
    };
    match kind {
        "system" if text_of(value, "subtype") == Some("init") => {
            let id = text_of(value, "session_id")
                .ok_or("malformed system event: init without session_id")?;
            Ok(vec![ChatEvent::Session {
                turn: turn.to_string(),
                session_id: id.to_string(),
            }])
        }
        "assistant" => assistant(turn, value),
        "user" => user(turn, value),
        "result" => Ok(vec![ChatEvent::Result {
            turn: turn.to_string(),
            is_error: value
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            text: text_of(value, "result").unwrap_or_default().to_string(),
        }]),
        _ => Ok(Vec::new()),
    }
}

/// The events one line of the CLI's `stream-json` output stands for. A line that is not JSON, or is
/// a known kind with the wrong shape, is one error event; a kind this build does not know is none.
pub fn parse_line(turn: &str, line: &str) -> Vec<ChatEvent> {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(e) => return vec![ChatEvent::error(turn, format!("malformed line: {e}"))],
    };
    typed(turn, &value).unwrap_or_else(|message| vec![ChatEvent::error(turn, message)])
}
