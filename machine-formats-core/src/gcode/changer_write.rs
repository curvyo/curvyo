//! The comments of the holds of a described change and of the changer's two (`specs/3q0n`
//! slices 7 and 9, ADR qyhc decision 2): what the file says at each `M0`. The comment names no
//! product: the file is read by whatever controller runs it.

use super::change_steps::{REMOVE_CLIP, change_text};
use super::program::HoldText;

/// The comment of the first hold of the changer: the You row it carries.
pub(super) const TOOL_OUT: &str = "Tool is out of the holder";
/// The comment of the second hold of the changer.
pub(super) const TOOL_IN: &str = "Tool is in the holder";
/// The comment of a measure hold in a file whose controller stores no offset of ours (S7-C6).
pub const SET_Z_AGAIN: &str = "Set Z again: no tool length offset";

/// The comment of a hold of the change to tool `tool` named `name`; `old` is the tool it replaces.
pub(super) fn hold_text(text: HoldText, tool: usize, name: &str, old: Option<usize>) -> String {
    match text {
        HoldText::ToolChange { clip } => change_text(tool, name, clip),
        HoldText::RemoveClip => REMOVE_CLIP.to_owned(),
        HoldText::SetZAgain => SET_Z_AGAIN.to_owned(),
        HoldText::ToolOut => format!("{TOOL_OUT}: T{}", old.unwrap_or(tool)),
        HoldText::ToolIn => format!("{TOOL_IN}: T{tool}"),
    }
}
