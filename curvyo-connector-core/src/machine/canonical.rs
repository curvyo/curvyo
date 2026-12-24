//! Takes a canonical job into the job machine, translated once when its last chunk has passed the
//! hash check (ADR 3vpj decisions 1, 3, 4).

use std::sync::Arc;

use super::{Machine, Output};
use crate::assembly::{Job, sha256_hex};
use crate::canonical::{BLOCKS_FORMAT, Blocks, Refused, canonize};
use crate::message::{Dialect, DroppedWord, Message, RejectDetail, RejectReason};

/// The words of a laser job refused by `LinuxCNC` (Decision z3bf).
pub const LINUXCNC_SPINDLE_ONLY: &str = "LinuxCNC takes spindle jobs only for now";
use uuid::Uuid;

/// A job the machine takes in: the job as it streams, its hash, the dropped words.
pub(super) struct Taken {
    pub(super) job: Job,
    pub(super) sha256: String,
    pub(super) warnings: Vec<DroppedWord>,
}

impl Machine {
    pub(super) fn reject(out: &mut Output, job_id: Uuid, reason: RejectReason) {
        out.messages.push(Message::JobRejected {
            job_id,
            reason,
            detail: None,
        });
    }

    /// Whether this machine takes a job of `dialect`: a canonical job only from a controller that
    /// took canonical jobs (its facts came) and speaks G-code, so an HPGL or GP-GL cutter, Duet
    /// or Smoothie never gets one (`DialectMismatch` before any byte).
    pub(super) fn takes_dialect(&self, dialect: Dialect) -> bool {
        match dialect {
            Dialect::Rs274ngc => self.speaks.0 == Dialect::Gcode && self.canonical.is_some(),
            other => other == self.speaks.0,
        }
    }

    /// The job as the machine holds it: a canonical job is parsed and translated with the
    /// controller's facts and its block table is kept; any other job is taken as it is.
    pub(super) fn take(&mut self, job: Job, announced: String) -> Result<Taken, Refused> {
        if job.dialect != Dialect::Rs274ngc {
            return Ok(Taken {
                job,
                sha256: announced,
                warnings: Vec::new(),
            });
        }
        let Some(facts) = self.canonical else {
            return Err(Refused {
                reason: RejectReason::DialectMismatch,
                detail: None,
            });
        };
        let done = canonize(&job.text, &announced, (job.mode, self.speaks.1), &facts)
            .map_err(|refused| self.mode_words(refused))?;
        let text: Arc<str> = Arc::from(done.text);
        let sha256 = sha256_hex(&text);
        self.blocks.insert(job.job_id, Arc::new(done.blocks));
        Ok(Taken {
            job: Job {
                dialect: Dialect::Gcode,
                mode: Some(done.mode),
                text,
                ..job
            },
            sha256,
            warnings: done.warnings,
        })
    }

    /// A `ModeMismatch` of a `LinuxCNC` machine says why (`specs/bkdk` S1-C28, adrs C18).
    pub(super) fn mode_words(&self, refused: Refused) -> Refused {
        if refused.reason == RejectReason::ModeMismatch
            && refused.detail.is_none()
            && self.family == crate::canonical::Family::LinuxCnc
        {
            return Refused {
                reason: refused.reason,
                detail: Some(RejectDetail {
                    line: 0,
                    word: String::new(),
                    text: LINUXCNC_SPINDLE_ONLY.to_owned(),
                }),
            };
        }
        refused
    }

    pub(super) fn reject_with(out: &mut Output, job_id: Uuid, refusal: Refused) {
        out.messages.push(Message::JobRejected {
            job_id,
            reason: refusal.reason,
            detail: refusal.detail,
        });
    }

    /// The block tables of the stored jobs, for `jobs/<id>.blocks.json`.
    #[must_use]
    pub fn stored_blocks(&self) -> Vec<(Uuid, Arc<Blocks>)> {
        self.stored_texts()
            .into_iter()
            .filter_map(|(id, _)| self.blocks.get(&id).map(|b| (id, Arc::clone(b))))
            .collect()
    }

    /// Takes the block tables a restart found next to the jobs it restored. A table that does not
    /// fit its job (another format or line count) is dropped, so that job is Continued as dialect text.
    pub fn adopt_blocks(&mut self, tables: Vec<(Uuid, Blocks)>) {
        for (id, table) in tables {
            let fits = table.format == BLOCKS_FORMAT
                && self
                    .list
                    .get(id)
                    .is_some_and(|i| usize::try_from(i.entry.lines) == Ok(table.line_map.len()));
            if fits {
                self.blocks.insert(id, Arc::new(table));
            }
        }
        self.plan_all();
        self.last_list = Some(self.job_list());
    }
}
