//! The command language and mode a sent job carries, and why Send is greyed when the page's
//! connector drives another kind of machine (`specs/0159` criteria 94 to 96, `0161` criterion 101).

/// The command language of a job or of a connector's controller (`Dialect` of the protocol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendDialect {
    /// G-code (GRBL).
    Gcode,
    /// HPGL.
    Hpgl,
    /// GP-GL.
    Gpgl,
}

/// What a G-code job drives (`JobMode` of the protocol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendMode {
    /// A laser: GRBL's laser mode on.
    Laser,
    /// A spindle or a knife: laser mode off.
    Spindle,
}

/// A job's or a controller's dialect and, for G-code, its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendShape {
    /// The command language.
    pub dialect: SendDialect,
    /// The mode of a G-code job; `None` for the cutter dialects.
    pub mode: Option<SendMode>,
}

impl SendShape {
    /// A laser page's job.
    pub const LASER: Self = Self {
        dialect: SendDialect::Gcode,
        mode: Some(SendMode::Laser),
    };
    /// A CNC or `CutcutGo` page's job.
    pub const SPINDLE: Self = Self {
        dialect: SendDialect::Gcode,
        mode: Some(SendMode::Spindle),
    };

    /// The shape the protocol's spellings name (`gcode`, `hpgl`, `gpgl`; `laser`, `spindle`, `""`
    /// for none); `None` for an unknown or empty dialect.
    #[must_use]
    pub fn parse(dialect: &str, mode: &str) -> Option<Self> {
        let dialect = match dialect {
            "gcode" => SendDialect::Gcode,
            "hpgl" => SendDialect::Hpgl,
            "gpgl" => SendDialect::Gpgl,
            _ => return None,
        };
        let mode = match mode {
            "laser" => Some(SendMode::Laser),
            "spindle" => Some(SendMode::Spindle),
            _ => None,
        };
        Some(Self { dialect, mode })
    }

    /// The protocol's spelling of the dialect.
    #[must_use]
    pub const fn dialect_word(self) -> &'static str {
        match self.dialect {
            SendDialect::Gcode => "gcode",
            SendDialect::Hpgl => "hpgl",
            SendDialect::Gpgl => "gpgl",
        }
    }

    /// The protocol's spelling of the mode, `None` for none.
    #[must_use]
    pub const fn mode_word(self) -> Option<&'static str> {
        match self.mode {
            Some(SendMode::Laser) => Some("laser"),
            Some(SendMode::Spindle) => Some("spindle"),
            None => None,
        }
    }
}

/// Why a job of `job` cannot go to a connector whose controller is `connector` (`ux-notes.md`
/// 25.3): the connector's kind as a state, `None` when it speaks the job or is not known yet (S3:
/// reachability is never guessed).
#[must_use]
pub const fn shape_cause(job: SendShape, connector: Option<SendShape>) -> Option<&'static str> {
    let Some(connector) = connector else {
        return None;
    };
    match (job.dialect, connector.dialect) {
        (SendDialect::Gcode, SendDialect::Gcode) => match (job.mode, connector.mode) {
            (Some(SendMode::Spindle), Some(SendMode::Laser)) => Some("This connector runs a laser"),
            (Some(SendMode::Laser), Some(SendMode::Spindle)) => {
                Some("This connector runs a spindle")
            }
            _ => None,
        },
        (SendDialect::Hpgl, SendDialect::Hpgl) | (SendDialect::Gpgl, SendDialect::Gpgl) => None,
        (_, SendDialect::Gcode) => Some("This connector drives a GRBL machine"),
        (_, SendDialect::Hpgl) => Some("This connector drives an HPGL cutter"),
        (_, SendDialect::Gpgl) => Some("This connector drives a GPGL cutter"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HPGL: SendShape = SendShape {
        dialect: SendDialect::Hpgl,
        mode: None,
    };
    const GPGL: SendShape = SendShape {
        dialect: SendDialect::Gpgl,
        mode: None,
    };

    #[test]
    fn c95_each_mismatch_names_the_connector_kind_and_a_match_or_unknown_none() {
        let laser = Some(SendShape::LASER);
        let spindle = Some(SendShape::SPINDLE);
        let cases = [
            (HPGL, laser, Some("This connector drives a GRBL machine")),
            (GPGL, spindle, Some("This connector drives a GRBL machine")),
            (
                SendShape::LASER,
                Some(HPGL),
                Some("This connector drives an HPGL cutter"),
            ),
            (
                HPGL,
                Some(GPGL),
                Some("This connector drives a GPGL cutter"),
            ),
            (
                SendShape::SPINDLE,
                laser,
                Some("This connector runs a laser"),
            ),
            (
                SendShape::LASER,
                spindle,
                Some("This connector runs a spindle"),
            ),
            (HPGL, Some(HPGL), None),
            (GPGL, Some(GPGL), None),
            (SendShape::SPINDLE, spindle, None),
            (SendShape::LASER, laser, None),
            (HPGL, None, None),
        ];
        for (job, connector, cause) in cases {
            assert_eq!(
                shape_cause(job, connector),
                cause,
                "{job:?} to {connector:?}"
            );
        }
    }

    #[test]
    fn the_spellings_read_back() {
        for shape in [SendShape::LASER, SendShape::SPINDLE, HPGL, GPGL] {
            assert_eq!(
                SendShape::parse(shape.dialect_word(), shape.mode_word().unwrap_or("")),
                Some(shape)
            );
        }
        assert_eq!(SendShape::parse("", ""), None);
    }
}
