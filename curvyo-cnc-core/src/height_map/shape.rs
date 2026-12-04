//! The shape a tool cuts (`specs/0161-cnc-output` criterion 108, `adrs.md` CN44): its height
//! above the tip at a distance from its axis.

use crate::tools::{Tool, ToolKind};

/// A tool's cutting shape, radii in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToolShape {
    /// A flat end mill: a cylinder.
    Flat {
        /// The radius.
        r: f64,
    },
    /// A ball end mill: a cylinder with a hemisphere tip.
    Ball {
        /// The radius.
        r: f64,
    },
    /// A V-bit: a cone of `half_tan` (the tangent of half its angle) on a flat tip of `tip_r`,
    /// up to the radius `r`.
    Vee {
        /// The tangent of half the included angle.
        half_tan: f64,
        /// The flat tip's radius.
        tip_r: f64,
        /// The radius.
        r: f64,
    },
    /// A drill: a cylinder (the point angle is not modelled).
    Drill {
        /// The radius.
        r: f64,
    },
}

impl ToolShape {
    /// The shape of `tool`.
    #[must_use]
    pub fn of(tool: &Tool) -> Self {
        let r = tool.radius_mm();
        match tool.kind {
            ToolKind::Flat => Self::Flat { r },
            ToolKind::Ball => Self::Ball { r },
            ToolKind::Drill => Self::Drill { r },
            ToolKind::VBit => Self::Vee {
                half_tan: tool.angle.half_tan(),
                tip_r: (tool.tip.get() / 2.0).min(r),
                r,
            },
        }
    }

    /// The radius.
    #[must_use]
    pub const fn radius(self) -> f64 {
        match self {
            Self::Flat { r } | Self::Ball { r } | Self::Drill { r } | Self::Vee { r, .. } => r,
        }
    }

    /// The height of the tool's surface above its tip at `d` mm from its axis; `None` beyond
    /// the tool.
    #[must_use]
    pub fn profile(self, d: f64) -> Option<f64> {
        let r = self.radius();
        if d > r {
            return None;
        }
        Some(match self {
            Self::Flat { .. } | Self::Drill { .. } => 0.0,
            Self::Ball { r } => r - (r * r - d * d).max(0.0).sqrt(),
            Self::Vee {
                half_tan, tip_r, ..
            } => (d - tip_r).max(0.0) / half_tan,
        })
    }

    /// The farthest distance from the axis at which the surface lies at most `h` above the tip.
    #[must_use]
    pub fn reach(self, h: f64) -> f64 {
        let r = self.radius();
        match self {
            Self::Ball { r } if h < r => (r * r - (r - h) * (r - h)).max(0.0).sqrt(),
            Self::Flat { .. } | Self::Drill { .. } | Self::Ball { .. } => r,
            Self::Vee {
                half_tan, tip_r, ..
            } => (tip_r + h * half_tan).min(r),
        }
    }

    /// Whether the surface is flat: the lowest point along a move is at one end of where the
    /// tool covers a cell.
    #[must_use]
    pub const fn is_flat(self) -> bool {
        matches!(self, Self::Flat { .. } | Self::Drill { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c108_each_shape_rises_from_its_tip() {
        let ball = ToolShape::Ball { r: 2.0 };
        assert_eq!(ball.profile(0.0), Some(0.0));
        assert!((ball.profile(2.0).unwrap() - 2.0).abs() < 1e-12);
        assert_eq!(ball.profile(2.1), None);
        assert!((ball.reach(0.5) - (4.0_f64 - 1.5 * 1.5).sqrt()).abs() < 1e-12);
        let vee = ToolShape::Vee {
            half_tan: 1.0,
            tip_r: 0.1,
            r: 6.35,
        };
        assert_eq!(vee.profile(0.05), Some(0.0));
        assert!((vee.profile(1.1).unwrap() - 1.0).abs() < 1e-12);
        assert!((vee.reach(2.0) - 2.1).abs() < 1e-12);
        assert_eq!(ToolShape::Flat { r: 1.5 }.profile(1.5), Some(0.0));
    }
}
