use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::body::Body;
use axum::extract::{Path as AxumPath, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use bytes::Bytes;
use futures::StreamExt;
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use walkdir::WalkDir;

use crate::server::auth::AuthMode;
use crate::server::{AppContext, zip};

const STREAM_CHUNK_SIZE: usize = 64 * 1024;
const MAX_SEARCH_RESULTS: usize = 500;

const HREF_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

#[derive(Clone, Debug)]
pub struct FilesConfig {
    pub root: PathBuf,
    pub enabled: bool,
    pub readonly: bool,
    pub hidden: Vec<String>,
}

impl FilesConfig {
    pub fn from_args(args: &crate::cli::Args) -> Self {
        let raw_root = args.resolved_files_dir();
        let root = std::fs::canonicalize(&raw_root).unwrap_or(raw_root);
        Self {
            root,
            enabled: !args.no_files,
            readonly: args.files_readonly,
            hidden: args.files_hidden.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub path_type: &'static str,
    pub size: u64,
    pub mtime: u64,
    pub mime: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DirectoryListing {
    path: String,
    readonly: bool,
    entries: Vec<FileEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchResponse {
    query: String,
    base_path: String,
    truncated: bool,
    entries: Vec<FileEntry>,
}

#[derive(Deserialize)]
struct ZipSelectedRequest {
    paths: Vec<String>,
}

#[derive(Deserialize)]
struct MkdirRequest {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MoveCopyRequest {
    destination: String,
    #[serde(default = "default_true")]
    overwrite: bool,
}

#[derive(Deserialize)]
struct DeleteBatchRequest {
    paths: Vec<String>,
}

const fn default_true() -> bool { true }

pub(crate) fn is_hidden(name: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pat| wildcard_match(pat, name))
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern == text {
        return true;
    }
    if !pattern.contains('*') {
        return false;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut pos = 0_usize;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            if !text.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if i == parts.len() - 1 {
            return text[pos..].ends_with(part);
        } else if let Some(found) = text[pos..].find(part) {
            pos += found + part.len();
        } else {
            return false;
        }
    }
    true
}

fn canonical_root(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

pub fn resolve_safe_path(root: &Path, raw_rel: &str) -> Result<PathBuf, StatusCode> {
    let decoded = percent_decode_str(raw_rel)
        .decode_utf8()
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if decoded.contains('\0') || decoded.contains('\\') {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut rel_clean = PathBuf::new();
    for seg in decoded.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(StatusCode::FORBIDDEN);
        }
        let p = Path::new(seg);
        let mut comps = p.components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(s)), None) => rel_clean.push(s),
            _ => return Err(StatusCode::BAD_REQUEST),
        }
    }

    let candidate = root.join(&rel_clean);
    let c_root = canonical_root(root);

    if candidate.exists() || candidate.symlink_metadata().is_ok() {
        let resolved = std::fs::canonicalize(&candidate).map_err(|_| StatusCode::NOT_FOUND)?;
        if !resolved.starts_with(&c_root) {
            return Err(StatusCode::FORBIDDEN);
        }
        return Ok(resolved);
    }

    // Target doesn't exist yet: verify deepest existing ancestor stays inside
    // root.
    let mut ancestor = candidate.as_path();
    while let Some(parent) = ancestor.parent() {
        if parent.exists() {
            let resolved_parent =
                std::fs::canonicalize(parent).map_err(|_| StatusCode::FORBIDDEN)?;
            if !resolved_parent.starts_with(&c_root) {
                return Err(StatusCode::FORBIDDEN);
            }
            let tail = candidate
                .strip_prefix(parent)
                .map_err(|_| StatusCode::BAD_REQUEST)?;
            return Ok(resolved_parent.join(tail));
        }
        ancestor = parent;
    }

    Err(StatusCode::BAD_REQUEST)
}

fn clean_rel_string(raw_rel: &str) -> String {
    let decoded = percent_decode_str(raw_rel).decode_utf8_lossy();
    decoded
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect::<Vec<_>>()
        .join("/")
}

fn parse_query_map(query: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(q) = query else {
        return map;
    };
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            let dk = percent_decode_str(k).decode_utf8_lossy().into_owned();
            let dv = percent_decode_str(v).decode_utf8_lossy().into_owned();
            map.insert(dk, dv);
        } else {
            let dk = percent_decode_str(pair).decode_utf8_lossy().into_owned();
            map.insert(dk, String::new());
        }
    }
    map
}

#[cfg_attr(debug_assertions, allow(dead_code))]
fn wants_html(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.contains("text/html"))
}

fn unauthorized_response(state: &AppContext) -> Response {
    let challenge = match state.auth.mode() {
        AuthMode::Basic { .. } => "Basic realm=\"ttyw\"",
        AuthMode::Token { .. } => "Bearer realm=\"ttyw\"",
        AuthMode::None => "",
    };
    let mut res = (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "Unauthorized" })),
    )
        .into_response();
    if !challenge.is_empty()
        && let Ok(val) = HeaderValue::from_str(challenge)
    {
        res.headers_mut().insert(header::WWW_AUTHENTICATE, val);
    }
    res
}

pub async fn files_root_handler(State(state): State<Arc<AppContext>>, req: Request) -> Response {
    handle_files(state, "", req, false).await
}

pub async fn files_path_handler(
    State(state): State<Arc<AppContext>>,
    AxumPath(path): AxumPath<String>,
    req: Request,
) -> Response {
    handle_files(state, &path, req, false).await
}

pub async fn api_files_root_handler(
    State(state): State<Arc<AppContext>>,
    req: Request,
) -> Response {
    handle_files(state, "", req, true).await
}

pub async fn api_files_path_handler(
    State(state): State<Arc<AppContext>>,
    AxumPath(path): AxumPath<String>,
    req: Request,
) -> Response {
    handle_files(state, &path, req, true).await
}

