//! The records inside one Noise plaintext of a connector channel (yccg-cloud adrs.md §d.2.3):
//! `kind u8 ‖ body`.

use curvyo_crypto_core::noise::NOISE_MAX_PLAINTEXT;

/// Kind byte of a part of a frame that more parts follow.
pub const RECORD_MORE: u8 = 0x01;
/// Kind byte of the last (or only) part of a frame.
pub const RECORD_LAST: u8 = 0x02;
/// Kind byte of a credit grant: body `n u16` little-endian.
pub const RECORD_CREDIT: u8 = 0x03;
/// Kind byte of a whole priority frame (Stop or Pause), sent without credit.
pub const RECORD_PRIORITY: u8 = 0x04;
/// The longest body of one record: a Noise plaintext less the kind byte.
pub const CHANNEL_RECORD_BODY_MAX: usize = NOISE_MAX_PLAINTEXT - 1;

/// One decoded record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Record {
    /// A part of a frame; `last` ends it.
    Part { last: bool, body: Vec<u8> },
    /// `n` more data records may be sent.
    Credit(u16),
    /// A whole frame handled before every queued one.
    Priority(Vec<u8>),
}

impl Record {
    /// The plaintext of this record.
    pub(crate) fn encode(&self) -> Vec<u8> {
        let (kind, body): (u8, &[u8]) = match self {
            Self::Part { last: false, body } => (RECORD_MORE, body),
            Self::Part { last: true, body } => (RECORD_LAST, body),
            Self::Credit(n) => {
                let mut out = vec![RECORD_CREDIT];
                out.extend_from_slice(&n.to_le_bytes());
                return out;
            }
            Self::Priority(body) => (RECORD_PRIORITY, body),
        };
        let mut out = Vec::with_capacity(1 + body.len());
        out.push(kind);
        out.extend_from_slice(body);
        out
    }

    /// Reads one plaintext; `None` for an empty plaintext, an unknown kind, a credit body of
    /// another length than 2 or an empty priority frame.
    pub(crate) fn decode(plaintext: &[u8]) -> Option<Self> {
        let (&kind, body) = plaintext.split_first()?;
        match kind {
            RECORD_MORE => Some(Self::Part {
                last: false,
                body: body.to_vec(),
            }),
            RECORD_LAST => Some(Self::Part {
                last: true,
                body: body.to_vec(),
            }),
            RECORD_CREDIT => {
                let bytes: [u8; 2] = body.try_into().ok()?;
                Some(Self::Credit(u16::from_le_bytes(bytes)))
            }
            RECORD_PRIORITY if !body.is_empty() => Some(Self::Priority(body.to_vec())),
            _ => None,
        }
    }

    /// Splits one frame into parts of at most [`CHANNEL_RECORD_BODY_MAX`] bytes; an empty frame
    /// is one empty `Last`.
    pub(crate) fn parts(frame: &[u8]) -> Vec<Self> {
        if frame.is_empty() {
            return vec![Self::Part {
                last: true,
                body: Vec::new(),
            }];
        }
        let count = frame.len().div_ceil(CHANNEL_RECORD_BODY_MAX);
        frame
            .chunks(CHANNEL_RECORD_BODY_MAX)
            .enumerate()
            .map(|(i, chunk)| Self::Part {
                last: i + 1 == count,
                body: chunk.to_vec(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_record_reads_back() {
        for record in [
            Record::Part {
                last: false,
                body: vec![1, 2],
            },
            Record::Part {
                last: true,
                body: Vec::new(),
            },
            Record::Credit(513),
            Record::Priority(b"{}".to_vec()),
        ] {
            assert_eq!(Record::decode(&record.encode()), Some(record));
        }
        assert_eq!(Record::Credit(513).encode(), [0x03, 0x01, 0x02]);
    }

    #[test]
    fn bad_records_are_refused() {
        for bad in [
            &[][..],
            &[0x00][..],
            &[0x05, 1][..],
            &[0x03, 1][..],
            &[0x03, 1, 2, 3][..],
            &[0x04][..],
        ] {
            assert_eq!(Record::decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_frame_splits_at_the_record_limit() {
        let frame = vec![7; CHANNEL_RECORD_BODY_MAX * 2 + 1];
        let parts = Record::parts(&frame);
        assert_eq!(parts.len(), 3);
        assert!(matches!(&parts[2], Record::Part { last: true, body } if body.len() == 1));
        assert!(
            matches!(&parts[0], Record::Part { last: false, body } if body.len() == CHANNEL_RECORD_BODY_MAX)
        );
        assert_eq!(Record::parts(&[1; 10]).len(), 1);
    }
}
