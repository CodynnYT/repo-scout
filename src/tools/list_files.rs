use rig::tool::{Tool, ToolContext, ToolExecutionError};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Sandbox, ToolError, blocking};

const MAX_FILES: usize = 300;

pub struct ListFiles(pub Sandbox);

#[derive(Deserialize)]
pub struct ListFilesArgs {
    #[serde(default)]
    path: Option<String>,
}

impl Tool for ListFiles {
    const NAME: &'static str = "list_files";
    type Args = ListFilesArgs;
    type Output = String;
    type Error = ToolExecutionError;

    fn description(&self) -> String {
        "List the files in the project. Use it first to learn how the project is laid out.".into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Folder to list, such as \"src\". Use \".\" for the whole project."
                }
            }
        })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let sandbox = self.0.clone();
        blocking(move || list(&sandbox, args.path.as_deref().unwrap_or("."))).await
    }
}

pub fn list(sandbox: &Sandbox, folder: &str) -> Result<String, ToolError> {
    let folder = sandbox.resolve(folder)?;
    let mut files = sandbox
        .files()
        .filter(|(_, path)| path.starts_with(&folder))
        .map(|(name, _)| name);

    let mut lines: Vec<String> = files.by_ref().take(MAX_FILES).collect();
    let hidden = files.count();
    if hidden > 0 {
        lines.push(format!(
            "... and {hidden} more. List a smaller folder to see them."
        ));
    }
    if lines.is_empty() {
        return Ok("This folder has no files.".into());
    }
    Ok(lines.join("\n"))
}
