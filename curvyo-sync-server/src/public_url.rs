//! The address the cloud is reached at from outside (ADR 49wc, setting `public_url`): an
//! absolute `https` URL (`http` only for a loopback host) of a host and an optional port, with
//! no path, parsed once.

use std::fmt;
use std::str::FromStr;

/// A checked public URL, kept as written without a trailing `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicUrl {
    text: String,
    https: bool,
}

/// Why a text is not a public URL.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{0}` is not a public URL like https://cloud.example.com (https, or http for localhost only; \
     a host, an optional port, no path)"
)]
pub struct BadPublicUrl(pub String);

impl PublicUrl {
    /// Whether browsers reach the cloud over `https` (cookies, HSTS: slices a2 and b1).
    #[must_use]
    pub fn is_https(&self) -> bool {
        self.https
    }

    /// The host as written, without the port (`cloud.lan`, `[::1]`).
    #[must_use]
    pub fn host(&self) -> &str {
        let authority = self.text.split_once("://").map_or("", |(_, rest)| rest);
        match authority.find(']') {
            Some(end) if authority.starts_with('[') => &authority[..=end],
            _ => authority.split(':').next().unwrap_or(authority),
        }
    }
}

impl PublicUrl {
    /// The port the cloud is reached at: the one written, else 443 for `https` and 80 for `http`.
    #[must_use]
    pub fn port(&self) -> u16 {
        let authority = self.text.split_once("://").map_or("", |(_, rest)| rest);
        let written = match authority.find(']') {
            Some(end) if authority.starts_with('[') => authority[end + 1..].strip_prefix(':'),
            _ => authority.split_once(':').map(|(_, port)| port),
        };
        written
            .and_then(|port| port.parse().ok())
            .unwrap_or(if self.https { 443 } else { 80 })
    }

    /// The origin a browser sends in `Origin`: lower-case scheme and host, the port only when it
    /// is not the scheme's default (ADR k68q note 2026-12-14 decision 7).
    #[must_use]
    pub fn origin(&self) -> String {
        let scheme = if self.https { "https" } else { "http" };
        let default = if self.https { 443 } else { 80 };
        let host = self.host().to_ascii_lowercase();
        match self.port() {
            port if port == default => format!("{scheme}://{host}"),
            port => format!("{scheme}://{host}:{port}"),
        }
    }

    /// Whether the host is this computer (`localhost`, `127.0.0.0/8`, `::1`): no other computer
    /// can reach what is announced there.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        curvyo_sync_core::is_loopback_host(self.host())
    }
}

impl fmt::Display for PublicUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl FromStr for PublicUrl {
    type Err = BadPublicUrl;

    fn from_str(text: &str) -> Result<Self, BadPublicUrl> {
        let bad = || BadPublicUrl(text.to_owned());
        let (scheme, rest) = text.split_once("://").ok_or_else(bad)?;
        let https = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return Err(bad()),
        };
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        if authority.is_empty() || authority.contains(['/', '?', '#', '@', ' ']) {
            return Err(bad());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !port.contains(']') => (host, Some(port)),
            _ => (authority, None),
        };
        if let Some(port) = port
            && port.parse::<u16>().map_or(true, |p| p == 0)
        {
            return Err(bad());
        }
        let host_ok = match host.strip_prefix('[') {
            Some(inner) => inner
                .strip_suffix(']')
                .is_some_and(|ip| ip.parse::<std::net::Ipv6Addr>().is_ok()),
            None => {
                !host.is_empty()
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            }
        };
        if !host_ok {
            return Err(bad());
        }
        // Plain http only on this computer (ADR 7xv5 decision 1, ADR 49wc decision 2 note).
        if !https && !curvyo_sync_core::is_loopback_host(host) {
            return Err(bad());
        }
        Ok(Self {
            text: format!("{}://{authority}", scheme.to_ascii_lowercase()),
            https,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The origin of a browser's `Origin` header: lower case, default port left out.
    #[test]
    fn the_origin_is_lower_case_without_the_default_port() {
        for (text, origin) in [
            ("https://Cloud.Example.com/", "https://cloud.example.com"),
            ("https://cloud.example.com:443", "https://cloud.example.com"),
            ("HTTPS://cloud.lan:8443", "https://cloud.lan:8443"),
            ("http://localhost:8787", "http://localhost:8787"),
            ("http://127.0.0.1:80", "http://127.0.0.1"),
            ("https://[2001:db8::1]", "https://[2001:db8::1]"),
        ] {
            let url: PublicUrl = text.parse().unwrap();
            assert_eq!(url.origin(), origin, "{text}");
        }
    }

    #[test]
    fn hosts_and_ports_are_public_urls() {
        for (text, shown, https) in [
            (
                "https://cloud.example.com",
                "https://cloud.example.com",
                true,
            ),
            (
                "https://cloud.example.com/",
                "https://cloud.example.com",
                true,
            ),
            ("HTTPS://cloud.lan:8443", "https://cloud.lan:8443", true),
            ("http://localhost:8787", "http://localhost:8787", false),
            ("http://127.0.0.1:8787", "http://127.0.0.1:8787", false),
            ("http://[::1]:8787", "http://[::1]:8787", false),
            (
                "https://[2001:db8::1]:443",
                "https://[2001:db8::1]:443",
                true,
            ),
        ] {
            let url: PublicUrl = text.parse().unwrap();
            assert_eq!((url.to_string().as_str(), url.is_https()), (shown, https));
        }
    }

    /// A path, no host, another scheme, userinfo, a query or a bad port are refused.
    #[test]
    fn anything_else_is_refused() {
        for text in [
            "https://cloud.example.com/curvyo",
            "https://",
            "https://:443",
            "cloud.example.com",
            "wss://cloud.example.com",
            "https://user@cloud.example.com",
            "https://cloud.example.com?x=1",
            "https://cloud.example.com:0",
            "https://cloud.example.com:99999",
            "https://[::1",
            "https://cloud example.com",
            "http://cloud.example.com",
            "http://192.168.1.20:8787",
        ] {
            assert!(text.parse::<PublicUrl>().is_err(), "{text}");
        }
    }

    /// The port written, else the scheme's own; loopback hosts are named by the text alone.
    #[test]
    fn the_port_and_the_loopback_host() {
        for (text, port, loopback) in [
            ("https://cloud.lan", 443, false),
            ("https://cloud.lan:8443", 8443, false),
            ("https://[2001:db8::1]", 443, false),
            ("https://[2001:db8::1]:9443", 9443, false),
            ("http://localhost:8787", 8787, true),
            ("http://127.0.0.1", 80, true),
            ("http://[::1]:8787", 8787, true),
            ("https://localhost", 443, true),
        ] {
            let url: PublicUrl = text.parse().unwrap();
            assert_eq!((url.port(), url.is_loopback()), (port, loopback), "{text}");
        }
    }
}
