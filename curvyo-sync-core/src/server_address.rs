//! The rule for a relay server address: its normal form, and "no unencrypted data on the network"
//! (R-SYS-014, ADR 7xv5): plain `ws://` and `http://` only to loopback, decided by the text alone.
//!
//! Both devices of a pairing bind the same normal form into the `CPace` channel identifier
//! (ADR 0040 decision 4), and every connection uses it.

use std::net::{IpAddr, Ipv6Addr};

/// The refusal text of a plain address that is not loopback, word for word (ADR 7xv5 decision 3;
/// the security document's Appendix A lists it).
pub const NOT_ENCRYPTED_TEXT: &str = "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.";

/// The port of a loopback address typed without one (`localhost` is `ws://localhost:8787`).
const LOOPBACK_PORT: u16 = 8787;
/// The port of an encrypted address typed without one.
const TLS_PORT: u16 = 443;
/// The port of a typed plain address without one; it is refused later, so the number is unused.
const PLAIN_PORT: u16 = 80;

/// An address that would send plain bytes to another computer: the text is
/// [`NOT_ENCRYPTED_TEXT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{}", NOT_ENCRYPTED_TEXT)]
pub struct PlainAddress;

/// Whether `host` is loopback: lower-cased and without IPv6 brackets it is exactly `localhost` or
/// an IP address with `is_loopback()` (`127.0.0.0/8` in four decimal parts, `::1`). Nothing else:
/// not `0.0.0.0`, `::`, `127.1`, `localhost.`, `x.localhost`, `::ffff:127.0.0.1`, the machine's own
/// name or address. No name is looked up.
#[must_use]
pub fn is_loopback_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(&host);
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The parts of an address that decide the rule.
struct Parts<'a> {
    /// Lower-cased scheme, `None` for a bare `host[:port]`.
    scheme: Option<String>,
    /// The host as written, IPv6 brackets kept.
    host: &'a str,
    /// The port, when one was written.
    port: Option<u16>,
    /// Anything after the authority: a path, query or fragment.
    has_tail: bool,
}

/// Splits `scheme://[userinfo@]host[:port][tail]` (the scheme optional); `None` when the host or
/// the port is not one.
fn split(text: &str) -> Option<Parts<'_>> {
    let (scheme, rest) = match text.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, text),
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    // The host is what follows the last `@`: `ws://127.0.0.1@evil.example` goes to `evil.example`.
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    let (host, port) = if authority.starts_with('[') {
        let close = authority.find(']')?;
        let (host, after) = authority.split_at(close + 1);
        host.get(1..close)
            .and_then(|h| h.parse::<Ipv6Addr>().ok())?;
        (host, after.strip_prefix(':'))
    } else if authority.matches(':').count() > 1 {
        return None;
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && (host.starts_with('[')
            || host
                .chars()
                .all(|c| c.is_alphanumeric() || c == '.' || c == '-'));
    let port = match port {
        None => None,
        Some(port) => Some(port.parse::<u16>().ok().filter(|p| *p > 0)?),
    };
    host_ok.then_some(Parts {
        scheme,
        host,
        port,
        has_tail: !tail.is_empty(),
    })
}

/// Checks that an address sends nothing unencrypted to another computer, before any byte and any
/// name lookup (ADR 7xv5 decision 3). `wss://` and `https://` pass; `ws://` and `http://` pass
/// only when the host is loopback; every other scheme, a missing scheme or host, and a host that
/// is only in the user information (`ws://127.0.0.1@evil.example`) are refused.
///
/// # Errors
/// [`PlainAddress`] for anything that is not encrypted or loopback.
pub fn check_encrypted(address: &str) -> Result<(), PlainAddress> {
    let parts = split(address.trim()).ok_or(PlainAddress)?;
    match parts.scheme.as_deref() {
        Some("wss" | "https") => Ok(()),
        Some("ws" | "http") if is_loopback_host(parts.host) => Ok(()),
        _ => Err(PlainAddress),
    }
}

