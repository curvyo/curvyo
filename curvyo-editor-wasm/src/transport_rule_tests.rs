//! The transport rule (R-SYS-015, ADR 7xv5) at the glue: a plain address that is not loopback
//! never produces a connect action, so the page opens no socket and no name is looked up.

use curvyo_sync_core::{Millis, check_encrypted, is_loopback_host};

use crate::device_group_glue::DeviceGroupGlue;
use crate::pairing_glue::PairingGlue;
use crate::session::{SyncSeeds, TransportAction};

const PLAIN: &str = "ws://192.168.1.20:8787";
const LOOPBACK: &str = "ws://127.0.0.1:8787";
const NOW: Millis = Millis(1_800_000_000_000);

fn seeds() -> SyncSeeds {
    SyncSeeds {
        identity: [3; 64],
        nonce: [4; 32],
        entropy: [5; 32],
    }
}

fn connects(glue: &mut DeviceGroupGlue) -> usize {
    let mut count = 0;
    while let Some(action) = glue.next_action() {
        count += usize::from(matches!(action, TransportAction::Connect(_)));
    }
    count
}

#[test]
fn a_connect_action_exists_only_for_an_address_that_may_be_dialled() {
    assert_eq!(TransportAction::connect(PLAIN), None);
    assert_eq!(TransportAction::connect("http://relay.example/"), None);
    assert_eq!(
        TransportAction::connect(LOOPBACK),
        Some(TransportAction::Connect(LOOPBACK.to_owned()))
    );
    assert!(TransportAction::connect("wss://relay.example:443/").is_some());
}

#[test]
fn a_device_group_on_a_plain_address_never_asks_the_page_to_connect() {
    let mut plain = DeviceGroupGlue::create(PLAIN, [7; 16], "Workshop", &seeds(), 1, NOW).unwrap();
    assert_eq!(connects(&mut plain), 0, "no connect for a plain address");
    let mut loopback =
        DeviceGroupGlue::create(LOOPBACK, [7; 16], "Workshop", &seeds(), 1, NOW).unwrap();
    assert_eq!(connects(&mut loopback), 1);
}

