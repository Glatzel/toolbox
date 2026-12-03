use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::http::{HeaderMap, header};
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use rand::Rng;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

const COOKIE_NAME: &str = "ttyw_session";
const COOKIE_TTL_SECS: u64 = 7 * 24 * 60 * 60;
const RATE_LIMIT_MAX_ATTEMPTS: u32 = 10;
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthMode {
    None,
    Token { secret: String },
    Basic { username: String, password: String },
}

pub struct AuthState {
    mode: AuthMode,
    cookie_key: [u8; 32],
    failures: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl AuthState {
    pub fn from_cli(arg: Option<&str>) -> mischief::Result<Self> {
        let mode = match arg {
            None => AuthMode::None,
            Some("auto") => {
                let mut bytes = [0_u8; 24];
                rand::rng().fill_bytes(&mut bytes);
                AuthMode::Token {
                    secret: hex::encode(bytes),
                }
            }
            Some(s) if s.starts_with("token:") => {
                let secret = &s["token:".len()..];
                mischief::ensure!(!secret.is_empty(), "Auth token must not be empty");
                AuthMode::Token {
                    secret: secret.to_owned(),
                }
            }
            Some(s) => {
                let Some((username, password)) = s.split_once(':') else {
                    mischief::bail!(
                        "Invalid --auth value '{s}'. Expected 'auto', 'token:<secret>', or '<user>:<pass>'"
                    );
                };
                mischief::ensure!(
                    !username.is_empty() && !password.is_empty(),
                    "Username and password in --auth must not be empty"
                );
                AuthMode::Basic {
                    username: username.to_owned(),
                    password: password.to_owned(),
                }
            }
        };

        let mut cookie_key = [0_u8; 32];
        rand::rng().fill_bytes(&mut cookie_key);

        Ok(Self {
            mode,
            cookie_key,
            failures: Mutex::new(HashMap::new()),
        })
    }

    pub const fn mode(&self) -> &AuthMode { &self.mode }

    pub const fn is_required(&self) -> bool { !matches!(self.mode, AuthMode::None) }

    pub const fn mode_name(&self) -> &'static str {
        match self.mode {
            AuthMode::None => "none",
            AuthMode::Token { .. } => "token",
            AuthMode::Basic { .. } => "basic",
        }
    }

    pub const fn token_secret(&self) -> Option<&str> {
        match &self.mode {
            AuthMode::Token { secret } => Some(secret.as_str()),
            _ => None,
        }
    }

    pub fn verify_token(&self, candidate: &str) -> bool {
        match &self.mode {
            AuthMode::Token { secret } => ct_eq(candidate, secret),
            _ => false,
        }
    }

    pub fn verify_basic(&self, user: &str, pass: &str) -> bool {
        match &self.mode {
            AuthMode::Basic { username, password } => ct_eq(user, username) & ct_eq(pass, password),
            _ => false,
        }
    }

    pub fn is_rate_limited(&self, ip: IpAddr) -> bool {
        let mut guard = self
            .failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = Instant::now();
        guard.retain(|_, (_, first)| now.duration_since(*first) < RATE_LIMIT_WINDOW);
        matches!(guard.get(&ip), Some((count, _)) if *count >= RATE_LIMIT_MAX_ATTEMPTS)
    }

    pub fn record_failure(&self, ip: IpAddr) {
        let mut guard = self
            .failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = Instant::now();
        let entry = guard.entry(ip).or_insert((0, now));
        if now.duration_since(entry.1) >= RATE_LIMIT_WINDOW {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
        }
    }

    pub fn clear_failures(&self, ip: IpAddr) {
        let mut guard = self
            .failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(&ip);
    }

    pub fn create_session_cookie_header(&self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let exp = now.saturating_add(COOKIE_TTL_SECS);
        let payload = exp.to_string();
        let sig = self.sign(&payload);
        format!(
            "{COOKIE_NAME}={payload}.{sig}; HttpOnly; SameSite=Strict; Path=/; Max-Age={COOKIE_TTL_SECS}"
        )
    }

    pub fn clear_session_cookie_header() -> String {
        format!("{COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0")
    }

    pub fn is_authenticated(&self, headers: &HeaderMap) -> bool {
        if !self.is_required() {
            return true;
        }

        if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
            for part in cookie_hdr.split(';') {
                let part = part.trim();
                if let Some(val) = part.strip_prefix(&format!("{COOKIE_NAME}="))
                    && self.verify_cookie_value(val)
                {
                    return true;
                }
            }
        }

