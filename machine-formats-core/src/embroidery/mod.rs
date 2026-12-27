//! The embroidery file formats, each turning a stitch list into file bytes and back, with no machine link (`specs/bkdk-canonical-machine-interface` slice 5, S5-C7, S5-C8).

mod formats;
mod read;
mod stitch;
mod stitch_steps;
mod thread_charts;
mod thread_colour;
mod thread_match;

pub use formats::dst::read::{DstError, DstRead, read_dst};
pub use formats::dst::write::{Extents, extents, write_dst};
pub use formats::jef::write::jef_colours;
pub use formats::pes::pec_write::pec_colours;
pub use read::{EmbroideryRead, FALLBACK_THREADS, ReadBlock, ReadThread};
pub use stitch::{Stitch, StitchKind, StitchPoint, TenthMm};
pub use stitch_steps::split;
pub use thread_colour::ThreadColour;

/// What a writer receives: the label and stitch list of the job, the thread of each colour
/// block in sewing order and the name of each colour block (VP3 writes them).
#[derive(Debug, Clone, Copy)]
pub struct StitchJob<'a> {
    /// The producer text VP3 writes into its header and design block (the caller words it).
    pub producer: &'a str,
    /// The page name.
    pub label: &'a str,
    /// The stitch list.
    pub stitches: &'a [Stitch],
    /// The thread of each colour block.
    pub threads: &'a [ThreadColour],
    /// The name of each colour block.
    pub names: &'a [String],
}

/// Why a stitch list cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    /// A step is longer than 12.1 mm in X or Y (the plan splits them).
    #[error("a step is longer than 12.1 mm")]
    StepTooLong,
}

/// One embroidery file format. Every format has a writer and a reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// Tajima DST.
    Dst,
    /// Janome JEF.
    Jef,
    /// Melco EXP.
    Exp,
    /// Brother PES version 1 with its PEC block.
    Pes,
    /// Pfaff VP3.
    Vp3,
    /// Singer XXX.
    Xxx,
    /// Barudan U01.
    U01,
}

impl Format {
    /// The file of `job` in this format.
    ///
    /// # Errors
    /// [`WriteError::StepTooLong`] from the DST writer for a step past its limit.
    pub fn write(self, job: &StitchJob) -> Result<Vec<u8>, WriteError> {
        match self {
            Self::Dst => write_dst(job.label, job.stitches),
            Self::Jef => Ok(formats::jef::write::write_jef(job.stitches, job.threads)),
            Self::Exp => Ok(formats::exp::write::write_exp(job.stitches)),
            Self::Pes => Ok(formats::pes::write::write_pes(
                job.label,
                job.stitches,
                job.threads,
            )),
            Self::Vp3 => Ok(formats::vp3::write::write_vp3(
                job.producer,
                job.stitches,
                job.threads,
                job.names,
            )),
            Self::Xxx => Ok(formats::xxx::write::write_xxx(job.stitches, job.threads)),
            Self::U01 => Ok(formats::u01::write::write_u01(job.stitches)),
        }
    }

    /// The file `bytes` read as this format. A file that is not the format or is damaged gives
    /// what was read before the damage, possibly nothing.
    #[must_use]
    pub fn read(self, bytes: &[u8]) -> EmbroideryRead {
        match self {
            Self::Dst => formats::dst::read::read(bytes),
            Self::Jef => formats::jef::read::read(bytes),
            Self::Exp => formats::exp::read::read(bytes),
            Self::Pes => formats::pes::read::read(bytes),
            Self::Vp3 => formats::vp3::read::read(bytes),
            Self::Xxx => formats::xxx::read::read(bytes),
            Self::U01 => formats::u01::read::read(bytes),
        }
    }
}

/// The licence notice of the pyembroidery code ported into this module: its pin, the files and
/// the MIT text (`NOTICE.md`), compiled in for the app's Licences view.
pub const NOTICE: &str = include_str!("../../NOTICE.md");