async fn handle_files(
    state: Arc<AppContext>,
    raw_rel: &str,
    req: Request,
    is_api: bool,
) -> Response {
    if !state.files.enabled {
        return StatusCode::NOT_FOUND.into_response();
    }

    let method = req.method().clone();
    let uri = req.uri().clone();
    let headers = req.headers().clone();
    let query = parse_query_map(uri.query());

    // Handle ?token=... cookie exchange for browser navigation on /files...
    if !is_api
        && method == Method::GET
        && let Some(tok) = query.get("token")
        && state.auth.verify_token(tok)
    {
        let clean_path = uri.path();
        let mut res = Redirect::to(clean_path).into_response();
        if let Ok(val) = HeaderValue::from_str(&state.auth.create_session_cookie_header()) {
            res.headers_mut().insert(header::SET_COOKIE, val);
        }
        return res;
    }

    if !state.auth.is_authenticated(&headers) {
        #[cfg(not(debug_assertions))]
        if !is_api && method == Method::GET && wants_html(&headers) && !query.contains_key("raw") {
            return crate::server::frontend::serve_spa_index();
        }
        return unauthorized_response(&state);
    }

    let target = match resolve_safe_path(&state.files.root, raw_rel) {
        Ok(p) => p,
        Err(status) => return status.into_response(),
    };

    let prefix = if is_api { "/api/files" } else { "/files" };
    let rel_clean = clean_rel_string(raw_rel);

    // Write guard for mutating methods (POST ?zip is read-only archive
    // download)
    let is_post_zip = method == Method::POST && query.contains_key("zip");
    let is_mutating = matches!(
        method.as_str(),
        "PUT"
            | "PATCH"
            | "POST"
            | "DELETE"
            | "MKCOL"
            | "MOVE"
            | "COPY"
            | "PROPPATCH"
            | "LOCK"
            | "UNLOCK"
    ) && !is_post_zip;

    if is_mutating && state.files.readonly {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "File server is in read-only mode" })),
        )
            .into_response();
    }

    match method.as_str() {
        "GET" | "HEAD" => {
            handle_get_or_head(
                &state,
                &target,
                &rel_clean,
                &headers,
                &query,
                method == Method::HEAD,
                is_api,
            )
            .await
        }
        "PUT" => handle_put(&target, req).await,
        "PATCH" => handle_patch(&target, &headers, req).await,
        "POST" => handle_post(&state, &target, &query, req).await,
        "DELETE" => handle_delete(&state.files.root, &target).await,
        "OPTIONS" => handle_options(state.files.readonly),
        "PROPFIND" => handle_propfind(&state, &target, &rel_clean, prefix, &headers).await,
        "MKCOL" => handle_mkcol(&target).await,
        "MOVE" => handle_webdav_move_copy(&state.files.root, &target, &headers, true).await,
        "COPY" => handle_webdav_move_copy(&state.files.root, &target, &headers, false).await,
        "LOCK" => handle_lock(uri.path()),
        "UNLOCK" => StatusCode::NO_CONTENT.into_response(),
        "PROPPATCH" => handle_proppatch(uri.path()),
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

fn system_time_to_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn guess_mime_string(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return String::from("inode/directory");
    }
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let essence = mime.essence_str();
    if essence.starts_with("text/") || essence == "application/json" {
        format!("{essence}; charset=utf-8")
    } else {
        essence.to_owned()
    }
}

