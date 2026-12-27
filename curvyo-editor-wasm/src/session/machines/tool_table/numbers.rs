//! Gives a CNC page's job the machine's tool table as the source of its tool numbers
//! (`specs/cac8` criteria 24, 27, 40, MS22).

use curvyo_cnc_core::CncJob;
use curvyo_connector_core::tool_table::{self, FORMAT_NEWEST, ToolTable};
use serde_json::Value;

use crate::session::Session;
use crate::session::cnc::CncPage;

/// The linked rows as `(tool id, number)` and every row's number: what [`curvyo_cnc_core::renumber`] takes.
pub(in crate::session) type Numbering = (Vec<(String, u32)>, Vec<u32>);

/// The table a machine's jobs read.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session::machines) enum Source {
    /// The machine has none: the numbers are per job.
    Absent,
    /// The rows.
    Rows(Box<ToolTable>),
    /// A table of a newer format than this Curvyo reads: no job of the machine is written.
    Newer,
    /// What the machine holds does not read (a damaged copy), with the refusal's words: no job of
    /// the machine is written either, never silently numbered per job (Frage r4q1).
    Unreadable(String),
}

/// The format a raw table names, when it names one this version does not read.
pub(in crate::session::machines) fn is_newer(raw: &Value) -> bool {
    raw.get("format")
        .and_then(Value::as_u64)
        .is_some_and(|f| f > u64::from(FORMAT_NEWEST))
}

impl Session {
    /// The raw table machine `id` shows: the connector's while a link of a connector that knows
    /// tables stands (even when it holds none), else the record's copy (criterion 24).
    pub(in crate::session::machines) fn tool_table_raw(&self, id: &str) -> Option<Value> {
        if let Some(link) = self.tool_tables.links.get(id)
            && !link.unsupported
        {
            return link.raw.clone();
        }
        self.manufacturing.cnc.find(id)?.tool_table.clone()
    }

    /// What the jobs of machine `id` read.
    pub(in crate::session::machines) fn tool_table_source(&self, id: &str) -> Source {
        match self.tool_table_raw(id) {
            None => Source::Absent,
            Some(raw) if is_newer(&raw) => Source::Newer,
            Some(raw) => tool_table::read(&raw)
                .map_or_else(|e| Source::Unreadable(e.0), |t| Source::Rows(Box::new(t))),
        }
    }

    /// The pairs and taken numbers of the page whose machine is `id`; nothing for a page without
    /// a machine record, and so for any page whose machine holds no table (criterion 40).
    pub(in crate::session) fn tool_numbering(&self, id: Option<&str>) -> Numbering {
        match id.map(|id| self.tool_table_source(id)) {
            Some(Source::Rows(table)) => tool_table::numbers(&table),
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// `job` with the numbers of the page machine's tool table (criterion 27); untouched with none.
    pub(in crate::session) fn cnc_numbered(&self, mut job: CncJob, page: &CncPage) -> CncJob {
        let (linked, taken) = self.tool_numbering(page.copy.id.as_deref());
        if linked.is_empty() && taken.is_empty() {
            return job;
        }
        let pairs: Vec<(&str, u32)> = linked.iter().map(|(id, n)| (id.as_str(), *n)).collect();
        curvyo_cnc_core::renumber(&mut job.runs, &pairs, &taken);
        job
    }

    /// Why Export and Send of machine `id` are refused for its table (nht4 decision 4, a
    /// **Proposal**): it is of a newer format or does not read, so the numbers it asks for cannot be read.
    pub(in crate::session) fn tool_table_cause(&self, id: &str) -> Option<String> {
        match self.tool_table_source(id) {
            Source::Newer => Some(NEWER_TABLE.to_owned()),
            Source::Unreadable(why) => {
                Some(format!("The machine's tool table does not read: {why}"))
            }
            Source::Absent | Source::Rows(_) => None,
        }
    }
}

/// The cause while the machine's tool table is of a newer format.
const NEWER_TABLE: &str = "Update Curvyo to read the machine's tool table";
