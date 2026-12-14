//! What the maker told the setup assistant about the machine, kept in the machine profile record.

use serde::{Deserialize, Serialize};

/// An answer: "I do not know" or a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<T> {
    /// "I do not know": the lowest class that fits.
    Unknown,
    /// The answer.
    Known(T),
}

/// A machine axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    Z,
}

/// How heavy a mill is, the customer's one-line choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MillClass {
    /// A 3018 or "Volksfräse" class machine.
    Light,
    /// Aluminium profile or steel frame.
    Medium,
    /// Cast or welded, ball screws.
    Heavy,
}

/// What kind of machine it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineKind {
    /// A diode laser.
    DiodeLaser,
    /// A CO2 laser.
    Co2Laser,
    /// A mill of a class.
    Mill(MillClass),
}

/// How stiff a mill's frame is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rigidity {
    /// Aluminium profiles.
    Light,
    /// Aluminium plate.
    Medium,
    /// Steel or cast.
    Rigid,
}

/// How an axis is driven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drive {
    /// A belt.
    Belt,
    /// A lead screw.
    LeadScrew,
    /// A ball screw.
    BallScrew,
    /// A rack and pinion.
    Rack,
}

/// What moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kinematics {
    /// A normal gantry.
    Gantry,
    /// Both motors move X and Y together.
    CoreXy,
    /// The bed carries one axis (X or Y).
    MovingBed(Axis),
}

/// The words of an answer type as the record stores it.
trait Key: Sized + Copy {
    fn key(self) -> &'static str;
    fn parse(text: &str) -> Option<Self>;
}

macro_rules! keys {
    ($ty:ty { $($variant:pat => $text:literal = $value:expr),* $(,)? }) => {
        impl Key for $ty {
            fn key(self) -> &'static str {
                match self { $($variant => $text),* }
            }
            fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some($value),)* _ => None }
            }
        }
    };
}

keys!(MachineKind {
    MachineKind::DiodeLaser => "diode" = MachineKind::DiodeLaser,
    MachineKind::Co2Laser => "co2" = MachineKind::Co2Laser,
    MachineKind::Mill(MillClass::Light) => "mill_light" = MachineKind::Mill(MillClass::Light),
    MachineKind::Mill(MillClass::Medium) => "mill_medium" = MachineKind::Mill(MillClass::Medium),
    MachineKind::Mill(MillClass::Heavy) => "mill_heavy" = MachineKind::Mill(MillClass::Heavy),
});
keys!(Rigidity {
    Rigidity::Light => "light" = Rigidity::Light,
    Rigidity::Medium => "medium" = Rigidity::Medium,
    Rigidity::Rigid => "rigid" = Rigidity::Rigid,
});
keys!(Drive {
    Drive::Belt => "belt" = Drive::Belt,
    Drive::LeadScrew => "lead_screw" = Drive::LeadScrew,
    Drive::BallScrew => "ball_screw" = Drive::BallScrew,
    Drive::Rack => "rack" = Drive::Rack,
});
keys!(Kinematics {
    Kinematics::Gantry => "gantry" = Kinematics::Gantry,
    Kinematics::CoreXy => "corexy" = Kinematics::CoreXy,
    Kinematics::MovingBed(Axis::X) => "bed_x" = Kinematics::MovingBed(Axis::X),
    Kinematics::MovingBed(_) => "bed_y" = Kinematics::MovingBed(Axis::Y),
});
keys!(bool {
    true => "yes" = true,
    false => "no" = false,
});

const UNKNOWN: &str = "unknown";

fn text_of<T: Key>(answer: Option<Answer<T>>) -> Option<String> {
    answer.map(|a| match a {
        Answer::Unknown => UNKNOWN.to_owned(),
        Answer::Known(v) => v.key().to_owned(),
    })
}

fn answer_of<T: Key>(text: Option<&str>) -> Result<Option<Answer<T>>, ()> {
    match text {
        None => Ok(None),
        Some(UNKNOWN) => Ok(Some(Answer::Unknown)),
        Some(t) => T::parse(t).map(|v| Some(Answer::Known(v))).ok_or(()),
    }
}

/// The answers of the setup assistant. `None` is a question not answered yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "ShapeJson", into = "ShapeJson")]
pub struct MachineShape {
    /// Laser source or the mill's class.
    pub kind: Option<Answer<MachineKind>>,
    /// The frame's stiffness (a mill only).
    pub rigidity: Option<Answer<Rigidity>>,
    /// The X axis's drive.
    pub drive_x: Option<Answer<Drive>>,
    /// The Y axis's drive.
    pub drive_y: Option<Answer<Drive>>,
    /// The Z axis's drive (a mill only).
    pub drive_z: Option<Answer<Drive>>,
    /// What moves.
    pub kinematics: Option<Answer<Kinematics>>,
    /// Limit switches: yes or no.
    pub limit_switches: Option<Answer<bool>>,
}

/// The stored spelling of [`MachineShape`]: one word per answer, left out when not answered.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeJson {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rigidity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drive_x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drive_y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drive_z: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kinematics: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limit_switches: Option<String>,
}

