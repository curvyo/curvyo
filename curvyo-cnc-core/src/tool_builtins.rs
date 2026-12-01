//! The four built-in CNC tools (`specs/0161-cnc-output` criteria 61, 65, 68, `adrs.md` CN22,
//! CN24): the slice defaults with fixed ids, never written, read-only and duplicable.

use crate::tools::{DEFAULT_TOOL_ID, Tool, ToolKind};

/// The ids of the built-in tools, in the Tools tab's order: Flat 3.175 mm, Ball 3.175 mm,
/// V 90° 12.7 mm, Drill 3 mm.
pub const BUILTIN_TOOL_IDS: [&str; 4] = [
    "builtin-flat-3-175",
    "builtin-ball-3-175",
    "builtin-v90-12-7",
    "builtin-drill-3",
];

/// The kinds of the built-in tools, in the order of [`BUILTIN_TOOL_IDS`].
const KINDS: [ToolKind; 4] = [
    ToolKind::Flat,
    ToolKind::Ball,
    ToolKind::VBit,
    ToolKind::Drill,
];

/// The built-in tools: each with the numbers a new tool of its kind gets (`Tool::new_of`).
#[must_use]
pub fn builtin_tools() -> Vec<Tool> {
    BUILTIN_TOOL_IDS
        .iter()
        .zip(KINDS)
        .map(|(id, kind)| Tool::new_of(kind, id))
        .collect()
}

/// The built-in tool `id`; the id `default` of slices 1 to 3 reads as the built-in Flat
/// 3.175 mm (criterion 65).
#[must_use]
pub fn builtin_tool(id: &str) -> Option<Tool> {
    let id = if id == DEFAULT_TOOL_ID {
        BUILTIN_TOOL_IDS[0]
    } else {
        id
    };
    builtin_tools().into_iter().find(|t| t.id == id)
}

/// Whether `id` names a built-in tool (not `default`).
#[must_use]
pub fn is_builtin_tool(id: &str) -> bool {
    BUILTIN_TOOL_IDS.contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c61_the_built_ins_carry_the_slice_defaults() {
        let names: Vec<String> = builtin_tools().iter().map(Tool::name).collect();
        assert_eq!(
            names,
            [
                "Flat 3.175 mm",
                "Ball 3.175 mm",
                "V 90° 12.7 mm",
                "Drill 3 mm"
            ]
        );
        let flat = builtin_tool(DEFAULT_TOOL_ID).unwrap();
        assert_eq!(flat.id, BUILTIN_TOOL_IDS[0]);
        let mut default = Tool::default_with_id(BUILTIN_TOOL_IDS[0]);
        default.kind = ToolKind::Flat;
        assert_eq!(
            flat, default,
            "the guard: exactly the slice default's numbers"
        );
        assert!(is_builtin_tool("builtin-drill-3") && !is_builtin_tool(DEFAULT_TOOL_ID));
    }
}
