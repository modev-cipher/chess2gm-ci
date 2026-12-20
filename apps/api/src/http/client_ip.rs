use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    str::FromStr,
};

use axum::{extract::FromRequestParts, http::request::Parts};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpNetwork {
    V4 { addr: u32, mask: u32 },
    V6 { addr: u128, mask: u128 },
}

impl IpNetwork {
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let trimmed = raw.trim();
        if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
            let ip = IpAddr::from_str(ip_part.trim()).map_err(|_| "INVALID_PROXY_CIDR")?;
            let prefix: u32 = prefix_part
                .trim()
                .parse()
                .map_err(|_| "INVALID_PROXY_CIDR")?;
            match ip {
                IpAddr::V4(v4) if prefix <= 32 => {
                    let mask = if prefix == 0 {
                        0
                    } else {
                        u32::MAX << (32 - prefix)
                    };
                    Ok(Self::V4 {
                        addr: u32::from(v4) & mask,
                        mask,
                    })
                }
                IpAddr::V6(v6) if prefix <= 128 => {
                    let mask = if prefix == 0 {
                        0
                    } else {
                        u128::MAX << (128 - prefix)
                    };
                    Ok(Self::V6 {
                        addr: u128::from(v6) & mask,
                        mask,
                    })
                }
                _ => Err("INVALID_PROXY_CIDR"),
            }
        } else {
            let ip = IpAddr::from_str(trimmed).map_err(|_| "INVALID_PROXY_IP")?;
            Ok(match ip {
                IpAddr::V4(v4) => Self::V4 {
                    addr: u32::from(v4),
                    mask: u32::MAX,
                },
                IpAddr::V6(v6) => Self::V6 {
                    addr: u128::from(v6),
                    mask: u128::MAX,
                },
            })
        }
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let canonical = match ip {
            IpAddr::V6(v6) => v6
                .to_ipv4_mapped()
                .map(IpAddr::V4)
                .unwrap_or(IpAddr::V6(v6)),
            other => other,
        };
        match (self, canonical) {
            (Self::V4 { addr, mask }, IpAddr::V4(v4)) => (u32::from(v4) & mask) == *addr,
            (Self::V6 { addr, mask }, IpAddr::V6(v6)) => (u128::from(v6) & mask) == *addr,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrustedProxies {
    cidrs: Vec<IpNetwork>,
}

impl TrustedProxies {
    pub fn from_csv(raw: &str) -> Result<Self, &'static str> {
        let mut cidrs = Vec::new();
        for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            cidrs.push(IpNetwork::parse(entry)?);
        }
        Ok(Self { cidrs })
    }

    pub fn is_trusted(&self, ip: IpAddr) -> bool {
        self.cidrs.iter().any(|net| net.contains(ip))
    }

    pub fn resolve(&self, peer_ip: IpAddr, x_forwarded_for: Option<&str>) -> IpAddr {
        self.resolve_headers(peer_ip, x_forwarded_for.into_iter().map(Some))
    }

    pub fn resolve_headers<'a, I>(&self, peer_ip: IpAddr, xff_headers: I) -> IpAddr
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        if self.cidrs.is_empty() || !self.is_trusted(peer_ip) {
            return canonical_ip(peer_ip);
        }
        // Walk hops right-to-left across all XFF headers in order: rightmost untrusted hop is the true client.
        let mut parsed = Vec::new();
        for header_opt in xff_headers {
            let Some(xff) = header_opt else {
                return canonical_ip(peer_ip);
            };
            for raw_hop in xff.split(',').map(str::trim) {
                if raw_hop.is_empty() {
                    continue;
                }
                if parsed.len() >= 64 {
                    return canonical_ip(peer_ip);
                }
                let Ok(ip) = IpAddr::from_str(raw_hop) else {
                    return canonical_ip(peer_ip);
                };
                parsed.push(canonical_ip(ip));
            }
        }
        if parsed.is_empty() {
            return canonical_ip(peer_ip);
        }
        for hop in parsed.into_iter().rev() {
            if !self.is_trusted(hop) {
                return hop;
            }
        }
        canonical_ip(peer_ip)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ClientIp(pub IpAddr);

impl FromRequestParts<crate::AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &crate::AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self(extract_client_ip(parts, &state.trusted_proxies)))
    }
}

pub fn extract_client_ip(parts: &Parts, trusted: &TrustedProxies) -> IpAddr {
    let peer_ip = parts
        .extensions
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    trusted.resolve_headers(
        peer_ip,
        parts
            .headers
            .get_all("x-forwarded-for")
            .iter()
            .map(|v| v.to_str().ok()),
    )
}

fn canonical_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                IpAddr::V4(v4)
            } else {
                IpAddr::V6(Ipv6Addr::from(u128::from(v6)))
            }
        }
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_spoofed_xff_when_peer_untrusted_and_walks_trusted_hops_right_to_left() {
        let empty = TrustedProxies::default();
        let peer: IpAddr = "198.51.100.10".parse().unwrap();
        assert_eq!(empty.resolve(peer, Some("1.2.3.4")), peer);

        let trusted = TrustedProxies::from_csv("10.0.0.0/8, 127.0.0.1").unwrap();
        // Attacker injects fake left-most IP; client connected via 10.0.1.5 proxy.
        let resolved = trusted.resolve(
            "10.0.1.5".parse().unwrap(),
            Some("8.8.8.8, 203.0.113.42, 10.0.2.9"),
        );
        assert_eq!(resolved, "203.0.113.42".parse::<IpAddr>().unwrap());

        // Malformed XFF falls back safely to peer IP.
        let bad = trusted.resolve("10.0.1.5".parse().unwrap(), Some("not-an-ip"));
        assert_eq!(bad, "10.0.1.5".parse::<IpAddr>().unwrap());

        // Multiple X-Forwarded-For headers must inspect rightmost untrusted hop across all headers.
        let multi = trusted.resolve_headers(
            "10.0.1.5".parse().unwrap(),
            [Some("1.2.3.4"), Some("203.0.113.42, 10.0.2.9")],
        );
        assert_eq!(multi, "203.0.113.42".parse::<IpAddr>().unwrap());
        let non_ascii =
            trusted.resolve_headers("10.0.1.5".parse().unwrap(), [Some("203.0.113.42"), None]);
        assert_eq!(non_ascii, "10.0.1.5".parse::<IpAddr>().unwrap());
    }
}
