//! What the connector says about itself in DNS-SD: the service type, the instance label and the
//! TXT records, as pure data (`specs/0173`, ADR 0112 decision 3).

/// The service type; the service name `curvyo-conn` fits RFC 6335's 15 characters.
pub const SERVICE_TYPE: &str = "_curvyo-conn._tcp";
/// The TXT version (`txtvers`): a changed meaning of a key needs 2.
pub const TXT_VERSION: u32 = 1;
/// The TXT key that marks a connector waiting for its first setup (`specs/crx6` criterion 20).
pub const TXT_SETUP: &str = "setup";
/// The one value of [`TXT_SETUP`].
pub const TXT_SETUP_OPEN: &str = "open";
/// The longest instance label, in bytes (a DNS label).
pub const MAX_LABEL_BYTES: usize = 63;
/// The longest TXT `name` value, in bytes; with `name=` it stays under a TXT string's 255.
pub const MAX_NAME_BYTES: usize = 250;

/// `text` cut to at most `max` bytes at a character boundary.
#[must_use]
pub fn cut(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The instance label of a connector called `name`.
#[must_use]
pub fn instance_label(name: &str) -> &str {
    cut(name, MAX_LABEL_BYTES)
}

/// The TXT records of a connector called `name` speaking `proto`: `txtvers`, `proto` and `name`,
/// then `setup=open` last when `setup_open` (a connector in maintenance mode, `specs/crx6`
/// criterion 20); a configured connector's records carry no `setup`. A new key needs a spec change.
#[must_use]
pub fn txt_records(name: &str, proto: u32, setup_open: bool) -> Vec<(&'static str, String)> {
    let mut records = vec![
        ("txtvers", TXT_VERSION.to_string()),
        ("proto", proto.to_string()),
        ("name", cut(name, MAX_NAME_BYTES).to_owned()),
    ];
    if setup_open {
        records.push((TXT_SETUP, TXT_SETUP_OPEN.to_owned()));
    }
    records
}

/// The TXT records as the byte strings `key=value` a DNS-SD registration takes.
#[must_use]
pub fn txt_strings(name: &str, proto: u32, setup_open: bool) -> Vec<Vec<u8>> {
    txt_records(name, proto, setup_open)
        .into_iter()
        .map(|(key, value)| format!("{key}={value}").into_bytes())
        .collect()
}

/// What the TXT strings of a found service say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxtRead {
    /// TXT `name`, when present.
    pub name: Option<String>,
    /// TXT `proto`; a missing or unreadable one reads as 0.
    pub proto: u32,
    /// Exactly `setup=open`; any other value or no key reads false (configured).
    pub setup_open: bool,
}

/// What the TXT strings of a found service say: `name`, `proto` and the `setup` mark. Keys it does
/// not know are ignored.
#[must_use]
pub fn read_txt(strings: &[Vec<u8>]) -> TxtRead {
    let mut read = TxtRead {
        name: None,
        proto: 0,
        setup_open: false,
    };
    for string in strings {
        let text = String::from_utf8_lossy(string);
        match text.split_once('=') {
            Some(("name", value)) => read.name = Some(value.to_owned()),
            Some(("proto", value)) => read.proto = value.parse().unwrap_or(0),
            Some((TXT_SETUP, value)) => read.setup_open = value == TXT_SETUP_OPEN,
            _ => {}
        }
    }
    read
}

/// The `ip:port` a found service is reached at: this computer's own connector at
/// `127.0.0.1:<port>` (one port, two places, `specs/0169`), an IPv4 address as is, a global IPv6
/// address in brackets. A link-local IPv6 address needs a zone id, which the app does not take,
/// so it gives `None`.
#[must_use]
pub fn address_of(ip: &str, port: u16, local: bool) -> Option<String> {
    if local {
        return Some(format!("127.0.0.1:{port}"));
    }
    match ip.parse::<core::net::IpAddr>().ok()? {
        core::net::IpAddr::V4(v4) => Some(format!("{v4}:{port}")),
        core::net::IpAddr::V6(v6) if v6.segments()[0] & 0xffc0 == 0xfe80 => None,
        core::net::IpAddr::V6(v6) => Some(format!("[{v6}]:{port}")),
    }
}

