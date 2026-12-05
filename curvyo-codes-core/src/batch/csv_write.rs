//! The CSV Curvyo writes: RFC 4180, CRLF, a UTF-8 byte-order mark, and a leading `'` against formula injection.

/// The cell as written: a leading `'` for a cell a spreadsheet would run as a formula, then quoted when it needs it.
#[must_use]
pub fn cell(text: &str) -> String {
    let guarded = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if guarded.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// The bytes of a table with a header: comma, CRLF, UTF-8 with a byte-order mark.
#[must_use]
pub fn write<I, R, S>(header: &[&str], rows: I) -> Vec<u8>
where
    I: IntoIterator<Item = R>,
    R: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = String::new();
    let line = |out: &mut String, cells: Vec<String>| {
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    };
    line(&mut out, header.iter().map(|c| cell(c)).collect());
    for row in rows {
        line(
            &mut out,
            row.into_iter().map(|c| cell(c.as_ref())).collect(),
        );
    }
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(out.as_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_and_quotes() {
        assert_eq!(cell("=1+1"), "'=1+1");
        assert_eq!(cell("-5"), "'-5");
        assert_eq!(cell("@x"), "'@x");
        assert_eq!(cell("a,b"), "\"a,b\"");
        assert_eq!(cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(cell("=a,b"), "\"'=a,b\"");
        assert_eq!(cell("plain"), "plain");
    }

    #[test]
    fn bytes_have_bom_and_crlf() {
        let bytes = write(&["a", "b"], [["1", "x,y"]]);
        assert_eq!(&bytes[..3], [0xEF, 0xBB, 0xBF]);
        assert_eq!(&bytes[3..], b"a,b\r\n1,\"x,y\"\r\n");
    }
}
