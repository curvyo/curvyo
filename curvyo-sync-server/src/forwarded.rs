//! Which address a request comes from behind a proxy (ADR 49wc decision 3, criterion 109): the
//! one header `X-Forwarded-For`, trusted only from a peer in `trusted_proxies`.
//!
//! `Forwarded`, `X-Real-IP`, `X-Forwarded-Proto` and `X-Forwarded-Host` are never read: scheme and
//! host come from `public_url`.

use std::net::IpAddr;
use std::str::FromStr;

/// One entry of `trusted_proxies`: an address, or a network in CIDR notation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrustedProxy {
    network: IpAddr,
    prefix: u8,
}

/// Why a `trusted_proxies` entry does not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not an address or a network like 10.0.0.0/8")]
pub struct BadProxy(pub String);

impl FromStr for TrustedProxy {
    type Err = BadProxy;

    fn from_str(text: &str) -> Result<Self, BadProxy> {
        let bad = || BadProxy(text.to_owned());
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text, None),
        };
        let network = canonical(address.parse().map_err(|_| bad())?);
        let width = if network.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => width,
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
                p.parse::<u8>().map_err(|_| bad())?
            }
            Some(_) => return Err(bad()),
        };
        if prefix > width {
            return Err(bad());
        }
        Ok(Self { network, prefix })
    }
}

impl TrustedProxy {
    /// Whether `address` lies in this network.
    #[must_use]
    pub fn contains(&self, address: IpAddr) -> bool {
        match (self.network, canonical(address)) {
            (IpAddr::V4(net), IpAddr::V4(a)) => {
                same_prefix(&net.octets(), &a.octets(), self.prefix)
            }
            (IpAddr::V6(net), IpAddr::V6(a)) => {
                same_prefix(&net.octets(), &a.octets(), self.prefix)
            }
            _ => false,
        }
    }
}

/// Whether the first `prefix` bits of `a` and `b` agree.
fn same_prefix(a: &[u8], b: &[u8], prefix: u8) -> bool {
    let full = usize::from(prefix / 8);
    let rest = prefix % 8;
    if a[..full] != b[..full] {
        return false;
    }
    if rest == 0 {
        return true;
    }
    let mask = 0xff_u8 << (8 - rest);
    a[full] & mask == b[full] & mask
}

/// An IPv4 address mapped into IPv6 (`::ffff:a.b.c.d`) as the IPv4 address it is.
#[must_use]
pub fn canonical(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 @ IpAddr::V4(_) => v4,
    }
}

/// The client's address: `peer` itself, unless `peer` is a trusted proxy and `forwarded_for`
/// (every `X-Forwarded-For` value, joined by commas) is well-formed; then the right-most entry
/// that is not itself a trusted proxy, or the left-most when every entry is one. A missing,
/// empty or malformed header (an entry that is not a bare address) gives `peer`.
#[must_use]
pub fn client_address(
    peer: IpAddr,
    forwarded_for: Option<&str>,
    trusted: &[TrustedProxy],
) -> IpAddr {
    let peer = canonical(peer);
    let is_trusted = |address: IpAddr| trusted.iter().any(|t| t.contains(address));
    if !is_trusted(peer) {
        return peer;
    }
    let Some(header) = forwarded_for else {
        return peer;
    };
    let mut entries = Vec::new();
    for entry in header.split(',') {
        match entry.trim().parse::<IpAddr>() {
            Ok(address) => entries.push(canonical(address)),
            Err(_) => return peer,
        }
    }
    entries
        .iter()
        .rev()
        .find(|address| !is_trusted(**address))
        .or_else(|| entries.first())
        .copied()
        .unwrap_or(peer)
}

