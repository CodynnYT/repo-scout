use std::fs;

use rig::tool::{Tool, ToolContext, ToolExecutionError};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Sandbox, ToolError, blocking};

const MAX_MATCHES: usize = 40;
const MAX_FILE_BYTES: u64 = 1_000_000;
const MAX_LINE_CHARS: usize = 200;

pub struct SearchCode(pub Sandbox);

#[derive(Deserialize)]
pub struct SearchCodeArgs {
    query: String,
}

impl Tool for SearchCode {
    const NAME: &'static str = "search_code";
    type Args = SearchCodeArgs;
    type Output = String;
    type Error = ToolExecutionError;

    fn description(&self) -> String {
        "Find text anywhere in the project. Returns matching lines as path:line. \
         Search for one short word or name, such as \"login\", not a whole sentence."
            .into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "Text to find. Upper or lower case makes no difference." }
            },
            "required": ["query"]
        })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let sandbox = self.0.clone();
        blocking(move || search(&sandbox, &args.query)).await
    }
}

pub fn search(sandbox: &Sandbox, query: &str) -> Result<String, ToolError> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Err(ToolError::EmptyQuery);
    }

    let mut matches = Vec::new();
    for (name, path) in sandbox.files() {
        if fs::metadata(&path).is_ok_and(|info| info.len() > MAX_FILE_BYTES) {
            continue;
        }
        // Binary files fail to load as text, which skips them.
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            if !line.to_lowercase().contains(&query) {
                continue;
            }
            if matches.len() == MAX_MATCHES {
                matches.push("... more matches. Search for something more specific.".into());
                return Ok(matches.join("\n"));
            }
            let line: String = line.trim().chars().take(MAX_LINE_CHARS).collect();
            matches.push(format!("{name}:{}  {line}", index + 1));
        }
    }

    if matches.is_empty() {
        return Ok("No matches found.".into());
    }
    Ok(matches.join("\n"))
}
