//! Signs the ID tokens of the test provider with the worthless keys of `tests/fixtures/oidc/`
//! and writes the public halves as JWKs. `ring` signs; the JWT text is written by hand.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{
    ECDSA_P256_SHA256_FIXED_SIGNING, ECDSA_P384_SHA384_FIXED_SIGNING, EcdsaKeyPair, KeyPair,
    RSA_PKCS1_SHA256, RSA_PKCS1_SHA384, RSA_PSS_SHA256, RsaKeyPair,
};
use serde_json::{Value, json};

/// Which key of the fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    RsaA,
    RsaB,
    P256,
    P384,
}

impl Key {
    fn pkcs8(self) -> &'static [u8] {
        match self {
            Key::RsaA => include_bytes!("../fixtures/oidc/rsa2048-a.pk8"),
            Key::RsaB => include_bytes!("../fixtures/oidc/rsa2048-b.pk8"),
            Key::P256 => include_bytes!("../fixtures/oidc/p256.pk8"),
            Key::P384 => include_bytes!("../fixtures/oidc/p384.pk8"),
        }
    }

    /// The public key as a JWK with this `kid`.
    pub fn jwk(self, kid: &str) -> Value {
        let b64 = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
        match self {
            Key::RsaA | Key::RsaB => {
                let pair = RsaKeyPair::from_pkcs8(self.pkcs8()).unwrap();
                let (n, e) = rsa_numbers(pair.public().as_ref());
                json!({"kty":"RSA","kid":kid,"use":"sig","alg":"RS256","n":b64(&n),"e":b64(&e)})
            }
            Key::P256 | Key::P384 => {
                let (pair, crv, alg, size) = self.ec();
                let point = pair.public_key().as_ref().to_vec();
                let (x, y) = point[1..].split_at(size);
                json!({"kty":"EC","kid":kid,"use":"sig","alg":alg,"crv":crv,"x":b64(x),"y":b64(y)})
            }
        }
    }

    fn ec(self) -> (EcdsaKeyPair, &'static str, &'static str, usize) {
        let rng = SystemRandom::new();
        match self {
            Key::P256 => (
                EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, self.pkcs8(), &rng)
                    .unwrap(),
                "P-256",
                "ES256",
                32,
            ),
            _ => (
                EcdsaKeyPair::from_pkcs8(&ECDSA_P384_SHA384_FIXED_SIGNING, self.pkcs8(), &rng)
                    .unwrap(),
                "P-384",
                "ES384",
                48,
            ),
        }
    }
}

/// `n` and `e` of a DER `RSAPublicKey` (SEQUENCE of two INTEGERs), without leading zeros.
fn rsa_numbers(der: &[u8]) -> (Vec<u8>, Vec<u8>) {
    fn length(bytes: &[u8]) -> (usize, usize) {
        if bytes[0] < 0x80 {
            (usize::from(bytes[0]), 1)
        } else {
            let count = usize::from(bytes[0] & 0x7f);
            let value = bytes[1..=count]
                .iter()
                .fold(0_usize, |acc, b| acc << 8 | usize::from(*b));
            (value, count + 1)
        }
    }
    fn integer(bytes: &[u8]) -> (Vec<u8>, &[u8]) {
        assert_eq!(bytes[0], 0x02);
        let (len, used) = length(&bytes[1..]);
        let start = 1 + used;
        let mut value = &bytes[start..start + len];
        while value.len() > 1 && value[0] == 0 {
            value = &value[1..];
        }
        (value.to_vec(), &bytes[start + len..])
    }
    assert_eq!(der[0], 0x30);
    let (_, used) = length(&der[1..]);
    let (n, rest) = integer(&der[1 + used..]);
    let (e, _) = integer(rest);
    (n, e)
}

/// How the test provider signs the ID token it answers.
#[derive(Debug, Clone)]
pub struct Signing {
    /// The `alg` of the JOSE header.
    pub alg: String,
    /// The key; `None` signs nothing (`alg: none`) or, for `HS256`, uses `secret`.
    pub key: Option<Key>,
    /// The `kid` of the header; none leaves it out.
    pub kid: Option<String>,
    /// The shared secret of an `HS256` token.
    pub secret: Option<String>,
    /// Flips a bit of the signature.
    pub corrupt: bool,
}

impl Default for Signing {
    fn default() -> Self {
        Self {
            alg: "RS256".to_owned(),
            key: Some(Key::RsaA),
            kid: Some("a".to_owned()),
            secret: None,
            corrupt: false,
        }
    }
}

impl Signing {
    /// The JWT of `claims`.
    pub fn sign(&self, claims: &Value) -> String {
        let mut header = json!({"alg": self.alg, "typ": "JWT"});
        if let Some(kid) = &self.kid {
            header["kid"] = json!(kid);
        }
        let b64 = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
        let input = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        let mut signature = self.signature(input.as_bytes());
        if self.corrupt
            && let Some(last) = signature.last_mut()
        {
            *last ^= 0x01;
        }
        format!("{input}.{}", b64(&signature))
    }

    fn signature(&self, input: &[u8]) -> Vec<u8> {
        let rng = SystemRandom::new();
        match (self.alg.as_str(), self.key) {
            ("none", _) => Vec::new(),
            ("HS256", _) => {
                let key = ring::hmac::Key::new(
                    ring::hmac::HMAC_SHA256,
                    self.secret.as_deref().unwrap_or("").as_bytes(),
                );
                ring::hmac::sign(&key, input).as_ref().to_vec()
            }
            ("RS256" | "RS384" | "PS256", Some(key @ (Key::RsaA | Key::RsaB))) => {
                let pair = RsaKeyPair::from_pkcs8(key.pkcs8()).unwrap();
                let padding = match self.alg.as_str() {
                    "RS256" => &RSA_PKCS1_SHA256 as &'static dyn ring::signature::RsaEncoding,
                    "RS384" => &RSA_PKCS1_SHA384,
                    _ => &RSA_PSS_SHA256,
                };
                let mut out = vec![0; pair.public().modulus_len()];
                pair.sign(padding, &rng, input, &mut out).unwrap();
                out
            }
            ("ES256" | "ES384", Some(key @ (Key::P256 | Key::P384))) => {
                key.ec().0.sign(&rng, input).unwrap().as_ref().to_vec()
            }
            (alg, key) => panic!("no signing of {alg} with {key:?}"),
        }
    }
}
