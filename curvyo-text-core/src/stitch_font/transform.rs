//! SVG `transform` lists as affine maps: `matrix`, `translate`, `scale`, `rotate`, `skewX` and
//! `skewY`; a list that does not parse is `None`.

use kurbo::{Affine, Point};

/// The functions of `text` composed left to right, as SVG applies them.
pub(super) fn parse_transform(text: &str) -> Option<Affine> {
    let mut out = Affine::IDENTITY;
    let mut rest = text.trim();
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let close = rest.find(')')?;
        if close < open {
            return None;
        }
        let name = rest[..open].trim().trim_start_matches(',').trim();
        let args: Vec<f64> = rest[open + 1..close]
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(str::parse::<f64>)
            .collect::<Result<_, _>>()
            .ok()?;
        if args.iter().any(|a| !a.is_finite()) {
            return None;
        }
        out *= function(name, &args)?;
        rest = rest[close + 1..].trim_start_matches([',', ' ', '\t', '\n', '\r']);
    }
    Some(out)
}

fn function(name: &str, args: &[f64]) -> Option<Affine> {
    Some(match (name, args) {
        ("matrix", [_, _, _, _, _, _]) => {
            Affine::new([args[0], args[1], args[2], args[3], args[4], args[5]])
        }
        ("translate", [x]) => Affine::translate((*x, 0.0)),
        ("translate", [x, y]) => Affine::translate((*x, *y)),
        ("scale", [s]) => Affine::scale(*s),
        ("scale", [x, y]) => Affine::scale_non_uniform(*x, *y),
        ("rotate", [a]) => Affine::rotate(a.to_radians()),
        ("rotate", [a, x, y]) => Affine::rotate_about(a.to_radians(), Point::new(*x, *y)),
        ("skewX", [a]) => Affine::skew(a.to_radians().tan(), 0.0),
        ("skewY", [a]) => Affine::skew(0.0, a.to_radians().tan()),
        _ => return None,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_list_composes_left_to_right() {
        let map = parse_transform("translate(10, 0) scale(2)").unwrap();
        assert_eq!(map * Point::new(1.0, 1.0), Point::new(12.0, 2.0));
        assert_eq!(
            parse_transform("matrix(1 0 0 1 3 4)").unwrap() * Point::ZERO,
            Point::new(3.0, 4.0)
        );
        assert!(parse_transform("wobble(3)").is_none());
        assert!(parse_transform("translate(1").is_none());
    }
}