        if let Some(auth_hdr) = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        {
            if let Some(token) = auth_hdr.strip_prefix("Bearer ")
                && self.verify_token(token.trim())
            {
                return true;
            }
            if let Some(encoded) = auth_hdr.strip_prefix("Basic ")
                && let Ok(decoded) =
                    base64::engine::general_purpose::STANDARD.decode(encoded.trim())
                && let Ok(pair) = std::str::from_utf8(&decoded)
                && let Some((u, p)) = pair.split_once(':')
                && self.verify_basic(u, p)
            {
                return true;
            }
        }

        false
    }

    fn verify_cookie_value(&self, value: &str) -> bool {
        let Some((exp_str, sig_hex)) = value.split_once('.') else {
            return false;
        };
        let Ok(exp) = exp_str.parse::<u64>() else {
            return false;
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if now > exp {
            return false;
        }
        let Ok(sig_bytes) = hex::decode(sig_hex) else {
            return false;
        };
        let Ok(mut mac) = HmacSha256::new_from_slice(&self.cookie_key) else {
            return false;
        };
        mac.update(exp_str.as_bytes());
        mac.verify_slice(&sig_bytes).is_ok()
    }

    fn sign(&self, payload: &str) -> String {
        let mut mac =
            HmacSha256::new_from_slice(&self.cookie_key).expect("HMAC accepts any key length");
        mac.update(payload.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }
}

/// Validate WebSocket `Origin` header against `Host` to mitigate CSWSH.
/// Absent `Origin` (non-browser clients / tests) is allowed.
pub fn validate_ws_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let origin_host = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(origin)
        .split('/')
        .next()
        .unwrap_or("");
    origin_host.eq_ignore_ascii_case(host)
}

fn ct_eq(a: &str, b: &str) -> bool {
    let ha = Sha256::digest(a.as_bytes());
    let hb = Sha256::digest(b.as_bytes());
    let mut diff = 0_u8;
    for (x, y) in ha.iter().zip(hb.iter()) {
        diff |= x ^ y;
    }
    diff == 0 && a.len() == b.len()
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn auto_token_generates_secret_and_verifies() {
        let auth = AuthState::from_cli(Some("auto")).unwrap();
        let secret = auth.token_secret().unwrap().to_owned();
        assert_eq!(secret.len(), 48);
        assert!(auth.verify_token(&secret));
        assert!(!auth.verify_token("wrong"));
    }

    #[test]
    fn custom_token_and_basic_auth() {
        let token_auth = AuthState::from_cli(Some("token:my-secret")).unwrap();
        assert!(token_auth.verify_token("my-secret"));
        assert!(!token_auth.verify_token("my-secret-2"));

        let basic_auth = AuthState::from_cli(Some("alice:s3cr3t:pass")).unwrap();
        assert!(basic_auth.verify_basic("alice", "s3cr3t:pass"));
        assert!(!basic_auth.verify_basic("alice", "wrong"));

        assert!(AuthState::from_cli(Some("invalid")).is_err());
        assert!(AuthState::from_cli(Some("token:")).is_err());
    }

    #[test]
    fn cookie_roundtrip_and_tamper_rejected() {
        let auth = AuthState::from_cli(Some("token:abc")).unwrap();
        let set_cookie = auth.create_session_cookie_header();
        let cookie_pair = set_cookie.split(';').next().unwrap();

        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, HeaderValue::from_str(cookie_pair).unwrap());
        assert!(auth.is_authenticated(&headers));

        let mut bad_headers = HeaderMap::new();
        bad_headers.insert(
            header::COOKIE,
            HeaderValue::from_static("ttyw_session=9999999999.0000"),
        );
        assert!(!auth.is_authenticated(&bad_headers));
    }

    #[test]
    fn rate_limit_blocks_after_threshold() {
        let auth = AuthState::from_cli(Some("token:abc")).unwrap();
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50));
        for _ in 0..RATE_LIMIT_MAX_ATTEMPTS {
            assert!(!auth.is_rate_limited(ip));
            auth.record_failure(ip);
        }
        assert!(auth.is_rate_limited(ip));
        auth.clear_failures(ip);
        assert!(!auth.is_rate_limited(ip));
    }

    #[test]
    fn origin_validation() {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static("192.168.1.10:7681"));
        assert!(validate_ws_origin(&h));

        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://192.168.1.10:7681"),
        );
        assert!(validate_ws_origin(&h));

        h.insert(header::ORIGIN, HeaderValue::from_static("https://evil.com"));
        assert!(!validate_ws_origin(&h));
    }
}
