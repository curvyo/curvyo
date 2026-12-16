//! The client side of one backup exchange with the relay (ADR 0040 decision 13, ADR zway
//! decisions 4 and 5): one read, write, delete or link of a passkey's or a recovery code's
//! record over one connection.

use curvyo_crypto_core::{BackupContent, BackupKeys, BackupOp, BackupWriteKey, CryptoError};

use crate::frame::{ClientFrame, RefusalReason, RelayFrame};

/// How one exchange ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupOutcome {
    /// The record was read and opened.
    Read(BackupContent),
    /// The record is stored (put), gone (delete) or linked (link).
    Done,
    /// The relay refused: `Unknown` means no backup for this passkey on this server.
    Refused(RefusalReason),
    /// The relay sent a record this passkey does not open, or a frame out of order.
    Damaged,
    /// The connection ended before an answer.
    Failed,
}

enum Request {
    Read(BackupKeys),
    Put(BackupWriteKey, Vec<u8>),
    Delete(BackupWriteKey),
    Link(BackupWriteKey, [u8; 16]),
}

/// One exchange: the first frame to send, the answers to the relay's frames, the outcome.
pub struct BackupExchange {
    request: Request,
    outcome: Option<BackupOutcome>,
}

impl BackupExchange {
    /// Reads the record of the passkey whose PRF output is `prf_output`.
    #[must_use]
    pub fn read(prf_output: &[u8; 32]) -> Self {
        Self::read_keys(BackupKeys::derive(prf_output))
    }

    /// Reads the record these keys name and opens it (a recovery code's record, ADR zway
    /// decision 4); the caller checks what it holds.
    #[must_use]
    pub fn read_keys(keys: BackupKeys) -> Self {
        Self::new(Request::Read(keys))
    }

    /// Stores `content` sealed with `nonce` (24 fresh bytes) as the passkey's record.
    ///
    /// # Errors
    /// `Malformed` for a server address or name over its limit.
    pub fn write(
        prf_output: &[u8; 32],
        content: &BackupContent,
        nonce: &[u8; 24],
    ) -> Result<Self, CryptoError> {
        let keys = BackupKeys::derive(prf_output);
        let record = keys.seal(content, nonce)?;
        Ok(Self::put_sealed(keys.writer().clone(), record))
    }

    /// Stores `record`, already sealed by the keys `writer` belongs to, under its id.
    #[must_use]
    pub fn put_sealed(writer: BackupWriteKey, record: Vec<u8>) -> Self {
        Self::new(Request::Put(writer, record))
    }

    /// Deletes the passkey's record.
    #[must_use]
    pub fn delete(prf_output: &[u8; 32]) -> Self {
        Self::delete_with(BackupKeys::derive(prf_output).writer().clone())
    }

    /// Deletes the record `writer` names; the write key alone suffices (an old recovery code's
    /// record, deleted by any group device with its `backup_write`).
    #[must_use]
    pub fn delete_with(writer: BackupWriteKey) -> Self {
        Self::new(Request::Delete(writer))
    }

    /// Links the record `writer` names to `account`, the owner of the ticket the connection
    /// presented first (ADR zway decision 5); the record's bytes stay as they are.
    #[must_use]
    pub fn link(writer: BackupWriteKey, account: [u8; 16]) -> Self {
        Self::new(Request::Link(writer, account))
    }

    fn new(request: Request) -> Self {
        Self {
            request,
            outcome: None,
        }
    }

    /// The frame that opens the connection (after a `Ticket`, if the caller sends one).
    #[must_use]
    pub fn first_frame(&self) -> Vec<u8> {
        match &self.request {
            Request::Read(keys) => ClientFrame::BackupGet { id: keys.id() },
            Request::Put(writer, _) | Request::Delete(writer) | Request::Link(writer, _) => {
                ClientFrame::BackupBegin { id: writer.id() }
            }
        }
        .encode()
    }

    /// Takes one relay frame; returns the frame to answer with, if any.
    pub fn receive(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        if self.outcome.is_some() {
            return None;
        }
        let frame = RelayFrame::decode(bytes);
        let outcome = match (&self.request, frame) {
            (_, Ok(RelayFrame::Refused { reason })) => BackupOutcome::Refused(reason),
            (Request::Read(keys), Ok(RelayFrame::BackupRecord { record })) => keys
                .open(&record)
                .map_or(BackupOutcome::Damaged, BackupOutcome::Read),
            (Request::Put(writer, record), Ok(RelayFrame::Challenge { nonce })) => {
                let frame = ClientFrame::BackupPut {
                    write_key: writer.write_key(),
                    signature: writer.sign_write(BackupOp::Put, &nonce, record),
                    record: record.clone(),
                };
                return Some(frame.encode());
            }
            (Request::Delete(writer), Ok(RelayFrame::Challenge { nonce })) => {
                let frame = ClientFrame::BackupDelete {
                    signature: writer.sign_write(BackupOp::Delete, &nonce, &[]),
                };
                return Some(frame.encode());
            }
            (Request::Link(writer, account), Ok(RelayFrame::Challenge { nonce })) => {
                let frame = ClientFrame::BackupLink {
                    signature: writer.sign_link(account, &nonce),
                };
                return Some(frame.encode());
            }
            (
                Request::Put(..) | Request::Delete(_) | Request::Link(..),
                Ok(RelayFrame::BackupDone),
            ) => BackupOutcome::Done,
            _ => BackupOutcome::Damaged,
        };
        self.outcome = Some(outcome);
        None
    }

    /// The connection ended: an exchange without an answer failed.
    pub fn closed(&mut self) {
        self.outcome.get_or_insert(BackupOutcome::Failed);
    }

    /// The outcome once the exchange ended; taken once.
    pub fn take_outcome(&mut self) -> Option<BackupOutcome> {
        self.outcome.take()
    }

    /// Whether the exchange ended.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.outcome.is_some()
    }
}
