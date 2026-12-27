//! The words and numbers the CNC view writes (`specs/0161-cnc-output` UX 6, 7, 18.4): counts,
//! durations, tool lines and the play readout.

use curvyo_cnc_core::{FluteForm, OpKind, Tool, ToolKind, number};
use serde_json::{Value, json};

use super::draw::head_at;
use super::job::CncJobView;

/// "1 item", "3 items".
pub(super) fn items(n: usize) -> String {
    if n == 1 {
        "1 item".to_owned()
    } else {
        format!("{n} items")
    }
}

/// "7 min 40 s", "12 s".
pub(in crate::session) fn duration(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a run time is finite and positive, far below u64::MAX seconds
    let s = seconds.max(0.0).ceil() as u64;
    match (s / 60, s % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

/// `n` with a comma every three digits.
pub(super) fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The flute words of a tool's folded line (`specs/hhhm-cnc-materials` UX 5): "2 flutes, upcut,
/// no centre cut"; a V-bit and a drill name their flutes only when they are not 2.
fn flute_words(t: &Tool) -> Option<String> {
    let mut words = Vec::new();
    if matches!(t.kind, ToolKind::Flat | ToolKind::Ball) || t.flutes.get() != 2 {
        let n = t.flutes.get();
        words.push(format!("{n} flute{}", if n == 1 { "" } else { "s" }));
    }
    match t.flute_form {
        FluteForm::Straight => {}
        FluteForm::SpiralUp => words.push("upcut".to_owned()),
        FluteForm::SpiralDown => words.push("downcut".to_owned()),
    }
    if t.kind == ToolKind::Flat && !t.centre_cutting {
        words.push("no centre cut".to_owned());
    }
    (!words.is_empty()).then(|| words.join(", "))
}

/// A tool's folded line: its flutes, feed, speed and step-down (a V-bit its angle and tip, a
/// drill its plunge).
pub(in crate::session) fn tool_line(t: &Tool) -> String {
    let flutes = flute_words(t);
    if t.kind == ToolKind::VBit {
        let head = format!("{}°", t.angle.get());
        let head = flutes.map_or(head.clone(), |f| format!("{head} · {f}"));
        return format!(
            "{head} · tip {} mm · {} mm/min · {} rpm",
            number(t.tip.get()),
            number(t.feed.get()),
            grouped(t.rpm.get())
        );
    }
    if t.kind == ToolKind::Drill {
        let head = flutes.map_or_else(String::new, |f| format!("{f} · "));
        return format!(
            "{head}{} mm/min plunge · {} rpm",
            number(t.plunge.get()),
            grouped(t.rpm.get())
        );
    }
    format!(
        "{} · {} mm/min · {} rpm · {} mm down",
        flutes.unwrap_or_default(),
        number(t.feed.get()),
        grouped(t.rpm.get()),
        number(t.step_down.get())
    )
}

/// " · peck 2 of 3" while the head at move `index` is in a Drill (UX 18.4), else empty.
fn peck_text(job: &CncJobView, index: usize) -> String {
    let moves = &job.job.moves;
    let Some(op) = moves.get(index).map(|m| m.operation) else {
        return String::new();
    };
    if job.kinds.get(op) != Some(&OpKind::Drill) {
        return String::new();
    }
    let peck = moves[..=index]
        .iter()
        .rev()
        .take_while(|m| m.operation == op)
        .find(|m| m.pass > 0)
        .map_or(1, |m| m.pass);
    let of = job.job.reports.get(op).map_or(1, |r| r.passes);
    format!(" · peck {peck} of {of}")
}

/// The total: "About 7 min 40 s", then " + 2 tool changes" (criterion 77: the planner counts
/// the moves only).
pub(super) fn total_time(job: &CncJobView) -> String {
    let time = format!("About {}", duration(job.total.get()));
    match job.job.changes() {
        0 => time,
        1 => format!("{time} + 1 tool change"),
        n => format!("{time} + {n} tool changes"),
    }
}

/// The play readout at `t` seconds (UX 7, 18.4): "2 min 3 s of 7 min 40 s · Z −5.00 mm", with
/// " · peck 2 of 3" while the head is in a Drill.
pub(in crate::session) fn play_readout(job: &CncJobView, t: Option<f64>) -> Value {
    let total = job.total.get();
    let t = t.unwrap_or(total).clamp(0.0, total);
    let head = head_at(job, t);
    let z = head.map_or_else(
        || job.job.moves.last().map_or(0.0, |m| m.to.z()),
        |(_, w)| w.z(),
    );
    let peck = head.map_or_else(String::new, |(index, _)| peck_text(job, index));
    // Criterion 154: the readout names the pass the head is in, "Pocket 1, Edge".
    let pass = head
        .and_then(|(index, _)| job.job.moves.get(index))
        .and_then(|m| job.labels.get(m.operation).cloned().flatten())
        .map_or_else(String::new, |label| format!(" · {label}"));
    let z_text = format!("{z:.2}").replace('-', "−");
    json!({
        "position": t,
        "length": total,
        "text": format!("{} of {} · Z {z_text} mm{peck}{pass}", duration(t), duration(total)),
    })
}

/// `n` with the noun `one` or `many`.
pub(super) fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_the_ux_notes_write_them() {
        assert_eq!(duration(460.0), "7 min 40 s");
        assert_eq!(duration(12.0), "12 s");
        assert_eq!(grouped(12_000), "12,000");
        assert_eq!(
            tool_line(&Tool::default_with_id("t")),
            "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down"
        );
    }
}