/// A server address as the maker typed it, normalised to `ws://host:port` or `wss://host:port`
/// (criterion 127 of `specs/yccg-cloud`, `specs/0092` UX notes §2.1): a bare `host[:port]` is
/// `wss://` (port 443 without one) unless the host is loopback, then `ws://` (port 8787); `wss://`
/// and a pasted `https://` are `wss://`; `ws://` and `http://` to loopback are `ws://`. A typed
/// `ws://` or `http://` to another host is returned with its scheme, never changed to `wss://`, so
/// that [`check_encrypted`] refuses it. A trailing `/` is allowed, scheme and host fold to lower
/// case. `None` for anything else ("Not a server address."): a path, a query, another scheme, a
/// bad host or port, a host outside ASCII.
#[must_use]
pub fn normalize_server_address(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_suffix('/').unwrap_or(text);
    // A host outside ASCII is encrypted or not like any other (`check_encrypted`), but it is no
    // address this field stores: the maker types its `xn--` form.
    let parts = split(text).filter(|p| !p.has_tail && !text.contains('@') && p.host.is_ascii())?;
    let loopback = is_loopback_host(parts.host);
    let (scheme, default_port) = match parts.scheme.as_deref() {
        Some("wss" | "https") => ("wss", TLS_PORT),
        Some("ws") if loopback => ("ws", LOOPBACK_PORT),
        Some("http") if loopback => ("ws", LOOPBACK_PORT),
        Some("ws") => ("ws", PLAIN_PORT),
        Some("http") => ("http", PLAIN_PORT),
        None if loopback => ("ws", LOOPBACK_PORT),
        None => ("wss", TLS_PORT),
        Some(_) => return None,
    };
    let port = parts.port.unwrap_or(default_port);
    Some(format!(
        "{scheme}://{}:{port}",
        parts.host.to_ascii_lowercase()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_text_is_the_one_of_the_rule() {
        assert_eq!(
            PlainAddress.to_string(),
            "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address."
        );
        assert_eq!(PlainAddress.to_string(), NOT_ENCRYPTED_TEXT);
    }

    #[test]
    fn check_encrypted_table() {
        let accepted = [
            "ws://localhost:8787",
            "ws://LOCALHOST:8787",
            "WS://localhost",
            "ws://127.0.0.1:8787",
            "http://127.3.4.5:8787",
            "ws://127.255.255.254:1",
            "ws://[::1]:8787",
            "ws://[0:0:0:0:0:0:0:1]:8787",
            "wss://relay.example",
            "WSS://Relay.Example:443/",
            "https://cloud.example:8443",
            "wss://192.168.1.20:8787",
            "wss://user@relay.example",
            "wss://[2001:db8::1]:443",
            "wss://b\u{fc}cher.example",
            "ws://127.0.0.1:8787/",
        ];
        for address in accepted {
            assert_eq!(check_encrypted(address), Ok(()), "{address}");
        }
        let refused = [
            "ws://0.0.0.0:8787",
            "ws://[::]:8787",
            "ws://127.1:8787",
            "ws://[::ffff:127.0.0.1]:8787",
            "ws://localhost.:8787",
            "ws://x.localhost:8787",
            "ws://192.168.1.20:8787",
            "ws://10.0.0.5:8787",
            "ws://my-laptop:8787",
            "ws://relay.example",
            "http://relay.example:80",
            "HTTP://192.168.1.20",
            "ws://127.0.0.1@evil.example",
            "ws://localhost@evil.example:8787",
            "ws://127.0.0.1.evil.example:8787",
            "ws://localhost.evil.example",
            "ws://[fe80::1%25eth0]:8787",
            "ws://[::1%lo]:8787",
            "ws://[fe80::1]:8787",
            "ws://::1:8787",
            "ws://:8787",
            "ws://",
            "wss://",
            "ws://127.0.0.1:0",
            "ws://127.0.0.1:99999",
            "ftp://relay.example",
            "relay.example:8787",
            "relay.example",
            "localhost",
            "",
            "   ",
        ];
        for address in refused {
            assert_eq!(check_encrypted(address), Err(PlainAddress), "{address}");
        }
    }

    #[test]
    fn loopback_is_decided_by_the_text_alone() {
        for host in [
            "localhost",
            "LocalHost",
            "127.0.0.1",
            "127.9.9.9",
            "::1",
            "[::1]",
        ] {
            assert!(is_loopback_host(host), "{host}");
        }
        for host in [
            "0.0.0.0",
            "::",
            "[::]",
            "127.1",
            "localhost.",
            "x.localhost",
            "::ffff:127.0.0.1",
            "192.168.1.20",
            "",
            "128.0.0.1",
            "127.0.0.256",
        ] {
            assert!(!is_loopback_host(host), "{host}");
        }
    }

    #[test]
    fn server_addresses_are_normalised() {
        let cases = [
            ("192.168.1.20:8787", "wss://192.168.1.20:8787"),
            ("cloud.example", "wss://cloud.example:443"),
            ("cloud.example:8443", "wss://cloud.example:8443"),
            ("Cloud.Example:8443", "wss://cloud.example:8443"),
            (
                " wss://Sync.Example.org:443/ ",
                "wss://sync.example.org:443",
            ),
            ("wss://sync.example.org", "wss://sync.example.org:443"),
            ("https://cloud.example", "wss://cloud.example:443"),
            ("HTTPS://Cloud.Example:8443/", "wss://cloud.example:8443"),
            ("localhost", "ws://localhost:8787"),
            ("localhost:9000", "ws://localhost:9000"),
            ("127.0.0.1", "ws://127.0.0.1:8787"),
            ("[::1]:8787", "ws://[::1]:8787"),
            ("[::1]", "ws://[::1]:8787"),
            ("ws://[::1]:8787", "ws://[::1]:8787"),
            ("ws://localhost", "ws://localhost:8787"),
            ("http://localhost:8787", "ws://localhost:8787"),
            ("http://127.0.0.1", "ws://127.0.0.1:8787"),
            // A typed plain address elsewhere keeps its scheme, so the check refuses it.
            ("ws://192.168.1.20:8787", "ws://192.168.1.20:8787"),
            ("WS://Relay.Local:8787/", "ws://relay.local:8787"),
            ("http://relay.local", "http://relay.local:80"),
        ];
        for (typed, normal) in cases {
            assert_eq!(
                normalize_server_address(typed).as_deref(),
                Some(normal),
                "{typed}"
            );
        }
    }

    #[test]
    fn a_typed_plain_address_is_never_turned_into_wss() {
        for typed in [
            "ws://192.168.1.20:8787",
            "http://relay.example",
            "ws://my-box",
        ] {
            let normal = normalize_server_address(typed).expect("an address");
            assert!(!normal.starts_with("wss://"), "{typed} -> {normal}");
            assert_eq!(check_encrypted(&normal), Err(PlainAddress), "{typed}");
        }
    }

    #[test]
    fn not_a_server_address() {
        for bad in [
            "",
            "   ",
            "h:0",
            "h:99999",
            "a b:1",
            ":80",
            "ftp://h:1",
            "wss://h/path",
            "wss://h:1/a/b",
            "https://h?x=1",
            "https://h#f",
            "ws://127.0.0.1@evil.example",
            "wss://user@h:1",
            "[::1",
            "[zz]:80",
            "a_b:80",
            "ws://",
            "::1:8787",
        ] {
            assert_eq!(normalize_server_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_host_outside_ascii_is_checked_but_never_normalised() {
        // An encrypted address passes the check whatever its host looks like; a plain one is
        // refused. The typed field reads only the `xn--` form (technical debt: IDN hosts).
        assert_eq!(check_encrypted("wss://b\u{fc}cher.example"), Ok(()));
        assert_eq!(
            check_encrypted("ws://b\u{fc}cher.example"),
            Err(PlainAddress)
        );
        for typed in [
            "b\u{fc}cher.example",
            "wss://b\u{fc}cher.example:8443",
            "https://b\u{fc}cher.example",
            "ws://b\u{fc}cher.example",
        ] {
            assert_eq!(normalize_server_address(typed), None, "{typed}");
        }
        assert_eq!(
            normalize_server_address("xn--bcher-kva.example").as_deref(),
            Some("wss://xn--bcher-kva.example:443")
        );
    }

    #[test]
    fn a_normal_form_is_its_own_normal_form() {
        for typed in [
            "cloud.example",
            "localhost",
            "http://127.0.0.1",
            "ws://10.1.1.1",
        ] {
            let once = normalize_server_address(typed).expect("an address");
            assert_eq!(
                normalize_server_address(&once).as_deref(),
                Some(once.as_str())
            );
        }
    }
}
