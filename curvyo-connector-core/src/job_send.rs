//! The sender's plan of one job: the announcement with the text's size and hash, then the text
//! in chunks, the same messages over the LAN and through a cloud channel (yccg-cloud plan D2b.4).

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{Formats, JobShape, JobTool, MAX_CHUNK_BYTES, Message};

/// [`job_messages`] for a canonical job with its tool table (`SubmitJob.tools`, ADR x7wr decision
/// 5); `tools` is left out of the announcement when empty and ignored for every other dialect.
#[must_use]
pub fn job_messages(
    job_id: Uuid,
    shape: JobShape,
    step_um: Option<u32>,
    tools: &[JobTool],
    name: &str,
    text: &str,
) -> (Message, Vec<Message>) {
    let JobShape {
        kind,
        dialect,
        mode,
    } = shape;
    let sha256 = Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    let submit = Message::SubmitJob {
        job_id,
        name: name.to_owned(),
        kind,
        dialect,
        mode,
        bytes: text.len() as u64,
        sha256,
        step_um,
        tools: tools.to_vec(),
        looped: false,
        replaces: None,
    };
    let parts = chunks(text)
        .into_iter()
        .enumerate()
        .map(|(index, part)| Message::JobChunk {
            job_id,
            index: u32::try_from(index).unwrap_or(u32::MAX),
            text: part.to_owned(),
        })
        .collect();
    (submit, parts)
}

/// What a job file's first line says: the canonical text's E1 line (`specs/bkdk` S1b-C30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalLead {
    /// The 1-based line of the E1 line, over the whole file.
    pub line: u32,
    /// The `<v>` of `(curvyo canonical <v> <mode>)`; `None` when no number follows the word.
    pub version: Option<u32>,
}

/// The E1 line of `text`, when its first line that is not blank and not `%` begins with
/// `(curvyo canonical` whatever its version or mode follow (a literal prefix: the parser refuses a malformed line, ADR bw87);
/// `None` for every other file, which is plain text as before (S1b-C31).
#[must_use]
pub fn canonical_lead(text: &str) -> Option<CanonicalLead> {
    const MARKER: &str = "(curvyo canonical";
    let (index, line) = text.split('\n').enumerate().find(|(_, l)| {
        let l = l.strip_suffix('\r').unwrap_or(l);
        !(l.bytes().all(|b| b == b' ') || l.trim() == "%")
    })?;
    let rest = line.strip_prefix(MARKER)?;
    let version = rest
        .split_whitespace()
        .next()
        .and_then(|word| word.parse::<u32>().ok());
    Some(CanonicalLead {
        line: u32::try_from(index + 1).unwrap_or(u32::MAX),
        version,
    })
}

/// The words of the app's own refusal of a canonical file (`ux-notes.md` 1.4, S1b-C30): the
/// connector took no canonical job (`formats` absent: an older connector, or a controller that
/// takes none) or does not read the file's version. `None` when the file may be sent; the
/// connector then says the rest. Nothing is sent after a refusal, and never as `gcode`.
#[must_use]
pub fn canonical_refusal(lead: CanonicalLead, formats: Option<&Formats>) -> Option<String> {
    let Some(formats) = formats else {
        return Some(NO_CANONICAL.to_owned());
    };
    match lead.version {
        Some(version) if !formats.canonical.contains(&version) => Some(format!(
            "Line {}: canonical {version} needs a newer connector",
            lead.line
        )),
        _ => None,
    }
}

/// The words for a connector whose `Welcome` names no canonical capability.
pub const NO_CANONICAL: &str = "This connector takes no canonical jobs; it needs a newer connector";

