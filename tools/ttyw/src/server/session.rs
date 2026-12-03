use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, NativePtySystem, PtySize, PtySystem};
use rand::RngCore;
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, watch};

use crate::cli::Args;

const PTY_READ_BUF_SIZE: usize = 32 * 1024;
const BROADCAST_CAP: usize = 256;
const WRITER_CAP: usize = 256;
const EXITED_SESSION_RETENTION_MS: u64 = 10 * 60 * 1000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn generate_session_id() -> String {
    let mut bytes = [0_u8; 6];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[derive(Debug)]
pub struct ReplayBuffer {
    buf: VecDeque<u8>,
    max_bytes: usize,
}

impl ReplayBuffer {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(max_bytes.min(64 * 1024)),
            max_bytes,
        }
    }

    pub fn push(&mut self, data: &[u8]) {
        if self.max_bytes == 0 || data.is_empty() {
            return;
        }
        if data.len() >= self.max_bytes {
            self.buf.clear();
            let tail = &data[data.len() - self.max_bytes..];
            self.buf.extend(tail);
            self.trim_leading_utf8_continuation();
            return;
        }
        let overflow = (self.buf.len() + data.len()).saturating_sub(self.max_bytes);
        if overflow > 0 {
            self.buf.drain(..overflow);
            self.trim_leading_utf8_continuation();
        }
        self.buf.extend(data);
    }

    fn trim_leading_utf8_continuation(&mut self) {
        while let Some(&b) = self.buf.front() {
            if (b & 0b1100_0000) == 0b1000_0000 {
                self.buf.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn snapshot(&self) -> Bytes {
        let (a, b) = self.buf.as_slices();
        let mut out = Vec::with_capacity(a.len() + b.len());
        out.extend_from_slice(a);
        out.extend_from_slice(b);
        Bytes::from(out)
    }

    pub fn is_empty(&self) -> bool { self.buf.is_empty() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Running,
    Exited {
        code: Option<u32>,
        exited_at_ms: u64,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub name: String,
    pub cmd: String,
    pub cwd: String,
    pub status: &'static str,
    pub exit_code: Option<u32>,
    pub clients: usize,
    pub cols: u16,
    pub rows: u16,
    pub created_at: u64,
    pub last_active_at: u64,
}

pub struct Session {
    pub id: String,
    pub ephemeral: bool,
    pub cmd_display: String,
    pub cwd_display: String,
    pub created_at_ms: u64,

    name: RwLock<String>,
    last_active_at_ms: AtomicU64,
    clients: AtomicUsize,
    size: Mutex<PtySize>,

    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    writer_tx: mpsc::Sender<Bytes>,

    replay: Mutex<ReplayBuffer>,
    broadcast_tx: broadcast::Sender<Bytes>,
    status: RwLock<SessionStatus>,
    exit_tx: watch::Sender<Option<u32>>,
}

impl Session {
    pub fn spawn(
        id: String,
        name: String,
        ephemeral: bool,
        args: &Args,
    ) -> mischief::Result<Arc<Self>> {
        let (program, cmd_args) = args.resolved_cmd();
        let cmd_display = if cmd_args.is_empty() {
            program.clone()
        } else {
            format!("{program} {}", cmd_args.join(" "))
        };
        let cwd_display = args.working_directory.display().to_string();

        let pty_system = NativePtySystem::default();
        let initial_size = PtySize::default();
        let pair = pty_system
            .openpty(initial_size)
            .map_err(|e| mischief::mischief!("Failed to open PTY: {e:?}"))?;

        let mut cmd = CommandBuilder::new(&program);
        if !cmd_args.is_empty() {
            cmd.args(&cmd_args);
        }
        cmd.cwd(&args.working_directory);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| mischief::mischief!("Failed to spawn '{program}': {e}"))?;

        // Drop slave immediately so master receives EOF when the child exits.
        drop(pair.slave);

        let killer = child.clone_killer();
        let mut tty_reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| mischief::mischief!("Failed to clone PTY reader: {e:?}"))?;
        let mut tty_writer = pair
            .master
            .take_writer()
            .map_err(|e| mischief::mischief!("Failed to take PTY writer: {e:?}"))?;

        let (writer_tx, mut writer_rx) = mpsc::channel::<Bytes>(WRITER_CAP);
        let (broadcast_tx, _) = broadcast::channel::<Bytes>(BROADCAST_CAP);
        let (exit_tx, _) = watch::channel::<Option<u32>>(None);
        let created = now_ms();

        let session = Arc::new(Self {
            id,
            ephemeral,
            cmd_display,
            cwd_display,
            created_at_ms: created,
            name: RwLock::new(name),
            last_active_at_ms: AtomicU64::new(created),
            clients: AtomicUsize::new(0),
            size: Mutex::new(initial_size),
            master: Mutex::new(pair.master),
            killer: Mutex::new(killer),
            writer_tx,
            replay: Mutex::new(ReplayBuffer::new(if ephemeral {
                0
            } else {
                args.scrollback_bytes
            })),
            broadcast_tx,
            status: RwLock::new(SessionStatus::Running),
            exit_tx,
        });

        // Blocking PTY reader thread
        let reader_session = Arc::clone(&session);
        tokio::task::spawn_blocking(move || {
            let mut buf = [0_u8; PTY_READ_BUF_SIZE];
            clerk::debug!(session = %reader_session.id, "PTY reader thread started");
            loop {
                match tty_reader.read(&mut buf) {
                    Ok(0) => {
                        clerk::debug!(session = %reader_session.id, "PTY reader reached EOF");
                        break;
                    }
                    Ok(n) => {
                        let data = Bytes::copy_from_slice(&buf[..n]);
                        reader_session
                            .last_active_at_ms
                            .store(now_ms(), Ordering::Relaxed);
                        {
                            let mut replay = reader_session
                                .replay
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            replay.push(&data);
                            let _ = reader_session.broadcast_tx.send(data);
                        }
                    }
                    Err(e) => {
                        clerk::debug!(session = %reader_session.id, error = %e, "PTY reader exited");
                        break;
                    }
                }
            }
        });

        // Blocking PTY writer thread
        let writer_session_id = session.id.clone();
        tokio::task::spawn_blocking(move || {
            while let Some(data) = writer_rx.blocking_recv() {
                if let Err(e) = tty_writer
                    .write_all(&data)
                    .and_then(|()| tty_writer.flush())
                {
                    clerk::debug!(session = %writer_session_id, error = %e, "PTY writer failed");
                    break;
                }
            }
        });

        // Blocking child waiter thread (prevents zombies)
        let waiter_session = Arc::clone(&session);
        tokio::task::spawn_blocking(move || {
            let code = match child.wait() {
                Ok(status) => Some(status.exit_code()),
                Err(e) => {
                    clerk::warn!(session = %waiter_session.id, error = %e, "child.wait() failed");
                    None
                }
            };
            clerk::info!(session = %waiter_session.id, exit_code = ?code, "Shell process exited");
            {
                let mut st = waiter_session
                    .status
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *st = SessionStatus::Exited {
                    code,
                    exited_at_ms: now_ms(),
                }
            };
            let _ = waiter_session.exit_tx.send(code);
        });

        Ok(session)
    }

    pub fn info(&self) -> SessionInfo {
        let name = self
            .name
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let size = *self
            .size
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let st = *self
            .status
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (status, exit_code) = match st {
            SessionStatus::Running => ("running", None),
            SessionStatus::Exited { code, .. } => ("exited", code),
        };
        SessionInfo {
            id: self.id.clone(),
            name,
            cmd: self.cmd_display.clone(),
            cwd: self.cwd_display.clone(),
            status,
            exit_code,
            clients: self.clients.load(Ordering::Relaxed),
            cols: size.cols,
            rows: size.rows,
            created_at: self.created_at_ms,
            last_active_at: self.last_active_at_ms.load(Ordering::Relaxed),
        }
    }

    pub fn set_name(&self, new_name: String) {
        let mut guard = self
            .name
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = new_name;
    }

    pub fn status(&self) -> SessionStatus {
        *self
            .status
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn is_running(&self) -> bool { matches!(self.status(), SessionStatus::Running) }

    pub fn subscribe_exit(&self) -> watch::Receiver<Option<u32>> { self.exit_tx.subscribe() }

    /// Atomically subscribe to live PTY output and capture the replay snapshot.
    pub fn subscribe_with_snapshot(&self) -> (Bytes, broadcast::Receiver<Bytes>, bool) {
        let replay = self
            .replay
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let rx = self.broadcast_tx.subscribe();
        let had_output = !replay.is_empty();
        let snap = replay.snapshot();
        (snap, rx, had_output)
    }

    pub async fn write(&self, data: Bytes) {
        self.last_active_at_ms.store(now_ms(), Ordering::Relaxed);
        if let Err(e) = self.writer_tx.send(data).await {
            clerk::debug!(session = %self.id, error = %e, "PTY writer channel closed");
        }
    }

    pub fn resize(&self, cols: u16, rows: u16, pixel_width: u16, pixel_height: u16) {
        if cols == 0 || rows == 0 {
            return;
        }
        self.last_active_at_ms.store(now_ms(), Ordering::Relaxed);
        let new_size = PtySize {
            rows,
            cols,
            pixel_width,
            pixel_height,
        };
        {
            let mut size_guard = self
                .size
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *size_guard = new_size;
        };
        let master = self
            .master
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(e) = master.resize(new_size) {
            clerk::warn!(session = %self.id, error = %e, "Failed to resize PTY");
        }
    }

    /// Nudge TUIs (vim, htop, etc.) to repaint when reattaching at the same
    /// size.
    pub fn nudge_redraw(&self) {
        let size = *self
            .size
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if size.cols <= 1 || size.rows == 0 || !self.is_running() {
            return;
        }
        let master = self
            .master
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut nudged = size;
        nudged.cols = size.cols - 1;
        let _ = master.resize(nudged);
        let _ = master.resize(size);
    }

    pub fn attach_client(self: &Arc<Self>) -> ClientGuard {
        self.clients.fetch_add(1, Ordering::Relaxed);
        self.last_active_at_ms.store(now_ms(), Ordering::Relaxed);
        ClientGuard {
            session: Arc::clone(self),
        }
    }

    pub fn kill(&self) {
        let mut killer = self
            .killer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(e) = killer.kill() {
            clerk::debug!(session = %self.id, error = %e, "Child kill returned error");
        }
    }
}

pub struct ClientGuard {
    session: Arc<Session>,
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.session.clients.fetch_sub(1, Ordering::Relaxed);
        self.session
            .last_active_at_ms
            .store(now_ms(), Ordering::Relaxed);
    }
}

pub struct SessionManager {
    sessions: RwLock<HashMap<String, Arc<Session>>>,
    ephemeral_sessions: RwLock<HashMap<String, Arc<Session>>>,
    counter: AtomicUsize,
    max_sessions: usize,
    session_ttl_ms: u64,
}

impl SessionManager {
    pub fn new(args: &Args) -> Arc<Self> {
        let manager = Arc::new(Self {
            sessions: RwLock::new(HashMap::new()),
            ephemeral_sessions: RwLock::new(HashMap::new()),
            counter: AtomicUsize::new(1),
            max_sessions: args.max_sessions.max(1),
            session_ttl_ms: args.session_ttl.saturating_mul(1000),
        });
        Self::start_reaper(Arc::clone(&manager));
        manager
    }

    fn start_reaper(manager: Arc<Self>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(30));
            interval.tick().await;
            loop {
                interval.tick().await;
                manager.reap_expired();
            }
        });
    }

    pub fn reap_expired(&self) {
        let now = now_ms();
        let to_kill: Vec<Arc<Session>> = {
            let mut map = self
                .sessions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut expired_ids = Vec::new();
            for (id, sess) in map.iter() {
                if sess.clients.load(Ordering::Relaxed) > 0 {
                    continue;
                }
                match sess.status() {
                    SessionStatus::Exited { exited_at_ms, .. }
                        if now.saturating_sub(exited_at_ms) >= EXITED_SESSION_RETENTION_MS =>
                    {
                        expired_ids.push(id.clone());
                    }
                    SessionStatus::Running if self.session_ttl_ms > 0 => {
                        let idle =
                            now.saturating_sub(sess.last_active_at_ms.load(Ordering::Relaxed));
                        if idle >= self.session_ttl_ms {
                            expired_ids.push(id.clone());
                        }
                    }
                    _ => {}
                }
            }
            expired_ids
                .into_iter()
                .filter_map(|id| map.remove(&id))
                .collect()
        };
        for sess in to_kill {
            clerk::info!(session = %sess.id, "Reaping expired session");
            sess.kill();
        }
    }

    pub fn create_persistent(
        &self,
        name: Option<String>,
        args: &Args,
    ) -> mischief::Result<Arc<Session>> {
        {
            let map = self
                .sessions
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            mischief::ensure!(
                map.len() < self.max_sessions,
                "Maximum number of sessions ({}) reached",
                self.max_sessions
            );
        };
        let id = generate_session_id();
        let seq = self.counter.fetch_add(1, Ordering::Relaxed);
        let session_name = name
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("shell-{seq}"));
        let sess = Session::spawn(id.clone(), session_name, false, args)?;
        let mut map = self
            .sessions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(id, Arc::clone(&sess));
        Ok(sess)
    }

    pub fn create_ephemeral(&self, args: &Args) -> mischief::Result<Arc<Session>> {
        let id = generate_session_id();
        let sess = Session::spawn(id.clone(), String::from("ephemeral"), true, args)?;
        let mut map = self
            .ephemeral_sessions
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(id, Arc::clone(&sess));
        Ok(sess)
    }

    pub fn remove_ephemeral(&self, id: &str) {
        let sess = {
            let mut map = self
                .ephemeral_sessions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.remove(id)
        };
        if let Some(s) = sess {
            s.kill();
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<Session>> {
        let map = self
            .sessions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(id).cloned()
    }

    pub fn most_recent_running(&self) -> Option<Arc<Session>> {
        let map = self
            .sessions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.values()
            .filter(|s| s.is_running())
            .max_by_key(|s| s.last_active_at_ms.load(Ordering::Relaxed))
            .cloned()
    }

    pub fn list(&self) -> Vec<SessionInfo> {
        let map = self
            .sessions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut items: Vec<SessionInfo> = map.values().map(|s| s.info()).collect();
        items.sort_by_key(|a| std::cmp::Reverse(a.last_active_at));
        items
    }

    pub fn rename(&self, id: &str, name: String) -> Option<SessionInfo> {
        let trimmed = name.trim().to_owned();
        if trimmed.is_empty() {
            return None;
        }
        let map = self
            .sessions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let sess = map.get(id)?;
        sess.set_name(trimmed);
        Some(sess.info())
    }

    pub fn kill_and_remove(&self, id: &str) -> bool {
        let sess = {
            let mut map = self
                .sessions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.remove(id)
        };
        if let Some(s) = sess {
            s.kill();
            true
        } else {
            false
        }
    }

    pub fn kill_all(&self) {
        let all: Vec<Arc<Session>> = {
            let mut p = self
                .sessions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut e = self
                .ephemeral_sessions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut out: Vec<Arc<Session>> = p.drain().map(|(_, v)| v).collect();
            out.extend(e.drain().map(|(_, v)| v));
            out
        };
        for s in all {
            s.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_buffer_respects_cap_and_utf8_boundary() {
        let mut buf = ReplayBuffer::new(5);
        // '€' is 3 bytes: E2 82 AC
        buf.push("ab€cd".as_bytes());
        let snap = buf.snapshot();
        // Should drop 'a','b' and start cleanly at '€' (3 bytes) + 'c','d' -> 5
        // bytes Wait: "ab€cd" = 7 bytes -> last 5 bytes are E2 82 AC 'c' 'd' =
        // "€cd"
        assert_eq!(std::str::from_utf8(&snap).unwrap(), "€cd");

        // Push 1 more byte -> drops E2, trims continuation bytes 82 AC, leaving
        // "cdx"
        buf.push(b"x");
        let snap2 = buf.snapshot();
        assert_eq!(std::str::from_utf8(&snap2).unwrap(), "cdx");
    }

    #[test]
    fn replay_buffer_zero_cap_is_noop() {
        let mut buf = ReplayBuffer::new(0);
        buf.push(b"hello");
        assert!(buf.is_empty());
        assert!(buf.snapshot().is_empty());
    }
}
