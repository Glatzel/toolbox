use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use clap_verbosity_flag::InfoLevel;
use clerk::tracing_subscriber::layer::SubscriberExt;
use clerk::tracing_subscriber::util::SubscriberInitExt;
use clerk::tracing_subscriber::{EnvFilter, Layer};
use dirs::home_dir;
use mischief::WrapErr;

#[derive(Debug, Parser)]
#[command(author = "Glatzel", version, long_about = None, styles = clap_style::styles())]
pub struct Args {
    #[command(flatten)]
    pub verbose: clap_verbosity_flag::Verbosity<InfoLevel>,

    #[arg(long, short = 'H', default_value = "0.0.0.0")]
    pub host: String,

    #[arg(long, short, default_value_t = 7681)]
    pub port: u16,

    #[arg(long, short, default_value_os_t = home_dir().unwrap_or_default())]
    pub working_directory: PathBuf,

    /// Disable persistent sessions (kill PTY when WebSocket disconnects)
    #[arg(long, default_value_t = false)]
    pub ephemeral: bool,

    /// Idle timeout in seconds before a detached session is reaped (0 = keep
    /// until exit)
    #[arg(long, default_value_t = 0)]
    pub session_ttl: u64,

    /// Maximum concurrent persistent sessions
    #[arg(long, default_value_t = 16)]
    pub max_sessions: usize,

    /// Per-session replay buffer size in bytes
    #[arg(long, default_value_t = 2 * 1024 * 1024)]
    pub scrollback_bytes: usize,

    /// Intranet authentication: "auto", "token:<secret>", or "<user>:<pass>"
    #[arg(long)]
    pub auth: Option<String>,

    /// Do not print the startup QR code to the terminal
    #[arg(long, default_value_t = false)]
    pub no_qr: bool,

    /// Override the host/IP encoded in the startup and hand-off QR codes
    #[arg(long)]
    pub qr_host: Option<String>,

    /// Root directory for the integrated file server (defaults to
    /// --working-directory)
    #[arg(long)]
    pub files_dir: Option<PathBuf>,

    /// Serve files in read-only mode (disable upload, edit, delete, rename,
    /// WebDAV writes)
    #[arg(long, default_value_t = false)]
    pub files_readonly: bool,

    /// Disable the integrated file server completely
    #[arg(long, default_value_t = false)]
    pub no_files: bool,

    /// Comma-separated file/directory name patterns to hide in the file server
    #[arg(long, value_delimiter = ',')]
    pub files_hidden: Vec<String>,

    /// Command and optional arguments to run inside the PTY
    #[arg(trailing_var_arg = true)]
    pub cmd: Vec<String>,
}

impl Args {
    /// Resolve the root directory for the integrated file server.
    pub fn resolved_files_dir(&self) -> PathBuf {
        self.files_dir
            .clone()
            .unwrap_or_else(|| self.working_directory.clone())
    }

    /// Resolve the executable and argument list for the PTY child process.
    pub fn resolved_cmd(&self) -> (String, Vec<String>) {
        if let Some((program, rest)) = self.cmd.split_first() {
            (program.clone(), rest.to_vec())
        } else {
            #[cfg(target_os = "windows")]
            let default_shell = String::from("pwsh");
            #[cfg(target_os = "macos")]
            let default_shell = String::from("sh");
            #[cfg(target_os = "linux")]
            let default_shell = String::from("bash");
            #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
            let default_shell = String::from("sh");
            (default_shell, Vec::new())
        }
    }
}

pub async fn main() -> mischief::Result<()> {
    let args = Args::parse();
    clerk::tracing_subscriber::registry()
        .with(
            clerk::terminal_layer(true).with_filter(
                EnvFilter::builder()
                    .with_default_directive(
                        format!("{}={}", env!("CARGO_PKG_NAME"), args.verbose.filter()).parse()?,
                    )
                    .from_env_lossy(),
            ),
        )
        .init();

    let auth = crate::server::auth::AuthState::from_cli(args.auth.as_deref())
        .wrap_err("Invalid --auth configuration")?;
    let sessions = crate::server::session::SessionManager::new(&args);
    let files = crate::server::files::FilesConfig::from_args(&args);
    let state = Arc::new(crate::server::AppContext {
        args,
        auth,
        sessions,
        files,
    });
    crate::server::start_server(state)
        .await
        .wrap_err("Failed to start server")?;
    Ok(())
}
