//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0092_tester.rs"]
mod acceptance_0092_tester;
#[path = "acceptance_0095_tester.rs"]
mod acceptance_0095_tester;
#[path = "acceptance_0096_tester.rs"]
mod acceptance_0096_tester;
#[path = "acceptance_0097_tester.rs"]
mod acceptance_0097_tester;
#[path = "acceptance_0105_tester.rs"]
mod acceptance_0105_tester;
#[path = "acceptance_0116_fonts_tester.rs"]
mod acceptance_0116_fonts_tester;
#[path = "acceptance_0116_tester.rs"]
mod acceptance_0116_tester;
#[path = "acceptance_yccg_a0_tester.rs"]
mod acceptance_yccg_a0_tester;
#[path = "acceptance_yccg_b4_tester.rs"]
mod acceptance_yccg_b4_tester;
#[path = "acceptance_yccg_c1_tester.rs"]
mod acceptance_yccg_c1_tester;
#[path = "acceptance_yccg_c2_tester.rs"]
mod acceptance_yccg_c2_tester;
#[path = "backup_links.rs"]
mod backup_links;
#[path = "backups.rs"]
mod backups;
#[path = "channel_layer.rs"]
mod channel_layer;
#[path = "devices_reconcile.rs"]
mod devices_reconcile;
#[path = "devices_reconcile_machine.rs"]
mod devices_reconcile_machine;
#[path = "frames.rs"]
mod frames;
#[path = "frames_channels.rs"]
mod frames_channels;
#[path = "frames_tags.rs"]
mod frames_tags;
#[path = "library_blob.rs"]
mod library_blob;
#[path = "library_stream.rs"]
mod library_stream;
#[path = "machine_record.rs"]
mod machine_record;
#[path = "pair_slots.rs"]
mod pair_slots;
#[path = "pairing.rs"]
mod pairing;
#[path = "probe.rs"]
mod probe;
#[path = "protocol_fallback.rs"]
mod protocol_fallback;
#[path = "recovery_code.rs"]
mod recovery_code;
#[path = "relay_channels.rs"]
mod relay_channels;
#[path = "relay_delete.rs"]
mod relay_delete;
#[path = "relay_gate.rs"]
mod relay_gate;
#[path = "relay_quota.rs"]
mod relay_quota;
#[path = "relay_rules.rs"]
mod relay_rules;
#[path = "relay_tags.rs"]
mod relay_tags;
#[path = "session_timing.rs"]
mod session_timing;
#[path = "sim_channel.rs"]
mod sim_channel;
#[path = "sim_confirmation.rs"]
mod sim_confirmation;
#[path = "sim_conversion.rs"]
mod sim_conversion;
#[path = "sim_delete.rs"]
mod sim_delete;
#[path = "sim_editing.rs"]
mod sim_editing;
#[path = "sim_gate.rs"]
mod sim_gate;
#[path = "sim_join.rs"]
mod sim_join;
#[path = "sim_machine_member.rs"]
mod sim_machine_member;
#[path = "sim_membership.rs"]
mod sim_membership;
#[path = "sim_offline.rs"]
mod sim_offline;
#[path = "sim_quota.rs"]
mod sim_quota;
#[path = "sim_recovery_code.rs"]
mod sim_recovery_code;
#[path = "sim_removal.rs"]
mod sim_removal;
#[path = "sim_restore.rs"]
mod sim_restore;
#[path = "sim_restore_subset.rs"]
mod sim_restore_subset;
#[path = "sim_share_verdict.rs"]
mod sim_share_verdict;
#[path = "sim_stored_ack.rs"]
mod sim_stored_ack;
#[path = "sim_subset.rs"]
mod sim_subset;
#[path = "sim_subset_safety.rs"]
mod sim_subset_safety;
#[path = "sim_thumbnails.rs"]
mod sim_thumbnails;
#[path = "workspace_relay.rs"]
mod workspace_relay;
#[path = "workspace_session.rs"]
mod workspace_session;
#[path = "workspace_stream.rs"]
mod workspace_stream;

/// Cargo no longer finds the files of `tests/` by itself: each is listed here, in `budget.rs`
/// or as a `[[test]]` of `Cargo.toml`.
#[test]
fn every_test_file_is_in_a_test_binary() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut listed = String::from(include_str!("all.rs"));
    listed.push_str(include_str!("../Cargo.toml"));
    if let Ok(budget) = std::fs::read_to_string(tests.join("budget.rs")) {
        listed.push_str(&budget);
    }
    let Ok(entries) = std::fs::read_dir(&tests) else {
        panic!("{} is not readable", tests.display());
    };
    let mut missing = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_rust = std::path::Path::new(&name)
            .extension()
            .is_some_and(|e| e == "rs");
        let is_test_file = is_rust && name != "all.rs" && name != "budget.rs";
        if is_test_file
            && !listed.contains(&format!("\"{name}\""))
            && !listed.contains(&format!("/{name}\""))
        {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "in no test binary: {missing:?}");
}
