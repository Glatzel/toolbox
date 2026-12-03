use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use rust_embed::Embed;

use crate::server::AppContext;

#[derive(Embed)]
#[folder = "frontend/dist/"]
struct FrontEnd;

fn extract_query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == key
        {
            return Some(v);
        }
    }
    None
}

pub async fn static_handler(State(state): State<Arc<AppContext>>, uri: Uri) -> impl IntoResponse {
    let raw_path = uri.path().trim_start_matches('/');
    if raw_path.is_empty()
        && let Some(query) = uri.query()
        && let Some(tok) = extract_query_param(query, "token")
        && state.auth.verify_token(tok)
    {
        let redirect_target = match extract_query_param(query, "session") {
            Some(sid) => format!("/?session={sid}"),
            None => String::from("/"),
        };
        let mut res = Redirect::to(&redirect_target).into_response();
        if let Ok(val) = HeaderValue::from_str(&state.auth.create_session_cookie_header()) {
            res.headers_mut().insert(header::SET_COOKIE, val);
        }
        return res;
    }

    let path = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    clerk::trace!(path, "Static file requested");

    match FrontEnd::get(path) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            let cache_control = if path.starts_with("assets/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            };
            clerk::trace!(path, mime = mime.as_ref(), "Serving embedded asset");
            Response::builder()
                .header(header::CONTENT_TYPE, mime.as_ref())
                .header(header::CACHE_CONTROL, cache_control)
                .body(axum::body::Body::from(content.data.into_owned()))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => match FrontEnd::get("index.html") {
            Some(content) => {
                clerk::debug!(path, "Asset not found, falling back to index.html");
                let mut res =
                    Html(String::from_utf8(content.data.into_owned()).unwrap_or_default())
                        .into_response();
                res.headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
                res
            }
            None => {
                clerk::warn!(
                    path,
                    "Asset not found and index.html missing — returning 404"
                );
                StatusCode::NOT_FOUND.into_response()
            }
        },
    }
}
