use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::fs;
use uuid::Uuid;

use crate::{error::AppError, events::Problem};

const TITLE_LENGTH: usize = 80;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub id: Uuid,
    pub title: String,
    pub folder: String,
    /// Last activity, in milliseconds since 1970.
    pub at: u64,
    pub turns: Vec<Turn>,
}

/// One question and everything the agent did to answer it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Turn {
    pub question: String,
    pub answer: String,
    pub steps: Vec<Step>,
    pub error: Option<Problem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub name: String,
    pub args: Value,
    pub ok: bool,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSummary {
    pub id: Uuid,
    pub title: String,
    pub folder: String,
    pub at: u64,
}

impl Chat {
    pub fn new(folder: String, first_question: &str) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: first_question.chars().take(TITLE_LENGTH).collect(),
            folder,
            at: now(),
            turns: Vec::new(),
        }
    }

    pub fn touch(&mut self) {
        self.at = now();
    }

    pub fn summary(&self) -> ChatSummary {
        ChatSummary {
            id: self.id,
            title: self.title.clone(),
            folder: self.folder.clone(),
            at: self.at,
        }
    }
}

/// Saves each chat as one JSON file.
pub struct ChatStore {
    dir: PathBuf,
}

impl ChatStore {
    pub async fn open(data_dir: &Path) -> anyhow::Result<Self> {
        let dir = data_dir.join("chats");
        fs::create_dir_all(&dir)
            .await
            .with_context(|| format!("could not create {}", dir.display()))?;
        Ok(Self { dir })
    }

    pub async fn list(&self) -> anyhow::Result<Vec<ChatSummary>> {
        let mut chats = Vec::new();
        let mut entries = fs::read_dir(&self.dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            // One damaged file shouldn't hide every other chat.
            match serde_json::from_slice::<ChatSummary>(&fs::read(&path).await?) {
                Ok(chat) => chats.push(chat),
                Err(error) => tracing::warn!("skipping {}: {error}", path.display()),
            }
        }
        chats.sort_by_key(|chat| std::cmp::Reverse(chat.at));
        Ok(chats)
    }

    pub async fn load(&self, id: Uuid) -> Result<Chat, AppError> {
        match fs::read(self.file(id)).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).context("chat file is damaged")?),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                Err(AppError::NotFound("This chat no longer exists".into()))
            }
            Err(error) => Err(AppError::Internal(error.into())),
        }
    }

    pub async fn save(&self, chat: &Chat) -> anyhow::Result<()> {
        // Write to a temporary file first so a crash can't leave half a chat.
        let temporary = self.dir.join(format!("{}.tmp", chat.id));
        fs::write(&temporary, serde_json::to_vec_pretty(chat)?).await?;
        fs::rename(&temporary, self.file(chat.id)).await?;
        Ok(())
    }

    pub async fn delete(&self, id: Uuid) -> anyhow::Result<()> {
        match fs::remove_file(self.file(id)).await {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    fn file(&self, id: Uuid) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}
