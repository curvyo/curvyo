//! The tool-change strategies' own code: the machine's change description and changer, their
//! step lists and the lines each writes.

mod changer;
pub mod changer_sequence;
mod changer_write;
pub mod sequence;
mod setup;
mod setup_write;

pub use changer::{ChangerPath, ChangerSetup, Drawbar, DrawbarWord, Pocket, Sensor};
pub(crate) use changer_write::write_changer_change;
pub use sequence::{HoldKind, Occasion};
pub use setup::{ChangeSetup, MachineXy, MachineZ, Measure, Scenario, StockTop, WorkXy};
pub use setup_write::WrittenHold;
pub(crate) use setup_write::{Ctx, HOMED_NOTE, write_change};
