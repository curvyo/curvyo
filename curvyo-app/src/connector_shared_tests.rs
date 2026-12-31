//! One pairing for all profiles on a connector (`specs/0177` criterion 40).
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;

use curvyo_connector_io::spki::SpkiHash;
use curvyo_connector_io::token::Token;

use super::*;
use crate::connector_dial::{Gates, Route, Turn, tests::Shop};

const A: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const B: &str = "7a2d3b5f-0c4e-4d2b-9f30-1b2c3d4e5f60";
const C: &str = "8b3e4c60-1d5f-4e3c-a041-2c3d4e5f6071";

struct Desk {
    dir: tempfile::TempDir,
    store: CredentialStore,
}

impl Desk {
    fn new(profiles: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = CredentialStore::file(dir.path(), "pass").unwrap();
        let machines = dir.path().join("machines");
        std::fs::create_dir(&machines).unwrap();
        for (id, address) in profiles {
            let record = serde_json::json!({ "connection": { "connector_address": address } });
            let file = machines.join(curvyo_laser_core::record_file_name(id));
            std::fs::write(file, record.to_string()).unwrap();
        }
        Self { dir, store }
    }

    fn machines(&self) -> std::path::PathBuf {
        self.dir.path().join("machines")
    }

    fn token(&self, id: &str) -> Option<String> {
        stored(&self.store, &record_name(id)).map(|r| r.token.sha256_hex())
    }
}

fn record(key: &[u8]) -> PairingRecord {
    PairingRecord {
        spki: SpkiHash::of_spki_der(key),
        token: Token::generate().unwrap(),
        connector_name: "Shop".into(),
    }
}

#[test]
fn second_profile_needs_no_code() {
    let desk = Desk::new(&[(A, "shop"), (B, "SHOP:7447"), (C, "other")]);
    let machines = desk.machines();
    let paired = record(b"shop");
    keep(&desk.store, &machines, &record_name(A), &paired).unwrap();

    let taken = adopt(&desk.store, &machines, B, "SHOP:7447").unwrap();
    assert_eq!(taken.token.sha256_hex(), paired.token.sha256_hex());
    assert!(adopt(&desk.store, &machines, C, "other").is_none());
    assert_eq!(desk.token(B), desk.token(A), "kept for the second one too");

    // Forgetting it is for all of them, deleting a profile for that one alone.
    crate::connector::forget_record(&desk.store, B).unwrap();
    assert!(desk.token(A).is_some());
    adopt(&desk.store, &machines, B, "shop").unwrap();
    forget(&desk.store, &machines, B).unwrap();
    assert_eq!((desk.token(A), desk.token(B)), (None, None));
    assert!(adopt(&desk.store, &machines, B, "shop").is_none());
}

/// What the list of this computer's connector dials with takes no other profile's pairing: the copy
/// would stay after a renewal and a Forget.
#[test]
fn c40_no_profile_adopts_nothing() {
    let desk = Desk::new(&[(A, "127.0.0.1:7447")]);
    let machines = desk.machines();
    keep(&desk.store, &machines, &record_name(A), &record(b"shop")).unwrap();
    assert!(adopt(&desk.store, &machines, NO_PROFILE, "127.0.0.1:7447").is_none());
    assert_eq!(desk.token(NO_PROFILE), None);
}

/// Criterion 40, MM12: both profiles connect at once with a token due for renewal; both get
/// through and both copies hold the one successor.
#[test]
fn two_profiles_renew_one_token() {
    let shop = Shop::new(&["Laser", "Router"]);
    let clients = shop.dir.path().join("clients.json");
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&clients).unwrap()).unwrap();
    // 46 days old, whatever today is: past the renewal, before the end.
    let at = (time::OffsetDateTime::now_utc() - time::Duration::days(46))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    for client in file["clients"].as_array_mut().unwrap() {
        client["issued"] = at.clone().into();
    }
    std::fs::write(&clients, file.to_string()).unwrap();

    let address = shop.address();
    let desk = Desk::new(&[(A, &address), (B, &address)]);
    let machines = desk.machines();
    for id in [A, B] {
        desk.store
            .set(&record_name(id), &shop.record.to_bytes())
            .unwrap();
    }
    let old = desk.token(A);
    let store = Mutex::new(&desk.store);
    let gates = Gates::default();
    std::thread::scope(|scope| {
        for (id, machine) in [A, B].into_iter().zip(&shop.machines) {
            let (store, gates, address, machines) = (&store, &gates, &address, &machines);
            scope.spawn(move || {
                let name = record_name(id);
                let route = Route {
                    address,
                    default_port: 0,
                    stored: &|| stored(*store.lock().unwrap(), &name),
                    keep: &|r| keep(*store.lock().unwrap(), machines, &name, r).unwrap(),
                };
                route.open(gates, Turn::Wait, Some(*machine)).unwrap();
            });
        }
    });
    assert_eq!(desk.token(A), desk.token(B));
    assert_ne!(desk.token(A), old, "the successor replaced the token");
    let last = stored(&desk.store, &record_name(A)).unwrap();
    crate::connector_dial::test_links::first_machine(&address, 0, &last).unwrap();
}