fn chunks(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mut end = rest.len().min(MAX_CHUNK_BYTES);
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let (part, tail) = rest.split_at(end);
        parts.push(part);
        rest = tail;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::JobKind;

    #[test]
    fn a_job_is_announced_with_its_hash_and_cut_on_character_boundaries() {
        let text = format!("{}é\n", "a".repeat(MAX_CHUNK_BYTES - 1));
        let id = Uuid::from_u128(7);
        let (submit, parts) =
            job_messages(id, JobShape::laser(JobKind::Job), None, &[], "a", &text);
        let Message::SubmitJob { bytes, sha256, .. } = submit else {
            panic!("an announcement");
        };
        assert_eq!(bytes, text.len() as u64);
        assert_eq!(sha256.len(), 64);
        let joined: String = parts
            .iter()
            .map(|m| match m {
                Message::JobChunk { text, .. } => text.as_str(),
                _ => panic!("chunks"),
            })
            .collect();
        assert_eq!(joined, text);
        assert_eq!(parts.len(), 2);
        let Message::JobChunk { text: first, .. } = &parts[0] else {
            panic!("a chunk");
        };
        assert_eq!(first.len(), MAX_CHUNK_BYTES - 1, "é is not cut");
        assert_eq!(
            job_messages(id, JobShape::laser(JobKind::Job), None, &[], "a", "")
                .1
                .len(),
            0
        );
    }

    fn formats(versions: &[u32]) -> Formats {
        Formats {
            version: "0.1.0".to_owned(),
            canonical: versions.to_vec(),
            config: Vec::new(),
        }
    }

    #[test]
    fn s1b_c30_the_e1_line_is_the_first_line_that_is_not_blank_and_not_a_percent() {
        let text = "\n  \n%\n(curvyo canonical 1 spindle)\nG0 X1\n";
        assert_eq!(
            canonical_lead(text),
            Some(CanonicalLead {
                line: 4,
                version: Some(1)
            })
        );
        assert_eq!(
            canonical_lead("(curvyo canonical 7 laser)\r\n").map(|l| l.version),
            Some(Some(7))
        );
        assert_eq!(
            canonical_lead("(curvyo canonical)\n").map(|l| l.version),
            Some(None)
        );
    }

    #[test]
    fn s1b_c31_every_other_file_is_plain() {
        for text in [
            "",
            "G21\n(curvyo canonical 1 spindle)\n",
            "(curvyo raster 3)\nG0 X1\n",
            "; (curvyo canonical 1 spindle)\n",
            "(Curvyo canonical 1 spindle)\n",
            "%\n%\n",
        ] {
            assert_eq!(canonical_lead(text), None, "{text:?}");
        }
    }

    #[test]
    fn s1b_c30_a_file_the_connector_cannot_read_is_refused_in_the_apps_words() {
        let lead = CanonicalLead {
            line: 1,
            version: Some(2),
        };
        assert_eq!(
            canonical_refusal(lead, Some(&formats(&[1]))).as_deref(),
            Some("Line 1: canonical 2 needs a newer connector")
        );
        assert_eq!(canonical_refusal(lead, Some(&formats(&[1, 2]))), None);
        assert_eq!(
            canonical_refusal(lead, None).as_deref(),
            Some("This connector takes no canonical jobs; it needs a newer connector")
        );
        // no version to compare: the connector words its own refusal
        let unnumbered = CanonicalLead {
            line: 1,
            version: None,
        };
        assert_eq!(canonical_refusal(unnumbered, Some(&formats(&[1]))), None);
    }

    #[test]
    fn s1b_c20_the_announcement_carries_the_tools() {
        let tool = JobTool {
            number: 2,
            name: Some("Flat".to_owned()),
            description: None,
            rpm: Some(9000),
        };
        let shape = JobShape {
            kind: JobKind::Job,
            dialect: crate::Dialect::Rs274ngc,
            mode: Some(crate::JobMode::Spindle),
        };
        let (submit, _) = job_messages(
            Uuid::from_u128(1),
            shape,
            None,
            std::slice::from_ref(&tool),
            "a",
            "x\n",
        );
        let Message::SubmitJob { tools, .. } = submit else {
            panic!("an announcement");
        };
        assert_eq!(tools, vec![tool]);
    }
}
