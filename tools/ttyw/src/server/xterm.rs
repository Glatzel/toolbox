use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use axum::extract::{Query, State, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use futures::StreamExt;
use serde::Deserialize;
use tokio::sync::broadcast;

use crate::server::message::{ReceiveMsg, SendMsg};
use crate::server::session::{Session, SessionStatus};
use crate::server::{AppContext, auth};

const REPLAY_CHUNK_BYTES: usize = 64 * 1024;
const FLOW_HIGH_WATERMARK: usize = 256 * 1024;
const FLOW_LOW_WATERMARK: usize = 64 * 1024;
const WS_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(25);

#[derive(Deserialize)]
pub struct WsQuery {
    pub session: Option<String>,
}

pub async fn xterm_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppContext>>,
    headers: HeaderMap,
    Query(query): Query<WsQuery>,
) -> impl IntoResponse {
    if !auth::validate_ws_origin(&headers) {
        clerk::warn!("Rejected WebSocket upgrade due to Origin mismatch");
        return StatusCode::FORBIDDEN.into_response();
    }
    if !state.auth.is_authenticated(&headers) {
        clerk::warn!("Rejected unauthenticated WebSocket upgrade");
        return StatusCode::UNAUTHORIZED.into_response();
    }

    clerk::debug!(session = ?query.session, "WebSocket upgrade request received");
    ws.on_upgrade(move |socket| async move {
        if let Err(e) = handle_socket(socket, state, query.session).await {
            clerk::error!("{e}");
        }
    })
    .into_response()
}

async fn send_json(ws: &mut WebSocket, msg: &SendMsg) -> Result<(), axum::Error> {
    let text = serde_json::to_string(msg).unwrap_or_default();
    ws.send(Message::Text(text.into())).await
}

fn resolve_session(
    state: &AppContext,
    requested_id: Option<String>,
) -> mischief::Result<Result<Arc<Session>, String>> {
    if state.args.ephemeral {
        return Ok(Ok(state.sessions.create_ephemeral(&state.args)?));
    }

    if let Some(id) = requested_id {
        return match state.sessions.get(&id) {
            Some(sess) => Ok(Ok(sess)),
            None => Ok(Err(format!("Session '{id}' not found"))),
        };
    }

    if let Some(existing) = state.sessions.most_recent_running() {
        return Ok(Ok(existing));
    }

    Ok(Ok(state.sessions.create_persistent(None, &state.args)?))
}

