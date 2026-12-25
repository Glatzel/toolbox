use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use if_addrs::IfAddr;
use qrcode::{Color, QrCode};

use crate::server::auth::{AuthMode, AuthState};

#[derive(Clone, Debug)]
pub struct Ipv4Candidate {
    pub name: String,
    pub ip: Ipv4Addr,
    pub prefix_len: u8,
}

fn is_virtual_or_vpn_iface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const PREFIXES: &[&str] = &[
        "lo",
        "tun",
        "tap",
        "utun",
        "wg",
        "docker",
        "br-",
        "veth",
        "virbr",
        "tailscale",
        "clash",
        "mihomo",
        "meta",
        "vethernet",
        "wsl",
        "zerotier",
    ];
    PREFIXES.iter().any(|p| lower.starts_with(p))
}

fn is_cgnat(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..=127).contains(&b)
}

fn is_benchmark_net(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 198 && (18..=19).contains(&b)
}

fn score_candidate(cand: &Ipv4Candidate, udp_hint: Option<Ipv4Addr>) -> i32 {
    let mut score = 0_i32;
    let mut penalized = false;

    if cand.prefix_len >= 30 {
        score -= 50;
        penalized = true;
    } else if cand.prefix_len <= 28 {
        score += 20;
    }

    if is_virtual_or_vpn_iface(&cand.name) {
        score -= 40;
        penalized = true;
    }

    let octets = cand.ip.octets();
    if octets[0] == 192 && octets[1] == 168 {
        score += 40;
    } else if octets[0] == 10 {
        score += 30;
    } else if octets[0] == 172 && (16..=31).contains(&octets[1]) {
        score += 15;
    } else if is_cgnat(cand.ip) {
        score += 5;
    } else if is_benchmark_net(cand.ip) {
        score -= 60;
        penalized = true;
    }

    if !penalized && udp_hint == Some(cand.ip) {
        score += 5;
    }

    score
}

pub fn pick_best_lan_ipv4(
    candidates: &[Ipv4Candidate],
    udp_hint: Option<Ipv4Addr>,
) -> Option<Ipv4Addr> {
    candidates
        .iter()
        .filter(|c| {
            !c.ip.is_loopback()
                && !c.ip.is_unspecified()
                && !c.ip.is_link_local()
                && !c.ip.is_multicast()
                && !c.ip.is_broadcast()
                && !c.name.eq_ignore_ascii_case("lo")
        })
        .max_by_key(|c| score_candidate(c, udp_hint))
        .map(|c| c.ip)
}

fn udp_route_hint() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

/// Detect the primary LAN IPv4 address, preferring physical LAN interfaces over
/// VPN/TUN.
pub fn detect_lan_ipv4() -> Option<IpAddr> {
    let hint = udp_route_hint();
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        let candidates: Vec<Ipv4Candidate> = ifaces
            .into_iter()
            .filter_map(|iface| match iface.addr {
                IfAddr::V4(v4) => Some(Ipv4Candidate {
                    name: iface.name,
                    ip: v4.ip,
                    prefix_len: v4.netmask.to_bits().count_ones() as u8,
                }),
                IfAddr::V6(_) => None,
            })
            .collect();
        if let Some(best) = pick_best_lan_ipv4(&candidates, hint) {
            return Some(IpAddr::V4(best));
        }
    }
    hint.map(IpAddr::V4)
}

/// Build the local and optional network URLs, appending `?token=...` in token
/// auth mode.
pub fn build_urls(
    host: &str,
    qr_host: Option<&str>,
    port: u16,
    auth: &AuthState,
    session_id: Option<&str>,
    sub_path: Option<&str>,
) -> (String, Option<String>) {
    let query = match (auth.token_secret(), session_id) {
        (Some(tok), Some(sid)) => format!("?token={tok}&session={sid}"),
        (Some(tok), None) => format!("?token={tok}"),
        (None, Some(sid)) => format!("?session={sid}"),
        (None, None) => String::new(),
    };

    let clean_path = match sub_path {
        Some(p) if p == "/files" || p.starts_with("/files/") => p,
        _ => "/",
    };

    let local_url = format!("http://localhost:{port}{clean_path}{query}");
    let network_host = if let Some(override_host) = qr_host.filter(|h| !h.trim().is_empty()) {
        Some(override_host.trim().to_owned())
    } else if host == "0.0.0.0" || host == "::" {
        detect_lan_ipv4().map(|ip| ip.to_string())
    } else if host == "127.0.0.1" || host == "localhost" || host == "::1" {
        None
    } else {
        Some(host.to_owned())
    };
    let network_url = network_host.map(|h| format!("http://{h}:{port}{clean_path}{query}"));
    (local_url, network_url)
}

