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
#[path = "acceptance_yccg_a0_probe_tester.rs"]
mod acceptance_yccg_a0_probe_tester;
#[path = "acceptance_yccg_a0_tester.rs"]
mod acceptance_yccg_a0_tester;
#[path = "acceptance_yccg_a1_tester.rs"]
mod acceptance_yccg_a1_tester;
#[path = "acceptance_yccg_a1_tester_start.rs"]
mod acceptance_yccg_a1_tester_start;
#[path = "acceptance_yccg_a2_tester.rs"]
mod acceptance_yccg_a2_tester;
#[path = "acceptance_yccg_a2_tester_relay.rs"]
mod acceptance_yccg_a2_tester_relay;
#[path = "acceptance_yccg_a3_tester.rs"]
mod acceptance_yccg_a3_tester;
#[path = "acceptance_yccg_a4_tester.rs"]
mod acceptance_yccg_a4_tester;
#[path = "acceptance_yccg_b1_provider_down.rs"]
mod acceptance_yccg_b1_provider_down;
#[path = "acceptance_yccg_b1_signin.rs"]
mod acceptance_yccg_b1_signin;
#[path = "acceptance_yccg_b1_slow.rs"]
mod acceptance_yccg_b1_slow;
#[path = "acceptance_yccg_b1_tester.rs"]
mod acceptance_yccg_b1_tester;
#[path = "acceptance_yccg_b1_tokens.rs"]
mod acceptance_yccg_b1_tokens;
#[path = "acceptance_yccg_b1_turn_on.rs"]
mod acceptance_yccg_b1_turn_on;
#[path = "acceptance_yccg_b2a_routes.rs"]
mod acceptance_yccg_b2a_routes;
#[path = "acceptance_yccg_b2a_scenario.rs"]
mod acceptance_yccg_b2a_scenario;
#[path = "acceptance_yccg_b2a_slow.rs"]
mod acceptance_yccg_b2a_slow;
#[path = "acceptance_yccg_b2a_tester.rs"]
mod acceptance_yccg_b2a_tester;
#[path = "acceptance_yccg_b2b_admin.rs"]
mod acceptance_yccg_b2b_admin;
#[path = "acceptance_yccg_b2b_delete.rs"]
mod acceptance_yccg_b2b_delete;
#[path = "acceptance_yccg_b2b_pages.rs"]
mod acceptance_yccg_b2b_pages;
#[path = "acceptance_yccg_b2b_tester.rs"]
mod acceptance_yccg_b2b_tester;
#[path = "acceptance_yccg_b3_tester.rs"]
mod acceptance_yccg_b3_tester;
#[path = "acceptance_yccg_b4_backup_links.rs"]
mod acceptance_yccg_b4_backup_links;
#[path = "acceptance_yccg_b4_tester.rs"]
mod acceptance_yccg_b4_tester;
#[path = "acceptance_yccg_b4b_tester.rs"]
mod acceptance_yccg_b4b_tester;
#[path = "acceptance_yccg_c1b_tester.rs"]
mod acceptance_yccg_c1b_tester;
#[path = "acceptance_yccg_d_accounts_apart.rs"]
mod acceptance_yccg_d_accounts_apart;
#[path = "acceptance_yccg_e1_logs.rs"]
mod acceptance_yccg_e1_logs;
#[path = "acceptance_yccg_e1_metrics.rs"]
mod acceptance_yccg_e1_metrics;
#[path = "acceptance_yccg_e1_settings.rs"]
mod acceptance_yccg_e1_settings;
#[path = "acceptance_yccg_e2_backup.rs"]
mod acceptance_yccg_e2_backup;
#[path = "acceptance_yccg_e2_crash.rs"]
mod acceptance_yccg_e2_crash;
#[path = "acceptance_yccg_e_tester_binary.rs"]
mod acceptance_yccg_e_tester_binary;
#[path = "acceptance_yccg_e_tester_operator_sees.rs"]
mod acceptance_yccg_e_tester_operator_sees;
#[path = "accounts_socket.rs"]
mod accounts_socket;
#[path = "admin_socket.rs"]
mod admin_socket;
#[path = "announce_socket.rs"]
mod announce_socket;
#[path = "backup_socket.rs"]
mod backup_socket;
#[path = "binary.rs"]
mod binary;
#[path = "cloud_list_markers.rs"]
mod cloud_list_markers;
#[path = "data_dir_format_1.rs"]
mod data_dir_format_1;
#[path = "delete_socket.rs"]
mod delete_socket;
#[path = "old_space.rs"]
mod old_space;
#[path = "pages_demo_c3.rs"]
mod pages_demo_c3;
#[path = "pairing_socket.rs"]
mod pairing_socket;
#[path = "probe_socket.rs"]
mod probe_socket;
#[path = "proxy_examples.rs"]
mod proxy_examples;
#[path = "proxy_harness.rs"]
mod proxy_harness;
#[path = "quota_socket.rs"]
mod quota_socket;
#[path = "relay_socket.rs"]
mod relay_socket;
#[path = "start_here.rs"]
mod start_here;
#[path = "strangers_socket.rs"]
mod strangers_socket;
#[path = "web_socket.rs"]
mod web_socket;
#[path = "yccg_b3_app_signin.rs"]
mod yccg_b3_app_signin;
#[path = "yccg_b3_sessions.rs"]
mod yccg_b3_sessions;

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