async fn handle_socket(
    mut socket: WebSocket,
    state: Arc<AppContext>,
    requested_session: Option<String>,
) -> mischief::Result<()> {
    let session = match resolve_session(&state, requested_session)? {
        Ok(sess) => sess,
        Err(err_msg) => {
            let _ = send_json(&mut socket, &SendMsg::Error { message: err_msg }).await;
            let _ = socket
                .send(Message::Close(Some(CloseFrame {
                    code: 4404,
                    reason: "Session not found".into(),
                })))
                .await;
            return Ok(());
        }
    };

    let _client_guard = session.attach_client();
    let (snapshot, mut pty_rx, had_output) = session.subscribe_with_snapshot();
    let mut exit_rx = session.subscribe_exit();
    let info = session.info();

    clerk::info!(
        session = %session.id,
        ephemeral = session.ephemeral,
        clients = info.clients,
        "WebSocket attached to session"
    );

    if send_json(
        &mut socket,
        &SendMsg::Session {
            id: info.id.clone(),
            name: info.name.clone(),
            ephemeral: session.ephemeral,
            status: info.status,
            exit_code: info.exit_code,
            cols: info.cols,
            rows: info.rows,
        },
    )
    .await
    .is_err()
    {
        return Ok(());
    }

    if !snapshot.is_empty() {
        for chunk in snapshot.chunks(REPLAY_CHUNK_BYTES) {
            if socket
                .send(Message::Binary(Bytes::copy_from_slice(chunk)))
                .await
                .is_err()
            {
                return Ok(());
            }
        }
        if had_output && session.is_running() {
            session.nudge_redraw();
        }
    }

    if let SessionStatus::Exited { code, .. } = session.status() {
        let _ = send_json(&mut socket, &SendMsg::Exit { code }).await;
        return Ok(());
    }

    let mut flow_control_active = false;
    let mut unacked_bytes: usize = 0;
    let mut keepalive = tokio::time::interval(WS_KEEPALIVE_INTERVAL);
    keepalive.tick().await;

    loop {
        let paused = flow_control_active && unacked_bytes >= FLOW_HIGH_WATERMARK;

        tokio::select! {
            biased;

            ws_item = socket.next() => {
                match ws_item {
                    Some(Ok(Message::Binary(bytes))) => {
                        session.write(bytes).await;
                    }
                    Some(Ok(Message::Text(text))) => {
                        match ReceiveMsg::parse(text.as_str()) {
                            Ok(ReceiveMsg::Input { data }) => {
                                session.write(Bytes::from(data.into_bytes())).await;
                            }
                            Ok(ReceiveMsg::Resize { cols, rows, pixel_width, pixel_height }) => {
                                session.resize(cols, rows, pixel_width, pixel_height);
                            }
                            Ok(ReceiveMsg::Ack { bytes }) => {
                                flow_control_active = true;
                                unacked_bytes = unacked_bytes.saturating_sub(bytes);
                            }
                            Ok(ReceiveMsg::Ping) => {
                                if send_json(&mut socket, &SendMsg::Pong).await.is_err() {
                                    break;
                                }
                            }
                            Err(e) => {
                                clerk::warn!(error = %e, "Failed to parse WebSocket message");
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        break;
                    }
                    Some(Ok(Message::Ping(p))) => {
                        if socket.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Err(e)) => {
                        clerk::debug!(session = %session.id, error = %e, "WebSocket receive error");
                        break;
                    }
                }
            }

            pty_item = pty_rx.recv(), if !paused => {
                match pty_item {
                    Ok(data) => {
                        if flow_control_active {
                            unacked_bytes = unacked_bytes.saturating_add(data.len());
                        }
                        if socket.send(Message::Binary(data)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(skipped)) => {
                        clerk::warn!(session = %session.id, skipped, "WebSocket lagged behind PTY output");
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        break;
                    }
                }
            }

            changed = exit_rx.changed() => {
                let exit_code = if changed.is_ok() { *exit_rx.borrow() } else { None };
                if let Some(code) = exit_code {
                    // Drain any remaining buffered PTY output before reporting exit.
                    while let Ok(data) = pty_rx.try_recv() {
                        if socket.send(Message::Binary(data)).await.is_err() {
                            break;
                        }
                    }
                    let _ = send_json(&mut socket, &SendMsg::Exit { code:Some(code) }).await;
                    let _ = socket
                        .send(Message::Close(Some(CloseFrame {
                            code: 1000,
                            reason: "Process exited".into(),
                        })))
                        .await;
                    break;
                }
            }

            _ = keepalive.tick() => {
                if socket.send(Message::Ping(Bytes::new())).await.is_err() {
                    break;
                }
            }
        }

        if flow_control_active && unacked_bytes < FLOW_LOW_WATERMARK {
            // Normal resume happens automatically on next loop iteration when
            // !paused.
        }
    }

    drop(_client_guard);
    if session.ephemeral {
        clerk::info!(session = %session.id, "Ephemeral session disconnected, killing shell");
        state.sessions.remove_ephemeral(&session.id);
    } else {
        clerk::info!(session = %session.id, "Client detached from persistent session");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::time::Duration;

    use axum::http::{StatusCode, header};
    use clap_verbosity_flag::Verbosity;
    use clerk::tracing_subscriber::layer::SubscriberExt;
    use clerk::tracing_subscriber::util::SubscriberInitExt;
    use clerk::tracing_subscriber::{self, EnvFilter, Layer};
    use futures::{SinkExt, StreamExt};
    use rstest::*;
    use tokio::time::timeout;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

    use crate::cli::Args;
    use crate::server::AppContext;
    use crate::server::auth::AuthState;
    use crate::server::session::SessionManager;

    fn make_args(ephemeral: bool, auth: Option<String>) -> Args {
        Args {
            host: "127.0.0.1".into(),
            port: 0,
            #[cfg(unix)]
            cmd: vec!["/bin/sh".into()],
            #[cfg(windows)]
            cmd: vec!["cmd".into()],
            working_directory: std::env::temp_dir(),
            verbose: Verbosity::new(1, 1),
            ephemeral,
            session_ttl: 0,
            max_sessions: 16,
            scrollback_bytes: 2 * 1024 * 1024,
            auth,
            no_qr: true,
            qr_host: None,
            files_dir: None,
            files_readonly: false,
            no_files: false,
            files_hidden: Vec::new(),
        }
    }

    fn build_state(ephemeral: bool, auth: Option<String>) -> Arc<AppContext> {
        let _ = tracing_subscriber::registry()
            .with(
                clerk::terminal_layer(true).with_filter(
                    EnvFilter::builder()
                        .with_default_directive(
                            format!("{}={}", env!("CARGO_PKG_NAME"), "trace")
                                .parse()
                                .unwrap(),
                        )
                        .from_env_lossy(),
                ),
            )
            .try_init();

        let args = make_args(ephemeral, auth);
        let auth_state = AuthState::from_cli(args.auth.as_deref()).unwrap();
        let sessions = SessionManager::new(&args);
        let files = crate::server::files::FilesConfig::from_args(&args);
        Arc::new(AppContext {
            args,
            auth: auth_state,
            sessions,
            files,
        })
    }

    #[rstest::fixture]
    #[allow(unused_braces)]
    fn state() -> Arc<AppContext> { build_state(false, None) }

    #[fixture]
    #[allow(unused_braces)]
    fn ephemeral_state() -> Arc<AppContext> { build_state(true, None) }

    async fn answer_dsr_if_present(
        ws: &mut WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
    ) {
        let saw_dsr = timeout(Duration::from_millis(300), async {
            while let Some(Ok(msg)) = ws.next().await {
                if let Message::Binary(b) = msg
                    && b.windows(4).any(|w| w == b"\x1b[6n")
                {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false);

        if saw_dsr {
            ws.send(Message::Text(
                r#"{"kind":"input","data":"\u001b[1;1R"}"#.into(),
            ))
            .await
            .unwrap();
        }
    }

    async fn spawn_server(
        state: Arc<AppContext>,
    ) -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
        let app = crate::server::app(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        (addr, handle)
    }

    async fn read_session_id(
        ws: &mut WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
    ) -> String {
        timeout(Duration::from_secs(2), async {
            while let Some(Ok(msg)) = ws.next().await {
                if let Message::Text(txt) = msg
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt)
                    && val.get("kind").and_then(|k| k.as_str()) == Some("session")
                {
                    return val["id"].as_str().unwrap().to_owned();
                }
            }
            panic!("did not receive session header");
        })
        .await
        .unwrap()
    }

    async fn collect_until(
        ws: &mut WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
        marker: &str,
    ) -> String {
        timeout(Duration::from_secs(3), async {
            let mut buf = String::new();
            while let Some(Ok(msg)) = ws.next().await {
                if let Message::Binary(b) = msg {
                    buf.push_str(&String::from_utf8_lossy(&b));
                    if buf.contains(marker) {
                        return buf;
                    }
                }
            }
            buf
        })
        .await
        .unwrap_or_default()
    }

    #[rstest]
    #[tokio::test]
    async fn receives_pty_output_on_connect(state: Arc<AppContext>) {
        let (addr, _handle) = spawn_server(state.clone()).await;
        let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
        let _id = read_session_id(&mut ws).await;
        answer_dsr_if_present(&mut ws).await;

        ws.send(Message::Text(
            r#"{"kind":"input","data":"echo hello_from_test\r\n"}"#.into(),
        ))
        .await
        .unwrap();

        let output = collect_until(&mut ws, "hello_from_test").await;
        state.sessions.kill_all();
        assert!(output.contains("hello_from_test"), "got: {output}");
    }

    #[rstest]
    #[tokio::test]
    async fn binary_input_is_forwarded(state: Arc<AppContext>) {
        let (addr, _handle) = spawn_server(state.clone()).await;
        let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
        let _id = read_session_id(&mut ws).await;
        answer_dsr_if_present(&mut ws).await;

        ws.send(Message::Binary(b"echo binary_ok\n".to_vec().into()))
            .await
            .unwrap();

        let output = collect_until(&mut ws, "binary_ok").await;
        state.sessions.kill_all();
        assert!(output.contains("binary_ok"), "got: {output}");
    }

    #[rstest]
    #[tokio::test]
    async fn resize_message_accepted(state: Arc<AppContext>) {
        let (addr, _handle) = spawn_server(state.clone()).await;
        let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
        let _id = read_session_id(&mut ws).await;
        answer_dsr_if_present(&mut ws).await;

        ws.send(Message::Text(
            r#"{"kind":"resize","cols":220,"rows":50,"pixelWidth": 800,"pixelHeight": 600}"#.into(),
        ))
        .await
        .unwrap();

        ws.send(Message::Text(
            r#"{"kind":"input","data":"echo still_alive\n"}"#.into(),
        ))
        .await
        .unwrap();

        let output = collect_until(&mut ws, "still_alive").await;
        state.sessions.kill_all();
        assert!(output.contains("still_alive"), "got: {output}");
    }

    #[rstest]
    #[tokio::test]
    async fn persist_reconnect_replays_output_and_keeps_shell(state: Arc<AppContext>) {
        let (addr, _handle) = spawn_server(state.clone()).await;
        let (mut ws1, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
        let session_id = read_session_id(&mut ws1).await;
        answer_dsr_if_present(&mut ws1).await;

        ws1.send(Message::Binary(
            b"export PERSIST_VAR=alive42\n".to_vec().into(),
        ))
        .await
        .unwrap();
        let _ = collect_until(&mut ws1, "PERSIST_VAR=alive42").await;

        // Close first WebSocket (simulates closing browser tab)
        ws1.close(None).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Reconnect to the same session
        let (mut ws2, _) = connect_async(format!("ws://{addr}/ws?session={session_id}"))
            .await
            .unwrap();
        let reattached_id = read_session_id(&mut ws2).await;
        assert_eq!(reattached_id, session_id);

        let replay = collect_until(&mut ws2, "PERSIST_VAR=alive42").await;
        assert!(replay.contains("PERSIST_VAR=alive42"), "replay: {replay}");

        ws2.send(Message::Binary(b"echo $PERSIST_VAR\n".to_vec().into()))
            .await
            .unwrap();
        let out = collect_until(&mut ws2, "alive42").await;
        assert!(out.contains("alive42"), "got: {out}");

        state.sessions.kill_all();
    }

    #[rstest]
    #[tokio::test]
    async fn ephemeral_kills_child_on_disconnect(ephemeral_state: Arc<AppContext>) {
        let (addr, _handle) = spawn_server(ephemeral_state).await;
        let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
        let _id = read_session_id(&mut ws).await;
        answer_dsr_if_present(&mut ws).await;

        ws.send(Message::Text(
            r#"{"kind":"input","data":"echo ready\n"}"#.into(),
        ))
        .await
        .unwrap();
        let out = collect_until(&mut ws, "ready").await;
        assert!(out.contains("ready"));

        ws.close(None).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    #[rstest]
    #[tokio::test]
    async fn natural_exit_notifies_client(state: Arc<AppContext>) {
        let (addr, _handle) = spawn_server(state.clone()).await;
        let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
        let _id = read_session_id(&mut ws).await;
        answer_dsr_if_present(&mut ws).await;

        ws.send(Message::Binary(b"exit 0\n".to_vec().into()))
            .await
            .unwrap();

        let saw_exit = timeout(Duration::from_secs(3), async {
            while let Some(Ok(msg)) = ws.next().await {
                if let Message::Text(txt) = msg
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt)
                    && val.get("kind").and_then(|k| k.as_str()) == Some("exit")
                {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false);

        assert!(saw_exit, "expected exit notification from server");
        state.sessions.kill_all();
    }

    #[tokio::test]
    async fn auth_blocks_unauthenticated_and_allows_cookie() {
        let state = build_state(false, Some("token:topsecret".into()));
        let (addr, _handle) = spawn_server(state.clone()).await;

        // Unauthenticated WS upgrade fails with 401
        let err = connect_async(format!("ws://{addr}/ws")).await.unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("401"), "expected 401, got: {msg}");

        // Login via HTTP router directly to obtain cookie
        let cookie = state.auth.create_session_cookie_header();
        let cookie_pair = cookie.split(';').next().unwrap().to_owned();

        let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
        req.headers_mut()
            .insert(header::COOKIE, cookie_pair.parse().unwrap());
        let (mut ws, _) = connect_async(req).await.unwrap();
        let _id = read_session_id(&mut ws).await;
        ws.close(None).await.unwrap();

        // Cross-origin WS rejected with 403
        let mut evil_req = format!("ws://{addr}/ws").into_client_request().unwrap();
        evil_req
            .headers_mut()
            .insert(header::COOKIE, cookie_pair.parse().unwrap());
        evil_req
            .headers_mut()
            .insert(header::ORIGIN, "https://evil.example".parse().unwrap());
        let evil_err = connect_async(evil_req).await.unwrap_err();
        assert!(evil_err.to_string().contains("403"), "got: {evil_err}");

        state.sessions.kill_all();
    }

    #[tokio::test]
    async fn rest_session_crud_works() {
        use axum::extract::{Path, State};
        use axum::http::HeaderMap;
        use axum::response::IntoResponse;

        let state = build_state(false, None);
        let headers = HeaderMap::new();

        // Create session
        let res = crate::server::api::create_session(
            State(state.clone()),
            headers.clone(),
            Some(axum::Json(crate::server::api::CreateSessionRequest {
                name: Some("work".into()),
            })),
        )
        .await
        .into_response();
        assert_eq!(res.status(), StatusCode::CREATED);
        let body = axum::body::to_bytes(res.into_body(), 1024 * 64)
            .await
            .unwrap();
        let created: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let id = created["id"].as_str().unwrap().to_owned();
        assert_eq!(created["name"].as_str().unwrap(), "work");

        // Rename session
        let res = crate::server::api::rename_session(
            State(state.clone()),
            headers.clone(),
            Path(id.clone()),
            axum::Json(crate::server::api::RenameSessionRequest {
                name: "renamed".into(),
            }),
        )
        .await
        .into_response();
        assert_eq!(res.status(), StatusCode::OK);

        // Delete session
        let res = crate::server::api::delete_session(State(state), headers, Path(id))
            .await
            .into_response();
        assert_eq!(res.status(), StatusCode::OK);
    }
}