#[test]
fn changing_the_address_connects_there_once_and_a_plain_one_is_refused() {
    let mut group = DeviceGroupGlue::create(PLAIN, [7; 16], "Workshop", &seeds(), 1, NOW).unwrap();
    assert_eq!(connects(&mut group), 0);
    let later = Millis(NOW.0 + 1_000);
    assert!(
        !group.set_server("ws://10.0.0.7:8787", later),
        "plain: refused"
    );
    assert!(!group.set_server("not an address", later));
    assert_eq!(connects(&mut group), 0);
    assert!(group.set_server("wss://relay.example", later));
    let mut seen = Vec::new();
    while let Some(action) = group.next_action() {
        seen.push(action);
    }
    assert_eq!(
        seen.iter()
            .filter_map(|a| match a {
                TransportAction::Connect(address) => Some(address.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>(),
        ["wss://relay.example:443"]
    );
}

#[test]
fn pairing_on_a_plain_address_is_refused_before_any_action() {
    let identity = [9; 64];
    let refusal = PairingGlue::opener(PLAIN, &identity, "Workshop", [1; 32], NOW).err();
    assert!(matches!(
        refusal,
        Some(curvyo_sync_core::PairingError::NotEncrypted(_))
    ));
    assert!(PairingGlue::opener(LOOPBACK, &identity, "Workshop", [1; 32], NOW).is_ok());
}

#[test]
fn the_ui_texts_equal_the_core_text_and_the_shown_form_agrees_with_the_loopback_rule() {
    assert_eq!(
        curvyo_ui_core::address_text::NOT_ENCRYPTED,
        curvyo_sync_core::NOT_ENCRYPTED_TEXT
    );
    // `server_shown` strips `ws://` only for the hosts `is_loopback_host` accepts.
    for host in [
        "localhost",
        "LOCALHOST",
        "127.0.0.1",
        "127.9.9.9",
        "[::1]",
        "0.0.0.0",
        "127.1",
        "localhost.",
        "x.localhost",
        "192.168.1.20",
        "[::ffff:127.0.0.1]",
        "[::]",
    ] {
        let stored = format!("ws://{host}:8787");
        let shown = curvyo_ui_core::share_text::server_shown(&stored);
        assert_eq!(
            shown != stored,
            is_loopback_host(host) && check_encrypted(&stored).is_ok(),
            "{stored}"
        );
    }
}

#[test]
fn the_typed_field_says_not_a_server_address_for_a_host_outside_ascii() {
    // The page reads `""` from `normalize_server_address` as "Not a server address."; the wasm
    // binding is `curvyo_sync_core::normalize_server_address(text).unwrap_or_default()` and
    // `check_server_address` is the refusal text of `check_encrypted`, empty when it passes, so
    // this is the page's behaviour. The encrypted address passes the check; the maker types `xn--`.
    use curvyo_sync_core::normalize_server_address;
    for typed in [
        "b\u{fc}cher.example",
        "wss://b\u{fc}cher.example",
        "https://b\u{fc}cher.example:8443",
    ] {
        assert_eq!(
            normalize_server_address(typed).unwrap_or_default(),
            "",
            "{typed}"
        );
    }
    assert!(check_encrypted("wss://b\u{fc}cher.example").is_ok());
    assert_eq!(
        normalize_server_address("xn--bcher-kva.example").unwrap_or_default(),
        "wss://xn--bcher-kva.example:443"
    );
}

// Criterion 126, the glue's side: one test per way a device group, a pairing or a backup can
// start. Each is driven through the glue entry the page's wasm binding calls, names that entry,
// and has a loopback control that does connect (or is accepted).

/// Entry: `WasmDeviceGroup.join` (this device after its pairing).
#[test]
fn c126_entry_device_group_join_on_a_plain_address_never_connects() {
    let mut plain = DeviceGroupGlue::join(PLAIN, [7; 16], "Workshop", &seeds(), 1, NOW).unwrap();
    assert_eq!(connects(&mut plain), 0);
    let mut loopback =
        DeviceGroupGlue::join(LOOPBACK, [7; 16], "Workshop", &seeds(), 1, NOW).unwrap();
    assert_eq!(connects(&mut loopback), 1);
}

/// Entry: `WasmDeviceGroup.resume` (app start with `devices/group.json` on disk): a stored plain
/// address is not rewritten and not dialled, whatever later happens to the clock or the network.
#[test]
fn c126_entry_a_stored_plain_group_address_is_never_dialled() {
    let mut made =
        DeviceGroupGlue::create(LOOPBACK, [7; 16], "Workshop", &seeds(), 1, NOW).unwrap();
    connects(&mut made);
    let files = made.take_files().expect("the group's files");
    let keys = made.take_key_update().unwrap_or_default();
    let resume = |server: &str| {
        DeviceGroupGlue::resume(
            server,
            [7; 16],
            &files.keyring_log,
            &files.list,
            &files.library,
            files.server_seq,
            keys.clone(),
            &seeds(),
            1,
            NOW,
        )
        .unwrap()
    };
    let mut stored = resume(PLAIN);
    assert_eq!(
        connects(&mut stored),
        0,
        "no connect for a stored plain address"
    );
    let later = Millis(NOW.0 + 60_000);
    stored.tick(later);
    stored.disconnected(later);
    stored.network_back(later);
    assert_eq!(connects(&mut stored), 0, "no retry, no reconnect");
    assert_eq!(connects(&mut resume(LOOPBACK)), 1);
}

/// Entry: `WasmPairing.join` (Join with a device code): the address is refused before the code is
/// read, so nothing about a code is evaluated for a plain address.
#[test]
fn c126_entry_pairing_joiner_on_a_plain_address_is_refused_first() {
    let identity = [9; 64];
    for code in ["", "not a code", "ABCD-EFGH-JKLM-NPQR"] {
        let refusal = PairingGlue::joiner(PLAIN, code, &identity, "Workshop", [1; 32], NOW).err();
        assert!(
            matches!(
                refusal,
                Some(curvyo_sync_core::PairingError::NotEncrypted(_))
            ),
            "{code:?}: {refusal:?}"
        );
    }
}