fn build_file_entry(
    root: &Path,
    path: &Path,
    meta: &std::fs::Metadata,
    sym_meta: Option<&std::fs::Metadata>,
) -> FileEntry {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .components()
        .filter_map(|c| match c {
            Component::Normal(os) => os.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/");
    let is_symlink = sym_meta.is_some_and(|m| m.file_type().is_symlink());
    let is_dir = meta.is_dir();
    let path_type = match (is_symlink, is_dir) {
        (true, true) => "SymlinkDir",
        (true, false) => "SymlinkFile",
        (false, true) => "Dir",
        (false, false) => "File",
    };
    FileEntry {
        name,
        path: rel,
        path_type,
        size: if is_dir { 0 } else { meta.len() },
        mtime: meta.modified().map(system_time_to_ms).unwrap_or(0),
        mime: guess_mime_string(path, is_dir),
    }
}

async fn handle_get_or_head(
    state: &AppContext,
    target: &Path,
    rel_clean: &str,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
    is_head: bool,
    _is_api: bool,
) -> Response {
    let Ok(meta) = tokio::fs::metadata(target).await else {
        #[cfg(not(debug_assertions))]
        if !_is_api && wants_html(headers) && !query.contains_key("json") {
            return crate::server::frontend::serve_spa_index();
        }
        return StatusCode::NOT_FOUND.into_response();
    };

    if meta.is_dir() {
        if query.contains_key("zip") {
            let name = target
                .file_name()
                .map(|s| format!("{}.zip", s.to_string_lossy()))
                .unwrap_or_else(|| String::from("files.zip"));
            return zip::stream_directory_zip(
                state.files.root.clone(),
                target.to_path_buf(),
                state.files.hidden.clone(),
                name,
            );
        }

        if let Some(search_q) = query.get("q") {
            #[cfg(not(debug_assertions))]
            if !_is_api
                && !query.contains_key("json")
                && !query.contains_key("simple")
                && wants_html(headers)
            {
                return crate::server::frontend::serve_spa_index();
            }
            return handle_search(
                state,
                target,
                rel_clean,
                search_q,
                query.contains_key("simple"),
            )
            .await;
        }

        #[cfg(not(debug_assertions))]
        if !_is_api
            && !query.contains_key("json")
            && !query.contains_key("simple")
            && wants_html(headers)
        {
            return crate::server::frontend::serve_spa_index();
        }

        return handle_list_dir(state, target, rel_clean, query.contains_key("simple")).await;
    }

    // File handling
    if query.contains_key("hash") {
        let path_buf = target.to_path_buf();
        let digest = tokio::task::spawn_blocking(move || -> std::io::Result<String> {
            use std::io::Read;
            let mut file = std::fs::File::open(&path_buf)?;
            let mut hasher = Sha256::new();
            let mut buf = vec![0_u8; STREAM_CHUNK_SIZE];
            loop {
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            Ok(hex::encode(hasher.finalize()))
        })
        .await;
        return match digest {
            Ok(Ok(hex_str)) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                hex_str,
            )
                .into_response(),
            _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }

    serve_file(target, &meta, headers, query, is_head).await
}

async fn handle_list_dir(
    state: &AppContext,
    target: &Path,
    rel_clean: &str,
    simple: bool,
) -> Response {
    let root = canonical_root(&state.files.root);
    let target_buf = target.to_path_buf();
    let hidden = state.files.hidden.clone();
    let readonly = state.files.readonly;
    let display_path = if rel_clean.is_empty() {
        String::from("/")
    } else {
        format!("/{rel_clean}")
    };

    let res = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<FileEntry>> {
        let mut entries = Vec::new();
        for item in std::fs::read_dir(&target_buf)? {
            let Ok(de) = item else {
                continue;
            };
            let name = de.file_name().to_string_lossy().into_owned();
            if is_hidden(&name, &hidden) {
                continue;
            }
            let p = de.path();
            let sym_meta = std::fs::symlink_metadata(&p).ok();
            let Ok(meta) = std::fs::metadata(&p) else {
                continue;
            };
            if let Ok(resolved) = std::fs::canonicalize(&p)
                && !resolved.starts_with(&root)
            {
                continue;
            }
            entries.push(build_file_entry(&root, &p, &meta, sym_meta.as_ref()));
        }
        entries.sort_by(|a, b| {
            let a_dir = a.path_type == "Dir" || a.path_type == "SymlinkDir";
            let b_dir = b.path_type == "Dir" || b.path_type == "SymlinkDir";
            b_dir
                .cmp(&a_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    })
    .await;

    let Ok(Ok(entries)) = res else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    if simple {
        let lines = entries
            .iter()
            .map(|e| {
                if e.path_type == "Dir" || e.path_type == "SymlinkDir" {
                    format!("{}/", e.name)
                } else {
                    e.name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            lines,
        )
            .into_response();
    }

    Json(DirectoryListing {
        path: display_path,
        readonly,
        entries,
    })
    .into_response()
}

async fn handle_search(
    state: &AppContext,
    target: &Path,
    rel_clean: &str,
    query_str: &str,
    simple: bool,
) -> Response {
    let root = canonical_root(&state.files.root);
    let target_buf = target.to_path_buf();
    let hidden = state.files.hidden.clone();
    let needle = query_str.to_lowercase();
    let query_owned = query_str.to_owned();
    let base_path = if rel_clean.is_empty() {
        String::from("/")
    } else {
        format!("/{rel_clean}")
    };

    let res = tokio::task::spawn_blocking(move || -> (Vec<FileEntry>, bool) {
        let mut results = Vec::new();
        let mut truncated = false;
        let walker = WalkDir::new(&target_buf).into_iter();
        for entry in walker.filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            if is_hidden(&name, &hidden) {
                return false;
            }
            std::fs::canonicalize(e.path())
                .map(|c| c.starts_with(&root))
                .unwrap_or(false)
        }) {
            let Ok(entry) = entry else {
                continue;
            };
            if entry.depth() == 0 {
                continue;
            }
            let p = entry.path();
            let sym_meta = std::fs::symlink_metadata(p).ok();
            let Ok(meta) = std::fs::metadata(p) else {
                continue;
            };
            let fe = build_file_entry(&root, p, &meta, sym_meta.as_ref());
            if needle.is_empty()
                || fe.name.to_lowercase().contains(&needle)
                || fe.path.to_lowercase().contains(&needle)
            {
                results.push(fe);
                if results.len() >= MAX_SEARCH_RESULTS {
                    truncated = true;
                    break;
                }
            }
        }
        (results, truncated)
    })
    .await;

    let Ok((entries, truncated)) = res else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    if simple {
        let lines = entries
            .iter()
            .map(|e| {
                if e.path_type == "Dir" || e.path_type == "SymlinkDir" {
                    format!("{}/", e.path)
                } else {
                    e.path.clone()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            lines,
        )
            .into_response();
    }

    Json(SearchResponse {
        query: query_owned,
        base_path,
        truncated,
        entries,
    })
    .into_response()
}

fn parse_byte_range(range_header: &str, total_size: u64) -> Result<(u64, u64), ()> {
    let spec = range_header.strip_prefix("bytes=").ok_or(())?;
    if spec.contains(',') {
        return Err(());
    }
    let (start_s, end_s) = spec.split_once('-').ok_or(())?;
    if total_size == 0 {
        return Err(());
    }
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = total_size.saturating_sub(suffix);
        return Ok((start, total_size - 1));
    }
    let start: u64 = start_s.parse().map_err(|_| ())?;
    if start >= total_size {
        return Err(());
    }
    let end = if end_s.is_empty() {
        total_size - 1
    } else {
        let e: u64 = end_s.parse().map_err(|_| ())?;
        if e < start {
            return Err(());
        }
        e.min(total_size - 1)
    };
    Ok((start, end))
}

async fn serve_file(
    target: &Path,
    meta: &std::fs::Metadata,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
    is_head: bool,
) -> Response {
    let total_size = meta.len();
    let modified = meta.modified().unwrap_or(UNIX_EPOCH);
    let dur = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    let etag = format!(
        "\"{}-{}-{}\"",
        total_size,
        dur.as_secs(),
        dur.subsec_nanos()
    );
    let last_modified = httpdate::fmt_http_date(modified);

    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        && (inm.trim() == etag || inm.trim() == "*")
    {
        return Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::ETAG, etag)
            .header(header::LAST_MODIFIED, last_modified)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::NOT_MODIFIED.into_response());
    }

    if !headers.contains_key(header::IF_NONE_MATCH)
        && let Some(ims) = headers
            .get(header::IF_MODIFIED_SINCE)
            .and_then(|v| v.to_str().ok())
        && let Ok(ims_time) = httpdate::parse_http_date(ims)
        && dur.as_secs()
            <= ims_time
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
    {
        return Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::ETAG, etag)
            .header(header::LAST_MODIFIED, last_modified)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::NOT_MODIFIED.into_response());
    }

    let (status, start, end) =
        if let Some(range_hdr) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
            match parse_byte_range(range_hdr, total_size) {
                Ok((s, e)) => (StatusCode::PARTIAL_CONTENT, s, e),
                Err(()) => {
                    return Response::builder()
                        .status(StatusCode::RANGE_NOT_SATISFIABLE)
                        .header(header::CONTENT_RANGE, format!("bytes */{total_size}"))
                        .body(Body::empty())
                        .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
                }
            }
        } else if total_size == 0 {
            (StatusCode::OK, 0, 0)
        } else {
            (StatusCode::OK, 0, total_size - 1)
        };

    let content_length = if total_size == 0 { 0 } else { end - start + 1 };
    let content_type = guess_mime_string(target, false);

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, content_length.to_string())
        .header(header::ETAG, etag)
        .header(header::LAST_MODIFIED, last_modified);

    if status == StatusCode::PARTIAL_CONTENT {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total_size}"),
        );
    }

    if query.contains_key("download")
        && let Some(fname) = target.file_name().and_then(|s| s.to_str())
    {
        let safe_ascii: String = fname
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let encoded = utf8_percent_encode(fname, HREF_ENCODE_SET).to_string();
        builder = builder.header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{safe_ascii}\"; filename*=UTF-8''{encoded}"),
        );
    }

    if is_head || content_length == 0 {
        return builder
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let Ok(mut file) = tokio::fs::File::open(target).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if start > 0 && file.seek(SeekFrom::Start(start)).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let limited = file.take(content_length);
    let stream = tokio_stream_file(limited);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn tokio_stream_file(
    reader: tokio::io::Take<tokio::fs::File>,
) -> impl futures::Stream<Item = Result<Bytes, std::io::Error>> + Send {
    futures::stream::unfold(Some(reader), |state| async move {
        let mut r = state?;
        let mut buf = vec![0_u8; STREAM_CHUNK_SIZE];
        match r.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(Bytes::from(buf)), Some(r)))
            }
            Err(e) => Some((Err(e), None)),
        }
    })
}

