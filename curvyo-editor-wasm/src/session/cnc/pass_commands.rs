//! The pass edits of a CNC Pocket's unfolded row (`specs/0161-cnc-output` criterion 151,
//! `ux-notes.md` 30.1 to 30.3): the field names the front end sends for them and the history step
//! each one is.

use curvyo_cnc_core::{MAX_PASSES, OperationSettings, Tool};

/// The numbers `s` with the pass edit `field` (after its `pass` prefix) applied with `text`, and
/// the step it is: `_add` (Add pass), `_delete` with the pass index as text (Delete pass),
/// `_move` with "index:to" (Move pass), `.<index>.name` (Rename pass) or `.<index>.<field>`
/// (Edit pass). Add pass at [`MAX_PASSES`] passes is refused.
///
/// # Errors
/// The field message of a value out of its range; an empty message for an edit that does not
/// read or changes nothing.
pub(super) fn pass_edit(
    s: &OperationSettings,
    field: &str,
    text: &str,
    tools: &[Tool],
    max_depth_mm: f64,
) -> Result<(OperationSettings, &'static str), String> {
    let index = |t: &str| t.trim().parse::<usize>().map_err(|_| String::new());
    match field {
        // At the cap nothing is added and no step is made.
        "_add" if s.passes.len() + 1 >= MAX_PASSES => Err(String::new()),
        "_add" => Ok((s.add_pass(), "Add pass")),
        "_delete" => s
            .delete_pass(index(text)?)
            .map(|out| (out, "Delete pass"))
            .ok_or_else(String::new),
        "_move" => {
            let (from, to) = text.split_once(':').ok_or_else(String::new)?;
            s.move_pass(index(from)?, index(to)?)
                .map(|out| (out, "Move pass"))
                .ok_or_else(String::new)
        }
        _ => {
            let rest = field.strip_prefix('.').ok_or_else(String::new)?;
            let (at, name) = rest.split_once('.').ok_or_else(String::new)?;
            let out = s.edit_pass(index(at)?, name, text, tools, max_depth_mm)?;
            Ok((
                out,
                if name == "name" {
                    "Rename pass"
                } else {
                    "Edit pass"
                },
            ))
        }
    }
}