/// The address as the relay's opaque 16-byte source: an IPv4 address mapped into IPv6, an
/// IPv6 address as its /64, since one network gets a whole /64 (architect review S6).
#[must_use]
pub fn source_bytes(address: IpAddr) -> [u8; 16] {
    match canonical(address) {
        IpAddr::V4(v4) => v4.to_ipv6_mapped().octets(),
        IpAddr::V6(v6) => {
            let mut bytes = v6.octets();
            bytes[8..].fill(0);
            bytes
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn proxies(list: &[&str]) -> Vec<TrustedProxy> {
        list.iter().map(|p| p.parse().unwrap()).collect()
    }

    /// Criterion 109: the table of cases.
    #[test]
    fn the_forwarded_rule() {
        let lo = proxies(&["127.0.0.1/32"]);
        let two = proxies(&["127.0.0.1", "10.0.0.0/8"]);
        let cases: [(&str, Option<&str>, &[TrustedProxy], &str); 12] = [
            // A forged header from a peer not listed is ignored.
            ("203.0.113.9", Some("198.51.100.1"), &lo, "203.0.113.9"),
            // An empty list trusts nothing.
            ("127.0.0.1", Some("198.51.100.1"), &[], "127.0.0.1"),
            // The listed proxy's header names the client.
            ("127.0.0.1", Some("198.51.100.1"), &lo, "198.51.100.1"),
            // A client's own forged entry on the left is skipped: right-most untrusted wins.
            (
                "127.0.0.1",
                Some("6.6.6.6, 198.51.100.1"),
                &lo,
                "198.51.100.1",
            ),
            // A chain of two proxies.
            (
                "127.0.0.1",
                Some("198.51.100.1, 10.1.2.3"),
                &two,
                "198.51.100.1",
            ),
            // Every entry trusted: the left-most.
            ("127.0.0.1", Some("10.0.0.1, 10.1.2.3"), &two, "10.0.0.1"),
            // Missing, empty and malformed headers give the peer.
            ("127.0.0.1", None, &lo, "127.0.0.1"),
            ("127.0.0.1", Some(""), &lo, "127.0.0.1"),
            (
                "127.0.0.1",
                Some("198.51.100.1, nonsense"),
                &lo,
                "127.0.0.1",
            ),
            ("127.0.0.1", Some("198.51.100.1:443"), &lo, "127.0.0.1"),
            // IPv4-mapped IPv6 peers and entries count as IPv4.
            (
                "::ffff:127.0.0.1",
                Some("::ffff:198.51.100.1"),
                &lo,
                "198.51.100.1",
            ),
            (
                "::1",
                Some("2001:db8::1"),
                &proxies(&["::1"]),
                "2001:db8::1",
            ),
        ];
        for (peer, header, trusted, expected) in cases {
            assert_eq!(
                client_address(ip(peer), header, trusted),
                ip(expected),
                "{peer} {header:?}"
            );
        }
    }

    #[test]
    fn cidr_edges() {
        let net: TrustedProxy = "192.168.4.0/22".parse().unwrap();
        assert!(net.contains(ip("192.168.4.0")));
        assert!(net.contains(ip("192.168.7.255")));
        assert!(!net.contains(ip("192.168.8.0")));
        assert!(!net.contains(ip("192.168.3.255")));
        assert!(net.contains(ip("::ffff:192.168.5.1")));
        let all: TrustedProxy = "0.0.0.0/0".parse().unwrap();
        assert!(all.contains(ip("8.8.8.8")));
        assert!(!all.contains(ip("2001:db8::1")));
        let v6: TrustedProxy = "fd00::/8".parse().unwrap();
        assert!(v6.contains(ip("fd12::1")));
        assert!(!v6.contains(ip("fe80::1")));
        for bad in [
            "10.0.0.0/33",
            "::/129",
            "10.0.0.0/",
            "10.0.0.0/x",
            "proxy",
            "10.0.0.0/-1",
        ] {
            assert!(bad.parse::<TrustedProxy>().is_err(), "{bad}");
        }
    }

    #[test]
    fn sources_are_16_bytes_with_ipv4_mapped() {
        assert_eq!(
            source_bytes(ip("127.0.0.2")),
            source_bytes(ip("::ffff:127.0.0.2"))
        );
        assert_ne!(source_bytes(ip("127.0.0.2")), source_bytes(ip("127.0.0.3")));
        assert_eq!(
            source_bytes(ip("2001:db8:1:2::1")),
            source_bytes(ip("2001:db8:1:2:ffff::9")),
            "one /64 is one source"
        );
        assert_ne!(
            source_bytes(ip("2001:db8:1:2::1")),
            source_bytes(ip("2001:db8:1:3::1"))
        );
    }
}
