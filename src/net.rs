//! Where is the server? Decides the automatic video buffer size.
//! Local: a private address reached directly (Wi-Fi / Ethernet).
//! Vpn: reached through a tunnel interface (WireGuard, OpenVPN, Tailscale, …):
//!      probably far away even if the address is private.
//! Internet: a public address.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reach {
    Local,
    Vpn,
    Internet,
    Unknown,
}

impl Reach {
    pub fn describe(self) -> &'static str {
        match self {
            Reach::Local => "home network",
            Reach::Vpn => "VPN",
            Reach::Internet => "internet",
            Reach::Unknown => "unknown network",
        }
    }
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let hostport = rest.split(['/', '?', '#']).next()?;
    let hostport = hostport.rsplit_once('@').map(|(_, h)| h).unwrap_or(hostport);
    if let Some(v6) = hostport.strip_prefix('[') {
        return v6.split(']').next().map(String::from);
    }
    Some(hostport.split(':').next()?.to_string()).filter(|h| !h.is_empty())
}

fn resolve(host: &str) -> Option<IpAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Some(ip);
    }
    (host, 0).to_socket_addrs().ok()?.map(|a| a.ip()).next()
}

/// Interface the kernel routes `ip` through (longest prefix in /proc/net/route).
fn route_dev(ip: Ipv4Addr) -> Option<String> {
    let table = std::fs::read_to_string("/proc/net/route").ok()?;
    let target = u32::from_le_bytes(ip.octets());
    let mut best: Option<(u32, String)> = None;
    for line in table.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 {
            continue;
        }
        let (Ok(dest), Ok(mask)) = (u32::from_str_radix(f[1], 16), u32::from_str_radix(f[7], 16)) else { continue };
        if target & mask == dest && best.as_ref().map(|b| mask.count_ones() > b.0.count_ones()).unwrap_or(true) {
            best = Some((mask, f[0].to_string()));
        }
    }
    best.map(|b| b.1)
}

fn is_tunnel(dev: &str) -> bool {
    let kind = std::fs::read_to_string(format!("/sys/class/net/{dev}/type")).unwrap_or_default();
    // 65534 = ARPHRD_NONE (tun, WireGuard, Tailscale), 512 = PPP
    matches!(kind.trim(), "65534" | "512")
        || ["tun", "tap", "wg", "tailscale", "zt", "ppp", "nordlynx", "proton"].iter().any(|p| dev.starts_with(p))
}

/// Classify the server in `url`. May block briefly for a DNS lookup.
pub fn classify(url: &str) -> Reach {
    let Some(ip) = host_of(url).and_then(|h| resolve(&h)) else { return Reach::Unknown };
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_loopback() {
                return Reach::Local;
            }
            let o = v4.octets();
            let cgnat = o[0] == 100 && (64..128).contains(&o[1]); // Tailscale and carrier NAT
            if route_dev(v4).map(|d| is_tunnel(&d)).unwrap_or(false) || cgnat {
                return Reach::Vpn;
            }
            if v4.is_private() || v4.is_link_local() {
                Reach::Local
            } else {
                Reach::Internet
            }
        }
        IpAddr::V6(v6) => {
            let s = v6.segments()[0];
            if v6.is_loopback() || (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80 {
                Reach::Local
            } else {
                Reach::Internet
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosts() {
        assert_eq!(host_of("http://10.8.0.32:8096").as_deref(), Some("10.8.0.32"));
        assert_eq!(host_of("https://jf.example.com/jellyfin").as_deref(), Some("jf.example.com"));
        assert_eq!(host_of("http://[fd00::5]:8096/").as_deref(), Some("fd00::5"));
    }
    #[test]
    fn classes() {
        assert_eq!(classify("http://127.0.0.1:8096"), Reach::Local);
        assert_eq!(classify("http://8.8.8.8"), Reach::Internet);
        assert_eq!(classify("http://100.101.1.2"), Reach::Vpn);
        assert_eq!(classify("http://[fd00::5]:8096"), Reach::Local);
    }
}
