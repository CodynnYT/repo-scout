use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{
        Html, IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use futures::Stream;
use serde::Deserialize;
use tokio::sync::mpsc;
use tokio_stream::{StreamExt, wrappers::ReceiverStream};
use uuid::Uuid;

use crate::{
    App, agent,
    chats::{Chat, ChatSummary},
    error::AppError,
    folders::{self, Listing},
};

const MAX_QUESTION_CHARS: usize = 4_000;

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../static/index.html")) }),
        )
        .route(
            "/style.css",
            get(|| async { asset("text/css", include_str!("../static/style.css")) }),
        )
        .route(
            "/app.js",
            get(|| async { asset("text/javascript", include_str!("../static/app.js")) }),
        )
        .route("/api/folders", get(list_folders))
        .route("/api/chats", get(list_chats))
        .route("/api/chats/{id}", get(load_chat).delete(delete_chat))
        .route("/api/ask", post(ask))
        .layer(middleware::from_fn(local_only))
        .with_state(app)
}

fn asset(kind: &'static str, body: &'static str) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, kind)], body)
}

/// Rejects other host names, so a website can't point its own domain at this server.
async fn local_only(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    if matches!(name, "localhost" | "127.0.0.1") {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

#[derive(Deserialize)]
struct FolderQuery {
    path: Option<String>,
}

async fn list_folders(Query(query): Query<FolderQuery>) -> Result<Json<Listing>, AppError> {
    let listing = tokio::task::spawn_blocking(move || folders::list(query.path.as_deref()))
        .await
        .map_err(|error| AppError::Internal(error.into()))??;
    Ok(Json(listing))
}

async fn list_chats(State(app): State<Arc<App>>) -> Result<Json<Vec<ChatSummary>>, AppError> {
    Ok(Json(app.chats.list().await?))
}

async fn load_chat(
    State(app): State<Arc<App>>,
    Path(id): Path<Uuid>,
) -> Result<Json<Chat>, AppError> {
    Ok(Json(app.chats.load(id).await?))
}

async fn delete_chat(
    State(app): State<Arc<App>>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    app.chats.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct AskBody {
    /// Missing for the first question in a new chat.
    chat_id: Option<Uuid>,
    folder: String,
    question: String,
}

async fn ask(
    State(app): State<Arc<App>>,
    Json(body): Json<AskBody>,
) -> Result<Sse<impl Stream<Item = Result<Event, axum::Error>>>, AppError> {
    let question = body.question.trim().to_owned();
    if question.is_empty() {
        return Err(AppError::BadRequest("Type a question first".into()));
    }
    if question.chars().count() > MAX_QUESTION_CHARS {
        return Err(AppError::BadRequest("That question is too long".into()));
    }

    let chat = match body.chat_id {
        Some(id) => app.chats.load(id).await?,
        None => {
            let folder = folders::resolve(&body.folder)?;
            Chat::new(folder.display().to_string(), &question)
        }
    };

    let (sender, receiver) = mpsc::channel(32);
    tokio::spawn(async move { agent::answer(&app, chat, question, sender).await });

    let events = ReceiverStream::new(receiver).map(|event| Event::default().json_data(event));
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}
