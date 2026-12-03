//! items: a JSON REST service that keeps its items in memory.
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Serialize)]
struct Item {
    id: usize,
    name: String,
}

#[derive(Deserialize)]
struct NewItem {
    name: String,
}

type Store = Arc<Mutex<Vec<Item>>>;

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(json!({"error": "not found"}))).into_response()
}

async fn list(State(store): State<Store>) -> Response {
    let items = store.lock().unwrap().clone();
    Json(json!({"items": items})).into_response()
}

// The body is parsed by hand: axum's Json extractor would also demand a
// Content-Type header, and a request without one is still a JSON body here.
async fn create(State(store): State<Store>, body: Bytes) -> Response {
    let Ok(new) = serde_json::from_slice::<NewItem>(&body) else {
        return (StatusCode::BAD_REQUEST, Json(json!({"error": "bad request"}))).into_response();
    };
    let mut items = store.lock().unwrap();
    let item = Item { id: items.len() + 1, name: new.name };
    items.push(item.clone());
    (StatusCode::CREATED, Json(item)).into_response()
}

async fn one(State(store): State<Store>, Path(id): Path<String>) -> Response {
    let items = store.lock().unwrap();
    match id.parse::<usize>() {
        Ok(id) if id >= 1 && id <= items.len() => Json(items[id - 1].clone()).into_response(),
        _ => not_found(),
    }
}

#[tokio::main]
async fn main() {
    let port = match std::env::args().nth(1) {
        Some(port) if std::env::args().count() == 2 => port,
        _ => {
            eprintln!("usage: items <port>");
            std::process::exit(2);
        }
    };
    let app = Router::new()
        .route("/items", get(list).post(create))
        .route("/items/{id}", get(one))
        .method_not_allowed_fallback(|| async { not_found() })
        .fallback(|| async { not_found() })
        .with_state(Store::default());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
