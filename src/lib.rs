pub mod agent;
pub mod chats;
pub mod config;
pub mod error;
pub mod events;
pub mod folders;
pub mod routes;
pub mod tools;

use rig::providers::ollama::Ollama;

use crate::{chats::ChatStore, config::Config};

/// Everything the request handlers share.
pub struct App {
    pub config: Config,
    pub ollama: Ollama,
    pub chats: ChatStore,
}
