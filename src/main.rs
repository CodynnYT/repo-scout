use std::sync::Arc;

use anyhow::Context;
use repo_scout::{App, agent, chats::ChatStore, config::Config, routes};
use rig::providers::ollama::Ollama;
use tokio::net::TcpListener;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("repo_scout=info,warn")),
        )
        .init();

    let config = Config::from_env()?;
    let port = config.port;
    let app = Arc::new(App {
        ollama: Ollama::from_env()?,
        chats: ChatStore::open(&config.data_dir).await?,
        config,
    });

    if let Some(problem) = agent::check_model(&app).await {
        warn!("{}. {}", problem.title, problem.message);
    }

    // Localhost only, so nobody else on the network can read your files.
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .with_context(|| format!("port {port} is already in use, set PORT in .env"))?;
    info!("Repo Scout is running at http://localhost:{port}");

    axum::serve(listener, routes::router(app))
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.ok();
        })
        .await?;
    Ok(())
}
