//! The virtual GRBL's probe (`specs/0161-cnc-output` criterion 78, `adrs.md` CN29): a plate whose
//! top lies at a machine Z, touched when the tool reaches it; `G38.2` to `G38.5` stop where the
//! probe's state changes, as GRBL 1.1's `mc_probe_cycle` does.

/// One of GRBL 1.1's probe moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeKind {
    /// `G38.2` and `G38.3` seek contact; `G38.4` and `G38.5` seek its loss.
    pub toward: bool,
    /// `G38.2` and `G38.4` raise alarm 5 when nothing changes within the move.
    pub alarm: bool,
}

impl ProbeKind {
    /// The kind of `G38.<n>` given in tenths (382 to 385).
    #[must_use]
    pub fn of(tenths: i64) -> Option<Self> {
        match tenths {
            382 => Some(Self {
                toward: true,
                alarm: true,
            }),
            383 => Some(Self {
                toward: true,
                alarm: false,
            }),
            384 => Some(Self {
                toward: false,
                alarm: true,
            }),
            385 => Some(Self {
                toward: false,
                alarm: false,
            }),
            _ => None,
        }
    }
}

/// Where a probe move ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeEnd {
    /// The machine point it stops at.
    pub at: [f64; 3],
    /// Whether the probe's state changed.
    pub contact: bool,
}

/// Whether the probe touches the plate at machine Z `plate` at `z`; never without a plate.
fn touches(z: f64, plate: Option<f64>) -> bool {
    plate.is_some_and(|p| z <= p + 1e-9)
}

/// The move of `kind` from `from` to `target` over a plate at machine Z `plate`: `None` when the
/// probe is already in the state it seeks (alarm 4).
#[must_use]
pub fn probe(
    kind: ProbeKind,
    from: [f64; 3],
    target: [f64; 3],
    plate: Option<f64>,
) -> Option<ProbeEnd> {
    if touches(from[2], plate) == kind.toward {
        return None;
    }
    let miss = ProbeEnd {
        at: target,
        contact: false,
    };
    let Some(p) = plate else {
        return Some(miss);
    };
    if touches(target[2], plate) != kind.toward {
        return Some(miss);
    }
    let t = (p - from[2]) / (target[2] - from[2]);
    let mut at = [0.0; 3];
    for axis in 0..3 {
        at[axis] = from[axis] + (target[axis] - from[axis]) * t;
    }
    at[2] = p;
    Some(ProbeEnd { at, contact: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_stops_at_the_plate_within_a_micrometre() {
        let kind = ProbeKind::of(382).unwrap();
        let end = probe(kind, [0.0, 0.0, 30.0], [0.0, 0.0, 5.0], Some(12.0)).unwrap();
        assert!(end.contact);
        assert!((end.at[2] - 12.0).abs() < 1e-3);
        assert_eq!(probe(kind, [0.0, 0.0, 10.0], [0.0; 3], Some(12.0)), None);
        let miss = probe(kind, [0.0, 0.0, 30.0], [0.0, 0.0, 20.0], Some(12.0)).unwrap();
        assert!(!miss.contact);
    }
}
