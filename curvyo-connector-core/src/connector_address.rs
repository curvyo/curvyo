//! What a typed connector address means: which connector, and whether it is on this computer (`specs/0177` MM13).

use core::net::{IpAddr, Ipv6Addr};

use crate::launch::DEFAULT_LISTEN_PORT;

/// The host in lower case, every name of this computer as one, and the port, the default one
/// when none is typed; `None` for no address.
fn place(address: &str) -> Option<(String, u16)> {
    let text = address.trim().to_ascii_lowercase();
    let (host, port) = if let Some(v6) = text.strip_prefix('[') {
        let (host, rest) = v6.split_once(']')?;
        (host, rest.strip_prefix(':'))
    } else if text.parse::<Ipv6Addr>().is_ok() {
        (text.as_str(), None)
    } else {
        match text.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (text.as_str(), None),
        }
    };
    let port = port.map_or(Some(DEFAULT_LISTEN_PORT), |p| p.parse().ok())?;
    let here = host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    let host = if here { "localhost" } else { host };
    (!host.is_empty()).then(|| (host.to_owned(), port))
}

/// Whether both addresses are typed and lead to the same host and port. A name and its IP
/// address count as two connectors: nothing is resolved here.
#[must_use]
pub fn same_connector(a: &str, b: &str) -> bool {
    place(a).is_some_and(|a| place(b) == Some(a))
}

/// The port of an address on this computer, the default one when none is typed; `None` for
/// another computer's and for no address.
#[must_use]
pub fn port_here(address: &str) -> Option<u16> {
    place(address).and_then(|(host, port)| (host == "localhost").then_some(port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c59_only_an_address_of_this_computer_has_a_port_here() {
        assert_eq!(port_here("127.0.0.1:7450"), Some(7450));
        assert_eq!(port_here("LocalHost"), Some(7447));
        assert_eq!(port_here("::1"), Some(7447));
        assert_eq!(port_here("[::1]:9"), Some(9));
        for elsewhere in [
            "",
            "shop:7450",
            "cloud:abc",
            "192.168.0.2",
            "[fe80::1]:7447",
            "127.0.0.1:x",
        ] {
            assert_eq!(port_here(elsewhere), None, "{elsewhere:?}");
        }
    }

    #[test]
    fn c41_spellings_of_one_address_are_one_connector() {
        for (a, b) in [
            ("shop", " Shop:7447 "),
            ("localhost", "127.0.0.1"),
            ("::1", "[::1]:7447"),
            ("[::1]:7450", "localhost:7450"),
        ] {
            assert!(same_connector(a, b), "{a} {b}");
        }
        for (a, b) in [
            ("", ""),
            ("shop", "shop:7450"),
            ("shop", "mill"),
            ("a:x", "a:x"),
        ] {
            assert!(!same_connector(a, b), "{a} {b}");
        }
    }
}
