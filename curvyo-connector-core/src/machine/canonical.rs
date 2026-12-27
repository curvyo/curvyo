//! Takes a canonical job into the job machine, translated once when its last chunk has passed the
//! hash check (ADR 3vpj decisions 1, 3, 4).

use std::sync::Arc;

use super::{Machine, Output};
use crate::assembly::{Job, sha256_hex};
use crate::canonical::{BLOCKS_FORMAT, Blocks, Held, Refused, StoredConfig, canonize};
use crate::message::{Dialect, DroppedWord, JobMode, JobTool, Message, RejectDetail, RejectReason};

/// The words of a canonical job refused while the stored machine config is of a newer format
/// (`specs/bkdk` S1b-C6).
pub const CONFIG_NEWER: &str = "This machine's config needs a newer connector";
/// The words of a canonical job refused while the stored machine config holds what this
/// connector cannot read (`specs/bkdk` S1b-C23).
pub const CONFIG_UNREADABLE: &str = "This machine needs a newer connector";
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
    pub(super) fn take(
        &mut self,
        job: Job,
        announced: String,
        tools: &[JobTool],
    ) -> Result<Taken, Refused> {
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
        if let Some(words) = self.config_refusal() {
            return Err(Refused {
                reason: RejectReason::NotCanonical,
                detail: Some(RejectDetail {
                    line: 0,
                    word: String::new(),
                    text: words.to_owned(),
                }),
            });
        }
        let held = Held {
            stored: self.config_held.as_ref(),
            tools,
            travel: self.travel.as_ref(),
            addons: &self.addons,
            unavailable: &self.unavailable,
        };
        let done = canonize(
            &job.text,
            &announced,
            (job.mode, self.controller_mode()),
            &facts,
            &held,
        )
        .map_err(|refused| self.mode_words(refused))?;
        Self::check_ascii(&done.text)?;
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

    /// The translated text is printable ASCII and line feeds, the rule the dialect text gets. A
    /// header line of the config is stored as typed, so a non-ASCII one is refused here, with no
    /// line to name (`NotAscii`, adrs.md C18).
    fn check_ascii(text: &str) -> Result<(), Refused> {
        if text
            .bytes()
            .all(|b| b == b'\n' || (0x20..=0x7E).contains(&b))
        {
            Ok(())
        } else {
            Err(Refused {
                reason: RejectReason::NotAscii,
                detail: None,
            })
        }
    }

    /// The mode the controller is known to drive; `None` for a family that takes either (the
    /// config's keys then decide, S4-C7).
    pub(super) fn controller_mode(&self) -> Option<JobMode> {
        if crate::canonical::row(self.family).takes_either_mode {
            None
        } else {
            self.speaks.1
        }
    }

    /// A `ModeMismatch` of a `LinuxCNC` machine says why (`specs/bkdk` S1-C28, adrs C18).
    pub(super) fn mode_words(&self, refused: Refused) -> Refused {
        if refused.reason == RejectReason::ModeMismatch
            && refused.detail.is_none()
            && !crate::canonical::row(self.family).laser
        {
            return Refused {
                reason: refused.reason,
                detail: Some(RejectDetail {
                    line: 0,
                    word: String::new(),
                    text: format!(
                        "{} takes spindle jobs only for now",
                        crate::canonical::row(self.family).name
                    ),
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

    /// Tells the machine whether the stored config is of a newer format than it reads.
    pub fn set_config_newer(&mut self, newer: bool) {
        self.config_newer = newer;
    }

    /// Tells the machine the stored config holds what this connector cannot read (a dialect key it
    /// does not know): a canonical job is refused, a dialect-text job is still taken.
    pub fn set_config_unreadable(&mut self, unreadable: bool) {
        self.config_unreadable = unreadable;
    }

    /// Tells the machine the connector's own add-ons: each id and whether it takes flow steps.
    pub fn set_addons(&mut self, addons: Vec<(String, bool)>) {
        self.addons = addons;
    }

    /// Tells the machine which add-ons cannot run their hook and why (the cause words of
    /// `Addons`): a job with a hook output on one is refused before its first byte is sent.
    pub fn set_unavailable(&mut self, unavailable: Vec<(String, String)>) {
        self.unavailable = unavailable;
    }

    /// Why a canonical job is refused whatever its text, when the stored config is of a newer
    /// format or cannot be read.
    fn config_refusal(&self) -> Option<&'static str> {
        if self.config_newer {
            Some(CONFIG_NEWER)
        } else if self.config_unreadable {
            Some(CONFIG_UNREADABLE)
        } else {
            None
        }
    }

    /// Tells the machine the config the connector holds, with its `base`; `None` when it holds
    /// none or one this connector cannot read. A canonical job is translated with it when it is
    /// taken, and a job already held keeps the translation it got (`specs/bkdk` S1b-C29).
    pub fn set_machine_config(&mut self, stored: Option<StoredConfig>) {
        self.config_held = stored;
    }

    /// The config the connector holds, when it holds a readable one.
    #[must_use]
    pub fn machine_config(&self) -> Option<&machine_formats_core::gcode::MachineConfig> {
        self.config_held.as_ref().map(|stored| &stored.config)
    }

    /// Whether the stored config is of a newer format than this machine reads.
    #[must_use]
    pub fn config_newer(&self) -> bool {
        self.config_newer
    }

    /// Whether the stored config holds what this machine cannot read.
    #[must_use]
    pub const fn config_unreadable(&self) -> bool {
        self.config_unreadable
    }

    /// The box the controller's travel allows, when it reported one.
    #[must_use]
    pub fn travel(&self) -> Option<&crate::jog::TravelBox> {
        self.travel.as_ref()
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
