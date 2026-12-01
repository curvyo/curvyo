//! The virtual GRBL's coordinate offsets (`specs/0161-cnc-output` criterion 78, `adrs.md` CN29):
//! the six work coordinate systems, the `G92` offset, the tool length offset and the stored
//! `G28` and `G30` positions, as GRBL 1.1 keeps them. Machine = work + offsets.

/// How many work coordinate systems GRBL 1.1 has (`G54` to `G59`).
pub const SYSTEMS: usize = 6;

/// The offsets in machine mm; all zero at power-up.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Coords {
    /// `G54` to `G59`, set by `G10 L2` and `G10 L20`.
    pub systems: [[f64; 3]; SYSTEMS],
    /// The active system's index.
    pub active: usize,
    /// The `G92` offset.
    pub g92: [f64; 3],
    /// The `G43.1` dynamic tool length offset on Z.
    pub tool_length: f64,
    /// The `G28.1` position.
    pub g28: [f64; 3],
    /// The `G30.1` position.
    pub g30: [f64; 3],
}

impl Coords {
    /// The work coordinate offset (`WCO` in the status report): the active system, the `G92`
    /// offset and the tool length offset on Z.
    #[must_use]
    pub fn offset(&self) -> [f64; 3] {
        let s = self.systems[self.active];
        [
            s[0] + self.g92[0],
            s[1] + self.g92[1],
            s[2] + self.g92[2] + self.tool_length,
        ]
    }

    /// The machine point of work point `work`.
    #[must_use]
    pub fn to_machine(&self, work: [f64; 3]) -> [f64; 3] {
        let o = self.offset();
        [work[0] + o[0], work[1] + o[1], work[2] + o[2]]
    }

    /// The work point of machine point `machine`.
    #[must_use]
    pub fn to_work(&self, machine: [f64; 3]) -> [f64; 3] {
        let o = self.offset();
        [machine[0] - o[0], machine[1] - o[1], machine[2] - o[2]]
    }

    /// `G10 L2 P<p>` (`l20` false) or `G10 L20 P<p>` at machine position `pos`: system `p`
    /// (0 the active one) takes the given axes.
    pub fn set_system(&mut self, p: usize, axes: [Option<f64>; 3], l20: bool, pos: [f64; 3]) {
        let index = if p == 0 { self.active } else { p - 1 };
        for (axis, value) in axes.iter().enumerate() {
            if let Some(v) = value {
                self.systems[index][axis] = if l20 {
                    // WPos = MPos - WCS - G92 - TLO, so WCS = MPos - G92 - TLO - WPos.
                    let tlo = if axis == 2 { self.tool_length } else { 0.0 };
                    pos[axis] - self.g92[axis] - tlo - v
                } else {
                    *v
                };
            }
        }
    }

    /// `G92` at machine position `pos`: the given axes read as given.
    pub fn set_g92(&mut self, axes: [Option<f64>; 3], pos: [f64; 3]) {
        let s = self.systems[self.active];
        for (axis, value) in axes.iter().enumerate() {
            if let Some(v) = value {
                let tlo = if axis == 2 { self.tool_length } else { 0.0 };
                self.g92[axis] = pos[axis] - s[axis] - tlo - v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l20_makes_the_position_read_the_value() {
        let mut c = Coords {
            tool_length: 1.0,
            ..Coords::default()
        };
        c.set_system(0, [None, None, Some(10.0)], true, [0.0, 0.0, -12.0]);
        assert_eq!(c.to_work([0.0, 0.0, -12.0])[2], 10.0);
        c.set_g92([Some(5.0), None, None], [3.0, 0.0, 0.0]);
        assert_eq!(c.to_work([3.0, 0.0, 0.0])[0], 5.0);
    }
}
