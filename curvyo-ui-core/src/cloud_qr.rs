//! The cloud's own address as a QR code for the web app on its origin (`specs/yccg-cloud`
//! criterion 5, ux-notes 6.2): browsers cannot discover a cloud, so the page shows its public
//! `https` URL for typing or scanning. The encoder is `curvyo-codes-core`'s (the workspace's one),
//! the code holds exactly the URL and nothing else, and drawing it makes no request.

use std::fmt::Write as _;

use curvyo_codes_core::{EcLevel, encode};

/// The blank border around the modules, in modules (the QR standard's quiet zone).
pub const QUIET_MODULES: usize = 4;

/// The code as the page draws it: black modules on a white square.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressQr {
    /// The `https` URL the code holds, exactly.
    pub url: String,
    /// The side of the square in modules, the quiet zone included.
    pub size: usize,
    /// SVG path data in module units: one `M x y h n v1 h-n z` per horizontal run of dark modules.
    pub path: String,
}

/// The public `https` URL of a cloud from its relay address (`wss://cloud.lan:443` is
/// `https://cloud.lan`, `wss://cloud.lan:8443` is `https://cloud.lan:8443`); `None` for any other
/// address (a `ws://` address of this computer is no public URL and gets no code).
#[must_use]
pub fn public_url_of(address: &str) -> Option<String> {
    let host_port = address.strip_prefix("wss://")?;
    if host_port.is_empty() || host_port.contains(['/', '?', '#', '@', ' ']) {
        return None;
    }
    let shown = host_port.strip_suffix(":443").unwrap_or(host_port);
    Some(format!("https://{shown}"))
}

/// The QR code of `address`'s public URL; `None` when it has none or the URL does not fit a code.
#[must_use]
pub fn address_qr(address: &str) -> Option<AddressQr> {
    let url = public_url_of(address)?;
    let grid = encode(&url, EcLevel::M).ok()?;
    let width = grid.width();
    let mut path = String::new();
    for y in 0..width {
        let mut x = 0;
        while x < width {
            if !grid.is_dark(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && grid.is_dark(x, y) {
                x += 1;
            }
            let (px, py) = (start + QUIET_MODULES, y + QUIET_MODULES);
            let run = x - start;
            let _ = write!(path, "M{px} {py}h{run}v1h-{run}z");
        }
    }
    Some(AddressQr {
        url,
        size: width + 2 * QUIET_MODULES,
        path,
    })
}

/// The label of the drawing: "QR code of <https://cloud.lan>".
#[must_use]
pub fn qr_label(url: &str) -> String {
    format!("QR code of {url}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dark modules of the path data, read back.
    fn modules_of(qr: &AddressQr) -> Vec<(usize, usize)> {
        let mut dark = Vec::new();
        for run in qr.path.split('M').filter(|r| !r.is_empty()) {
            let (start, rest) = run.split_once('h').unwrap();
            let (x, y) = start.split_once(' ').unwrap();
            let (n, _) = rest.split_once('v').unwrap();
            let (x, y, n): (usize, usize, usize) =
                (x.parse().unwrap(), y.parse().unwrap(), n.parse().unwrap());
            dark.extend((x..x + n).map(|x| (x, y)));
        }
        dark
    }

    #[test]
    fn the_public_url_is_the_relay_address_read_back() {
        assert_eq!(
            public_url_of("wss://cloud.lan:443").as_deref(),
            Some("https://cloud.lan")
        );
        assert_eq!(
            public_url_of("wss://cloud.lan:8443").as_deref(),
            Some("https://cloud.lan:8443")
        );
        assert_eq!(
            public_url_of("wss://[2001:db8::1]:443").as_deref(),
            Some("https://[2001:db8::1]")
        );
        for none in [
            "ws://localhost:8787",
            "https://cloud.lan",
            "",
            "wss://",
            "wss://a@b:443",
        ] {
            assert_eq!(public_url_of(none), None, "{none}");
            assert_eq!(address_qr(none), None, "{none}");
        }
    }

    /// The drawing is the encoder's grid with a 4-module quiet zone, module for module, and the
    /// code holds the URL only.
    #[test]
    fn the_code_is_the_encoders_grid_with_a_quiet_zone() {
        let qr = address_qr("wss://cloud.lan:443").unwrap();
        assert_eq!(qr.url, "https://cloud.lan");
        let grid = encode("https://cloud.lan", EcLevel::M).unwrap();
        assert_eq!(qr.size, grid.width() + 8);
        let mut expected = Vec::new();
        for y in 0..grid.width() {
            for x in 0..grid.width() {
                if grid.is_dark(x, y) {
                    expected.push((x + 4, y + 4));
                }
            }
        }
        let mut read = modules_of(&qr);
        read.sort_by_key(|&(x, y)| (y, x));
        assert_eq!(read, expected);
        // Nothing is drawn in the quiet zone.
        assert!(
            read.iter()
                .all(|&(x, y)| x >= 4 && y >= 4 && x < qr.size - 4 && y < qr.size - 4)
        );
    }

    #[test]
    fn the_label_names_the_address() {
        assert_eq!(
            qr_label("https://cloud.lan"),
            "QR code of https://cloud.lan"
        );
    }
}
