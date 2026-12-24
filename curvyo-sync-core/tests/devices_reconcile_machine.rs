//! `specs/yccg-cloud` plan D2c.2 (criteria 73, 74; adrs.md §d.2.6): `reconcile` over a machine
//! room of the devices list's `machines` map. Every group device is added with its own role in
//! the device group (a group admin is the machine's owner, another device a member), the room
//! counts as switched on, a device removed from the group is removed from the room, and the
//! connector, which is no group device, is never removed.
#![allow(clippy::unwrap_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Keyring, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{DocumentId, EpochKey, IdentityKeys, wrap_epoch_key};
use curvyo_sync_core::{DeviceAction, Target, WorkspaceInput, reconcile};
use support::device;

const GROUP: DocumentId = DocumentId([0x6e; 16]);
const MACHINE: DocumentId = DocumentId([0xc0; 16]);
/// The admin device that reconciles.
const A: u8 = 1;
/// A member device of the group.
const B: u8 = 2;
/// A device the group removed.
const C: u8 = 3;
/// The connector.
const K: u8 = 9;

fn genesis(id: DocumentId, admin: &IdentityKeys) -> Entry {
    let me = admin.identity();
    let key = EpochKey::from_bytes([0x41; 32]);
    Entry::sign(
        Vec::new(),
        admin,
        Payload::Genesis {
            document_id: id,
            admins: vec![me],
            epoch0_wraps: vec![RecipientWrap {
                member: me.member,
                wrap: wrap_epoch_key(&key, 0, id, &me, [7; 32]).unwrap(),
            }],
        },
    )
    .unwrap()
}

/// `payloads` signed by `A` in a chain after the genesis of `id`.
fn room(id: DocumentId, payloads: Vec<Payload>) -> Keyring {
    let mut entries = vec![genesis(id, &device(A))];
    for payload in payloads {
        let parent = entries.last().unwrap().try_hash().unwrap();
        entries.push(Entry::sign(vec![parent], &device(A), payload).unwrap());
    }
    Keyring::replay(&entries).unwrap()
}

fn add(n: u8, role: Role) -> Payload {
    Payload::AddMember {
        identity: device(n).identity(),
        role,
        wraps: Vec::new(),
    }
}

#[test]
fn a_machine_room_admits_each_group_device_in_its_group_role_and_keeps_the_connector() {
    let group = room(
        GROUP,
        vec![
            add(B, Role::Member),
            add(C, Role::Admin),
            Payload::RemoveMember {
                member: device(C).identity().member,
            },
        ],
    );
    let machine = room(MACHINE, vec![add(K, Role::Member), add(C, Role::Member)]);
    let plans = reconcile(
        &group,
        &[WorkspaceInput {
            on: false,
            keyring: &machine,
            machine: true,
        }],
        device(A).identity().member,
    );
    assert_eq!(plans.len(), 1, "{plans:?}");
    assert_eq!(plans[0].target, Target::Workspace(MACHINE));
    assert!(!plans[0].needs_admin);
    assert_eq!(
        plans[0].actions,
        vec![
            DeviceAction::Add {
                identity: device(B).identity(),
                role: Role::Member,
            },
            DeviceAction::Remove {
                members: vec![device(C).identity().member],
            },
        ],
        "criterion 74: the removed device leaves; the connector stays"
    );
    // The same room as a switched-off workspace removes nothing of the connector either, but
    // adds nobody.
    let off = reconcile(
        &group,
        &[WorkspaceInput {
            on: false,
            keyring: &machine,
            machine: false,
        }],
        device(A).identity().member,
    );
    assert!(
        off.iter()
            .flat_map(|p| &p.actions)
            .all(|a| !matches!(a, DeviceAction::Add { .. }))
    );
}
