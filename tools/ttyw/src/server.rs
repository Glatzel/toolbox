use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{any, get, patch, post};

pub mod api;
pub mod auth;
pub mod files;
#[cfg(not(debug_assertions))]
mod frontend;
pub mod message;
pub mod qr;
pub mod session;
pub mod xterm;
pub mod zip;

pub struct AppContext {
    pub args: crate::cli::Args,
    pub auth: auth::AuthState,
    pub sessions: Arc<session::SessionManager>,
    pub files: files::FilesConfig,
}

pub fn app(shared_state: Arc<AppContext>) -> Router {
    let file_routes = Router::new()
        .route("/files", any(files::files_root_handler))
        .route("/files/", any(files::files_root_handler))
        .route("/files/{*path}", any(files::files_path_handler))
        .route("/api/files", any(files::api_files_root_handler))
        .route("/api/files/", any(files::api_files_root_handler))
        .route("/api/files/{*path}", any(files::api_files_path_handler))
        .layer(DefaultBodyLimit::disable());

    let router = Router::new()
        .route("/ws", get(xterm::xterm_handler))
        .route("/api/auth/status", get(api::auth_status))
        .route("/api/login", post(api::login))
        .route("/api/logout", post(api::logout))
        .route(
            "/api/sessions",
            get(api::list_sessions).post(api::create_session),
        )
        .route(
            "/api/sessions/{id}",
            patch(api::rename_session).delete(api::delete_session),
        )
        .route("/api/qr", get(api::qr_svg))
        .merge(file_routes);

    clerk::debug!("Registered routes: /ws, /api/*");

    #[cfg(not(debug_assertions))]
    let router = {
        clerk::debug!("Registered fallback: embedded frontend static handler");
        router.fallback(frontend::static_handler)
    };

    #[cfg(debug_assertions)]
    clerk::debug!("Skipping embedded frontend (debug build)");

    router.with_state(shared_state)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    clerk::info!("Shutdown signal received, cleaning up sessions");
}

pub async fn start_server(shared_state: Arc<AppContext>) -> mischief::Result<()> {
    let app = app(shared_state.clone());
    let host = shared_state.args.host.clone();
    let port = shared_state.args.port;
    let addr = format!("{host}:{port}");

    clerk::info!(address = %addr, "Binding listener");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .inspect_err(|e| {
            clerk::error!(address = %addr, error = %e, "Failed to bind TCP listener");
        })?;

    #[cfg(debug_assertions)]
    clerk::info!("Frontend: disabled in debug mode (serving from disk via vite)");
    #[cfg(not(debug_assertions))]
    clerk::info!("Frontend: embedded assets enabled");

    qr::print_startup_banner(
        &host,
        shared_state.args.qr_host.as_deref(),
        port,
        &shared_state.auth,
        !shared_state.args.no_qr,
        shared_state.files.enabled,
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .inspect_err(|e| {
        clerk::error!(error = %e, "Server exited with error");
    })?;

    shared_state.sessions.kill_all();
    Ok(())
}
