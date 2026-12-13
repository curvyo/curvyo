//! What a Curvyo cloud says about itself in DNS-SD: the service type, the instance label and the
//! TXT records, as pure data both the server and the app read (ADR 49wc decision 10).

/// The service type of a cloud; the service name `curvyo-cloud` fits RFC 6335's 15 characters.
pub const SERVICE_TYPE: &str = "_curvyo-cloud._tcp";
/// The TXT version (`txtvers`): a changed meaning of a key needs 2.
pub const TXT_VERSION: u32 = 1;
/// The longest instance label, in bytes (a DNS label).
pub const MAX_LABEL_BYTES: usize = 63;
/// The longest TXT string, in bytes: `key=value` as a whole (RFC 6763 section 6.1).
pub const MAX_TXT_STRING_BYTES: usize = 255;

/// The `url` does not fit one TXT string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the public URL is too long for a DNS-SD record")]
pub struct UrlTooLong;

/// `text` cut to at most `max` bytes at a character boundary.
#[must_use]
pub fn cut(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The instance label of a cloud called `name`: at most [`MAX_LABEL_BYTES`] bytes.
#[must_use]
pub fn instance_label(name: &str) -> &str {
    cut(name, MAX_LABEL_BYTES)
}

/// The TXT records of a cloud: exactly `txtvers`, `proto` (the newest relay protocol), `name`
/// (cut so that `name=` and the value fit one TXT string) and `url` (the public URL as written),
/// as the byte strings `key=value` a DNS-SD registration takes. Nothing else: a new key needs a
/// spec change.
///
/// # Errors
/// [`UrlTooLong`] when `url=` and the URL do not fit one TXT string.
pub fn txt_strings(name: &str, proto: u32, url: &str) -> Result<Vec<Vec<u8>>, UrlTooLong> {
    if "url=".len() + url.len() > MAX_TXT_STRING_BYTES {
        return Err(UrlTooLong);
    }
    let name = cut(name, MAX_TXT_STRING_BYTES - "name=".len());
    Ok([
        ("txtvers", TXT_VERSION.to_string()),
        ("proto", proto.to_string()),
        ("name", name.to_owned()),
        ("url", url.to_owned()),
    ]
    .into_iter()
    .map(|(key, value)| format!("{key}={value}").into_bytes())
    .collect())
}

/// Whether `c` may stay in a name shown from the network: no control character (C0, DEL, C1) and
/// no bidirectional formatting character (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to
/// U+2069), which could reorder or hide the text next to the address.
fn is_plain_text(c: char) -> bool {
    !c.is_control()
        && !matches!(
            c,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

/// `name` from the network without control and bidirectional formatting characters.
#[must_use]
pub fn clean_name(name: &str) -> String {
    name.chars().filter(|c| is_plain_text(*c)).collect()
}

/// What the TXT strings of a found cloud say; a key that is missing or unreadable is `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CloudTxt {
    /// `name`, the cloud's name without control and bidirectional formatting characters; `None`
    /// when missing or nothing is left of it.
    pub name: Option<String>,
    /// `url`, the public URL as announced.
    pub url: Option<String>,
    /// `proto`, the newest relay protocol; 0 when missing or unreadable.
    pub proto: u32,
}

/// Reads the TXT strings of a found cloud. Keys it does not know are ignored; a `txtvers` other
/// than [`TXT_VERSION`] reads as `None` (a newer meaning is not guessed at). A repeated key counts
/// once, the first (RFC 6763 section 6.4). The `name` is cleaned by [`clean_name`].
#[must_use]
pub fn read_txt(strings: &[Vec<u8>]) -> Option<CloudTxt> {
    let mut read = CloudTxt::default();
    let mut version = None;
    let mut seen: Vec<String> = Vec::new();
    for string in strings {
        let text = String::from_utf8_lossy(string);
        let Some((key, value)) = text.split_once('=') else {
            continue;
        };
        let key = key.to_ascii_lowercase();
        if seen.contains(&key) {
            continue;
        }
        match key.as_str() {
            "txtvers" => version = value.parse::<u32>().ok(),
            "proto" => read.proto = value.parse().unwrap_or(0),
            "name" => read.name = Some(clean_name(value)).filter(|name| !name.is_empty()),
            "url" => read.url = Some(value.to_owned()),
            _ => continue,
        }
        seen.push(key);
    }
    (version == Some(TXT_VERSION)).then_some(read)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(strings: &[Vec<u8>]) -> Vec<String> {
        strings
            .iter()
            .map(|s| String::from_utf8(s.clone()).unwrap())
            .collect()
    }

    /// Exactly four keys, in this order, and nothing else (criterion 130).
    #[test]
    fn the_records_are_the_four_keys() {
        let txt = txt_strings("Workshop", 4, "https://cloud.lan").unwrap();
        assert_eq!(
            text(&txt),
            [
                "txtvers=1",
                "proto=4",
                "name=Workshop",
                "url=https://cloud.lan"
            ]
        );
    }

    /// A name is cut to what one TXT string allows, at a character boundary.
    #[test]
    fn a_long_name_is_cut_to_a_txt_string() {
        let name = "ä".repeat(200);
        let txt = txt_strings(&name, 4, "https://cloud.lan").unwrap();
        let name_string = &txt[2];
        assert!(name_string.len() <= MAX_TXT_STRING_BYTES);
        assert!(String::from_utf8(name_string.clone()).is_ok());
        assert_eq!(name_string.len(), "name=".len() + 250);
    }

    #[test]
    fn a_label_is_cut_to_a_dns_label() {
        assert_eq!(instance_label(&"x".repeat(100)).len(), MAX_LABEL_BYTES);
        let two_byte = "é".repeat(40);
        assert_eq!(instance_label(&two_byte).len(), 62);
        assert_eq!(instance_label("Workshop"), "Workshop");
    }

    #[test]
    fn a_url_that_does_not_fit_is_refused_not_cut() {
        let long = format!("https://{}.example.org", "a".repeat(250));
        assert_eq!(txt_strings("n", 4, &long), Err(UrlTooLong));
        let fits = format!("https://{}", "a".repeat(251 - 8));
        assert!(txt_strings("n", 4, &fits).is_ok());
    }

    #[test]
    fn the_records_read_back() {
        let txt = txt_strings("Workshop", 4, "https://cloud.lan:8443").unwrap();
        assert_eq!(
            read_txt(&txt),
            Some(CloudTxt {
                name: Some("Workshop".into()),
                url: Some("https://cloud.lan:8443".into()),
                proto: 4
            })
        );
    }

    /// Unknown keys are ignored; another `txtvers` or none is not a cloud we can read.
    #[test]
    fn another_version_is_not_read() {
        let other = vec![b"txtvers=2".to_vec(), b"url=https://x.lan".to_vec()];
        assert_eq!(read_txt(&other), None);
        assert_eq!(read_txt(&[b"url=https://x.lan".to_vec()]), None);
        let extra = vec![
            b"txtvers=1".to_vec(),
            b"future=1".to_vec(),
            b"proto=zz".to_vec(),
        ];
        assert_eq!(
            read_txt(&extra),
            Some(CloudTxt {
                name: None,
                url: None,
                proto: 0
            })
        );
    }

    /// The first of a repeated key counts (RFC 6763 section 6.4).
    #[test]
    fn a_repeated_key_counts_once_the_first() {
        let strings = vec![
            b"txtvers=1".to_vec(),
            b"name=First".to_vec(),
            b"url=https://a.lan".to_vec(),
            b"name=Second".to_vec(),
            b"url=https://b.lan".to_vec(),
            b"txtvers=2".to_vec(),
            b"proto=4".to_vec(),
            b"proto=9".to_vec(),
        ];
        assert_eq!(
            read_txt(&strings),
            Some(CloudTxt {
                name: Some("First".into()),
                url: Some("https://a.lan".into()),
                proto: 4
            })
        );
    }

    /// A name from the network loses control and bidi characters; nothing left is no name.
    #[test]
    fn a_name_loses_control_and_bidi_characters() {
        let read =
            |name: &str| read_txt(&[b"txtvers=1".to_vec(), format!("name={name}").into_bytes()]);
        let name = read("Work\u{202E}shop\nA\u{0085}B\u{7f}\u{2066}C\u{061C}\u{200F}")
            .unwrap()
            .name;
        assert_eq!(name.as_deref(), Some("WorkshopABC"));
        assert_eq!(read("\u{202E}\n").unwrap().name, None);
        assert_eq!(clean_name("Wörkshop ✓"), "Wörkshop ✓");
    }
}
