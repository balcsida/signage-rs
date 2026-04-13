//! Slides module: CRUD API for slideshows + static serving of the editor UI.
//!
//! Expects an `AppState` (or compatible) that exposes a `db: sqlx::SqlitePool`.
//! See `backend-module/README` / `INTEGRATION.md` in the staging repo.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tower_http::services::ServeDir;
use uuid::Uuid;

/// Trait the consuming crate's `AppState` must satisfy.
///
/// If the control-plane crate has `struct AppState { pub db: SqlitePool, .. }`
/// it can implement this trivially, or the module can be used by passing the
/// `SqlitePool` directly (see `router_with_pool`).
pub trait HasDb {
    fn db(&self) -> &SqlitePool;
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Slide {
    pub id: String,
    pub position: i64,
    pub html: String,
    pub css: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Slideshow {
    pub id: String,
    pub name: String,
    pub transition: String,
    pub duration_ms: i64,
    pub updated_at: String,
    #[serde(default)]
    pub slides: Vec<Slide>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSlideshow {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSlideshow {
    pub name: String,
    pub transition: String,
    pub duration_ms: i64,
    pub slides: Vec<SlideInput>,
}

#[derive(Debug, Deserialize)]
pub struct SlideInput {
    pub html: String,
    pub css: String,
}

/// Build a router given a SqlitePool directly. Easiest integration path.
pub fn router_with_pool(pool: SqlitePool) -> Router {
    // Serve the built frontend at /ui. Falls back silently if dir is absent.
    let ui = ServeDir::new("frontend/dist");
    Router::new()
        .route("/api/slideshows", get(list).post(create))
        .route(
            "/api/slideshows/:id",
            get(fetch).put(update).delete(delete),
        )
        .nest_service("/ui", ui)
        .with_state(pool)
}

async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Slideshow>>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String, i64, String)>(
        "SELECT id, name, transition, duration_ms, updated_at FROM slideshow ORDER BY updated_at DESC",
    )
    .fetch_all(&db)
    .await?;
    let out = rows
        .into_iter()
        .map(|(id, name, transition, duration_ms, updated_at)| Slideshow {
            id,
            name,
            transition,
            duration_ms,
            updated_at,
            slides: vec![],
        })
        .collect();
    Ok(Json(out))
}

async fn create(
    State(db): State<SqlitePool>,
    Json(body): Json<CreateSlideshow>,
) -> Result<Json<Slideshow>, AppError> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO slideshow (id, name, transition, duration_ms, updated_at) VALUES (?, ?, 'fade', 5000, ?)",
    )
    .bind(&id)
    .bind(&body.name)
    .bind(&now)
    .execute(&db)
    .await?;
    Ok(Json(Slideshow {
        id,
        name: body.name,
        transition: "fade".into(),
        duration_ms: 5000,
        updated_at: now,
        slides: vec![],
    }))
}

async fn fetch(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<Json<Slideshow>, AppError> {
    let Some((name, transition, duration_ms, updated_at)) =
        sqlx::query_as::<_, (String, String, i64, String)>(
            "SELECT name, transition, duration_ms, updated_at FROM slideshow WHERE id = ?",
        )
        .bind(&id)
        .fetch_optional(&db)
        .await?
    else {
        return Err(AppError::NotFound);
    };
    let slides = sqlx::query_as::<_, (String, i64, String, String)>(
        "SELECT id, position, html, css FROM slide WHERE slideshow_id = ? ORDER BY position ASC",
    )
    .bind(&id)
    .fetch_all(&db)
    .await?
    .into_iter()
    .map(|(id, position, html, css)| Slide {
        id,
        position,
        html,
        css,
    })
    .collect();
    Ok(Json(Slideshow {
        id,
        name,
        transition,
        duration_ms,
        updated_at,
        slides,
    }))
}

async fn update(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
    Json(body): Json<UpdateSlideshow>,
) -> Result<Json<Slideshow>, AppError> {
    let now = Utc::now().to_rfc3339();
    let mut tx = db.begin().await?;
    let rows = sqlx::query(
        "UPDATE slideshow SET name=?, transition=?, duration_ms=?, updated_at=? WHERE id=?",
    )
    .bind(&body.name)
    .bind(&body.transition)
    .bind(body.duration_ms)
    .bind(&now)
    .bind(&id)
    .execute(&mut *tx)
    .await?;
    if rows.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    sqlx::query("DELETE FROM slide WHERE slideshow_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    let mut out_slides = Vec::with_capacity(body.slides.len());
    for (pos, s) in body.slides.iter().enumerate() {
        let sid = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO slide (id, slideshow_id, position, html, css) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&sid)
        .bind(&id)
        .bind(pos as i64)
        .bind(&s.html)
        .bind(&s.css)
        .execute(&mut *tx)
        .await?;
        out_slides.push(Slide {
            id: sid,
            position: pos as i64,
            html: s.html.clone(),
            css: s.css.clone(),
        });
    }
    tx.commit().await?;
    Ok(Json(Slideshow {
        id,
        name: body.name,
        transition: body.transition,
        duration_ms: body.duration_ms,
        updated_at: now,
        slides: out_slides,
    }))
}

async fn delete(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let r = sqlx::query("DELETE FROM slideshow WHERE id = ?")
        .bind(&id)
        .execute(&db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug)]
pub enum AppError {
    NotFound,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Db(e)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "not found").into_response(),
            AppError::Db(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        }
    }
}