/// A connector the browse found, as the webview lists it (`specs/0173` NS6).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovered {
    /// The connector's name (TXT `name`, else the instance label).
    pub name: String,
    /// `ip:port` for the Connector address field.
    pub address: String,
    /// The protocol version of its TXT.
    pub proto: u32,
    /// This computer's own connector.
    pub local: bool,
    /// The TXT says `setup=open`: the connector waits for its first setup. Never true for an entry
    /// on this computer (`specs/crx6` criterion 23).
    pub setup_open: bool,
}

/// One sighting of a service: Avahi reports each interface and IP version on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sighting {
    /// Avahi's protocol: 0 IPv4, 1 IPv6.
    pub protocol: i32,
    /// Avahi's interface index.
    pub interface: i32,
}

/// The connectors found so far, merged from browse events: one row per instance, whatever the
/// number of interfaces and IP versions it was seen on.
#[derive(Debug, Default)]
pub struct Roster {
    found: std::collections::BTreeMap<String, std::collections::BTreeMap<Sighting, Discovered>>,
}

impl Roster {
    /// A resolved sighting of the instance `label`.
    pub fn add(&mut self, label: &str, sighting: Sighting, entry: Discovered) {
        self.found
            .entry(label.to_owned())
            .or_default()
            .insert(sighting, entry);
    }

    /// An instance went away on one interface and IP version; the row goes with its last sighting.
    pub fn remove(&mut self, label: &str, sighting: Sighting) {
        if let Some(seen) = self.found.get_mut(label) {
            seen.remove(&sighting);
            if seen.is_empty() {
                self.found.remove(label);
            }
        }
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.found.clear();
    }

    /// The rows sorted by name, then address. Of one instance's sightings its own (`local`) one
    /// wins, then IPv4 over IPv6, then the lowest interface.
    #[must_use]
    pub fn entries(&self) -> Vec<Discovered> {
        let mut rows: Vec<Discovered> = self
            .found
            .values()
            .filter_map(|seen| {
                seen.values()
                    .find(|e| e.local)
                    .or_else(|| seen.values().next())
                    .cloned()
            })
            .collect();
        rows.sort_by(|a, b| (&a.name, &a.address).cmp(&(&b.name, &b.address)));
        rows
    }
}

#[cfg(test)]
mod tests {
    fn found(name: &str, address: &str, local: bool) -> Discovered {
        Discovered {
            name: name.to_owned(),
            address: address.to_owned(),
            proto: 1,
            local,
            setup_open: false,
        }
    }

    const V4: Sighting = Sighting {
        protocol: 0,
        interface: 2,
    };
    const V6: Sighting = Sighting {
        protocol: 1,
        interface: 2,
    };

    #[test]
    fn c27_only_name_and_proto_are_read_from_the_txt() {
        let strings = [
            b"txtvers=1".to_vec(),
            b"proto=2".to_vec(),
            b"name=Workshop".to_vec(),
            b"code=123456".to_vec(),
        ];
        let read = read_txt(&strings);
        assert_eq!((read.name.as_deref(), read.proto), (Some("Workshop"), 2));
        assert!(!read.setup_open);
        let read = read_txt(&[b"proto=x".to_vec()]);
        assert_eq!((read.name, read.proto), (None, 0));
    }

    #[test]
    fn addresses_are_ipv4_global_ipv6_or_the_loopback_of_our_own() {
        assert_eq!(
            address_of("192.168.1.20", 7447, false).as_deref(),
            Some("192.168.1.20:7447")
        );
        assert_eq!(
            address_of("2001:db8::5", 7447, false).as_deref(),
            Some("[2001:db8::5]:7447")
        );
        assert_eq!(address_of("fe80::1", 7447, false), None);
        assert_eq!(address_of("not an ip", 7447, false), None);
        assert_eq!(
            address_of("192.168.1.20", 9000, true).as_deref(),
            Some("127.0.0.1:9000")
        );
    }

    #[test]
    fn c45_rows_sort_by_name_then_address_and_equal_names_stay_two_rows() {
        let mut roster = Roster::default();
        roster.add("b", V4, found("Shop", "10.0.0.9:7447", false));
        roster.add("c", V4, found("Alpha", "10.0.0.7:7447", false));
        roster.add("a", V4, found("Shop", "10.0.0.2:7447", false));
        let rows: Vec<_> = roster
            .entries()
            .iter()
            .map(|e| format!("{} {}", e.name, e.address))
            .collect();
        assert_eq!(
            rows,
            [
                "Alpha 10.0.0.7:7447",
                "Shop 10.0.0.2:7447",
                "Shop 10.0.0.9:7447"
            ]
        );
    }

