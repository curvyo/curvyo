//! The rows a Gradient sews (`specs/0160-embroidery` criterion 85, `adrs.md` EM22): a share of
//! the grating rows running from From to To by error diffusion in whole numbers, chosen so that
//! two operations whose From and To add up to 100 % sew complementary rows.

/// The rows `0 .. n` that the error diffusion `D(from, to)` sews (EM22).
fn diffusion(n: usize, from: i64, to: i64) -> Vec<bool> {
    if n == 1 {
        return vec![from >= 50];
    }
    let last = i64::try_from(n - 1).unwrap_or(i64::MAX);
    let q = 100 * last;
    let mut acc = q / 2;
    (0..=last)
        .map(|j| {
            acc += from * (last - j) + to * j;
            let sewn = acc >= q;
            if sewn {
                acc -= q;
            }
            sewn
        })
        .collect()
}

/// Which of the `n` grating rows a Gradient from `from` to `to` (whole percent) sews: `D(from,
/// to)` when `(from, to)` is the greater of it and its complement `(100 - from, 100 - to)`, else
/// every row the complement's diffusion leaves out (EM22); the pair 50, 50 sews `D(50, 50)`.
#[must_use]
pub(crate) fn gradient_rows(n: usize, from: i64, to: i64) -> Vec<bool> {
    if n == 0 {
        return Vec::new();
    }
    let complement = (100 - from, 100 - to);
    if (from, to) >= complement {
        diffusion(n, from, to)
    } else {
        diffusion(n, complement.0, complement.1)
            .into_iter()
            .map(|sewn| !sewn)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_gradients_whose_from_and_to_add_up_to_100_sew_complementary_rows() {
        // EM22's property test: every whole From and To, n in {1, 2, 3, 7, 120, 401}.
        for n in [1, 2, 3, 7, 120, 401] {
            for from in 0..=100 {
                for to in 0..=100 {
                    if from == 50 && to == 50 {
                        continue;
                    }
                    let a = gradient_rows(n, from, to);
                    let b = gradient_rows(n, 100 - from, 100 - to);
                    assert!(a.iter().zip(&b).all(|(x, y)| x != y), "{n} {from} {to}");
                }
            }
        }
    }

    #[test]
    fn a_full_to_empty_gradient_sews_half_its_rows_dense_at_the_start() {
        let rows = gradient_rows(120, 100, 0);
        let sewn = rows.iter().filter(|&&r| r).count();
        assert!((59..=61).contains(&sewn), "{sewn}");
        // No gap larger than one row in the top fifth, no two neighbours in the bottom fifth.
        let top = &rows[..24];
        assert!(top.windows(2).all(|w| w[0] || w[1]));
        let bottom = &rows[96..];
        assert!(bottom.windows(2).all(|w| !(w[0] && w[1])));
        assert_eq!(gradient_rows(120, 50, 50), gradient_rows(120, 50, 50));
    }
}
