//! Machines that take no start for a while, because the connector is about to end or to change
//! them (`specs/0177` MM7, criterion 43): no job may begin between the question "does a job run?"
//! and what follows from the answer (R-MFG-013).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::Connector;
use super::common::Common;
use crate::hub::Hub;

/// Holds machines closed for starts until it is dropped. Take it first, then look at each
/// machine: the flag is read under the machine's lock, so a start is either seen by the look or
/// refused.
pub(crate) struct Closing {
    hubs: Vec<Arc<Hub>>,
    /// Every machine, those included that are added meanwhile.
    all: Option<Arc<Common>>,
}

impl Closing {
    pub(crate) fn of(hubs: Vec<Arc<Hub>>) -> Self {
        for hub in &hubs {
            hub.close_for_starts();
        }
        Self { hubs, all: None }
    }

    /// The connector ends, or the machines go: they stay closed.
    pub(crate) fn keep(mut self) {
        self.hubs.clear();
        self.all = None;
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        for hub in &self.hubs {
            hub.open_for_starts();
        }
        if let Some(common) = &self.all {
            common.closing.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Connector {
    /// Closes every machine for starts.
    pub(crate) fn close_for_starts(&self) -> Closing {
        self.common.closing.fetch_add(1, Ordering::Relaxed);
        Closing {
            hubs: Vec::new(),
            all: Some(Arc::clone(&self.common)),
        }
    }
}
