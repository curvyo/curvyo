//! The messages of one job sent through a machine channel (`specs/yccg-cloud` plan D2b.4, D3.1):
//! the connector-core plan as JSON texts for the page.

use curvyo_connector_core::{Dialect, Formats, JobKind, JobMode, JobShape, JobTool};
use serde_json::Value;

/// The texts of one job, with the tool table of a canonical job as a JSON array of `{ number, name?,
/// description?, rpm? }` (`SubmitJob.tools`, `specs/bkdk` S1b-C20); `""` for none, and `[]` for a
/// table that is not one.
#[must_use]
pub fn job_texts(
    job_id: &str,
    name: &str,
    text: &str,
    dialect: &str,
    mode: &str,
    step_um: Option<u32>,
    tools_json: &str,
) -> String {
    let tools: Vec<JobTool> = if tools_json.trim().is_empty() {
        Vec::new()
    } else {
        match serde_json::from_str(tools_json) {
            Ok(tools) => tools,
            Err(_) => return "[]".into(),
        }
    };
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
    let (submit, chunks) =
        curvyo_connector_core::job_messages(job_id, shape, step_um, &tools, name, text);
    let texts: Vec<Value> = std::iter::once(submit)
        .chain(chunks)
        .filter_map(|m| curvyo_connector_core::encode(&m).ok())
        .map(Value::String)
        .collect();
    Value::Array(texts).to_string()
}

/// What Send job... does with the picked file's `text` (`specs/bkdk` S1b-C30, S1b-C31), as JSON:
/// `{"kind":"plain"}` for a file that is not canonical, `{"kind":"canonical"}` for one the
/// connector reads, and `{"kind":"refused","text":...}` with the app's own words for one it does
/// not. `canonical` is the connector's `formats.canonical` of the machine in `Machines` as a JSON array of versions,
/// `""` when the connector named none.
#[must_use]
pub fn file_check(text: &str, canonical: &str) -> String {
    let Some(lead) = curvyo_connector_core::canonical_lead(text) else {
        return serde_json::json!({ "kind": "plain" }).to_string();
    };
    let formats = serde_json::from_str::<Vec<u32>>(canonical)
        .ok()
        .map(|canonical| Formats {
            version: String::new(),
            canonical,
            config: Vec::new(),
        });
    match curvyo_connector_core::canonical_refusal(lead, formats.as_ref()) {
        Some(text) => serde_json::json!({ "kind": "refused", "text": text }).to_string(),
        None => serde_json::json!({ "kind": "canonical" }).to_string(),
    }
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
            "",
        ))
        .unwrap();
        assert_eq!(texts.len(), 2);
        assert!(texts[0].contains("\"type\":\"SubmitJob\""), "{}", texts[0]);
        assert!(texts[1].contains("\"type\":\"JobChunk\""), "{}", texts[1]);
        assert_eq!(job_texts("x", "a", "b", "gcode", "", None, ""), "[]");
        assert_eq!(
            job_texts(
                "6f9619ff-8b86-d011-b42d-00c04fc964ff",
                "a",
                "b",
                "klingon",
                "",
                None,
                ""
            ),
            "[]"
        );
    }

    #[test]
    fn s1b_c20_the_tools_travel_in_the_announcement() {
        let texts: Vec<String> = serde_json::from_str(&job_texts(
            "6f9619ff-8b86-d011-b42d-00c04fc964ff",
            "a",
            "(curvyo canonical 1 spindle)\n",
            "rs274ngc",
            "spindle",
            None,
            r#"[{"number":2,"name":"Flat","description":"Flat 3 mm"}]"#,
        ))
        .unwrap();
        assert!(
            texts[0].contains("\"dialect\":\"rs274ngc\""),
            "{}",
            texts[0]
        );
        assert!(
            texts[0].contains("\"tools\":[{\"number\":2"),
            "{}",
            texts[0]
        );
    }

    #[test]
    fn s1b_c30_s1b_c31_a_file_is_plain_canonical_or_refused_in_words() {
        assert_eq!(file_check("G0 X1\n", "[1]"), r#"{"kind":"plain"}"#);
        let e1 = "(curvyo canonical 1 spindle)\n";
        assert_eq!(file_check(e1, "[1]"), r#"{"kind":"canonical"}"#);
        assert!(
            file_check("(curvyo canonical 2 spindle)\n", "[1]")
                .contains("Line 1: canonical 2 needs a newer connector")
        );
        assert!(file_check(e1, "").contains("takes no canonical jobs"));
    }
}
