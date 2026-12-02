// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/commands.py` (`COMMANDS`, `OBJECT_COMMANDS`) and
// `lib/elements/element.py` (`get_param`, `get_boolean_param`, `get_float_param`,
// `get_int_param`, `get_multiple_float_param`, `get_multiple_int_param`,
// `get_split_float_param`) with the parameter defaults of `lib/elements/satin_column/
// satin_column.py`, `lib/elements/fill_stitch.py` and `lib/elements/stroke.py`
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! How an Ink/Stitch font's glyph elements are read for sewing (`specs/0160-embroidery`
//! criteria 163, 165, `adrs.md` EM56): the object commands a glyph attaches (start and end
//! markers, trim, ignore) and each element's stitch parameters with upstream's parsing and
//! defaults. The font data are never in this crate; Curvyo's own code reads the font files.

mod commands;
mod params;

pub use commands::ObjectCommand;
pub use params::{FillParams, Params, RunParams, SatinParams};
