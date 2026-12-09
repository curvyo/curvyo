//! Acceptance tests of the yccg epic's PR a0 (transport rule), written from
//! `specs/yccg-cloud/specification.md` criteria 125 and 127, ADR 7xv5 decisions 2 and 3, and
//! `specs/yccg-cloud/ux-notes.md` sections 2.1, 2.2 and 2.3. Written before the implementation was read.
//! Tester: only the public API named by the plan (`server_address::check_encrypted`,
//! `is_loopback_host`, `NOT_ENCRYPTED_TEXT`, `normalize_server_address`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_sync_core::{NOT_ENCRYPTED_TEXT, check_encrypted, is_loopback_host};

const T1: &str = "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.";

fn refused(address: &str) -> String {
    match check_encrypted(address) {
        Ok(()) => panic!("{address:?} must be refused (criterion 125), but it passed"),
        Err(e) => e.to_string(),
    }
}

fn accepted(address: &str) {
    if let Err(e) = check_encrypted(address) {
        panic!("{address:?} must pass (criterion 125 / ADR 7xv5 decision 2), but was refused: {e}");
    }
}

// Criterion 125: the refusal text is exact.
#[test]
fn c125_refusal_text_is_exact() {
    assert_eq!(NOT_ENCRYPTED_TEXT, T1);
    assert_eq!(refused("ws://192.168.1.20:8787"), T1);
}

// Criterion 125 table: accepted loopback spellings.
#[test]
fn c125_loopback_accepted() {
    for a in [
        "ws://localhost:8787",
        "ws://LOCALHOST:8787",
        "ws://127.0.0.1:8787",
        "ws://127.3.4.5:8787",
        "ws://[::1]:8787",
        "http://localhost:8787",
        "http://127.0.0.1",
    ] {
        accepted(a);
    }
}

// Criterion 125 table: refused spellings that look like loopback or are not.
#[test]
fn c125_non_loopback_spellings_refused() {
    for a in [
        "ws://0.0.0.0:8787",
        "ws://[::]:8787",
        "ws://127.1:8787",
        "ws://[::ffff:127.0.0.1]:8787",
        "ws://localhost.:8787",
        "ws://x.localhost:8787",
        "ws://foo.localhost:8787",
        "ws://LOCALHOST.:8787",
        "ws://[::1%25eth0]:8787",
        "ws://[fe80::1%25eth0]:8787",
        "ws://192.168.1.20:8787",
        "ws://10.0.0.5:8787",
        "http://192.168.1.20",
        "ws://cloud.lan:8787",
    ] {
        assert_eq!(refused(a), T1, "spelling {a:?}");
    }
}

// Criterion 125: the machine's own host name and LAN address are refused (read from the machine).
#[test]
fn c125_own_host_name_refused() {
    let name = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    let name = name.trim();
    if name.is_empty() {
        return; // no host name file on this machine: nothing to test
    }
    assert_eq!(refused(&format!("ws://{name}:8787")), T1);
}

// Criterion 125: wss:// and https:// pass, whatever the host.
#[test]
fn c125_tls_schemes_pass() {
    accepted("wss://cloud.lan:443");
    accepted("wss://cloud.example");
    accepted("https://cloud.example:8443");
    accepted("wss://192.168.1.20:443");
}

// Criterion 125: mixed-case scheme is still plain and still refused.
#[test]
fn c125_mixed_case_scheme_is_plain() {
    assert_eq!(refused("WS://192.168.1.20:8787"), T1);
    assert_eq!(refused("Ws://cloud.lan:8787"), T1);
    assert_eq!(refused("HTTP://192.168.1.20"), T1);
    accepted("WSS://cloud.example");
}

// Criterion 125 (host is the real host, ADR 7xv5 decision 2): userinfo cannot fake loopback.
#[test]
fn c125_userinfo_cannot_fake_loopback() {
    assert_eq!(refused("ws://127.0.0.1@evil.example:8787"), T1);
    assert_eq!(refused("http://user:pw@192.168.1.20"), T1);
    accepted("ws://user@127.0.0.1:8787");
}

