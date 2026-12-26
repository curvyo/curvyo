//! Assembles a checked job from its chunks (size, order, the dialect's bytes, hash).

use std::fmt::Write as _;
use std::sync::Arc;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::message::{Dialect, JobKind, JobMode, JobTool, RejectReason};

/// The largest job, in bytes (ADR 0035 §5).
pub const MAX_JOB_BYTES: u64 = 64 * 1024 * 1024;
/// The largest chunk text, in bytes.
pub const MAX_CHUNK_BYTES: usize = 256 * 1024;

/// A job that passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The job.
    pub job_id: Uuid,
    /// The name sent with it.
    pub name: String,
    /// Job or frame.
    pub kind: JobKind,
    /// Its language (`specs/0159` criterion 94).
    pub dialect: Dialect,
    /// What a G-code job drives; `None` for the others.
    pub mode: Option<JobMode>,
    /// The text as built: G-code, HPGL or GP-GL.
    pub text: Arc<str>,
}

/// The mode of a job of `dialect` and the announced `mode`: plain G-code without a mode is a laser job.
#[must_use]
pub fn effective_mode(dialect: Dialect, mode: Option<JobMode>) -> Option<JobMode> {
    match (dialect, mode) {
        (Dialect::Gcode, None) => Some(JobMode::Laser),
        (_, mode) => mode,
    }
}

impl Job {
    /// Its commands: lines for G-code and HPGL, ETX-ended commands for GP-GL (adrs PL29).
    #[must_use]
    pub fn commands(&self) -> u32 {
        self.dialect.command_count(&self.text)
    }
}

/// What an announced job is: job or frame, its dialect and its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobShape {
    /// Job or frame.
    pub kind: JobKind,
    /// Its language.
    pub dialect: Dialect,
    /// What a G-code job drives.
    pub mode: Option<JobMode>,
}

impl JobShape {
    /// A G-code job or frame for a laser: what every job before protocol 1 was.
    #[must_use]
    pub const fn laser(kind: JobKind) -> Self {
        Self {
            kind,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Laser),
        }
    }
}

/// Why a chunk was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChunkError {
    /// The chunk belongs to another job: answer with `Error`, keep the assembly.
    UnknownJob,
    /// The job is refused and the assembly is discarded.
    Reject(RejectReason),
}

/// A job whose chunks are arriving.
#[derive(Debug, Clone)]
pub(crate) struct Assembly {
    job_id: Uuid,
    name: String,
    shape: JobShape,
    bytes: u64,
    sha256: String,
    next_index: u32,
    text: String,
    pending_cr: bool,
    tools: Vec<JobTool>,
}

impl Assembly {
    /// Starts an assembly for an announced job.
    ///
    /// # Errors
    /// [`RejectReason::TooLarge`] when `bytes` is above [`MAX_JOB_BYTES`].
    pub fn begin(
        job_id: Uuid,
        name: String,
        shape: JobShape,
        bytes: u64,
        sha256: String,
    ) -> Result<Self, RejectReason> {
        if bytes > MAX_JOB_BYTES {
            return Err(RejectReason::TooLarge);
        }
        Ok(Self {
            job_id,
            name,
            shape,
            bytes,
            sha256,
            next_index: 0,
            text: String::new(),
            pending_cr: false,
            tools: Vec::new(),
        })
    }

    /// The assembly with the tool table of a canonical job (`SubmitJob.tools`).
    #[must_use]
    pub(crate) fn with_tools(mut self, tools: Vec<JobTool>) -> Self {
        self.tools = tools;
        self
    }

    /// The tool table, given up before the assembly is finished.
    pub(crate) fn take_tools(&mut self) -> Vec<JobTool> {
        std::mem::take(&mut self.tools)
    }

    /// The announced hash.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// The announced size in bytes.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The job being assembled.
    #[must_use]
    pub fn job_id(&self) -> Uuid {
        self.job_id
    }

