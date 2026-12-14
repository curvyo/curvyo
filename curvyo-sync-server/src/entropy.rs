//! The server's one source of randomness for sign-in: `getrandom`, never a derived value.

/// `N` random bytes from the operating system, or `None` when it has none to give.
pub(crate) fn bytes<const N: usize>() -> Option<[u8; N]> {
    let mut out = [0_u8; N];
    getrandom::fill(&mut out).ok().map(|()| out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_draws_differ() {
        assert_ne!(bytes::<32>(), bytes::<32>());
    }
}