async fn ensure_parent_dirs(target: &Path) -> Result<(), StatusCode> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    Ok(())
}

async fn handle_put(target: &Path, req: Request) -> Response {
    if let Ok(meta) = tokio::fs::metadata(target).await
        && meta.is_dir()
    {
        return StatusCode::CONFLICT.into_response();
    }
    if let Err(s) = ensure_parent_dirs(target).await {
        return s.into_response();
    }

    let Ok(mut file) = tokio::fs::File::create(target).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let mut stream = req.into_body().into_data_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(bytes) = chunk else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        if file.write_all(&bytes).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if file.flush().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    StatusCode::CREATED.into_response()
}

enum PatchMode {
    Append,
    Offset(u64),
}

fn parse_patch_mode(headers: &HeaderMap) -> Result<PatchMode, StatusCode> {
    if let Some(val) = headers.get("X-Update-Range").and_then(|v| v.to_str().ok()) {
        let trimmed = val.trim();
        if trimmed.eq_ignore_ascii_case("append") {
            return Ok(PatchMode::Append);
        }
        if let Some(rest) = trimmed.strip_prefix("bytes=")
            && let Some((start_s, _)) = rest.split_once('-')
            && let Ok(offset) = start_s.parse::<u64>()
        {
            return Ok(PatchMode::Offset(offset));
        }
        return Err(StatusCode::BAD_REQUEST);
    }

    if let Some(val) = headers
        .get(header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
    {
        let trimmed = val.trim();
        if let Some(rest) = trimmed.strip_prefix("bytes ")
            && let Some((range_part, _)) = rest.split_once('/')
            && let Some((start_s, _)) = range_part.split_once('-')
            && let Ok(offset) = start_s.parse::<u64>()
        {
            return Ok(PatchMode::Offset(offset));
        }
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(PatchMode::Append)
}

async fn handle_patch(target: &Path, headers: &HeaderMap, req: Request) -> Response {
    if let Ok(meta) = tokio::fs::metadata(target).await
        && meta.is_dir()
    {
        return StatusCode::CONFLICT.into_response();
    }
    let mode = match parse_patch_mode(headers) {
        Ok(m) => m,
        Err(s) => return s.into_response(),
    };
    if let Err(s) = ensure_parent_dirs(target).await {
        return s.into_response();
    }

    let file_res = match mode {
        PatchMode::Append => {
            tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(target)
                .await
        }
        PatchMode::Offset(offset) => {
            let f = tokio::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(target)
                .await;
            match f {
                Ok(mut file) => {
                    if file.seek(SeekFrom::Start(offset)).await.is_err() {
                        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                    }
                    Ok(file)
                }
                Err(e) => Err(e),
            }
        }
    };

    let Ok(mut file) = file_res else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let mut stream = req.into_body().into_data_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(bytes) = chunk else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        if file.write_all(&bytes).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if file.flush().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let size = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    Response::builder()
        .status(StatusCode::NO_CONTENT)
        .header("X-Uploaded-Size", size.to_string())
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::NO_CONTENT.into_response())
}

async fn read_json_body<T: serde::de::DeserializeOwned>(req: Request) -> Result<T, StatusCode> {
    let bytes = axum::body::to_bytes(req.into_body(), 4 * 1024 * 1024)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    serde_json::from_slice(&bytes).map_err(|_| StatusCode::BAD_REQUEST)
}

async fn handle_post(
    state: &AppContext,
    target: &Path,
    query: &HashMap<String, String>,
    req: Request,
) -> Response {
    if query.contains_key("zip") {
        let Ok(body) = read_json_body::<ZipSelectedRequest>(req).await else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        if body.paths.is_empty() {
            return StatusCode::BAD_REQUEST.into_response();
        }
        return zip::stream_selected_zip(
            state.files.root.clone(),
            target.to_path_buf(),
            body.paths,
            state.files.hidden.clone(),
            String::from("selected.zip"),
        );
    }

    match query.get("action").map(String::as_str) {
        Some("mkdir") => {
            let dir_path = if let Ok(body) = read_json_body::<MkdirRequest>(req).await
                && let Some(name) = body.name
                && !name.is_empty()
            {
                if name.contains('/') || name.contains('\\') || name == ".." {
                    return StatusCode::BAD_REQUEST.into_response();
                }
                target.join(name)
            } else {
                target.to_path_buf()
            };
            match tokio::fs::create_dir_all(&dir_path).await {
                Ok(()) => StatusCode::CREATED.into_response(),
                Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            }
        }
        Some("move") | Some("copy") => {
            let is_move = query.get("action").map(String::as_str) == Some("move");
            let Ok(body) = read_json_body::<MoveCopyRequest>(req).await else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            let dst = match resolve_safe_path(&state.files.root, &body.destination) {
                Ok(p) => p,
                Err(s) => return s.into_response(),
            };
            perform_move_or_copy(target, &dst, is_move, body.overwrite).await
        }
        Some("delete-batch") => {
            let Ok(body) = read_json_body::<DeleteBatchRequest>(req).await else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            let c_root = canonical_root(&state.files.root);
            let mut deleted = 0_usize;
            for rel in body.paths {
                let Ok(p) = resolve_safe_path(&state.files.root, &rel) else {
                    continue;
                };
                if p == c_root {
                    continue;
                }
                if remove_path(&p).await.is_ok() {
                    deleted += 1;
                }
            }
            (
                StatusCode::OK,
                Json(serde_json::json!({ "deleted": deleted })),
            )
                .into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn remove_path(target: &Path) -> Result<(), StatusCode> {
    let Ok(meta) = tokio::fs::symlink_metadata(target).await else {
        return Err(StatusCode::NOT_FOUND);
    };
    let res = if meta.is_dir() {
        tokio::fs::remove_dir_all(target).await
    } else {
        tokio::fs::remove_file(target).await
    };
    res.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn handle_delete(root: &Path, target: &Path) -> Response {
    if canonical_root(root) == target {
        return StatusCode::FORBIDDEN.into_response();
    }
    match remove_path(target).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(s) => s.into_response(),
    }
}

fn copy_dir_recursive_sync(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive_sync(&entry.path(), &dst_path)?;
        } else {
            std::fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

async fn perform_move_or_copy(src: &Path, dst: &Path, is_move: bool, overwrite: bool) -> Response {
    if !src.exists() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if src == dst {
        return StatusCode::NO_CONTENT.into_response();
    }
    let dst_exists = dst.exists() || dst.symlink_metadata().is_ok();
    if dst_exists {
        if !overwrite {
            return StatusCode::PRECONDITION_FAILED.into_response();
        }
        if remove_path(dst).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if let Err(s) = ensure_parent_dirs(dst).await {
        return s.into_response();
    }

    let src_buf = src.to_path_buf();
    let dst_buf = dst.to_path_buf();
    let ok = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        if is_move {
            if std::fs::rename(&src_buf, &dst_buf).is_ok() {
                return Ok(());
            }
            if src_buf.is_dir() {
                copy_dir_recursive_sync(&src_buf, &dst_buf)?;
                std::fs::remove_dir_all(&src_buf)?;
            } else {
                std::fs::copy(&src_buf, &dst_buf)?;
                std::fs::remove_file(&src_buf)?;
            }
        } else if src_buf.is_dir() {
            copy_dir_recursive_sync(&src_buf, &dst_buf)?;
        } else {
            std::fs::copy(&src_buf, &dst_buf)?;
        }
        Ok(())
    })
    .await;

    match ok {
        Ok(Ok(())) => {
            if dst_exists {
                StatusCode::NO_CONTENT.into_response()
            } else {
                StatusCode::CREATED.into_response()
            }
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn handle_options(readonly: bool) -> Response {
    let allow = if readonly {
        "OPTIONS, GET, HEAD, PROPFIND"
    } else {
        "OPTIONS, GET, HEAD, PUT, PATCH, POST, DELETE, PROPFIND, MKCOL, MOVE, COPY, PROPPATCH, LOCK, UNLOCK"
    };
    Response::builder()
        .status(StatusCode::OK)
        .header("DAV", "1, 2")
        .header("MS-Author-Via", "DAV")
        .header(header::ALLOW, allow)
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::OK.into_response())
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn encode_href(prefix: &str, rel: &str, is_dir: bool) -> String {
    let mut href = String::from(prefix);
    if !rel.is_empty() {
        for seg in rel.split('/') {
            if !seg.is_empty() {
                href.push('/');
                href.push_str(&utf8_percent_encode(seg, HREF_ENCODE_SET).to_string());
            }
        }
    }
    if is_dir && !href.ends_with('/') {
        href.push('/');
    }
    href
}

fn propfind_response_xml(href: &str, name: &str, meta: &std::fs::Metadata) -> String {
    let is_dir = meta.is_dir();
    let modified = meta.modified().unwrap_or(UNIX_EPOCH);
    let dur = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    let last_mod = httpdate::fmt_http_date(modified);
    let etag = format!(
        "\"{}-{}-{}\"",
        meta.len(),
        dur.as_secs(),
        dur.subsec_nanos()
    );
    let resource_type = if is_dir {
        "<D:resourcetype><D:collection/></D:resourcetype>"
    } else {
        "<D:resourcetype/>"
    };
    let size_prop = if is_dir {
        String::new()
    } else {
        format!("<D:getcontentlength>{}</D:getcontentlength>", meta.len())
    };
    let mime_prop = if is_dir {
        String::new()
    } else {
        let mime = mime_guess::from_path(name).first_or_octet_stream();
        format!(
            "<D:getcontenttype>{}</D:getcontenttype>",
            escape_xml(mime.essence_str())
        )
    };

    format!(
        "<D:response>\
         <D:href>{}</D:href>\
         <D:propstat>\
         <D:prop>\
         <D:displayname>{}</D:displayname>\
         <D:getlastmodified>{}</D:getlastmodified>\
         <D:getetag>{}</D:getetag>\
         {}{}{}\
         </D:prop>\
         <D:status>HTTP/1.1 200 OK</D:status>\
         </D:propstat>\
         </D:response>",
        escape_xml(href),
        escape_xml(name),
        escape_xml(&last_mod),
        escape_xml(&etag),
        size_prop,
        mime_prop,
        resource_type,
    )
}

async fn handle_propfind(
    state: &AppContext,
    target: &Path,
    rel_clean: &str,
    prefix: &str,
    headers: &HeaderMap,
) -> Response {
    let depth = headers
        .get("Depth")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("1");
    if depth != "0" && depth != "1" {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let Ok(meta) = tokio::fs::metadata(target).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let root = canonical_root(&state.files.root);
    let hidden = state.files.hidden.clone();
    let target_buf = target.to_path_buf();
    let rel_owned = rel_clean.to_owned();
    let prefix_owned = prefix.to_owned();
    let include_children = depth == "1" && meta.is_dir();

    let xml = tokio::task::spawn_blocking(move || {
        let mut responses = String::new();
        let self_name = if rel_owned.is_empty() {
            String::from("/")
        } else {
            target_buf
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| rel_owned.clone())
        };
        let self_href = encode_href(&prefix_owned, &rel_owned, meta.is_dir());
        responses.push_str(&propfind_response_xml(&self_href, &self_name, &meta));

        if include_children && let Ok(rd) = std::fs::read_dir(&target_buf) {
            for item in rd.flatten() {
                let name = item.file_name().to_string_lossy().into_owned();
                if is_hidden(&name, &hidden) {
                    continue;
                }
                let p = item.path();
                let Ok(child_meta) = std::fs::metadata(&p) else {
                    continue;
                };
                if let Ok(resolved) = std::fs::canonicalize(&p)
                    && !resolved.starts_with(&root)
                {
                    continue;
                }
                let child_rel = if rel_owned.is_empty() {
                    name.clone()
                } else {
                    format!("{rel_owned}/{name}")
                };
                let child_href = encode_href(&prefix_owned, &child_rel, child_meta.is_dir());
                responses.push_str(&propfind_response_xml(&child_href, &name, &child_meta));
            }
        }

        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
             <D:multistatus xmlns:D=\"DAV:\">{responses}</D:multistatus>"
        )
    })
    .await;

    match xml {
        Ok(body) => Response::builder()
            .status(StatusCode::MULTI_STATUS)
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .body(Body::from(body))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn handle_mkcol(target: &Path) -> Response {
    if target.exists() || target.symlink_metadata().is_ok() {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let Some(parent) = target.parent() else {
        return StatusCode::CONFLICT.into_response();
    };
    if !parent.is_dir() {
        return StatusCode::CONFLICT.into_response();
    }
    match tokio::fs::create_dir(target).await {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn extract_destination_rel(dest_hdr: &str) -> Result<String, StatusCode> {
    let path_part = if let Some(rest) = dest_hdr
        .strip_prefix("http://")
        .or_else(|| dest_hdr.strip_prefix("https://"))
    {
        match rest.find('/') {
            Some(idx) => &rest[idx..],
            None => "/",
        }
    } else {
        dest_hdr
    };
    let path_only = path_part.split('?').next().unwrap_or(path_part);
    if let Some(rel) = path_only.strip_prefix("/api/files") {
        Ok(rel.trim_start_matches('/').to_owned())
    } else if let Some(rel) = path_only.strip_prefix("/files") {
        Ok(rel.trim_start_matches('/').to_owned())
    } else {
        Err(StatusCode::BAD_GATEWAY)
    }
}

async fn handle_webdav_move_copy(
    root: &Path,
    src: &Path,
    headers: &HeaderMap,
    is_move: bool,
) -> Response {
    let Some(dest_hdr) = headers.get("Destination").and_then(|v| v.to_str().ok()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let dst_rel = match extract_destination_rel(dest_hdr) {
        Ok(r) => r,
        Err(s) => return s.into_response(),
    };
    let dst = match resolve_safe_path(root, &dst_rel) {
        Ok(p) => p,
        Err(s) => return s.into_response(),
    };
    let overwrite = headers
        .get("Overwrite")
        .and_then(|v| v.to_str().ok())
        .map(|v| !v.trim().eq_ignore_ascii_case("F"))
        .unwrap_or(true);
    perform_move_or_copy(src, &dst, is_move, overwrite).await
}

fn handle_lock(uri_path: &str) -> Response {
    let token = format!("opaquelocktoken:{}", rand::random::<u64>());
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <D:prop xmlns:D=\"DAV:\"><D:lockdiscovery><D:activelock>\
         <D:locktype><D:write/></D:locktype>\
         <D:lockscope><D:exclusive/></D:lockscope>\
         <D:depth>infinity</D:depth>\
         <D:timeout>Second-3600</D:timeout>\
         <D:locktoken><D:href>{token}</D:href></D:locktoken>\
         <D:lockroot><D:href>{}</D:href></D:lockroot>\
         </D:activelock></D:lockdiscovery></D:prop>",
        escape_xml(uri_path)
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header("Lock-Token", format!("<{token}>"))
        .body(Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn handle_proppatch(uri_path: &str) -> Response {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <D:multistatus xmlns:D=\"DAV:\"><D:response>\
         <D:href>{}</D:href>\
         <D:propstat><D:prop/><D:status>HTTP/1.1 200 OK</D:status></D:propstat>\
         </D:response></D:multistatus>",
        escape_xml(uri_path)
    );
    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use axum::http::Method as HttpMethod;
    use clap_verbosity_flag::Verbosity;
    use tokio::net::TcpListener;

    use super::*;
    use crate::cli::Args;
    use crate::server::auth::AuthState;
    use crate::server::session::SessionManager;

    struct TestEnv {
        root: PathBuf,
        base_url: String,
    }

    impl Drop for TestEnv {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); }
    }

    async fn spawn_test_server(
        readonly: bool,
        no_files: bool,
        auth: Option<String>,
        hidden: Vec<String>,
    ) -> TestEnv {
        let root = std::env::temp_dir().join(format!(
            "ttyw_files_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();

        let args = Args {
            verbose: Verbosity::new(0, 0),
            host: "127.0.0.1".into(),
            port: 0,
            working_directory: root.clone(),
            ephemeral: true,
            session_ttl: 0,
            max_sessions: 4,
            scrollback_bytes: 64 * 1024,
            auth,
            no_qr: true,
            qr_host: None,
            files_dir: Some(root.clone()),
            files_readonly: readonly,
            no_files,
            files_hidden: hidden,
            cmd: vec!["/bin/sh".into()],
        };
        let auth_state = AuthState::from_cli(args.auth.as_deref()).unwrap();
        let sessions = SessionManager::new(&args);
        let files = FilesConfig::from_args(&args);
        let state = Arc::new(AppContext {
            args,
            auth: auth_state,
            sessions,
            files,
        });

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = crate::server::app(state);
        tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });

        TestEnv {
            root,
            base_url: format!("http://{addr}"),
        }
    }

    async fn http_req(
        method: HttpMethod,
        url: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let parsed: axum::http::Uri = url.parse().unwrap();
        let host = parsed.host().unwrap();
        let port = parsed.port_u16().unwrap();
        let path_and_q = parsed.path_and_query().map(|pq| pq.as_str()).unwrap_or("/");

        let mut stream = tokio::net::TcpStream::connect((host, port)).await.unwrap();
        let mut req_raw = format!(
            "{method} {path_and_q} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        for (k, v) in headers {
            req_raw.push_str(&format!("{k}: {v}\r\n"));
        }
        req_raw.push_str("\r\n");
        stream.write_all(req_raw.as_bytes()).await.unwrap();
        if !body.is_empty() {
            stream.write_all(&body).await.unwrap();
        }
        stream.flush().await.unwrap();

        let mut resp_buf = Vec::new();
        stream.read_to_end(&mut resp_buf).await.unwrap();

        let hdr_end = resp_buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("valid HTTP response");
        let hdr_str = std::str::from_utf8(&resp_buf[..hdr_end]).unwrap();
        let mut lines = hdr_str.split("\r\n");
        let status_line = lines.next().unwrap();
        let status_code: u16 = status_line
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let status = StatusCode::from_u16(status_code).unwrap();

        let mut res_headers = HeaderMap::new();
        let mut is_chunked = false;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let k_trim = k.trim();
                let v_trim = v.trim();
                if k_trim.eq_ignore_ascii_case("transfer-encoding")
                    && v_trim.to_ascii_lowercase().contains("chunked")
                {
                    is_chunked = true;
                }
                if let (Ok(hn), Ok(hv)) = (
                    axum::http::HeaderName::from_bytes(k_trim.as_bytes()),
                    HeaderValue::from_str(v_trim),
                ) {
                    res_headers.append(hn, hv);
                }
            }
        }

        let raw_body = &resp_buf[hdr_end + 4..];
        let body_bytes = if is_chunked {
            decode_chunked(raw_body)
        } else {
            raw_body.to_vec()
        };
        (status, res_headers, body_bytes)
    }

    fn decode_chunked(mut data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        while let Some(pos) = data.windows(2).position(|w| w == b"\r\n") {
            let size_str = std::str::from_utf8(&data[..pos]).unwrap().trim();
            let size = usize::from_str_radix(size_str.split(';').next().unwrap(), 16).unwrap_or(0);
            data = &data[pos + 2..];
            if size == 0 {
                break;
            }
            let take = size.min(data.len());
            out.extend_from_slice(&data[..take]);
            data = &data[take..];
            if data.starts_with(b"\r\n") {
                data = &data[2..];
            }
        }
        out
    }

    #[tokio::test]
    async fn crud_range_etag_hash_search_zip_and_patch() {
        let env = spawn_test_server(false, false, None, vec!["*.secret".into()]).await;
        std::fs::write(env.root.join("alpha.txt"), b"0123456789abcdef").unwrap();
        std::fs::write(env.root.join("ignore.secret"), b"nope").unwrap();

        // 1. Directory listing hides *.secret
        let (st, _, body) = http_req(
            HttpMethod::GET,
            &format!("{}/api/files", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let entries = json["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["name"], "alpha.txt");

        // 2. Range request
        let (st, hdrs, body) = http_req(
            HttpMethod::GET,
            &format!("{}/files/alpha.txt", env.base_url),
            &[("Range", "bytes=2-5")],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::PARTIAL_CONTENT);
        assert_eq!(body, b"2345");
        assert_eq!(hdrs.get("Content-Range").unwrap(), "bytes 2-5/16");

        // Invalid range -> 416
        let (st, _, _) = http_req(
            HttpMethod::GET,
            &format!("{}/files/alpha.txt", env.base_url),
            &[("Range", "bytes=999-1000")],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::RANGE_NOT_SATISFIABLE);

        // 3. ETag -> 304 Not Modified
        let etag = hdrs.get("ETag").unwrap().to_str().unwrap().to_owned();
        let (st, _, _) = http_req(
            HttpMethod::GET,
            &format!("{}/files/alpha.txt", env.base_url),
            &[("If-None-Match", &etag)],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::NOT_MODIFIED);

        // 4. ?hash
        let (st, _, body) = http_req(
            HttpMethod::GET,
            &format!("{}/files/alpha.txt?hash", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(body.len(), 64);

        // 5. PUT + PATCH resumable upload
        let (st, _, _) = http_req(
            HttpMethod::PUT,
            &format!("{}/files/sub/upload.bin", env.base_url),
            &[],
            b"hello ".to_vec(),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);

        let (st, hdrs, _) = http_req(
            HttpMethod::PATCH,
            &format!("{}/files/sub/upload.bin", env.base_url),
            &[("X-Update-Range", "bytes=6-")],
            b"world!".to_vec(),
        )
        .await;
        assert_eq!(st, StatusCode::NO_CONTENT);
        assert_eq!(hdrs.get("X-Uploaded-Size").unwrap(), "12");
        assert_eq!(
            std::fs::read(env.root.join("sub/upload.bin")).unwrap(),
            b"hello world!"
        );

        // 6. ?q= search
        let (st, _, body) = http_req(
            HttpMethod::GET,
            &format!("{}/api/files?q=upload", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let search_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(search_json["entries"].as_array().unwrap().len(), 1);

        // 7. ?zip and POST ?zip
        let (st, hdrs, body) = http_req(
            HttpMethod::GET,
            &format!("{}/files?zip", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(hdrs.get("Content-Type").unwrap(), "application/zip");
        assert!(body.starts_with(b"PK\x03\x04"));

        let (st, _, body) = http_req(
            HttpMethod::POST,
            &format!("{}/api/files?zip", env.base_url),
            &[("Content-Type", "application/json")],
            br#"{"paths":["alpha.txt"]}"#.to_vec(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(body.starts_with(b"PK\x03\x04"));

        // 8. DELETE
        let (st, _, _) = http_req(
            HttpMethod::DELETE,
            &format!("{}/files/sub/upload.bin", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::NO_CONTENT);
        assert!(!env.root.join("sub/upload.bin").exists());
    }

    #[tokio::test]
    async fn webdav_methods_work() {
        let env = spawn_test_server(false, false, None, vec![]).await;
        std::fs::write(env.root.join("doc.txt"), b"dav").unwrap();

        let (st, hdrs, _) = http_req(
            HttpMethod::OPTIONS,
            &format!("{}/files/", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(hdrs.get("DAV").is_some());

        let mkcol = HttpMethod::from_bytes(b"MKCOL").unwrap();
        let (st, _, _) = http_req(
            mkcol,
            &format!("{}/files/davdir", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);

        let copy = HttpMethod::from_bytes(b"COPY").unwrap();
        let (st, _, _) = http_req(
            copy,
            &format!("{}/files/doc.txt", env.base_url),
            &[(
                "Destination",
                &format!("{}/files/davdir/doc2.txt", env.base_url),
            )],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        assert_eq!(
            std::fs::read(env.root.join("davdir/doc2.txt")).unwrap(),
            b"dav"
        );

        let move_m = HttpMethod::from_bytes(b"MOVE").unwrap();
        let (st, _, _) = http_req(
            move_m,
            &format!("{}/files/davdir/doc2.txt", env.base_url),
            &[("Destination", "/files/davdir/doc3.txt")],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        assert!(!env.root.join("davdir/doc2.txt").exists());
        assert!(env.root.join("davdir/doc3.txt").exists());

        let propfind = HttpMethod::from_bytes(b"PROPFIND").unwrap();
        let (st, _, body) = http_req(
            propfind,
            &format!("{}/files/davdir", env.base_url),
            &[("Depth", "1")],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::MULTI_STATUS);
        let xml = String::from_utf8(body).unwrap();
        assert!(xml.contains("<D:multistatus"));
        assert!(xml.contains("doc3.txt"));

        let lock = HttpMethod::from_bytes(b"LOCK").unwrap();
        let (st, hdrs, _) = http_req(
            lock,
            &format!("{}/files/davdir/doc3.txt", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(hdrs.get("Lock-Token").is_some());
    }

    #[tokio::test]
    async fn security_readonly_disabled_and_auth() {
        // Traversal & symlink escape
        let env = spawn_test_server(false, false, None, vec![]).await;
        let (st, _, _) = http_req(
            HttpMethod::GET,
            &format!("{}/files/../etc/passwd", env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        #[cfg(unix)]
        {
            let outside = std::env::temp_dir().join("ttyw_outside_secret.txt");
            std::fs::write(&outside, b"outside").unwrap();
            let link = env.root.join("escape.txt");
            let _ = std::os::unix::fs::symlink(&outside, &link);
            let (st, _, _) = http_req(
                HttpMethod::GET,
                &format!("{}/files/escape.txt", env.base_url),
                &[],
                vec![],
            )
            .await;
            assert_eq!(st, StatusCode::FORBIDDEN);
            let _ = std::fs::remove_file(&outside);
        }

        // Readonly blocks writes
        let ro_env = spawn_test_server(true, false, None, vec![]).await;
        let (st, _, _) = http_req(
            HttpMethod::PUT,
            &format!("{}/files/nope.txt", ro_env.base_url),
            &[],
            b"x".to_vec(),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        // Disabled returns 404
        let off_env = spawn_test_server(false, true, None, vec![]).await;
        let (st, _, _) = http_req(
            HttpMethod::GET,
            &format!("{}/api/files", off_env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);

        // Auth enforces 401 and allows Bearer
        let auth_env =
            spawn_test_server(false, false, Some("token:secret123".into()), vec![]).await;
        let (st, hdrs, _) = http_req(
            HttpMethod::GET,
            &format!("{}/api/files", auth_env.base_url),
            &[],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        assert!(hdrs.get("WWW-Authenticate").is_some());

        let (st, _, _) = http_req(
            HttpMethod::GET,
            &format!("{}/api/files", auth_env.base_url),
            &[("Authorization", "Bearer secret123")],
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }
}
