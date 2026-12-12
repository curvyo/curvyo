//! The shipped hook `pwm-sysfs` (ADR gy9m R9; criterion 56): drives one channel of a Linux PWM
//! chip under `/sys/class/pwm` (or a stand-in root for tests) from the hook's variables.
//! Exit 0 done, 2 for bad variables or arguments, 3 for a failed write.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The default sysfs root.
pub const SYSFS_PWM: &str = "/sys/class/pwm";

/// Exit code for bad variables or arguments.
pub const BAD_INPUT: i32 = 2;
/// Exit code for a failed write.
pub const WRITE_FAILED: i32 = 3;

/// The run's result: the exit code and the reason for stderr.
pub type Run = Result<(), (i32, String)>;

fn var<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
    vars.iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn write(path: &Path, value: &str) -> Run {
    std::fs::write(path, value).map_err(|e| {
        (
            WRITE_FAILED,
            format!("cannot write {}: {e}", path.display()),
        )
    })
}

/// Runs the hook against the PWM files under `root` with the environment `vars`.
///
/// # Errors
/// The exit code and the reason.
pub fn run(root: &Path, vars: &[(String, String)]) -> Run {
    let bad = |what: &str| (BAD_INPUT, format!("bad {what}"));
    let args: Vec<u64> = var(vars, "CURVYO_ARGS")
        .ok_or_else(|| bad("CURVYO_ARGS"))?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| bad("CURVYO_ARGS"))?;
    let [chip, channel, period] = args[..] else {
        return Err(bad("CURVYO_ARGS: chip, channel, period in ns"));
    };
    if period == 0 {
        return Err(bad("period"));
    }
    let chip_dir = root.join(format!("pwmchip{chip}"));
    let pwm: PathBuf = chip_dir.join(format!("pwm{channel}"));
    match var(vars, "CURVYO_EVENT") {
        Some("start") => export(&chip_dir, &pwm, channel),
        Some("set") => {
            let value: u64 = var(vars, "CURVYO_VALUE")
                .and_then(|v| v.parse().ok())
                .filter(|v| *v <= 100)
                .ok_or_else(|| bad("CURVYO_VALUE"))?;
            write(&pwm.join("duty_cycle"), "0")?;
            write(&pwm.join("period"), &period.to_string())?;
            write(&pwm.join("duty_cycle"), &(period * value / 100).to_string())?;
            write(&pwm.join("enable"), if value > 0 { "1" } else { "0" })
        }
        Some("end") => {
            write(&pwm.join("duty_cycle"), "0")?;
            write(&pwm.join("enable"), "0")
        }
        _ => Err(bad("CURVYO_EVENT")),
    }
}

/// Exports the channel when its folder is missing and waits up to 1 s for it.
fn export(chip_dir: &Path, pwm: &Path, channel: u64) -> Run {
    if pwm.is_dir() {
        return Ok(());
    }
    write(&chip_dir.join("export"), &channel.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(1);
    while !pwm.is_dir() {
        if Instant::now() >= deadline {
            return Err((WRITE_FAILED, format!("{} did not appear", pwm.display())));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}
