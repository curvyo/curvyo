//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0064.rs"]
mod acceptance_0064;
#[path = "acceptance_0118_2a_tester.rs"]
mod acceptance_0118_2a_tester;
#[path = "acceptance_0118_2b_tester.rs"]
mod acceptance_0118_2b_tester;
#[path = "acceptance_0118_2d_tester.rs"]
mod acceptance_0118_2d_tester;
#[path = "acceptance_0118_2e_tester.rs"]
mod acceptance_0118_2e_tester;
#[path = "acceptance_0132_tester.rs"]
mod acceptance_0132_tester;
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
#[path = "acceptance_3q0n_s16_tester.rs"]
mod acceptance_3q0n_s16_tester;
#[path = "acceptance_3q0n_s1_tester.rs"]
mod acceptance_3q0n_s1_tester;
#[path = "acceptance_3q0n_s4_tester.rs"]
mod acceptance_3q0n_s4_tester;
#[path = "acceptance_3q0n_s4c_tester.rs"]
mod acceptance_3q0n_s4c_tester;
#[path = "acceptance_3q0n_s5_tester.rs"]
mod acceptance_3q0n_s5_tester;
#[path = "acceptance_3q0n_s6_tester.rs"]
mod acceptance_3q0n_s6_tester;
#[path = "acceptance_3q0n_s7_tester.rs"]
mod acceptance_3q0n_s7_tester;
#[path = "acceptance_3q0n_s9_tester.rs"]
mod acceptance_3q0n_s9_tester;
#[path = "acceptance_bkdk_s1_step5_tester.rs"]
mod acceptance_bkdk_s1_step5_tester;
#[path = "acceptance_bkdk_s1b_2_tester.rs"]
mod acceptance_bkdk_s1b_2_tester;
#[path = "acceptance_bkdk_s1b_3_tester.rs"]
mod acceptance_bkdk_s1b_3_tester;
#[path = "acceptance_bkdk_s2_tester.rs"]
mod acceptance_bkdk_s2_tester;
#[path = "acceptance_bkdk_s3j_tester.rs"]
mod acceptance_bkdk_s3j_tester;
#[path = "acceptance_crx6_slice1_tester.rs"]
mod acceptance_crx6_slice1_tester;
#[path = "acceptance_crx6_slice2_tester.rs"]
mod acceptance_crx6_slice2_tester;
#[path = "acceptance_crx6_slice3_tester.rs"]
mod acceptance_crx6_slice3_tester;
#[path = "acceptance_crx6_slice4_tester.rs"]
mod acceptance_crx6_slice4_tester;
#[path = "acceptance_kf5v_tester.rs"]
mod acceptance_kf5v_tester;
#[path = "acceptance_x0k2_slice1_tester.rs"]
mod acceptance_x0k2_slice1_tester;
#[path = "acceptance_x0k2_slice2_tester.rs"]
mod acceptance_x0k2_slice2_tester;
#[path = "acceptance_x0k2_slice3_tester.rs"]
mod acceptance_x0k2_slice3_tester;
#[path = "acceptance_x0k2_slice4_tester.rs"]
mod acceptance_x0k2_slice4_tester;
#[path = "acceptance_x0k2_slice6_tester.rs"]
mod acceptance_x0k2_slice6_tester;
#[path = "acceptance_x0k2_slice7_tester.rs"]
mod acceptance_x0k2_slice7_tester;
#[path = "addons_qg91.rs"]
mod addons_qg91;
#[path = "calibrate_3q0n_s11.rs"]
mod calibrate_3q0n_s11;
#[path = "canonical_bkdk.rs"]
mod canonical_bkdk;
#[path = "canonical_continue_bkdk.rs"]
mod canonical_continue_bkdk;
#[path = "change_guide_3q0n_s7.rs"]
mod change_guide_3q0n_s7;
#[path = "change_plans_3q0n_s7.rs"]
mod change_plans_3q0n_s7;
#[path = "change_safety_3q0n_s7.rs"]
mod change_safety_3q0n_s7;
#[path = "changer_member_resume_3q0n_s9.rs"]
mod changer_member_resume_3q0n_s9;
#[path = "chunk_assembly.rs"]
mod chunk_assembly;
#[path = "config_0177.rs"]
mod config_0177;
#[path = "confirming_machine.rs"]
mod confirming_machine;
#[path = "continue_job_x0k2.rs"]
mod continue_job_x0k2;
#[path = "duet_3q0n_s10c.rs"]
mod duet_3q0n_s10c;
#[path = "edit_0177.rs"]
mod edit_0177;
#[path = "end_reasons_yccg_d1.rs"]
mod end_reasons_yccg_d1;
#[path = "exit_after_job_yccg_d1.rs"]
mod exit_after_job_yccg_d1;
#[path = "family_bkdk_s3j.rs"]
mod family_bkdk_s3j;
#[path = "family_bkdk_s4.rs"]
mod family_bkdk_s4;
#[path = "fire_3q0n_s12.rs"]
mod fire_3q0n_s12;
#[path = "focus_0118.rs"]
mod focus_0118;
#[path = "frame_0118.rs"]
mod frame_0118;
#[path = "frame_loop_0140.rs"]
mod frame_loop_0140;
#[path = "frame_power_0140.rs"]
mod frame_power_0140;
#[path = "golden_0169.rs"]
mod golden_0169;
#[path = "golden_0174.rs"]
mod golden_0174;
#[path = "golden_admin_0128.rs"]
mod golden_admin_0128;
#[path = "golden_canonical_bkdk.rs"]
mod golden_canonical_bkdk;
#[path = "golden_continue_x0k2.rs"]
mod golden_continue_x0k2;
#[path = "golden_fixed_crx6.rs"]
mod golden_fixed_crx6;
#[path = "golden_list_0132.rs"]
mod golden_list_0132;
#[path = "golden_machine_config_bkdk.rs"]
mod golden_machine_config_bkdk;
#[path = "golden_messages.rs"]
mod golden_messages;
#[path = "golden_meter_zxzg.rs"]
mod golden_meter_zxzg;
#[path = "golden_restart_0118.rs"]
mod golden_restart_0118;
#[path = "golden_service_zxzg.rs"]
mod golden_service_zxzg;
#[path = "golden_tool_table_cac8.rs"]
mod golden_tool_table_cac8;
#[path = "golden_yccg_d1.rs"]
mod golden_yccg_d1;
#[path = "golden_yccg_d2c.rs"]
mod golden_yccg_d2c;
#[path = "hand_pins_bkdk_s2b.rs"]
mod hand_pins_bkdk_s2b;
#[path = "handshake.rs"]
mod handshake;
#[path = "home_0118.rs"]
mod home_0118;
#[path = "hook_arm_3q0n_s6.rs"]
mod hook_arm_3q0n_s6;
#[path = "job_list_0132.rs"]
mod job_list_0132;
#[path = "jog_0118.rs"]
mod jog_0118;
#[path = "jog_3q0n_s4.rs"]
mod jog_3q0n_s4;
#[path = "jog_3q0n_s4_c7.rs"]
mod jog_3q0n_s4_c7;
#[path = "jog_devices_3q0n_s5.rs"]
mod jog_devices_3q0n_s5;
#[path = "linuxcnc_ini_3q0n_s10a.rs"]
mod linuxcnc_ini_3q0n_s10a;
#[path = "linuxcnc_machine_bkdk.rs"]
mod linuxcnc_machine_bkdk;
#[path = "locks_3q0n_s2.rs"]
mod locks_3q0n_s2;
#[path = "machine_config_bkdk.rs"]
mod machine_config_bkdk;
#[path = "machine_controls_0161.rs"]
mod machine_controls_0161;
#[path = "machine_db_cac8.rs"]
mod machine_db_cac8;
#[path = "mill_pair_x0k2_slice8.rs"]
mod mill_pair_x0k2_slice8;
#[path = "no_home_x0k2_slice4.rs"]
mod no_home_x0k2_slice4;
#[path = "one_decoder_0177.rs"]
mod one_decoder_0177;
#[path = "outputs_connector_bkdk.rs"]
mod outputs_connector_bkdk;
#[path = "owner_rule_0128.rs"]
mod owner_rule_0128;
#[path = "pause_pending_0133.rs"]
mod pause_pending_0133;
#[path = "points_3q0n_s4c.rs"]
mod points_3q0n_s4c;
#[path = "probe_3q0n_s16.rs"]
mod probe_3q0n_s16;
#[path = "require_home_0169.rs"]
mod require_home_0169;
#[path = "restart_0118.rs"]
mod restart_0118;
#[path = "settings_fv64.rs"]
mod settings_fv64;
#[path = "smoothie_3q0n_s10b.rs"]
mod smoothie_3q0n_s10b;
#[path = "state_machine.rs"]
mod state_machine;
#[path = "stopped_at_3q0n_s9.rs"]
mod stopped_at_3q0n_s9;
#[path = "translate_config_bkdk.rs"]
mod translate_config_bkdk;

