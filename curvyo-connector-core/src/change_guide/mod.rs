//! The tool-change guide of `specs/3q0n` slice 7 (ADR bnmk): the plan the app sends with a job,
//! the rows, the pure state machine that runs it at the connector and the view every client sees.

mod changer_failure;
mod machine;
mod plan;
mod rows;
mod view;

pub use changer_failure::{ChangerContext, classify};
pub use machine::{ChangeRefusal, Guide, GuideAction, GuideEvent, StopRecord};
pub use plan::{ChangePlan, MeasureKind, MeasurePlan, PlannedChange, PlannedHold};
pub use rows::{Actor, Row};
pub use view::{Failure, GuideView, RowState, RowView, offline};

#[cfg(test)]
mod changer_tests;
#[cfg(test)]
mod tests;
