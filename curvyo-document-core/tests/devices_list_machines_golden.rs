//! The golden `devices_list_machines.bin` (`specs/yccg-cloud` adrs.md §d.3, review S8): a format 1
//! devices list with the `machines` map, one entry with its genesis pin and profiles, one written
//! without a pin. Regenerate with `UPDATE_YCCG_D_FIXTURES=1`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{DEVICES_LIST_FORMAT_VERSION, DevicesList};

const A: [u8; 32] = [0xa1; 32];
const PINNED: [u8; 16] = [0xc1; 16];
const UNPINNED: [u8; 16] = [0xc0; 16];
const GENESIS: [u8; 32] = [0x9e; 32];

fn fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/devices_list_machines.bin")
}

#[test]
fn golden_devices_list_machines_reads_with_its_genesis_pin() {
    let path = fixture();
    if std::env::var_os("UPDATE_YCCG_D_FIXTURES").is_some() {
        let list = DevicesList::new(1);
        list.set_label(A, "Workshop").unwrap();
        list.set_machine(
            PINNED,
            "Laser PC",
            Some(GENESIS),
            &["p-1".into(), "p-2".into()],
        )
        .unwrap();
        list.set_machine(UNPINNED, "Plotter", None, &[]).unwrap();
        std::fs::write(&path, list.snapshot().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(DEVICES_LIST_FORMAT_VERSION, 1);
    let list = DevicesList::from_snapshot(5, &bytes).unwrap();
    let machines = list.machines();
    assert_eq!(machines.len(), 2);
    assert_eq!(machines[0].room, UNPINNED);
    assert_eq!(machines[0].label, "Plotter");
    assert_eq!(
        machines[0].genesis, None,
        "an entry without a pin reads as unpinned"
    );
    assert_eq!(machines[1].room, PINNED);
    assert_eq!(machines[1].label, "Laser PC");
    assert_eq!(
        machines[1].profiles,
        vec!["p-1".to_owned(), "p-2".to_owned()]
    );
    assert_eq!(machines[1].genesis, Some(GENESIS));
    assert_eq!(list.machine_of_profile("p-2"), Some(PINNED));
    assert_eq!(list.label(&A).as_deref(), Some("Workshop"));
}
