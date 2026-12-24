//! The primitives `snow` gets for the channel: its own 25519, `ChaChaPoly` and SHA-256, wrapped
//! so that keys are overwritten on drop, and a random source of exactly the caller's 32 bytes.
//!
//! Implementing `snow`'s `CryptoResolver`, `Random`, `Dh` and `Cipher` traits is not a trait of
//! ours (`CLAUDE.md` §5 is about our own traits; yccg-cloud adrs.md §d.2.2).

use std::cell::Cell;

use snow::params::{CipherChoice, DHChoice, HashChoice};
use snow::resolvers::{CryptoResolver, DefaultResolver};
use snow::types::{Cipher, Dh, Hash, Random};
use zeroize::{Zeroize, Zeroizing};

/// The resolver of one handshake: `snow`'s built-in primitives for exactly the choices of
/// [`super::NOISE_PROTOCOL_NAME`] and a random source holding the caller's ephemeral bytes.
pub(super) struct ChannelResolver {
    /// Moved into the one random source `snow` asks for when the handshake is built.
    ephemeral: Cell<Option<Zeroizing<[u8; 32]>>>,
}

impl ChannelResolver {
    pub(super) fn new(ephemeral: Zeroizing<[u8; 32]>) -> Self {
        Self {
            ephemeral: Cell::new(Some(ephemeral)),
        }
    }
}

// A wildcard on purpose: `snow` adds variants behind its own features, and every choice but the
// one of the pattern resolves to nothing.
#[allow(clippy::match_wildcard_for_single_variants)]
impl CryptoResolver for ChannelResolver {
    fn resolve_rng(&self) -> Option<Box<dyn Random>> {
        Some(Box::new(OneDraw(self.ephemeral.take())))
    }

    fn resolve_dh(&self, choice: &DHChoice) -> Option<Box<dyn Dh>> {
        match choice {
            DHChoice::Curve25519 => DefaultResolver
                .resolve_dh(choice)
                .map(|inner| Box::new(WipingDh(inner)) as Box<dyn Dh>),
            _ => None,
        }
    }

    fn resolve_hash(&self, choice: &HashChoice) -> Option<Box<dyn Hash>> {
        match choice {
            // The SHA-256 state is wiped on drop by `sha2`'s `zeroize` feature, which this
            // crate turns on for the one `sha2` 0.11 in the tree.
            HashChoice::SHA256 => DefaultResolver.resolve_hash(choice),
            _ => None,
        }
    }

    fn resolve_cipher(&self, choice: &CipherChoice) -> Option<Box<dyn Cipher>> {
        match choice {
            CipherChoice::ChaChaPoly => DefaultResolver
                .resolve_cipher(choice)
                .map(|inner| Box::new(WipingCipher(inner)) as Box<dyn Cipher>),
            _ => None,
        }
    }
}

/// A random source that gives exactly one draw of 32 bytes; any other draw is an error (a
/// `KK` side draws its ephemeral once).
pub(super) struct OneDraw(pub(super) Option<Zeroizing<[u8; 32]>>);

impl Random for OneDraw {
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), snow::Error> {
        match self.0.take() {
            Some(bytes) if dest.len() == bytes.len() => {
                dest.copy_from_slice(bytes.as_ref());
                Ok(())
            }
            _ => Err(snow::Error::Rng),
        }
    }
}

/// `snow`'s X25519, its private key overwritten with zeros on drop, and an all-zero shared
/// secret (a low-order peer key, RFC 7748 §6.1) refused as `agreement.rs` refuses it.
struct WipingDh(Box<dyn Dh>);

impl Drop for WipingDh {
    fn drop(&mut self) {
        let mut zero = [0_u8; 32];
        self.0.set(&zero);
        zero.zeroize();
    }
}

impl Dh for WipingDh {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn pub_len(&self) -> usize {
        self.0.pub_len()
    }

    fn priv_len(&self) -> usize {
        self.0.priv_len()
    }

    fn set(&mut self, privkey: &[u8]) {
        self.0.set(privkey);
    }

    fn generate(&mut self, rng: &mut dyn Random) -> Result<(), snow::Error> {
        self.0.generate(rng)
    }

    fn pubkey(&self) -> &[u8] {
        self.0.pubkey()
    }

    fn privkey(&self) -> &[u8] {
        self.0.privkey()
    }

    fn dh(&self, pubkey: &[u8], out: &mut [u8]) -> Result<(), snow::Error> {
        self.0.dh(pubkey, out)?;
        let len = self.0.dh_len().min(out.len());
        if out[..len].iter().all(|byte| *byte == 0) {
            return Err(snow::Error::Dh);
        }
        Ok(())
    }

    fn dh_len(&self) -> usize {
        self.0.dh_len()
    }
}

/// `snow`'s ChaCha20-Poly1305, its key overwritten with zeros on drop.
struct WipingCipher(Box<dyn Cipher>);

impl Drop for WipingCipher {
    fn drop(&mut self) {
        self.0.set(&[0; 32]);
    }
}

impl Cipher for WipingCipher {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn set(&mut self, key: &[u8; 32]) {
        self.0.set(key);
    }

    fn encrypt(&self, nonce: u64, authtext: &[u8], plaintext: &[u8], out: &mut [u8]) -> usize {
        self.0.encrypt(nonce, authtext, plaintext, out)
    }

    fn decrypt(
        &self,
        nonce: u64,
        authtext: &[u8],
        ciphertext: &[u8],
        out: &mut [u8],
    ) -> Result<usize, snow::Error> {
        self.0.decrypt(nonce, authtext, ciphertext, out)
    }

    fn rekey(&mut self) {
        self.0.rekey();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_draw_is_an_error() {
        let mut draw = OneDraw(Some(Zeroizing::new([7; 32])));
        let mut first = [0; 32];
        draw.try_fill_bytes(&mut first).unwrap();
        assert_eq!(first, [7; 32]);
        let mut second = [0; 32];
        assert!(draw.try_fill_bytes(&mut second).is_err());
        assert_eq!(second, [0; 32]);
    }

    #[test]
    fn a_draw_of_another_length_is_an_error() {
        let mut draw = OneDraw(Some(Zeroizing::new([7; 32])));
        let mut short = [0; 16];
        assert!(draw.try_fill_bytes(&mut short).is_err());
    }

    #[test]
    fn only_the_three_primitives_of_the_pattern_resolve() {
        let resolver = ChannelResolver::new(Zeroizing::new([1; 32]));
        assert!(resolver.resolve_dh(&DHChoice::Curve448).is_none());
        assert!(resolver.resolve_hash(&HashChoice::SHA512).is_none());
        assert!(resolver.resolve_hash(&HashChoice::Blake2s).is_none());
        assert!(resolver.resolve_cipher(&CipherChoice::AESGCM).is_none());
        assert!(resolver.resolve_dh(&DHChoice::Curve25519).is_some());
        assert!(resolver.resolve_hash(&HashChoice::SHA256).is_some());
        assert!(resolver.resolve_cipher(&CipherChoice::ChaChaPoly).is_some());
    }

    #[test]
    fn a_wiping_dh_refuses_a_low_order_peer_key() {
        let resolver = ChannelResolver::new(Zeroizing::new([1; 32]));
        let mut dh = resolver.resolve_dh(&DHChoice::Curve25519).unwrap();
        dh.set(&[9; 32]);
        let mut out = [0; 32];
        assert!(dh.dh(&[0; 32], &mut out).is_err());
    }
}
