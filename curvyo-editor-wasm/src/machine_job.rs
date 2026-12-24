//! The messages of one job sent through a machine channel (`specs/yccg-cloud` plan D2b.4, D3.1):
//! the connector-core plan as JSON texts for the page.

use curvyo_connector_core::{Dialect, JobKind, JobMode, JobShape};
use serde_json::Value;

/// `SubmitJob`, then each `JobChunk`, for `text` as the job `job_id` (a UUID) called `name`, as a
/// JSON array of their texts; `[]` for an id, dialect or mode that is not one. `dialect` is
/// `gcode`, `hpgl`, ...; `mode` `laser`, `spindle` or empty.
#[must_use]
pub fn job_texts(
    job_id: &str,
    name: &str,
    text: &str,
    dialect: &str,
    mode: &str,
    step_um: Option<u32>,
) -> String {
    let Ok(job_id) = job_id.parse() else {
        return "[]".into();
    };
    let Ok(dialect) = serde_json::from_value::<Dialect>(Value::String(dialect.into())) else {
        return "[]".into();
    };
    let mode = if mode.is_empty() {
        None
    } else {
        match serde_json::from_value::<JobMode>(Value::String(mode.into())) {
            Ok(mode) => Some(mode),
            Err(_) => return "[]".into(),
        }
    };
    let shape = JobShape {
        kind: JobKind::Job,
        dialect,
        mode,
    };
    let (submit, chunks) = curvyo_connector_core::job_messages(job_id, shape, step_um, name, text);
    let texts: Vec<Value> = std::iter::once(submit)
        .chain(chunks)
        .filter_map(|m| curvyo_connector_core::encode(&m).ok())
        .map(Value::String)
        .collect();
    Value::Array(texts).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d3_a_job_becomes_its_submit_and_chunks_through_the_channel() {
        let texts: Vec<String> = serde_json::from_str(&job_texts(
            "6f9619ff-8b86-d011-b42d-00c04fc964ff",
            "lid.gcode",
            "G0 X1\nG1 X2 F100\n",
            "gcode",
            "laser",
            None,
        ))
        .unwrap();
        assert_eq!(texts.len(), 2);
        assert!(texts[0].contains("\"type\":\"SubmitJob\""), "{}", texts[0]);
        assert!(texts[1].contains("\"type\":\"JobChunk\""), "{}", texts[1]);
        assert_eq!(job_texts("x", "a", "b", "gcode", "", None), "[]");
        assert_eq!(
            job_texts(
                "6f9619ff-8b86-d011-b42d-00c04fc964ff",
                "a",
                "b",
                "klingon",
                "",
                None
            ),
            "[]"
        );
    }
}
