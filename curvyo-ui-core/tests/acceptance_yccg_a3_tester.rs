//! Acceptance of `specs/yccg-cloud` PR a3 (criterion 5, N4, ux-notes 6.2): the web app's address as
//! a QR code. The code is drawn from `curvyo_ui_core::cloud_qr::address_qr` as SVG path data; the
//! test rasterises that path and reads it back with the workspace's own decoder (`rqrr` behind
//! `curvyo_codes_core::scan::decode::decode_grey`), so it checks what a phone camera would read.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::scan::decode::decode_grey;
use curvyo_ui_core::cloud_qr::{AddressQr, QUIET_MODULES, address_qr, public_url_of};

const SCALE: usize = 8;

/// The code as black-on-white pixels, `SCALE` pixels per module, quiet zone included.
fn raster(qr: &AddressQr) -> Vec<u8> {
    let side = qr.size * SCALE;
    let mut pixels = vec![255_u8; side * side];
    for (x, y, n) in runs(qr) {
        for mx in x..x + n {
            for py in y * SCALE..(y + 1) * SCALE {
                for px in mx * SCALE..(mx + 1) * SCALE {
                    pixels[py * side + px] = 0;
                }
            }
        }
    }
    pixels
}

/// The horizontal runs of dark modules in the path data: `M x y h n v1 h-n z`.
fn runs(qr: &AddressQr) -> Vec<(usize, usize, usize)> {
    qr.path
        .split('M')
        .filter(|r| !r.is_empty())
        .map(|run| {
            let (start, rest) = run.split_once('h').unwrap();
            let (x, y) = start.split_once(' ').unwrap();
            let (n, _) = rest.split_once('v').unwrap();
            (x.parse().unwrap(), y.parse().unwrap(), n.parse().unwrap())
        })
        .collect()
}

fn read_back(address: &str) -> (AddressQr, Option<String>) {
    let qr = address_qr(address).expect("a wss address has a code");
    let side = qr.size * SCALE;
    let decoded = decode_grey(side, side, &raster(&qr))
        .map(|bytes| String::from_utf8(bytes).expect("utf-8 text"));
    (qr, decoded)
}

/// Criterion 5 and N4: the code holds exactly the public https URL of the default port.
#[test]
fn c5_the_code_of_the_default_port_reads_back_as_the_https_url_and_nothing_else() {
    let (qr, decoded) = read_back("wss://cloud.lan:443");
    assert_eq!(qr.url, "https://cloud.lan");
    assert_eq!(decoded.as_deref(), Some("https://cloud.lan"));
}

/// Criterion 5: an explicit port stays in the code.
#[test]
fn c5_the_code_of_an_explicit_port_reads_back_with_that_port() {
    let (_, decoded) = read_back("wss://cloud.lan:8443");
    assert_eq!(decoded.as_deref(), Some("https://cloud.lan:8443"));
}

/// Criterion 5 (edge): an IPv6 literal reads back in brackets, as the browser shows it.
#[test]
fn c5_the_code_of_an_ipv6_literal_reads_back_in_brackets() {
    let (_, decoded) = read_back("wss://[2001:db8::1]:443");
    assert_eq!(decoded.as_deref(), Some("https://[2001:db8::1]"));
}

/// Criterion 5 (edge): a 64-character name of multi-byte text is still one readable code.
#[test]
fn c5_a_long_multibyte_host_reads_back_whole() {
    let host = format!("{}.lan", "ä".repeat(20));
    let (_, decoded) = read_back(&format!("wss://{host}:443"));
    assert_eq!(decoded.as_deref(), Some(format!("https://{host}").as_str()));
}

/// Criterion 5: a plain or loopback address is no public URL and gets no code.
#[test]
fn c5_plain_and_loopback_addresses_get_no_code() {
    for address in [
        "ws://cloud.lan:8787",
        "ws://localhost:8787",
        "http://cloud.lan:8787",
        "https://cloud.lan",
    ] {
        assert!(
            address_qr(address).is_none(),
            "criterion 5: no code for {address}"
        );
        assert_eq!(public_url_of(address), None);
    }
}

/// Criterion 5 and ux-notes 6.2: the code has a quiet zone of four modules on every side.
#[test]
fn c5_the_quiet_zone_is_four_modules_on_every_side() {
    let qr = address_qr("wss://cloud.lan:443").unwrap();
    assert_eq!(QUIET_MODULES, 4);
    let modules = qr.size - 2 * QUIET_MODULES;
    for (x, y, n) in runs(&qr) {
        assert!(
            y >= QUIET_MODULES && y < QUIET_MODULES + modules,
            "row {y} inside the quiet zone"
        );
        assert!(
            x >= QUIET_MODULES && x + n <= QUIET_MODULES + modules,
            "run {x}+{n} inside the quiet zone"
        );
    }
}
