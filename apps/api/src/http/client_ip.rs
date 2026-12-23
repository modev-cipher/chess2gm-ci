use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    str::FromStr,
};

use axum::{extract::FromRequestParts, http::request::Parts};

const MAX_TRUSTED_HOPS: usize = 16;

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
                IpAddr::V4(v4) if (1..=32).contains(&prefix) => {
                    let mask = u32::MAX << (32 - prefix);
                    Ok(Self::V4 {
                        addr: u32::from(v4) & mask,
                        mask,
                    })
                }
                IpAddr::V6(v6) if (1..=128).contains(&prefix) => {
                    if let Some(v4) = v6.to_ipv4_mapped() {
                        if prefix < 97 {
                            return Err("INVALID_PROXY_CIDR");
                        }
                        let v4_prefix = prefix - 96;
                        let mask = u32::MAX << (32 - v4_prefix);
                        Ok(Self::V4 {
                            addr: u32::from(v4) & mask,
                            mask,
                        })
                    } else {
                        let mask = u128::MAX << (128 - prefix);
                        Ok(Self::V6 {
                            addr: u128::from(v6) & mask,
                            mask,
                        })
                    }
                }
                _ => Err("INVALID_PROXY_CIDR"),
            }
        } else {
            let ip = IpAddr::from_str(trimmed).map_err(|_| "INVALID_PROXY_IP")?;
            Ok(match canonical_ip(ip) {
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
        // Walk headers and comma-separated hops right-to-left so client-prepended entries
        // are never parsed once a valid untrusted hop is encountered.
        let headers: Vec<Option<&'a str>> = xff_headers.into_iter().collect();
        let mut trusted_hops = 0usize;
        for header_opt in headers.into_iter().rev() {
            let Some(xff) = header_opt else {
                return canonical_ip(peer_ip);
            };
            for raw_hop in xff.rsplit(',').map(str::trim) {
                if raw_hop.is_empty() {
                    continue;
                }
                let Ok(ip) = IpAddr::from_str(raw_hop) else {
                    return canonical_ip(peer_ip);
                };
                let ip = canonical_ip(ip);
                if !self.is_trusted(ip) {
                    return ip;
                }
                trusted_hops += 1;
                if trusted_hops > MAX_TRUSTED_HOPS {
                    return canonical_ip(peer_ip);
                }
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

    #[test]
    fn extract_client_ip_distinguishes_clients_behind_loopback_proxy_and_multihop_cdn() {
        let make_parts = |peer: SocketAddr, xff: Option<&str>| {
            let mut builder = axum::http::Request::builder().uri("/api/guests");
            if let Some(value) = xff {
                builder = builder.header("x-forwarded-for", value);
            }
            let (mut parts, ()) = builder.body(()).unwrap().into_parts();
            parts.extensions.insert(axum::extract::ConnectInfo(peer));
            parts
        };

        let loopback_proxy = TrustedProxies::from_csv("127.0.0.1/32").unwrap();
        let peer_loopback: SocketAddr = "127.0.0.1:41000".parse().unwrap();
        let client_a = extract_client_ip(
            &make_parts(peer_loopback, Some("203.0.113.10")),
            &loopback_proxy,
        );
        let client_b = extract_client_ip(
            &make_parts(peer_loopback, Some("203.0.113.20")),
            &loopback_proxy,
        );
        assert_eq!(client_a, "203.0.113.10".parse::<IpAddr>().unwrap());
        assert_eq!(client_b, "203.0.113.20".parse::<IpAddr>().unwrap());
        assert_ne!(client_a, client_b);

        let peer_untrusted: SocketAddr = "198.51.100.77:52000".parse().unwrap();
        assert_eq!(
            extract_client_ip(
                &make_parts(peer_untrusted, Some("203.0.113.10")),
                &loopback_proxy
            ),
            "198.51.100.77".parse::<IpAddr>().unwrap()
        );

        let cdn_and_loopback = TrustedProxies::from_csv("127.0.0.1/32, 198.51.100.0/24").unwrap();
        assert_eq!(
            extract_client_ip(
                &make_parts(peer_loopback, Some("192.0.2.1, 203.0.113.42, 198.51.100.9")),
                &cdn_and_loopback
            ),
            "203.0.113.42".parse::<IpAddr>().unwrap()
        );

        let mapped_loopback: SocketAddr = "[::ffff:127.0.0.1]:41001".parse().unwrap();
        assert_eq!(
            extract_client_ip(
                &make_parts(mapped_loopback, Some("::ffff:203.0.113.55")),
                &loopback_proxy
            ),
            "203.0.113.55".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn rejects_zero_prefix_cidrs_for_ipv4_and_ipv6() {
        for cidr in ["0.0.0.0/0", "10.0.0.0/0", "::/0", "2001:db8::/0"] {
            assert_eq!(IpNetwork::parse(cidr), Err("INVALID_PROXY_CIDR"), "{cidr}");
            assert_eq!(
                TrustedProxies::from_csv(cidr).unwrap_err(),
                "INVALID_PROXY_CIDR",
                "{cidr}"
            );
        }
    }

    #[test]
    fn right_to_left_walk_ignores_prepended_garbage_and_spoofed_hops() {
        let trusted = TrustedProxies::from_csv("10.0.0.0/8, 127.0.0.1").unwrap();
        let peer: IpAddr = "10.0.1.5".parse().unwrap();
        let real_client: IpAddr = "203.0.113.5".parse().unwrap();

        assert_eq!(
            trusted.resolve(peer, Some("garbage, 203.0.113.5")),
            real_client
        );
        assert_eq!(
            trusted.resolve_headers(peer, [None, Some("203.0.113.5, 10.0.2.9")]),
            real_client
        );

        let mut spoofed: Vec<String> = (1..=100).map(|i| format!("198.51.100.{i}")).collect();
        spoofed.push("203.0.113.5".to_owned());
        let xff = spoofed.join(", ");
        assert_eq!(trusted.resolve(peer, Some(&xff)), real_client);

        let untrusted_peer: IpAddr = "192.0.2.9".parse().unwrap();
        assert_eq!(trusted.resolve(untrusted_peer, Some(&xff)), untrusted_peer);

        // Invalid immediate untrusted hop still falls back to peer_ip.
        assert_eq!(
            trusted.resolve(peer, Some("203.0.113.5, bad, 10.0.2.9")),
            peer
        );
    }

    #[test]
    fn trusted_hop_depth_is_bounded_at_sixteen() {
        let trusted = TrustedProxies::from_csv("10.0.0.0/8").unwrap();
        let peer: IpAddr = "10.0.1.5".parse().unwrap();
        let real_client: IpAddr = "203.0.113.5".parse().unwrap();

        let mut sixteen_trusted = vec!["203.0.113.5".to_owned()];
        sixteen_trusted.extend((1..=MAX_TRUSTED_HOPS).map(|i| format!("10.0.2.{i}")));
        assert_eq!(
            trusted.resolve(peer, Some(&sixteen_trusted.join(", "))),
            real_client
        );

        let mut seventeen_trusted = vec!["203.0.113.5".to_owned()];
        seventeen_trusted.extend((1..=MAX_TRUSTED_HOPS + 1).map(|i| format!("10.0.2.{i}")));
        assert_eq!(
            trusted.resolve(peer, Some(&seventeen_trusted.join(", "))),
            peer
        );
    }

    #[test]
    fn normalizes_ipv4_mapped_ipv6_proxies_and_rejects_wildcard_mapped_prefix() {
        let bare = TrustedProxies::from_csv("::ffff:127.0.0.1").unwrap();
        assert!(bare.is_trusted("127.0.0.1".parse().unwrap()));
        assert!(bare.is_trusted("::ffff:127.0.0.1".parse().unwrap()));

        let cidr = TrustedProxies::from_csv("::ffff:172.28.0.0/120").unwrap();
        assert!(cidr.is_trusted("172.28.0.10".parse().unwrap()));
        assert!(cidr.is_trusted("::ffff:172.28.0.10".parse().unwrap()));
        assert!(!cidr.is_trusted("172.28.1.10".parse().unwrap()));

        assert_eq!(
            TrustedProxies::from_csv("::ffff:127.0.0.1/96").unwrap_err(),
            "INVALID_PROXY_CIDR"
        );
        assert_eq!(
            TrustedProxies::from_csv("::ffff:0.0.0.0/64").unwrap_err(),
            "INVALID_PROXY_CIDR"
        );
    }
}
