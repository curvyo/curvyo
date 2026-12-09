//! The thread link of a paint as an SVG attribute (`specs/0022-color-management` criterion 82,
//! ADR 92ty decision 6): `maker=…;code=…;name=…;palette=…`, every value percent-encoded for
//! everything but letters, digits and `-_.~/`, so the attribute is XML-safe and `;` and `=` only
//! structure it.

use std::fmt::Write as _;

use curvyo_document_core::{Color, ThreadLink};

fn encode_value(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn decode_value(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let digits = value.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(digits, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The attribute value of `link` (its RGB is the paint's, not written).
#[must_use]
pub(crate) fn encode(link: &ThreadLink) -> String {
    let mut parts = vec![
        format!("maker={}", encode_value(&link.maker)),
        format!("code={}", encode_value(&link.code)),
    ];
    if let Some(name) = &link.name {
        parts.push(format!("name={}", encode_value(name)));
    }
    parts.push(format!("palette={}", encode_value(&link.palette)));
    parts.join(";")
}

/// The link an attribute value holds, with the RGB of the imported paint; `None` for a value that
/// does not read or breaks the link's rules.
#[must_use]
pub(crate) fn decode(text: &str, rgb: Color) -> Option<ThreadLink> {
    let (mut maker, mut code, mut name, mut palette) = (None, None, None, None);
    for part in text.split(';') {
        let (key, value) = part.split_once('=')?;
        let slot = match key {
            "maker" => &mut maker,
            "code" => &mut code,
            "name" => &mut name,
            "palette" => &mut palette,
            _ => return None,
        };
        if slot.replace(decode_value(value)?).is_some() {
            return None;
        }
    }
    let link = ThreadLink {
        maker: maker?,
        code: code?,
        name,
        palette: palette?,
        rgb,
    };
    link.is_valid().then_some(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_with_awkward_characters_round_trips() {
        let link = ThreadLink {
            maker: "Mäd;e=ira \"1\" <x>".into(),
            code: "11%47".into(),
            name: Some("Red & blue".into()),
            palette: "curvyo.embroidery/madeira".into(),
            rgb: Color { r: 1, g: 2, b: 3 },
        };
        let text = encode(&link);
        assert!(!text.contains(['"', '<', '&', ' ']));
        assert_eq!(decode(&text, link.rgb), Some(link));
    }

    #[test]
    fn a_damaged_value_reads_as_no_link() {
        let rgb = Color { r: 0, g: 0, b: 0 };
        for bad in [
            "",
            "maker=a",
            "maker=a;code=b;palette=p;extra=1",
            "maker=%ZZ;code=b;palette=p",
            "maker=a;maker=b;code=c;palette=p",
        ] {
            assert_eq!(decode(bad, rgb), None, "{bad}");
        }
    }
}
