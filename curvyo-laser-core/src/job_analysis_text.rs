//! The analysis report as plain text (`specs/0174` J1, criterion 5): fixed layout, one fact per
//! line, so a file is compared byte for byte.

// µm and mm values here stay far below 2^52; report numbers are never fed back into a job.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::fmt::Write as _;

use crate::job_analysis::{Analysis, BIN_EDGES_MM, Tally};

fn percent(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        part / whole * 100.0
    } else {
        0.0
    }
}

fn tally_line(out: &mut String, label: &str, t: &Tally) {
    let _ = writeln!(out, "  {label:<26}{:>8} moves {:>12.3} mm", t.moves, t.mm);
}

fn minutes(seconds: f64) -> String {
    let total = seconds.round() as u64;
    format!("{seconds:.1} s ({} min {:02} s)", total / 60, total % 60)
}

fn moves_section(a: &Analysis, out: &mut String) {
    let path = a.all.mm;
    let _ = writeln!(out, "Moves");
    tally_line(out, "all moves", &a.all);
    tally_line(out, "burning (laser on)", &a.burning);
    tally_line(
        out,
        "travel (laser off)",
        &Tally {
            moves: a.rapids.moves + a.leads.moves,
            mm: a.rapids.mm + a.leads.mm,
        },
    );
    tally_line(out, "  rapid moves", &a.rapids);
    tally_line(out, "  feed moves, laser off", &a.leads);
    let _ = writeln!(
        out,
        "  split of the path length: burning {:.1} %, travel {:.1} %",
        percent(a.burning.mm, path),
        percent(a.rapids.mm + a.leads.mm, path)
    );
    let _ = writeln!(
        out,
        "  travel per burning length: {:.2}",
        if a.burning.mm > 0.0 {
            (a.rapids.mm + a.leads.mm) / a.burning.mm
        } else {
            0.0
        }
    );
    let _ = writeln!(out, "  strokes (runs of one direction): {}", a.strokes);
    if a.z_moves > 0 {
        let _ = writeln!(out, "  Z moves: {}", a.z_moves);
    }
}

fn histogram_section(a: &Analysis, out: &mut String) {
    let _ = writeln!(out, "Burning move length");
    let mut labels = Vec::new();
    let mut low = None;
    for edge in BIN_EDGES_MM {
        labels.push(match low {
            None => format!("below {edge}"),
            Some(l) => format!("{l} to {edge}"),
        });
        low = Some(edge);
    }
    labels.push(format!("above {}", BIN_EDGES_MM[BIN_EDGES_MM.len() - 1]));
    for (label, count) in labels.iter().zip(a.histogram) {
        let _ = writeln!(
            out,
            "  {label:<14}{count:>8} moves {:>6.1} %",
            percent(count as f64, a.burning.moves as f64)
        );
    }
}

fn feeds_section(a: &Analysis, out: &mut String) {
    let _ = writeln!(out, "Feeds (feed moves)");
    for (feed, t, burning) in &a.feeds {
        let _ = writeln!(out, "  F{feed:<8}{:>8} moves, {burning} burning", t.moves);
    }
    if let (Some(low), Some(high)) = (a.feeds.first(), a.feeds.last()) {
        let _ = writeln!(out, "  lowest F{}, highest F{}", low.0, high.0);
    }
}

fn scan_section(a: &Analysis, out: &mut String) {
    let Some(s) = &a.scan else {
        let _ = writeln!(out, "Scan lines: no burn along X or Y");
        return;
    };
    let axis = if s.along_x { ("X", "Y") } else { ("Y", "X") };
    let _ = writeln!(
        out,
        "Scan lines along {} (position across: {})",
        axis.0, axis.1
    );
    let _ = writeln!(out, "  lines: {}", s.lines);
    let _ = writeln!(
        out,
        "  positions: {} distinct, {} within 0.005 mm",
        s.distinct_positions, s.merged_positions
    );
    let _ = writeln!(
        out,
        "  lines with a {} delta above 0.005 mm: {}, largest {:.3} mm",
        axis.1,
        s.drifting_lines,
        s.largest_delta_um as f64 / 1000.0
    );
    match s.pitch {
        Some((pitch, agree)) => {
            let _ = writeln!(
                out,
                "  pitch: {:.3} mm ({agree} gaps agree), lines off the pitch: {}",
                pitch as f64 / 1000.0,
                s.off_pitch
            );
        }
        None => {
            let _ = writeln!(out, "  pitch: none");
        }
    }
    let _ = writeln!(out, "  {} reversals inside lines: {}", axis.0, s.reversals);
    for (i, row) in s.rows.iter().enumerate() {
        let _ = writeln!(
            out,
            "  line {:<6} {} {:>10.3} to {:>10.3}, largest delta {:.3} mm",
            i + 1,
            axis.1,
            row.start_um as f64 / 1000.0,
            row.end_um as f64 / 1000.0,
            row.delta_um as f64 / 1000.0
        );
    }
    if let Some((median, p95)) = s.line_rate {
        let _ = writeln!(
            out,
            "  program lines per second the feed asks for: median {median:.0}, 95th percentile {p95:.0}"
        );
    }
}

/// The report of `a`.
#[must_use]
pub fn report(a: &Analysis) -> String {
    let mut out = String::from("Curvyo job analysis\n");
    if a.not_read.is_empty() {
        out.push_str("Lines not read: none\n");
    } else {
        for n in &a.not_read {
            let _ = writeln!(
                out,
                "Lines not read: {} x {} (first at line {})",
                n.lines, n.word, n.first_line
            );
        }
    }
    moves_section(a, &mut out);
    histogram_section(a, &mut out);
    feeds_section(a, &mut out);
    scan_section(a, &mut out);
    let l = &a.limits;
    let _ = writeln!(
        out,
        "Estimate with acceleration {}, {} mm/s2 and rapid {}, {} mm/min (X, Y)",
        l.accel_x.get(),
        l.accel_y.get(),
        l.rapid_x.get(),
        l.rapid_y.get()
    );
    let _ = writeln!(out, "  at constant feed: {}", minutes(a.constant_s));
    let _ = writeln!(out, "  with acceleration: {}", minutes(a.planned_s));
    out
}