// Criterion 125: ports 0 and 65536 on a plain LAN address are refused (the host decides).
#[test]
fn c125_odd_ports_on_lan_refused() {
    assert_eq!(refused("ws://192.168.1.20:0"), T1);
    assert_eq!(refused("ws://192.168.1.20:65536"), T1);
}

// Criterion 125: IDN hosts. A plain IDN host is refused, a TLS one passes; nothing is resolved.
#[test]
fn c125_idn_hosts() {
    assert_eq!(refused("ws://b\u{fc}cher.example:8787"), T1);
    assert_eq!(refused("http://xn--bcher-kva.example"), T1);
    accepted("wss://b\u{fc}cher.example");
}

// Criterion 125 / ADR 7xv5 decision 2: `is_loopback_host` is the textual rule.
#[test]
fn c125_is_loopback_host_table() {
    assert!(is_loopback_host("localhost"));
    assert!(is_loopback_host("LOCALHOST"));
    assert!(is_loopback_host("127.0.0.1"));
    assert!(is_loopback_host("127.3.4.5"));
    assert!(is_loopback_host("::1"));
    assert!(is_loopback_host("[::1]"));
    assert!(!is_loopback_host("0.0.0.0"));
    assert!(!is_loopback_host("::"));
    assert!(!is_loopback_host("127.1"));
    assert!(!is_loopback_host("::ffff:127.0.0.1"));
    assert!(!is_loopback_host("localhost."));
    assert!(!is_loopback_host("x.localhost"));
    assert!(!is_loopback_host("192.168.1.20"));
}

// Criterion 127 is partially about the check: a bare plain host is not silently made wss:// by the check.
// The bare form itself is covered in the `normalize` tests (criterion 127) once the signature is known.

// Criterion 127 and ux-notes 2.2: what the maker's typed address is read as. Compared as strings.
fn norm(input: &str) -> String {
    curvyo_sync_core::normalize_server_address(input)
        .unwrap_or_else(|| "Not a server address.".to_owned())
}

#[test]
fn c127_bare_host_reads_as_wss_port_443() {
    assert_eq!(norm("cloud.example"), "wss://cloud.example:443");
    assert_eq!(norm("cloud.lan"), "wss://cloud.lan:443");
}

#[test]
fn c127_bare_host_port_reads_as_wss() {
    assert_eq!(norm("cloud.example:8443"), "wss://cloud.example:8443");
    assert_eq!(norm("192.168.1.20:8787"), "wss://192.168.1.20:8787");
}

#[test]
fn c127_loopback_reads_as_ws_and_port_8787() {
    assert_eq!(norm("localhost"), "ws://localhost:8787");
    assert_eq!(norm("localhost:8787"), "ws://localhost:8787");
    assert_eq!(norm("[::1]:8787"), "ws://[::1]:8787");
    assert_eq!(norm("127.0.0.1:8787"), "ws://127.0.0.1:8787");
}

#[test]
fn c127_pasted_https_reads_as_wss() {
    assert_eq!(norm("https://cloud.lan"), "wss://cloud.lan:443");
    assert_eq!(norm("https://cloud.lan/"), "wss://cloud.lan:443");
    assert_eq!(
        norm("https://cloud.example:8443"),
        "wss://cloud.example:8443"
    );
}

#[test]
fn c127_pasted_http_loopback_reads_as_ws() {
    assert_eq!(norm("http://localhost:8787"), "ws://localhost:8787");
}

