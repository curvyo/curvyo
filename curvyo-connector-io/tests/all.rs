//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0064_q.rs"]
mod acceptance_0064_q;
#[path = "acceptance_0118_2a_tester.rs"]
mod acceptance_0118_2a_tester;
#[path = "acceptance_0118_2b_tester.rs"]
mod acceptance_0118_2b_tester;
#[path = "acceptance_0118_2d_tester.rs"]
mod acceptance_0118_2d_tester;
#[path = "acceptance_0118_2e_tester.rs"]
mod acceptance_0118_2e_tester;
#[path = "acceptance_0118_tester.rs"]
mod acceptance_0118_tester;
#[path = "acceptance_0127_tester.rs"]
mod acceptance_0127_tester;
#[path = "acceptance_0131_tester.rs"]
mod acceptance_0131_tester;
#[path = "acceptance_0132_tester.rs"]
mod acceptance_0132_tester;
#[path = "acceptance_0133_tester.rs"]
mod acceptance_0133_tester;
#[path = "acceptance_0134_tester.rs"]
mod acceptance_0134_tester;
#[path = "acceptance_0140_tester.rs"]
mod acceptance_0140_tester;
#[path = "acceptance_0142_tester.rs"]
mod acceptance_0142_tester;
#[path = "acceptance_0173_tester.rs"]
mod acceptance_0173_tester;
#[path = "acceptance_0177_tester.rs"]
mod acceptance_0177_tester;
#[path = "acceptance_3q0n_s10a_tester.rs"]
mod acceptance_3q0n_s10a_tester;
#[path = "acceptance_3q0n_s10bc_tester.rs"]
mod acceptance_3q0n_s10bc_tester;
#[path = "acceptance_3q0n_s11_tester.rs"]
mod acceptance_3q0n_s11_tester;
#[path = "acceptance_3q0n_s12_tester.rs"]
mod acceptance_3q0n_s12_tester;
#[path = "acceptance_3q0n_s14_tester.rs"]
mod acceptance_3q0n_s14_tester;
#[path = "acceptance_3q0n_s16_tester.rs"]
mod acceptance_3q0n_s16_tester;
#[path = "acceptance_3q0n_s1_tester.rs"]
mod acceptance_3q0n_s1_tester;
#[path = "acceptance_3q0n_s2_tester.rs"]
mod acceptance_3q0n_s2_tester;
#[path = "acceptance_3q0n_s4_tester.rs"]
mod acceptance_3q0n_s4_tester;
#[path = "acceptance_3q0n_s4b_tester.rs"]
mod acceptance_3q0n_s4b_tester;
#[path = "acceptance_3q0n_s4c_tester.rs"]
mod acceptance_3q0n_s4c_tester;
#[path = "acceptance_3q0n_s7_tester.rs"]
mod acceptance_3q0n_s7_tester;
#[path = "acceptance_3q0n_s9_tester.rs"]
mod acceptance_3q0n_s9_tester;
#[path = "acceptance_bkdk_s1_step6_tester.rs"]
mod acceptance_bkdk_s1_step6_tester;
#[path = "acceptance_bkdk_s1b_2_tester.rs"]
mod acceptance_bkdk_s1b_2_tester;
#[path = "acceptance_bkdk_s1b_6_tester.rs"]
mod acceptance_bkdk_s1b_6_tester;
#[path = "acceptance_bkdk_s1b_nofallback_gaps_tester.rs"]
mod acceptance_bkdk_s1b_nofallback_gaps_tester;
#[path = "acceptance_bkdk_s2_tester.rs"]
mod acceptance_bkdk_s2_tester;
#[path = "acceptance_bkdk_s2b_e2e.rs"]
mod acceptance_bkdk_s2b_e2e;
#[path = "acceptance_bkdk_s3j_tester.rs"]
mod acceptance_bkdk_s3j_tester;
#[path = "acceptance_crx6_slice1_tester.rs"]
mod acceptance_crx6_slice1_tester;
#[path = "acceptance_crx6_slice2_tester.rs"]
mod acceptance_crx6_slice2_tester;
#[path = "acceptance_crx6_slice4_tester.rs"]
mod acceptance_crx6_slice4_tester;
#[path = "acceptance_x0k2_slice2_tester.rs"]
mod acceptance_x0k2_slice2_tester;
#[path = "acceptance_x0k2_slice4_tester.rs"]
mod acceptance_x0k2_slice4_tester;
#[path = "acceptance_yccg_d_tester.rs"]
mod acceptance_yccg_d_tester;
#[path = "announce_0177.rs"]
mod announce_0177;
#[path = "avahi_0173.rs"]
mod avahi_0173;
#[path = "avahi_browse_0173.rs"]
mod avahi_browse_0173;
#[path = "calibrate_3q0n_s11.rs"]
mod calibrate_3q0n_s11;
#[path = "controller_kind_guard.rs"]
mod controller_kind_guard;
#[path = "crx6_fixed.rs"]
mod crx6_fixed;
#[path = "crx6_setup.rs"]
mod crx6_setup;
#[path = "duet_3q0n_s10c.rs"]
mod duet_3q0n_s10c;
#[path = "duet_jobs_bkdk_s3j.rs"]
mod duet_jobs_bkdk_s3j;
#[path = "end_to_end.rs"]
mod end_to_end;
#[path = "enrol_cloud.rs"]
mod enrol_cloud;
#[path = "fire_3q0n_s12.rs"]
mod fire_3q0n_s12;
#[path = "fluidnc_virtual_bkdk_s4.rs"]
mod fluidnc_virtual_bkdk_s4;
#[path = "focus_hub.rs"]
mod focus_hub;
#[path = "frame_hub.rs"]
mod frame_hub;
#[path = "frame_loop_hub_0140.rs"]
mod frame_loop_hub_0140;
#[path = "frame_power_hub_0140.rs"]
mod frame_power_hub_0140;
#[path = "frame_service_0118.rs"]
mod frame_service_0118;
#[path = "golden_frames.rs"]
mod golden_frames;
#[path = "grbl_continue_bkdk_s1b.rs"]
mod grbl_continue_bkdk_s1b;
#[path = "grbl_continue_x0k2.rs"]
mod grbl_continue_x0k2;
#[path = "grbl_controls_0161.rs"]
mod grbl_controls_0161;
#[path = "grbl_focus.rs"]
mod grbl_focus;
#[path = "grbl_frame.rs"]
mod grbl_frame;
#[path = "grbl_frame_loop_0140.rs"]
mod grbl_frame_loop_0140;
#[path = "grbl_frame_power_0140.rs"]
mod grbl_frame_power_0140;
#[path = "grbl_hold_budget_0161.rs"]
mod grbl_hold_budget_0161;
#[path = "grbl_home.rs"]
mod grbl_home;
#[path = "grbl_home_first.rs"]
mod grbl_home_first;
#[path = "grbl_homing_cap.rs"]
mod grbl_homing_cap;
#[path = "grbl_hub.rs"]
mod grbl_hub;
#[path = "grbl_jog.rs"]
mod grbl_jog;
#[path = "grbl_mill_marks_x0k2.rs"]
mod grbl_mill_marks_x0k2;
#[path = "grbl_no_home_x0k2.rs"]
mod grbl_no_home_x0k2;
#[path = "grbl_pause_homing.rs"]
mod grbl_pause_homing;
#[path = "grbl_pins_bkdk_s2b.rs"]
mod grbl_pins_bkdk_s2b;
#[path = "grbl_pty_end_to_end.rs"]
mod grbl_pty_end_to_end;
#[path = "grbl_pty_focus_exit.rs"]
mod grbl_pty_focus_exit;
#[path = "grbl_pty_homing_cap.rs"]
mod grbl_pty_homing_cap;
#[path = "grbl_pty_pause_homing.rs"]
mod grbl_pty_pause_homing;
#[path = "grbl_pty_refused_m6_3q0n.rs"]
mod grbl_pty_refused_m6_3q0n;
#[path = "grbl_read_settings_0174.rs"]
mod grbl_read_settings_0174;
#[path = "grbl_reference_marks_x0k2.rs"]
mod grbl_reference_marks_x0k2;
#[path = "grbl_replies.rs"]
mod grbl_replies;
#[path = "grbl_restart.rs"]
mod grbl_restart;
#[path = "grbl_safety.rs"]
mod grbl_safety;
#[path = "grbl_safety_review.rs"]
mod grbl_safety_review;
#[path = "grbl_streaming.rs"]
mod grbl_streaming;
#[path = "grbl_tcp_0173.rs"]
mod grbl_tcp_0173;
#[path = "grbl_tool_state_0161.rs"]
mod grbl_tool_state_0161;
#[path = "grbl_travel_0131.rs"]
mod grbl_travel_0131;
#[path = "grbl_two_points_x0k2.rs"]
mod grbl_two_points_x0k2;
#[path = "grbl_virtual_cnc.rs"]
mod grbl_virtual_cnc;
#[path = "grbl_workpiece_x0k2.rs"]
mod grbl_workpiece_x0k2;
#[path = "grbl_write_settings_3q0n.rs"]
mod grbl_write_settings_3q0n;
#[path = "hardening_yccg_d1.rs"]
mod hardening_yccg_d1;
#[path = "home_fake.rs"]
mod home_fake;
#[path = "hook_arm_3q0n_s6.rs"]
mod hook_arm_3q0n_s6;
#[path = "hooks_qg91.rs"]
mod hooks_qg91;
#[path = "hpgl_pty_0159.rs"]
mod hpgl_pty_0159;
#[path = "hpgl_stream_budget.rs"]
mod hpgl_stream_budget;
#[path = "hub_addons_qg91.rs"]
mod hub_addons_qg91;
#[path = "hub_held_bkdk_s2b.rs"]
mod hub_held_bkdk_s2b;
#[path = "hub_outputs_bkdk.rs"]
mod hub_outputs_bkdk;
#[path = "hub_pins_bkdk_s2b.rs"]
mod hub_pins_bkdk_s2b;
#[path = "job_completes.rs"]
mod job_completes;
#[path = "job_completes_cloud.rs"]
mod job_completes_cloud;
#[path = "job_completes_cloud_d2c.rs"]
mod job_completes_cloud_d2c;
#[path = "job_flow.rs"]
mod job_flow;
#[path = "job_list_0132.rs"]
mod job_list_0132;
#[path = "jog_3q0n_s4.rs"]
mod jog_3q0n_s4;
#[path = "jog_3q0n_s4_c7.rs"]
mod jog_3q0n_s4_c7;
#[path = "jog_hub.rs"]
mod jog_hub;
#[path = "jog_service_0118.rs"]
mod jog_service_0118;
#[path = "launch_0169.rs"]
mod launch_0169;
#[path = "linuxcnc_3q0n_s10a.rs"]
mod linuxcnc_3q0n_s10a;
#[path = "linuxcnc_bkdk_s1.rs"]
mod linuxcnc_bkdk_s1;
#[path = "local_setup_0169.rs"]
mod local_setup_0169;
#[path = "locks_3q0n_s2.rs"]
mod locks_3q0n_s2;
#[path = "loop_3q0n_s14.rs"]
mod loop_3q0n_s14;
#[path = "machine_config_bkdk.rs"]
mod machine_config_bkdk;
#[path = "path_legs_3q0n_s4b.rs"]
mod path_legs_3q0n_s4b;
#[path = "plotter_send_0159.rs"]
mod plotter_send_0159;
#[path = "points_3q0n_s4c.rs"]
mod points_3q0n_s4c;
#[path = "points_hub_3q0n_s4c.rs"]
mod points_hub_3q0n_s4c;
#[path = "probe_3q0n_s16.rs"]
mod probe_3q0n_s16;
#[path = "probe_modal_3q0n_s16.rs"]
mod probe_modal_3q0n_s16;
#[path = "protocol_two_0177.rs"]
mod protocol_two_0177;
#[path = "require_home_notice_bkdk_s3j.rs"]
mod require_home_notice_bkdk_s3j;
#[path = "restart_hub.rs"]
mod restart_hub;
#[path = "rotation_cloud.rs"]
mod rotation_cloud;
#[path = "send_file_bkdk_s1b.rs"]
mod send_file_bkdk_s1b;
#[path = "send_tracked.rs"]
mod send_tracked;
#[path = "server_behaviour.rs"]
mod server_behaviour;
#[path = "service_days_zxzg.rs"]
mod service_days_zxzg;
#[path = "service_hub_zxzg.rs"]
mod service_hub_zxzg;
#[path = "service_meter_zxzg.rs"]
mod service_meter_zxzg;
#[path = "service_pty_0128.rs"]
mod service_pty_0128;
#[path = "service_roles_0128.rs"]
mod service_roles_0128;
#[path = "service_roles_zxzg.rs"]
mod service_roles_zxzg;
#[path = "service_setup_0128.rs"]
mod service_setup_0128;
#[path = "shutdown_0169.rs"]
mod shutdown_0169;
#[path = "smoothie_3q0n_s10b.rs"]
mod smoothie_3q0n_s10b;
#[path = "smoothie_jobs_bkdk_s3j.rs"]
mod smoothie_jobs_bkdk_s3j;
#[path = "smoothie_pty_bkdk_s3j.rs"]
mod smoothie_pty_bkdk_s3j;
#[path = "test_run_3q0n_s4b.rs"]
mod test_run_3q0n_s4b;
#[path = "tool_change_3q0n_s7.rs"]
mod tool_change_3q0n_s7;
#[path = "tool_change_3q0n_s9.rs"]
mod tool_change_3q0n_s9;
#[path = "tool_table_cac8.rs"]
mod tool_table_cac8;
#[path = "trust.rs"]
mod trust;
#[path = "watch_service_zxzg.rs"]
mod watch_service_zxzg;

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
#[path = "acceptance_bkdk_s2b_tester.rs"]
mod acceptance_bkdk_s2b_tester;
#[path = "acceptance_bkdk_s4_c12_tester.rs"]
mod acceptance_bkdk_s4_c12_tester;
#[path = "acceptance_cac8_s4_tester.rs"]
mod acceptance_cac8_s4_tester;
#[path = "client_machine_0177.rs"]
mod client_machine_0177;
#[path = "cloud_machines_0177.rs"]
mod cloud_machines_0177;
#[path = "local_edit_0177.rs"]
mod local_edit_0177;
#[path = "machine_set_0177.rs"]
mod machine_set_0177;
#[path = "machines_0177.rs"]
mod machines_0177;
#[path = "ports_0177.rs"]
mod ports_0177;
#[path = "review_0177.rs"]
mod review_0177;
#[path = "running_file_0177.rs"]
mod running_file_0177;
#[path = "state_dir_0177.rs"]
mod state_dir_0177;
