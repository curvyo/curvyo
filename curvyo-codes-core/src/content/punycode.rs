//! Punycode (RFC 3492) for the host of a web address: a non-ASCII label becomes `xn--` and ASCII.

const BASE: u32 = 36;
const T_MIN: u32 = 1;
const T_MAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
const INITIAL_N: u32 = 128;

fn digit(value: u32) -> char {
    // invariant: `value` is below 36 (the callers take it from a threshold loop).
    char::from(if value < 26 {
        b'a' + u8::try_from(value).unwrap_or(0)
    } else {
        b'0' + u8::try_from(value - 26).unwrap_or(0)
    })
}

fn adapt(mut delta: u32, points: u32, first: bool) -> u32 {
    delta = if first { delta / DAMP } else { delta / 2 };
    delta += delta / points;
    let mut k = 0;
    while delta > ((BASE - T_MIN) * T_MAX) / 2 {
        delta /= BASE - T_MIN;
        k += BASE;
    }
    k + (BASE - T_MIN + 1) * delta / (delta + SKEW)
}

/// The Punycode of `label` without the `xn--` prefix, `None` when the arithmetic overflows.
fn encode(label: &str) -> Option<String> {
    let points: Vec<u32> = label.chars().map(u32::from).collect();
    let mut out: String = label.chars().filter(char::is_ascii).collect();
    let basic = u32::try_from(out.len()).ok()?;
    let mut handled = basic;
    if basic > 0 {
        out.push('-');
    }
    let (mut n, mut delta, mut bias) = (INITIAL_N, 0u32, INITIAL_BIAS);
    let total = u32::try_from(points.len()).ok()?;
    while handled < total {
        let next = points.iter().copied().filter(|p| *p >= n).min()?;
        delta = delta.checked_add((next - n).checked_mul(handled + 1)?)?;
        n = next;
        for &point in &points {
            if point < n {
                delta = delta.checked_add(1)?;
            }
            if point == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = if k <= bias {
                        T_MIN
                    } else if k >= bias + T_MAX {
                        T_MAX
                    } else {
                        k - bias
                    };
                    if q < t {
                        break;
                    }
                    out.push(digit(t + (q - t) % (BASE - t)));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                out.push(digit(q));
                bias = adapt(delta, handled + 1, handled == basic);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta.checked_add(1)?;
        n = n.checked_add(1)?;
    }
    Some(out)
}

/// The ASCII form of a host: every label with a non-ASCII character is lower-cased and written as
/// `xn--...`; ASCII labels stay as typed. `None` when a label cannot be encoded.
#[must_use]
pub fn host_to_ascii(host: &str) -> Option<String> {
    if host.is_ascii() {
        return Some(host.to_owned());
    }
    let labels: Option<Vec<String>> = host
        .split('.')
        .map(|label| {
            if label.is_ascii() {
                Some(label.to_owned())
            } else {
                encode(&label.to_lowercase()).map(|code| format!("xn--{code}"))
            }
        })
        .collect();
    Some(labels?.join("."))
}

#[cfg(test)]
mod tests {
    use super::host_to_ascii;

    #[test]
    fn the_published_labels_encode() {
        for (host, ascii) in [
            ("b\u{fc}cher.example", "xn--bcher-kva.example"),
            ("m\u{fc}nchen.de", "xn--mnchen-3ya.de"),
            ("\u{4f8b}\u{3048}.jp", "xn--r8jz45g.jp"),
            (
                "\u{30c9}\u{30e1}\u{30a4}\u{30f3}\u{540d}\u{4f8b}.jp",
                "xn--eckwd4c7cu47r2wf.jp",
            ),
            ("example.com", "example.com"),
            ("B\u{dc}CHER.de", "xn--bcher-kva.de"),
        ] {
            assert_eq!(host_to_ascii(host).as_deref(), Some(ascii), "{host}");
        }
    }
}
