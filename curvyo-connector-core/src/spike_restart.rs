//! SPIKE (spec bkdk stage 2, K4): today's restart on dialect text (`restart_line` over GRBL's
//! planner blocks, `modal::before`) against a restart at canonical candidates; comparison only.

use crate::modal::{self, Spindle};
use crate::restart::{PLANNER_BLOCKS, restart_line};

/// The machine state a restart rebuilds, in plain numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// X, Y and Z in work mm.
    pub position: [Option<f64>; 3],
    /// The modal feed.
    pub feed: Option<f64>,
    /// The last `S`.
    pub power: f64,
    /// 0 (`M5`), 3 or 4.
    pub spindle: u8,
    /// `M7` or `M8` in force.
    pub coolant: bool,
}

/// Today's modal state before `line` of `text`, or why it cannot be rebuilt.
///
/// # Errors
/// The rebuild's refusal in words.
pub fn modal_at(text: &str, line: u32) -> Result<View, String> {
    let m = modal::before(text, line).map_err(|e| e.text(line))?;
    Ok(View {
        position: m.position,
        feed: m.feed,
        power: m.power,
        spindle: match m.spindle {
            Spindle::Off => 0,
            Spindle::Constant => 3,
            Spindle::Dynamic => 4,
        },
        coolant: m.mist || m.flood,
    })
}

/// The comparison over every interrupted line of one text.
#[derive(Debug, Default, Clone)]
pub struct Counts {
    /// Interrupted lines compared.
    pub lines: usize,
    /// Both restart at the same line.
    pub same: usize,
    /// The candidate restart is earlier than today's.
    pub earlier: usize,
    /// The candidate restart is later than today's.
    pub later: usize,
    /// Both refuse.
    pub both_refuse: usize,
    /// Offered at a candidate where today's refuses.
    pub offered_where_refused: usize,
    /// Refused where today's offers.
    pub refused_where_offered: usize,
    /// At the same line, the typed state equals today's rebuilt state.
    pub modal_same: usize,
    /// At the same line, the states differ (first few, with the line).
    pub modal_differs: Vec<String>,
    /// How many states differed in all.
    pub modal_differ_count: usize,
    /// At an earlier line, the typed state differs from today's rebuild at that line.
    pub earlier_modal_differs: usize,
    /// Today's refusal causes, counted.
    pub today_refusals: Vec<(String, usize)>,
    /// Samples of earlier restarts: (interrupted, today, candidate).
    pub earlier_samples: Vec<(u32, u32, u32)>,
    /// Earlier restarts by the kind of block today's line lies in.
    pub earlier_by_kind: Vec<(&'static str, usize)>,
}

fn near(a: &View, b: &View) -> bool {
    let pos = a
        .position
        .iter()
        .zip(&b.position)
        .all(|(p, q)| match (p, q) {
            (Some(p), Some(q)) => (p - q).abs() < 0.0006,
            (None, None) => true,
            _ => false,
        });
    let feed = match (a.feed, b.feed) {
        (Some(p), Some(q)) => (p - q).abs() < 0.0006,
        (None, None) => true,
        _ => false,
    };
    pos && feed
        && (a.power - b.power).abs() < 1e-9
        && a.spindle == b.spindle
        && a.coolant == b.coolant
}

/// Every output line of `text` interrupted (acknowledged): today's restart line and state
/// against the candidate restart. `blocks` gives each source block's first and last output line,
/// `candidate` whether the block is a restart candidate, `typed` the typed state before a block
/// (`None`: no restart).
pub fn compare(
    text: &str,
    blocks: &[(usize, usize)],
    candidate: &[bool],
    typed: impl Fn(usize) -> Option<View>,
    kind: impl Fn(usize) -> &'static str,
) -> Counts {
    let total = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
    let mut c = Counts::default();
    for acked in 1..=total {
        c.lines += 1;
        let today_line = restart_line(text, acked, 1, PLANNER_BLOCKS);
        let today = modal_at(text, today_line);
        if let Err(cause) = &today {
            let key = cause
                .split(':')
                .next()
                .unwrap_or_default()
                .split(" line ")
                .next()
                .unwrap_or_default()
                .to_owned();
            match c.today_refusals.iter_mut().find(|(k, _)| *k == key) {
                Some((_, n)) => *n += 1,
                None => c.today_refusals.push((key, 1)),
            }
        }
        // The block that holds today's line (the planner back-off is the same), then back to the
        // nearest candidate; restart at its first line.
        let at = usize::try_from(today_line).unwrap_or(usize::MAX);
        let holder = blocks
            .iter()
            .rposition(|&(first, last)| first <= at && at <= last.max(first))
            .or_else(|| blocks.iter().rposition(|&(first, _)| first <= at));
        let found = holder.and_then(|k| (0..=k).rev().find(|&b| candidate[b]));
        let canonical = found.and_then(|b| typed(b).map(|v| (b, v)));
        match (canonical, &today) {
            (None, Err(_)) => c.both_refuse += 1,
            (None, Ok(_)) => c.refused_where_offered += 1,
            (Some(_), Err(_)) => c.offered_where_refused += 1,
            (Some((b, view)), Ok(now)) => {
                let line = u32::try_from(blocks[b].0).unwrap_or(u32::MAX);
                if line == today_line {
                    c.same += 1;
                    if near(&view, now) {
                        c.modal_same += 1;
                    } else {
                        c.modal_differ_count += 1;
                        if c.modal_differs.len() < 4 {
                            c.modal_differs
                                .push(format!("line {line}: typed {view:?} today {now:?}"));
                        }
                    }
                } else if line < today_line {
                    c.earlier += 1;
                    let k = holder.map_or("none", &kind);
                    match c.earlier_by_kind.iter_mut().find(|(n, _)| *n == k) {
                        Some((_, n)) => *n += 1,
                        None => c.earlier_by_kind.push((k, 1)),
                    }
                    if c.earlier_samples.len() < 4 {
                        c.earlier_samples.push((acked, today_line, line));
                    }
                    let then = modal_at(text, line);
                    if then.as_ref().map_or(true, |m| !near(&view, m)) {
                        c.earlier_modal_differs += 1;
                        if c.modal_differs.len() < 6 {
                            c.modal_differs.push(format!(
                                "earlier line {line} (today {today_line}): typed {view:?} today-at-line {then:?}"
                            ));
                        }
                    }
                } else {
                    c.later += 1;
                }
            }
        }
    }
    c
}