impl From<MachineShape> for ShapeJson {
    fn from(s: MachineShape) -> Self {
        Self {
            kind: text_of(s.kind),
            rigidity: text_of(s.rigidity),
            drive_x: text_of(s.drive_x),
            drive_y: text_of(s.drive_y),
            drive_z: text_of(s.drive_z),
            kinematics: text_of(s.kinematics),
            limit_switches: text_of(s.limit_switches),
        }
    }
}

impl TryFrom<ShapeJson> for MachineShape {
    type Error = &'static str;
    fn try_from(j: ShapeJson) -> Result<Self, Self::Error> {
        let bad = |()| "not an answer";
        Ok(Self {
            kind: answer_of(j.kind.as_deref()).map_err(bad)?,
            rigidity: answer_of(j.rigidity.as_deref()).map_err(bad)?,
            drive_x: answer_of(j.drive_x.as_deref()).map_err(bad)?,
            drive_y: answer_of(j.drive_y.as_deref()).map_err(bad)?,
            drive_z: answer_of(j.drive_z.as_deref()).map_err(bad)?,
            kinematics: answer_of(j.kinematics.as_deref()).map_err(bad)?,
            limit_switches: answer_of(j.limit_switches.as_deref()).map_err(bad)?,
        })
    }
}

impl MachineShape {
    /// No question was answered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The answers as the stored words.
    #[must_use]
    pub fn words(&self) -> ShapeJson {
        (*self).into()
    }

    /// Sets the answer `field` (`kind`, `rigidity`, `drive_x`, `drive_y`, `drive_z`, `kinematics`,
    /// `limit_switches`) to `text` (`unknown`, a stored word, or `""` for not answered). False,
    /// nothing changed, when the field or the word is not known.
    pub fn set(&mut self, field: &str, text: &str) -> bool {
        let text = (!text.is_empty()).then_some(text);
        let mut next = self.words();
        let slot = match field {
            "kind" => &mut next.kind,
            "rigidity" => &mut next.rigidity,
            "drive_x" => &mut next.drive_x,
            "drive_y" => &mut next.drive_y,
            "drive_z" => &mut next.drive_z,
            "kinematics" => &mut next.kinematics,
            "limit_switches" => &mut next.limit_switches,
            _ => return false,
        };
        *slot = text.map(str::to_owned);
        let Ok(shape) = Self::try_from(next) else {
            return false;
        };
        *self = shape;
        true
    }

    /// The rigidity a mill's class suggests (light, medium, heavy to light, medium, rigid), as
    /// the word the record stores.
    #[must_use]
    pub fn rigidity_prefill(&self) -> Option<&'static str> {
        match self.kind {
            Some(Answer::Known(MachineKind::Mill(MillClass::Light))) => Some(Rigidity::Light),
            Some(Answer::Known(MachineKind::Mill(MillClass::Medium))) => Some(Rigidity::Medium),
            Some(Answer::Known(MachineKind::Mill(MillClass::Heavy))) => Some(Rigidity::Rigid),
            _ => None,
        }
        .map(Key::key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> MachineShape {
        MachineShape {
            kind: Some(Answer::Known(MachineKind::Mill(MillClass::Medium))),
            rigidity: Some(Answer::Known(Rigidity::Medium)),
            drive_x: Some(Answer::Known(Drive::Belt)),
            drive_y: Some(Answer::Unknown),
            drive_z: Some(Answer::Known(Drive::BallScrew)),
            kinematics: Some(Answer::Known(Kinematics::MovingBed(Axis::Y))),
            limit_switches: Some(Answer::Known(true)),
        }
    }

    #[test]
    fn s1b_c13_the_answers_round_trip_through_their_words() {
        let json = serde_json::to_string(&full()).unwrap();
        assert!(
            json.contains("\"kinematics\":\"bed_y\"") && json.contains("\"drive_y\":\"unknown\"")
        );
        assert_eq!(serde_json::from_str::<MachineShape>(&json).unwrap(), full());
        assert_eq!(
            serde_json::to_string(&MachineShape::default()).unwrap(),
            "{}"
        );
    }

    #[test]
    fn s1b_c13_an_unknown_word_or_key_is_refused() {
        assert!(serde_json::from_str::<MachineShape>(r#"{"kind":"plasma"}"#).is_err());
        assert!(serde_json::from_str::<MachineShape>(r#"{"steps":"80"}"#).is_err());
    }

    #[test]
    fn s1b_c01_an_answer_is_set_by_field_and_word_and_a_bad_one_changes_nothing() {
        let mut shape = MachineShape::default();
        assert!(shape.set("drive_x", "belt") && shape.set("kinematics", "unknown"));
        assert_eq!(shape.drive_x, Some(Answer::Known(Drive::Belt)));
        assert_eq!(shape.kinematics, Some(Answer::Unknown));
        assert!(
            !shape.set("drive_x", "magic")
                && !shape.set("speed", "1")
                && !shape.set("kinematics", "bed_z")
        );
        assert_eq!(shape.drive_x, Some(Answer::Known(Drive::Belt)));
        assert!(shape.set("drive_x", ""));
        assert_eq!(shape.drive_x, None);
    }

    #[test]
    fn s1b_c01_a_mill_class_prefills_the_rigidity() {
        let mut shape = MachineShape::default();
        assert_eq!(shape.rigidity_prefill(), None);
        shape.set("kind", "mill_heavy");
        assert_eq!(shape.rigidity_prefill(), Some("rigid"));
    }
}