/// Render a compact Unicode half-block QR code for terminal display.
pub fn render_qr_terminal(url: &str) -> mischief::Result<String> {
    let code = QrCode::new(url.as_bytes())
        .map_err(|e| mischief::mischief!("Failed to generate QR code: {e}"))?;
    let w = code.width();
    let quiet = 2_usize;
    let total = w + quiet * 2;

    let is_dark = |x: usize, y: usize| -> bool {
        if x < quiet || y < quiet || x >= quiet + w || y >= quiet + w {
            false
        } else {
            code[(x - quiet, y - quiet)] == Color::Dark
        }
    };

    let mut out = String::new();
    let mut y = 0;
    while y < total {
        out.push_str("\x1b[47;30m");
        for x in 0..total {
            let top = is_dark(x, y);
            let bot = y + 1 < total && is_dark(x, y + 1);
            let ch = match (top, bot) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            out.push(ch);
        }
        out.push_str("\x1b[0m\n");
        y += 2;
    }
    Ok(out)
}

/// Render a standalone SVG QR code for the browser hand-off modal.
pub fn render_qr_svg(url: &str) -> mischief::Result<String> {
    let code = QrCode::new(url.as_bytes())
        .map_err(|e| mischief::mischief!("Failed to generate QR SVG: {e}"))?;
    let w = code.width();
    let quiet = 2_usize;
    let total = w + quiet * 2;

    let mut rects = String::new();
    for y in 0..w {
        for x in 0..w {
            if code[(x, y)] == Color::Dark {
                rects.push_str(&format!(
                    r#"<rect x="{}" y="{}" width="1" height="1"/>"#,
                    x + quiet,
                    y + quiet
                ));
            }
        }
    }

    Ok(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total} {total}" shape-rendering="crispEdges"><rect width="{total}" height="{total}" fill="#ffffff"/><g fill="#111318">{rects}</g></svg>"##
    ))
}

/// Print startup URLs, auth notices, and QR code to the terminal.
pub fn print_startup_banner(
    host: &str,
    qr_host: Option<&str>,
    port: u16,
    auth: &AuthState,
    show_qr: bool,
    files_enabled: bool,
) {
    let (local_url, network_url) = build_urls(host, qr_host, port, auth, None, None);
    let qr_url = network_url.as_deref().unwrap_or(&local_url);

    clerk::info!(url = %local_url, "Local URL");
    if let Some(ref net) = network_url {
        clerk::info!(url = %net, "Network URL");
    }
    if files_enabled {
        let (local_files, net_files) = build_urls(host, qr_host, port, auth, None, Some("/files"));
        clerk::info!(local = %local_files, network = ?net_files, "Files URL");
    }

    match auth.mode() {
        AuthMode::None if host == "0.0.0.0" || host == "::" => {
            clerk::warn!(
                "Listening on {host} without authentication. Consider `--auth auto` or `--auth user:pass` on untrusted networks."
            );
        }
        AuthMode::Token { secret } => {
            clerk::info!(token = %secret, "Token authentication enabled");
        }
        AuthMode::Basic { username, .. } => {
            clerk::info!(username = %username, "Basic authentication enabled");
        }
        AuthMode::None => {}
    }

    if show_qr {
        match render_qr_terminal(qr_url) {
            Ok(qr) => {
                println!("\nScan QR code for mobile access ({qr_url}):\n{qr}");
            }
            Err(e) => {
                clerk::warn!(error = %e, "Failed to render startup QR code");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_terminal_and_svg_render() {
        let url = "http://192.168.1.42:7681/?token=abc123";
        let term = render_qr_terminal(url).unwrap();
        assert!(term.contains('█') || term.contains('▀') || term.contains('▄'));
        assert!(term.contains("\x1b[47;30m"));

        let svg = render_qr_svg(url).unwrap();
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<rect "));
    }

    #[test]
    fn prefers_physical_lan_over_wsl_vpn_tun_and_docker() {
        let candidates = vec![
            Ipv4Candidate {
                name: "lo".into(),
                ip: Ipv4Addr::new(10, 255, 255, 254),
                prefix_len: 32,
            },
            Ipv4Candidate {
                name: "eth2".into(),
                ip: Ipv4Addr::new(172, 18, 0, 1),
                prefix_len: 30,
            },
            Ipv4Candidate {
                name: "docker0".into(),
                ip: Ipv4Addr::new(172, 17, 0, 1),
                prefix_len: 16,
            },
            Ipv4Candidate {
                name: "Meta".into(),
                ip: Ipv4Addr::new(198, 18, 0, 1),
                prefix_len: 15,
            },
            Ipv4Candidate {
                name: "eth1".into(),
                ip: Ipv4Addr::new(192, 168, 5, 11),
                prefix_len: 24,
            },
        ];

        // Even when UDP hint points at eth2 (172.18.0.1), eth1 (192.168.5.11)
        // wins
        let picked = pick_best_lan_ipv4(&candidates, Some(Ipv4Addr::new(172, 18, 0, 1)));
        assert_eq!(picked, Some(Ipv4Addr::new(192, 168, 5, 11)));
    }
}