    #[test]
    fn one_instance_seen_twice_is_one_row_and_leaves_with_its_last_sighting() {
        let mut roster = Roster::default();
        roster.add("x", V6, found("Shop", "[2001:db8::5]:7447", false));
        roster.add("x", V4, found("Shop", "10.0.0.2:7447", false));
        assert_eq!(roster.entries().len(), 1);
        assert_eq!(roster.entries()[0].address, "10.0.0.2:7447", "IPv4 wins");
        roster.remove("x", V4);
        assert_eq!(roster.entries()[0].address, "[2001:db8::5]:7447");
        roster.remove("x", V6);
        assert_eq!(roster.entries(), []);
        roster.remove("x", V6);
    }

    #[test]
    fn c47_an_instance_seen_as_ours_is_one_local_row_at_the_loopback() {
        let mut roster = Roster::default();
        roster.add("x", V6, found("Mine", "127.0.0.1:7447", true));
        roster.add("x", V4, found("Mine", "10.0.0.2:7447", false));
        let rows = roster.entries();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].local, rows[0].address.as_str()),
            (true, "127.0.0.1:7447")
        );
        roster.clear();
        assert_eq!(roster.entries(), []);
    }

    use super::*;

    #[test]
    fn the_service_name_fits_rfc_6335() {
        let name = SERVICE_TYPE
            .trim_start_matches('_')
            .split('.')
            .next()
            .unwrap();
        assert!(name.len() <= 15, "{name}");
        assert_eq!(SERVICE_TYPE, "_curvyo-conn._tcp");
    }

    #[test]
    fn c13_the_txt_records_are_exactly_name_proto_txtvers() {
        let keys: Vec<_> = txt_records("Workshop", 1, false)
            .iter()
            .map(|(k, _)| *k)
            .collect();
        assert_eq!(keys, ["txtvers", "proto", "name"]);
        let strings = txt_strings("Workshop", 1, false);
        assert_eq!(
            strings,
            [
                b"txtvers=1".to_vec(),
                b"proto=1".to_vec(),
                b"name=Workshop".to_vec()
            ]
        );
    }

    #[test]
    fn crx6_c20_a_connector_in_maintenance_mode_adds_setup_open_last() {
        let keys: Vec<_> = txt_records("pi", 1, true).iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["txtvers", "proto", "name", "setup"]);
        assert_eq!(
            txt_strings("pi", 1, true),
            [
                b"txtvers=1".to_vec(),
                b"proto=1".to_vec(),
                b"name=pi".to_vec(),
                b"setup=open".to_vec()
            ],
            "golden: with the mark"
        );
        assert_eq!(
            txt_strings("pi", 1, false),
            [
                b"txtvers=1".to_vec(),
                b"proto=1".to_vec(),
                b"name=pi".to_vec()
            ],
            "golden: a configured connector's record is byte-identical to 0173 criterion 13"
        );
    }

    #[test]
    fn crx6_c17_only_exactly_setup_open_reads_as_the_mark() {
        let read = |strings: &[&[u8]]| {
            read_txt(&strings.iter().map(|s| s.to_vec()).collect::<Vec<_>>()).setup_open
        };
        assert!(read(&[b"name=pi", b"setup=open"]));
        assert!(!read(&[b"name=pi", b"setup=closed"]));
        assert!(!read(&[b"name=pi", b"setup="]));
        assert!(!read(&[b"name=pi", b"setup"]));
        assert!(!read(&[b"name=pi", b"Setup=open"]));
        assert!(!read(&[b"name=pi"]));
    }

    #[test]
    fn labels_are_cut_at_a_character_boundary() {
        assert_eq!(instance_label("short"), "short");
        let long = "ä".repeat(40); // 80 bytes
        assert_eq!(instance_label(&long).len(), 62);
        assert_eq!(instance_label(&"a".repeat(100)).len(), 63);
        // 64 four-byte characters (256 bytes) would pass 255 as a TXT string without the cut.
        let wide = "𝄞".repeat(64);
        let name = &txt_records(&wide, 1, false)[2].1;
        assert_eq!(name.len(), 248);
        assert!(txt_strings(&wide, 1, true).iter().all(|s| s.len() <= 255));
    }
}
