//! What a client learns about each machine of a connector (ADR r7rs, `specs/0177` MM5).

use serde::{Deserialize, Serialize};

use super::{ControllerInfo, Formats, FrameTakes, Progress, State};
use crate::log_chain::LogHead;
use crate::machine_id::MachineId;

/// One entry of `Machines`. No port is in it: the owner reads devices from `GetConfig`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineSummary {
    /// The machine's id, which requests and events name.
    pub id: MachineId,
    /// Its display name.
    pub name: String,
    /// The controller kind, one of `ControllerConfig::KINDS`.
    pub kind: String,
    /// Its jobs run a spindle: a mill by [`crate::MachineKind`]; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spindle: bool,
    /// The machine is fixed (`specs/crx6`); left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// The attached controller; left out when none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller: Option<ControllerInfo>,
    /// What the connector's text formats take for it (`specs/bkdk` S1-C38).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formats: Option<Formats>,
    /// What its frames take (ADR zc4t decision 1): the loop and the power cap follow the attached
    /// controller; absent from a connector before `specs/0140`, which frames once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameTakes>,
    /// The head of its `jobs.log` (`specs/yccg-cloud` criterion 81).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jobs_head: Option<LogHead>,
    /// The job state.
    pub state: State,
    /// The controller's alarm text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarm: Option<String>,
    /// The sentence that explains the state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Progress of the held job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<Progress>,
    /// The held job's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_name: Option<String>,
    /// Jobs waiting in its list.
    pub waiting: u32,
}

impl MachineSummary {
    /// Whether `self` differs from `other` in what is worth a new `Machines`: the lines of a
    /// running job count in whole percent only.
    #[must_use]
    pub fn changed_from(&self, other: &Self) -> bool {
        fn percent(job: Option<&Progress>) -> Option<(uuid::Uuid, u64)> {
            job.map(|j| {
                (
                    j.job_id,
                    u64::from(j.line) * 100 / u64::from(j.lines.max(1)),
                )
            })
        }
        let coarse = |s: &Self| Self {
            job: None,
            jobs_head: s.jobs_head.clone(),
            ..s.clone()
        };
        percent(self.job.as_ref()) != percent(other.job.as_ref()) || coarse(self) != coarse(other)
    }
}

/// A machine an edit or a configuration added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddedMachine {
    /// Its new id.
    pub id: MachineId,
    /// Its name.
    pub name: String,
}
