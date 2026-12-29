use std::fs;

use rig::tool::{Tool, ToolContext, ToolExecutionError};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Sandbox, ToolError, blocking};

const MAX_LINES: usize = 300;
const MAX_CHARS: usize = 16_000;

pub struct ReadFile(pub Sandbox);

#[derive(Deserialize)]
pub struct ReadFileArgs {
    path: String,
    #[serde(default)]
    start_line: Option<usize>,
}

impl Tool for ReadFile {
    const NAME: &'static str = "read_file";
    type Args = ReadFileArgs;
    type Output = String;
    type Error = ToolExecutionError;

    fn description(&self) -> String {
        "Read one file with line numbers. Use a path returned by list_files or search_code.".into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "File path, such as \"src/main.rs\"" },
                "start_line": { "type": "integer", "description": "First line to read. Starts at 1." }
            },
            "required": ["path"]
        })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let sandbox = self.0.clone();
        blocking(move || read(&sandbox, &args.path, args.start_line.unwrap_or(1))).await
    }
}

pub fn read(sandbox: &Sandbox, path: &str, start_line: usize) -> Result<String, ToolError> {
    let file = sandbox.resolve(path)?;
    let text = fs::read_to_string(&file).map_err(|_| ToolError::NotText(path.to_owned()))?;
    if text.is_empty() {
        return Ok("This file is empty.".into());
    }

    let start = start_line.max(1);
    let mut output = String::new();
    for (shown, (index, line)) in text.lines().enumerate().skip(start - 1).enumerate() {
        let number = index + 1;
        if shown == MAX_LINES || output.len() + line.len() > MAX_CHARS {
            output.push_str(&format!("... cut here. Read on with start_line {number}."));
            return Ok(output);
        }
        output.push_str(&format!("{number:>4}  {line}\n"));
    }

    if output.is_empty() {
        return Ok(format!("The file only has {} lines.", text.lines().count()));
    }
    Ok(output)
}
