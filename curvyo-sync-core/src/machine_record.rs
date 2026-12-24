//! The machine record v1 (`specs/yccg-cloud` adrs.md §d.2.4 step 4, §d.7 A1): the one record an
//! enrolling app writes, sealed, into a machine room, naming the connector the room is for.
//!
//! Layout (all integers big-endian): `b"CMR"`, version `1`, the name as `len u16 ‖ UTF-8` (1 to
//! 255 bytes), the connector's cloud identity (64 bytes, `Identity::to_bytes`), `0` or `1`
//! followed by the 32-byte SHA-256 of its TLS SPKI when it listens on the local network, then
//! the assigned workspaces as `count u16 ‖ 16 bytes each` (empty in slice d). A rotation
//! rewrites it with the next identity (§d.2.9). The connector reads no records; the apps check a
//! channel's peer and a LAN pairing's pin against it.

use curvyo_crypto_core::{DocumentId, Identity};

/// The record's magic and version.
const MAGIC: &[u8; 4] = b"CMR\x01";
/// The longest name in bytes.
pub const MACHINE_NAME_MAX: usize = 255;

/// What the machine record says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineRecord {
    /// The connector's name.
    pub name: String,
    /// The connector's cloud identity.
    pub connector: Identity,
    /// The SHA-256 of the connector's TLS SPKI when it listens on the local network.
    pub lan_spki_sha256: Option<[u8; 32]>,
    /// The workspaces the machine is shared into (none in slice d).
    pub workspaces: Vec<DocumentId>,
}

/// Why bytes are not a machine record v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MachineRecordError {
    /// Another magic, version or length, or a name that is not 1 to 255 bytes of UTF-8.
    #[error("not a machine record v1")]
    Malformed,
}

impl MachineRecord {
    /// The record's bytes.
    ///
    /// # Errors
    /// `Malformed` for an empty or too long name or more than 65,535 workspaces.
    pub fn encode(&self) -> Result<Vec<u8>, MachineRecordError> {
        let name = self.name.as_bytes();
        if name.is_empty() || name.len() > MACHINE_NAME_MAX {
            return Err(MachineRecordError::Malformed);
        }
        let count =
            u16::try_from(self.workspaces.len()).map_err(|_| MachineRecordError::Malformed)?;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(0).to_be_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(&self.connector.to_bytes());
        match &self.lan_spki_sha256 {
            Some(hash) => {
                out.push(1);
                out.extend_from_slice(hash);
            }
            None => out.push(0),
        }
        out.extend_from_slice(&count.to_be_bytes());
        for workspace in &self.workspaces {
            out.extend_from_slice(&workspace.0);
        }
        Ok(out)
    }

    /// Reads a record v1.
    ///
    /// # Errors
    /// `Malformed`.
    pub fn decode(bytes: &[u8]) -> Result<Self, MachineRecordError> {
        let mut rest = bytes
            .strip_prefix(MAGIC.as_slice())
            .ok_or(MachineRecordError::Malformed)?;
        let name_len = usize::from(u16::from_be_bytes(take(&mut rest)?));
        if name_len == 0 || name_len > MACHINE_NAME_MAX {
            return Err(MachineRecordError::Malformed);
        }
        let name = String::from_utf8(take_n(&mut rest, name_len)?.to_vec())
            .map_err(|_| MachineRecordError::Malformed)?;
        let connector = Identity::from_bytes(&take::<64>(&mut rest)?);
        let lan_spki_sha256 = match take::<1>(&mut rest)? {
            [0] => None,
            [1] => Some(take::<32>(&mut rest)?),
            _ => return Err(MachineRecordError::Malformed),
        };
        let count = usize::from(u16::from_be_bytes(take(&mut rest)?));
        let mut workspaces = Vec::with_capacity(count);
        for _ in 0..count {
            workspaces.push(DocumentId(take::<16>(&mut rest)?));
        }
        if !rest.is_empty() {
            return Err(MachineRecordError::Malformed);
        }
        Ok(Self {
            name,
            connector,
            lan_spki_sha256,
            workspaces,
        })
    }
}

fn take_n<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], MachineRecordError> {
    if rest.len() < n {
        return Err(MachineRecordError::Malformed);
    }
    let (head, tail) = rest.split_at(n);
    *rest = tail;
    Ok(head)
}

fn take<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], MachineRecordError> {
    take_n(rest, N)?
        .try_into()
        .map_err(|_| MachineRecordError::Malformed)
}
