//! Player module: serves a self-contained HTML document for a slideshow,
//! designed to run on LG webOS TVs (and any modern browser) with no external
//! assets — pure HTML+CSS plus a tiny inline JS (<1KB) for slide rotation.

use axum::{
    Router,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use sqlx::SqlitePool;

pub fn router_with_pool(pool: SqlitePool) -> Router {
    Router::new()
        .route("/tv/:id", get(serve))
        .with_state(pool)
}

async fn serve(State(db): State<SqlitePool>, Path(id): Path<String>) -> impl IntoResponse {
    let meta = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT name, transition, duration_ms FROM slideshow WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(&db)
    .await;
    let meta = match meta {
        Ok(Some(m)) => m,
        Ok(None) => return (StatusCode::NOT_FOUND, "not found").into_response(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let slides = sqlx::query_as::<_, (String, String)>(
        "SELECT html, css FROM slide WHERE slideshow_id = ? ORDER BY position ASC",
    )
    .bind(&id)
    .fetch_all(&db)
    .await;
    let slides = match slides {
        Ok(s) => s,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let html = render(&meta.0, &meta.1, meta.2, &slides);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-store, must-revalidate"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'",
        ),
    );
    (headers, html).into_response()
}

/// Pure renderer — no DB needed, easy to test/benchmark.
pub fn render(name: &str, transition: &str, duration_ms: i64, slides: &[(String, String)]) -> String {
    let n = slides.len();
    let mut css = String::from(
        "*{box-sizing:border-box;margin:0;padding:0}html,body{width:100%;height:100%;background:#000;color:#fff;font-family:sans-serif;overflow:hidden}.slide{position:absolute;inset:0;opacity:0;visibility:hidden;transition:opacity .5s ease}.slide.active{opacity:1;visibility:visible}"
    );
    if transition == "slide-left" {
        css.push_str(
            ".slide{transform:translateX(100%);transition:transform .5s ease,opacity .5s ease}.slide.active{transform:translateX(0)}"
        );
    } else if transition == "none" {
        css.push_str(".slide{transition:none}");
    }

    let mut body = String::new();
    for (i, (html, sc)) in slides.iter().enumerate() {
        let cls = if i == 0 { "slide active" } else { "slide" };
        body.push_str(&format!("<section class=\"{}\">", cls));
        if !sc.is_empty() {
            body.push_str("<style>");
            body.push_str(sc);
            body.push_str("</style>");
        }
        body.push_str(html);
        body.push_str("</section>");
    }

    // Tiny inline JS: rotate .active. No-op if <=1 slide.
    let js = if n > 1 {
        format!(
            "<script>(function(){{var s=document.querySelectorAll('.slide'),i=0;setInterval(function(){{s[i].classList.remove('active');i=(i+1)%s.length;s[i].classList.add('active')}},{})}})()</script>",
            duration_ms.max(500)
        )
    } else {
        String::new()
    };

    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{}</style></head><body>{}{}</body></html>",
        html_escape(name),
        css,
        body,
        js
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