#[test]
fn c127_plain_non_loopback_is_not_silently_changed_then_refused() {
    let typed = "ws://192.168.1.20:8787";
    assert_eq!(norm(typed), typed, "criterion 127: never changed to wss://");
    assert_eq!(refused(typed), T1);
    // The port of an http address may be made explicit (`:80`); the criterion forbids only a change to wss://.
    let typed = "http://cloud.lan";
    let read = norm(typed);
    assert!(
        !read.starts_with("wss://"),
        "criterion 127: never changed to wss:// (read as {read:?})"
    );
    assert_eq!(refused(&read), T1);
}

#[test]
fn c127_path_and_other_scheme_refused_as_not_a_server_address() {
    for a in ["https://cloud.lan/path", "ftp://x", ""] {
        assert_eq!(norm(a), "Not a server address.", "input {a:?}");
    }
}

// Criterion 125 (IDN edge case, split out): the punycode spelling of the same TLS host must pass.
#[test]
fn c125_punycode_tls_host_passes() {
    accepted("wss://xn--bcher-kva.example");
}

// ---- Criterion 126 and 128, second tester pass: every public entry of the core that takes an
// address refuses a plain non-loopback one before it produces a byte, and a loopback or wss
// control of each entry does produce one (so a refusal cannot be a dead entry). Written from the
// spec text; only the public API is used.

mod entries {
    use super::T1;
    use curvyo_crypto_core::IdentityKeys;
    use curvyo_sync_core::{
        InviteKind, InviteLink, InviteLinkError, InviteSecret, PairJoiner, PairOpener, PairOutput,
        PairingError, RoomId,
    };

    fn keys() -> IdentityKeys {
        IdentityKeys::from_entropy(&[9; 64])
    }

    fn link_text(server: &str) -> String {
        InviteLink {
            server: server.to_owned(),
            kind: InviteKind::Workspace,
            secret: InviteSecret {
                room: RoomId([3; 16]),
                seed: [4; 32],
            },
        }
        .to_text()
    }

    // Criterion 126/128: an invite link with a plain address is refused with T1 and "Ask for a new invite."
    #[test]
    fn invite_link_plain_is_refused_with_the_text_and_loopback_parses() {
        for plain in [
            "ws://192.168.1.20:8787",
            "http://cloud.lan",
            "ws://0.0.0.0:8787",
            "ws://localhost.:8787",
            "WS://10.0.0.5:8787",
        ] {
            let err = InviteLink::parse(&link_text(plain)).unwrap_err();
            assert_eq!(err, InviteLinkError::NotEncrypted, "{plain}");
            assert_eq!(err.to_string(), format!("{T1} Ask for a new invite."));
        }
        for fine in [
            "ws://127.0.0.1:8787",
            "ws://localhost:8787",
            "wss://cloud.example",
        ] {
            assert!(
                InviteLink::parse(&link_text(fine)).is_ok(),
                "control {fine}"
            );
        }
    }

    fn sends(out: &[PairOutput]) -> usize {
        out.iter()
            .filter(|o| matches!(o, PairOutput::Send(_)))
            .count()
    }

    // Criterion 126: pairing start, both roles.
    #[test]
    fn pairing_plain_is_refused_before_any_message() {
        for plain in [
            "ws://192.168.1.20:8787",
            "ws://[::]:8787",
            "http://cloud.lan",
        ] {
            assert!(
                matches!(
                    PairOpener::new(plain, keys(), "Bench", [1; 32]),
                    Err(PairingError::NotEncrypted(_))
                ),
                "opener {plain}"
            );
            // The code is garbage on purpose: the address must be refused first.
            assert!(
                matches!(
                    PairJoiner::new(plain, "AAAA-AAAA", keys(), "Bench", [1; 32]),
                    Err(PairingError::NotEncrypted(_))
                ),
                "joiner {plain}"
            );
        }
        for fine in ["ws://127.0.0.1:8787", "wss://cloud.example"] {
            let mut opener = PairOpener::new(fine, keys(), "Bench", [1; 32]).unwrap();
            assert_eq!(sends(&opener.start().unwrap()), 1, "control {fine}");
        }
    }
}
