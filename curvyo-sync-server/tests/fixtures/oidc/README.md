# Test keys of the OpenID test provider

Worthless keys made once with `openssl genpkey` and `openssl pkcs8 -topk8 -nocrypt` (PKCS#8, DER) for
`tests/support/oidc_provider.rs` and `oidc_tokens.rs`: `rsa2048-a.pk8`, `rsa2048-b.pk8`, `p256.pk8`,
`p384.pk8`. They sign test ID tokens and protect nothing.

`rsa1024.jwk.json` (the public half of a 1024-bit RSA key whose private half was discarded) and
`p384.jwk.json`, `p256.jwk.json` (public JWKs of the keys above) feed the unit test of the key rule
in `src/oidc_tests.rs`: the 1024-bit and the P-384 key must be dropped, the P-256 key kept.
