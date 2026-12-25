use std::net::SocketAddr;
use std::sync::Arc;

use axum::Json;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::server::auth::AuthState;
use crate::server::session::SessionInfo;
use crate::server::{AppContext, qr};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatusResponse {
    pub auth_required: bool,
    pub mode: &'static str,
    pub authenticated: bool,
    pub files_enabled: bool,
    pub files_readonly: bool,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub token: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateSessionRequest {
    pub name: Option<String>,
}

#[derive(Deserialize)]
pub struct RenameSessionRequest {
    pub name: String,
}

#[derive(Deserialize)]
pub struct QrQuery {
    pub session: Option<String>,
    pub path: Option<String>,
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "Unauthorized" })),
    )
        .into_response()
}

pub async fn auth_status(
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    Json(AuthStatusResponse {
        auth_required: state.auth.is_required(),
        mode: state.auth.mode_name(),
        authenticated: state.auth.is_authenticated(&headers),
        files_enabled: state.files.enabled,
        files_readonly: state.files.readonly,
    })
}

pub async fn login(
    State(state): State<Arc<AppContext>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginRequest>,
) -> impl IntoResponse {
    if !state.auth.is_required() {
        return (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    }

    let ip = addr.ip();
    if state.auth.is_rate_limited(ip) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(
                serde_json::json!({ "error": "Too many failed login attempts. Try again later." }),
            ),
        )
            .into_response();
    }

    let ok = match state.auth.mode() {
        crate::server::auth::AuthMode::None => true,
        crate::server::auth::AuthMode::Token { .. } => body
            .token
            .as_deref()
            .is_some_and(|t| state.auth.verify_token(t.trim())),
        crate::server::auth::AuthMode::Basic { .. } => {
            match (body.username.as_deref(), body.password.as_deref()) {
                (Some(u), Some(p)) => state.auth.verify_basic(u, p),
                _ => false,
            }
        }
    };

    if ok {
        state.auth.clear_failures(ip);
        let cookie = state.auth.create_session_cookie_header();
        let mut res = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
        if let Ok(val) = HeaderValue::from_str(&cookie) {
            res.headers_mut().insert(header::SET_COOKIE, val);
        }
        res
    } else {
        state.auth.record_failure(ip);
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Invalid credentials" })),
        )
            .into_response()
    }
}

pub async fn logout() -> impl IntoResponse {
    let mut res = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    if let Ok(val) = HeaderValue::from_str(&AuthState::clear_session_cookie_header()) {
        res.headers_mut().insert(header::SET_COOKIE, val);
    }
    res
}

pub async fn list_sessions(
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !state.auth.is_authenticated(&headers) {
        return unauthorized();
    }
    let sessions: Vec<SessionInfo> = state.sessions.list();
    Json(serde_json::json!({
        "ephemeral": state.args.ephemeral,
        "sessions": sessions,
    }))
    .into_response()
}

pub async fn create_session(
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
    body: Option<Json<CreateSessionRequest>>,
) -> impl IntoResponse {
    if !state.auth.is_authenticated(&headers) {
        return unauthorized();
    }
    if state.args.ephemeral {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Persistent sessions are disabled in --ephemeral mode" })),
        )
            .into_response();
    }

    let name = body.and_then(|b| b.0.name);
    match state.sessions.create_persistent(name, &state.args) {
        Ok(sess) => (StatusCode::CREATED, Json(sess.info())).into_response(),
        Err(e) => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub async fn rename_session(
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<RenameSessionRequest>,
) -> impl IntoResponse {
    if !state.auth.is_authenticated(&headers) {
        return unauthorized();
    }
    match state.sessions.rename(&id, body.name) {
        Some(info) => (StatusCode::OK, Json(info)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Session not found or empty name" })),
        )
            .into_response(),
    }
}

pub async fn delete_session(
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !state.auth.is_authenticated(&headers) {
        return unauthorized();
    }
    if state.sessions.kill_and_remove(&id) {
        (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Session not found" })),
        )
            .into_response()
    }
}

pub async fn qr_svg(
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
    Query(query): Query<QrQuery>,
) -> impl IntoResponse {
    if !state.auth.is_authenticated(&headers) {
        return unauthorized();
    }
    let (local_url, network_url) = qr::build_urls(
        &state.args.host,
        state.args.qr_host.as_deref(),
        state.args.port,
        &state.auth,
        query.session.as_deref(),
        query.path.as_deref(),
    );
    let target = network_url.as_deref().unwrap_or(&local_url);
    match qr::render_qr_svg(target) {
        Ok(svg) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")
            .header(header::CACHE_CONTROL, "no-store")
            .header("X-QR-URL", target)
            .body(axum::body::Body::from(svg))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}
