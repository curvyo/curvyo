//! The dialect key a new machine config starts from, by the database entry's controller
//! (`specs/bkdk-canonical-machine-interface` S1b-C24).

use machine_formats_core::gcode::Dialect as Mill;
use machine_formats_core::laser::Dialect as Laser;

use super::Kind;

/// The dialect key of the controller `controller` (the database's own word, `grbl`, `grblhal`,
/// `linuxcnc`, `smoothieware`, ...) for a machine of `kind`; `None` for a controller no writer of
/// the formats crate takes (`redline`, `buildbotics`, `carbide-motion` and any other: no key is
/// invented for them, and such an entry is not pickable). The vendored database holds no dialect
/// key of its own, so a new config starts from this table and the owner's confirmation is what is
/// stored.
#[must_use]
pub fn default_key(kind: Kind, controller: &str) -> Option<&'static str> {
    match (kind, controller) {
        (Kind::Cnc, "grbl") => Some(Mill::Grbl.key()),
        (Kind::Cnc, "grblhal") => Some(Mill::GrblHal.key()),
        (Kind::Cnc, "linuxcnc") => Some(Mill::LinuxCnc.key()),
        (Kind::Cnc, "mach3") => Some(Mill::Mach3.key()),
        (Kind::Cnc, "mach4") => Some(Mill::Mach4.key()),
        (Kind::Cnc, "masso") => Some(Mill::Masso.key()),
        (Kind::Cnc, "smoothieware") => Some(Mill::Smoothie.key()),
        (Kind::Laser, "grbl") => Some(Laser::Grbl.key()),
        (Kind::Laser, "grblhal") => Some(Laser::GrblHal.key()),
        (Kind::Laser, "fluidnc") => Some(Laser::FluidNc.key()),
        (Kind::Laser, "smoothieware") => Some(Laser::Smoothie.key()),
        (Kind::Laser, "marlin") => Some(Laser::Marlin.key()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s1b_c24_the_table_names_one_key_per_controller_and_kind() {
        assert_eq!(default_key(Kind::Cnc, "grbl"), Some("mill-grbl"));
        assert_eq!(default_key(Kind::Cnc, "grblhal"), Some("mill-grblhal"));
        assert_eq!(default_key(Kind::Cnc, "linuxcnc"), Some("mill-linuxcnc"));
        assert_eq!(default_key(Kind::Laser, "grbl"), Some("laser-grbl"));
        assert_eq!(default_key(Kind::Laser, "grblhal"), Some("laser-grblhal"));
    }

    #[test]
    fn s1b_c24_a_controller_without_a_writer_gets_no_invented_key() {
        for controller in ["redline", "buildbotics", "carbide-motion", "nonsense"] {
            assert_eq!(default_key(Kind::Cnc, controller), None, "{controller}");
        }
        assert_eq!(default_key(Kind::Laser, "linuxcnc"), None);
        for controller in ["fluidnc", "marlin"] {
            assert_eq!(default_key(Kind::Cnc, controller), None, "{controller}");
        }
    }
}