#[path = "acceptance_cac8_slice3_tester.rs"]
mod acceptance_cac8_slice3_tester;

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
#[path = "reference_marks_x0k2_slice7.rs"]
mod reference_marks_x0k2_slice7;
#[path = "tool_table_cac8.rs"]
mod tool_table_cac8;
#[path = "tool_x0k2_slice3.rs"]
mod tool_x0k2_slice3;
#[path = "two_points_x0k2_slice6.rs"]
mod two_points_x0k2_slice6;
#[path = "workpiece_x0k2_slice2.rs"]
mod workpiece_x0k2_slice2;

#[path = "acceptance_bkdk_s1b_4_tester.rs"]
mod acceptance_bkdk_s1b_4_tester;

#[path = "acceptance_bkdk_s1b_5_tester.rs"]
mod acceptance_bkdk_s1b_5_tester;
#[path = "acceptance_bkdk_s1b_6_tester.rs"]
mod acceptance_bkdk_s1b_6_tester;
#[path = "acceptance_bkdk_s1b_r3_tester.rs"]
mod acceptance_bkdk_s1b_r3_tester;

#[path = "acceptance_bkdk_s2b_wire_tester.rs"]
mod acceptance_bkdk_s2b_wire_tester;
#[path = "acceptance_bkdk_s4_tester.rs"]
mod acceptance_bkdk_s4_tester;
#[path = "bkdk_s4_fix2_continue_laser.rs"]
mod bkdk_s4_fix2_continue_laser;
#[path = "bkdk_s4_fix2_wire_additive.rs"]
mod bkdk_s4_fix2_wire_additive;
#[path = "envelope_0177.rs"]
mod envelope_0177;
#[path = "scope_0177.rs"]
mod scope_0177;

#[path = "acceptance_0140_tester.rs"]
mod acceptance_0140_tester;
