//! The unified diff of two INI texts, the review a write shows before Confirm.

use std::fmt::Write as _;

const CONTEXT: usize = 3;

fn split(text: &str) -> Vec<&str> {
    text.split_inclusive('\n')
        .map(|l| l.strip_suffix('\n').unwrap_or(l))
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect()
}

/// A unified diff of `old` to `new` named `path`; empty when the texts are the same. A write
/// changes values in place, so the common head and tail are matched and the middle is one change.
#[must_use]
pub fn unified_diff(old: &str, new: &str, path: &str) -> String {
    if old == new {
        return String::new();
    }
    let a = split(old);
    let b = split(new);
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut out = format!("--- {path}\n+++ {path}\n");
    // One hunk per run of changed lines, kept apart where the lines between them are many.
    let a_end = a.len() - tail;
    let b_end = b.len() - tail;
    if a_end - head == b_end - head {
        let changed: Vec<usize> = (head..a_end).filter(|i| a[*i] != b[*i]).collect();
        let mut i = 0;
        while i < changed.len() {
            let mut j = i;
            while j + 1 < changed.len() && changed[j + 1] - changed[j] <= 2 * CONTEXT {
                j += 1;
            }
            hunk(
                &mut out,
                &a,
                &b,
                changed[i],
                changed[j] + 1,
                changed[i],
                changed[j] + 1,
            );
            i = j + 1;
        }
        return out;
    }
    hunk(&mut out, &a, &b, head, a_end, head, b_end);
    out
}

fn hunk(out: &mut String, a: &[&str], b: &[&str], a0: usize, a1: usize, b0: usize, b1: usize) {
    let before = a0.min(CONTEXT);
    let after = (a.len() - a1).min(CONTEXT);
    let start = a0 - before;
    let _ = writeln!(
        out,
        "@@ -{},{} +{},{} @@",
        start + 1,
        before + (a1 - a0) + after,
        b0 - before + 1,
        before + (b1 - b0) + after
    );
    for line in &a[start..a0] {
        let _ = writeln!(out, " {line}");
    }
    if a1 - a0 == b1 - b0 {
        // Same line count: the lines between two changes are context, not a change.
        for (x, y) in a[a0..a1].iter().zip(&b[b0..b1]) {
            if x == y {
                let _ = writeln!(out, " {x}");
            } else {
                let _ = writeln!(out, "-{x}\n+{y}");
            }
        }
    } else {
        for line in &a[a0..a1] {
            let _ = writeln!(out, "-{line}");
        }
        for line in &b[b0..b1] {
            let _ = writeln!(out, "+{line}");
        }
    }
    for line in &a[a1..a1 + after] {
        let _ = writeln!(out, " {line}");
    }
}
