// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/commands.py` (`COMMANDS`, `OBJECT_COMMANDS`)
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The object commands an element of a glyph may carry, by their symbol names.

/// An object command (upstream `OBJECT_COMMANDS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectCommand {
    /// Where the element's stitching starts.
    StartingPoint,
    /// Where it ends.
    EndingPoint,
    /// A target position (Ripple).
    TargetPoint,
    /// Where an auto-route starts.
    AutorouteStart,
    /// Where an auto-route ends.
    AutorouteEnd,
    /// Pause the machine after the element.
    Stop,
    /// Trim the thread after the element.
    Trim,
    /// Do not stitch the element.
    IgnoreObject,
    /// A satin cut point (for Cut Satin Column).
    SatinCutPoint,
}

impl ObjectCommand {
    /// The command of a symbol name (the part after `inkstitch_`); `None` for a layer or
    /// document command or an unknown name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "starting_point" => Self::StartingPoint,
            "ending_point" => Self::EndingPoint,
            "target_point" => Self::TargetPoint,
            "autoroute_start" => Self::AutorouteStart,
            "autoroute_end" => Self::AutorouteEnd,
            "stop" => Self::Stop,
            "trim" => Self::Trim,
            "ignore_object" => Self::IgnoreObject,
            "satin_cut_point" => Self::SatinCutPoint,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ObjectCommand;

    #[test]
    fn object_commands_by_symbol_name() {
        assert_eq!(
            ObjectCommand::from_name("starting_point"),
            Some(ObjectCommand::StartingPoint)
        );
        assert_eq!(ObjectCommand::from_name("trim"), Some(ObjectCommand::Trim));
        assert_eq!(ObjectCommand::from_name("ignore_layer"), None);
        assert_eq!(ObjectCommand::from_name("origin"), None);
    }
}
