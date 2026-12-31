//! How a machine profile of any family reaches its machine (ADR 0097 §3): the connector address,
//! the machine on that connector, the controller port and the baud rate, as stored data.

use serde::{Deserialize, Serialize};

/// The most characters of the connector address and of the controller port.
pub const MAX_CONNECTION_CHARS: usize = 200;
/// The most characters of a machine id: a UUID's.
const MAX_MACHINE_ID_CHARS: usize = 36;

/// The serial baud rate of the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct BaudRate(u32);

impl BaudRate {
    /// The smallest value.
    pub const MIN: u32 = 1;
    /// The largest value.
    pub const MAX: u32 = 4_000_000;
    /// The value of a new profile.
    pub const DEFAULT: Self = Self(115_200);

    /// The value `n`, `None` outside the range.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u32::try_from(n)
            .ok()
            .filter(|n| (Self::MIN..=Self::MAX).contains(n))
            .map(Self)
    }

    /// The plain number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for BaudRate {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<u64> for BaudRate {
    type Error = &'static str;
    fn try_from(n: u64) -> Result<Self, Self::Error> {
        Self::new(n).ok_or("out of range")
    }
}

impl From<BaudRate> for u64 {
    fn from(value: BaudRate) -> Self {
        Self::from(value.0)
    }
}

/// How a profile reaches its machine: stored data only, read by the connector (`0064`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Connection {
    /// The connector's address, up to [`MAX_CONNECTION_CHARS`] characters.
    pub connector_address: String,
    /// The controller port (`/dev/ttyUSB0`, `COM3`), up to [`MAX_CONNECTION_CHARS`] characters.
    pub controller_port: String,
    /// The baud rate.
    pub baud_rate: BaudRate,
    /// The machine on that connector (`specs/0177` MM13), an opaque id as [`is_machine_id`] says;
    /// `None` until one is picked or taken.
    pub machine_id: Option<String>,
}

/// Whether `text` can be a connector's machine id: 1 to 36 characters of `0-9`, `a-f` and `-`.
#[must_use]
pub fn is_machine_id(text: &str) -> bool {
    (1..=MAX_MACHINE_ID_CHARS).contains(&text.len())
        && text
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f' | b'-'))
}

impl Connection {
    /// Whether the address and the port are within [`MAX_CONNECTION_CHARS`] and the machine id is
    /// one.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.connector_address.chars().count() <= MAX_CONNECTION_CHARS
            && self.controller_port.chars().count() <= MAX_CONNECTION_CHARS
            && self.machine_id.as_deref().is_none_or(is_machine_id)
    }

    /// This connection with what the maker typed: the machine id stays with an unchanged address
    /// and is cleared by another one (MM13).
    #[must_use]
    pub fn retyped(&self, address: String, port: String, baud_rate: BaudRate) -> Self {
        let same = address.trim() == self.connector_address.trim();
        Self {
            machine_id: self.machine_id.clone().filter(|_| same),
            connector_address: address,
            controller_port: port,
            baud_rate,
        }
    }
}

/// The `connection` object of a machine record of any family.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionJson {
    connector_address: String,
    controller_port: String,
    baud_rate: BaudRate,
    /// Written when set, from the family's record format with machine ids on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    machine_id: Option<String>,
}

impl ConnectionJson {
    /// The connection, valid; `None` for a damaged one, a machine id in a record of a format
    /// without them (`ids` false) among them.
    #[must_use]
    pub fn read(self, ids: bool) -> Option<Connection> {
        let connection = Connection {
            connector_address: self.connector_address,
            controller_port: self.controller_port,
            baud_rate: self.baud_rate,
            machine_id: self.machine_id,
        };
        (connection.is_valid() && (ids || connection.machine_id.is_none())).then_some(connection)
    }
}

impl From<&Connection> for ConnectionJson {
    fn from(connection: &Connection) -> Self {
        Self {
            connector_address: connection.connector_address.clone(),
            controller_port: connection.controller_port.clone(),
            baud_rate: connection.baud_rate,
            machine_id: connection.machine_id.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_baud_rate_has_its_range_and_default() {
        assert_eq!(BaudRate::default().get(), 115_200);
        assert!(BaudRate::new(0).is_none());
        assert_eq!(BaudRate::new(4_000_000).unwrap().get(), 4_000_000);
        assert!(BaudRate::new(4_000_001).is_none());
        assert_eq!(serde_json::to_string(&BaudRate::DEFAULT).unwrap(), "115200");
        assert!(serde_json::from_str::<BaudRate>("0").is_err());
    }

    #[test]
    fn a_connection_is_valid_up_to_200_characters_each() {
        let mut connection = Connection::default();
        assert!(connection.is_valid());
        connection.controller_port = "p".repeat(MAX_CONNECTION_CHARS);
        assert!(connection.is_valid());
        connection.connector_address = "a".repeat(MAX_CONNECTION_CHARS + 1);
        assert!(!connection.is_valid());
    }

    const ID: &str = "0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c01";

    #[test]
    fn a_machine_id_is_lower_case_hex_and_dashes_up_to_a_uuid() {
        assert!(is_machine_id(ID));
        for text in ["", "0B9A", "router", "a b", &format!("{ID}0")] {
            assert!(!is_machine_id(text), "{text:?}");
        }
    }

    /// `specs/0177` MM13: another address clears the id, a port or baud rate edit keeps it.
    #[test]
    fn only_another_address_clears_the_machine() {
        let bound = Connection {
            connector_address: "shop".into(),
            machine_id: Some(ID.into()),
            ..Connection::default()
        };
        let edited = bound.retyped(" shop".into(), "COM3".into(), BaudRate(9600));
        assert_eq!(edited.machine_id.as_deref(), Some(ID));
        let moved = bound.retyped("shop:7450".into(), String::new(), BaudRate::DEFAULT);
        assert_eq!(moved.machine_id, None);
    }

    #[test]
    fn a_machine_id_in_an_older_record_is_damage() {
        let bound = Connection {
            machine_id: Some(ID.into()),
            ..Connection::default()
        };
        assert!(ConnectionJson::from(&bound).read(false).is_none());
        assert_eq!(ConnectionJson::from(&bound).read(true), Some(bound));
        assert!(
            ConnectionJson::from(&Connection::default())
                .read(false)
                .is_some()
        );
    }
}