    /// True once the announced number of bytes has arrived.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.text.len() as u64 == self.bytes
    }

    /// Takes the next chunk.
    ///
    /// # Errors
    /// [`ChunkError::UnknownJob`] for another `job_id`; otherwise a rejection (gap or repeat is
    /// `HashMismatch`, size is `TooLarge`, a byte outside the dialect's rule is `NotAscii`).
    pub fn push(&mut self, job_id: Uuid, index: u32, text: &str) -> Result<(), ChunkError> {
        if job_id != self.job_id {
            return Err(ChunkError::UnknownJob);
        }
        if index != self.next_index {
            return Err(ChunkError::Reject(RejectReason::HashMismatch));
        }
        if text.len() > MAX_CHUNK_BYTES || (self.text.len() + text.len()) as u64 > self.bytes {
            return Err(ChunkError::Reject(RejectReason::TooLarge));
        }
        let Some(next) = self.next_index.checked_add(1) else {
            return Err(ChunkError::Reject(RejectReason::TooLarge));
        };
        self.check_ascii(text)?;
        self.text.push_str(text);
        self.next_index = next;
        Ok(())
    }

    fn check_ascii(&mut self, text: &str) -> Result<(), ChunkError> {
        let bad = ChunkError::Reject(RejectReason::NotAscii);
        for byte in text.bytes() {
            if self.pending_cr && byte != b'\n' {
                return Err(bad);
            }
            self.pending_cr = byte == b'\r';
            let etx = byte == 0x03 && self.shape.dialect == Dialect::Gpgl;
            if !(etx || byte == b'\n' || byte == b'\r' || (0x20..=0x7E).contains(&byte)) {
                return Err(bad);
            }
        }
        Ok(())
    }

    /// Checks the whole text and hands the job over.
    ///
    /// # Errors
    /// `NotAscii` for a lone `\r` at the end, `HashMismatch` when the text is short or its hash
    /// differs from the announced one.
    pub fn finish(self) -> Result<Job, RejectReason> {
        if self.pending_cr {
            return Err(RejectReason::NotAscii);
        }
        let hash = sha256_hex(&self.text);
        if !self.is_full() || hash != self.sha256 {
            return Err(RejectReason::HashMismatch);
        }
        Ok(Job {
            job_id: self.job_id,
            name: self.name,
            kind: self.shape.kind,
            dialect: self.shape.dialect,
            mode: self.shape.mode,
            text: Arc::from(self.text),
        })
    }
}

/// SHA-256 of `text`, lower-case hex.
#[must_use]
pub fn sha256_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// Checks a whole stored text as chunks would be (size, ASCII, hash); the refusal's reason.
///
/// # Errors
/// The [`RejectReason`] a chunked send of this text would get.
pub(crate) fn check_whole(
    job_id: Uuid,
    name: &str,
    shape: JobShape,
    bytes: u64,
    sha256: &str,
    text: &str,
) -> Result<Job, RejectReason> {
    let mut assembly = Assembly::begin(job_id, name.to_owned(), shape, bytes, sha256.to_owned())?;
    let mut rest = text;
    let mut index = 0;
    while !rest.is_empty() {
        let mut end = rest.len().min(MAX_CHUNK_BYTES);
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let (part, tail) = rest.split_at(end);
        match assembly.push(job_id, index, part) {
            Ok(()) => {}
            Err(ChunkError::Reject(reason)) => return Err(reason),
            Err(ChunkError::UnknownJob) => return Err(RejectReason::HashMismatch),
        }
        rest = tail;
        index += 1;
    }
    assembly.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_index_that_would_overflow_is_too_large() {
        let mut assembly = Assembly::begin(
            Uuid::nil(),
            "a".to_owned(),
            JobShape::laser(JobKind::Job),
            10,
            String::new(),
        )
        .unwrap();
        assembly.next_index = u32::MAX;
        assert_eq!(
            assembly.push(Uuid::nil(), u32::MAX, "G0"),
            Err(ChunkError::Reject(RejectReason::TooLarge))
        );
    }

    fn gpgl(text: &str) -> Result<(), ChunkError> {
        let shape = JobShape {
            kind: JobKind::Job,
            dialect: Dialect::Gpgl,
            mode: None,
        };
        let mut assembly =
            Assembly::begin(Uuid::nil(), "a".to_owned(), shape, 100, String::new()).unwrap();
        assembly.push(Uuid::nil(), 0, text)
    }

    #[test]
    fn etx_ends_gpgl_commands_and_is_refused_in_the_other_dialects() {
        assert_eq!(gpgl("FN0\u{3}M10,10\u{3}"), Ok(()));
        assert_eq!(
            gpgl("M\u{4}"),
            Err(ChunkError::Reject(RejectReason::NotAscii))
        );
        let mut hpgl = Assembly::begin(
            Uuid::nil(),
            "a".to_owned(),
            JobShape {
                kind: JobKind::Job,
                dialect: Dialect::Hpgl,
                mode: None,
            },
            100,
            String::new(),
        )
        .unwrap();
        assert_eq!(
            hpgl.push(Uuid::nil(), 0, "PU0,0;\u{3}"),
            Err(ChunkError::Reject(RejectReason::NotAscii))
        );
    }

    #[test]
    fn a_command_ends_at_lf_or_at_etx() {
        assert_eq!(Dialect::Gcode.command_count("G0\nG1\n"), 2);
        assert_eq!(Dialect::Hpgl.command_count("IN;\nPU;"), 2);
        assert_eq!(Dialect::Gpgl.command_count("FN0\u{3}M1,1\u{3}"), 2);
        assert_eq!(Dialect::Gpgl.command_count(""), 0);
    }
}
