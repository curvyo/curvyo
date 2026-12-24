//! The sender's plan of one job: the announcement with the text's size and hash, then the text
//! in chunks, the same messages over the LAN and through a cloud channel (yccg-cloud plan D2b.4).

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{JobShape, MAX_CHUNK_BYTES, Message};

/// The messages that send `text` as the job `job_id` called `name`, in order: `SubmitJob`, then
/// one `JobChunk` per at most [`MAX_CHUNK_BYTES`] bytes, cut on character boundaries.
#[must_use]
pub fn job_messages(
    job_id: Uuid,
    shape: JobShape,
    step_um: Option<u32>,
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
        let (submit, parts) = job_messages(id, JobShape::laser(JobKind::Job), None, "a", &text);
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
            job_messages(id, JobShape::laser(JobKind::Job), None, "a", "")
                .1
                .len(),
            0
        );
    }
}
