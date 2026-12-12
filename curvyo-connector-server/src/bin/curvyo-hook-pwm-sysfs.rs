//! The shipped hook `pwm-sysfs` (ADR gy9m R9), installed as
//! `/usr/lib/curvyo-connector/hooks/pwm-sysfs`: sets one Linux PWM channel from the hook's
//! variables. An optional first argument is the sysfs root (tests); the connector passes none.

use std::path::PathBuf;
use std::process::ExitCode;

use curvyo_connector_io::hooks::pwm_sysfs::{SYSFS_PWM, run};

fn main() -> ExitCode {
    let root = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from(SYSFS_PWM), PathBuf::from);
    let vars: Vec<(String, String)> = std::env::vars().collect();
    match run(&root, &vars) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, reason)) => {
            eprintln!("pwm-sysfs: {reason}");
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
    }
}
