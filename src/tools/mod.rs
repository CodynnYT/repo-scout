mod list_files;
mod read_file;
mod sandbox;
mod search_code;

pub use list_files::{ListFiles, list};
pub use read_file::{ReadFile, read};
pub use sandbox::Sandbox;
pub use search_code::{SearchCode, search};

use rig::tool::ToolExecutionError;

/// The model reads these messages, so they say what went wrong and what to do next.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ToolError {
    #[error("Blocked: that path is outside the project folder")]
    Outside,
    #[error("Blocked: secret files stay private")]
    Secret,
    #[error("Not found: {0}. Use list_files to see the real paths")]
    NotFound(String),
    #[error("Can't read {0}: it isn't a text file")]
    NotText(String),
    #[error("The search text is empty")]
    EmptyQuery,
    #[error("The tool stopped unexpectedly")]
    Crashed,
}

impl From<ToolError> for ToolExecutionError {
    fn from(error: ToolError) -> Self {
        let message = error.to_string();
        match error {
            ToolError::Outside | ToolError::Secret => Self::refused(message),
            ToolError::NotFound(_) => Self::not_found(message),
            ToolError::NotText(_) | ToolError::EmptyQuery => Self::invalid_args(message),
            ToolError::Crashed => Self::other(message),
        }
    }
}

/// Runs slow file work off the async threads.
async fn blocking(
    work: impl FnOnce() -> Result<String, ToolError> + Send + 'static,
) -> Result<String, ToolExecutionError> {
    let result = tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ToolError::Crashed)?;
    Ok(result?)
}
