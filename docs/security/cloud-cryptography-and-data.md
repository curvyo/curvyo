# Cloud and sync: cryptography and data (normative)

**Status:** normative description, first revision 2026-12-08 (architect), written against commit
`05b3f8b92` on `story/cloud`; second revision 2026-12-09 (the transport rule and the audit of every
network path, [§12](#12-transport-encryption-rule-normative); the protocol 4 `Welcome` layout;
Frage eypw A). Owner: the architect. Scope: the sync that exists (ADR 0008, 0010,
0031, 0037, 0040, 0041, 0062), the machine connector's own security (ADR 0035, 0071), the
connector through the relay (ADR 0070), the cloud epic `specs/yccg-cloud` (ADR 1zr0, 49wc,
k68q, zway, 17n3, m3wr, rz9m) and the workspace-wide transport rule (ADR 7xv5) with every other
network path of the workspace. Rules for this document: [ADR rz9m](../adr/rz9m-cloud-operations-data-format-backup-metrics-and-image.md)
decision 9 and `specs/yccg-cloud/specification.md` criteria 120 to 123.

This is the one place that says what is encrypted, how, with which key, and what is stored where.
It does not repeat the reasoning of the ADRs; it states facts and points to the decision and the
code that carries each fact. Where the code and an ADR disagree, the disagreement is in
[Discrepancies](#11-discrepancies) and the code is what is described elsewhere in this document.

## 1. How to read this document

- **Built**: in the code at the commit above; the pointer names the file and the item (and the
  line where it is a constant). **Planned**: decided in an ADR of the cloud epic (status Proposed),
  not built; an auditor treats it as design, not as fact. **Unverified**: stated by an ADR and not
  checked against the code in this revision.
- Byte layouts: `‖` is concatenation, `[n]` is a field of exactly `n` bytes, `u8`, `u16`, `u32`,
  `u64` are unsigned integers in **little-endian** order unless a row says big-endian, "rest" is
  every byte to the end of the message. `"text"` is the ASCII bytes of the text, without a
  terminator.
- `lv_cat(a, b, ...)` is CPace's length-value concatenation: each part prefixed by its length as
  unsigned LEB128 (draft-irtf-cfrg-cpace-21 appendix A.1.3; `curvyo-crypto-core/src/pake.rs`,
  `lv_cat`).
- Every constant that has a name in the code is also in [Appendix A](#appendix-a-constants-checked-against-the-code),
  which a check keeps equal to the code (ADR rz9m decision 9).

## 2. Primitives and parameters

| Id | Primitive | Exact parameters | Library | Used for | Status | Pointer |
|---|---|---|---|---|---|---|
| C1 | XChaCha20-Poly1305 AEAD | key 32 bytes, nonce 24 bytes, tag 16 bytes appended to the ciphertext | `chacha20poly1305` 0.11, no default features | envelopes (E1), key wraps (E2), pairing seals (E6), backup record (E9), desktop key file (E16) | Built | `curvyo-crypto-core/src/aead.rs` `seal`, `open`; test vector draft-irtf-cfrg-xchacha-03 A.3.1 in the same file; desktop key file `curvyo-storage-io/src/credentials.rs` `read_file`, `write_file` |
| C2 | X25519 | RFC 7748, clamped scalar; an all-zero shared secret is refused (`BadPublicKey`) | `curve25519-dalek` 5 (`MontgomeryPoint`), not `x25519-dalek` (ADR 0031 decision 13 note) | key wraps (E2); Noise `KK` (C15, Built in stage d2a) | Built | `curvyo-crypto-core/src/agreement.rs` `public_key`, `shared_secret`; RFC 7748 §5.2 and §6.1 vectors there |
| C3 | Ed25519 | RFC 8032; verification is `verify_strict` (no malleable signatures, no small-order keys) | `ed25519-dalek` 3 | identity signatures: keyring entries, signed envelopes, relay admission proof, pairing hello, backup writes, backup links (PR b4a), invite claims | Built | `curvyo-crypto-core/src/identity.rs` `IdentityKeys::sign`, `verify` |
| C4 | HKDF-SHA-256 | RFC 5869; salts and info strings per use in §3 | `hkdf` 0.13, `sha2` 0.11 | wrap key and nonce, invite key, backup keys, pairing keys, check words; recovery code (Built, PR b4a) | Built | `wrap.rs` `derive`; `invite.rs` `InviteKey::from_seed`; `backup.rs` `BackupKeys::derive`; `pair_channel.rs` `PairStart::finish`, `PairChannel::check_words` |
| C5 | SHA-256 | FIPS 180-4 | `sha2` 0.11 (crypto-core), `ring` 0.17 (connector) | `key_id`, keyring entry hash, identity fingerprint, PRF input, connector token hash, SPKI pin, job text hash; stream tag (`sha2` 0.11 in sync-core; a workspace client derives it for its tagged pushes and snapshots since plan stage 2 of c2/c3; the thumbnail hash of the list's `thumb` register, the first 16 bytes of SHA-256 of the PNG, since plan stage 4, `curvyo-sync-core/src/thumbnail.rs` `thumbnail_hash`) | Built | `curvyo-sync-core/src/stream_tag.rs` `stream_tag`, `thumbnail_tag` (vectors computed with Python `hashlib` in `curvyo-sync-core/tests/frames_tags.rs`); `keys.rs` `EpochKey::key_id`; `keyring/entry.rs`; `identity.rs` `Identity::fingerprint`; `curvyo-connector-io/src/token.rs` `Token::sha256_hex`; `spki.rs` `SpkiHash::of_spki_der`; `curvyo-connector-core/src/assembly.rs` `Assembly::finish` |
| C6 | SHA-512 | FIPS 180-4 | `sha2` 0.11 | CPace generator and ISK; backup write message | Built | `pake.rs`; `backup.rs` `write_message` |
| C7 | CPace | draft-irtf-cfrg-cpace-21 on ristretto255 with SHA-512 (§7, §8.3); `DSI = "CPaceRistretto255"`, `DSI_ISK = "CPaceRistretto255_ISK"`; generator string `lv_cat(DSI, PRS, zpad, CI, sid)` with `zpad` = (128 − 1 − len(prepend_len(PRS)) − len(prepend_len(DSI))) zero bytes, hashed with SHA-512 and mapped by RFC 9496 §4.3.4; scalar = 32 passed-in bytes with the top 4 bits cleared, reduced mod the group order, zero refused; `ISK = SHA-512(lv_cat(DSI_ISK, sid, K) ‖ transcript)`; ADa and ADb empty; the joiner is the initiator | hand-written on `curve25519-dalek` ristretto255 | device pairing (ADR 0040 decision 4) | Built | `curvyo-crypto-core/src/pake.rs` `generator_string`, `calculate_generator`, `CpaceParty::new`, `CpaceParty::isk`; draft vectors A.1 to A.3, B.3 in the same file |
| C8 | SPAKE2 | `spake2` 0.4, `Ed25519Group`; identity A = `"curvyo-connector-app/0"`, identity B = the 32-byte SHA-256 of the connector's SPKI; password = the 8 normalised code characters | `spake2` 0.4 | connector pairing on the LAN (ADR 0035, addendum A6) | Built | `curvyo-connector-io/src/spake.rs` `start_app`, `start_connector` |
| C9 | HMAC-SHA-256 | RFC 2104 under the SPAKE2 session key; messages `"curvyo-connector pair confirm app"` and `"curvyo-connector pair confirm connector"`; verification constant-time (`ring::hmac::verify`) | `ring` 0.17 | SPAKE2 key confirmation | Built | `spake.rs` `SessionKey::tag`, `SessionKey::verify` |
| C10 | ChaCha20 keystream as a deterministic generator | RFC 8439 ChaCha20, key = 32-byte seed, IV = 12 bytes: `counter u64` little-endian then 4 zero bytes, block counter 0; output block *n* = first 24 keystream bytes | `chacha20` 0.10 | envelope nonces (`NonceStream`), session entropy (`Entropy`: two blocks give 32 bytes, the second block's first 8 bytes) | Built | `curvyo-crypto-core/src/nonce.rs` `NonceStream::nonce_at`; `curvyo-sync-core/src/entropy.rs` `Entropy::secret` |
| C11 | Argon2id | version 0x13, memory 19,456 KiB, 2 passes, 1 lane, salt 16 bytes, output 32 bytes; a file asking for more than 1 GiB, 64 passes or 16 lanes is refused | `argon2` 0.6 | desktop key-file key from the maker's passphrase (only without an OS credential store) | Built | `curvyo-storage-io/src/credentials.rs` `derive_key`, `KdfParams` |
| C12 | AES-GCM-256 | WebCrypto `AES-GCM`, key 256 bits non-extractable, IV 12 random bytes per write, tag 128 bits (WebCrypto default), associated data = UTF-8 record name | browser WebCrypto | browser key records (E17) | Built | `frontend/src/lib/deviceKeyStore.ts` `sealRecord`, `openRecord`, `IndexedDbKeyStore.key` |
| C13 | TLS 1.3 server | `rustls` 0.23 with the `ring` provider, TLS 1.3 only (explicit version list), no client authentication; certificate self-signed ECDSA P-256 with SHA-256; the app checks only that the presented key's SPKI SHA-256 equals the pin (no name, chain or date check) | `rustls`, `rcgen`, `ring` | connector LAN listener | Built | `curvyo-connector-io/src/server_tls.rs` `server_config`; `identity.rs` `create`; `pin_verifier.rs` |
| C14 | ECDSA P-256 / SHA-256 | the connector's certificate key | `rcgen` (`PKCS_ECDSA_P256_SHA256`) | connector TLS identity | Built | `curvyo-connector-io/src/identity.rs` `create` |
| C15 | Noise `KK` | `Noise_KK_25519_ChaChaPoly_SHA256` (`NOISE_PROTOCOL_NAME`), Noise revision 34; the protocol name is 32 bytes, so `h` = the name and `ck` = `h`; static keys = the two identities' X25519 keys (K1 bytes 32..64) from the machine room keyring, never from a relay frame, mixed as the pre-messages `s_i`, `s_r`; prologue `"curvyo-connector-channel-v1"` (27 bytes, `CHANNEL_PROLOGUE_LABEL`) ‖ machine room id [16] ‖ relay URL text (the canonical relay address both sides stored at enrolment, byte for byte, to the end); `-> e, es, ss` and `<- e, ee, se`, each with the payload `0x01` (`CHANNEL_VERSION`) and exactly 49 bytes (`NOISE_HANDSHAKE_LEN`: ephemeral 32, payload 1, tag 16); any other length, tag or payload fails the handshake, and there is no version negotiation, so nothing can be downgraded (a later version is a new label); `Split()`: `c1` initiator (app) to responder (connector), `c2` back; transport messages at most 65,535 bytes (`NOISE_MAX_MESSAGE`), so a plaintext of at most 65,519 (`NOISE_MAX_PLAINTEXT`); no rekey (a channel lives one app session); the counter at `2^64 - 1` fails the channel (unreachable); transport messages are opened strictly in order and any failure fails the transport for good (`Transport::has_failed`; no retry with another nonce): a replayed, reordered, dropped, cut or altered message ends the channel; an all-zero X25519 result (a low-order key) fails the handshake (the wrapper's check, as C2); the entropy is the caller's 32 bytes per side (K20), handed to `snow` as a random source that gives exactly one 32-byte draw and fails any other; replay of message 1 is possible (Noise `KK`'s own property): the responder answers with a fresh ephemeral and the replayer cannot read message 2, so message 1 carries no command and the connector counts a channel as authenticated only at the initiator's first transport message (stage d2b) | `snow` 0.10.3 (Apache-2.0 OR MIT, audited by Trail of Bits; RUSTSEC-2024-0011 fixed since 0.9.5) with `default-features = false` and only `use-chacha20poly1305`, `use-sha2`, `use-curve25519` (no `getrandom`, `std`, `aes-gcm`, `blake2`, `ring`, `p256`, Kyber); its own 25519 (`curve25519-dalek` 5.1), ChaCha20-Poly1305 (`chacha20poly1305` 0.11) and SHA-256 (`sha2` 0.11) | app-to-connector channel through the relay (ADR 0070, ADR m3wr) | **Built (stage d2a)**; used by the channel layer (E11) from stage d2b on | yccg-cloud adrs.md §d.2.2; `curvyo-crypto-core/src/noise/mod.rs` `Prologue::new`, `Initiator::start`, `Initiator::finish`, `Responder::accept`, `Transport::seal`, `Transport::open`; `noise/resolver.rs` `ChannelResolver`, `OneDraw`; the published cacophony vectors of exactly this protocol (`curvyo-crypto-core/tests/fixtures/noise_kk_vectors.json`, copied from snow 0.10.3's `tests/vectors/cacophony.txt`, The Unlicense) byte for byte in `noise/vectors.rs`; the frozen golden of the real prologue and payload `tests/fixtures/noise_kk_channel_v1.bin` and the failures (key swap, another room or URL, replay, reorder, drop, flipped bit, cut, oversize, payload version 2) in `tests/noise_channel.rs` and `noise/handshake_tests.rs` |
| C16 | OpenID Connect relying party | authorization code flow with PKCE `S256`; ID token signature RS256 (RSASSA-PKCS1-v1_5, SHA-256, RSA modulus at least 2,048 bits) or ES256 (P-256, SHA-256) only, by `set_allowed_algs`; every HMAC, PSS, EdDSA, ES384, ES512 and `none` refused | `openidconnect` 4.1 without default features (RustCrypto `rsa` 0.9 and `p256` 0.14 inside; Frage qe0w B), HTTP through a closure on `ureq` 3 | sign-in to a cloud | **Built (PR b1)** | ADR k68q decision 8; `curvyo-sync-server/src/oidc.rs` (`Ready::authorization_url`, `exchange`, `verifier`), `oidc_http.rs`; a refusal case per check in `tests/acceptance_yccg_b1_tokens.rs` (`the_signature_algorithms`: none, bad RS256 and ES256 signatures, HS256 with the client secret, RS384, PS256, ES384) |
| C17 | TLS between browser or app and the cloud | not in the server; done by the operator's reverse proxy or ingress; the hop to the server on loopback by default; where the operator binds another address, the hop's encryption is the operator's responsibility (§12.3 X5) | operator's proxy | cloud transport | **Built (a2)**: the server has no TLS code (`curvyo-sync-server/tests/web_socket.rs` `a_tls_handshake_gets_no_tls_answer`); the examples (`docs/guides/proxy-examples/`: nginx, traefik, Caddy, each also in the server's network namespace, and Kubernetes with the TLS sidecar of §12.5) set `ssl_protocols TLSv1.2 TLSv1.3` where the proxy has the setting and keep the hop on loopback; they are linted in the gate (`tests/proxy_examples.rs`) and run against the real proxies only in the nightly workflow `.github/workflows/proxy-examples.yml` (Frage eypw A, answered 2026-12-09; the hop: Frage 4vp1, answered 2026-12-09) | ADR 49wc, ADR 7xv5 |

Entropy sources (Built): desktop and server `getrandom::fill` (`curvyo-storage-io/src/credentials.rs`
`device_identity`, `write_file`, `random_hex`; `curvyo-sync-server/src/hub.rs` 32 bytes per received
frame for challenge nonces and pairing); browser `crypto.getRandomValues` (`frontend/src/lib/deviceKeyStore.ts`
`deviceIdentity`, `IndexedDbKeyStore.sealed`; seeds `random(32)` in `hooks/useDevices.ts`,
`hooks/useWorkspaceSync.ts`, `hooks/useSyncedWorkspaces.ts`; backup nonce `lib/keyBackup.ts` `sealNonce`, 24 bytes;
since PR c1 also `hooks/newWorkspaceEffects.ts` `random`, through which New workspace draws
(`lib/newWorkspaceFlow.ts` takes it as `MakeDeps.random`): the new workspace's id (16 bytes) and its
first document's id (16 bytes), the share's creation-stamp seed (16 bytes, `WasmWorkspaceShare`), the
snapshot id (16 bytes, `prepare`) and the session's nonce and entropy seeds (2 x 32 bytes);
`lib/editorSession.ts` `mintPeerId` (8 bytes, the top bit cleared: a Loro peer id), which every
editor and background session draws and which New workspace calls three times per attempt (the
empty document, the share's list, the session); `hooks/useSaveToCloud.ts` `random`: the id of a
document that Save to cloud adds (16 bytes) and the creation-stamp seed of its list edit (16 bytes;
once more for the list edit that deletes the node again when the document's adoption is refused);
`lib/backgroundWorkspace.ts`: `resumeBackground`'s session seeds (2 x 32 bytes) and `mintPeerId` for
a workspace resumed in the background (at every start, for what a browser finishes at its next start
(`lib/heldSweep.ts`), and when the editor lets a workspace go), `arriveBackground`'s session seeds
(2 x 32 bytes) and `mintPeerId` for a workspace that arrives as a member (at a start's repair in
`hooks/useSyncedWorkspaces.ts`, and for the repair at an open, `arriveForOpen`), the snapshot id
(16 bytes) of a workspace snapshot a background runner builds; `hooks/useWorkspaceWriter.ts`: the
snapshot id (16 bytes) of a workspace snapshot the editor builds; all `crypto.getRandomValues`);
connector `ring::rand::SystemRandom` (`curvyo-connector-io/src/token.rs`, `pairing_code.rs`).
`curvyo-crypto-core` and `curvyo-sync-core` draw no randomness themselves (ADR 0031 decision 13;
`curvyo-crypto-core/src/lib.rs` crate comment).

### 2.1 Domain-separation labels

Every label below is used verbatim as bytes. No two uses share a label.

| Label | Used as | Primitive | Status | Pointer |
|---|---|---|---|---|
| `curvyo-envelope-sig-v1` | prefix of the signed message of an envelope | C3 | Built | `envelope.rs` `SIGNATURE_TAG` |
| `curvyo-wrap-v1` | HKDF info prefix of a key wrap | C4 | Built | `wrap.rs` `WRAP_INFO` |
| `curvyo-epoch-id-v1` | prefix of the `key_id` hash | C5 | Built | `keys.rs` `KEY_ID_TAG` |
| `curvyo-keyring-entry-v1` | prefix of the keyring entry hash | C5 | Built | `keyring/entry.rs` `HASH_TAG` |
| `curvyo-keyring-sig-v1` | prefix of the keyring entry signature message | C3 | Built | `keyring/entry.rs` `SIGNATURE_TAG` |
| `curvyo-invite-key-v1` | HKDF info of the invite key (no salt) | C4 | Built | `invite.rs` `INVITE_INFO` |
| `curvyo-relay-v1` | prefix of the relay admission proof | C3 | Built | `curvyo-sync-core/src/relay/admission.rs` `PROOF_TAG` |
| `curvyo-backup-v1` | HKDF salt of the backup keys, PRF input preimage, prefix of the backup record's associated data | C4, C5, C1 | Built | `backup.rs` `CONTEXT` |
| `wrap`, `id`, `write` | HKDF info strings of the three backup keys | C4 | Built | `backup.rs` `BackupKeys::derive` |
| `curvyo-backup-write-v1` | prefix of the backup write signature message | C3 | Built | `backup.rs` `WRITE_CONTEXT` |
| `curvyo-pair-v1` | CPace channel identifier prefix, HKDF info prefix, pairing seal associated data, hello signature prefix of a device pairing (`PairContext::Device`) | C7, C4, C1, C3 | Built | `pair_channel.rs` `PAIR_CONTEXT` |
| `curvyo-enrol-machine-v1` | the same four places for an enrolment of a connector into its machine room (`PairContext::Machine`), so a device pairing's code never completes an enrolment and the other way round | C7, C4, C1, C3 | Built (stage d2c) | `pair_channel.rs` `ENROL_MACHINE_CONTEXT` |
| ` confirm opener`, ` confirm joiner`, ` seal opener`, ` seal joiner`, ` words key`, ` words`, ` sig` (each with a leading space) | second part of the pairing HKDF info or signature message, after `curvyo-pair-v1` or `curvyo-enrol-machine-v1` | C4, C3 | Built | `pair_channel.rs` `PairStart::finish`, `check_words`, `signed_message` |
| `CPaceRistretto255`, `CPaceRistretto255_ISK` | CPace `DSI` and ISK prefix | C7 | Built | `pake.rs` `DSI`, `DSI_ISK` |
| `curvyo-connector-app/0` | SPAKE2 identity A | C8 | Built | `curvyo-connector-io/src/spake.rs` `APP_ID` |
| `curvyo-connector pair confirm app`, `curvyo-connector pair confirm connector` | HMAC messages | C9 | Built | `spake.rs` `APP_CONFIRM`, `CONNECTOR_CONFIRM` |
| `curvyo-connector-channel-v1` | Noise prologue prefix | C15 | Built (stage d2a) | `curvyo-crypto-core/src/noise/mod.rs` `CHANNEL_PROLOGUE_LABEL` |
| `curvyo-stream-tag-v1` | prefix of the stream tag hash | C5 | Built (clients since plan stage 2 of c2/c3) | `curvyo-sync-core/src/stream_tag.rs` `LABEL` |
| `CVTHUMB1` | the first 8 bytes of a thumbnail blob's plaintext, before the document id (a format mark inside the seal, not a key derivation) | C1 | Built (plan stage 4 of c2/c3) | `curvyo-sync-core/src/thumbnail.rs` `MAGIC` |
| `curvyo-delete-room-v1` | prefix of the `DeleteRoom` signature message: `"curvyo-delete-room-v1" ‖ room [16] ‖ nonce [32]`, 21 + 16 + 32 = 69 bytes | C3 | Built (PR a4 task Q3) | `curvyo-sync-core/src/relay/delete.rs` `DELETE_TAG`, `delete_room_message` |
| `curvyo-backup-link-v1` | prefix of the `BackupLink` signature message | C3 | Built (PR b4a) | ADR zway decision 5 |
| `curvyo-link-v1` | prefix of the `Link` signature message: `"curvyo-link-v1" ‖ room [16] ‖ account [16] ‖ kind u8 ‖ nonce [32]` (nonce = the connection's `Challenge` nonce), 14 + 16 + 16 + 1 + 32 = 79 bytes, signed by the connection's admitted identity (Ed25519, `curvyo_crypto_core::verify`); the account is the account of the connection's ticket | C3 | Built (PR b2a, sync-core commit) | `curvyo-sync-core/src/relay/link.rs` `LINK_TAG`, `link_message`; ADR zway note 2026-12-14 |
| `curvyo-recovery-v1` | HKDF salt of the recovery code; infos `identity`, `wrap`, `id`, `write` | C4 | Built (PR b4a) | ADR zway decision 4 |
| `curvyo-restore-seeds-v1` | HKDF info prefix of a restore session's seeds: `"curvyo-restore-seeds-v1" ‖ room [16] ‖ session u32` (big endian), no salt, IKM the restore's 64-byte pool; 64 bytes out, the first 32 the nonce seed, the last 32 the entropy seed | C4 | Built (PR b4a, architect review R1) | `recovery_code.rs` `RESTORE_SEEDS_LABEL`, `restore_session_seeds` |
| `curvyo.fontblob1` | 16-byte stream id of font blobs (not a key label; a fixed id inside sealed records) | none | Built | `curvyo-sync-core/src/library_blob.rs` `BLOB_STREAM_ID` |

## 3. Keys and secrets

Each entry: algorithm and size; who generates it; where it is stored on each platform and how it
is protected there; lifetime and rotation; deletion; status and pointers.

**K1 Device identity.** 64 bytes of entropy: bytes 0..32 are the Ed25519 seed (RFC 8032 secret
key), bytes 32..64 the X25519 secret. The public identity is `Ed25519 public [32] ‖ X25519 public
[32]`; the Ed25519 public key is the member id. Fingerprint: first 10 bytes of SHA-256 over the 64
public bytes, RFC 4648 base32, four groups of four. Generated on first use by the device (desktop
`getrandom`, browser `crypto.getRandomValues`). Stored: desktop in the OS credential store through
the `keyring` crate 3.6 (Linux Secret Service, macOS Keychain, Windows Credential Manager), service
`curvyo/<slot>`, account `device-identity`, where `<slot>` is 16 random bytes as hex kept in the
data directory file `credential-slot`; without an OS credential store, inside the passphrase file
`device-keys.bin` (K4, E16). Browser: IndexedDB `curvyo-keys`, store `records`, key `identity`,
sealed by K3 (E17). Lifetime: the device's; never rotated (a new identity is a new device, ADR
0040). Deletion: Unverified (no deletion path was traced in this revision). Built:
`curvyo-crypto-core/src/identity.rs` `IdentityKeys::from_entropy`;
`curvyo-storage-io/src/credentials.rs` `CredentialStore::device_identity`, `keychain`,
`credential_slot`; `frontend/src/lib/deviceKeyStore.ts` `deviceIdentity`. ADR 0010 §1, ADR 0031
decision 12, ADR 0040 decision 9.

**K2 Epoch key.** 32 bytes, one per room per epoch; `key_id` = first 8 bytes of
SHA-256(`"curvyo-epoch-id-v1"` ‖ key), public. Generated by the sync client from its session
entropy (K6). Distributed only as wraps (E2) in keyring entries (`Genesis`, `AddMember`,
`NewEpoch`, `RewrapEpoch`, E3). Since PR c1 a browser also generates epoch 0 of a **workspace**
room, when the maker makes a workspace there (New workspace, `hooks/useNewWorkspace.ts`; as it did for
its group room at Start over); the key is stored as the `room:<workspace id hex>` record below
**before** the socket opens (`ux-notes.md` 18.10 answer A4). On Cancel (`lib/newWorkspaceFlow.ts`
`NewWorkspaceAttempt.cancel`) the record is removed (`platform/host.ts` `removeBrowserRoomKeys`, which deletes it from
the store; a browser-only function since c1 fix round 6, before the host command
`remove_document_keys`) when the room was never admitted, or once the relay answered the room's `DeleteRoom` with
`Deleted` within `DELETE_TIMEOUT_MS` (15 s, Appendix A); when that answer does not come, the record
stays, with the workspace's marker share files and a `p|<workspace id>` record (5.3), so the browser
deletes the room at its next start (`lib/heldSweep.ts`) and removes the record after the `Deleted`
(or when the relay refuses the session, or when the marker is gone). Stored: desktop credential store account `room-<room id hex>`,
value `0x01 ‖ (epoch u32 ‖ key [32])*` (`curvyo-storage-io/src/room_keys.rs`); browser IndexedDB
record `room:<room id hex>`, value the UTF-8 JSON `[[epoch, "<64 hex>"], ...]` sealed by K3.
Rotation: a `NewEpoch` after every removal (ADR 0010 §6, §8); old epochs are kept to read old
records. Deletion: Unverified. Built: `curvyo-crypto-core/src/keys.rs` `EpochKey`;
`curvyo-app/src/device_keys.rs` (`room-{room}`); `deviceKeyStore.ts` `writeRoomKeys`.

**K3 Browser record wrap key.** AES-GCM 256-bit `CryptoKey`, non-extractable, usages encrypt and
decrypt. Generated once per origin by `crypto.subtle.generateKey`; when two tabs race, the first
stored key wins. Stored as the structured-cloned `CryptoKey` in IndexedDB `curvyo-keys`, store
`wrap`, key `aes-gcm-256`; script can use it, not read it. Lifetime: the origin's site data;
clearing site data deletes it and with it every record it seals. Built: `deviceKeyStore.ts`
`IndexedDbKeyStore.key`. ADR 0040 decision 9.

**K4 Desktop key-file key.** 32 bytes = Argon2id (C11) of the maker's passphrase and a 16-byte
random salt. Used only where the OS has no credential store (ADR 0007 §1: the maker is told).
Never stored; the parameters and salt are stored in the file header. Rotation: none. Built:
`credentials.rs` `CredentialStore::file`, `derive_key`.

**K5 Session nonce seed.** 32 bytes per sync session from the host's random source, fed to
`NonceStream` (C10); envelope nonce *n* = `nonce_at(seed, n)`. Memory only, wiped on drop. Built:
`curvyo-sync-core/src/client/keys.rs` `Keys::new`; ADR 0031 decision 6.

**K6 Session entropy seed.** 32 bytes per sync session, independent of K5 (drawn separately,
`random(32)` twice in the frontend). `Entropy::secret` makes epoch keys, wrap ephemerals and invite
seeds from it. Memory only. Built: `curvyo-sync-core/src/entropy.rs`, `client/mod.rs`
`ClientSession::new`.

**K7 Wrap ephemeral.** 32-byte X25519 secret per wrap, from K6; wiped after the wrap is made.
Built: `wrap.rs` `wrap_epoch_key`.

**K8 Invite seed and invite key.** 32-byte seed carried in the invite link (`curvyo://join`, link
versions `1.` and `2.`); invite key = Ed25519 key from HKDF-SHA-256(IKM seed, no salt, info
`"curvyo-invite-key-v1"`, 32 bytes). Its public half is the invite id in `AddPendingInvite`
(with role and expiry in Unix seconds). One claim (`ClaimInvite`). Built: `invite.rs`,
`curvyo-sync-core/src/invite_link.rs`; ADR 0031 decision 8.

**K9 Pairing code.** `XXXX-XXXX`, Crockford base 32: 3 characters relay slot (15 bits) and 5
characters secret (25 bits). The secret is the CPace password, 4 bytes big-endian; it never
reaches the relay. Slot lifetime 5 minutes, at most 5 joins per slot, the opener locks after 5
wrong tries, at most 4,096 slots per server. Memory only. Built: `pair_code.rs`,
`curvyo-sync-core/src/relay/pair_slots.rs`, `pairing/opener.rs`; ADR 0040 decisions 3, 4.

**K10 Pairing channel keys.** Per pairing: CPace scalar (32 passed-in bytes), ISK (64 bytes); then
HKDF-SHA-256(IKM ISK, salt `sid` [16]) gives five 32-byte keys: `confirm_opener` (info
`"curvyo-pair-v1" ‖ " confirm opener" ‖ transcript`), `confirm_joiner` (`... " confirm joiner"
‖ transcript`), `seal_opener` (`"curvyo-pair-v1" ‖ " seal opener"`), `seal_joiner`, `words_key`
(`"curvyo-pair-v1" ‖ " words key"`). The confirm keys are sent as confirmation tags and compared in
constant time. Memory only, wiped on drop. Built: `pair_channel.rs` `PairStart::finish`.

**K11 Passkey backup keys.** The browser asks its passkey (WebAuthn, `userVerification:
"required"`, `residentKey: "required"`, PRF extension) to evaluate the PRF on
SHA-256(`"curvyo-backup-v1"`). From the 32-byte output: HKDF-SHA-256(salt `"curvyo-backup-v1"`)
with info `wrap` (32 bytes, record key), `id` (16 bytes, record id), `write` (64 bytes, entropy of
an Ed25519 write key whose public key the relay pins on the first put). The PRF output and the
wrap key are never stored and are derived at each use; since PR b4a the browser keeps the record id
and the write entropy (80 bytes, record `backup-keys`, E9), which link, replace and delete the
record but cannot read it. Built: `curvyo-crypto-core/src/backup.rs`; `frontend/src/lib/keyBackup.ts`; ADR 0040
decision 13.

**K12 Relay challenge nonce.** 32 bytes from the server's `getrandom` for each admission
(`Challenge`) and each backup write. Memory only. Built: `curvyo-sync-server/src/hub.rs`.

**K13 Pairing session id `sid`.** 16 bytes from the server's entropy, fresh for every join, sent in
`PairJoined`. Built: `relay/pair_slots.rs`.

**K14 Connector TLS key.** ECDSA P-256 private key with a self-signed certificate valid 3,650 days
from one day before creation. Stored in `identity.pem` in the connector's state directory, file
mode `0600`, directory `0700`; a file readable by others is refused at start. Rotation:
"Rotate credentials" (Built in slice d1 for the local network, ADR m3wr decision 6,
`specs/yccg-cloud` criterion 80 v): an owner's `Rotate` (or `curvyoctl rotate --confirm <name>`)
makes a new key and certificate, written to a temporary file that is renamed over `identity.pem`
(`identity.rs` `replace`); the listener's TLS configuration is swapped, so every later connection
shows the new key, while the caller's own TLS session goes on. Every K17 token is removed but the
input hooks' (K17), the caller gets a fresh token under its own name and role in `Rotated`, every
other connection is closed, and `admin.log` gets one `rotated` line with the number of clients that
must pair again. A running job is not touched; Rotate is allowed while it runs (customer decision, Frage yhjb A, 2026-12-26). A
failure before `clients.json` is written leaves the old tokens; the new key is then already in
place. Deletion: `--reset` empties the state directory. Built: `curvyo-connector-io/src/identity.rs`,
`state_dir.rs`, `connector/credentials.rs` `Connector::rotate`.

**K15 Connector pairing code.** 8 characters of Crockford base 32 (40 bits) from `SystemRandom`;
valid 10 minutes, one use, 3 wrong attempts. Memory only. Built:
`curvyo-connector-io/src/pairing_code.rs`; ADR 0071 decision 6.

**K16 Connector SPAKE2 session key.** Output of C8; used only for the two HMAC confirmations
(C9). Memory only, zeroised. Built: `spake.rs` `SessionKey`.

**K17 Connector client token.** 32 random bytes (`SystemRandom`), sent as 64 lower-case hex
characters inside TLS on every connection. The connector stores only SHA-256 hex in
`clients.json` (E19); the app stores the token in its credential store record
`connector/<profile id>` (E18). Lifetime (Built in slice d1, ADR m3wr decision 6,
`specs/yccg-cloud` criterion 80): `TOKEN_LIFETIME_DAYS` (90) days from the token's `issued` date,
checked at `Auth` only, by the host's UTC clock (`clients.rs` `token_age`); a clock before `issued`
counts as age 0, so a host without a clock never expires a token. An expired token is answered
`Error{TokenExpired}` and logged `auth-failed` with the address and `expired`, never the token. A
token `TOKEN_RENEW_AFTER_DAYS` (45) days or older, with no successor waiting, gets one: 32 fresh
random bytes, sent once in `TokenRenewed{token}` right after `Authenticated`; its SHA-256 is stored
as `next_sha256` with `next_issued`, and `admin.log` gets `token-renewed`. The old token keeps
working until the first `Auth` with the successor, which makes the successor current (its hash
and date replace the old ones) and drops the old one. `curvyoctl` stores a successor at once
(`connect.rs` `owner`). The desktop app stores it at once in the same credential store record
`connector/<profile id>` (E18: the OS credential store through `keyring`, Linux Secret Service,
macOS login Keychain, Windows Credential Manager, or without one the passphrase file), from every
connection it opens, the standing status connection included, which reads the stored record again
at every connection try; a failed store is written to the app's standard error, never the token
(`curvyo-app/src/connector_token.rs` `open_record`, `keeper`; `curvyo-connector-io/src/watch.rs`
`watch_with`). The webview never sees a token. `Connector::login` and Rotate credentials hold one lock
(`Common.access`), so two logins at the same moment never make two successors. An input hook's token (ADR 2sak) is neither renewed nor expired: it never
leaves the host and is made new at each start (**Proposal**). Revocation: `RevokeClient` by an
owner or `--revoke`, which also closes that client's connections; Rotate credentials (K14) removes
all. Built: `curvyo-connector-io/src/token.rs`, `clients.rs`, `connector/credentials.rs`
`Connector::login`, `connector/owner.rs` `Connector::revoke`.

**K18 Connector key pin.** SHA-256 of the connector's DER `SubjectPublicKeyInfo`, stored by the
app in E18; public value, integrity-relevant. Printed as 8 groups of 4 upper-case hex characters
(first 16 bytes). Built: `spki.rs`.

**K20 Noise ephemeral and transport keys** (C15; yccg-cloud adrs.md §d.2.2, §d.5). Per channel and
side, 32 bytes of entropy from the caller (`SystemRandom` on the connector, `crypto.getRandomValues`
in wasm, from stage d2b and d3 on), passed to `Initiator::start` or `Responder::accept` and never
reused; the X25519 ephemeral secret is those bytes, the two transport keys come from `Split()`.
Memory only, never stored or logged. Wiping: our copy of the entropy is a `Zeroizing` buffer that
`snow` takes once (`OneDraw`); the boxed key holders `snow` asks the resolver for are wrapped so that
the X25519 private keys (the static copy and the ephemeral) and the two ChaCha20-Poly1305 keys are
overwritten with zeros on drop (`WipingDh`, `WipingCipher`); the SHA-256 states are wiped on drop by
`sha2`'s `zeroize` feature. The app's founding secrets at an enrolment (`FoundingEntropy`'s epoch 0
key and wrap secret, `Founded.epoch_key`, `curvyo-editor-wasm/src/machine_enrol.rs`) are
overwritten on drop (review S9; a `Drop` and a `Zeroizing` holder; in wasm best effort, the page's
own copies of the 104 bytes from `crypto.getRandomValues` are JavaScript memory and not wiped).
What `snow` 0.10.3 itself leaves in memory (it has no `Drop` and no
`zeroize` at all, read in its sources on 2026-12-23) is in §9. Built in stage d2a: `noise/mod.rs`,
`noise/resolver.rs`.

Planned (cloud epic):

**P1 Recovery code** (Built in PR b4a; ADR zway decision 4 and its note of 2026-12-15;
`curvyo-crypto-core/src/recovery_code.rs`, `curvyo-sync-core/src/recovery_code.rs`). 16 random bytes
(128 bits) from `crypto.getRandomValues` in the page (the browser and the desktop's webview run the same
code, `frontend/src/hooks/useRecoveryCode.ts`), shown as 26 Crockford characters (the alphabet
`0123456789ABCDEFGHJKMNPQRSTVWXYZ`: no I, L, O, U; the 128 bits are written big endian in 26 symbols of 5
bits, so the first symbol is `0` to `7`) in groups of 5, 5, 5, 5 and 6 joined by `-`. There are no check
characters: the relay's answer (no record, or a record that does not open) is the check. A typed code is
read by `RecoveryCode::parse`: `-`, `.`, `_` and every white space character are dropped anywhere, case is
folded, `O` reads as `0`, `I` and `L` as `1`; anything else, a length other than 26 and a first symbol above
`7` is one `Malformed` that never says where. HKDF-SHA-256 (C4; IKM the 16 code bytes, salt `"curvyo-recovery-v1"`)
gives four outputs, one info string each: `identity` (64 bytes: the entropy of the recovery identity, K1
format), `wrap` (32: the record's wrap key), `id` (16: the record id) and `write` (64: the entropy of the
record's Ed25519 write key). The recovery identity is an admin member of the device group. In a synced
workspace room it is added by `reconcile` like any group member, so only by a device of the group that is
an admin of that room, with the role admin, or `Member` in a room whose admin set was restored (ADR 0041
decision 4; `curvyo-sync-core/src/devices.rs` `workspace_actions`); in a workspace another maker shared in
which none of the person's devices is an admin it is not added. It is not a device (the devices list
marks it `recovery: true`, My devices draws it under the list and does not count it). The backup record
v1 (E6) under `id` holds its entropy, the group room, the server address and the label `Recovery code`.
Curvyo stores the code nowhere (5.5 says where it can be and for how long). One code per group is the
rule of the interface (a Proposal); two devices that press "New recovery code" at once leave two codes,
each of which can be removed. "New recovery code" saves the new record and member first, then removes the
recovery members that existed when its form opened (`RemoveMember`, one `NewEpoch`) and deletes their
records with their write keys; "Remove" does the same without a new code; Leave on the last device removes
the code first. A restore builds one client session for the group room and one for each workspace room in
each pass; each takes its nonce and entropy seeds from the `curvyo-restore-seeds-v1` derivation (2.1) over
64 fresh bytes of the page with its own session number, so no two sessions of one restore share a seed and
no wrap ephemeral seals two epoch keys (architect review R1). The session number is a `u32` raised with
`checked_add`: past its last value no session is built and the restore fails, so no number is taken twice
(architect follow-up F1; in practice a restore builds 1 + 7 × rooms sessions). The restore's group session
writes only the `AddMember` of the new device and the code's `used` and `used_for` fields; it never renews the
group key (`DeviceGroupGlue::join_for_restore`, architect review S1). The device the `AddMember` adds is the
public identity of the browser's own stored identity entropy (K1; `IdentityKeys::from_entropy` of the 64 bytes
of the IndexedDB record `identity`, E9), the same identity the browser's group session afterwards connects
with. What is wiped and what cannot be is 5.5 item 4.

**P2 Cloud session token** (ADR k68q decision 5). 32 random bytes, base64url without padding.
Browser: cookie `__Host-curvyo-session` (`HttpOnly; Secure; SameSite=Strict; Path=/`). Desktop
app: bearer token in the app's credential store, sent only by the Rust host in `Authorization` (Built in PR b3, 7.2).
Server stores SHA-256 of it in `accounts/sessions.json`. Idle 7 days, absolute 30 days.
Built (PR b1, ADR k68q note 2026-12-14; `curvyo-account-core/src/ids.rs` `Secret`, `session.rs`,
`curvyo-sync-server/src/cookies.rs`, `accounts_signin.rs`): the 32 bytes come from `getrandom` in the
server; the hash is SHA-256 over the 32 raw bytes, stored as 64 lower-case hex (the cookie value is
never stored); the cookie is exactly `__Host-curvyo-session=<43>; Path=/; Max-Age=2592000; Secure;
HttpOnly; SameSite=Strict`, cleared by an empty value and `Max-Age=0` with the same attributes;
`last_use` is rounded down to the hour, so the file is rewritten at most once an hour per active
session; at most 100 live sessions per account (the oldest goes); a sign-in started with a session
cookie ends that session when the new one is stored; admin rights (`admin_until`, now plus 12 hours
at a sign-in an `[[admin]]` entry names) hold only within the process run that granted them: when
the sessions are loaded at the start every `admin_until` is cleared (and the file rewritten), so a
restart ends every right, also within the second of the sign-in, and a session holds them while
`now < admin_until`.

**P3 Relay ticket** (ADR k68q decision 10). 32 random bytes, single use, valid 60 seconds, bound to
one account; held in server memory as SHA-256 of the ticket.
Built (PR b2a, ADR k68q note 2026-12-14 (b2), ADR zway note 2026-12-14; `curvyo-account-core/src/ticket.rs`,
`curvyo-sync-server/src/api_ticket.rs`, `hub.rs`, `hub_links.rs`): `POST /api/ticket` (a live session cookie of an
enabled account, the CSRF rule, the body exactly `{}`; any other body is 400 `invalid`, no or an ended session 401
`{"error":"signed-out"}`, a full accounts inbox or ticket table 503 `{"error":"busy"}` with `Retry-After: 1`, login
off 404; `Cache-Control: no-store`; no audit line per ticket; the session's `last_use` is touched like any use)
answers `{"ticket":"<43 base64url>","account":"<32 hex>","expires_in":60}`;
the 32 bytes come from the server's `getrandom`; the hub keeps only SHA-256 of the 32 raw bytes with the
account and the expiry (`curvyo-account-core/src/ticket.rs`: `TICKET_LIFETIME` 60 s, `TICKETS_MAX` 65,536,
`TICKETS_PER_ACCOUNT_MAX` 64, the account's oldest goes), memory only; removed at its first redemption
whatever follows; tickets of an account no longer enabled are dropped at every gate change and refused at
redemption. Bound to the account only (not to a room, an address or the session). The ticket travels only as
the `Ticket` frame (client tag `0x12`, `ticket [32]`), the first frame of a `wss://` relay socket opened by a
page of the https origin; never in a URL, header, log or file. A ticket that does not redeem counts as a failed
proof of its source. A stolen ticket used first within 60 s gives one relay connection as that account (past the
login rule; a genesis charged to it; a backup write; a `Link` of a room where the thief's identity is admin),
never a room's content, an `/api` call or a session.
A relay connection keeps the account of the ticket it was opened with until it closes: Sign out and Sign out everywhere end the session and close no relay connection, so a `Link` sent on such a connection is still accepted. (`technical-debt.md` "Sign out everywhere does not close the account's ticketed relay connections".)
A ticket that does not redeem is refused `login-required` on every cloud, whatever the login mode: the hub's table
answers only "an account" or "none", so a used, an expired and an unknown ticket are the same refusal (`used` and
`expired` are invite reasons and never answer a ticket); the client never retries one. The page fetches a ticket only
for the relay address of its own origin (`RelayCredentials.prepare(address)`, architect review S3), so an invite
that names another relay gets no ticket; the page's CSP (`connect-src 'self'`) is the second guard and would refuse
that socket anyway. A per-account cap of 64 live tickets (`TICKETS_PER_ACCOUNT_MAX`) keeps one account from filling
the table of 65,536 (architect review S7).
The accounts task that vouches for a session has a bounded inbox (`ACCOUNTS_INBOX` = 1,024 messages, debt entry of
architect review S5 closed): a route that finds it full answers 503 `busy` at once (the sign-in callback redirects
with `#signin=incomplete`), only the operator's admin socket waits for room; the hub never waits on the task.
Built (PR b2a, Frage n3zg answered A, ADR zway note "Frage n3zg answered A"): a connection that names its
device group (`DeviceGroup`, §4 E4) and whose identity is a current member of that linked group acts for the
group's account without a ticket. A ticket is then needed only for `Link` (every login mode), on a required cloud
for a connection without such a group (a genesis, also during the grace; every room connection after the grace)
and for a backup write after the grace. A ticket wins over a named group.

**P4 OpenID Connect transaction** (ADR k68q decision 8). `state`, `nonce` and the PKCE
`code_verifier`: 32 random bytes each, base64url (43 characters); `code_challenge` =
base64url(SHA-256(verifier)). A 32-byte transaction id in the cookie `__Host-curvyo-oidc`
(`HttpOnly; Secure; SameSite=Lax; Path=/`, 10 minutes) names an in-memory record. Single use.
Built (PR b1, ADR k68q note 2026-12-14; `curvyo-account-core/src/transaction.rs`, `callback.rs`,
`curvyo-sync-server/src/api_oidc.rs`, `oidc.rs`): the record is `{provider, state, nonce, verifier,
created}` (no `return`; the browser always comes back to `/`), at most 10,000 (`TRANSACTIONS_MAX`),
filed under the SHA-256 of the cookie's 32 bytes, removed at its first lookup whatever follows
(`Transactions::take`), and gone after 600 seconds (`TRANSACTION_LIFETIME`); `state` and the nonce
are compared by their SHA-256 digests (`Secret::matches_text`); the cookie is exactly
`__Host-curvyo-oidc=<43>; Path=/; Max-Age=600; Secure; HttpOnly; SameSite=Lax`, cleared by the
callback's answer. `state`, `nonce`, verifier and transaction id are 32 bytes each from the server's
`getrandom` (the library's own random helpers are not used); the challenge is S256 only. The record also
holds what the sign-in is for (`Intent`) and the SHA-256 of the session token the browser held at the start
(`session`; named `replaces` before PR c1b): an ordinary sign-in replaces that session. Start over
and Start in this browser (§7.3, §7.4) only name it as the session that may ask for the confirmation (P4a); Delete old cloud space
names it too, but no confirmation is ever kept for it; Delete my account and a desktop's sign-in store none.

**P4a Confirmation of a fresh act** (Built in PR c1b; ADR k68q note 2026-12-22;
`curvyo-account-core/src/confirmed.rs` `Confirmations`). When the callback of a Start over or of a Start in this
browser ends in `done`, the accounts task keeps in memory: the SHA-256 of the token of the session that
started the act → the act (`start-over` or `found`) and the time in seconds. One entry per session; a second one
replaces the first. `POST /api/account/confirmed` takes it once; it is not given from 300 s on
(`CONFIRMED_LIFETIME`), an expired one is dropped when it is asked for or when the next confirmation of any session
is kept, and a restart of the server drops all. Without either event an expired entry stays in memory. Signing out, revoking the session,
a disable and a deletion of the account do not remove the entry, but it can no longer be taken: the route first requires a live browser session of an
enabled account, and an ended session never becomes live again (enabling an account does not bring its sessions back). It is no secret and no key, is never written to a file or a log, and
grants nothing in the relay: it is an answer to the page (§7.3, §7.4).

**P5 OpenID client secret.** Read from the file named by `client_secret_file` in the server's
config file at start; held in memory; never written to the data directory, a log or a backup.
Built (PR b1, `curvyo-sync-server/src/config_accounts.rs`): one trailing `\n` or `\r\n` removed, 1 to
4,096 bytes, UTF-8, held in `ClientSecret`, whose `Debug` prints `[secret]`; a config error exits 2 and
names the key, the provider id and the file, never its content (`cannot read client_secret_file <path>
(permission denied)`). The operator's `admin` command does not read the file.

**P6 Connector machine-room identity** (ADR 0070, ADR m3wr decision 6). A K1-format
identity of the connector in its machine room, in a `0600` file of the state directory (file name
fixed by the implementer in slice d and added here then). The Noise ephemeral and transport keys are
K20 (Built in stage d2a).

**P7 Log chain file id** (ADR m3wr decision 6). 16 random bytes as hex in the header line of
`admin.log` and `jobs.log`.

## 4. Wire messages and stored records

### E1 Sealed envelope (Built; ADR 0031 decision 6; `curvyo-crypto-core/src/envelope.rs`)

| Offset | Field | Size | Meaning |
|---|---|---|---|
| 0 | version | u8 | `1` (`ENVELOPE_VERSION`) |
| 1 | kind | u8 | 1 update, 2 asset, 3 snapshot, 4 presence |
| 2 | flags | u8 | bit 0 = signed; any other bit set is refused |
| 3 | epoch | u32 | key epoch |
| 7 | key_id | [8] | `key_id` of the epoch key (K2) |
| 15 | document_id | [16] | the room's id |
| 31 | sender_peer | u64 | the sender's Loro peer id |
| 39 | nonce | [24] | from `NonceStream` (K5) |
| 63 | ciphertext ‖ tag | rest − 96 if signed, else rest | C1 under the epoch key; associated data = bytes 0..39 |
| end − 96 | signer | [32] | only if signed: Ed25519 member id |
| end − 64 | signature | [64] | only if signed: over `"curvyo-envelope-sig-v1"` ‖ every byte before `signer` ‖ `signer` |

A snapshot is always signed; an envelope that is opened is checked for document, kind and key id
before decryption. Workspace rooms put a 24-byte inner header `stream id [16] ‖ peer u64` before
the payload inside the plaintext (`curvyo-sync-core/src/workspace_stream.rs`
`encode_inner_record`), so the relay cannot tell which document a record belongs to (ADR 0037
decision 5); in a tagged room the clear stream tag shows which records share a stream, and the
list's tag is computable from the room id (§ "what the relay learns", correction 2026-12-22). Update and asset envelopes are not padded; snapshot parts are padded to a multiple
of 65,536 bytes (`PART_PADDING`), font blob parts likewise (`library_blob.rs`).

Inside the seal, since PR c1 (`specs/yccg-cloud` criterion 45), a workspace room's list and the group
room's devices list also carry the summary of the workspace, which the server never sees:

- **Workspace list** (`WORKSPACE_LIST_FORMAT_VERSION`, Appendix A, stays `1`): each document node's
  meta map has three more keys, each its own register: `modified` (i64, Unix milliseconds of the
  saving device's clock), `bytes` (i64, the size of the packed container without the previews a
  device joins into its own file, its thumbnail and page pictures: since c1 fix round 5 the size the
  save itself packed, `Session::workspace_record_saved`, so a picture document's row no longer
  jumps by its previews at its first save, UX pass 5 N23), `pages` (i64)
  (`curvyo-document-core/src/workspace_list_summary.rs` `set_document_summary`). Three write sites,
  each one list commit of its own: a Save of a workspace document writes them after the document's
  own write, as a separate list commit (`hooks/useProject.ts` `onSaved` -> `App.tsx` ->
  `workspace_record_save`, `curvyo-editor-wasm/src/session/workspace_summary.rs`), so a tab closed
  between the two leaves them as they were; New workspace's builder writes them for its one new
  document with the share's time (`workspace_share_builder.rs` `add_new_document`; documents a share
  takes from a folder get none, their first save writes them); Save to cloud writes them for the
  document it adds, its file's size and page count, after the store took the file
  (`hooks/useSaveToCloud.ts` -> `workspace_record_document`). An older build reads the list and
  ignores the keys, and leaves them stale after its own save.
- **Devices list** (`DEVICES_LIST_FORMAT_VERSION`, Appendix A, stays `1`): a top-level map
  `summaries`, key the workspace id (32 lower-case hex), value one register `{modified, bytes,
  documents}`, each i64 and each optional: `documents` the number of visible documents, `bytes` the
  sum of the visible documents' `bytes` and only when every one has its register (a partial sum would
  show a value the row does not have), `modified` the newest `modified`
  (`devices_list_summaries.rs`, `workspace_summary.rs`). It is not inside `workspaces.<id>`, which is one
  register holding the whole map: a summary write would otherwise carry its stale `on` over another
  device's switch-off.
- **When it is written** (ADR 17n3 note 2026-12-17): by a device after it committed a change of that
  workspace's list itself: a save's registers, a document created, deleted, restored, moved or
  renamed in the tree, a move another program made; the session marks it due on its own list export
  only (`take_workspace_summary`), and the page writes it from its one-second timer
  (`hooks/useSyncedWorkspaces.ts` `ownSummaries`), besides the Save, New workspace and Save to cloud
  sites that write it at once. A first summary (answer A1) is written only from a replica that is
  caught up with its room and either names a document or is the version the room acknowledged
  (`workspace_first_summary`).
- **When it is sent** (`summary_export.rs`, `SUMMARY_EXPORT_WINDOW_MS`, Appendix A, 15 s **Proposal**):
  the device commits the summary to its own devices list at once (so its own row changes in the same
  step). The 15 s limit covers only exports whose unsent devices-list changes are summaries alone:
  the first after 15 s without one goes out at once, later ones within 15 s are held and the newest
  goes out at the window's end. A summary written while any other devices-list change is unsent (a
  switch, a name, New workspace's list entry), and a held one when such a change is exported, goes out
  at once with it (`device_group_summary.rs` `write_summary`). The server sees the sealed records'
  sizes and times (§6).
- Both lists' new content is also in **cleartext at rest** with them (5.2, 5.3), as everything in
  those files.
- **Thumbnail register** (Built in plan stage 4 of c2/c3; ADR 17n3 notes 2026-12-22;
  `curvyo-document-core/src/workspace_list_summary.rs` `set_document_saved`, `read_thumb`): a
  document node's meta has the key `thumb`, a 16-byte Loro binary, the first 16 bytes of the
  SHA-256 of the PNG that the saving device put as that document's thumbnail blob (E4, "Thumbnail
  blobs"). It is written in the save's one list commit with `modified`, `bytes` and `pages`, and
  only when the blob was queued in the same step (`Session::workspace_record_saved_with_thumbnail`);
  a save without a thumbnail, or whose picture is still over 16,384 bytes at 80 x 56, writes no
  `thumb` and leaves the earlier one. A value that is not 16 bytes reads as absent. The list's
  `format_version` stays 1 (golden `curvyo-document-core/tests/fixtures/list_v1_thumb.loro`). It
  lets a device that holds the list tell whether its stored picture is current without fetching;
  like every list register it travels only inside the seal.
- **Recent** (Built in plan stage 5 of c2/c3; ADR 17n3 and ADR 0040 notes 2026-12-22;
  `curvyo-document-core/src/devices_list_recent.rs`; `DEVICES_LIST_FORMAT_VERSION` stays `1`, golden
  `curvyo-document-core/tests/fixtures/devices_list_v1_recent.loro`). Fields, exactly as built:
  - the top-level map `recent`, key the document id (32 lower-case hex), value one register (a Loro
    map value, last writer wins) of four fields: `w` the workspace id (string, 32 lower-case hex), `at`
    the opening time (i64, Unix ms of the opening device's clock), `n` the document's shown name
    without `.curvyo` (string) and `f` its folder names from the workspace's top down (list of
    strings), `n` and `f` as the opening device's workspace list held them at the opening
    (`Session::take_recent_opening`, `session/workspace_recent.rs`); an entry whose fields have another
    shape is not shown;
  - in the root map `group` (beside `format_version`) the registers `recent_cleared` (i64, Unix ms of the
    last Clear list or switch-off) and `recent_on` (bool; absent reads as on). An older build ignores all
    three.
  - **Written** by a device of the group, never by the server and never by another maker's device: when
    the open document's session binds a document of a workspace switched on in the cloud to that
    workspace's link (`session/workspace_sync.rs` `bind_workspace_stream`, a bind that keeps the bound
    document is none), the session keeps that binding with its time (the session's clock, Unix ms) until the
    page takes it, every binding since the last look in order, at most 50 (since UX review of c2/c3, M3:
    openings quicker than the look were lost), from its one-second timer
    (`hooks/useSyncedWorkspaces.ts` `ownSummaries`) and the group writes each
    (`device_group_recent.rs` `record_recent_opening`, `DevicesList::record_opening`): nothing while
    `recent_on` is false; nothing when the document is the newest shown entry and was opened less than
    `RECENT_REPEAT_MS` (60 s, Appendix A) before; else the key is written with `at` = the binding's time (now when it is unset or
    later than now), and in the same
    commit every key beyond the newest `RECENT_KEPT` (50) and every key whose `at` is at or before
    `recent_cleared` is deleted (so an opening by a device whose clock is behind the last Clear list is deleted in the
    same commit and never shown). A file opened from disk, a local workspace and a document "On this device
    only" have no workspace link and write nothing. The desktop's own `recent-documents.toml` (39n4) is
    neither read nor written by any of this.
  - **Sent** through the summaries' rule (`device_group_summary.rs` `write_coalesced`, 15 s,
    `SUMMARY_EXPORT_WINDOW_MS`): committed locally at once, the first change after a quiet window goes
    out at once, later ones at the window's end; offline, at the next connection. Remove
    (`remove_recent`: the key is deleted), Clear list (`clear_recent`: `recent_cleared` = now, every key
    deleted) and the switch (`set_recent_on`; off also clears) go out at once. A device that imports the
    list while `recent_on` is false and finds keys deletes them (`drop_recent_while_off`, the race with a
    device that had not seen the switch).
  - **Read** by every device of the group from its replica: a section shows the newest 12
    (`RECENT_SHOWN`, `cloud_recent_glue.rs`) whose workspace is one of the section's rows, named by a
    workspace list the device holds where it holds one (a document that list lacks is not shown), else by
    `n` and `f`. A device fetches no workspace list for Recent.
  - **Who can read it**: the group's devices only. The devices list is sealed in the group room (E1),
    the server stores and relays the sealed records and learns only their sizes and times (§6); it learns
    no document id, name, folder name or workspace id of an entry. On each device the list is in
    cleartext at rest with the group's files (5.2 the `group` record, 5.3 `devices/devices.loro`), as everything in
    it. So the group room holds, sealed, the names and folder names of up to 50 recently opened documents,
    also of a workspace shared with other makers, whose devices cannot read them.
  - **Removed** (Frage enr4, default A, built; the customer's answer is pending): Remove, Clear list and
    switching off delete keys. **The earlier values of a removed entry (document id, workspace id, time,
    name and folder names) remain in the devices list's Loro history: sealed in the group room's records
    and snapshot on the server, which cannot read them, and in cleartext in every group device's
    devices-list file.** They leave only with the group (its room deleted, its files removed from each
    device). The words on the surface say "Remove ... from Recent" and "Empties Recent on all your
    devices.", never "erase" or "delete".

### E2 Key wrap (Built; ADR 0010 §6 amended by ADR 0031; `wrap.rs`)

`key_id [8] ‖ ephemeral X25519 public [32] ‖ sealed key [32] ‖ tag [16]` = 88 bytes (`WRAP_LEN`).
`shared = X25519(ephemeral secret, recipient X25519 public)`; `okm = HKDF-SHA-256(IKM shared, no
salt, info "curvyo-wrap-v1" ‖ ephemeral public [32] ‖ recipient identity [64], 56 bytes)`; wrap key
= `okm[0..32]`, nonce = `okm[32..56]`; associated data = `document_id [16] ‖ epoch u32 ‖ key_id [8]
‖ recipient identity [64]`. Unwrapping checks that the opened key has the wrap's `key_id`.

### E3 Keyring entry (Built; ADR 0010 §2, §3; `keyring/entry.rs`)

`version u8 (1) ‖ parent count u16 ‖ parents ([32] each, strictly ascending) ‖ author [32] ‖
payload tag u8 ‖ payload ‖ signature [64]`. Entry hash = SHA-256(`"curvyo-keyring-entry-v1"` ‖
every byte before the signature). Signature = author's Ed25519 over `"curvyo-keyring-sig-v1"` ‖
hash. Role byte: 1 admin, 2 member. Lists are a `u16` count then the items.

| Tag | Payload | Layout |
|---|---|---|
| 1 | Genesis | `document_id [16] ‖ count u16 ‖ admin identity [64]* ‖ count u16 ‖ (member [32] ‖ wrap [88])*` |
| 2 | AddMember | `identity [64] ‖ role u8 ‖ count u16 ‖ (epoch u32 ‖ wrap [88])*` |
| 3 | RemoveMember | `member [32]` |
| 4 | SetRole | `member [32] ‖ role u8` |
| 5 | NewEpoch | `epoch u32 ‖ count u16 ‖ (member [32] ‖ wrap [88])*` |
| 6 | AddPendingInvite | `invite_id [32] ‖ role u8 ‖ expires u64 (Unix seconds)` |
| 7 | ClaimInvite | `invite_id [32] ‖ identity [64] ‖ proof [64]`; proof = invite key's Ed25519 over `document_id [16] ‖ invite_id [32] ‖ identity [64]` (no label; `invite.rs` `claim_message`) |
| 8 | RewrapEpoch | `epoch u32 ‖ member [32] ‖ wrap [88]` |

`keyring.log` file (server room directory and desktop share folders): `"CYKR" ‖ version u8 (1) ‖
(length u32 ‖ entry)*` (`keyring/log.rs`).

### E4 Relay frames, protocols 3 to 6 (Built; ADR 0031 decision 5, ADR 0037 decision 7, ADR 0040 decision 3; `curvyo-sync-core/src/frame/codec.rs`)

One binary WebSocket message is one frame: tag `u8`, then the fields; a message over 64 MiB
(`MAX_MESSAGE_LEN`) is refused `too-large`; trailing bytes and unknown tags are malformed.

| Tag | Client frame | Fields |
|---|---|---|
| 0x01 | Hello | `protocol u16 ‖ room [16] ‖ since_seq u64 ‖ identity (member id) [32]` |
| 0x02 | Proof | `signature [64]` over `"curvyo-relay-v1" ‖ room [16] ‖ nonce [32]` |
| 0x03 | Keyring | `entry` (rest, E3) |
| 0x04 | Push | `client_id u64 ‖ kind u8 (1 update, 2 asset) ‖ envelope` (rest) |
| 0x05 | Snapshot | `covers_seq u64 ‖ envelope` |
| 0x06 | Awareness | `envelope` (presence; relayed, never stored) |
| 0x07 | Ping | none |
| 0x08 | SnapshotPart | `covers_seq u64 ‖ index u32 ‖ last u8 (0 or 1) ‖ envelope` |
| 0x09 | PairOpen | none |
| 0x0a | PairJoin | `slot u16` (below 2^15) |
| 0x0b | PairMsg | `bytes` (E6, forwarded unread, at most 4,096 bytes) |
| 0x0c | PairClose | `reason u8` (1 wrong, 2 cancelled, 3 locked, 4 done, 5 gone) |
| 0x0d | BackupGet | `id [16]` |
| 0x0e | BackupBegin | `id [16]` |
| 0x0f | BackupPut | `write_key [32] ‖ signature [64] ‖ record` (E9, at most 4,096 bytes) |
| 0x10 | BackupDelete | `signature [64]` |
| 0x11 | DeleteRoom | `signature [64]` over `"curvyo-delete-room-v1" ‖ room [16] ‖ nonce [32]` (the nonce of this connection's own `Challenge`; protocol 4 only; Built in PR a4 task Q3, E4a) |

| Tag | Relay frame | Fields |
|---|---|---|
| 0x81 | Challenge | `nonce [32]` (K12) |
| 0x82 | Welcome | `head_seq u64 ‖ snapshot_seq u64 ‖ connection u64` |
| 0x83 | Keyring | `entry` |
| 0x84 | Record | `seq u64 ‖ kind u8 (1 update, 2 asset, 3 snapshot) ‖ envelope` |
| 0x85 | Ack | `client_id u64 ‖ seq u64` |
| 0x86 | Peer | `connection u64 ‖ present u8 ‖ member [32] if present = 1` |
| 0x87 | Awareness | `connection u64 ‖ envelope` |
| 0x88 | Refused | `reason u8`: 1 used, 2 expired, 3 not-a-member, 4 too-large, 5 protocol, 6 removed, 7 unknown, 8 locked, 9 busy, 10 forbidden, 11 rate (protocol 4, Built in PR a1), 12 deleted (protocol 4, Built in PR a4 task Q3) |
| 0x89 | Pong | none |
| 0x8a | PairSlot | `slot u16 ‖ expires_in_s u32` |
| 0x8b | PairJoined | `sid [16]` (K13) |
| 0x8c | PairMsg | `bytes` |
| 0x8d | PairClose | `reason u8` |
| 0x8e | BackupRecord | `record` |
| 0x8f | BackupDone | none |
| 0x90 | Nack | `client_id u64 ‖ reason u8` (1 rate, 2 store; 3 full, Built in PR a4 task Q1; 4 tagged, protocol 5 only, an untagged push into a tagged room, c2 stage 3); protocol 4 only (Built in PR a1); `client_id` 0 is a snapshot upload, which is not a push |
| 0x91 | Usage | `used u64 ‖ quota u64`, little-endian; protocol 4 only (Built in PR a4 task Q1) |

Admission (Built, `relay/admission.rs`): the relay admits a connection whose proof verifies for the
`Hello` identity and that the replayed keyring lists as a current member, or whose first keyring
entry is a valid genesis of an unknown room or a valid, unexpired claim. The relay is defence in
depth; the authority is each client's own keyring replay (ADR 0010 §10).

**Relay protocol 4, Built in PR a1** (`PROTOCOL_VERSION` 4 then, `PROTOCOL_CLOUD` since protocol 5; plan task A6, ADR 17n3 decision 6):
`Nack` (tag `0x90`, table above) answers a push the relay did not store: reason 1 `rate` (the
room's bucket of `RECORDS_PER_SECOND` with bursts of `RECORD_BURST`, `relay/limits.rs`), reason 2
`store` (a failed store write; the room is read back from its files, `Store::rescan`, and the
server stays up; only a room whose files cannot even be read back stops the hub,
`HubError::Store`). The refusal reason 11 `rate` refuses a source over
`UNAUTHENTICATED_PER_SOURCE` unauthenticated connections or after `FAILED_PROOFS` failed proofs
within `FAILED_PROOF_WINDOW_MS` (for `REFUSAL_MS`); `busy` refuses a connection past
`UNAUTHENTICATED_TOTAL`. A connection over either limit is not counted and is refused at its
first frame, once its protocol is known: a protocol 4 `Hello` receives `Refused{rate}` or
`Refused{busy}` and a close; a `Hello` of protocol 1 to 3 (which cannot read the reason) or any
other first frame gets a close without a frame; a connection that sends nothing within
`REFUSED_HELLO_WAIT_MS` is closed without a frame at the next hub tick. A protocol 4 client
treats `rate` and `busy` before admission, and a plain close, as temporary and reconnects with
its backoff (`guard.rs` `refused_at_first`, fix round 2 of PR a1). Connections routed to pairing or backups stay
counted against their source and the total; a backup connection and every connection not
admitted is closed without a frame 9 to 10 s after its accept (`ADMISSION_MS` checked on the hub
tick of `TICK_MS` with one tick of look-ahead); a pairing connection is bounded by its slot's
lifetime instead. An IPv6 source is its /64 (`forwarded.rs` `source_bytes`). A client of protocol
1 to 3 never receives a `Nack` or `rate` after its `Hello`: a push over the rate, or one whose
store write failed, closes it without a frame, and it reconnects and sends the push again. A
client of protocol 4 refused with `Protocol` before `Welcome` asks again in protocol 3 (an older relay), unless
it presented a ticket; since protocol 5 a client first says 5 and, refused `Protocol`, asks again in 4 (see
protocol 5 below); a session that fell back while its server was older and is refused `Protocol` after its `Proof`
(a tagged room of a server of protocol 5) asks again in 5, once until its next `Welcome` (`client/answers.rs`
`on_refused`, `retried_from`); the room probe of "Change address…" speaks 5 in subset mode and, refused `Protocol`
before the `Challenge`, 3 on a new socket (`PROBE_FALLBACK_PROTOCOL`), judging by the genesis entry in both
(protocol 5 below). Goldens:
`curvyo-sync-core/tests/fixtures/frames_v4.bin`.

**Room quotas, Built in PR a4 task Q1** (ADR 17n3 decision 6 and note 2026-12-13, criterion 11;
`curvyo-sync-core/src/relay/quota.rs`, `usage.rs`). A room's stored bytes are the bytes of its keyring
entries, the envelope bytes of its live records and the envelope bytes of its current snapshot's
parts (`RoomLog::stored_bytes`); the files' framing (13 bytes per log record, the headers) and staged
snapshot parts (at most `STAGED_BYTES_MAX`) are not counted. The room quota is 2,000,000,000 bytes
(`ROOM_QUOTA_DEFAULT`, decimal) and the instance total is unset until set; both are passed in by
`Relay::set_quotas`. A push that passes the rate and then does not fit (`used + len` over the room
quota, or over what the total leaves after the other rooms) gets `Nack{full}` and is neither stored
nor relayed; a protocol 1 to 3 connection is closed without a frame, as for `rate` and `store`. A
`Snapshot`, or the last `SnapshotPart`, is admitted when the room's size after its swap and prune is
within the quotas or no larger than before (a full room can compact); otherwise the staged parts are
dropped (`DropStagedParts`) and a protocol 4 uploader gets `Nack{client_id 0, full}`, a protocol 1 to 3
uploader nothing (the connection stays). A keyring entry is counted and never refused. Lowering a
quota below a room's use deletes nothing. `Usage` (tag `0x91`, `used u64 ‖ quota u64` little-endian,
`quota` the room's own quota and never the total) is sent to a protocol 4 connection right after
`Welcome`, then on the hub tick when `used` or `quota` differs from what that connection was last
sent, at most once per `USAGE_INTERVAL_MS` = 60,000 ms. A snapshot stored after a connection was
admitted is sent to no connection, so a joiner admitted to a room that held nothing, which has received
no snapshot yet (update records alone do not count), reconnects once when a `Usage` shows a larger `used` than the last it saw, and is
then sent the snapshot as at any admission (`client/answers.rs` `on_usage`; the reconnect is the
client's `resync`, with no new frame). The protocol number stays 4. Golden:
`curvyo-sync-core/tests/fixtures/frames_v4_quota.bin`.

**Deleting a room, Built in PR a4 task Q3** (ADR 17n3 decision 7 and note 2026-12-13, criterion 12;
`curvyo-sync-core/src/relay/delete.rs`, `curvyo-sync-server/src/store.rs` `Store::delete_room`).
`DeleteRoom` (client tag `0x11`, `signature [64]`, total 65 bytes; protocol 4 connections only, any
other gets `Refused{protocol}`) is obeyed on a connection admitted to the room when the Ed25519
signature (`verify_strict`, C3) of the connection's admitted identity over
`"curvyo-delete-room-v1" ‖ room [16] ‖ nonce [32]` verifies, the nonce being the 32 bytes of the
`Challenge` the relay sent on that same connection, and the replayed keyring lists that identity with
`Role::Admin`; a bad signature (including a signature made for another connection's nonce or another
room) and a non-admin both get `Refused{forbidden}` (reason 10) and a close, and the room is
untouched. On success the relay forgets the room, adds its id to its tombstone set and emits, in this
order: the store write `Delete{room}`; then, for each admitted connection of the room in ascending
connection number, the requester included, `Refused{deleted}` (reason 12, `88 0c`; none to a
protocol 1 to 3 connection) followed by its close. When the store write fails, the server drops
those `Refused` frames and carries out the closes. The store: (1) creates `tombstones/` if missing and syncs the data directory;
(2) creates the empty file `tombstones/<room hex>`, syncs it and syncs `tombstones/` (the commit
point); (3) removes `<room hex>/` and syncs the data directory. A failure in (1) or (2) is a store
failure: the tombstone file is removed if it was created, the relay reads the room back from its
files (`Store::rescan`), the id leaves the tombstone set, every connection of the room is closed and
a protocol 4 requester is first sent `Nack{client_id 0, store}`. A failure in (3) is logged
(`a deleted room's directory could not be removed, the next start removes it: <error>`, which names the
path and so the room id) and the deletion stands: until the next start has removed them, `keyring.log`, `log` and `snapshot` of the room remain on the disk, while the room is not listed by `admin rooms` and no connection can read it, since the relay and the store have forgotten it and its tombstone refuses every `Hello` for it; at the start, before the room scan,
`Store::open` removes every `<room hex>/` that has a tombstone. A later `Hello` for a tombstoned id
gets its `Challenge` as any `Hello`, and once its `Proof` verifies (`admission.rs` `proof`) it is
refused `deleted` and closed: nothing about the room reaches an unproven connection, a genesis is
never read, and a stranger who knows the id cannot create it again; a proof that does not verify is
`not-a-member` as before. A connection that proved its identity for the id before the deletion and
was not admitted (it waits for a genesis or a claim) is refused `deleted` at its next frame
(`admission.rs` `genesis_or_claim`); no keyring entry is read for a tombstoned id. The relay is given the tombstones at the start (`Relay::with_tombstones`).
The server never removes a tombstone. Goldens:
`curvyo-sync-core/tests/fixtures/frames_v4_delete.bin`.

**The client side of `DeleteRoom` (PR a4 task Q5).** `ClientSession::delete_room`
(`curvyo-sync-core/src/client/outgoing.rs`) signs `delete_room_message(room, nonce)` with the
device's Ed25519 identity key, the nonce being the one from the `Challenge` of the connection the
frame goes out on (kept in memory until that connection ends; a new connection has a new nonce, so a
copy of the frame is useless), and is offered only to a device whose replayed keyring says
`Role::Admin` and that is connected and caught up (`require_admin`); a member's call fails before
anything is sent. The answer is `Refused{deleted}` on the same connection, or `Nack{client_id 0,
store}` when the server could not store the deletion (nothing was deleted). `Refused{deleted}` ends
the session for good (no reconnect); a device that was offline gets it on its next connect, after
its `Proof` verifies. **What the client keeps after a deletion:** everything on its own computer: the
document and workspace files, the keyring log, the epoch keys in the credential store and the
device's identity; **what it drops:** the share link of the workspace (the session, the marker's
share files and, for a workspace synced to my devices, the "on" mark in the devices list, so no
device syncs it again). It never deletes a local file, and a deleted room's keyring and keys remain
useless to it (no server holds the room; sharing again makes a new room id and a new genesis). The
client writes nothing about the deletion to disk, so none of it needs a format number: a device that
was closed before it learned of it learns it again on its next connect.

**Relay protocol 4, the rest** (ADR 17n3 decision 2, zway decision 1, m3wr decision 1): `Nack` reason `full` (3) and `Usage` (relay tag `0x91`,
`used u64 ‖ quota u64`, the room's own quota) and `DeleteRoom` (`0x11`) with refusal reason 12 `deleted` are Built, see above. The channel
frames planned here for protocol 4 are built in protocol 6 (below; yccg-cloud adrs.md §d.7 P2, ADR 17n3 and m3wr notes 2026-12-23).

**Built, relay protocol 6, connector channels: frames and relay** (stage d2a of slices d and e; yccg-cloud adrs.md §d.2.1;
`curvyo-sync-core/src/frame/mod.rs` `PROTOCOL_VERSION` = 6, `PROTOCOL_MACHINE` = 6, `PROTOCOL_TAGS` = 5, `PROTOCOL_CLOUD` = 4;
codec `frame/codec_channel.rs`; goldens `curvyo-sync-core/tests/fixtures/frames_v6_channels.bin`, `frames_v6_owner.bin`,
`tests/frames_channels.rs`; relay `relay/channels.rs`, `relay/channel_route.rs`, tests `tests/relay_channels.rs`). No frame of
protocols 1 to 5 changes. Little-endian; `channel u32` numbers a channel on this connection only:
client `ChannelOpen` `0x1b` `channel u32 ‖ target member [32] ‖ handshake [1 or more, rest]`; `ChannelMsg` `0x1c`
`channel u32 ‖ bytes [1 or more, rest]`; `ChannelClose` `0x1d` `channel u32 ‖ reason u8`; `Serving` `0x1e` (no body);
relay `ChannelIncoming` `0x97` `channel u32 ‖ from member [32] ‖ handshake [1 or more, rest]`; `ChannelData` `0x98`
`channel u32 ‖ bytes [1 or more, rest]`; `ChannelEnded` `0x99` `channel u32 ‖ reason u8`; `Owner` `0x9a` `name [0 to 255
bytes, rest, UTF-8]` (`OWNER_NAME_MAX`; longer or not UTF-8: malformed); `Link` `0x13` keeps its layout and its kind byte gains
3 = `machine` (1 device group and 2 room stay; adrs.md §d.2.1 says "2 = machine", which is taken by `room`: the discrepancy is
§11's). Channel reasons, one byte both ways (`ChannelReason`): 0 `closed`, 1 `offline`, 2 `gone`, 3 `rate`, 4 `limit`,
5 `too-large`, 6 `protocol`; any other byte, an empty body, trailing bytes and a `Serving` with a body are malformed (the connection
is refused `protocol`, as for every malformed frame). A body over 65,535 bytes (`CHANNEL_BODY_MAX`) reads, so that only the channel
ends. What the relay does (`relay::Channels`, sans-I/O, the clock passed in):
- A channel frame or `Serving` from a connection below protocol 6 is refused `protocol` (as a tagged frame below 5).
- `ChannelOpen` from an admitted connection goes to the target's newest admitted connection of protocol 6 or later in the
  **same room** (not the opener's own); the target gets `ChannelIncoming` with the next number of its own counter from 1,
  which skips any number the target holds open and is never given twice while the connection lives, and the opener's
  member id. A target that is not a member, not connected, connected only below protocol 6 or only in another room gets
  the one answer `ChannelEnded{offline}` (byte-identical for all of them). A number the opener holds open already: that
  number is answered `protocol` and the channel that held it ends (the other side hears `gone`).
- At most 16 open channels per connection, as opener or target (`CHANNELS_PER_CONNECTION`): beyond, `limit` for that
  channel; at most 30 `ChannelOpen` per connection in any 60 s (`CHANNEL_OPENS_PER_MINUTE`, refused ones counted):
  beyond, `rate`; a handshake over 65,535 bytes: `too-large`. Never the connection.
- `ChannelMsg` on an open number is forwarded as `ChannelData` under the other side's number; at most 400 channel messages
  per connection per second with bursts of 2,000 (`CHANNEL_MESSAGES_PER_SECOND`, `CHANNEL_MESSAGE_BURST`, a token bucket
  refilled in whole milliseconds), beyond: that channel ends `rate` at both sides; a body over 65,535 bytes ends it
  `too-large` at both sides; when the server cannot queue a `ChannelData` because the receiver's outbox is full
  (`curvyo-sync-server/src/hub.rs` `carry_out`, `Relay::channel_overflow`), that channel ends `rate` at both sides and both
  connections stay. A `ChannelMsg` or `ChannelClose` for a number that is not open is answered `ChannelEnded{protocol}`.
- `ChannelClose{r}` of any `r` reaches the other side as `ChannelEnded{closed}`. When a connection ends for any reason
  (close, refusal, removal, room deletion, a store failure that drops the room), each of its channels ends and the other
  side gets `ChannelEnded{gone}`.
- Nothing of a channel is stored, logged or counted per room: no store operation comes out of a channel frame. The count
  of open channels (`Relay::open_channels`) is for the gauge `curvyo_connections{kind="channel"}` of slice e.
- `Serving` (once per connection, after `Welcome`; a second one is malformed) marks the connection's room, in memory
  until the process ends, as a machine room (`Access::serving_rooms`); it changes no routing. The relay keeps the time of
  each open connection's `Serving` (`Relay::serving`, memory, dropped when the connection ends) for the operator's
  "online since" (criterion 87, stage d2c, `relay/machine_link.rs` `connector_presence`): for a connector's room (linked
  as `machine` or marked) `admin rooms` shows a CONNECTOR column with "online since <UTC minute>" (the newest admitted
  connection that sent `Serving`) or "offline", and the admin view's room JSON (`GET /api/admin/rooms`) carries
  `"connector": {"online_since": <Unix seconds>}` or `"connector": "offline"` for such a room only. No other room gets a
  value, and nothing else of a machine (no name, no job, no channel) is shown.
- A machine room refuses a `Hello` below protocol 6 with `Refused{protocol}`, and only after its `Proof` verifies (an
  invalid proof is refused `not-a-member` as anywhere), as a tagged room refuses one below 5 (criterion 41 as built is
  unchanged; `relay/admission.rs` `too_old_for`). A connection of protocol 5 admitted before the mark stays.
The document session (`ClientSession`) still names protocol 5 (`PROTOCOL_TAGS`) in its `Hello` and falls back to 4 and 3
as before; it ignores channel frames. `/.well-known/curvyo-cloud` names `protocols: [1, 6]` and the TXT `proto=6`.
Keepalive (every protocol; `curvyo-sync-server/src/socket.rs` `Keepalive`, criterion 84 relay part): the server sends an empty
WebSocket Ping every 20 s (`KEEPALIVE_PING`) on every relay socket and drops a socket from which nothing (a message, a ping, a
pong) arrived for 50 s (`KEEPALIVE_DEAD`), without a close frame; the hub then ends it as any closed socket (`Peer{left}` to the
room, its channels `gone`). The ping carries no bytes.
**Machine link and `Owner`** (Built in stage d2a, task D2a.4; criterion 86; `relay/link.rs` `link_room`,
`relay/machine_link.rs`, `relay/owner.rs` `owner_at_proof`): `Link{machine}` (kind byte 3) from an admitted admin whose
connection carries a ticket of account `A`, signed as every `Link` (`"curvyo-link-v1" ‖ room [16] ‖ account [16] ‖ 3 ‖
nonce [32]`), on a connection of protocol 6 or later (below: `Refused{protocol}`): an unlinked room is linked to `A` as
`machine`; a room linked to `A` as `room` becomes `machine`; a room linked as `group`, linked to another account or in
`A`'s old cloud space answers `LinkDone{linked-room}` and changes nothing; a machine link never goes back to `room` and
`Link{group}` on it is `linked-room`; an unchanged link is `done` without a write. Admission: a proven identity that the
keyring of a machine-linked room lists as a current member, with no ticket and no named device group, acts for the
link's account (no `Grace` frame, admitted after the grace too); a stranger, and a member of a room linked as `room`,
stay `login-required` after the grace; a disabled account refuses its machine room `account-disabled` (a deleting one
`deleted`) as any linked room. When a room becomes machine-linked, its admitted connections without an owner act for
the account from then on. `Owner` (`0x9a`, `name` = the account's display name, empty when the login in force is
`off`, `Gate.names`) goes right after `Welcome` to each connection of protocol 6 or later admitted to a machine-linked
room, to the room's admitted connections when the link is made (after `LinkDone`), and again to them when the gate
changes the account's name; never in any other room, so a collaborator of a shared workspace never learns an account
name from it. A machine-linked room is a machine room for the protocol rule above (a `Hello` below 6 refused after
its proof). The link is stored (`accounts/links.json` format 2, E7 and §5.1).

**Built, relay protocol 5, stream tags: frames and relay** (plan stage 1 of PRs c2 and c3; ADR 17n3 notes
2026-12-22, ADR 0031 note 2026-12-22; replaces the earlier plan of `Hello.streams` and a tagged `Push`
under protocol 4; `PROTOCOL_VERSION` = 5, `PROTOCOL_CLOUD` = 4 in `curvyo-sync-core/src/frame/mod.rs`;
codec `frame/codec_client.rs`, `frame/codec_relay.rs`; golden `curvyo-sync-core/tests/fixtures/frames_v5_tags.bin`,
`tests/frames_tags.rs`). No frame of protocols 1 to 4 changes; tags travel only in new frames:
client `TaggedPush` `0x16` `client_id u64 ‖ kind u8 (0 update, 1 asset) ‖ tag [16] ‖ envelope` (an all-zero
tag or another kind is malformed); `TaggedSnapshotPart` `0x17` `tag [16] ‖ covers_seq u64 ‖ index u32 ‖ last u8 ‖
envelope`; `Fetch` `0x18` `count u16 ‖ count x (tag [16] ‖ since_seq u64)`, 1 to 256 (`FETCH_TAGS_MAX`);
`BlobPut` `0x19` `client_id u64 ‖ tag [16] ‖ envelope`, envelope at most 65,536 bytes (`BLOB_ENVELOPE_MAX`,
a larger one is refused `too-large`); `BlobGet` `0x1a` `count u16 ‖ count x tag [16]`, 1 to 64 (`BLOB_GET_MAX`);
relay `TaggedRecord` `0x94` `tag [16] ‖ seq u64 ‖ kind u8 (0 update, 1 asset, 2 snapshot part) ‖ envelope`;
`Blob` `0x95` `tag [16] ‖ present u8 ‖ envelope` (present 0: no envelope); `BlobStored` `0x96` `client_id u64`.
Every envelope is non-empty; a flag other than 0 or 1, a count out of range or trailing bytes are
malformed. The relay (`curvyo-sync-core/src/relay/room_streams.rs`, `streams.rs`, `records.rs`,
`room_snapshot.rs`, `admission.rs`; tests `tests/relay_tags.rs`): a frame of 5 on a connection whose `Hello`
named 1 to 4 is refused `protocol`. A `Hello` of 5 with `since_seq` below `u64::MAX` (all mode) gets the
keyring entries, `Welcome`, then the untagged snapshot and each tagged stream's snapshot that is newer than
the cursor (or every one for a cursor of 0), then every live record after the cursor in sequence order
(untagged ones as `Record`, tagged ones as `TaggedRecord`; a stream whose snapshot went out: its records after
the snapshot), then everything live. A `Hello` of 5 with `since_seq` `u64::MAX` (subset mode) gets keyring
entries and `Welcome` only, then live keyring entries and untagged records, and of the tagged streams only those
it fetched: per `Fetch` entry, in the frame's order, the stream's snapshot when newer than the entry's cursor,
then its records after it. `Fetch` on an all-mode connection is refused `protocol`. A tagged snapshot prunes only
its own stream's records, the untagged snapshot only untagged records; `STAGED_BYTES_MAX` (2 GiB) bounds all
staged parts of a room together. A `BlobPut` must hold a sealed asset envelope (E1) of the room, is checked
against the record rate and the quota (a replaced blob counts only its growth), stored and answered `BlobStored`;
a `BlobGet` is answered by one `Blob` per tag in the order asked, absent ones with present 0. Quotas and `Usage`
count tagged records, tagged snapshot parts and blobs. A room is tagged once its store holds a tagged record, a
tagged snapshot or a blob (found again by the startup scan; once tagged, always tagged): it refuses a `Hello` of
1 to 4 with `protocol` after its `Proof` verifies for a member, or after an invite claim's proof verifies, before
`Welcome`; a stranger without either gets the same answer as in an untagged room, so the mode does not leak.
Connections of 1 to 4 open when a room becomes tagged are sent `Refused{protocol}` and closed in the same step,
before the first tagged record goes out. The client (`client/answers.rs`): its `Hello` names 5; refused `protocol`
during the handshake it asks again in 4 (with a fresh ticket the host presents before each connect), then in 3
only without a ticket. **Built, the client of a workspace room in all mode** (plan stage 2 of c2/c3; desktop and a
browser holding a workspace whole; `client/tagged.rs`, `client/streams.rs`, `tagged_snapshots.rs`; editor
`curvyo-editor-wasm/src/session/workspace_tagged.rs`; tests `tests/sim_conversion.rs`): a session sends tags only
while it knows the room is tagged: it received a `TaggedRecord`, or the `Pong` after its own conversion came with no
`Nack{0}` before it; until then it pushes untagged records, which every room stores and every reader receives. Then a
push of a document or the list goes out as `TaggedPush` with the tag of its stream (`push_stream`). A `TaggedRecord`
update or asset is opened and delivered only when the stream id in its sealed inner header has the record's tag; a
snapshot entry only when its sealed stream id has the tag of the snapshot it came in; anything else is dropped as a
relay fault, with one notice per session ("The server sent changes under the wrong document. They were skipped.",
`curvyo-ui-core` `share_text::RELAY_FAULT_NOTICE`, **Proposal**). In protocol 5 a snapshot does not move the room
cursor; the end of the catch-up (its first `Pong`) moves it to the `Welcome`'s head, and a record still waiting keeps
it before that record or snapshot. Per stream the client keeps a cursor taken from delivered records and snapshots
and from `Ack` sequences, never from a push ("stored means acknowledged"), and the tail since the stream's last
snapshot; a stream's snapshot is due by `stream_snapshot_due` (tail bytes at least max(256 KiB, half the last
snapshot) or tail records at least max(200, last snapshot bytes / 8 KiB), **Proposal**) and is built, as every
workspace snapshot, only once every record up to what it covers is in the files and no own acknowledged change up to it
is missing (`snapshot_holds`). A stream's snapshot is the snapshot stream v1 with that one entry, cut and sealed as any
snapshot, sent as `TaggedSnapshotPart` frames covering the session's cursor. **Conversion**: when a whole snapshot is
due (the untagged part's tail by the rule of ADR 0037 decision 7, a removal, or a new room's first snapshot), a version 5
device uploads one tagged snapshot per stream (the list first, then every document, deleted ones too) and then an
untagged snapshot with no entry, all covering the same sequence; the relay prunes each stream's records it covers and
the untagged records. A cut midway leaves both halves, which readers import twice without harm, and the next due
snapshot converts again; a device that did not see the conversion converts again at its next due snapshot. A room made
by a version 5 device on a server of protocol 5 is tagged from its first snapshot. A session on a protocol 4
connection, the device group room, `0092` document rooms and machine rooms send no tag. A session that does not know
the room is tagged (it restarted into it, or was online while another device converted it) pushes untagged; a relay of
protocol 5 does not store an untagged `Push` of a protocol 5 connection into a tagged room and answers `Nack` reason 4
`tagged`, and the session sends it again under its stream's tag, so no document change lands in the untagged part
(stage 3). The room probe speaks protocol 5 in subset mode (`Hello{5, since_seq: u64::MAX}`): it reads the keyring and
`Welcome`, no record, and is the same cloud only when the room's genesis entry equals the one the device stores; a
relay older than 5 refuses that `Hello` before its `Challenge`, and the probe asks again in protocol 3 on a new socket
with the same genesis check. No refusal counts as the same cloud (architect review 1 of c2, must 2).
**Built, subset mode, core and editor** (plan stage 3a of c2/c3; `client/subset.rs`, `relay/room_streams.rs`
`on_fetch`, `relay/mod.rs` `admitted_frame`; editor `session/workspace_subset.rs`, wasm `wasm_workspace_subset.rs`;
tests `curvyo-sync-core/tests/sim_subset.rs`, `session/workspace_subset_tests.rs`; the browser's host side is stage
3b). A browser that does not keep a workspace connects with `Hello{5, since_seq: u64::MAX}`; the relay sees no room
cursor from it (for a relay that refuses protocol 5, see "Below protocol 5" further down). After each `Welcome` the session sends one `Fetch` (chunks of at most 256 entries) naming, with the
cursor this browser stored for each: the zero tag (the untagged part), the list's tag `tag(room, room)` (which the
relay can recognise, §6) and the tag of every document stream this browser holds, then a `Ping`; the relay therefore
learns, at every connect, how many document streams this browser holds, which ones, and how far each is. When the user
opens a document that is not held, one `Fetch` with that document's tag and its cursor (0 when not stored) and a
`Ping` go out on the open connection at the moment of the press; while offline nothing is sent and nothing is queued,
the press is not remembered. Cancel (the button, opening another document, Close workspace) sends nothing to the
relay about the stream: the session closes the connection and connects again, and its next `Fetch` simply leaves the
tag out; what arrived of it and was not handed to the host is dropped in memory. "Keep on this device" switches the
link to all mode (`Hello{5, since_seq}` with the marker's cursor, the whole room), and off back to subset mode.
In a room that was never converted the zero tag carries every record, so a subset browser receives every document's
records there and criterion 47's saving holds only in a converted room; a room only browsers write to never converts
(a subset session uploads no conversion, rule A below).
**Since c2 stage 3 leftovers** (`session/workspace_subset.rs` `workspace_keep`, test `workspace_subset_tests.rs`
`keep_brings_back_a_document_evicted_after_an_earlier_keep`, since architect review 2 of c2 also
`keep_while_a_document_is_received_brings_it_whole`): when Keep is switched on, or a kept workspace's link starts, and
the list names documents that this browser neither stores a cursor of nor, at the start of a kept workspace only, has a
file of (evicted after an earlier Keep had moved the marker's cursor past all of their records; pressed in subset mode,
a file without a stored cursor counts as missing, since an opening still receiving has its file before its catch-up
ended: `lib/subsetStart.ts` `heldForKeep`, `session/workspace_subset.rs` `not_held`), the session first reconnects in
subset mode and
its `Fetch` after the `Welcome` names, besides the streams above, each such document's tag from cursor 0; once their
catch-ups ended it reconnects in all mode (`Hello{5, since_seq}` with the lowest of the stored cursors, the fetched
streams' cursors and the marker's cursor). The relay therefore learns, at that moment, every document stream of the
workspace by its tag, as it does for any all-mode connection; records it delivers twice are imported once. **Below
protocol 5** (architect review 2 of c2, must 3; `client/subset.rs` `fallback_since`, `client/mod.rs` `connected`, test
`sim_subset_safety.rs` `a_subset_browser_falling_back_to_protocol_4_reads_the_room_from_0`): a session the host asked
for subset mode (any browser link, Keep's fetch included) whose relay refuses protocol 5 before its `Challenge` asks
again in protocol 4 and syncs the room in all mode; its `Hello{4, since_seq: 0}` reads the room from 0, never from the
cursor it was made with, until one catch-up ended in that session, and later connections name its cursor; so
documents this browser evicted come back before it may build a whole snapshot, and the relay then sees this browser's
room cursor like any all-mode device's. Keep's fetch of the missing documents ends with that catch-up
(`session/sync_events.rs`), and the link then goes over to all mode from its cursor (one reconnect,
`Hello{4, since_seq}`), so a relay upgraded later, which refuses that `Hello` of a tagged room after the `Proof`,
gets `Hello{5, since_seq}` in all mode, never a subset link (architect review 3 of c2, should 1; test
`workspace_subset_tests.rs` `keep_on_a_link_that_falls_back_ends_in_all_mode`). **A stream read again** (c1 review 3 items 1 and 3; `client/subset.rs` `refetch_stream`,
`session/workspace_stuck.rs`, tests `sim_subset.rs` `one_stream_is_read_again_by_its_own_fetch`,
`workspace_stuck_tests.rs`, `sim_subset_safety.rs` `reading_a_stream_again_reads_the_untagged_part_again`): in subset
mode a received record of a document that does not apply here (its file cannot take it, or the open document cannot
hold it) has that document's stream fetched again by one `Fetch` of its tag and of the zero tag (the untagged part,
where older records of the document may be; architect review 2 of c2, must 2), both from cursor 0, and a `Ping`, at
most once per room head; "Download again" on a row that reads "Not in sync" (after 60 s of such failures on the host's
clock) sends the same `Fetch` at once. The relay learns that this browser asked for that stream and the untagged part
again, and when; nothing else changes. In all mode (a desktop, a
kept workspace) the room is read again from its snapshot as before (`Hello` with cursor 0), since an all-mode
connection may not `Fetch`.
Safety rules (architect review 1 of c2): a subset session never uploads a conversion or a whole snapshot (refused
`NotWhole`) and never a snapshot of a stream it does not hold whole; a stream's snapshot covers that stream's own
cursor and is built only after that stream's catch-up `Pong`; the room cursor of a subset session never moves and is
never stored as the marker's `server_seq`; a stream's cursor is handed to the host only after its catch-up `Pong` and
never after a relay fault on that stream, and never past an earlier record of that stream that still waits for a key
(an own push's `Ack` behind it moves no cursor; architect review 2 of c2, should 1, `client/inbound.rs` `ack_record`);
untagged records stay the untagged part's and are written to the files of the documents they belong to, whether the
browser fetched those documents or not; an eviction drops the untagged part's stored cursor with the document
(`<id>|u`, 5.2), so the next connection reads the untagged part from 0 and an evicted document's untagged records
come back (architect review 2 of c2, must 2; `sim_subset_safety.rs` `an_evicted_document_of_an_untagged_room_comes_back`,
`an_evicted_document_of_a_half_converted_room_comes_back`). A whole snapshot (desktop, kept workspace, a session
fallen back below protocol 5) is built from every document the session lists or not at all: when a listed file cannot
be read the page sends nothing and tries again after `SNAPSHOT_RETRY_MS` (60 s; `lib/snapshotFiles.ts`,
`lib/backgroundWorkspace.ts`, `hooks/useWorkspaceWriter.ts`), so no snapshot prunes a document it left out. **Built, the browser's host side** (plan stage 3c of c2/c3; `lib/subsetStart.ts`,
`lib/backgroundWorkspace.ts`, `hooks/useSyncedWorkspaces.ts`, `hooks/useListFetch.ts`, `hooks/useCloudOpen.ts`,
`hooks/useKeepOnDevice.ts`): a browser holds a live connection only to the open workspace's room and to the rooms of
workspaces with `<id>|k`; the background link of any other workspace is closed once every edit of it went out (its
queue empty, online). A workspace whose list is not here connects at the press on its File tab row, only then, and
its `Hello` is the subset `Hello` above; the relay therefore learns when this browser first looks at a workspace. The
list's stream comes down; then the newest document's `Fetch` goes out when no document is open. A desktop keeps
connecting in all mode as before. The browser opens nothing from the relay beyond what the user pressed: checked in
the c2 try kit (`target/c2-kit/run-3.mjs`, `run-4.mjs`): after the press on a workspace of 1.7 MB about 0.2 MB came
down (the list and the newest document), and a further press on one document received that document only.
The relay counts every `Fetch` and every `BlobGet` frame as one unit of the room's record
rate; past it the connection is closed without an answer (the client reconnects with its backoff and fetches again);
the set of tags one connection fetched is capped at the room's stored streams plus 257, past which the connection is
refused `protocol`. A `Fetch` reads the room's live records in one pass. Nothing of this adds a stored record on the
server or a byte in a project or container format.

**Thumbnail blobs** (Built in plan stage 4 of c2/c3; ADR 17n3 decision 3 and notes 2026-12-22,
criteria 46, 48, 64; `curvyo-sync-core/src/thumbnail.rs`, `client/thumbnails.rs`,
`curvyo-editor-wasm/src/session/workspace_thumbnails.rs`, `frontend/src/lib/cloudThumbnails.ts`):

- *Plaintext*: `"CVTHUMB1"` (8 bytes) ‖ document id [16] ‖ png. `png` is the picture the save joined
  into the container as `thumbnail.png` (160 x 112, `lib/pageThumbnail.ts` `renderPageThumbnail`)
  byte for byte when it begins with the PNG signature and is at most 16,384 bytes
  (`THUMBNAIL_BLOB_MAX`); else that picture drawn by the page at 80 x 56 and encoded as PNG
  (`shrinkThumbnail`, a 2D canvas) when that fits; else there is no blob
  (`blobThumbnail`). Nothing else of the document is in it.
- *Seal*: an E1 envelope of kind 2 (asset), unsigned, under the workspace room's current epoch key,
  header document id = the room id, sender peer 0, nonce from the session's nonce stream (K5); not
  padded, so its length is the PNG's plus 24 (magic and id) plus 79 (header, nonce, tag) bytes.
- *Put*: `BlobPut{client_id, tag, envelope}` with `tag = thumbnail_tag(room, document)` (the stream
  `"thumb"` ‖ document id above). It is made only where the editor writes the open document's file:
  a Save (`App.tsx` `savedRef`), on the desktop and in the browser; a background writer never makes
  one. It waits beside the outbox, at most one per document (a newer one replaces a waiting one),
  never counts as an unsent edit, and goes out only on a protocol 5 connection to a room the
  session knows to be tagged (a blob makes a room tagged, which must not happen ahead of the
  conversion; until then it waits and is lost with the session, the next save sends it). It goes
  out before every push of the same flush, so before the list push that writes `thumb`, and again
  after each reconnect until the relay's `BlobStored`; a `Nack` (for example `full`) drops it
  without a notice and holds nothing else back.
- *Fetch*: only a browser asks (a desktop shows the picture in each file). On every pump of a
  workspace link whose list changed since its last look, the session asks for every listed
  document whose `thumb` differs from the hash of the picture this browser holds (`<id>|t|<doc>`,
  5.2), that it has not asked for or found unusable under that `thumb` on this link: `BlobGet` in
  ascending tag order, at most 64 tags per frame (`BLOB_GET_MAX`), independent of the rows shown
  (Frage 1hhm B). A lost connection drops the open questions; they are asked again online.
- *Check*: a picture is kept and shown only when the envelope opens under a held epoch key as an
  asset of this room, its plaintext begins with the magic and the asked document id, the rest
  begins with the PNG signature and is at most 16,384 bytes, and the first 16 bytes of its SHA-256
  equal the list's `thumb`; anything else (no blob, another document's, a changed ciphertext, a
  wrong hash) is the placeholder, with no notice, and is not asked again on that link. A held
  picture stays shown while a newer one is asked for, and goes when that one fails.
- Tests: `curvyo-sync-core/tests/sim_thumbnails.rs` (outbox order, tag order and the 64 limit, the
  planted blobs, no PNG signature, marker or magic on the wire), `thumbnail.rs` unit tests,
  `workspace_thumbnails.rs` and `workspace_thumbnails_tests.rs` (editor).

Stream tag = first 16 bytes of SHA-256(`"curvyo-stream-tag-v1"` ‖ room id [16] ‖ stream), `stream` = document
id [16], workspace id [16] (the list) or `"thumb"` ‖ document id (21 bytes, a thumbnail blob) (function Built,
C5). The thumbnail blobs are described under "Thumbnail blobs" above. The device group, `0092` and machine
rooms stay untagged.

Built (PR b2a, sync-core commit; ADR zway note 2026-12-14; protocol stays 4; `curvyo-sync-core/src/frame/`):
client `Ticket` tag `0x12`, body `ticket [32]`, only as a connection's first frame (anywhere else
`Refused{protocol}`); client `Link` tag `0x13`, body `kind u8` (1 device group, 2 room) then `signature [64]`;
relay `LinkDone` tag `0x92`, body `outcome u8` (1 `done`, 2 `linked-room`, 3 `linked-account`, 4 `store`; never
fatal, the connection stays); relay `Grace` tag `0x93`, body `end u64` little-endian Unix seconds (the first
second without the grace; sent right after `Welcome`, before `Usage`, to a protocol 4 connection admitted
without an owner while the grace runs, and again when the end changes); refusal reasons 13 `login-required` and
14 `account-disabled` (a connection of protocol 1 to 3 is told `protocol`, 5, instead). Any other `kind` or
`outcome` byte is malformed. The signed message of `Link` is
`"curvyo-link-v1" ‖ room [16] ‖ account [16] ‖ kind u8 ‖ nonce [32]` (79 bytes), `kind` the same byte as in the
frame, `nonce` the `Challenge` nonce of the connection the `Link` is sent on, `account` the account of that
connection's ticket; it is obeyed only from a connection that presented a ticket whose identity is a current
admin of the room, else `Refused{forbidden}`. Golden
`curvyo-sync-core/tests/fixtures/frames_v4_accounts.bin`: length-prefixed (u32 little-endian) `Ticket`
(bytes `0x00..0x1f`), `Link{group}`, `Link{room}` (signature bytes `0x40..0x7f`), `LinkDone` 1 to 4,
`Grace{1_768_262_400}`, `Refused{login-required}`, `Refused{account-disabled}`.
Built (PR b2a, sync-core commit; Frage n3zg answered A): client `DeviceGroup` tag `0x14`, body `room [16]` (the
sender's device group room; only as a connection's first frame, only followed by `Hello`, never together with `Ticket`, else
`Refused{protocol}`; appended at the end of the golden). Not signed: it is read only after the `Proof` of the
`Hello` identity verifies, and it gives an owner only when that room has a `group` link and its keyring lists
the identity as a current member, so a forged or altered `DeviceGroup` can only cost the sender its owner. The
owner is re-derived when that room's keyring or link or the gate changes. `Grace{end: 0}` tells a connection
that gained an owner during the grace that no grace applies to it; a connection whose owner is an account that
is not enabled is refused `account-disabled` (replaces the keyring identity rule of the ADR zway note). Built in the
b2b UX fixes (no protocol change, no new frame): while an account's **deletion** runs (`status` `deleting`; the gate
lists it in `Gate.deleting`, which is also not in `enabled`), a room **linked to it**, and so its device group, is refused
`Refused{deleted}` (reason 12) at the `Proof`, for the connections that are open when the gate changes, and for a
reconnect, instead of `account-disabled`; a connection of such an account's device to a **room not linked to it**
(its group named, the room not its own) is still `account-disabled`, because that room is not going away (so is a connection of such an account's device between its ticket and its `Proof`; it hears `deleted` at its next ask).
Built (PR b2a, UI commit; `frontend/src/lib/syncTransport.ts`, `relayCredential.ts`, `relayCredentialState.ts`,
`curvyo-editor-wasm/src/cloud_access.rs`): every relay connection of every device, in the browser and in the desktop
app and in every login mode, presents itself before its `Hello`: a browser with a session sends the `Ticket` of a
`POST /api/ticket` made for that socket, any other device sends `DeviceGroup{room}` with its own device group room
(the group's own connection names itself, a workspace room's connection names the group), and a device in no
group sends neither. The socket opens only after the ticket request answered (a 503 or no answer is a failed
attempt, tried again with the session's backoff; a 401 connects without a ticket and the page reads who is signed
in again); a ticket is held in the page for that one request, in the wasm session until its connection's first frame,
and is never written to a log, a file, storage or a URL. Pairing connections send neither (pairing needs no
login). The relay therefore learns from every room connection which device group the device names: that
association is no new fact, since the device's identity is in both rooms' public keyrings.

Protocol 4 `Welcome` owner tail (tag `0x82`, ADR m3wr decision 3, fixed 2026-12-09): **not built**, replaced by the
protocol 6 frame `Owner` (above; §11 item 11); the relay `Welcome` stays 24 bytes in every protocol. The struck layout:

| Offset | Field | Size | Meaning |
|---|---|---|---|
| 0 | head_seq | u64 | as protocol 3 |
| 8 | snapshot_seq | u64 | as protocol 3 |
| 16 | connection | u64 | as protocol 3 |
| 24 | owner_len | u8 | 0 when the room is not linked to an account or login is `"off"` |
| 25 | owner | [owner_len] | the linked account's display name, UTF-8, at most 255 bytes (ADR k68q decision 4); invalid UTF-8 or trailing bytes are malformed |

A protocol 3 connection receives the 24-byte `Welcome` unchanged. Every admitted member of a linked
room receives `owner` (§6).

Built (PR b4a, sync-core; ADR zway decision 5, architect reconciliation 2026-12-15; protocol stays 4;
`curvyo-sync-core/src/frame/codec_client.rs` tag `BACKUP_LINK`, golden `frames_v4_backup_link.bin`):
client `BackupLink` tag `0x15`, body `signature [64]`, sent on a backup connection that began with `Ticket`
and `BackupBegin{id}` and was answered by `Challenge{nonce}`, in place of `BackupPut` and `BackupDelete`. The
signature is Ed25519 of the record's write key over the 85 bytes `"curvyo-backup-link-v1" ‖ account [16] ‖ id
[16] ‖ nonce [32]`, `account` being the owner of the connection's ticket (`curvyo-crypto-core/src/backup.rs`
`link_message`), verified against the write key the relay pinned at the record's first put. Answers:
`BackupDone`; `Refused{login-required}` for a connection without an owner; `Refused{unknown}` for an id
without a record; `Refused{forbidden}` for a signature that does not verify; `Refused{too-large}` for a
65th record of one account (`BACKUPS_PER_ACCOUNT_MAX`). A put never links; a delete drops the link with the
record; a `BackupLink` of another account moves the link to that account. The record's bytes are never
touched by a link.

### E5 Pairing messages v1 (Built; ADR 0040 decision 4; `pair_channel.rs`)

Each `version u8 (1) ‖ kind u8 ‖ body`, inside `PairMsg`:

| Kind | Name | Body |
|---|---|---|
| 1 | Share | CPace share `Y` [32] |
| 2 | Confirm | confirmation tag [32] ‖ sealed hello |
| 3 | Welcome | sealed group room id (opener only) |

Sealed bodies: C1 under the sender's seal key (K10), nonce = `kind u8 ‖ sender role u8 ‖ 22 zero
bytes` (role 1 opener, 2 joiner; each kind is sealed at most once per sender per pairing, and the
keys are fresh per pairing), associated data = `1 ‖ kind ‖ "curvyo-pair-v1" ‖ sid [16] ‖ sender
role`. Hello plaintext = `identity [64] ‖ label length u8 ‖ label (UTF-8, 1 to 255 bytes) ‖
signature [64]` over `"curvyo-pair-v1" ‖ " sig" ‖ sender role ‖ sid [16] ‖ transcript ‖ identity
[64] ‖ label`. CPace inputs: PRS = K9 secret (4 bytes big-endian), CI = `lv_cat("curvyo-pair-v1",
server URL text)`, sid = K13; transcript = `lv_cat(Y_joiner, "") ‖ lv_cat(Y_opener, "")`. Check
words: HKDF-SHA-256(IKM `words_key`, no salt, info `"curvyo-pair-v1" ‖ " words" ‖ transcript ‖
joiner identity [64] ‖ opener identity [64]`, 6 bytes) read as the low 48 bits of a big-endian
`u64`; word *p* (0 to 3) = bits `(value >> (37 − 11p)) & 0x7ff`, an index into the 2,048-word
BIP-39 English list (`curvyo-sync-core/data/bip39-english.txt`). The server URL text is part of
CI, so two devices that name one server by two different URLs cannot pair.

**Enrolment of a connector (Built in stage d2c; yccg-cloud adrs.md §d.2.4; `PairStart::in_context`,
`confirm_message_with`, `machine_welcome_message`, `open_machine_welcome`).** The same three
messages with the label `"curvyo-enrol-machine-v1"` in place of `"curvyo-pair-v1"` everywhere
above (CI, every HKDF info, every associated data, the signature message). The connector is the
**opener** (it opens the relay slot and shows the code), the owner's app the joiner. In an
enrolment both hellos carry one more field after the label: `flag u8` (`0` none, `1` followed by
`lan_spki_sha256 [32]`, the SHA-256 of the connector's LAN TLS SubjectPublicKeyInfo, which the
connector sends and the app stores in the machine record); the signature covers it: the message is
`label ‖ " sig" ‖ sender role ‖ sid ‖ transcript ‖ identity [64] ‖ label text ‖ flag ‖ [hash]`.
Another flag, a missing hash after `1`, or trailing bytes fail the hello. The Welcome of an
enrolment is the **joiner's** (kind 3, nonce `3 ‖ 2 ‖ 22 zero bytes`, sealed with
`seal_joiner`), and its plaintext is exactly 48 bytes: machine room id [16] ‖ SHA-256 of the
room's E3 genesis entry [32]; the opener opens only this form, the joiner never opens one. A
device pairing's welcome (`welcome_message`) is refused in an enrolment and the machine welcome in
a device pairing (`Malformed`). After the Welcome the opener sends `PairClose{Done}`. Goldens:
`curvyo-crypto-core/tests/fixtures/enrol_confirm_connector_v1.bin`,
`enrol_machine_welcome_v1.bin`. Five wrong codes lock the slot as for a device pairing.

### E6 Backup record v1 and backup writes (Built; ADR 0040 decision 13; `backup.rs`)

Record: `version u8 (1) ‖ nonce [24] ‖ C1(key = K11 wrap, associated data = "curvyo-backup-v1" ‖
0x01 ‖ record id [16], plaintext)`. Plaintext: `identity entropy [64] ‖ group room [16] ‖ server
length u16 ‖ server URL (at most 1,024 bytes) ‖ label length u16 ‖ device name (at most 256
bytes)`. Nonce: 24 random bytes (`keyBackup.ts` `sealNonce`). Write message signed by the write
key: `"curvyo-backup-write-v1" ‖ op u8 (1 put, 2 delete) ‖ id [16] ‖ challenge nonce [32] ‖
SHA-512(record)` (empty record for delete). The relay keeps at most 4,096 bytes per record
(`BACKUP_RECORD_MAX`).

Built in PR b4a: a recovery code's record is the same record: keys of the K11 shape (wrap, id, write) come
from the code (P1),
the plaintext holds the recovery identity's entropy and the label `Recovery code`, and a restore refuses a
record whose identity is not the one the code derives (constant-time comparison, `RecoveryCodeKeys::check`).
The nonce of a recovery record is 24 fresh bytes (`WasmRecoveryMake.record_put`, `crypto.getRandomValues`).
The devices list (sealed in the group room, so the server never sees it; **cleartext at rest** on every device of
the group: `devices/devices.loro` in the desktop's data directory, 5.3, and IndexedDB `curvyo-workspaces` `group`
in a browser, 5.2) keeps for the recovery member the optional entry fields `recovery` (true), `made`, `used` (Unix seconds), `used_for` (64 hex, the member id of the
device the last restore added), `backup_id` (32 hex) and `backup_write` (128 hex, the write entropy), so any
device of the group can link or delete the record without the code. So the record's write key lies in clear
in each device's data directory and in every backup of it: whoever reads that directory can delete, replace or
move the listing of the recovery record, never read it (§8). `devices_list_v1_recovery` is the golden file and
the list's `DEVICES_LIST_FORMAT_VERSION` stays 1 (readers ignore unknown fields).

**Machine rooms in the devices list and the machine record v1** (Built in stage d2c as data formats
and the reconcile rule; the apps write them from stage d3; yccg-cloud adrs.md §d.2.4 step 4, §d.2.6,
§d.7 A1). The devices list gains the map `machines` (`curvyo-document-core/src/devices_list_machines.rs`):
key the machine room id (32 lower-case hex), value one register `{label: text, profiles: [text],
genesis: text}`, the connector's name, the ids of the machine profiles bound to it and the SHA-256 entry
hash (E3) of the machine room's genesis entry as 64 lower-case hex (the room's **pin**, review M1 of
2026-12-24, an additive key like `profiles`); a profile listed twice is bound to the first entry by room
id; an entry without a text label is skipped; a `genesis` that is not 64 hex reads as absent, and an app
opens no channel to such an entry (below); a rebinding keeps the pin it read, and `set_machine` never
replaces the pin of an existing entry. Golden `curvyo-document-core/tests/fixtures/devices_list_machines.bin`.
**(Built 2026-12-24; yccg-cloud adrs.md §d.7 A1 note 2026-12-24 "carried heads".)** The devices list also gains the map
`machine_heads` (`curvyo-document-core/src/devices_list_machines.rs`): key `<room>:<member>`, the
machine room id as 32 lower-case hex, a colon and the writing device's group member id as 64
lower-case hex; value one register `{heads: [text]}`, the SHA-256 entry hashes (E3) of the machine
room's member list this device accepted last, 64 lower-case hex each, ascending, no duplicates, at
least one. Only the device named in the key writes its slot; a reader takes the union of every slot
of the room (an element that is not 64 hex is dropped); `remove_machine` deletes the room's slots
with its entry, and `remove_device` deletes the removed device's slots (`*:<member>`) in every room. A map of its own, not a field of the `machines` register, so a device on an older
build, which rewrites that register whole, never drops or rolls back carried heads. Golden
`curvyo-document-core/tests/fixtures/devices_list_machine_heads.bin` (two slots of a room, a slot of
another room, a bad element; the older `devices_list_machines.bin` still reads), test
`machine_heads_union_round_trips`. No key, no secret: integrity
data; the hashes name keyring entries the relay stores anyway (E7). The server sees one more sealed
devices-list record in the group room each time a device's slot changes (a verified channel or a
confirmed switch-over with new heads), by its size and time only. A build before this change ignores
the map, carries and reads no slot, and keeps only its own check in the page's localStorage
(`curvyo.machineRoomHeads`; that build was never released). Sealed in the group room like the rest
of the list, **cleartext at rest** on every device of the group; `DEVICES_LIST_FORMAT_VERSION` stays 1. The
**machine record v1** (`curvyo-sync-core/src/machine_record.rs`, golden
`curvyo-sync-core/tests/fixtures/machine_record_v1.bin`) is the plaintext of the one record an enrolling
app seals (E1) into the machine room: `"CMR" ‖ 0x01 ‖ name len u16 big-endian ‖ UTF-8 name (1 to 255
bytes) ‖ connector identity [64] ‖ 0x00 | 0x01 ‖ SHA-256 of the connector's TLS SPKI [32] ‖ workspace
count u16 ‖ workspace ids [16 each]`; any other version, a cut record or trailing bytes are refused. The
server sees a sealed record of its size. The connector reads no records. `reconcile` treats each
`machines` room like a switched-on workspace (`WorkspaceInput.machine`), adds each group device with its
own group role (a group admin is the machine's owner, criterion 73), removes a device the group removed
(criterion 74) and never removes a member outside the group (the connector).

**The apps' side of a machine room (Built in stage d3; yccg-cloud adrs.md §d.2.4, §d.2.5, §d.2.12,
§d.7 A1, P1; `curvyo-editor-wasm/src/machine_enrol.rs`, `machine_room/`, `wasm_machine_channel.rs`,
`frontend/src/lib/cloudChannel.ts`, `connectorTransport.ts`, `cloudConnectors.ts`).**
- **Enrolment, the joiner.** `PairJoiner::machine` with the code the connector shows, the device's
  group identity (K1) and 32 bytes from `crypto.getRandomValues`. Pair takes 104 more bytes from
  `crypto.getRandomValues`, split as machine room id [16] ‖ epoch 0 key [32] ‖ the device's wrap
  of that key [32] ‖ the record's nonce [24] (`FoundingEntropy`). The app writes the genesis (E3)
  with itself as the one Admin and its epoch 0 wrap, then `AddMember` of the connector's identity
  as a Member **without** a wrap, and seals the machine record v1 (above) as an asset record (E1)
  under the epoch 0 key, signed by its identity, `client_id` 1. The joiner's welcome (48 bytes,
  E5 enrolment) is sent only after the relay acknowledged that record (`Ack{client_id: 1}`,
  `RoomEvent::RecordStored`), so a connector never enters a room without its record. A cancelled
  enrolment or one whose slot expired sends no welcome (`machine_enrol_tests.rs`). Then the app
  writes the devices list entry `machines[<room hex>] = {label: <the connector's name from its
  hello>, profiles: [], genesis: <64 hex of the genesis it wrote>}` (`WasmMachineEnrol::genesis_hex`);
  that is all an enrolment stores on a device. The epoch key lives in
  wasm memory only and is unwrapped again from the keyring at every session.
- **Every later session.** `MachineRoom::start` sends `Hello{protocol 6}` with the device's group
  identity, answers the challenge (C3 signature of `"curvyo-relay-v1"` ‖ room ‖ nonce), replays
  the served keyring (`Keyring::replay`, refused entries dropped), unwraps the epoch keys its
  wraps give, and reads the machine record only from an asset record **signed by an Admin** of the
  replayed keyring; a member-signed record is ignored (test `d3_71_a_record_signed_by_a_member`).
  The record names the connector's identity; a channel opens only to that identity and only
  while it is a member of the replayed keyring (else the row reads "Enrolled elsewhere").
- **The account link of a later session** (UX review S1, 2026-12-24; Frage 7zr0: B (customer,
  2026-12-24); `frontend/src/lib/cloudChannel.ts`, `machineOwnerFlag.ts`, `machine_room/link.rs`).
  Only a device that already knows itself as an owner (admin) of the room sends its login ticket,
  as the first frame of the first connection of each channel that dials with that knowledge (the
  page waits at most 3 s for the ticket; later the connection goes without it). A member never
  sends a ticket and never asks for one (no `POST /api/ticket`), so the cloud learns nothing about
  which account a member uses; a device that does not yet know its role (a fresh browser) dials
  without a ticket too. The knowledge is one flag per cloud server and room in the browser's
  localStorage (§5.2), set only when a verified channel's keyring (replay anchored at the pinned
  genesis and the accepted heads, the connector in the room) shows this device as an admin and
  cleared when a later verified channel's keyring shows it as no longer an admin; unverified cloud
  data never sets it. A wrong flag (edited by hand or stale after a removal) can only make a dial
  send a ticket: the machine room still sends `Link{machine}` only once the keyring served after
  the `Welcome` shows this device as an admin, and the relay accepts it only on a ticketed
  connection of the signed-in account. The connection with a ticket acts for that account, so the
  cloud learns which account an owner device uses for the room, which the `Link` states anyway.
  Accepted cost: an owner in a fresh browser (no flag yet) links a room enrolled before the
  account link only on its second connection of the room (a reconnect in the same session, or the
  next session; no extra connection is made for it). The ticket is not retried: when
  the cloud refuses the ticketed connection (the relay refuses the whole connection for a `Link` it
  does not accept, and for a connection whose account is disabled, also mid-session and while a
  job runs), the app dials once more without the ticket; if the channel was ready it shows as lost
  for that moment, opens again on that connection without a user action, and the job is never
  ended or paused by it (Stop and Pause work again as soon as the channel is back).
- **The member list's anchor** (review M1, 2026-12-24; `machine_room/mod.rs` `RoomPin`,
  `record.rs` `is_foreign_root`). `MachineRoom::start` takes the room's pin: the `genesis` of the
  devices-list entry (the devices list is sealed in the group room, whose own keyring the device
  stores, so the cloud can neither read nor swap it) and the heads this device accepted last. A
  genesis entry served with another hash is dropped before the replay, so the only root is the
  pinned one (a lower-hash forged root, its `AddMember`s and a record its admin signed are never
  read); a member list that does not hold every stored head (`Keyring::is_accepted`) is a rollback.
  Either way, and for an entry without a pin, the app reads no record, says "could not be verified"
  at the first record (`ChannelEnded{not-verified}`), and `open_channel` sends nothing (no
  `ChannelOpen`, no job byte). Tests `m1_a_forged_lower_hash_root_with_a_foreign_connector_opens_no_channel`,
  `m1_a_member_list_from_before_the_rotation_is_refused`, `m1_an_entry_without_a_pin_opens_no_channel`
  (`curvyo-editor-wasm/src/machine_room_pin_tests.rs`). **Entries without a pin are refused, not
  adopted** (the stricter choice): every enrolment writes the pin and the `machines` map is new with
  slice d, so no enrolled connector lacks one; such an entry is removed and enrolled again. When a
  channel verifies, the app hands the heads of the member list **as the relay served it** (the relay
  never serves a device its own writes, so none of them count) to the page (`RoomEvent::Heads`, JSON
  `{kind: "heads"}`), which writes them into this device's own slot of the devices list's `machine_heads` (above; glue
  `set_machine_heads`, nothing is written when the slot already holds the same set; the page removes the
  old localStorage key `curvyo.machineRoomHeads` at start and neither reads nor writes it any more), and
  every session's pin is the entry's `genesis` with the **union of the heads in every group device's
  slot** for the room, so each group device starts from the newest heads any of them accepted and wrote
  (`machines_json` carries them as `heads`, `frontend/src/lib/machinePins.ts`). The device that runs the switch-over of a rotated
  connector (`move_connector`) sends its `AddMember`, its `RemoveMember` and last the record push
  (`client_id` 2); the relay answers a connection's frames in order, so at that push's `Ack` it holds
  both entries, and the app hands the heads of its full replay, own entries included, and counts its
  own two entries as served from then on, so a reopen of the channel in the same session hands the
  same heads (a `Nack` stores no heads; a keepalive `Pong` in flight is not used; architect review 2
  M1, 2026-12-24, tests `m1_the_rotating_device_keeps_the_post_rotation_heads_and_refuses_the_old_list`,
  `m1_a_reopen_after_the_rotation_emits_the_post_rotation_heads`,
  `m1_a_keepalive_pong_between_the_move_and_the_ack_stores_no_heads`).
  Heads are compared by reachability: `Keyring::replay` accepts an entry only when every parent is
  accepted and its authorisation holds over its own ancestors, so acceptance never shrinks as entries
  are added, and a replay that accepts a carried head holds that exact signed entry (by its SHA-256) and
  its ancestry back to the pinned genesis; neither chain length nor the relay's `seq` is used. `Heads`
  comes only from an anchored replay, so a slot only moves forward; two devices never write one slot, so
  concurrent writes merge without conflict. A served list that does not accept every carried head is
  refused as above (no record, "could not be verified", no `ChannelOpen`, no `Heads` event), and no slot
  moves back; a cloud restored from an older backup therefore leaves the room unverifiable for every
  group device (the connector refuses it too, `Rollback`), and the way out is Remove and enrol again.
  Neither a failed write of a slot nor "could not be verified" touches a channel that is already open:
  the check is made when a record is read and when a channel is opened (`open_channel`), a channel exists
  only on an anchored list, which stays anchored as entries are added (acceptance never shrinks), and the
  page's write sits in a `try` whose failure the channel never sees (`cloudChannel.ts` too catches a
  throwing heads callback), so a running job's channel keeps going; a changed pin (another device's slot
  arriving) is read at the next dial only. Residual: the floor is the heads in this
  device's copy of the devices list, so heads another group device accepted but has not synced yet, or
  group-room records the cloud withholds from this device (a new device above all), are not checked;
  before its copy holds any slot of the room, the device checks only the pinned genesis until its first
  verified channel (§9). Tests `m1_carried_heads_refuse_an_older_list_on_a_new_device`,
  `m1_the_rotating_device_carries_the_post_rotation_heads_after_a_reopen`, `machine_heads_union_round_trips`
  and, in the frontend, `m1 a heads event writes the slot once and the next dial passes the union`,
  `m1 a failed heads write never ends or pauses a ready channel`.
- **The channel.** Noise `KK` (C15) as initiator, static keys from the replayed keyring (the
  connector's participant identity, which must equal the record's identity byte for byte, else "Not
  verified" before anything is sent: review S1, test
  `s1_a_record_whose_connector_key_differs_from_the_member_list_opens_no_channel`), the
  prologue's room id the record's room and its relay text the normalized address the app dials
  (`normalize_server_address`, as the connector stored at enrolment), 32 fresh bytes from
  `crypto.getRandomValues` per channel. The first transport message is the inner `Hello` with
  `client_name` (the device's own name in the devices list, criterion 93: it travels only inside
  the channel), the device's keyring heads (hex) and the app version; the server sees none of it.
  On the connector's `Error{code: KeyringBehind}` the app sends `KeyringEntries` with the entries
  it holds (signed E3 entries; the connector verifies them itself). Stop and Pause go as priority
  messages. A failed handshake, tag, replay, reorder or drop ends the channel ("Not verified"); the
  page does not open it again by itself for 60 s (Proposal D10). Nothing of the channel is stored.
- **What travels where.** Through the cloud the app carries only `SubmitJob` with its `JobChunk`s
  (the job text, its name, dialect, mode), `Status`, `Stop`, `Pause`, the job list and its moves;
  every other command is refused in the page before anything is sent ("Use the local network for
  this", adrs.md §d.2.12). A browser always uses the cloud. The desktop app uses the LAN when the
  profile's LAN pairing names the same connector and its test answers within 2 s: the pairing's
  fingerprint (the first 16 bytes of the pinned SPKI hash) must begin the record's
  `lan_spki_sha256` (`sameConnector`). That comparison chooses only the path; the LAN path still
  checks its full pin (K18) and the cloud path the Noise handshake **(Proposal)**.
- **The admin view** shows a connector's room with "online since <UTC minute>" or "offline" from
  the relay's `Serving` time (criterion 87); no other room gets the cell.
- **Rotate credentials from the app** (Built in stage d3; criterion 80, ux-notes 22.9). On the
  desktop with a LAN path the app's `connector_rotate` command (`curvyo-app/src/connector_rotate.rs`)
  opens the profile's pinned TLS link (K18) with its token, sends `Rotate`, and on `Rotated` writes
  the new pairing record (the new token and the new SPKI pin) over the old one in the key store
  (E8, the same record and protection as Pair); the webview gets only the new fingerprint and the
  names that must pair again, never the token. Through the cloud the request goes inside the Noise
  channel and gives no token (above). **The switch-over is the owner app's:** at the next channel's
  `Welcome.cloud.rotation_next` (the next identity's 64 public bytes) an app whose replayed keyring
  makes it an Admin (`MachineRoom::move_connector`, `machine_room/rotation.rs`) writes, on its
  heads, `AddMember{next identity, Member, no wrap}` (E3), then a new machine record v1 naming the
  next identity and the `lan_spki_sha256` the welcome names, sealed under the latest epoch key with
  a 24-byte nonce from `crypto.getRandomValues` (`client_id` 2), then `RemoveMember{old}`. A
  Member's app writes nothing (test `d3_80_the_owner_moves_the_room...`). Nothing new is stored on
  the device.
- **The log heads seen** (Built in stage d3; criterion 81, ux-notes 22.10). An owner's app reads
  `Welcome.log_heads` (`{admin, jobs}`, each `{n, hash}` of the chained log, §5.4) at every
  channel, and keeps the heads it accepted per machine room in localStorage
  `curvyo.connector-log-heads` (`{<room hex>: {heads, at}}`, `at` in Unix seconds;
  `frontend/src/lib/connectorLogHeads.ts`) **(Proposal)**. When the heads differ it asks
  `GetLogSince{log, n}` inside the channel (paged, at most 50 pages) and checks the lines with
  `log_chain::continues` (wasm `connector_log_continues`: each line's `prev` is the SHA-256 of the
  line before, starting at the seen head, ending at the welcome's head). Lines that continue are
  accepted silently; lines that do not, or a head at or below the seen `n` with another hash, show
  the warning until OK, which stores the new heads. Members never check. The log lines live in
  memory only.
- **Cloud-bound machines in the page** (Built in stage d3). A machine bound to a connector by the
  Connector pick has no address; the session reads it as `cloud:<room hex>` (`Session::set_cloud_bound`,
  the binding map passed in from the devices list, memory only), so its Send button and footer use
  the cloud transport. A start held by `KeyringBehind` is sent once more 1 s after the entries;
  a second refusal ends the start with "This machine waits for your latest change." A connector
  whose version is below `CONNECTOR_MIN_VERSION` takes no job and no start from the page (Stop,
  Pause and status still go). Nothing new is stored.

### E7 Server files (Built; ADR 0031 decision 11, ADR rz9m decision 1 and note 2026-12-22, ADR 1zr0 decision 7; `curvyo-sync-server/src/store.rs`, `room_files.rs`, `snapshot_file.rs`, `stream_files.rs`, `log_compaction.rs`, `backup_file.rs`)

The bytes on disk are unchanged by slice a's index (ADR 1zr0 decision 6, Built in PR a1): the
relay keeps per room the keyring, the head numbers and an index of `(seq, kind, tag, length)` per
live record and snapshot part, in memory only (the tag is zero for untagged records; since data format 4 a tagged record's tag); the server's store keeps each
envelope's byte offset (`room_files.rs` `RoomFiles`) and reads the envelope from the file for a
catch-up. A write goes to the file first and then to these places; after any failed room write
the room is read back from its files without writing (`room_scan.rs` `read_room`) and both the
places and the relay's room are rebuilt from what is on disk, whichever step failed (a rename
that happened before a failed directory sync included). An append starts at the last good length
and cuts off what a failed write left; a file shorter than that length is refused, never
extended.

| File | Layout |
|---|---|
| `<room hex>/keyring.log` | E3 `keyring.log` |
| `<room hex>/log` | records, each `seq u64 ‖ kind u8 ‖ length u32 ‖ envelope` for kinds 0 (update) and 1 (asset), untagged; since data format 4 also `seq u64 ‖ kind u8 ‖ length u32 ‖ tag [16] ‖ envelope` for kinds 2 (tagged update) and 3 (tagged asset); any other kind is damage; appended and `fsync`ed before the acknowledgement. A record its own stream's snapshot covers is dead: it leaves the index at once; it leaves the file when every dead record lies before the first live one (the file is rewritten from the first live record, as before format 4 and always so in an untagged room) or, else, when the dead records are more than half of the file's bytes (the live records are copied to `log.tmp`, `fsync`, rename, directory `fsync`, the index read back from the new file; `log_compaction.rs`); a crash leaves the old or the new file, and the startup scan removes `log.tmp` and skips dead records |
| `<room hex>/snapshot` | version 2: `"CVYSNAP2" ‖ covers_seq u64 ‖ count u32 ‖ (length u32 ‖ envelope)*`; version 1 (read only): `covers_seq u64 ‖ envelope`; replaced by temp file and rename |
| `<room hex>/snapshot.part/<index, 8 decimal digits>` | one staged envelope per file; removed by the startup scan |
| `<room hex>/snapshots/<tag hex>` (data format 4) | one tagged stream's snapshot, layout of `snapshot` version 2; replaced by temp file and rename; created with the directory at the stream's first snapshot; a leftover `.tmp` is removed by the startup scan (`stream_files.rs`) |
| `<room hex>/staged/<tag hex>/<index, 8 decimal digits>` (data format 4) | one staged envelope of a tagged stream's snapshot per file; the whole `staged/` is removed by the startup scan |
| `<room hex>/blobs/<tag hex>` (data format 4) | the blob's envelope as sent (E1, asset kind); replaced by temp file, `fsync`, rename, directory `fsync`; a leftover `.tmp` is removed by the startup scan |
| `backups/<id hex>` | `version u8 (1) ‖ write key [32] ‖ record (E6)`; replaced by temp file and rename |
| `.healthz` | probe file written and removed by each readiness check |
| `curvyo-data.toml` | `format = <n>` and a newline (TOML), `n` = `DATA_FORMAT` (3 since PR b1 task B1.0, 4 since plan stage 1 of c2/c3, 5 since stage d2a task D2a.4); written at the first start when absent (rooms or `backups/` present: "opened as is", only the marker and `lock` written; otherwise "new"); marked 1 to 4: migrated to 5, only the marker rewritten (§5.1); a larger `n` is refused before anything is written, the lock file included, and before the server listens; a leftover `curvyo-data.toml.tmp` is removed (ADR rz9m decision 1; `data_dir.rs`, Built in PR a1) |
| `lock` | empty; an exclusive advisory lock (`File::try_lock`, `flock` on Linux) held while the server runs; a second process on the directory is refused (ADR 1zr0 decision 7; `data_dir.rs`, Built in PR a1) |
| `accounts/accounts.json` | JSON, `format` 1: instance settings (quotas, `login`, `create_on_first_login`) and the accounts (id, provider, issuer, subject, display name, created, last sign-in); exact layout, modes and goldens in §5.1 |
| `accounts/sessions.json` | JSON, `format` 1: `hash` (SHA-256 of the session token, 64 hex), `account`, `kind`, `created`, `last_use` (Unix seconds rounded down to the hour), `admin_until`; §5.1 |
| `accounts/audit.log` | UTF-8 lines `<time> event=<word>` with fixed keys, appended and `sync_data`ed before the change they record; §5.1 |

### E8 Desktop key file (Built; ADR 0031 decision 12; `curvyo-storage-io/src/credentials.rs`)

`"CVYKEYS1" ‖ format u8 (1) ‖ Argon2 version u32 (0x13) ‖ m_cost u32 ‖ t_cost u32 ‖ p_cost u32 ‖
salt [16] ‖ nonce [24] ‖ ciphertext ‖ tag [16]`. Key = K4; nonce = 24 random bytes per write;
associated data = the 41 header bytes before the nonce. Plaintext: `count u32 ‖ (name length u16
‖ name ‖ value length u32 ‖ value)*`.

### E9 Browser key record (Built; ADR 0040 decision 9; `deviceKeyStore.ts`)

IndexedDB object `{format_version: 1, name, iv: 12 bytes, ciphertext}`; C12 under K3, associated
data = UTF-8 `name`. A record that does not open is reported as unreadable and never overwritten.

Built in PR b4a: the record `backup-keys` holds 80 bytes, the passkey backup's record id `[16]` then its
write entropy `[64]` (`frontend/src/lib/backupLinks.ts`, `key_backup_writer_bytes`). It lets the browser link,
replace or delete that record without asking the passkey and never read it (the wrap key stays derived from
the passkey's PRF output, which this browser does not keep). It sits sealed beside `identity` under K3, so
whoever can read it already holds the identity record. It is removed with the backup mark (Remove backup, Leave
my devices, a removed device) and is written again at the next Back up or passkey restore.

### E10 Connector records (Built; ADR 0035, ADR 0071)

- App credential store `connector/<profile id>`: JSON `{"format": 1, "spki_sha256": "<64 hex>",
  "token": "<64 hex>", "connector_name": "..."}` (`curvyo-connector-io/src/record.rs`).
- Connector `clients.json` (Built in slice d1): format 3; per client `name`, `role` (`owner` or
  `member`), `token_sha256` (64 hex), `paired_at` and `issued` (RFC 3339 UTC, the pairing and the
  current token's making), and only when set `next_sha256` (64 hex) and `next_issued` (the
  waiting successor of K17), `member` (a device-group member id, slice d2c; absent on the local
  network) and `hook` (the input hook's id). Written `0600` by temporary file and rename. Format 1
  is read with every client as a member, formats 1 and 2 without `issued`; at start such a file
  is rewritten as format 3 with `issued` = the time of that first start (`Clients::upgrade`,
  criterion 80 iv; see §11 item 7). A format above 3 is refused (`clients.rs`).
- Connector logs `admin.log` and `jobs.log` (Built in slice d1, ADR m3wr decision 6,
  `curvyo-connector-core/src/log_chain.rs`, `curvyo-connector-io/src/chained_log.rs`): the lines
  written before slice d1 stay as they are; before the first line written after it, one header
  line `#chain v1 id=<32 lower-case hex>` (`CHAIN_HEADER`, `CHAIN_ID_BYTES` 16 bytes from
  `ring::rand::SystemRandom`). Every later line is `<entry> n=<n> prev=<64 lower-case hex>`: the
  entry as before (tab-separated fields), one space, `n` counting from 1 after the header, and
  `prev` the SHA-256 of the previous line's UTF-8 bytes without its line end (the header's for
  `n=1`). The head advances only after a successful write. `curvyoctl log verify` reports per log
  the line count, the lines before chaining, and the first break: a hash mismatch with continuous
  `n` is *changed* (reported at the changed line), a gap in `n` *removed*, a repeated or decreasing
  `n` *inserted*. The last line can only be checked against a head held elsewhere (`log_heads`).
  End reasons (Built in slice d1, criterion 119, adrs.md §d.7 A2 and A6): the result column of
  `jobs.log` is `Completed`, `Stopped`, `Failed: <controller's cause>`, `Stopped: second signal at
  line <n>` (the second termination signal) or `Interrupted: ended without a stop near line <n>`
  (a job found started at the next start, after SIGKILL or power loss; written once, and nothing
  starts by itself). Who stopped a job is in `admin.log` as `job-stopped` with the client's name
  (`terminal` for the host's own terminal) and in `Status.stopped_by`; the job list entry carries
  `interrupt_cause` (`stop`, `signal`, `unclean`). Both fields are left out when empty, so an older
  app decodes the status unchanged. No token, rotation, cloud, app or log event is a cause: a log
  write error is never an end (`curvyo-connector-io/src/job_log.rs`, `hub/journal.rs`).
  `GetLog` answers the entries without the header and chain fields (older apps read it as
  before); `GetLogSince{log, n}` (owner) answers the raw lines from line `n` (with `n = 0` from the
  header), so an owner app can check the chain.
- Job transfer messages (JSON frames of `curvyo-connector-core/src/message.rs`): `SubmitJob{job_id,
  name, kind, dialect, mode, bytes u64, sha256 (64 lower-case hex of the whole text)}`, then
  `JobChunk{job_id, index u32 from 0, text ≤ 256 KiB}`, then `Start{job_id}`. The connector checks
  order, size (at most 64 MiB), the dialect's bytes, and the SHA-256 of the whole text before the
  job is held (`assembly.rs` `Assembly::push`, `Assembly::finish`); a stored job is checked again
  the same way when the connector restarts (`job_list/stored.rs` `restore` via `check_whole`).
  The sender computes the hash over the whole text before the first chunk
  (`curvyo-connector-core/src/job_send.rs` `job_messages`, since stage d2b; before in
  `curvyo-connector-io/src/job_send.rs`).
- Connector `Welcome` (JSON of `curvyo-connector-core/src/message.rs`, inside TLS or the Noise
  channel; additive fields, ADR m3wr decisions 5 and 6): `log_heads` (Built in slice d1)
  `{"admin": {"n": <u64>, "hash": "<64 hex>"}, "jobs": {...}}`, per log the `n` of its last line
  (0 for the header) and the SHA-256 of that line; a log without a header yet has no field, and
  `log_heads` is absent from older connectors (see §11 item 8). `keyring_heads` (Built in slice
  d, `curvyo-connector-io/src/connector/cloud.rs`, read back in `session/channel.rs`: array of 64 lower-case hex, the SHA-256 entry hashes (E3) of the machine room keyring's
  heads, ascending; absent outside a machine room).
- Through the cloud (Built in stage d2b, adrs.md §d.2.5): `Hello` gains `client_name` (optional;
  only an app through a channel sends it, absent on the LAN and then the bytes of before); the
  connector names the channel's peer `<client_name without control characters, at most 64
  characters, else "app"> (<first group of the member's fingerprint>)`, self-declared but for the
  group, with the role from its own replay of the machine room keyring (admin: owner, member:
  member); `Peer` gains `member` (64 hex, absent on the LAN). On a channel `Pair`, `Auth` and the
  pairing frames answer `Error{UnknownType}`. `Stop` and `Pause` sent as priority records (E11)
  go from the link thread to the hub at once, before every frame the session has not read; any
  other priority record ends the channel `protocol` (E11; `cloud/channels.rs` `Channels::priority`,
  `MachineMember::close_with`; test
  `cloud_m2_a_priority_record_that_is_not_stop_or_pause_ends_the_channel_protocol`, review M2 of
  2026-12-24); ending a channel never touches a running job. Frames queue for a session at most `SESSION_BACKLOG`
  (1,024), then the channel ends. At most `CHANNELS_PENDING` (4) channels in their handshake, each
  ended after 10 s; at most `CHANNELS_MAX` (8) authenticated, the 8th only for an admin; a member
  the served keyring drops loses its channels at once.
- Job ids seen (Built in stage d2b, criterion 72): the job machine keeps, in memory, the ids of the
  last `SEEN_JOBS` (4,096) jobs that arrived whole; a `SubmitJob` with one of them is refused
  `Busy` whatever became of the job, and a `Start` of a job that ended finds no job. A refused
  announcement is not remembered. Not stored: across a restart a replay is already refused by
  the channel (fresh Noise keys per channel; inside one channel AEAD), and `jobs.log` carries no
  job id to read back (deviation from adrs.md §d.2.5, which read the ids from `jobs.log`).
- The sender's messages of a job (`SubmitJob` with size and SHA-256, then the chunks) come from
  `curvyo-connector-core/src/job_send.rs` `job_messages` (Built in stage d2b), the same for the
  LAN client and a cloud channel.
- Connector connection limits (Built in slice d1, `specs/yccg-cloud` criterion 78,
  `curvyo-connector-io/src/slots.rs`): at most `UNAUTHENTICATED_PER_ADDRESS` (2) unauthenticated
  connections per source address and `UNAUTHENTICATED_TOTAL` (16) in all; a connection over
  either limit is closed right after accept. An unauthenticated connection is closed
  `UNAUTHENTICATED_MS` (10 s) after accept, the TLS handshake included. At most `MAX_CONNECTIONS`
  (32) authenticated connections, the last place kept for an owner; an `Auth`, a pairing or a
  maintenance `ApplyConfig` without a place is answered `Error{Busy}` and closed. Nothing open is
  ever closed for a newcomer (ADR m3wr J7).

### E11 Channel records (Built in stage d2a; yccg-cloud adrs.md §d.2.3; `curvyo-sync-core/src/channel/`)

Inside a C15 channel each Noise plaintext is one record `kind u8 ‖ body`
(`channel/record.rs`); everything a channel carries is `curvyo-connector-core` JSON text:
- `0x01` (`RECORD_MORE`): a part of a frame, more parts follow; `0x02` (`RECORD_LAST`): the last
  (or only) part. A part's body is at most 65,518 bytes (`CHANNEL_RECORD_BODY_MAX`, the Noise
  plaintext limit less the kind byte). Parts are joined into one frame of at most 1 MiB
  (`CHANNEL_FRAME_MAX` = `MAX_FRAME_BYTES` of `curvyo-connector-core/src/codec.rs`); a longer one
  ends the channel `too-large`; a frame that is not UTF-8 ends it `protocol`.
- `0x03` (`RECORD_CREDIT`): body `n u16` little-endian, exactly 2 bytes: `n` more data records
  (`More`, `Last`) may be sent. Each side starts with a credit of 4 for the other
  (`CHANNEL_WINDOW`), so at most 4 data records (about 256 KiB) are in flight. The receiver grants
  one credit for every data record it hands on, in one `Credit` record after each hand-on. The
  initiator's first transport message is `Credit{0}`, sent as soon as the answer verifies, so the
  responder counts the channel as authenticated (`Ready`) before the first command.
- `0x04` (`RECORD_PRIORITY`): a whole frame in one record (1 to 65,518 bytes), sent at once even
  with no credit and consuming none, handed on before every queued frame. Only `Stop` and `Pause`
  are sent so; the connector checks the `type` and ends the channel `protocol` for anything else
  (built with review M2, 2026-12-24; until then it was handed on as an ordinary frame). A priority frame sent before the answer arrived goes out right after `Credit{0}`,
  before any data record.
- Any other kind, an empty plaintext or a `Credit` body of another length: the channel ends
  `protocol`.

The receiver does not trust credit: every data record is queued, at most 1,024 records
(`CHANNEL_QUEUE_RECORDS`) and 4 MiB (`CHANNEL_QUEUE_BYTES`) per channel; past either bound the
channel ends `rate`. Queued records are handed on at most 50 frames per second
(`CHANNEL_FRAMES_PER_SECOND`) with bursts of 200 (`CHANNEL_FRAME_BURST`): a token bucket of 200,
refilled by 50 per second in whole milliseconds from the time the caller passes, where a `Last`
needs one token and a `More` none (the 1 MiB bound limits them); a clock that went back refills
nothing. So a flood of 1,000 frames in one second is handed on as 200 at once and 50 per second
after it (16 s for the rest), the sender is slowed and never closed, and a `Stop` or `Pause` in the
same second passes every queued frame. A channel that is not `Ready` within 10 s of its start
(`CHANNEL_HANDSHAKE_MS`; at the responder, the initiator's first transport message) ends. Any
failure ends the channel for good at this end (`ChannelEnd`); the caller closes it at the relay
with the reason of `ChannelFailure::reason` (`protocol` for an unverified message or the 10 s,
`rate`, `too-large`). Tests: `curvyo-sync-core/tests/channel_layer.rs`.

## 5. Data inventory

### 5.1 Server data directory (Built unless marked)

| Path | Content | Clear or sealed | Reveals | Retention | Deletion |
|---|---|---|---|---|---|
| `<room hex>/keyring.log` | signed keyring entries | public by design (ADR 0008 §10) | member identities (public keys), roles, membership history, invite ids and expiries, wraps (sealed) | as long as the room | `DeleteRoom` by an admin of the room (Built, PR a4 task Q3; the whole `<room hex>/` directory is removed); the admin socket's `delete-room` (Built, task Q4); account deletion (Built in PR b2b, §7.1: each room linked to the account) |
| `<room hex>/log` | records after the snapshot | envelopes sealed; header clear (E1) | per record: kind, epoch, key id, room id, sender peer id, signer if signed, size, sequence, time of arrival (file times) | until a snapshot of the record's own stream covers them (E7; the file keeps dead records of a tagged room until a compaction) | as above |
| `<room hex>/snapshot`, `snapshot.part/` | signed snapshot parts | sealed | sizes (padded to 64 KiB), signer, time | replaced by the next snapshot | as above |
| `backups/<id hex>` | passkey backup records and, since PR b4a, recovery code records (the same file, E6) | sealed (E6) | that a backup exists, its public write key, size, times; whether it belongs to a passkey or a code is not stated, but the size and a restore's traffic can hint it (the label is 13 bytes for `Recovery code`, the server address is its own; §6) | until a signed delete | `BackupDelete`; deleting the account deletes the linked ones |
| `.healthz` | empty probe | none | nothing | removed at once | itself |
| `backup-cut.<n>/` (Built in stage e2; criterion 101, ADR rz9m decision 2; `curvyo-sync-server/src/data_backup.rs` `take_cut`) | hard links to every file a running `admin backup` copies, taken in the hub between two messages of the relay (no copy of a byte, the same inodes); directories `0700` | as the linked files | nothing beyond the linked files | while the copy runs | removed when the copy ends (`Cut`'s drop) and at the next start under the lock (`data_dir.rs` `DataDir::open`, `remove_leftover_cuts`) |
| a backup copy `<target>/` outside the data directory (Built in stage e2; `data_backup.rs` `write`) | a data directory: every file of the data directory but `lock`, `admin.sock`, `admin.sock.d`, `.healthz`, temporary `*.tmp` files, `snapshot.part/` and `staged/` (staged snapshot parts), each `keyring.log` and `log` cut at the good length the store held at the cut, `accounts/audit.log` cut after its last whole line at the cut, every other file whole as it was at the cut; `backup-unfinished` (empty) first, the marker `curvyo-data.toml` (`format = 5`) last; directories `0700`, files `0600`, each synced | as in the data directory (sealed records, clear account files, session hashes, the audit log with its addresses) | everything this section lists for the data directory, at the cut's time | the operator's | the operator's; a directory with `backup-unfinished` and no marker is refused by `DataDir::open` (`DataDirError::UnfinishedBackup`); with a marker, the flag is removed at the start |
| standard output | log lines, `key=value`: `time` (UTC, whole seconds), `level`, `event` (a fixed word), fields (Built in stage e1, criterion 99) | clear | at every level: lifecycle events and counts, the server's own listen address, version and settings (public URL, the cloud's name), the OpenID provider ids and issuer URLs, the account id of a finished or unfinished deletion, and the cause of a failed write without its path, the count of rooms whose unfinished writes the startup scan cut off without any room id (`event=cut-unfinished-writes`, since stage e2; `server.rs` `cut_line`, `room_scan.rs` `scan_room`, `Store::cut_rooms`); at `debug` only (`log_level`, default `info`): a deleted room's id as its first 8 hex digits (`event=room-deleted`) and a failed write's full error with the file's path (which holds a room id or a backup id); never, at any level, a client address (the audit log only), a secret, a ticket, a one-time code, a session id, a cookie, an account's name or a message body (`curvyo-sync-server/src/log.rs`; `hub.rs` `write_failed`, `apply_store`; test `tests/acceptance_yccg_e1_logs.rs`) | the operator's log system | the operator's |
| `curvyo-data.toml` (Built in PR a1; format 2 Built in PR a4 task Q3; format 3 Built in PR b1 task B1.0) | `format = <n>\n`: 1 in PR a1 to a3 (marker only); 2 in PR a4 (declares `tombstones/` and `accounts/accounts.json` with instance settings only, each created at its first write; ADR rz9m note 2026-12-13); **3 from PR b1** (declares, beside format 2, the accounts inside `accounts/accounts.json`, `accounts/sessions.json` and `accounts/audit.log`, the directory `accounts/` with mode `0700` and the three files with mode `0600`, each created at its first write; ADR rz9m note 2026-12-14): a directory marked 1 or 2 is migrated at the start, under the lock, by rewriting the marker (temp file, `fsync`, rename, directory `fsync`) and nothing else (no file rewritten, copied or added, no mode changed; 1 to 3 is that one write because the steps between write nothing else), and the start prints `data directory migrated from format <n> to format 3: only its marker was rewritten`; a directory without a marker that holds rooms or `backups/` is the pre-marker layout, opened as is and marked 3 (`data directory opened as is, format 3`); **4 from plan stage 1 of c2/c3** (ADR rz9m note 2026-12-22; declares the `log` kinds 2 and 3 and a room's `snapshots/`, `staged/` and `blobs/`, each created at its first write; `data_dir.rs`): a directory marked 1, 2 or 3 is migrated by rewriting its marker alone, as above, and the start prints `data directory migrated from format <n> to format 4: only its marker was rewritten`; a directory without a marker that holds rooms is opened as is and marked 4; going back: while no tagged data is written the marker may be set back to 3 by hand, after that only a copy taken before the upgrade restores an earlier version (`docs/guides/cloud-operations.md`, "Upgrade and downgrade"); **5 from stage d2a of slice d** (task D2a.4, ADR rz9m note 2026-12-23; declares the link kind `machine` and `accounts/links.json` format 2, so that a format 4 binary, whose reader refuses a links file of format 2, never opens a directory that may hold one): a directory marked 1 to 4 is migrated by rewriting its marker alone, as above (`data directory migrated from format <n> to format 5: only its marker was rewritten`; the golden format 4 directory `curvyo-sync-server/tests/fixtures/data-dir-format-4-tagged/` stays byte-identical but the marker, `tests/data_dir_format_1.rs`); a directory without a marker that holds rooms is opened as is and marked 5; going back: while `links.json` holds no machine link (`"format": 1` or no file) the marker may be set back to 4 by hand; a marker above 5 is refused before anything is written (`this data directory was written by a newer Curvyo cloud (format <n>)`) | clear | the format | permanent | none (ADR rz9m decision 1) |
| `metrics.token_file` (outside the data directory; Built in stage e1) | the scrape token, 16 to 4096 bytes of text | clear, the operator's file | read once at start, never printed, never in the arguments or the environment (`config_metrics.rs` `MetricsToken`, test `tests/acceptance_yccg_e1_settings.rs`) | the operator's | the operator's |
| `lock` (Built in PR a1) | empty file, locked while the server runs | clear | that a server ran here | permanent | none |
| `accounts/accounts.json` (Built in PR a4 task Q2, extended in PR b1; `curvyo-account-core` `encode`/`decode`, `curvyo-sync-server/src/accounts_store.rs`; declared by data format 2, accounts and mode by format 3) | pretty JSON, two-space indent, final newline, written by hand, every string through `serde_json::to_string`; `format` 1; `settings` `room_quota` (always set, default `ROOM_QUOTA_DEFAULT` = 2,000,000,000, at least `QUOTA_MIN` = 1,000,000 bytes), `total_quota` (`null` is unset), `login` (`"off"` default, `"optional"` or `"required"`; a b1 build refuses `"required"` as damaged), `grace_days` (0 to 365, default 30), `grace_end` (Unix seconds, set exactly while `login` is `"required"`, else `null`; any other combination is a damaged file), `create_on_first_login` (`false` default), in this order; `accounts` sorted by id, each `id` (32 lower-case hex), `provider`, `issuer`, `subject`, `display_name`, `created`, `last_sign_in` (`YYYY-MM-DD`), `quota` (bytes, at least 1,000,000, or `null`), `status` (`"enabled"`, `"disabled"` or `"deleting"`; `deleting` is written by an account deletion, §7.1); a file of PR a4 or b1 without `login`, `grace_days`, `grace_end`, `create_on_first_login`, `quota` or `status` reads with the defaults and is written back with every key; goldens `curvyo-account-core/tests/fixtures/accounts_v1_b2_defaults.json`, `accounts_v1_b2_two_accounts.json` and `accounts_v1_b2.json` (read fixtures of earlier builds `accounts_v1_defaults.json`, `accounts_v1_two_accounts.json`, `accounts_v1_settings.json`); an unknown or missing key, another `format`, a duplicate id or (issuer, subject), more than 10,000 accounts or an invalid value (a `display_name` over 64 characters or 255 bytes, the bound of `claims::display_name`, included) stops the start; mode `0600` in `accounts/` mode `0700`, both created or set at the first write of a format 3 binary; written through a new temporary file created with mode `0600` (a leftover one is removed first, never reused), `fsync`, rename, directory `fsync` | clear | who has an account (provider, issuer, subject, display name, first and last sign-in day), the login switch | until account deletion | account deletion (ADR k68q decision 1) |
| `accounts/sessions.json` (Built in PR b1 as a reader and writer; first written by the first sign-in; mode `0600`; `curvyo-account-core` `encode_sessions`/`decode_sessions`) | pretty JSON as above; `format` 1; `sessions` sorted by `hash`: `hash` (64 lower-case hex: SHA-256 of the token's 32 raw bytes), `account`, `kind` (`"browser"` or, from PR b3, `"app"`: a desktop's session, §7.2; any other word, or admin rights on an `app` session, refuses the file), `created` (Unix seconds), `last_use` (Unix seconds, rounded down to the hour), `admin_until` (Unix seconds or `null`; always `null` for `app`); goldens `sessions_v1_empty.json`, `sessions_v1_two.json`, `sessions_v1_app.json` (one of each kind); ended sessions are dropped at load and at every write (a write of the hourly `last_use` step included); at load also the sessions of an account whose provider is no longer an `[[oidc]]` entry are dropped and every `admin_until` is cleared (the file is rewritten when anything changed); a sign-in started with a session cookie removes that session when it stores the new one (a desktop sign-in removes none); at most 100 live sessions per account, both kinds together (the oldest goes, Proposal); same temporary-file rule | clear (hashes only) | session count and times per account | until sign-out, idle 7 d, absolute 30 d | sign-out, disable, deletion |
| `accounts/audit.log` (Built in PR b1, `accounts_store::append_audit`, `curvyo-account-core::audit`; first written by the first audited event; mode `0600`) | UTF-8, one `\n`-ended line per event: `<YYYY-MM-DDTHH:MM:SSZ> event=<word>` then only that event's keys in the order `account=<32 hex>`, `provider=<id>`, `source=<IpAddr>`, `reason=<word>`, `ref=<REF>`, `key=<setting>`; built events: `settings-set key=<setting> by=<32 hex>|operator` (the admin socket or, from PR b2b, an admin in the browser changed a setting, quotas included; `by` as in the row of PR b2b), the sign-in events join with the sign-in itself (golden `audit_v1_lines.txt`); every value is hex, an address, a configured id or a fixed word, so nothing is escaped; each append opens the file (read and append, `O_CREAT`, mode `0600`; it reads the last byte for the torn-tail check), writes the line in one call, `sync_data`, closes, so a renamed file is never written again and the operator rotates by rename; a tail without a final `\n` gets one first; for a setting change, a sign-in (account, session) and a sign-out the line is appended before the change it records, and a failed append changes nothing; three things in memory do not wait for the append and stand when it fails (the failure is logged): the entry of the list of refused sign-ins (the answer is still `refused`), the count of a failed callback toward the throttle, and a throttle's block (only its `signin-throttled` line is then missing) | clear | sign-ins, failures, admin actions, quota changes, addresses | operator's rotation | operator's |
| Built in PR b2a, changes to the three files above (ADR k68q note 2026-12-14 (b2); data format stays 3) | `accounts.json`: as the row above. `sessions.json`: at load every `admin_until` that is set becomes the start time (not `null`), so no right is active and `/api/me` says `renew`. `audit.log`: keys `room=<32 hex>`, `kind=group|room`, `by=<32 hex>|operator` after b1's; events `room-linked` (account, room, kind; appended by the hub before `links.json` is written), `account-disabled`, `account-enabled`, `account-quota` (account, by; `by=operator` over the admin socket), `signin-refused reason=disabled`, `settings-set key=grace_days` and `key=grace_end` (golden `audit_v1_lines.txt`); appends of the accounts task and the hub are serialised by one mutex (`accounts_store::append_audit`), each one write; Built in PR b2b: every `settings-set` line gains `by=` after `key=` (`operator` over the admin socket, the admin's account id in the browser), so the trail names who switched `login` or changed a quota; `account-deleted` (account, by; the first step of a deletion), `account-delete-refused` (account, provider, source, reason `not-fresh`\|`other-account`), `account-allowed` (account, provider, ref, by); `by` is the acting admin's account id, the account itself, or `operator` | clear | an account's status and quota; who linked which room and when; who disabled or enabled whom | as above | as above |
| `accounts/links.json` (Built in PR b2a; written by the hub, `curvyo-sync-server/src/links_store.rs`, `hub_links.rs` `write_links`; text `curvyo-account-core/src/links_file.rs`, golden `links_v1_two.json`; declared by data format 3, ADR rz9m note 2026-12-14 (b2)) | pretty JSON as above, one link per line: `{ "room": "<32 hex>", "account": "<32 hex>", "kind": "group" }`; `format` 1; `links` sorted by room; `kind` `"group"` or `"room"`; at most one `group` per account and one link per room (anything else is a damaged file and stops the start); created at the first link; mode `0600` in `accounts/` mode `0700`, same temporary-file rule (a leftover is removed at the start). Write order: the hub appends the `room-linked` line, then writes the whole file (temporary file, `fsync`, rename, directory `fsync`); a failed append or write undoes the link in memory, the requester of a `Link` is told `LinkDone{store}`, the hub keeps running and the next change writes the file again. At the start links of tombstoned or absent rooms are dropped and the file is rewritten without them | clear | which room ids belong to which account and which one is an account's device group (criterion 30) | until the room or the account is deleted | room deletion, account deletion |
| `accounts/links.json`, the `backups` list (Built in PR b4a; `curvyo-account-core/src/links_file.rs` `BackupLink`, `encode_file`; golden `links_v1_backups.json`) | the same file gains `"backups": [` one `{ "backup": "<32 hex>", "account": "<32 hex>" }` per line, sorted by record; the key is written only while a backup link exists (a file of room links alone keeps its bytes) and a file without it reads as none; written with the same temporary-file rule and the `backup-linked account=<hex> backup=<hex>` audit line (`audit.log`) | clear | which backup record ids belong to which account (not what they hold; whether one is a passkey's or a code's is not stated, the size and a restore's traffic can hint it) | until the record is deleted or the account is deleted | `BackupDelete` (drops the link), account deletion: after the account's rooms, each linked record's file is deleted, then `links.json` is written once, then `accounts.json` loses the account; a record that could not be deleted keeps the account listed as `deleting` |
| Built in PR b4b, changes to `accounts/links.json` and `accounts/audit.log` (`curvyo-account-core/src/links_file.rs`, `audit.rs`; ADR k68q note 2026-12-16; data format stays 3 and `format` stays 1: no build of either has been released, so no tag exists) | `links.json`: a link of the account's old cloud space (§7.3) carries the key `"old": true` after its other keys, in a room link and in a backup link alike; the key is written only when true, so a file without old links keeps its bytes; `"old": false`, `"old": null` and any other value are a damaged file that stops the start; at most one **current** `group` link per account (a second one without `old` is a damaged file), any number of old `group` links; a file written by an older build is read as it was (no key is no old link); golden `curvyo-account-core/tests/fixtures/links_v1_old_space.json` (the two older goldens keep their bytes: decoded and encoded they are byte-equal); a build before PR b4b refuses the new key (`deny_unknown_fields`). `write_links` writes no `room-linked` or `backup-linked` line for a change of `old` alone. `audit.log`: three events, keys in this order: `start-over account=<32 hex> rooms=<n> backups=<n>` (the hub, before `links.json` is written; `n` is the number of room links and of backup links being marked old; written only when something is marked), `old-space-deleted account=<32 hex> rooms=<n> backups=<n>` (before any old room or record is deleted; step 2 of §7.3), `fresh-signin-refused act=start-over\|delete-old account=<32 hex> provider=<id> source=<IpAddr> reason=not-fresh\|other-account` (the sign-in of either act was refused; the existing `account-delete-refused` is unchanged); golden `audit_v1_lines.txt` has one line of each at its end | clear | which of an account's links were its current ones before a Start over and when the person started over (so that, and when, the person lost every key of that space); the size and the last write time of the old space; never a name, never which old room was which workspace (the old device groups' room ids are in `GET /api/account` only, answered to the account itself, and are in `links.json` as before) | until the old space or the account is deleted | Delete old cloud space (§7.3), account deletion (§7.1: old and current links alike) |
| `accounts/links.json` format 2 (Built in stage d2a of slice d, task D2a.4; `curvyo-account-core/src/links_file.rs` `LINKS_FORMAT` 2, `LINKS_FORMAT_ROOMS` 1; golden `curvyo-account-core/tests/fixtures/links_v2_machine.json`; declared by data format 5) | the same layout with the `kind` word `"machine"` (a connector's machine room, `Link{machine}`, E4); the file is written as `"format": 2` only while it holds a machine link, else as `"format": 1` with the bytes of before; a format 1 file reads as before, `"machine"` in a format 1 file and any format other than 1 and 2 are a damaged file that stops the start; the audit line is `room-linked account=<32 hex> room=<32 hex> kind=machine` | clear | which rooms are connectors' machine rooms and which account owns each (criterion 87); not the connector's name, its machines or any job | until the room or the account is deleted | as the links above |
| `tombstones/<room hex>` (Built, format 2, PR a4 task Q3; `curvyo-sync-server/src/store.rs` `TOMBSTONES`, `Store::delete_room`) | a zero-length file named by the room id's 32 lowercase hex digits; the directory `tombstones/` (default mode, created by the server) exists only after the first deletion; the server never removes a tombstone | clear | that a room id was deleted | permanent | none |
| Built (plan stage 1 of c2/c3, written since plan stage 2, when a client of protocol 5 converts or makes a workspace room; data format 4, ADR rz9m note 2026-12-22; `room_files.rs`, `stream_files.rs`, `log_compaction.rs`) room `log` kinds 2 and 3, `snapshots/<tag hex>`, `staged/<tag hex>/`, `blobs/<tag hex>` | `log` kind 2 (tagged update) and 3 (tagged asset): `seq u64 ‖ kind u8 ‖ len u32 ‖ tag [16] ‖ envelope`; kinds 0 and 1 unchanged (the zero tag); a tag's snapshot in the multi-part format of `snapshot`, its staged parts, a blob's envelope (temporary file, `fsync`, rename, directory `fsync`) | sealed; stream tag clear | which records form one document (Frage bk1e A), sizes, times, thumbnail sizes and replacement times | until replaced, pruned by a snapshot of the same tag, or room deletion | room deletion; dead records leave a `log` as E7 says |
| `admin.sock` (Built, PR a4 task Q4; `curvyo-sync-server/src/admin_socket.rs`) | a Unix stream socket file, mode `0600` (`SOCKET_MODE`), owned by the user the server runs as; exists while the server runs (removed at shutdown, a stale one is removed at the next start under the lock); `admin.sock.d/` (mode `0700`) exists only for the moment between binding and the rename | clear (the socket never leaves the machine and carries no key) | nothing a connection to it does not show: room ids, sizes, counts, times (see below) | while the server runs | the server, at shutdown |
| Planned `pre-migration/` (not made by the step to format 4, which rewrites only the marker, ADR rz9m note 2026-12-22; made only by a later step that rewrites files) | copies before a migration | clear | nothing new | until the operator removes it | operator |

The server stores no TLS key (Frage eypw A), no OpenID client secret (P5) and no password.

**The admin socket, Built in PR a4 task Q4** (ADR 1zr0 note 2026-12-13 decision 5, criteria 12 and
13; `admin_socket.rs`, `admin_wire.rs`, `admin_command.rs`). At start, under the data directory's
lock and after the relay runs, the server removes `admin.sock` and `admin.sock.d` if they exist,
creates the directory `<data>/admin.sock.d` with mode `0700`, binds `admin.sock.d/admin.sock` in
it, sets the socket's mode to `0600`, renames it to `<data>/admin.sock` and removes the directory,
so no other user can reach the socket before its mode is set; a leftover `admin.sock.d` is removed
at the next start. `UnixStream::peer_cred` gives each connection's user
id; a connection whose uid is neither the socket file's owner nor 0 is closed without a byte
(`peer_allowed`). One request per connection: one JSON line (UTF-8, at most 65,536 bytes before its
`\n`, within 5 s; a longer, unfinished or late line is answered `invalid`), one JSON line back, then
close. Requests and replies (keys in this order; `<hex>` is 32 lowercase hex digits):

| Request | Reply |
|---|---|
| `{"command":"rooms"}`, then `{"command":"rooms","after":{"room":"<hex>"}}` | `{"ok":true,"rooms":[{"room":"<hex>","bytes":n,"records":n,"devices":n,"last_activity":<Unix s>}]}`, a page is **in room id order** (the command sorts the joined pages newest `last_activity` first, then the id); `bytes` = `RoomLog::stored_bytes`, `records` = live records, `devices` = current members of the keyring, `last_activity` = newest modification time of `keyring.log`, `log`, `snapshot` (0 when none), **at most 1,000 rows** (a page; the three file times are read for the page's rows only), the next request names the last row's `room`, a page of fewer rows is the last |
| `{"command":"delete-room","room":"<hex>"}` | `{"ok":true,"bytes":n}` after the same deletion as an admin's `DeleteRoom` (tombstone first), `bytes` as listed |
| `{"command":"backup","directory":"<absolute path>"}` (Built in stage e2; `admin_backup.rs`; the one request with two reply lines) | `{"ok":true,"backup":"started","rooms":n,"bytes":n}` once the hub took the cut, then `{"ok":true,"backup":"written","rooms":n,"bytes":n,"at":<Unix s>}` once the copy is synced and marked; refused `{"ok":false,"error":"not-empty"}` or `"inside-data"` (the target's canonical path starts with the data directory's) before any cut, `{"ok":false,"error":"write","cause":"<the I/O error's text, without a path of the data directory>"}` when the copy fails, `invalid` for a missing, relative or extra key; the command sends the path made absolute with its working directory and prints UX notes 23.2's lines; the copy holds no more than the data directory (above) |
| `{"command":"settings"}` | `{"ok":true,"settings":{"room_quota":n,"total_quota":n|null,"login":"off"|"optional","create_on_first_login":bool},"effective_login":{"login":"off"|"optional","off_because":null|"no-provider"|"no-https"}}` |
| `{"command":"settings-set","key":"room_quota"|"total_quota","value":n|null}`, `{"command":"settings-set","key":"login","value":"off"|"optional"}`, `{"command":"settings-set","key":"create_on_first_login","value":true|false}` | the same as `settings` after the change, plus `,"unreachable":[<provider ids>]` after turning login on (empty until sign-in discovery exists); the audit line `settings-set key=<key> by=operator` is appended first, then the new settings are written to `accounts/accounts.json` (new temporary file, `fsync`, rename, directory `fsync`), then a changed quota goes to the relay (`ToHub::SetQuotas`, answered once `Relay::set_quotas` ran); turning login on is refused `no-provider` without an `[[oidc]]` entry and `no-https` without an https `public_url` (nothing is written); `"required"` is `invalid` |
| `{"command":"accounts"}`, then `{"command":"accounts","after":{"created":"YYYY-MM-DD","account":"<hex>"}}` | `{"ok":true,"accounts":[{"account":"<hex>","provider":"<id>","name":"<s>","created":"YYYY-MM-DD","last_sign_in":"YYYY-MM-DD","admin":bool,"sessions":n,"status":"enabled"\|"disabled"\|"deleting","quota":n\|null,"rooms":n,"bytes":n}]}`, by `created` then id, **at most 500 rows** (a page); the next request names the last row's `created` and `account`; a page of fewer than 500 rows is the last; no e-mail, group or token exists to print |
| `{"command":"identities"}` | `{"ok":true,"login":"off"|"optional","started":<Unix s>,"identities":[{"time":<Unix s>,"provider":"<id>","ref":"<REF>","reason":"no-account"|"email-domain"|"group"|"full","name":"<s>","subject":"<s>"}]}`, newest first, at most 20 of the last 24 hours, from memory (lost at a restart); the command prints control characters as `?` |
| anything else | `{"ok":false,"error":"<word>"}`, `unknown-room`, `invalid` (also a malformed request or an out-of-range value: a quota below 1,000,000 bytes, the room quota `null`), `store` (the write failed; nothing changed), `unknown-command`, `no-provider`, `no-https` |

**The socket's limits, exactly** (`admin_wire_pages.rs`; b2b UX fixes M4): a request is one line of at most 65,536 bytes (`REQUEST_MAX`), within
5 s; a reply is one line of at most 1,048,576 bytes (`REPLY_MAX`), and the command reads no more than that (`take`), so a longer
one is "The server did not answer as expected." and never an unbounded read. The lists that can be long are paged so that no
reply comes near the cap: a worst-case `accounts` row is under 1,024 bytes (a 255-byte name that is all escapes at worst, a
32-character provider id, five 20-digit numbers; tested), 500 of them with the envelope are under 520 KB; a worst-case `rooms` row is under 256 bytes, 1,000 of them under 260 KB (compile-time
assertions and a test of the worst-case rows). The command joins the pages itself (a cloud holds at most 10,000 accounts, `ACCOUNTS_MAX`: 20 requests; a room count has no limit of its own and is read page by page);
`admin accounts`, the account prefix of `disable`, `enable`, `quota` and `delete-account`, and the ACCOUNT column of `admin rooms` all go through that read, and `ACCOUNTS_MAX` accounts are tested. A page is computed from the state at its request, ordered by the cursor (accounts by creation day then id; rooms by room id, which no write changes, so a room whose activity changes between two pages is still listed exactly once and the command sorts by activity after it has joined the pages), so an account or room that
is created or deleted between two pages is shown or missed once at worst (it never repeats). **Still bounded by one reply:** `account-rooms` (the dry run of `delete-account`)
lists every room of one account in one reply, about 250 bytes each without names of others: an account of several thousand rooms does not fit the cap and its dry run answers "did not answer as expected" (the browser's
admin view reads the same list over HTTP, without this cap); recorded in `docs/technical-debt.md`.

Nothing in a reply is a document name, a device name, a record's content or a key: the fields are
ids, byte counts, counts and times, and `devices` is a number. The command line
`curvyo-sync-server admin rooms | delete-room <id> --confirm <id> | settings [set <key> <value>] | accounts | identities`
prints the same facts as text and exits 0, 1 (the server said no, or no server is there) or 2 (a
wrong command line, a `--confirm` that is not the room id, which is refused before anything is sent).

### 5.2 Browser storage (origin of the web app; Built)

| Store | Key | Content | Protection |
|---|---|---|---|
| IndexedDB `curvyo-keys`, `records` | `identity`, `room:<hex>` | K1, K2. Since PR c1b a browser can be the first device of an account (Start in this browser, §7.4): then this store is the **only** holder of that group's keys, and of the keys of every workspace only this browser is in, until a recovery code, a passkey backup or another device exists. Clearing the site data, a lost browser profile or a store the browser evicts then loses the group and those workspaces for good (§9) | sealed by K3 (E9) |
| IndexedDB `curvyo-keys`, `wrap` | `aes-gcm-256` | K3 | non-extractable |
| IndexedDB `curvyo-workspaces`, `files` | `<id>|e|<path>`, `<id>|m|<name>`, `<id>|d|<document>`, `<id>|i`, `w|<id>`, `p|<id>`, `group` | synced workspaces' documents, share files, index, names; since PR c1 `p|<id>` `{id, name}`, a room a cancelled New workspace could not delete, kept with that workspace's three marker share files until the browser deleted the room at its next start (every other record of that workspace is removed at Cancel, `lib/workspaceRecords.ts` `recordsOf`); since PR c1 also workspaces and documents **made in this browser** (New workspace, Save to cloud: the workspace's `w|<id>` record, its first document "Untitled", `list.loro` with the document registers `modified`, `bytes`, `pages`, and the `group` record's devices list with its `summaries`, E1); the device group record, whose devices list holds, since PR b4a, the recovery record's id and write entropy (`backup_id`, `backup_write`, E6); a document's share file (its `share.json` inside the `.curvyo` container) says which version the room acknowledged: written after the room's `Ack`, or the room's own records of that document when they start inside the acknowledged version, at any time; at Share workspace, after the relay took the snapshot; never when a push is queued (since PR c1, `specs/yccg-cloud/adrs.md` note 2026-12-17; written by `session/sync_stored.rs`, `session/workspace_sends.rs`, `session/workspace_sync.rs` `workspace_share_record` (the save of the open document) and `background_writer.rs`); since c1 fix round 5 (UX pass 5 N20) a workspace's marker share files name its own room only: the store refuses a `share.json` naming another room (`platform/browserWorkspaces.ts`, `lib/workspaceResume.ts` `foreignMarker`), the page writes a marker, an index, tree steps and written files only into the workspace that was open when it queued them (`lib/openTarget.ts`; since c1 fix round 8 also for an open outside the switch, the desktop's picker and recent list, `lib/openOutside.ts`, and the desktop's `write_marker` refuses a `share.json` naming another room than the folder's marker, `curvyo-app/src/workspace_share.rs`), and a foreign marker found at a start or an open is removed with that workspace's `<id>|i` (its documents stay) and the workspace arrives again from its own room as the member it is (`lib/backgroundWorkspace.ts` `dropForeignMarker`, `arriveForOpen`); at an open the arrival's link goes to the editor while the press still holds, else it goes on in the background, and a marker that names no server arrives on the group's server (round 8, `hooks/useWorkspaceSync.ts` `linkOpen`; since c1 fix round 12 a marker is judged only against the workspace that opened, after its open ended, so a workspace left quickly no longer loses its marker (N47)); a workspace document left unsaved gets the edits the room had taken written into its file by the background writer as this device's own edits when every edit since its last save went out (N22, `session/workspace_left.rs` `sent_unsaved`); when one had not gone out, none is kept, the sent ones stay in the room only, the file's mark keeps the marker's `server_seq` before them and the room is read again, so they come back as the room's records (round 8, `session/sync_stored.rs` `workspace_mark_stored`); since c1 fix round 10 that holds only without Discard: after a Discard the part that went out (every edit up to the last export, `Document::at_version(exported)`) is written into the file the same way as this device's own edits even when later edits had not gone out (`session/workspace_left.rs` `sent_unsaved`); edits made while the link is offline, resyncing or the room refuses writes are not sealed at once but wait in the open document, in memory and in the 0136 recovery copy (browser: IndexedDB `curvyo-recovery`; desktop: the data directory's `recovery` folder, both cleartext like the document), and are sealed and sent only when the link is back or with the link when the document is left without Discard (`session/sync_records.rs` `export_may_run`); after a Discard they are never sealed or sent unless the maker edits on in the same open document, which sends them with that edit; an edit made before a silent loss of the link was noticed (up to 4 s after the last message heard, `OFFLINE_AFTER_MS`) is not held but in the queue, and is sent after a Discard too; since c1 fix round 13 a workspace snapshot this device builds carries the open document at the version that went out or came in, with the pictures of that version and those that went out or came in, never a held or discarded edit or its picture (`session/workspace_files.rs` `snapshot_open_document`; before, it carried the whole open document, and one built offline is sealed at once and kept in memory for the next connection); since c1 fix round 11 a record applied while they wait never counts them as sent (`SyncLink::held`), a Discard holds until the maker's next own edit, also when records arrive after it, and a Discard whose action did not leave the document opens it again from its file, so they leave memory too and the old session's recovery copy ends with the session swap (`hooks/useRecovery.ts` `swap`, `store().end`); since c1 fix round 6 these own sent edits never move the file's acknowledged version (`background_writer.rs`, kind `sent`), and an acknowledgement is written into a file only when the file holds every change it covers, else it waits and keeps the marker's `server_seq` before it (`session/sync_stored.rs` `workspace_mark_stored`); since round 8 the same holds for the open document: a save releases only the acknowledgements whose version the saved document holds (`session/workspace_marks.rs` `open_packed`, `Document::holds_version`); since c1 fix round 12 a save of a workspace document first joins the file it replaces, linked or not (`session/workspace_attach.rs` `workspace_join_file`), so a record the marker's `server_seq` covers stays in the file, and a file that lacks one, as far as this run or its own `share.json` shows, has the room read again from its snapshot (`session/workspace_left.rs` `covered_lacking`); nothing new is stored; the relay sees one more full read (§6); the background writer's waiting records and the records the open document could not hold (`WorkspaceChannel::unapplied`) live in memory only and are never stored: at rest there is only the file without the record and the marker's `server_seq` before it; the `group` record's `synced_version` (the devices-list version the group room acknowledged) is read back at a start since round 6: list changes saved but not acknowledged are sent once more, sealed as every group record (`device_group_glue.rs` `set_acknowledged`); since c1 fix round 7 a marker's three share files are written (and removed) in one IndexedDB transaction, and a marker whose `list.loro` is missing or empty is removed with the index at a start or an open and the workspace arrives again from its room (`platform/browserWorkspaces.ts` `writeAll`, `lib/workspaceResume.ts` `markerIncomplete`) | **cleartext** at rest, as local files on a desktop (ADR 0008 §7) |
| localStorage | `curvyo.cloud-keys-step.<group room hex>` | the text `1`, set once the keys step ("Only this browser holds the keys to your documents.") was shown for that group on this browser (PR c1; `hooks/useNewWorkspace.ts`); never synced, no name, no key; the key itself holds the group room's id in cleartext, a stable id that ties this browser to its device group | cleartext |
| localStorage | `curvyo.share-server`, `curvyo.share-name`, `curvyo.share-labels` | server address (on a cloud's origin the origin's own relay address, a2), device name, other participants' labels | cleartext |
| localStorage | `curvyo.cloud-signed-in` | the text `1`, set while this browser was signed in to the cloud of its origin; read to say "Your sign-in has ended." after a session ended; no name, no token (`frontend/src/lib/account.ts` `SIGNED_IN_FLAG`; Built in PR b1) | cleartext |
| localStorage | `curvyo.cloud-signed-in-provider` | the id of the OpenID provider of the last session of this browser (`[a-z0-9-]`, at most 32 characters; never a name, a token or a subject), kept so "Sign in again" goes straight to that provider (`frontend/src/lib/account.ts` `PROVIDER_FLAG`; Built in PR b2a) | cleartext |
| IndexedDB `curvyo-keys`, `records` | `backup-keys` | the passkey backup's record id and write entropy (E9, PR b4a) | sealed by K3 |
| localStorage | `curvyo.connector-log-heads` | per machine room (32 hex) the connector's log heads an owner's app accepted (`{admin, jobs}` each `{n, hash}`, the chain's line number and SHA-256 hex) and when (Unix seconds); written at the first channel and at OK on the log warning (Built in stage d3, criterion 81; `frontend/src/lib/connectorLogHeads.ts`) **(Proposal)**; no log line, no name, no key; the room ids tie this browser to its connectors | cleartext |
| localStorage | `curvyo.machineRoomOwner:<server>\|<room>` | the text `1`, set while a verified channel's keyring showed this browser's device as an owner (admin) of that machine room, removed when a later verified keyring shows it as no longer one (Frage 7zr0: B; `frontend/src/lib/machineOwnerFlag.ts`); read at each dial: only with it does the dial ask for a login ticket. A wrong value can only make a dial send a ticket, the `Link` is still gated by the keyring; no name, no key; the key holds the cloud's address and the room id in cleartext, which tie this browser to its connector | cleartext |
| localStorage | `curvyo.restore-partly` | the room (32 hex) of a group this browser joined by a recovery code while some workspaces had not yet received it; removed when they have arrived (PR b4a; `frontend/src/hooks/useRestoreDevices.ts`) | cleartext |
| IndexedDB `curvyo-workspaces` database version 2, `files` (Built in PR c2 stage 3b; ADR 17n3 notes 2026-12-22; `lib/workspaceStore.ts`, `platform/workspaceDb.ts`, `platform/browserStreams.ts`) | `<id>|s|<stream hex>`, `<id>|u`, `<id>|a|<document hex>`, `<id>|k`, `<id>|tagged`; `<id>|t|<document hex>` (Built in plan stage 4, `platform/browserThumbnails.ts`) | `<id>|s|<stream>`: the object `{cursor}`, the relay sequence through which that stream (a document, or the workspace's list, whose stream id is the workspace id) is in its file; written only from what the session hands out (`workspace_stored_streams`: that stream's catch-up ended, lowered below every record of it not yet in its file), never at a push; `<id>|u`: the same for the untagged part, a number; `<id>|a|<document>`: when this browser last opened the document (Unix ms, a number); `<id>|k`: `true` while "Keep on this device" is on; `<id>|tagged`: `true` once this browser knows the workspace's room is tagged (relay protocol 5), handed out by the session and passed back at the next start (`workspace_assume_tagged`); absent means unknown; since architect review 2 of c2 (should 2) a subset session ignores it (its list's fetch at every `Welcome` shows a tagged room, and `Nack{tagged}` covers an untagged push before that, `sim_subset_safety.rs` `a_subset_browser_ignores_a_stale_tagged_flag`), so only a kept workspace's all-mode link uses it; a wrong value there (a server restored from a backup made before the conversion, or a move by "Change address..." to an older copy) tags the room early: the first tagged push or thumbnail `BlobPut` makes the relay close every protocol 1 to 4 connection of the room and refuse them from then on; nothing of the room is lost (`curvyo-sync-core/tests/sim_conversion.rs` `a_wrong_stored_tagged_flag_loses_nothing`); removed with the marker's share files; `<id>|t|<document>`: the object `{hash, png}`, the document's thumbnail as it arrived from the room and passed the checks of E4 "Thumbnail blobs" (`hash` 32 hex, equal to the list's `thumb` when it was stored; `png` at most 16,384 bytes), replacing the document's earlier one; its hashes go into the session at each link start (`workspace_hold_thumbnails`), so a picture held is not fetched again; never evicted, removed with the workspace's other records. **The upgrade from version 1** runs inside IndexedDB's version change, in one transaction: for each `w|<id>` whose `<id>|m|share.json` is readable, every document of `<id>|i` whose `<id>|e|` file is there gets `<id>|a|<document>` = its stored `modified` x 1000 and `<id>|s|<document>` = `{cursor: server_seq}` of that `share.json`, and the workspace gets `<id>|s|<id>` and `<id>|u` with the same cursor; nothing of version 1 is changed and no workspace is kept (criterion 52 e). A page of an older build then gets `VersionError` and opens nothing. **Keep off** writes the same cursors from the marker for every file of the workspace, then deletes `<id>|k` (one transaction); nothing is deleted (criterion 53 d). **Eviction** (`lib/storeEviction.ts`, `platform/browserStreams.ts` `evictWithinCap`): while the documents' `<id>|e|` bytes together pass 500,000,000 bytes, or the browser's quota from `navigator.storage.estimate()` where that is smaller, the least recently opened document goes (a tie by workspace and document id); never the open document, a document of a workspace with `<id>|k`, or a document whose file holds changes beyond the version its room acknowledged (its container's `share.json` `synced_version`; a file that does not open or has none is never evicted, `container_unacknowledged`); an eviction deletes that document's `<id>|e|<path>`, `<id>|s|<document>` and `<id>|a|<document>` and its workspace's `<id>|u` (since architect review 2 of c2, must 2: `<id>|u` promises that every untagged record up to it is in the files, which the eviction makes false; `lib/workspaceStore.ts` `evictionKeys`) in one transaction and nothing else: the index `<id>|i`, the marker `<id>|m|` with the list, the kept copies `<id>|d|` and thumbnails stay. It is silent. It runs after an opening, after Keep off and, since c2 stage 3 leftovers, after every document write of the store that makes a document's bytes larger (a save, a received or restored document; `lib/growthEviction.ts`, one run at a time); while a workspace has a link on this page (the open workspace, and since architect review 3 of c2, must 2, every workspace whose background runner lives, `lib/backgroundWorkspace.ts` `setLinkedWorkspaces`: its session holds the cursors of what it fetched and would write `<id>|u` and `<id>|s|<document>` back over an eviction) none of its documents is evicted **(Proposal)**. A cancelled opening removes the partial `<id>|e|` file it left and the document's row of the index `<id>|i` in one transaction, unless the document is on this device (`dropPartial`; the index row since UX review of c2/c3, M5: without it the next scan showed the document as missing). Never synced or sent | cleartext |

Clearing the origin's site data deletes all of it (`technical-debt.md` "A passkey backup is tied to
one web origin and one server address").

### 5.3 Desktop data directory (Built)

`credential-slot` (16 random bytes as hex; not secret), `device-keys.bin` (only without an OS
credential store, E8), `devices/group.json`, `devices/keyring.log`, `devices/devices.loro`,
`devices/library.loro` (device group, ADR 0040, 0062: cleartext local state), synced workspace
folders with `.curvyo-workspace/share.json`, `keyring.log`, `list.loro`, `index.json` (ADR 0037)
and, since PR c2 stage 3b, `room-tagged`: an empty file whose presence says the workspace's room is known to be tagged (relay protocol 5;
written once the session knows it, read at the next start and passed in, removed with the marker's share files; absent means unknown; a wrong
file (a server restored from a backup made before the conversion, a move to an older copy) tags the room early: from then on the relay refuses
protocol 1 to 4 devices; nothing of the room is lost (as the browser's `<id>|tagged` in 5.2); `curvyo-storage-io/src/workspace_room_tagged.rs`; never in `share.json`, a document or
a container), and the documents in **cleartext** (ADR 0008 §7). Secrets live in the OS credential store (K1, K2,
K17), with one exception since PR b4a: `devices/devices.loro` holds the recovery record's id and write
entropy in clear (`backup_id`, `backup_write`, E6), so whoever reads this directory or a backup of it can
delete, replace or move the listing of the recovery record, but not read it (§8). The session bearer of a signed-in cloud (P2, 7.2) lives **only** there, under the account name
`cloud-session:<origin>`, never in this directory.

### 5.4 Connector state directory (Built)

`identity.pem` (K14, `0600`), `clients.json` (E10, token hashes), `connector.toml`
(configuration), `admin.log` (`0600`, append only, hash-chained since slice d1, E10), `lock`, and per machine
`machines/<id>/` (`specs/0177`) with `machine.json`, `jobs.log` (as `admin.log`), `jobs/<job id>.gcode` (job texts in
**cleartext**, `0600`), `jobs/list.json`, `service.json`, `machine-config.json`, `tool-table.json` and `backups/`.
`removed/<id>/` keeps the name, config, tool table and controller backups of a removed machine until a Reset; its
queue, job log and tasks are deleted, and the `admin.log` line of the removal carries the last head of that job log.
Directory `0700`. Nothing of it leaves the host except over an authenticated connection
to an owner.

`cloud/` (Built in stage d2b of slice d, `curvyo-connector-io/src/cloud/files.rs`; written by the
enrolment of stage d2c, `cloud/enrol.rs`): the folder `0700`; every file created `0600` before its
first byte (temporary file, `fsync`, rename) and **refused at start** when group or others may
read it, like `identity.pem` (criterion 79). Absent `link.json`: no cloud link. The enrolment
writes `identity.key`, `link.json` and an empty `keyring.bin` into `cloud.new/` (`0700`) and
renames that folder to `cloud/` in one step (`files::install`), only after the app's sealed
machine welcome: a cancelled, expired or failed enrolment leaves no file. A welcome whose room
does not match (below) deletes `cloud/` again (`files::remove`), as does `enrol --replace` before
it enrols anew.
- `cloud/link.json`, format 1 (`LINK_FORMAT`), UTF-8 JSON written pretty with a final line end:
  `{"format": 1, "url": "<cloud address>", "room": "<32 lower-case hex>", "genesis": "<64
  lower-case hex>", "state": "linked" | "deleted" | "removed"}`; `genesis` (**required**
  since review S2 of 2026-12-24, written by every enrolment) is the SHA-256 entry hash (E3) of the
  machine room's genesis entry as the app named it in its sealed machine welcome (E5); unknown
  fields, a missing `genesis`, another format, a room that is not 16 bytes or a genesis that is
  not 32 bytes stop the start ("damaged"). Golden
  `curvyo-connector-io/tests/fixtures/cloud/link_v1.json`, read and written byte for byte. Clear:
  the cloud's address, the machine room id and the genesis hash (none is secret). **Room check**
  (in the pure session since review S2: `MemberKeyring::pinned`, `curvyo-sync-core/src/machine_member/keyring.rs`):
  a served or handed-over genesis entry with another hash is dropped before the replay
  (`KeyringEntries` with one is refused whole), so a foreign root never ends a channel, removes a
  member or reaches `keyring.bin`; a served keyring whose root is not `genesis` ends the
  connection at the `Pong` (`MemberOutput::Mismatch`) before anything takes effect; and in a fresh
  enrolment the genesis author must be the app identity of the sealed hello. Otherwise nothing is
  stored, no channel is taken and the console says "Cloud: the cloud served another machine room
  than the one this connector was enrolled in; no channel is taken". An enrolment still waiting
  ends `EnrolFailed{mismatch}` and deletes `cloud/`; **one that already answered `Enrolled`** (the
  30 s `ENROL_WAIT` passed) and never reached its room (an empty `keyring.bin`, also after a
  restart) is abandoned by the link: `cloud/` is deleted, `admin.log` writes `enrol-failed
  reason=mismatch`, the console says "Cloud: the cloud never served the machine room this
  connector was enrolled in; the enrolment is removed. Enrol again", and the link does not dial
  again (review S6, test `cloud_s6_a_room_mismatch_before_the_first_admission_removes_the_enrolment`).
  The same holds for a long-enrolled connector whose `keyring.bin` was lost or emptied: a hostile
  cloud that then serves a mismatch makes it delete `cloud/`, `identity.key` included, and stop
  dialling. That is a denial only (the owner enrols it again; no key or job leaves), which the
  cloud can cause anyway by refusing the room (architect review 2 N3, 2026-12-24).
  A connector that holds its room in `keyring.bin` retries a mismatch with the backoff (a hostile
  or misconfigured cloud).
  `deleted` and `removed` are written by the link when the relay refuses `deleted`, `not-a-member`
  or `removed`; the link then stays off. Kept until the connector is reset.
- `cloud/identity.key`: exactly 64 raw bytes, the entropy of the connector's member identity
  (`IdentityKeys::from_entropy`: Ed25519 and X25519 keys, the member id and the fingerprint follow
  from it). **Secret.** Read at start, the buffer zeroised after the keys are made; never logged,
  never in an argument or the environment. Another length stops the start.
- `jobs.log` (E10): a job started, or else sent, by a client that came through the cloud ends its
  line with one more field, `TAB via=cloud member=<first 8 lower-case hex of the member id>`; a
  LAN line keeps its six fields and its bytes.
- `admin.log` (E10) gains `cloud <state> <url>` (one line per change of the link's state:
  `connecting`, `linked`, `certificate`, `cloud-too-old`, `owner-disabled`, `login-required`,
  `deleted`, `removed`) and `channel-refused member=<8 hex> reason=not-a-member|limit|handshake|starting|rotation`,
  at most one line per opener and reason a minute, the next one with ` count=<n>` (this refusal
  and those left out) when more than one came (review S4; `cloud/link.rs` `RefusalLog`, the table
  of openers starts afresh past 1,024).
- `cloud/keyring.bin` (Built in stage d2c; `curvyo-connector-io/src/cloud/keyring_store.rs`;
  criterion 75): the machine room's keyring entries the connector accepted, records
  `len u32 little-endian ‖ E3 entry [len]`, nothing else, in causal order; `0600` in the `0700`
  folder; each append is one write followed by `fsync` **before** the entries take effect (a
  failed append ends the connection and the next one reads the file again). Clear: entries are
  signed public keyring data (identities, roles, epoch wraps sealed to members). A record longer
  than 1 MiB or one that does not decode stops the start (`damaged`); a record cut at the end (a
  crash during an append) is ignored, and the next append first cuts the file back to the last
  whole record (review S5, test `s5_an_append_after_a_torn_tail_reads_back_whole`). Served entries
  the replay does not accept (refused, or waiting for a parent) are kept across connections up to
  `SERVED_CAP` (4,096) beyond the accepted ones, oldest dropped first (review S4). At each connection the relay's whole keyring (everything
  up to the `Pong` that answers the connector's `Ping` sent right after `Serving`) must hold every
  entry of the file; otherwise the connector logs "Cloud: the cloud served an older member list
  than this connector holds; no channel is taken" and drops the connection (a rollback, retried
  with the backoff). Golden: `curvyo-connector-io/tests/fixtures/cloud/keyring_v1.bin`.
- `KeyringEntries { entries }` (any authenticated client, LAN or channel; at most 256, each E3 in
  lower-case hex): handed to the link, which takes them only if every one decodes and is accepted
  by its replay of what it holds (signature, author's right, known parents); then they are
  appended to `keyring.bin` and take effect at once: a removed member's channels end, so does the
  channel of a member whose role changed (it was opened with the old rights; review S3, test
  `s3_a_demoted_admin_loses_its_channel`), and every LAN
  pairing whose `clients.json` record carries that `member` (stored from `Auth.member`, 64 hex) is
  revoked (`Revoked <name> (removed from the machine room, member <8 hex>)`). A cloud that
  withholds a removal therefore cannot keep a removed member in.
- **Enrolment** (Built in stage d2c; `cloud/enrol.rs`, `cloud/runtime.rs`; adrs.md §d.2.4,
  §d.2.6; criteria 67, 77): an owner's `Enrol{url, replace}` on the LAN or the host (refused
  `WrongState` on a channel, **Proposal**; refused `OwnerRequired` for a member by the access gate)
  starts one thread per enrolment, only in configured mode. Before any byte: the address is
  canonicalised (`normalize_server_address`) and `check_encrypted` refuses a plain address to
  another computer (`EnrolFailed{not-encrypted}`); an existing `cloud/link.json` without `replace`
  is `already-enrolled`; a job received, ready, awaiting a start, homing, running or paused is
  `job-running`. The connector's new cloud identity is 64 bytes from `ring::rand::SystemRandom`,
  held in memory (zeroised after `cloud/` is written), and 32 more bytes are the `CPace` and code
  entropy; it dials the pairing socket with the link's TLS client (TLS 1.3, native roots) and opens
  the slot (`PairOpener::machine`, E5, `curvyo-enrol-machine-v1`); its hello carries the
  connector's name and, unless it listens on loopback only, the SHA-256 of its TLS SPKI. The code
  goes only to the asking connection (`EnrolCode`), never into a log (`admin.log` writes
  `enrol-code-issued`); the words, the app's identity fingerprint and its device name go back as
  `EnrolCheck`. Entering the code alone enrols nothing: only the app's machine welcome after Pair
  does. Then `cloud/` is installed, the link starts, and at its first admission (at most 30 s,
  `ENROL_WAIT`) the room check above runs; `Enrolled{room_short, owner}` answers, also when the
  cloud is unreachable after the welcome (the enrolment stays, state `connecting`). Ends:
  `EnrolFailed{expired | wrong-code | mismatch | cancelled | unreachable | cloud-too-old}`;
  `CancelEnrol` or the asking connection's end cancels (`PairClose{cancelled}`). `admin.log`:
  `enrol <url>`, `enrol-code-issued`, `enrolled room=<8 hex> app=<fingerprint>`,
  `enrol-failed reason=<word>`.
- **Move** (`enrol --replace`, criterion 77): the LAN half of Rotate credentials first (new TLS
  key, every token removed, the caller's fresh token in `Rotated`), then the connector writes
  `RemoveMember{itself}` signed with its cloud identity on its heads into the old machine room
  (`MachineMember::leave`) and waits at most 10 s (`LEAVE_WAIT`) for the relay's `Refused{removed}`
  that shows the relay took it; `admin.log` `cloud-left room=<8 hex> told|not-told`; then the link
  stops, `cloud/` is deleted, and the enrolment runs as above.
- **Rotation's cloud half** (Built in stage d2c; `cloud/runtime.rs` `rotate`, `cloud/link.rs`;
  §d.2.9, criterion 80): Rotate credentials on an enrolled connector draws 64 bytes from
  `ring::rand::SystemRandom`, writes them to `cloud/next-identity.key` (`0600` before its first
  byte, like `identity.key`; zeroised in memory after the write) and names the new identity's 64
  public bytes in hex in `Rotated.identity_next` and in each channel's `Welcome.cloud.rotation_next`.
  A second Rotate while one waits keeps that identity. While it waits the link takes only an admin's
  channel. When the relay refuses the old identity (`not-a-member` or `removed`, the owner's app
  moved the room), the link dials as the next identity; at its first admission
  `next-identity.key` is renamed over `identity.key` (one rename). Through a channel Rotate gives
  no LAN token.
- **Keyring freshness** (§d.2.7, criterion 75): a channel's `Welcome.cloud` names the link's
  keyring heads (64 hex each) and the SHA-256 of the TLS SPKI unless the connector listens on
  loopback only. A start (job, motion, change row, continue) through a channel whose
  `Hello.keyring_heads` names an entry the link does not hold is refused `KeyringBehind` and runs
  nothing; Stop, Pause and status reads never are. Nothing new is stored.

### 5.5 Where a recovery code can go outside Curvyo (Built in PR b4a)

Curvyo writes a recovery code to no log, no `console` call, no error text, no `localStorage`, no
IndexedDB record and no URL, and sends it to no server (the server learns only the record id derived from it,
5.1). Where it is in memory, and for how long, exactly:

1. **Make** (`hooks/useRecoveryCode.ts`, `WasmRecoveryMake`). The 16 bytes are drawn in the page and handed to
   the wasm object, which keeps them as a `RecoveryCode` (wiped on drop) until the form closes (Save done,
   Cancel, Escape, a reload, the device leaving its group). The grouped text is one JavaScript string in the
   form's state (`MakeForm.code`) while the form is open, and the retyped text is another (`MakeForm.typed`);
   the form state is set to `null` at the close, which only releases the strings to the garbage collector:
   JavaScript strings cannot be wiped, so how long their bytes stay in the page's heap is the engine's.
   A save that fails keeps the same code in the form for the retry. Each text that crosses between the page
   and wasm is a copy that is not wiped: `grouped()` returns a new JavaScript string (made from a wiped Rust
   string), and `matches` (the retyped text), `recovery_code_file` (the file's text) and `recovery_code_spelled`
   each take a JavaScript string that wasm-bindgen copies into wasm memory, where it is freed after the call
   but not wiped. Make derives the keys through the same `RecoveryCode::keys` as a restore, so the
   `hkdf` crate's unwiped pseudorandom key and output blocks of item 4 apply here too.
2. **Copy.** The grouped text goes to the operating system's clipboard (`navigator.clipboard.writeText`) and
   stays there until something else is copied. Curvyo never clears it. Where the system keeps a clipboard
   history or synchronises the clipboard (Windows clipboard history and the cloud clipboard, macOS Universal
   Clipboard, desktop clipboard managers, the clipboard of a remote desktop session), the code goes there too.
3. **Save as text file.** The file `curvyo-recovery-code-<cloud>.txt` (UTF-8, LF; the lines `Curvyo recovery
   code`, `Server: <host>`, `Code: <grouped code>`, `Made: <day>` and one sentence) is written in clear: in
   the browser as a download into the browser's download folder, on the desktop through the system save
   dialog (starting in the Documents folder) by the command `save_recovery_code_file`, which keeps no copy and
   does not log. The desktop writes a new temporary file beside the chosen one, created with mode `0600` on
   Unix only (Linux, macOS), `sync_all`, then renames it over the chosen name (the directory is not
   `fsync`ed); on Windows the file gets the default access rights of the folder it is saved in. Wherever the person saves it, every backup, synchronised folder and cloud drive that copies
   that folder holds it too. Curvyo keeps no record of where it went and cannot delete it.
4. **Restore** (`hooks/useRestoreDevices.ts`, `WasmRecoveryRestore`). The typed text is in the form's state
   (regrouped as typed, `MakeForm.typed` likewise in step 2 of Make) until the form closes or the restore fails
   and the person edits it: JavaScript strings, never wiped, released to the garbage collector. It crosses into
   wasm on every change of the text for the field's reading (`recovery_code_regroup` and
   `recovery_code_normalise`, each a copy in wasm memory that is freed after the call but not wiped) and once
   at Restore. `WasmRecoveryRestore.open` takes the code text, the browser's 64 identity bytes and the 64-byte
   pool as owned copies in wasm memory and wipes those three copies before it returns (`Zeroizing`); the page
   zero-fills its own `Uint8Array`s of the identity and the pool right after the call (`fill(0)`). Not wiped:
   the JavaScript string of the code, the identity bytes' hex string the key store answer carries, and the
   by-value stack copies of the 64-byte arrays inside the call (moved arrays leave their bytes in freed stack
   slots of the wasm memory until they are overwritten). The wasm object parses the code and keeps the derived
   recovery identity and record keys until the restore ends (done, failed, or given up): they are then dropped,
   which wipes them (`Zeroizing`, `IdentityKeys` wipe on drop; the identity's entropy and the session seeds in
   `SyncSeeds`, architect review R2; the pool, `Zeroizing`; each session's entropy seed in `curvyo-sync-core`
   `Entropy` and its nonce seed in `NonceStream`, both wiped on drop; the HMAC and SHA-256 state of every
   HKDF over the code or the pool, by `sha2`'s `zeroize` feature, which wipes the SHA-256 cores and block
   buffers an `Hmac` is made of, architect follow-up F1), and the page frees the object. Not wiped inside each of these HKDF
   calls (the `hkdf` crate, architect follow-up G1): the pseudorandom key `Hkdf::new` extracts (for the
   derivation from the code it stands for the whole code) and the output blocks `expand` keeps while it
   runs, plain arrays that are dropped without being wiped and stay in freed wasm memory until they are
   overwritten. Every end of a
   restore also closes its connection (UX review b4a Major 5). Kept after the end, until the page frees the object: the group
   room id (16 bytes, no secret: the relay and every member know it), which the page reads to join the group with the browser's
   own identity once the restore is done (UX review b4b fourth pass, M1), the stage, the error and the count of workspaces left;
   no key, seed or code. Time bound: the group step may take up to
   `RESTORE_MS` (30 seconds) before the browser is added (then the restore fails and the keys go); a restore
   that was cut off afterwards keeps the keys in the wasm memory of the open tab while it retries: at most
   seven passes over the rooms left (the first and six more), each room up to 20 seconds (`ROOM_MS`), 10
   seconds between passes (`RETRY_MS`), so at most 30 s + 7 × 20 s × the rooms left + 60 s; a closed tab
   drops them with the page.
5. **Print, screenshot, shoulder.** The screen shows the code in step 1 of Make only; no screenshot or print
   advice is given and there is no Print button; the file prints.

## 6. What each party can see

| Party | Sees | Does not see |
|---|---|---|
| Relay / server operator (Built) | room ids; member public keys and the whole keyring (roles, membership changes, invite ids and expiries); envelope headers (E1: kind, epoch, key id, sender peer id, signer); record sizes and times; connection times, counts and source addresses (the TCP peer, or behind a proxy listed in `trusted_proxies` the right-most `X-Forwarded-For` entry not itself listed, the left-most when every entry is listed, `curvyo-sync-server/src/forwarded.rs`, Built in PR a1; an `http://` `public_url` is accepted only for a loopback host, `public_url.rs`; held in memory for the limits of ADR 17n3 decision 6 only, never logged or stored); pairing slot numbers and times; backup ids, write keys, sizes | plaintext of records, snapshots, presence, names of documents, devices or workspaces, the pairing code, any key |
| Same, Built in PR b1 | accounts (provider, issuer, subject, display name, first and last sign-in day), session hashes with the hour of last use, sign-in, sign-out, refusal and failure times with the browser's address (`audit.log`); the refused sign-ins of the last 24 hours with their subjects and display names, in memory only | e-mail address, groups, the provider's tokens, the session token itself, document content |
| Same, Built in PR b2a | which room ids belong to which account and which is its device group (`links.json`); per room linked to an account, the other accounts whose device group room shares a member identity with its keyring (from the public keyrings, shown in the operator's `admin disable` table and, from PR b2b, to an admin in the browser by `GET /api/admin/rooms`, §7.1); account status and quota; who linked, disabled, enabled or deleted what and when (`audit.log`); which connection carried which account, by ticket or by the device group room it names (memory only; Frage n3zg A, which adds no file, field or audit line) | names of documents, workspaces, devices or makers; content; the ticket after its use |
| Same, Built in PR b2b | to an admin signed in within 12 hours (§7.1): every account's display name, provider, days of creation and last sign-in, rooms, bytes, quota, status and live sessions; per room of an account the short id (8 hex digits), size, last write day, member count, connections online, other accounts that share a member, members without an account; the refused sign-ins of the last 24 hours with reference, provider, reason and display name (**not** the subject); the settings, the room counts and the configured providers and `[[admin]]` entries (never a secret) | names of documents, workspaces, devices or makers; content; the full room id; the provider's subject of a refused sign-in |
| Same, Built in PR b2a, the client side | per room connection: that the connection's device names a device group room (`DeviceGroup`), and, from a browser with a session, a one-use ticket of an account; the times of the ticket requests (no audit line is written). A device names its group only to the relay the group lives on (equal normalized server address), never to a LAN relay or another cloud, which would learn a stable id that ties all of one maker's devices together (architect review S1) | the browser's cookie value, the person's name, anything in a document |
| Same, Built in PR b4a | which backup record ids belong to which account (`links.json` `backups`, the `backup-linked` audit line, the operator's `admin accounts` size, and `GET /api/account`, which answers the signed-in account its records as `backups: [{id, bytes}]`, criterion 33 c); that a record was read by id and when, from which source address (a read carries no ticket, so the read alone names no account); a wrong code's id has no record and gets the same `unknown` as any id not stored (31d); the id and public write key of every recovery record, and the recovery member's public key in the group keyring. A code restore shows as a sequence: a read of a stored id, then the recovery member admitted to the group room, its `AddMember` of a new identity and that identity's first `Hello`, from one source address, so the server can tell that and when a code was probably used. Never the code, the wrap key, the identity entropy, the write entropy, the made and used days; whether a record is a passkey's or a code's is not stated, but its size (the label is 13 bytes for `Recovery code`, with the server's own address) and a restore's traffic can hint it | the code, any private key, the made and used days |
| Same, Built in PR b4b | that an account started over (`start-over`, with the number of its room and backup links marked old) and when, which is also the fact that the person had no key left for that space at that moment; which room and backup ids are the account's old cloud space (`links.json`), their number, total size and the time of the last write (Unix seconds, the newest file modification of the old rooms; `GET /api/account` answers the signed-in account `old`: rooms, bytes, last write, backups, and the room ids of its old device groups (UX fixes round 1, M1); the operator's `admin accounts` size still counts old links); when the old space was deleted (`old-space-deleted`); the refused fresh sign-ins of both acts with the browser's address (`fresh-signin-refused`). The relay cannot tell which group a ticketed connection belongs to, so a room or backup an old device adds with its own sign-in after a Start over is a current link | names of documents, workspaces, devices or makers; which old room was which workspace; content; any key |
| Same, Built in PR c1 | nothing new in kind: a save or a list change adds one sealed list record in the workspace room and, when the workspace's summary changed, a sealed devices-list record in the group room, which goes out at once or, when the unsent changes are summaries alone, at most once per `SUMMARY_EXPORT_WINDOW_MS` (15 s) per device (E1), so it sees sizes and times of records, not that they hold a summary. A browser now writes the genesis of a workspace room: the sealed content does not say it is a browser (the `browser` mark is inside the devices list), but the connection does: the WebSocket upgrade carries the page's `Origin` and the browser's `User-Agent`, and a signed-in browser calls `POST /api/ticket` with its session cookie before each relay connection (`lib/relayCredential.ts`), from the same source address. A New workspace cancelled after its room was admitted and caught up sends `DeleteRoom` (the session dials again when its link is down); the server sees the room made and deleted. When the relay's `Deleted` does not come within 15 s, the browser sends `DeleteRoom` again at its next start, so the room lives until then. A New workspace cut off (tab closed, crash) after the genesis and before the local record leaves the room with its keyring and, when the relay had stored it, the sealed first snapshot (the list with the document name "Untitled" or the one typed, and the empty document), linked to and counted to the account until the account or the old space is deleted (`docs/technical-debt.md`). Since c1 fix round 8 a New workspace cancelled while the relay had not answered its room yet keeps the room's deletion for the next start too, which sends `DeleteRoom` or learns the room was never made. Since rounds 5 to 8 the relay also sees: a member re-reading its whole room (`since_seq` 0) after a record it could not take, a failed background write, an own acknowledged edit a file lacks (rounds 7 and 8), or a file that lacks a record this run wrote into it, or its own acknowledged version (round 12), at most once per room head; a member that already holds a room joining it again in full after its marker was dropped (rounds 5 and 7); and at a group start a devices-list resend, the whole list when no acknowledged version is stored (round 6). Since c1 fix round 10 the edits of an open workspace document made while its link is offline, resyncing or the room refuses writes go out as one sealed update record, after one record per new picture, when the link is back (before, one record per frame was queued and sent on reconnect), so the relay sees fewer and larger records after a cut; a Discard drops only edits still held (round 11: also when the room's records arrive after it), until the maker edits on in the same open document, which sends them with that edit. Already in the queue, and sent after a Discard too: a push under way when the link dropped, one the full room refused, and every edit made before a silent loss was noticed (up to 4 s after the last message heard). Since c1 fix round 13 a workspace snapshot built meanwhile leaves the held and discarded edits and their pictures out | the summary (`modified`, `bytes`, `pages`, `documents`), names, content |
| Same, Built relay side in plan stage 1 of c2/c3, clients in stage 2 (workspace rooms in all mode: tagged pushes, stream snapshots, conversion) | in a room with tagged data: each record's, tagged snapshot's and blob's 16-byte stream tag, so which records, snapshots and blobs belong to the same stream, how many streams a room has, each blob's size and replacement time, and which streams a subset connection fetches with which cursors and when; that a connection speaks protocol 5 (its `Hello`); a refused older client's `Hello` | what a document stream is: its tag is SHA-256 of a label, the room id and a document id the relay does not know (C5); names, content, thumbnails. Exception (corrected 2026-12-22, architect review 1 of c2): a workspace room's id is the workspace id and the list's stream id is the same id, so the relay can compute `tag(room, room)` and tell which tagged records, snapshots and fetches are the list's (list changes: documents and folders added, renamed, moved, deleted, and summaries) and which are documents' |
| Same, Built 2026-12-24 (UX review S1, machine rooms; Frage 7zr0: B) | per connector room channel: from an owner device that already knows itself as an owner of the room, a connection that carries the account of its ticket, so which account an owner uses for the connector room and when (the `Link` states it anyway); from such a device a signed `Link{machine}` once per session, which links the room to the account (already known at enrolment, `Belongs to`); a refused ticketed connection followed by a second connection without a ticket from the same address, the same room and identity. A member's connection, and an owner's in a browser that does not yet know its role, carries no ticket and no `POST /api/ticket` is made for it, so the cloud learns no account from them | the ticket after its use, the account's name, anything in a job |
| Same, Built in PR c1b | that a person of an account started in a browser: a new room linked to the account as `room` and then as its `group` (two lines `room-linked account=<id> room=<id>` in `audit.log`, first `kind=room`, then `kind=group`), whose keyring names one member, created by a connection with that account's ticket; after a lost race a second such room (its one line is `kind=room`) that its own member deleted at once (`DeleteRoom`; its tombstone stays); in `audit.log` a refused sign-in as `fresh-signin-refused act=found account provider source reason`, and nothing for a sign-in that was accepted; in memory which session confirmed which act and when: usable for less than 300 s, kept until it is taken, asked for after that, the next confirmation of any session is kept or the server restarts (P4a) | the browser's name, any device or workspace name, any key; whether the person made a recovery code (it sees a record and a second member, E6) |
| Same, Built in plan stage 4 of c2/c3 (thumbnail blobs, E4 "Thumbnail blobs") | per document that has one, its thumbnail blob's tag, sealed size (the PNG's plus 103 bytes, so roughly how much detail the 160 x 112 or 80 x 56 picture has) and the times it is put or replaced, and by which connection; that a save's put arrives in the same burst as the list push that names it and shortly after the document's own pushes, so by timing which blob tag belongs to which document stream tag (the two tags are not computable from each other); per browser connection the tags of its `BlobGet`s and when: right after a workspace's list changed, every listed document's whose thumbnail it does not hold under the current hash, in ascending tag order, at most 64 per frame, so how many of the workspace's thumbnails this browser lacked, and later the ones replaced since; which asked tags have no blob (answered empty). A desktop asks for none | the pictures, the document ids and names, the `thumb` hashes (sealed in the list), which rows a browser shows (no request depends on scrolling, Frage 1hhm B) |
| Same, Built in plan stage 5 of c2/c3 (Recent, E1 "Recent") | nothing new in kind: an opening, Remove, Clear list or the switch adds one sealed devices-list record in the group room, an opening at most once per `SUMMARY_EXPORT_WINDOW_MS` (15 s) per device after the first; so the relay sees, by size and time, that the group's list changed shortly after a device bound a document (it can relate the time to that device's workspace room traffic), not that the record is a Recent entry | document ids, workspace ids, names, folder names and times of Recent entries, the switch, what was removed or cleared |
| Same, Planned additions (Built since plan stage 2 of c2/c3: per tag the sizes and times of records and snapshots, hence which records form one document, documents per workspace, each one's size and edit times, and a workspace room's conversion upload; thumbnails since stage 4, row above; the rest Planned) | with stream tags which records form one document, documents per workspace, each one's size, edit and open times, thumbnail sizes (ADR 17n3 decision 9); exactly (ADR 17n3 notes 2026-12-22): per tag the sizes and times of records, snapshots and thumbnail blobs and when a blob is replaced; which tags a browser fetches and when, that is which documents it opens (a desktop, or a browser workspace kept on the device, fetches all and shows none), and which workspace lists it fetches and when (at the first press on a workspace row, an opening from Recent into it, Save to cloud's folder pick; never at the File tab's start, never for Recent); a workspace room's one-time conversion upload; from Recent only that the group room changed and its record sizes, which vary with the length of the opened document's name as list records already do (the names are sealed in the devices list); thumbnails (ADR 17n3 notes 2026-12-22, Frage 1hhm, default B): under B a browser fetches every thumbnail of a workspace right after its list, in tag order, and later only replaced ones, which tells the server nothing beyond the list fetch and the replacement times; under A (fetched near the view) it would learn which documents' thumbnails a browser fetched, when and which together, hence which documents sit next to each other in the sealed tree (same folder, neighbours by name), never a name or picture; under C the same as A for workspaces above 64 documents; channel open times and sizes to connectors | document content, names, thumbnails, Recent, G-code, job names |
| Whoever scrapes the metrics endpoint with its token (Built in stage e1, criterion 98; `curvyo-sync-server/src/metrics.rs`) | seven families: `curvyo_connections{kind}` (`room`, `pairing`, `backup`, `channel`: open connections, a channel counted once), `curvyo_rooms`, `curvyo_stored_bytes` (the sum over rooms), `curvyo_refusals_total{reason}` (the 14 refusal words), `curvyo_nacks_total{reason}` (`rate`, `store`, `full`, `tagged`), `curvyo_logins_total{result}` (`ok`: a browser or app sign-in; `provider-error`: the provider answered an error or refused the code; `refused`: any other failure or a refusal by the filters, **Proposal**), `curvyo_build_info{version}`; counters from the process's start, gauges at the scrape | any id (room, account, member, backup), name, address, document name, or a per-room or per-account figure; every label is a word of the fixed lists (test: a scrape after a job through the cloud holds neither the job's marker, the room id nor the connector's name, `curvyo-connector-server/tests/d3_marker_run_yccg.rs`, stage e3) |
| Reverse proxy / ingress (ADR 49wc; the server reads only its `X-Forwarded-For`, and only when the proxy is listed, Built in PR a1) | everything the server sees, plus every request's headers, the session cookie, bearer tokens and relay tickets in transit, the OpenID authorization code in the callback | content (sealed end to end), keys |
| Network observer between browser or app and the proxy (TLS) | addresses, server name (SNI), sizes, timing | anything inside TLS |
| Network observer on a plain HTTP hop (Built today: a relay on a LAN address over `ws://`; Planned: only on a hop to a server the operator bound to a non-loopback address without encrypting that hop, see §12.3 X5) | everything the server sees, plus cookies, tokens, tickets and codes in transit | content (sealed), keys, the pairing code (CPace) |
| Active attacker on a plain HTTP hop (same condition) | as above, and can drop, delay, replay or inject frames on connections it sits on: store junk records, replace a room's snapshot (clients refuse it; the relay prunes the log tail it claims to cover), exhaust a quota; one online guess per pairing try (at most 5 per code, 1 in 2^25 each) | forge a record, keyring entry, backup write, `DeleteRoom` or job; read content |
| Relay / server operator, of a connector (Built in stage d2b, `curvyo-connector-io/src/cloud/`) | one connection per connector to its machine room with protocol 6: the member id, the source address, `Hello{since_seq: u64::MAX}` (it reads no records), the `Serving` mark, a `Ping` every 20 s; per channel: who opened it to the connector and when, its number, the sizes and times of its Noise messages, and how it ended (`closed`, `limit` when the connector holds 4 handshakes or its last place is an owner's, `protocol` for an opener its own keyring does not list); reconnects after a lost link (1 s doubling to 60 s, each wait times 0.5 to 1.5) and the 60 s retries after a refusal | any connector frame (Hello's `client_name`, jobs, job names, G-code, statuses, logs), the connector's name, its machines; every frame is inside the Noise channel (C15, E11) |
| Members of a machine-linked room (Built in stage d2a; replaces the planned row "Members of a linked room" of ADR m3wr decision 3) | the linking account's display name, by the frame `Owner` (E4), only in rooms linked as `machine`; the relay `Welcome` stays 24 bytes | anything else of the account; in any other room not even the name |
| Observer on the machine's network with a `grbl-tcp` controller (Built; documented exception X4, Frage xznn answered 2026-12-09) | the whole job text, the controller's status and settings, in clear; and, like any peer there, it can command the controller directly | documents, keys, tokens |
| Observer on the local network (multicast) | DNS-SD announcements: service type, name, port, TXT `txtvers`, `proto`, `name` (cloud: `url`; Built, `specs/crx6-connector-three-ways` slice 4: a connector in maintenance mode also `setup=open`, under its host name, while its setup window is open), and Avahi's host name and addresses (§12.3 X2, confirmed by the customer on 2026-12-09; the setup mark by Frage jf5e A on 2026-12-22) | anything else |
| `models.curvyo.org`, the AI model host (Built; ADR 0076, Frage fhad A answered 2026-12-12 for a cloud's origin) | when the maker runs Remove background, Upscale or Denoise in Adjust and the model is not stored yet: one `GET` per model file (and `Range` resumes) with the client's IP address, the time, which model and version (the path), and the user agent (and the TLS server name) | document data, the picture, any cookie (`credentials: "omit"`), any referrer (`referrerPolicy: "no-referrer"`, and the cloud's own `Referrer-Policy: no-referrer`), the cloud's address |
| OpenID provider (Built in PR b1) | that a person signs in to this cloud and when; the cloud's address, as the redirect address; the server's own address and the user agent `Curvyo` on every call the server makes to it (the discovery document, the key set and the token endpoint; one discovery read at every sign-in start); nothing when the person signs out of the cloud only | anything stored or synced, the cloud's sessions, the person's rooms and documents |
| Connector host (Built) | job texts, names and the senders' client names | documents |
| Anyone who reaches the cloud's port or public URL (Built in a2) | `/.well-known/curvyo-cloud`: the setting `name` (default the host of `public_url`, else "Curvyo cloud"; the machine's host name is never read or sent, `well_known.rs` `cloud_name`), the relay protocols (oldest, newest), `login` (`off` or `optional`, the login in force: `off` in slice a and whenever no provider or no `https` `public_url`) and the `public_url`; `/healthz` readiness; the web app's files and so the server's version (`version.txt`) | rooms, keyrings, anything stored (the relay asks for its proofs first, criterion 8) |

## 7. OpenID Connect data flow (Built for the browser in PR b1 and for the desktop app in PR b3; ADR k68q)

Every address the server calls (discovery document, key set, token endpoint) and the
`authorization_endpoint` the browser is sent to must be `https`, or `http` to a loopback host when
the configured issuer itself is a loopback `http` issuer (`oidc_http.rs` `address_ok`); a discovery
document that names another address makes the provider unusable (the start line says why). Every
call: `ureq` 3 on `rustls` with the `ring` provider and the operating system's roots, 10 seconds
from connect to the last byte, no redirect followed, no proxy, the answer read up to 1 MiB; one
`spawn_blocking` per discovery and per callback exchange, awaited under 10 seconds.

Built in PR b2b (ADR k68q note 2026-12-14 (b2), decision 8 item 6), the fresh sign-in of a self-deletion:
`POST /api/account/delete` (a session of an enabled account, the CSRF rule, a body of exactly one key
`name`, which must be byte-equal to the display name, else 400 `{"error":"name"}`; no session 401
`signed-out`) starts a sign-in whose transaction carries `Intent::Delete(<account>)` (no replaced session).
Its authorization request is the same as a sign-in's plus `prompt=login` and `max_age=0`, set through the
`openidconnect` crate's request builder (`add_prompt(CoreAuthPrompt::Login)`, `set_max_age`), so a provider
that honours them asks the person for their credentials again. In the callback every check of the sign-in
below still runs; the ID token verifier of the four fresh acts (this deletion, and since PR b4b and c1b Start over, Delete old
cloud space and Start in this browser, §7.3, §7.4) is given a check of `auth_time`
(`set_auth_time_verifier_fn`, our `callback::auth_time_ok`): the claim must be present and
`now − 300 s ≤ auth_time ≤ now + 60 s` (`AUTH_TIME_MAX_AGE`, `IAT_FUTURE`); a missing, older or later one is
`not-fresh`. The accounts task then compares the token's (issuer, subject) with the account's: another one is
`other-account`. Both are audited `account-delete-refused` (account, provider, source, reason) and are
**not** counted by the throttle (a person's policy refusal, not an attack signal); the old session stays.
Only a fresh sign-in of the account's own identity deletes, in the order of 7.1 with `by=<the account>`.
The answer is `303 See Other` to `<public_url>/#delete=<outcome>&provider=<id>` (`deleted`, `other-account`,
`not-fresh`, `unreachable`, `incomplete`, `failed`, `throttled`; `&wait=<s>` with `throttled`); `deleted` also
clears the session cookie. A callback whose transaction is gone is an ordinary `#signin=incomplete`. An ordinary
sign-in, a browser's or a desktop's, does not ask for `auth_time` (a provider need not send it).

1. Browser `POST /api/oidc/start` with `{"provider":"<id>"}`, `Content-Type: application/json` and
   an `Origin` byte-equal to the origin of `public_url` (else 403) → server makes P4, keeps the
   record in memory, sets `__Host-curvyo-oidc` and answers `{"location":"<authorization URL>"}`
   (429 `{"outcome":"throttled","wait":<s>}` with `Retry-After`, 503 `{"outcome":"unreachable"}`).
   Before it answers, the start reads the provider's discovery document and key set again (one
   such read at a time per provider, shared by every start that arrives meanwhile, under 10
   seconds), so a provider that is down is answered 503 at once instead of sending the person to its
   dead page; a callback uses the discovery it has and, when the last read failed, tries again at
   most every 10 seconds. The read runs in a task of its own, so a browser that disconnects
   meanwhile does not leave the provider marked as being read. A new read keeps the time of the
   last key-set fetch for an unknown `kid`, so the 5-minute rule of step 3 holds across starts.
   The page navigates to the URL: `response_type=code`, `client_id`, `redirect_uri` exactly
   `<public URL>/api/oidc/callback` (never taken from a request), `scope` (configured; `openid`
   always), `state`, `nonce`, `code_challenge`, `code_challenge_method=S256`.
2. Provider → browser → `GET /api/oidc/callback?code&state[&iss][&error]`: server checks the
   throttle, the transaction cookie, the `error` parameter, `state` (by digest), and `iss` (RFC 9207:
   equal to the issuer when present, required when the provider announces it); then calls the token
   endpoint with `grant_type=authorization_code`, `code`, `redirect_uri`, `code_verifier`, client
   authentication `client_secret_basic` (`_post` when it is the only method announced).
3. Server verifies the ID token (the crate checks `alg` (RS256 and ES256 only), signature with the
   key chosen by `kid`, `iss`, `aud` (no other audience is trusted), `exp` against the server's clock
   and `nonce` by digest; the server checks `iat` (not later than now plus 60 seconds, not earlier
   than now minus 10 minutes), `sub` (1 to 255 characters, no control character) and `azp` (when
   present it is the client id, which the crate leaves unchecked); the key set it uses is filtered
   first (RSA moduli below 2,048 bits and EC keys other than P-256 are dropped) and fetched again
   for an unknown `kid` at most once per 300 seconds) and reads `sub`, `preferred_username`, and
   only for configured filters `email`, `email_verified` and the group claim; a string
   `email_verified` fails the sign-in. `auth_time` is read only for the four fresh acts (above).
4. Server stores: issuer, subject, display name (from `preferred_username`, else the subject, at
   most 64 characters and 255 bytes, set once at account creation; control characters (C0, DEL, C1), format
   characters (General_Category Cf, Unicode 16: zero-width and bidirectional ones among them) and U+2028 and U+2029
   are dropped first, and a name that is blank after that, whitespace only included, is replaced by the subject, so
   the name can always be typed), created day, last sign-in day. It stores no
   e-mail, group, profile, picture, access token, refresh token or ID token.
5. Server sets P2 and answers `303 See Other` to `<public_url>/#signin=<outcome>&provider=<id>`
   plus `&ref=<4 characters>` (refused) or `&wait=<s>` (throttled), outcome one of `ok`, `refused`,
   `unreachable`, `throttled`, `incomplete`, `Cache-Control: no-store`, the transaction cookie
   cleared. The fragment holds only these words, the configured provider id (empty when no
   transaction was found), a random reference and a number: no token, code, state, claim or name,
   and a fragment is never sent to a server or proxy.
Desktop app: the system browser runs steps 1 to 4 with `app=<loopback port>` and an app PKCE
challenge; the server then redirects to `http://127.0.0.1:<port>/curvyo-signin` with a one-time code that
the app's host redeems with its verifier for an app session (RFC 8252 §7.3); exactly in 7.2.

### 7.2 Desktop sign-in, app sessions and the key store record (Built in PR b3; ADR k68q note 2026-12-15 (b3), ADR 7xv5 exception X1)

Code: `curvyo-account-core/src/app_signin.rs` (both ends of the wire), `app_code.rs`, `session.rs`,
`sessions_file.rs`; server `api_app.rs`, `accounts_app.rs`, `accounts_sessions.rs`, `api.rs`; app `curvyo-app/src/cloud_signin.rs`,
`cloud_signin_listener.rs`, `cloud_account.rs`; `cloud_account_commands.rs`; `curvyo-storage-io/src/cloud_http.rs`, `cloud_session.rs`, `credentials.rs`
(`fresh_entropy`). The sessions list and revoke are in `accounts_sessions.rs`.

**Entropy.** The host draws 64 bytes from the system's random source (`getrandom`, `fresh_entropy`):
the first 32 are the PKCE verifier, written as 43 base64url characters, the last 32 the app's `state`.
Neither is stored: both live in the memory of the one sign-in until it ends (the verifier text and the
redeem's request and answer are wiped when dropped, the entropy too). The challenge is
`base64url(SHA-256(verifier text as ASCII))` (RFC 7636 section 4.2: the hash of the text, not of the 32
bytes; the test vector of appendix B is in `tests/app_signin.rs`).

**Start.** The host first reads `/.well-known/curvyo-cloud` and `/api/me` (5 seconds each) to learn
the provider's name, binds the listener (below) and opens, with `open::that_detached`, in the system
browser: `GET <cloud>/api/oidc/start?provider=<id>&app=<port>&state=<43>&challenge=<43>`. The query is
exactly those four keys, each once, in any order, no `%` and no `+` anywhere; `provider` is a configured
`[[oidc]]` id, `app` a decimal port from 1024 to 65535 without sign or leading zero, `state` and
`challenge` canonical 43-character base64url texts; anything else (a provider that is not configured included) is 400 `{"error":"invalid"}`. A query
without an `app` key is the one 404 (as a wrong method), and so is a request with an `Authorization`
header (a start takes no credential) and a login that is `off`. The verifier is not in this address; the
`state` is (it guards the listener against other pages, not against this page, below). The server then does what the
browser's start does (the throttle of 30 starts a minute per source, a fresh read of the provider's
discovery, the transaction with its own `state`, `nonce` and PKCE verifier toward the provider, the
transaction cookie `__Host-curvyo-oidc`) with `Intent::App { port, state, challenge }`, and answers `303 See
Other` to the provider's authorization URL with `Cache-Control: no-store`. A transaction of an app never
replaces a session (`replaces` is none), because the system browser may carry the browser's session
cookie: a desktop sign-in never ends a browser's session. A throttled, unreachable or busy start is a
`303` to the loopback address with `outcome=throttled&wait=<s>`, `unreachable` or `incomplete`.

**Callback.** The checks of 7 steps 2 to 4 run unchanged. For an app, the accounts task then applies the
sign-in rules (account found or created, the filters, disabled, `full`, `last_sign_in`) and, instead of a
session, issues a **one-time code**: 32 bytes from the server's `getrandom`, kept in memory as the SHA-256
of the 32 raw bytes with the account, the app's challenge and the expiry (now plus `APP_CODE_LIFETIME`, 60
seconds); at most `APP_CODES_MAX` (10,000) are held, the expired ones are dropped at each issue, and a
restart forgets them all. No session cookie is set; the transaction cookie is cleared. A callback whose
transaction is gone cannot know the app and ends as the browser's `#signin=incomplete`.

**The redirect.** `303 See Other`, `Location: http://127.0.0.1:<port>/curvyo-signin?state=<43>&outcome=<word>&provider=<id>`
and `&code=<43>` (`ok`), `&ref=<4 characters>` (`refused`) or `&wait=<s>` (`throttled`); the words are
`ok`, `refused`, `unreachable`, `throttled`, `incomplete`. The host is always the literal `127.0.0.1`
(RFC 8252 section 7.3), built from the stored port alone, never from a request header and never
`localhost` or `[::1]`. The address carries only our words, the app's own `state`, a configured provider id
(empty for a throttled callback that knew none), a reference, a number and the code; never a token, claim or
name. The code stays in the browser's history and in the address bar: it is single use, dead after 60 seconds
or at the first redeem, and useless without the verifier (the row "Process that receives the loopback
redirect" of 8).

**Redeem.** `POST /api/oidc/redeem`, `Content-Type: application/json`, no `Origin` header (one present is
403 `forbidden`), no cookie read and no `Authorization`; a body of exactly `{"code":"<43>","verifier":"<43>"}`
of at most `BODY_MAX` (1,024) bytes. The accounts task takes the code's entry out of the table (**the code is
used up whatever follows**, also with a wrong verifier), then checks `now < expires`, that the verifier is a
canonical 43-character text whose `SHA-256(ASCII)` equals the entry's challenge, and that the account is still
enabled; on success it appends the audit line, makes a session of kind `app` and answers 200
`{"token":"<43>"}`. Every other case (unknown, used, expired, wrong verifier, a disabled account, a malformed
body) is the one answer 400 `{"error":"invalid"}`, so the answer is no oracle. A failed redeem counts as a
failed callback of its source for the throttle; a blocked source gets 429 `{"outcome":"throttled","wait":<s>}`
with `Retry-After`, a full inbox 503. The code has 256 bits, so the throttle is symmetry, not the defence.
Audit lines (`audit.log`, no secret in any): success `signin account=.. provider=.. source=.. kind=app`; a
failure `signin-failed` with the reason `code`.

**App sessions.** The token is 32 random bytes from the server's `getrandom`, 43 base64url characters, kept
as its SHA-256 in `accounts/sessions.json` like P2, with `"kind": "app"` (a browser's is `"browser"`; any
other word is a damaged file). The limits are those of a browser session: idle 7 days, absolute 30 days,
`last_use` rounded down to the hour, at most 100 live sessions per account (the oldest goes). **An app
session never holds admin rights**: `admin_until` is `null` for every `app` session (a file that gives one
admin rights is refused as damaged), `GET /api/me` answers `"admin":"none"` for it, and `/api/admin/*` and
`POST /api/account/delete` do not accept a bearer (below), so the admin view and the deletion of an account
stay in the browser. A token is accepted only through its own channel: a bearer must name an `app` session,
the cookie a `browser` session.

**The bearer on `/api`.** A request that has an `Authorization` header must have exactly `Bearer <43>`
(scheme case-insensitive, one space, a canonical base64url text), else 401 `{"error":"signed-out"}`; the
cookie is then not read. The routes that take it are `GET /api/me`, `GET /api/account`, `GET /api/sessions`,
`POST /api/ticket`, `POST /api/signout`, `POST /api/signout-everywhere` and `POST /api/sessions/revoke`; every
other method or path with an `Authorization` header is the one 404. The CSRF rule for a bearer request
replaces the `Origin` check: a POST needs `Content-Type: application/json` and **no** `Origin` (a bearer
request with an `Origin` is 403), because a page cannot set `Authorization` across sites without a
preflight, which the server never grants (no CORS), and the app never sends `Origin`. An unknown or ended
session is 401 `{"error":"signed-out"}`, except for `POST /api/signout` and `POST /api/signout-everywhere`:
with an unknown bearer they end nothing, are not an error and answer 200 `{"ok":true}`. `GET /api/sessions` answers `{"sessions":[{"id","kind","created",
"last_use","current"}]}` for the caller's account only, newest `created` first; `id` is the first 16 hex digits
of the stored hash (not secret; the whole hash is never sent) and a row has no address, device or browser
name, because the server keeps none (criterion 38). `POST /api/sessions/revoke {"id"}` looks the id up among
the caller's own account's sessions only (another account's or an unknown id: 400 `{"error":"unknown"}`), ends
it and answers `{"ok":true,"current":<bool>}`; ending the caller's own session is a sign-out (a browser also
gets the cleared cookie, an app deletes its record). Audit `session-revoked account=.. source=.. kind=browser|app`.
A session's end closes no relay connection (criterion 42).

**The listener.** `std::net::TcpListener` on `127.0.0.1`, port 0 (the system picks), IPv4 only: no `[::1]`
and no other interface; peers that are not loopback are dropped. One accept loop on its own thread, one
connection at a time, each read in `READ_TICK` (100 ms) steps for at most `READ_LIMIT` (5 seconds) and at most
`HEAD_MAX` (8 KiB: a read never takes the head past it). Only
`GET /curvyo-signin?<query> HTTP/1.1` (or `/1.0`) whose query has exactly the keys of the redirect above
and whose `state` equals the app's (compared by the digest of both texts) is this sign-in's answer; every
other request that arrives as a head (another path, method, version, state or key) gets `404` with
`Cache-Control: no-store`, `Referrer-Policy: no-referrer`, `Connection: close` and no body, and the loop goes
on. A connection that is silent for `READ_LIMIT`, sends `HEAD_MAX` bytes without the end of the head or meets
Cancel is closed **without any answer**; a head that the peer closes before its blank line is parsed like any
other and, if it is this sign-in's request, is this sign-in's answer. The first right request ends it: the host redeems the code first, then answers `200` with one fixed
page and closes the listener. The page (`curvyo-ui-core/src/account_app_text.rs` `loopback_page`) has
`lang="en"`, one paragraph (the outcome's own sentence and "You can close this tab."), inline style, no
script, no image, no link, nothing fetched; headers `Content-Type: text/html; charset=utf-8`,
`Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'`, `Cache-Control: no-store`,
`Referrer-Policy: no-referrer`, `Connection: close`. The listener also ends at `WAIT_LIMIT` (600 seconds,
the life of the server's transaction) and on Cancel (checked every 25 milliseconds); a request to the port
after it ends is refused by the system. One sign-in runs at a time: a press while one waits starts none.
Exception X1 (12.3) covers exactly this listener.

**Redeem by the host.** `ureq` 3 through `curvyo-storage-io/src/cloud_http.rs` (`UreqCloud`): `https` only
(`https_only`), the system's roots, rustls with the `ring` provider (the "no post-quantum key exchange"
note of `http.rs` applies; a session token lives up to 30 days, accepted), no redirect followed (a 3xx is an
error), no cookie, no `Origin`, an answer of at most `REPLY_MAX` (64 KiB), 10 seconds for the redeem
(`REDEEM_TIMEOUT`) and for each call, 5 seconds for `/api/me` and the well-known document. The address must
pass `check_encrypted` and be `wss`/`https`; the cloud's `public_url` is used for `/api` only when its host
equals the host of the Server row, else the app shows no Account block and sends nothing to it. The host of an origin is compared in lower case, a bracketed
IPv6 literal whole (`[2001:db8::1]`), the port apart. A redeem answered 429 without a `wait` counts as 60 seconds
(`WAIT_DEFAULT`). A Cancel that comes while the redeem runs keeps nothing: the bearer is stored only if the
Cancel flag is still clear when the answer is in.

**The key store record.** The session token is kept only in the system key store through `keyring` 3.6
(`CredentialStore::keychain`): service `curvyo/<slot>` (the installation's slot, as K1), account
`cloud-session:<origin>` with the origin (`https://host[:port]`, lower case, `:443` dropped) of the cloud's
`/api`, value the 43 characters. It is the same type as the catalogue token of ADR 0090 (`AccessToken`:
wiped on drop, `Debug` redacted, no `Display`, `Clone` or `Serialize`). The record is bound to the origin by
its name, so one cloud's token is never sent to another origin; one session per cloud origin. **Only the
system key store**: where there is none (`CredentialError::NoKeychain`) the sign-in is refused before the
browser opens, with the line of the UX notes; the token is never kept in the passphrase key file (E8), in
a file or in memory beyond the call that uses it. The host reads it per command, sends it only as
`Authorization: Bearer` in the request of that command and drops it. Sign out and "Sign out everywhere" delete
the record once the cloud answered 200 or 401; with no answer, or any other answer (403, 429, 503, ...), the
record stays, so the device can end its session when it is connected again. A 401 on any other call deletes
the record and the app then shows "Your sign-in has ended."; a 401 to a sign-out is its success and shows
nothing. Revoking the device's own session in the list deletes it too.

**What crosses to the web view.** The host makes every request; the web view never holds the token. The
commands (`cloud_me`, `cloud_sign_in_start`, `cloud_sign_in_read`, `cloud_sign_in_cancel`, `cloud_sign_out`,
`cloud_account`, `cloud_ticket`, `cloud_sessions`, `cloud_revoke`) return only the cloud's own status and
body, the words of an outcome (`ok`, `refused`, ...), the reference or wait the cloud named, and, when no
browser could be opened, the start address (which holds the port, the challenge and the app's `state`; the
verifier is not in it). The `state` reaches the page only inside that address; it guards the listener
against other pages, not against this page. `cloud_ticket` hands the page a ticket, as the cloud hands a browser page one (P3: single use,
60 seconds); the page presents it to the relay of that cloud only. No command returns, and no error carries, the
token, the code or the verifier, and none returns the `state` of the app except in that start address.

**No token in any log (criterion 40 b).** Server: the code, the verifier, the app's `state`, the
challenge, the token and its hash appear in neither the server's log nor `audit.log` (test in
`curvyo-sync-server/tests/yccg_b3_app_signin.rs`). App: no module of `cloud_*` in `curvyo-app` or `curvyo-storage-io` has a
`println!`, `eprintln!`, `dbg!`, `log::` or `tracing::` (a source guard test, `cloud_account_tests.rs`), and a
test signs in through the real listener with a scripted cloud and finds none of the four secrets in any
answer a command gives the web view, in its `Debug` text, or in any request address. The browser's address
bar and history hold the one-time code (dead after use), never the token.

### 7.1 Deleting an account, the admin window and the admin API (Built in PR b2b; ADR k68q note 2026-12-14 (b2) decisions 3, 5 and 7, ADR zway note 2026-12-14)

**The order** (`curvyo-sync-server/src/accounts_delete.rs`; the actor `by` is the admin's account, the
operator at the admin socket, or the account itself after a fresh sign-in). Nothing is deleted before the
audit line, and the account's record is the last thing that goes.

| Step | What is written | A failure or a crash right after it leaves |
|---|---|---|
| 1 | `audit.log`: `account-deleted account=<id> by=<id>\|operator` | Nothing changed. The request is answered `store` (500); deleting again writes a second line. |
| 2 | `accounts.json` with `status` `deleting` (temporary file, `fsync`, rename), then `sessions.json` without the account's sessions | If `accounts.json` cannot be written: nothing changed, `store`. If only `sessions.json` cannot: the deletion goes on (the status is on disk), the log says so; the leftover records are inert (`me` and every route that needs a session want an enabled account) and the next start drops them. After a crash: the start finds `deleting` and does steps 3 to 5. |
| 3 | The gate without the account: the hub closes every connection whose owner is the account (ticket or named device group), every connection to a room linked to it (`Refused{deleted}`, within one hub handling; a device of the account in a room not linked to it: `Refused{account-disabled}`, and so is its connection between its ticket and its `Proof`, also when headed to its own room, until it hears `deleted` at its next ask) and drops its tickets | Nothing is on disk. The initial gate of a start never counts a `deleting` account as enabled, so a crash leaves no window in which it acts. |
| 4 | The hub deletes each room linked to the account, one by one, in the order of ADR 17n3 decision 7 (the tombstone is a room's commit point; its link goes with it and `links.json` follows); the sealed room directories are removed | A room whose tombstone cannot be written stays, with its link: it is refused `deleted` to everybody (the account is `deleting` and does not come back: Delete again or a start finishes it) and the account stays `deleting` and listed. A tombstone without a removed directory is finished by the next start. Delete again, or a start, deletes the rest. |
| 5 | `accounts.json` without the account, when no room failed | The account stays `deleting` and listed; the start line says `account <id>: deletion not finished, <n> left undone; delete the account again`. |

A start that finds `deleting` accounts finishes steps 3 to 5 once the hub runs and prints
`account <32 hex>: deletion finished`. Nothing of the account is left but its audit lines and
`audit.log` entries of others. Backups of the account join in PR b4 (step 4 will then also delete its
backup links). What a deleted account's devices can do afterwards is criterion 34 as reworded: their
rooms are tombstoned (`Refused{deleted}`), and with login only optional they stay members of other
accounts' rooms until those rooms' admins remove them; on a required cloud after the grace they are
refused `login-required`. The deleted person's next sign-in makes a new account (nothing ties it to the
old one) only with `create_on_first_login` on or with an `[[admin]]` entry that names the identity; otherwise it is
refused `no-account`, like any person without an account.

**What a device is told of each deletion** (the same three cases, b2b UX fixes M1). The server sends one word,
`Refused{deleted}`, for the device group's room and for every room of the account, to the open connection during
step 3, and to every reconnect from then on (first `deleted` by the gate while the account is `deleting`, then by the
tombstone). It says nothing of who deleted the account: the admin in the browser, the person after a fresh sign-in and
the operator at the admin socket look the same to a device. A device that hears it for its **device group's room**
(`WasmDeviceGroup::deleted`): shows the state word "Deleted on the server" on its row and on each synced workspace and
one alert in My devices, "The cloud space of your devices was deleted. Every device keeps its work as
local files." with **OK** (once also as a canvas alert), instead of any sign-in state; ends the session (nothing is
dialled again; a start of the app asks once more and is told again); keeps every local file, workspace and key. **OK**
lets the device go of the dead group (`remove_device_group`), after which it is "Only
this device" and Add device starts a new group. What OK removes on the device: on the desktop the directory `devices/` with its four files, `group.json`, `keyring.log`, `devices.loro` and `library.loro` (the group's sync state: `library.loro` is the library's sync list, a copy of the entries of the synced library, ADR 0062 decision 1; the library's own items are other files, see below); in the browser the `group` record. What stays: every document and workspace file, the library's own items (machines, materials, presets, tools, fonts, palettes: ADR 0062 decision 9, "a removed or leaving device keeps its local library files and forgets `library.loro`"), the device identity, and the group's room keys in the credential store (`room-<hex>`, K2: useless, the room is tombstoned; the same as after Leave or removal, and as a4 does for deleted workspace rooms). Tested: `forgetting_the_group_removes_only_its_sync_state`. A workspace room of the account is refused the same word and is
written off as in a4 ("Deleted on the server", local copy kept). A device that was already refused `login-required`
by a stale ticket (a ticket asked before the deletion and not redeemed in time) still reads that state until its next
ask (the app start, the window focus or ten minutes); then the group's room answers `deleted` first, because a
tombstone is checked before the login rule. Nothing of this reveals more than an account deletion does by itself: no name,
no count.

**The admin window.** A session holds admin rights from a sign-in that an `[[admin]]` entry names, for
`ADMIN_WINDOW` = 43,200 s (12 h) and only in the process in which it signed in (a restart ends every
right). `/api/me` says `active`, `renew` (had them, ended) or `none`. Every `/api/admin/*` request is checked
against the session **at that request** in the accounts task (live session, enabled account, `Session::admin`
now): there is no other freshness. A session with `renew` must sign in again.

**The admin API** (`api_admin.rs`, `accounts_browser.rs`; JSON, `Cache-Control: no-store`; only with login
`optional` or `required`):

| Request | Answer |
|---|---|
| any method, any path under `/api/admin/` from anybody who is not an admin with an active window (no cookie, a regular user, `renew`, a restart), with or without the CSRF proof | the 404 `{"error":"not-found"}` of a path that does not exist, byte for byte (criterion 37); also an admin's unknown path and method |
| `GET /api/admin/overview` | `settings` (as `accounts.json`), `effective_login`, `rooms` (`total`, `unlinked`, `unlinked_bytes`), `providers` (`id`, `name`, `issuer`, `email_domain`, `allow_group`, `ready`; no secret), `admins` (`provider` with `subject` or `group`; read only from the configuration file) |
| `GET /api/admin/accounts` | by name then id: `account`, `name`, `provider` (its name), `created`, `last_sign_in`, `admin`, `own` (the row of the admin who asks), `rooms`, `bytes`, `quota`, `status`, `sessions`; an account made by Allow that has not signed in yet shows `last_sign_in` equal to `created` (the file format has no "never") |
| `GET /api/admin/rooms?account=<32 hex>` | the disable warning: per linked room `room` (the first 8 hex digits), `bytes`, `last_write` (`YYYY-MM-DD` or `null`), `members` (public keyring), `online`, `also_used_by` (display names of other accounts whose linked device group room shares a member identity with it), `members_without_account`; 400 `unknown-account` |
| `GET /api/admin/identities` | `login` (the login in force), `started` (when the server started, Unix seconds) and the refused sign-ins of the last 24 hours (`identities`: `time`, `provider`, `ref`, `reason`, `name`), without the provider's subject (the operator's `admin identities` has it) |
| `POST /api/admin/settings` (CSRF; body ≤ 1 KiB, unknown keys 400) | `{"key","value"}` for `login` (`optional` or `required` only: `off` is 400 `invalid`, the operator's command, so the view cannot lock its own user out), `grace_days`, `grace_end` (`YYYY-MM-DD`), `create_on_first_login`, `room_quota`, `total_quota`; the new settings (and `unreachable`, `rooms`); 400 `no-provider`, `no-https`, `not-required`, `day-in-the-past`, `invalid`; 500 `store` |
| `POST /api/admin/account` (CSRF) | `{"account","action":"disable"\|"enable"}` → `{"ok":true,"changed":bool}`; `"quota"` with `quota` (≥ 1,000,000 or `null`); `"delete"` with `name` (byte-equal to the display name, else 400 `name`) → `{"ok":true,"rooms":n,"bytes":n}` or 500 `{"error":"store","failed":n}` when the account stays `deleting`; 400 `unknown-account`; `"disable"` and `"delete"` of the admin's own account are 400 `own-account` (nothing changes) |
| `POST /api/admin/allow` (CSRF) | `{"ref"}` (any case) → `{"ok":true,"account":"<32 hex>"}`; 400 `unknown-ref`, `filtered` (the refusal came from a provider's e-mail domain or group filter), `disabled`, `full` |

Nothing an admin can do through this API adds, changes or removes a provider or an `[[admin]]` entry: there is
no route or setting for either, and the sign-in of a new admin needs the configuration file. Allow creates
the account of the refused identity (provider, configured issuer, subject, display name from the refusal)
once, appends `account-allowed` first, and removes every listed refusal of that identity; the account may be
disabled or deleted afterwards like any other. Every state-changing admin act appends its audit line
(`by=<admin's account id>`) before it changes anything.

An admin cannot disable or delete **his own account** here: both are refused 400 `own-account` and the page greys
them on his row. Deleting oneself needs the fresh sign-in of "Delete my account" in the panel (above), which this
route does not ask for; disabling oneself would end his sessions and refuse his next sign-in `disabled` until the
operator's `admin enable`. Enable and quota of one's own account stay possible. There is no "last admin" rule: admins are
configuration entries, not accounts, and the operator's socket can always enable an account.

### 7.3 Start over and the old cloud space (Built in PR b4b; criteria 32c and 32d, ADR k68q note 2026-12-16, ADR zway note 2026-12-16)

**What the two acts do, in one place.** Start over with an empty cloud space does **not** delete anything. It
marks every link the account holds at that moment (its `group` link, every `room` link, every backup link) as
**old**; together the old links are the account's **old cloud space**. The browser that asked then founds a new
device group, which becomes the account's one current `group` link. The old rooms and backup records stay stored
and counted to the account's storage; the old group's devices keep syncing and keep acting for the account, also
where a login is required, until the old space is deleted. Delete old cloud space deletes every room and backup
record of the old space from the server. Neither act changes any key: no key is opened, reset, rotated or
re-keyed by the server or by the browser's Start over (a key that is lost stays lost; the old documents can still
be opened by whatever holds their keys: a passkey, a recovery code or an old device). A repeated Start over marks
the then-current links old too, and they join the same old space (one old space per account). An old room link changes only by deletion; an old backup link by deletion or by the move of §8 "An account that
holds a record's write key" (it then becomes that account's current link, and Delete old cloud space no longer deletes it).

**The two routes** (`curvyo-sync-server/src/api_old_space.rs`, `accounts_old_space.rs`, `api_fresh.rs`; `api.rs` dispatch).
Both are `POST`, under `/api`, for a **browser session only** (`me(token, SessionKind::Browser)`):

| | `POST /api/account/start-over` | `POST /api/account/delete-old` |
|---|---|---|
| Body | exactly `{"name": "<typed display name>"}` (`deny_unknown_fields`, at most `BODY_MAX` = 1,024 bytes) | the same |
| Needs | `Content-Type: application/json`, `Origin` equal to the public URL's origin (`csrf_ok`), the session cookie | the same |
| `200` | `{"location": "<provider authorization URL>"}` and a transaction cookie (as `/api/account/delete`) | the same |
| `400` | `{"error":"invalid"}` (not exactly one key `name`, not JSON, too long); `{"error":"name"}` (not the display name, case-sensitive) | the same |
| `401` | `{"error":"signed-out"}` (no cookie session of an enabled account) | the same |
| `403` | `{"error":"forbidden"}` (content type or `Origin`) | the same |
| `404` | `{"error":"not-found"}` for any `Authorization` header (an app session's bearer) and with login off | the same |
| `409` | `{"error":"none"}` (the account has no room link, no backup link and no old space); `{"error":"full"}` (below) | `{"error":"none"}` (no old link) |
| `429`, `503` | `{"outcome":"throttled","wait":<s>}` with `Retry-After` (the sign-in start throttle); `{"outcome":"unreachable"}` (provider not configured or not reachable); `{"error":"busy"}` with `Retry-After: 1` | the same |

Neither route is in `bearer_route`, so a desktop's app session gets the `404` of a path that does not exist. The
provider is asked for a new login (`prompt=login`, `max_age=0`) and the callback acts only when `auth_time` is within
`AUTH_TIME_MAX_AGE` = 300 s **and** the identity is the account's own (issuer, subject). When `auth_time` is not within 300 s or the identity
is another, it appends `fresh-signin-refused` (`reason=not-fresh|other-account`) and changes nothing. An account that is no longer
enabled gets `failed` and a quota without headroom gets `full`, both with no line and nothing changed. The callback sets or clears no session cookie; only
`#delete=deleted` of an account deletion clears it. It answers with a `303` whose fragment holds, keys in this order, only these words:
`#start-over=<outcome>&provider=<id>[&wait=<s>]` with the outcomes `done`, `other-account`, `not-fresh`, `full`,
`failed`, `unreachable`, `incomplete`, `throttled` (with `&wait=`); `#delete-old=<outcome>&provider=<id>[&wait=<s>]` with `deleted`,
`other-account`, `not-fresh`, `failed`, `unreachable`, `incomplete`, `throttled`. `provider` is the configured provider id, empty for `throttled`. A callback whose transaction is not found (cookie
missing or expired) cannot tell the act and answers `#signin=incomplete&provider=`. The page reads the fragment once and removes it.

**Quota headroom.** Start over is refused `full` (at the start, and again in the callback before anything is written) when
the account has a quota and the quota less the bytes of every room linked to the account, old ones included (backup records are not counted), is below
`START_OVER_HEADROOM` = 1,048,576 bytes (1 MiB; `curvyo-account-core/src/start_over.rs`). The headroom is the room the new
group needs for its keyring, its devices list and its first snapshot. The smallest quota an admin can set
(`QUOTA_MIN` = 1,000,000 bytes) is below the headroom, so such an account always gets `full`
(`docs/technical-debt.md`). An account without a quota is never refused `full`.

**Start over, the order** (`accounts_old_space.rs` `start_over`, `hub_old_space.rs`):

| Step | What | A failure or a crash right after it leaves |
|---|---|---|
| 1 | the callback: `auth_time` within 300 s and identity the account's, else `fresh-signin-refused act=start-over ...` and `not-fresh` or `other-account`; account enabled, else `failed` with no line; headroom, else `full` with no line | nothing changed |
| 2 | the hub appends `start-over account=<id> rooms=<n> backups=<n>` | nothing changed (a line without effect); outcome `failed` |
| 3 | the hub marks the links old in memory (`Relay::start_over`, `Backups::start_over`) and writes `accounts/links.json` once (temporary file, `fsync`, rename, directory `fsync`) | a failed write: the hub puts back what the file holds, outcome `failed`, nothing changed. If the write fails after the rename (the directory sync), the file already holds the marks: the next change of any link writes the unmarked table again, a restart before that comes up in state S; either state is consistent and loses nothing (`docs/technical-debt.md`). A crash after the rename: the old space is set aside and the account has no current group (state S, below) |
| 4 | `#start-over=done`; the browser founds its group (below) | before the group's first connection: state S. The first connection done and the keys not yet stored (the page closed between): one **current** room, linked to the account, that no device holds, counted to its storage; a later Start over sets it aside, an account deletion deletes it. Keys stored and the `Link` not sent: this browser holds its group, the account has no current group, and the Account block offers b2a's "Link to my account" |

With no current link (state S, or a second press) step 3 marks nothing and the outcome is still `done`. No
connection is closed, no session ends, and the gate does not change.

**Founding the new group** (the browser; `frontend/src/hooks/useGroupFounding.ts`, `useFounding.ts`, `useStartOver.ts`). The browser creates a new device
group exactly as a first start does: a new room id and new random keys, this browser its first device and admin. Its first connection
carries the session's ticket (as every signed-in browser's socket does), so the cloud links the group's room to the account as a
current `room` link and, on a cloud that requires a login, admits it. After the group's `Welcome` the browser stores its keys and files and
waits for that; a failed write ends the founding with "This browser could not store the keys of your new devices, so nothing was linked." and no `Link`, and the retry writes what was not written again (when only the keys were refused, the group record is stored all the same, so a reload shows this browser in a group that is not linked to the account); only after both writes succeeded does it send `Link{group}`, which the relay answers `LinkDone{done}` and makes the account's one current
`group` link (`linked-account` if the account already has a current group). It does this in two cases only:

- on the return `#start-over=done`, after the cloud confirmed the act: the page asks
  `POST /api/account/confirmed` with `{"act":"start-over"}` (§7.4) and founds on its `200` only. It asks only when it is signed in, this
  browser holds no device group, this tab is the browser's device, and the account has an old space and no current group. On every other
  answer it founds nothing: on `409`, `401` and any answer it does not know it shows no line and reads the account again; when the cloud does not answer (no answer, `502`, `503`, `504`) it
  shows "Start with an empty cloud space" with "not connected". Where only the tab is the wrong one, it asks nothing and shows
  "This device is open in another tab. Close the other tab, then try again." under that button;
- on the press of "Start with an empty cloud space" (state S).

In both cases only while the account has no current group and this browser holds no device group other than the one its own failed founding
made (the retry waits for that group again; a group the cloud refused is let go and a new one is founded).

**History: the gap of PR b4b, closed in PR c1b.** In PR b4b the page founded on the address `#start-over=done` alone. A link that ends in it, opened by
a person whose browser was signed in and held no device group, on an account without a current group, therefore made that browser found a group
and link it to the account, with no confirm and no fresh sign-in. The link gave its author no key, no data and no session: the group and its keys were made
in the person's own browser. Since PR c1b such a link founds nothing, unless this session
holds a confirmation of that act that was not taken yet (the residual in §8) (tests `frontend/tests/startOver.test.ts`,
`curvyo-sync-server/tests/start_here.rs`).

"Start with an empty cloud space" asks for no confirm and no fresh sign-in: it touches nothing old, and linking a group to an
account that has no current group is the ordinary `Link`. If two browsers of an account in state S both continue, the second `Link` is
refused `linked-account` (`docs/technical-debt.md`).

**State S, "set aside, not started":** `GET /api/account` answers `old` non-null and `linked_group` null.

**What the relay does with old links** (`curvyo-sync-core/src/relay/old_space.rs`, `link.rs`, `gate.rs`, `owner.rs`):

| Case | Rule |
|---|---|
| a device that names its old group | `owner_at_proof` is unchanged: it still acts for the account, also on a required cloud past the grace |
| `Link{group}` for a room whose link is old and of the same owner | answered `LinkDone{linked-account}`, nothing written (the account has moved on) |
| `Link{room}` for a room whose link is old and of the same owner | answered `LinkDone{done}`, nothing written; the link stays old |
| `Link` for a room linked to another owner | `LinkDone{linked-room}`, as before |
| `Link` on a connection without a ticket | `forbidden`: a device of the old group that is not signed in cannot link anything, so it cannot make its group current again |
| `BackupLink` of a new record when the account lists 64 records, old ones included | refused `too-large`: old records count against `BACKUPS_PER_ACCOUNT_MAX` until Delete old cloud space |
| a room created by a connection **without** a ticket whose owner comes from an old group link | linked `old` (it goes with the old space) |
| a room or a backup record created by a connection **with** a ticket | linked current: the relay cannot tell which group a ticketed connection belongs to (a known gap, §9) |
| the owner's quota (`owner_cap`) | sums every link of the owner, old ones included; backups stay uncharged |

**Delete old cloud space, the order** (`accounts_old_space.rs` `delete_old_space`). The accounts task runs one act at a time, so
Start over, Delete old cloud space and Delete my account never interleave.

| Step | What | A failure or a crash right after it leaves |
|---|---|---|
| 1 | the callback checks as above (`act=delete-old`); the hub lists the old rooms and counts the old backup records; none: outcome `deleted` | nothing changed |
| 2 | `audit.log`: `old-space-deleted account=<id> rooms=<n> backups=<n>` | a failed append changes nothing; outcome `failed` |
| 3 | each old room, the old device group rooms first so that the old devices cannot keep making rooms while the rest is deleted, then the others in ascending id order, is deleted by the hub as an account deletion deletes a room (ADR 17n3 decision 7: the tombstone is the room's commit point, its link goes with it, `links.json` follows, the sealed directory is removed); a room already gone counts as done; every connection to a tombstoned room, any member's, gets `Refused{deleted}` | the rooms not reached stay old, linked, counted and listed; the outcome is `failed`; pressing again deletes the rest (no "deleting" status, no resume at start) |
| 4 | the hub deletes every old backup record: each record's file, then `links.json` once | a crash between: links of absent files are dropped at the next start; before: they stay old and listed |
| 5 | outcome `deleted` when nothing failed, else `failed` | |

The page treats `deleted` while `GET /api/account` still names an old space as `failed`. What is deleted: the old group's room and
every old room (workspaces and machine rooms the account had linked; a room shared with other makers is deleted **for every
member**), their tombstones stay, and every old backup record (so the old group's recovery code and passkey backups restore nothing
afterwards). What is not: the account, its sessions, its current links, rooms of other accounts in which old devices are members,
rooms that were never linked to the account. Devices keep their local copies of everything. A device of the old group that
connects afterwards hears `Refused{deleted}` for its group's room and shows the group alert "The cloud space of your devices was deleted.
Every device keeps its work as local files." on a desktop, "The cloud space of your devices was deleted." in a browser, which keeps no work as files it can reach (the same word as for an account deletion, so the text is true for both); on a cloud that
requires a login its connections now have no owner: during the grace they are told its end, after it they are refused
`login-required` in rooms they still use, until the device signs in.
Delete my account after a Start over deletes old and current links alike (§7.1 is unchanged).

**What the browser shows.** `GET /api/account` answers the signed-in account (cookie or bearer) `rooms` and `bytes` (every link, old
ones included), `linked_group` (the **current** group's room, `null` in state S and after Start over until the browser's `Link{group}` is
done), `backups` (the current records only) and `old`: `null`, or `{"rooms": n, "bytes": n, "last_write": <Unix seconds, 0 when
unknown>, "backups": n, "groups": ["<32 hex>", ...]}` (no names; `groups` is the room ids of the account's old **device groups**, ascending,
and no other room id: it is the account's own data, shown to the signed-in account only, so that a browser whose own group is one of them
knows it still acts for the account and shows "Linked" and no Link row; the page never shows an id; `rooms` counts them too, and `rooms` 0
with `backups` above 0 is "key backups only"). Any signed-in browser
of the account shows the "Old cloud space" row while `old` is non-null, also a browser of an old group. The desktop shows nothing of
this (it holds an app session, which the two routes refuse).

### 7.4 Start in this browser (Built in PR c1b; criterion 133, ADR 0040 and ADR k68q notes 2026-12-21 and 2026-12-22)

**What it does.** A person with an account and no device founds, in a browser, the device group that a desktop makes at its first
start: a new group with new random keys, this browser its first device and admin, linked as the account's one current `group`. Nothing
old exists that it could touch, so nothing is typed and nothing is set aside. It is offered in the Account block to a browser that is signed in
with a browser session and holds no device group, on an account with no current group and no old cloud space; a workspace left in that browser from
an earlier group does not hide it. The order: a confirm with Cancel, `POST /api/account/found`, the fresh sign-in at the provider, the return, the
question `POST /api/account/confirmed`, the founding, then the offer of a recovery code (E6, 5.5), which the person can decline.

**The two routes** (`curvyo-sync-server/src/api_old_space.rs`, `accounts_old_space.rs`, `api_confirmed.rs`; `api.rs` dispatch). Both are
`POST` under `/api` for a **browser session only**; neither is in `bearer_route`. The checks run in the order of the rows, except that a queue of the accounts task that is
full already answers `503 busy` right after the `404`, before the `403`:

| | `POST /api/account/found` | `POST /api/account/confirmed` |
|---|---|---|
| `404` `{"error":"not-found"}` | login off, or any `Authorization` header | the same |
| `403` `{"error":"forbidden"}` | content type not `application/json`, or `Origin` not the public URL's origin (`csrf_ok`) | the same |
| `400` `{"error":"invalid"}` | the body is not exactly the empty object `{}` (at most `BODY_MAX` = 1,024 bytes) | the body is not exactly `{"act":"found"}` or `{"act":"start-over"}` |
| `401` `{"error":"signed-out"}` | no cookie session of an enabled account | the same |
| `503` `{"error":"busy"}`, `Retry-After: 1` | the accounts task or the hub did not answer | the accounts task did not answer |
| `409` | `{"error":"linked"}`: the account has a current `group` link or any old link; then `{"error":"full"}`: the headroom of §7.3 is not left | `{"error":"none"}`: this session has no confirmation of that act that is younger than 300 s and not taken |
| `503`, `429` | in this order: `503 {"outcome":"unreachable"}` when the account's provider is not configured; `429 {"outcome":"throttled","wait":<s>}` with `Retry-After` when the source's starts are limited; `503 unreachable` when the provider's discovery does not answer; `429` with `wait` 60 when the transaction table is full. `503 unreachable` is also the answer when the accounts task takes no message during these steps or the server's random source fails | |
| `200` | `{"location": "<provider authorization URL>"}` and a transaction cookie; the authorization request carries `prompt=login` and `max_age=0` | `{"ok":true}`, and the confirmation is used up |

**The callback of `found`**, after the checks every callback runs (§7), in this order: the account is enabled, else `failed`; `auth_time` within 300 s
(`AUTH_TIME_MAX_AGE`), else `not-fresh`; the identity is the account's own (issuer, subject), else `other-account`; the hub answers, else `failed`; the account
still has no current `group` link and no old link, else `linked`; the headroom is left, else `full`; then the confirmation is kept (P4a) and the outcome is `done`.
`not-fresh` and `other-account` append `fresh-signin-refused act=found account=<id> provider=<id> source=<ip> reason=<word>`; `incomplete` and `unreachable`, which end the
callback before these checks, append `signin-failed provider=<id> source=<ip> reason=<word>` (no line when the accounts task did not answer); `throttled` appends `signin-throttled source=<ip> reason=callbacks` for the first
refusal of a block; `done`, `linked`, `full` and `failed` append no line. The answer
is a `303` to `#found=<outcome>&provider=<id>[&wait=<s>]` (`provider` is empty for `throttled`) with one of nine words: `done`, `other-account`, `not-fresh`, `linked`, `full`, `failed`,
`unreachable`, `incomplete`, `throttled` (with `&wait=`). A transaction that is gone names no act and answers `#signin=incomplete&provider=`. The route and its callback
write no link, no room, no backup record and no account; they set and clear the transaction cookie and never the session cookie. What they can write is what
any request or sign-in writes: the session's hour of last use, the audit lines above, and at the start `signin-throttled source=<ip> reason=starts` for the first refusal of a block.

**The founding** (the browser; `useStartHere.ts`, `useFounding.ts`, `useGroupFounding.ts`; the rules in `lib/startHere.ts`, `lib/founding.ts`, `lib/dropFounded.ts`). On
`#found=done` the page asks `confirmed` with `{"act":"found"}` once by itself, and again at each press of the button after a question the cloud did not answer or after a return in a tab that was not the browser's device (there it asks nothing by itself, says that the device is open in another tab, and the button asks once this tab is the device); only when it is signed in, the browser holds no group, this tab is the browser's device, and the account's answer names no
group and no old space. At such a press it also asks when that answer could not be read, so it does not know either; a group the account has by then is not replaced: the relay answers the `Link` `linked-account`. It founds on `200` only. Then: (1) a new room id and new random keys, the genesis on a connection with the session's ticket, so the room is linked to the account as
`room`; (2) after the relay's `Welcome` the room's keys and the group record are stored in this browser (5.2); before that nothing of the group is written there; (3) only after both writes
succeeded `Link{group}`. A cut leaves:

| Cut | This browser | The account |
|---|---|---|
| at the provider, or the return never loaded | nothing | nothing |
| after `done`, before the question or the genesis | nothing | nothing; the confirmation ends by itself |
| after the genesis arrived, before the keys are stored | nothing. In this founding the keys are written first and the group record only after that write succeeded (`lib/groupWrites.ts`; every other group's record is written also when its keys were refused), so a refused key write leaves no record either. Keys alone, without a record, stay when the cut falls between the two writes or the record is refused: they open only the empty room | one empty room, linked as `room`, that nobody can open (§9) |
| keys stored, `Link{group}` not answered `done` | its own group, not the account's; the Account block offers "Link to my account" | one room linked as `room` |
| after `LinkDone{done}` | the group | the group is the account's current one |

A founding that failed before the keys were stored may be tried again without a new sign-in for less than 300 s after the `200`, measured by the page's clock; the page keeps the group it made in memory for
that and shows the browser as being in no group. The retry belongs to the person the page had read when it asked the cloud (`useStartRetry.ts`): the page forgets it, and lets that group go, as soon as it reads from
`GET /api/me` that nobody or another person is signed in, and at the press it asks `/api/me` once more and founds only when the answer names the same person; without an answer it founds nothing. An unread `/api/me` keeps the person read last, so a change after it is noticed too; a `200` that arrives after the page has read nobody or another person founds nothing. "The same person" is
the provider id and the display name, all that `/api/me` tells: two accounts of one provider with the same display name are not told apart, and a session that changes after that last answer is not noticed before the page reads `/api/me` again. The `Link{group}` of a founding (this one and Start over's) is sent only over a connection whose ticket names the account of the ticket that opened the group's first connection (`lib/foundingLink.ts`): when the session becomes another person's in between, nothing is linked by the founding, and the group stays as in the fourth row until somebody presses "Link to my account". A session that changed before that first connection is not noticed by this. Restore my devices and Join drop it; its room, if it was made, then stays as in the third row.

**Two browsers at once.** Both may be confirmed and both may make a room. The relay accepts one current `group` link per account; the other `Link{group}` is answered
`linked-account`. When that answer arrives within 30 s of the `Link` (`FOUND_MS`), that browser sends `DeleteRoom` for its room, if the group is online then (E4: signed by the group's admin, here itself, over the connection's nonce), waits for the deletion at most 5 s, removes the
group record and the room's keys from its storage and shows "Restore my devices". It does this only after the word `linked-account`, only for a group this page made itself since it was
loaded and still holds, and only when the group's keyring names no other member; never for a group read from storage. A room whose deletion was not sent or did not arrive stays as in the third row above. When `linked-account` comes later than 30 s, nothing is deleted: the browser stays
in its own group, stored here and not the account's, and its room stays linked as `room` (the fourth row above; `docs/technical-debt.md` "An empty group room can stay after a cut or lost founding"). When the page may not drop the
group, it also keeps it, and the Account block says that another browser was first.

**Enforced by the server:**

- the start carries the cookie of a live browser session of an enabled account, a JSON content type and an `Origin` header equal to the public URL's origin. In a browser only a page of that origin can send this; a program that has
  the cookie can send any `Origin`;
- the sign-in is the account's own identity, with `auth_time` within 300 s at the callback;
- no current group, no old space and the headroom, at the start and again at the callback;
- a confirmation is given only to the session that started the act, only for that act, once, and within `CONFIRMED_LIFETIME` of the callback;
- one current `group` link per account, whoever asks;
- where a login is required, a room is made only by a connection with a ticket (or of a linked group).

**Kept only by the page:** that it asks for the confirmation before it founds; the confirm with Cancel; that this browser holds no group; the 300 s of a retry and the person it belongs to; the deletion of the
loser's room.

**Not enforced by anyone:** that a group is founded or linked only after a fresh sign-in. The genesis and `Link{group}` ask for a ticket, not for a confirmation, and the relay cannot tell a
group a page just founded from one a desktop links. Whoever can run script in the page or holds the session cookie can found a group and link it to an account that has none, as since PR b2a. The fresh sign-in and the
confirmation protect the person from an address and from a press they did not mean, not from a stolen session. `auth_time` is checked at the callback and the confirmation can be taken for
300 s after it, so a founding can start up to 600 s after the login, and a retry of the page up to 300 s after that.

## 8. Threat model

Moved here from `specs/yccg-cloud/adrs.md` on 2026-12-08 and revised for Fragen kvpe B and
eypw A. "Stopped by" names the decision.

| Actor | Can | Cannot | Stopped by |
|---|---|---|---|
| Unauthenticated peer that reaches the server | fetch the web app, see `ok` on `/healthz`, try admission and sign-in starts | learn whether a room, account or machine exists; read or write a record; hold more than 16 unauthenticated connections per address (512 in total) | ADR 17n3 decision 6, keyring admission (ADR 0031) |
| Internet peer (cloud reachable publicly) | the same from many addresses; create rooms where login is not required | the same; create rooms where login is required | ADR zway decision 3, ADR 17n3 decision 6, quotas |
| Curious or malicious operator | everything in §6 for the server; withhold, delay, delete records; disable accounts; change the config file or the environment, hence name admins and providers | read content, names, thumbnails, Recent, jobs; forge keyring entries; swap keys unnoticed in pairing or a channel; start a job; unlock keys with a login | ADR 0008 sealing, ADR 0010 signed keyrings, CPace and check words (ADR 0040), Noise `KK` (ADR 0070), ADR zway decision 4 (no escrow) |
| Reverse proxy or ingress (honest-but-curious or compromised) | everything the operator sees; replay a captured session, bearer or ticket while valid, hence act as any signed-in account including an admin (delete rooms and accounts, change quotas) | read content or keys; forge records or keyring entries; start a job without an owner's device key | sealing, keyring, Noise; residual: account impersonation by the TLS terminator, inherent to TLS termination (ADR 49wc decision 7) |
| Attacker on the proxy-to-server hop | nothing while the hop is loopback (the server's default listen, ADR 7xv5 decision 5); where the operator bound a non-loopback address and the hop is not encrypted (no mesh mTLS, no encrypted cluster network): sealed room records, but the whole cleartext HTTP, including session cookies, OpenID callback parameters and relay tickets, and with them sessions to replay (active: as §6 "active attacker on a plain HTTP hop") | content, keys (sealed end to end) | loopback default (ADR 7xv5); beyond that the operator's responsibility (Frage 4vp1, answered 2026-12-09; X5); `technical-debt.md` "The server cannot check that the hop to it is encrypted" |
| Attacker on the workshop network | today: everything on a plain `ws://` relay link and a `grbl-tcp` link; after ADR 7xv5: the `grbl-tcp` link only (kept as the documented exception X4, Frage xznn) and the announcements | read or alter any TLS link (relay, connector listener, `curvyoctl`, downloads) | ADR 7xv5; TLS 1.3 with pinning (ADR 0035) |
| Compromised OpenID provider | issue an ID token for any subject of that provider, hence sign in as any of its accounts, including admins named by subject or group | read content or unlock keys; reach another provider's accounts | identity = (issuer, subject) (ADR k68q decision 4); end-to-end keys independent of login (ADR zway) |
| Stolen device key of a linked device group (Built in PR b2a, Frage n3zg A) | act as that device without a session: sync, write, create rooms charged to the account, pair, and (DEV-ROLE A) add identities of its own to the group, which act for the account too | send `Link`, call `/api`, obtain a session or a ticket, administer; read what is sealed after its removal; stay after "Remove device" (on a required cloud after the grace its other connections close at once) | ADR zway note "Frage n3zg answered A", ADR 0040 decision 8, ADR k68q decision 5. **Residual after a disable (architect review R2):** a disable ends the key's open connections and its owner within 1 s, so a device that names its group is refused `account-disabled`; but a holder who leaves out `DeviceGroup` still enters, without an owner, every room it is a member of that is not linked to the disabled account, wherever connections without an owner are admitted (login `off` or `optional`, or a required cloud during the grace). Only "Remove device" ends that, in a frozen group (ADR 0040 Frage 146) nothing does until the group is dissolved. After the grace on a required cloud a connection without an owner is `login-required`. The honest app always names its group, so criterion 34 holds for it; the residual is the thief's choice to stay anonymous |
| Co-maker who adds another maker's device key to his own linked group (Built in PR b2a) | nothing for that device: it names its own group | make that device act for his account, take its owner away, or have it refused by disabling his own account | `DeviceGroup` (ADR zway note "Frage n3zg answered A") |
| Thief of the desktop's key store entry (same-user malware, an unlocked stolen computer; Built in PR b3) | call the bearer routes as the account until the session ends (30 days at most): `/api/me`, `/api/account` (which also lists the ids and sizes of the account's backup records, PR b4a), tickets (hence `Link` and a genesis charged to that account), list and end sessions, sign out everywhere | administer (an app session never holds admin rights), delete the account (browser only, fresh sign-in), read content or unlock keys (those are K1/K2, not the login), use the token at another origin (the entry is bound to its origin) | ADR k68q note b3; the sessions list and Sign out everywhere, a disable (all in 7.2) |
| Process that receives the loopback redirect or reads the code (a proxy that logs `Location`, the browser's history; Built in PR b3) | nothing beyond making that one sign-in fail | redeem the code without the verifier (S256), after 60 seconds or a second time | RFC 7636 PKCE and `app_code.rs` single use (7.2); RFC 8252 section 8.1 |
| Another local user of the same computer (Built in PR b3) | read the loopback port, the `state` and the challenge from the process list (on Linux they are in the argument list of the program that opens the browser); make the desktop's sign-in fail with a forged request (a denial only, counted by the throttle); **residual:** lure the person into opening a start address he made with his own challenge and port, which, where the provider signs the person in silently, gives him an app session of that person | bind the app's port (Linux `SO_REUSEPORT` needs the same user, Windows refuses another account's reuse), redeem the app's own code (no verifier), obtain admin rights or delete the account | PKCE; app sessions are never admin; the session shows as "Desktop app" in the sessions list and is revoked there. Recorded as `technical-debt.md` "A desktop sign-in link can be replayed by another user of a shared computer" |
| Malicious web page in the person's browser (Built in PR b3) | navigate to a start address; send requests to a guessed loopback port | call any bearer route (it has no token, and no CORS preflight is ever granted), end or answer the app's sign-in (it does not know the `state`) | 7.2 bearer rule and listener |
| Stolen browser profile | act as that browser device; use its session until it ends | survive removal from My devices; keep a session after "Sign out everywhere" or a disable | ADR 0040 §8 removal and rotation, ADR k68q decision 5 |
| Stolen connector host | read job texts and token hashes, run jobs while enrolled | read documents; stay in the machine room after removal or rotation; edit `admin.log` or `jobs.log` unnoticed by an owner app: the chain (§5.4) and the owner app's check of `Welcome.log_heads` with `GetLogSince` (E10, `connectorLogHeads.ts`, criterion 81) show the warning; a holder who rewrites a log before any owner app saw its heads is not detected (first use) | ADR m3wr decisions 5, 6 |
| Hostile cloud swapping keys in a channel (Built in slice d) | route a `ChannelOpen` to any connection, answer with its own handshake, serve its own keyring entries and records | complete a handshake to the app or the connector: both take the peer's static key from their own replay of the machine room keyring (C15; connector `machine_member` looks `from` up in its replay; app `MachineRoom::connector_of_keyring`), and the app's replay takes only the genesis pinned in the sealed devices list (review M1, §4 "The member list's anchor"), so a forged lower-hash root, its members and its record are never read; no `ChannelOpen` and no job byte leaves | Noise `KK` (yccg-cloud adrs.md §d.2.2 point 4), `RoomPin`; tests `m1_a_forged_lower_hash_root_with_a_foreign_connector_opens_no_channel`, `d3_71_a_changed_channel_message_ends_the_channel_not_verified` |
| Hostile cloud replaying handshake message 1 (Built in slice d) | replay an app's message 1 to the connector, which answers with a fresh ephemeral | read the answer, send a command, or make the channel count: the connector counts a channel as authenticated only at the initiator's first transport message, so a replayed one is never `Ready` and is ended after `CHANNEL_HANDSHAKE_MS` (10 s) | C15, E11, adrs.md §d.2.3 |
| Hostile cloud replaying, reordering, dropping or cutting transport messages (Built in slice d) | delay and drop channel messages (a denial) | have a replayed, reordered, cut or altered message taken: AEAD with the counter nonce, opened strictly in order; the first failure ends the channel ("Not verified"); a running job is not touched | C15 `Transport::open`, ADR m3wr J1 |
| Hostile cloud serving an older keyring (Built in slice d) | serve the machine room keyring of before a removal or a rotation, to keep an old identity in use | have it taken: the connector refuses a served ring that does not extend `cloud/keyring.bin` (`Rollback`, test `cloud_75_a_cloud_serving_an_older_keyring_is_refused`); the app refuses one that lacks a head any group device carries in its slot of the devices list's `machine_heads` (sealed in the group room; tests `m1_a_member_list_from_before_the_rotation_is_refused`, `m1_carried_heads_refuse_an_older_list_on_a_new_device`); the device that ran the switch-over carries the heads of its full replay from the `Ack` of its record push, also after a reopen (tests `m1_the_rotating_device_keeps_the_post_rotation_heads_and_refuses_the_old_list`, `m1_the_rotating_device_carries_the_post_rotation_heads_after_a_reopen`); residual: the floor is the heads in the device's copy of the devices list, so heads another group device accepted but has not synced yet, or group-room records the cloud withholds from this device (a new device above all), are not checked, and before its copy holds any slot of the room it checks only the pinned genesis until its first verified channel; a cloud restored from an older backup is refused by every group device until the connector is removed and enrolled again | `keyring.bin`, `RoomPin`, `machine_heads`, review M1 |
| Hostile cloud withholding a removal (Built in slice d) | not deliver a `RemoveMember` to the connector | keep a removed member's channel once any app of the room that holds the entry connects, on the cloud or the LAN: `Hello.keyring_heads`, `KeyringBehind`, `KeyringEntries` (E10) deliver it and the connector ends that member's channels; residual: while no honest owner device connects and the withholding cloud works with a stolen owner device | yccg-cloud adrs.md §d.2.7, ADR m3wr decision 5; known gap in §9 |
| Thief of the connector's cloud identity (`cloud/identity.key`, K19; Built in slice d) | connect to the machine room as the connector and impersonate it to the apps (receive their channels, statuses and the jobs they send) until an owner rotates or removes it | read documents or the group's rooms; start a job on the machine; stay after Rotate credentials (the owner app's switch-over removes the old identity, the relay refuses it) or a removal | K19 file mode `0600` in `0700`, Rotate credentials (adrs.md §d.2.9) |
| Thief of a LAN token (`clients.json` holds only its hash; a copied app credential; Built in slice d1) | use the connector on the LAN as that client until the token is replaced | use it after Rotate credentials (every token removed) or 90 days after it was issued by the host's clock (`TOKEN_LIFETIME_DAYS`); `auth-failed reason=unknown-token` or `expired` | adrs.md §d.2.9, K17; known gap in §9 (the host's clock) |
| Whoever holds a connector's enrolment code first (Built in slice d) | within the slot's 5 minutes and before the owner, join the code and enrol the connector into a machine room of his choosing: the connector shows the words but does not wait for its owner to confirm them (`cloud/enrol.rs` `on_event`, `PairEvent::Compare` only shows) | learn the code by guessing within the tries (CPace, five wrong tries lock it, criterion 67b); stay unnoticed: `curvyoctl cloud` names the room's owner on a cloud with accounts, and `enrol --replace` by the owner moves the connector | CPace (ADR 0040), the code's 5-minute slot; known gap in §9 |
| Removed member (device or person) | keep local copies | read records after the rotation, connect, open a channel | ADR 0031 decision 6a, ADR m3wr decision 5; residual: withholding cloud and stolen owner device with no honest owner online |
| Recovery code or passkey holder (Built in PR b4a) | everything an admin of the device group can, also with a linked group and no sign-in: restore a device; read every synced workspace in which the group's identities are added; add identities to the group and to those workspaces; remove the person's devices (each then loses the group and its workspaces); delete every room in which the recovery member is an admin (`DeleteRoom`), the group room included; start a new key epoch (`NewEpoch`); make a new code or remove the code, which locks the person out of the code they hold; rewrite the devices list, its `used` and `used_for` fields included | survive "New recovery code" or "Remove" by another device (a passkey: removal of the backup); hide the identity it adds from the group's keyring (the new keyring entry stays visible to every device; the Recovery code row's "Used ... for ..." is only what the list says, which the holder can rewrite) | ADR zway decision 4 (the recovery member is a group admin; a narrower role is the ADR zway note 2026-12-15 (S5) and a debt entry), ADR 0040 decision 13 |
| Server with the whole data directory, the person's session, 10 tickets and every `/api` answer, and no code (Built in PR b4a; criterion 31d) | read every file; call `/api` as the person; open relay connections as the account | open any record, snapshot, wrap or backup record; become a member of a room (a ticket owner is not a member); find a record by guessing (2^128 ids); learn the code, its keys, the identity or write entropy (none is stored; the record id and the public keys are stored by design) | 128-bit code, AEAD (E6), keyring admission; test `curvyo-sync-server/tests/acceptance_yccg_b4_tester.rs` `c31d_the_data_directory_session_and_audit_hold_no_code_or_key_and_nothing_opens` |
| Stolen code plus the person's session (Built in PR b4a) | the above plus what the session allows (link, tickets, sessions list) | delete the account or start over without a fresh provider sign-in | ADR k68q decision 8 item 6 |
| Malicious server swapping or withholding a recovery record (Built in PR b4a) | withhold it (the restore answers "This code does not work on this server"), serve the same id's record | forge or alter a record (AEAD with the id in the associated data), make a code open another group (the record must hold the identity the code derives) | E6, `RecoveryCodeKeys::check` |
| Replay of an old recovery record after "New recovery code" (Built in PR b4a) | serve the old code's record to the old code | make the old identity a member again (the relay answers `removed`); with a colluding relay: old epochs only | `RemoveMember` and `NewEpoch`, ADR 0040 decision 8 |
| Online guesser of codes (Built in PR b4a) | ask for any number of record ids, within the per-source connection limits every connection has (ADR 17n3 decision 6; there is no limit per code or per id: a guess costs the guesser the same as the real code; 100 wrong codes do not lock the real one) | find a record (2^128 ids) | the code's entropy |
| Reader of the clipboard history or of a clipboard-sync account (Built in PR b4a) | read a code the person copied (5.5 item 2) | use it after "New recovery code" or "Remove" | the person's care, rotation |
| Reader of the saved recovery text file: another user of the computer, a cloud drive or a backup that holds it (Built in PR b4a) | read the code, the server's address and the day (5.5 item 3) | use it after "New recovery code" or "Remove" | the person's care, rotation |
| A device that was removed from the group and kept the synced devices list (Built in PR b4a; residual, debt entry "A removed device can delete or replace the current recovery record") | delete or replace the current recovery record with the `backup_write` it read from the list (the code then fails until "New recovery code") | open the record or read the code; restore a device with it; rejoin the group | relay `removed`, the keyring; residual: the write key is in the list's sealed entry |
| Reader of a device's data directory or of a backup of it (another user of the computer, a backup or cloud drive that copies it; Built in PR b4a) | read the recovery record's id and write entropy from the cleartext devices list (`devices/devices.loro`, IndexedDB `group`; 5.2, 5.3); with them delete or replace the recovery record (the code then fails until "New recovery code") and, with a session of any account, move its listing to that account | read the record or the code; restore a device with it | none beyond the operating system's file permissions; debt entry "A device's data directory holds the recovery record's write key in clear" |
| An account that holds a record's write key (Built in PR b4a; residual) | move the record's listing to its own account with `BackupLink` (the relay checks the write key, not who made the record); after a move the first account's deletion no longer deletes the record; replace the record by a put or delete it (the write key signs both) | read the record or restore with it (the record stays readable only by its code) | the write key stays with the devices of the group |
| Thief of a browser session cookie, without the provider login (Built in PR b4b; widened in PR c1b) | start any of the three acts up to the provider redirect; on an account with **no current group** (state S, and an account that never had a device) found a group of its own and link it as the account's current group, without any of these routes (the ordinary `Link` of b2a, which needs no fresh sign-in): that takes the account's one group link, so the person's own browser gets `linked`; Start over by the person sets it aside; take the person's own confirmation of a Start over or a Start in this browser with `POST /api/account/confirmed`, since it is the same session: the person's page then gets `409` and founds nothing (they sign in once more) | start over, delete the old space, or be told `done` for Start in this browser: the callback needs a provider login of the account's own identity within 300 s; take the confirmation of any other session (P4a); open any key of the person's data: the thief's group has new keys of its own | ADR k68q decision 8 item 6, `AUTH_TIME_MAX_AGE`, `Confirmations` |
| Holder of an app session, a desktop's bearer (Built in PR b4b) | nothing on these routes: the `404` of a path that does not exist | start over, delete the old space | `bearer_route` list |
| Cross-site page (Built in PR b4b; `found` and `confirmed` since PR c1b) | navigate the person to an address of the cloud (next row) | send any of these requests with the session cookie, or read an answer | `csrf_ok` (JSON content type and `Origin`), the session cookie's `SameSite=Strict` |
| Author of a crafted link: `#found=<word>`, `#start-over=<word>` or `#delete-old=<word>`, typed, opened by another site or after a sign-in the person left (Built in PR c1b) | On a cloud with login, whatever the word: open the Share tab once and move the focus, to the Account heading unless another place is named here; a `done` shows "Starting..." until the account has answered and this browser's own group is known, and where the page asks the cloud, until that question has ended. For a signed-out person nothing else. For a signed-in person: **`#found=done`**: (a) this browser holds a group: nothing is asked and no line shows; (b) it holds none and the account has a current group: nothing is asked, "Your account has devices already ..." shows, focus on Restore my devices; (c) no current group but an old space: nothing is asked, no line, focus on "Start with an empty cloud space"; (d) neither: in the tab that is the browser's device the page asks the cloud once, is refused, and shows "Sign-in did not complete. Nothing changed. Try again."; in a tab that is not, it asks nothing and shows "This device is open in another tab. Nothing changed. Close the other tab, then try again."; when that tab has become the device and the person presses the button, the page asks then and is refused in the same way (a question the cloud does not answer shows "not connected" at the button, for `#start-over=done` too: §7.3, §7.4). **`#found=linked`**: as (a) to (c); in case (d) it asks nothing and shows "Could not start in this browser. Nothing changed. Try again.". **Any other word of `#found=`**: nothing is asked; that outcome's line shows under Start in this browser, where that button is shown (an unknown word, and `throttled` without a valid `wait`, show the line of `failed`; so for `#start-over=` and `#delete-old=`). **`#start-over=done`**: only where this browser holds no group and the account has an old space and no current group: in the tab that is the browser's device the page asks the cloud once, is refused, shows no line and reads the account again; in a tab that is not, it asks nothing and shows "This device is open in another tab. Close the other tab, then try again." under "Start with an empty cloud space"; in every other case nothing is asked and no line shows. **Any other word of `#start-over=`**: nothing is asked; that outcome's line shows in the Account block below the place of Restore my devices, also in a browser with a group. **`#delete-old=<word>`**: nothing is asked; only where the account has an old space, a line under its row: for `deleted`, `failed` and any unknown word "Could not delete all of your old cloud space. Try again to delete what is left.", which does not say that nothing changed; for the other words a line that ends "Nothing was deleted.". The "devices already" line and the "open in another tab" lines are true; the other lines of a crafted link can be false in their reason; what they say of the effect ("Nothing changed.", "Nothing was deleted.") is true of the link. **Residual:** a link opened in the same browser session within 300 s of the person's own accepted sign-in for that act, before the page took the confirmation, founds the group the person asked for (in a tab that is not the device only after the press) | found or link a group, write or delete anything on the server beyond the session's hour of last use, which any request writes (7.4), learn a key or whether an account has devices | `POST /api/account/confirmed` answers `200` only to the session's own confirmed act, once (P4a); the page starts no act and no deletion from an address |
| Holder of the session and of the provider account (Built in PR b4b) | start over (it sets aside and deletes nothing; old devices keep working); then delete the old space: every old room for every member and every old backup, while devices keep local copies | read anything; delete another account's rooms | the provider login; residual as criterion 36 |
| Thief of a device of the old group after a Start over (Built in PR b4b; residual) | sync the old rooms and create rooms (linked old when made without a ticket) charged to the account, also on a required cloud, until Delete old cloud space; the new browser cannot remove that device from the old group | reach the new group or its rooms | Delete old cloud space tombstones the old group, after which its connections have no owner; known gap in §9 |
| Other makers in a room that was shared from the old space (Built in PR b4b) | lose the room on the server when its owner deletes the old space (they keep their local copies; the room can be shared again as a new room) | be asked first | the confirm's wording, as for an account deletion |
| Operator, after a Start over (Built in PR b4b) | everything in §6, including that the person started over and when | open old rooms or backups: no key was changed or given to the server | end-to-end sealing; the server stores only the flag and the lines |
| Network loss, cloud restart, token expiry, removal, rotation during a job | stop new commands from the affected side | abort, pause or alter a started job | ADR m3wr decision 7 (J1 to J16) |

## 9. Known gaps

Each has its entry in `docs/technical-debt.md`:

- The hop between proxy and server, once the operator binds a non-loopback address, is not under
  Curvyo's control and cannot be checked: "The server cannot check that the hop to it is encrypted".
- The `grbl-tcp` controller link is plaintext (documented exception X4, Frage xznn answered 2026-12-09): "`grbl-tcp` sends jobs to the machine
  unencrypted".
- A workspace a browser made with no desktop and no key backup has plaintext only in the group's
  browsers (PR c1; ADR 0040 note 2026-12-17, ADR 0010 §13's "nothing left but the file" assumed a
  group that began on a desktop): clearing the site data of every such browser loses it for good,
  because the server's copy is sealed and unreadable by design. The File tab says it once, at the
  moment of the first workspace such a browser makes, with a step that offers a recovery code
  (`ux-notes.md` 18.5), and never as standing text: "A workspace made in a browser alone has no
  copy anywhere that does not need that browser's keys". A desktop of the group that syncs the
  workspace, a recovery code or a passkey backup ends the gap.
- A New workspace cut off after its genesis (tab closed, crash) can leave a room on the server with its
  keyring and, when the relay had stored it, the sealed first snapshot, counted to the account until
  the account or its old space is deleted; one that was admitted only up to the relay's `Welcome` and
  never caught up is not deleted by Cancel either (the session does not know it was admitted): "A new
  workspace that failed after its genesis leaves an orphan room".
- Provider-side sign-out and group changes reach the cloud late: "A sign-out or group change at
  the OpenID provider reaches the cloud only when the session ends".
- SIGKILL, power loss and a forced host shutdown after 30 minutes cut a running job (a normal
  stop or reboot waits for it, ADR m3wr J9): "SIGKILL, power loss and a forced shutdown cut a
  running job".
- `/api` has no per-source budget (architect review S7): `GET /api/me` and `POST /api/ticket` with any cookie reach
  the accounts task, whose inbox of `ACCOUNTS_INBOX` = 1,024 messages a flood can keep full, so sign-ins and tickets
  answer 503 while it lasts; the relay, the hub and the devices of a linked group are not affected (the hub never
  waits on the task). The operator rate-limits `/api` at the reverse proxy; a per-source budget is not built; debt
  entry "`/api` has no per-source rate limit".
- A desktop sign-in link can be replayed by another user of a shared computer (the row "Another local user" of 8): "A desktop sign-in link can be replayed by another user of a shared computer".
- Relay without quotas and deletion until PR a4, room creation open until PR b2a on a cloud whose
  login is not required (rate and connection limits Built in PR a1): "The relay speaks plain HTTP on loopback by design and lets
  anyone create a room"; "Passkey backups and pairing slots have no server-wide quota".
- Relay memory: closed in PR a1 (index in memory, envelopes on disk, staging capped): "The relay
  holds staged and current snapshot parts in memory, and staging has no size limit".
- The pairing secret is `Copy`: "The pairing code's secret is `Copy` and never wiped".
- `snow` wipes nothing itself (stage d2a, K20; adrs.md §d.2.2 review point 3, read in `snow`
  0.10.3's sources on 2026-12-23: no `Drop` impl and no `zeroize` anywhere). Left in memory after
  a channel ends, until the allocator reuses it: the handshake's chaining key `ck`, hash `h` and
  the handshake cipher key (`SymmetricStateData`, inside the `HandshakeState` that is dropped when
  the transport begins), the remote static and ephemeral public keys, and the copies `snow` makes
  on its stack (each DH result, the split keys, a private key while it is set). The private keys
  and the transport keys in the boxed holders are overwritten (K20). In wasm wiping is best effort
  in any case: "`snow` leaves the Noise handshake state in memory".
- Connector logs are hash-chained since slice d1 (§5.4) but never rotated: "`jobs.log` and `admin.log` are never rotated".
- Slice d (yccg-cloud), each in `technical-debt.md` "d: what the cloud connector leaves (security
  document §9)":
  - Rotate credentials started on the LAN changes the cloud identity only when an owner's app next
    connects (adrs.md §d.2.9): until then the old cloud identity stays a member of the machine room.
  - A withholding cloud together with a stolen owner device, while no honest owner device
    connects, keeps a removed member's channel (adrs.md §d.2.7, ADR m3wr decision 5).
  - Tokens expire by the host's clock: a clock set ahead expires them early, a clock behind the
    issue date counts as age 0 and extends them (adrs.md §d.2.9).
  - A channel peer's device name (`Hello.client_name`) is self-declared; only the fingerprint group
    the connector appends is not (E10).
  - A removed device's LAN pairing ends with its removal only when that app sent its member id in
    `Auth.member` (adrs.md §d.2.6); an older app's pairing stays until Rotate credentials.
  - `enrol --replace` while the old cloud is unreachable leaves the old group's row "Offline", not
    "Enrolled elsewhere".
  - Whoever holds the enrolment code first enrols the connector, within the slot's 5 minutes, into a
    machine room of his choosing, since the connector does not wait for its owner to confirm the
    words (`curvyo-connector-io/src/cloud/enrol.rs`, `PairEvent::Compare` only shows them; §8).
- The app's rollback check of a machine room's member list (E6 "The apps' side of a machine room", the member list's anchor; §8 "Hostile cloud serving an older keyring"): it starts from the heads in the device's copy of the devices list's `machine_heads` (E-section "Machine rooms in the devices list"). Heads another group device accepted but has not synced yet, or group-room records the cloud withholds from this device (a new device above all), are not checked, and before its copy holds any slot of the room the device checks only the pinned genesis until its first verified channel, so a hostile cloud can serve it an older member list of the room once. Two instances of one identity (two tabs of one browser profile) write one slot, and Loro keeps one of two concurrent writes; the other's heads return at its next verified channel. A group device can write any heads into its slot and so make the room unverifiable for the group, as it can rewrite the pin. A cloud restored from an older backup leaves the room unverifiable for every group device; the way out is Remove and enrol again. Apps built before the change carry and read no slot: "Carried machine-room heads start from the device's copy of the devices list".
- Hand-written cryptographic code: "`curvyo-crypto-core` is our code in the path of every byte".
- Passkey backup bound to one origin and server: "A passkey backup is tied to one web origin and one
  server address".
- The OpenID crate's `rsa` 0.9 is under advisory RUSTSEC-2023-0071 and a `cargo deny` ignore
  (not exploitable by signature verification, which uses no private key; release-blocking):
  "`openidconnect` pulls `rsa` 0.9 under a `cargo deny` ignore".
- No restore without a code, a passkey or a device (criterion 32): a person who has none of the three, whatever
  the login says, cannot open the documents; since PR b4b "Start over with an empty cloud space" sets the old
  documents aside and starts a new, empty group (§7.3), the old documents stay unreadable to that person and to the
  operator: "No key recovery for encrypted cloud sync".
- Start over (PR b4b): rooms that were never linked to the account (made before a sign-in on a cloud without a
  login, and missed by the link cascade) are not in the old space: after a Start over they are unreachable and counted
  to nobody, as before; the admin sees them among the rooms without an account and deletes them with `delete-room`.
  A room or a backup record that a device of the old group adds with its own sign-in after a Start over is a current
  link, because the relay cannot tell which group a ticketed connection belongs to. Old identities stay members of other
  accounts' rooms. A group whose genesis was accepted but whose keys the browser never stored leaves one counted current
  room (§7.3, step 4). Two browsers of an account in state S that both continue: the second `Link` is refused
  `linked-account`. The smallest admin quota is below the 1 MiB headroom, so such an account always gets `full`.
  Entries in `docs/technical-debt.md`.
- Start in this browser (PR c1b, §7.4): a cut after the genesis and before the keys are stored, or a loser's `DeleteRoom` that is not sent or does
  not arrive, leaves an empty room linked to the account as `room` and counted to its storage that nobody can open: "An
  empty group room can stay after a cut or lost founding". The group has one key holder until a recovery code, a
  passkey backup or another device exists; losing that browser's site data then loses the group and every workspace only it holds:
  "No key recovery for encrypted cloud sync".
- A removed device that synced the devices list knows the recovery record's write key and can delete or replace
  the record; a signed-in account that holds a write key can move the record's listing: "A removed device can
  delete or replace the current recovery record" and "An account that holds a record's write key can move its
  listing".
- The recovery code's text lives in JavaScript strings, and in the wasm copies of them made at each crossing,
  that are not wiped (5.5 items 1 and 4).
- The recovery record's write key is in clear in each device's data directory (5.3, E6): "A device's data
  directory holds the recovery record's write key in clear".
- The recovery member is a full group admin, not a member that may only add (§8, ADR zway note 2026-12-15):
  "The recovery member is a group admin".
- A lost or replaced recovery record is noticed only at a restore (architect review S4): "A lost recovery record
  is not noticed until the code is used".
- Update records are not padded (sizes visible): accepted metadata per ADR 0008 §10, no entry.

## 10. Keeping this document true

ADR rz9m decision 9: Appendix A is checked against the code by `scripts/check_docs.py`
(function `security_constants`, Built in a0: `scripts/check_docs.py`, self-test
`scripts/test_check_docs.py`) and the check also runs in the code gate (`.github/workflows/ci.yml`,
step "Security document constants"), so a code-only change of a listed constant fails CI. Before the
check existed, Appendix A was checked by hand against `05b3f8b92` on 2026-12-08 (81 rows, and the
first run of the check found the same 81 rows equal). Every PR of the epic that changes a key, primitive, label,
byte format, stored datum, lifetime or deletion rule updates this document in the same PR
(criterion 123).

## 11. Discrepancies

Code and ADR text that disagree, as found on 2026-12-08. The code is what §2 to §6 describe.

1. **ADR 0008 decision 2** says "a 192-bit random nonce per message". The code takes envelope
   nonces from `NonceStream` (C10): pseudo-random, a ChaCha20 keystream of a per-session random
   seed and a counter (`nonce.rs`). ADR 0031 decision 6 decided this; ADR 0008 carries no note.
2. **ADR 0008 decision 9** (a per-user sync key exported once as a recovery key) is not built;
   key recovery today is the device group (ADR 0040) and the passkey backup (ADR 0040 decision 13),
   and the recovery code is Built (PR b4a, P1; ADR zway decision 4). The debt entry "No key recovery for
   encrypted cloud sync" says what is left.
3. **ADR 0008 decision 7** names only the OS keychain for key custody; the browser keeps keys in
   IndexedDB under a non-extractable AES-GCM key (ADR 0040 decision 9, C12). ADR 0008 carries no
   note.
4. **ADR 0008 decision 3** lists the associated data as format version, document id, epoch and
   sender peer id; the code binds the whole 39-byte header, which adds kind, flags and key id
   (`envelope.rs` `seal`). The code is stricter than the text.
5. **ADR 1zr0 decision 2** says `/healthz` answers `ok`; the code answered `ready` or `not ready`
   with a line end (`curvyo-sync-server/src/routes.rs` `healthz`). Resolved in PR a1
   (2026-12-11): `ok` and a line end with 200, `not ready` with 503; no version and no count.
6. Two encodings of one stored value, not contradicting an ADR but listed for an auditor:
   desktop room keys are binary `0x01 ‖ (epoch u32 ‖ key [32])*` (`room_keys.rs`), browser room
   keys are JSON `[[epoch, hex]]` (`deviceKeyStore.ts` `writeRoomKeys`).
7. **`specs/yccg-cloud/adrs.md` §d.2.9** says a format 2 `clients.json` is upgraded with
   `issued` = `paired_at`; the spec's criterion 80 (iv) says the first start of the new connector.
   The code follows the spec (`Clients::upgrade` with the start time), so no token paired before
   slice d1 expires right at the update.
8. **§E10 before slice d1** planned `log_heads` as `{"admin": hex64, "jobs": hex64}`; the code
   sends `{"n", "hash"}` per log, so an app can tell a removal from a change without reading the
   whole log.
9. **`specs/yccg-cloud/adrs.md` §d.2.1 and ADR zway's note 2026-12-23** gave the `Link` kind byte
   `2 = machine`; 2 is `room` since protocol 4 (`frame/codec.rs` `LinkKind::tag`), so `machine` is
   3 (stage d2a). Both texts carry a dated correction of 2026-12-24 (review S7); adrs.md §d.2.9's
   `NewEpoch` at the switch-over was struck the same day (none is written; the connector holds no
   epoch key).
10. **ADR 0031 and the protocol 4 plan** put the channel frames into protocol 4 and the old §E4
   listed them under "Planned, relay protocol 4"; they are protocol 6 (adrs.md §d.7 P2), §E4.
11. **ADR m3wr decision 3's `Welcome` owner tail** is not built; the relay `Welcome` stays 24
   bytes in every protocol and the owner's name travels in the protocol 6 frame `Owner` (adrs.md
   §d.2.1).

## 12. Transport encryption rule (normative)

Added 2026-12-09 from the customer's rule and [ADR 7xv5](../adr/7xv5-no-unencrypted-data-on-the-network.md);
requirement R-SYS-015. The audit (12.4) was read from the code at `05b3f8b92` plus the working tree
of `story/cloud` on 2026-12-09; Planned rows are paths an ADR of the epic decides and no code has.

### 12.1 The rule

No unencrypted data on the network, internet or local: every byte Curvyo sends to an address that
is not loopback goes inside TLS (certificate checked against the OS roots, or a pinned key) or an
equivalent authenticated encryption Curvyo runs end to end. Plain `ws://` and `http://` only to
loopback. End-to-end sealing of content (§2 to §4) does not replace transport encryption. The
exceptions are exactly X1 to X5 (12.3); a new one needs an ADR and the customer.

### 12.2 Loopback and the two enforcement points

- **Loopback**: a URL host, lower-cased, IPv6 brackets removed, that parses as an IP address with
  `is_loopback()` (`127.0.0.0/8` in four decimal parts, `::1`) or equals `localhost`. Nothing else
  (`0.0.0.0`, `::`, `*.localhost`, `::ffff:127.0.0.1`, `127.1`, own LAN address or name,
  link-local). Decided textually, without a name lookup.
- **Clients**: `curvyo-sync-core::server_address::check_encrypted`
  (Built in a0, `curvyo-sync-core/src/server_address.rs:102`; `is_loopback_host` at `:31`) before any
  byte, on input and at every socket open (ADR 7xv5 decision 3); refusal text "Not encrypted: Curvyo
  uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address." (the
  constant `NOT_ENCRYPTED_TEXT`, Appendix A). The page opens relay sockets only through
  `frontend/src/lib/openRelaySocket.ts:28` (the one `new WebSocket(`, and the only file of
  `frontend/src` that may name the socket class: every other file spells the type and the open state
  through the helper's `RelayWebSocket` and `SOCKET_OPEN`; the development probe goes through it
  too). The guard test `frontend/tests/noDirectWebSocket.test.ts` fails on the class name in any
  other file in any spelling (`window.`, `globalThis.`, `self.`, `["..."]`, an alias,
  `Reflect.construct(`, a type annotation), on `EventSource`, `XMLHttpRequest`, `sendBeacon`, on a
  computed member of the global object and on a `fetch(` of an absolute plain address, each with a
  planted self-test; it is a fence on the source, and the checks above and the CSP below are the
  fences at run time. In the wasm glue a connect action exists only for an address the rule passes
  (`curvyo-editor-wasm/src/session/sync.rs:43`; one test per entry point, criterion 126:
  `curvyo-editor-wasm/src/session/transport_rule_entries_tests.rs`, `src/transport_rule_tests.rs`,
  `frontend/tests/transportRuleEntries.test.ts`).
  `normalize_server_address` reads a bare `host:port` as `wss://` and a loopback host as `ws://`
  (`server_address.rs:120`). A host outside ASCII (`wss://bücher.example`) passes the check when the
  scheme is encrypted and is refused when it is plain, but the typed field reads only the `xn--`
  form ("Not a server address." otherwise; `docs/technical-debt.md`). A stored plain address is
  never dialled and is migrated by "Change address..." (below); a passkey restore whose record names
  a plain address waits for the encrypted address in the same form (`useKeyBackup.ts`
  `plainRestore`), proves the typed server holds the same backup record, and writes nothing until
  then.
- **Migration of a stored plain address** (Built in a0: `curvyo-sync-core/src/client/probe.rs:53`
  `RoomProbe`, carried by `frontend/src/lib/roomProbe.ts`, sequenced by
  `frontend/src/lib/addressChange.ts`, applied by `frontend/src/hooks/useAddressChange.ts`; ADR 7xv5
  decision 4): nothing is rewritten, and nothing
  is sent to the old plain address, until a **room probe** on the typed `wss://` address has proved
  it is the same cloud. The probe is the handshake of a current member and no more: `Hello` for the
  device group's room (else a workspace room whose keyring the device stores), the `Proof` with the
  device's identity, a `Ping`; it never sends a keyring entry, a record or a claim, so it cannot
  create a room on a wrong server (a room is created only by a valid genesis, relay admission rule).
  Relay protocol 3 answers it as follows, and no protocol change is needed: a server that holds the
  room admits the device (`Welcome`, the whole keyring, `Pong`) and the probe accepts only if the
  keyring includes the genesis entry the device stores; a server that does not hold the room sends
  `Refused{NotAMember}` (it cannot say whether the room is absent or the identity is not listed,
  which is the relay's rule for non-members); anything else (silence for 30 s, TLS failure, no
  `Challenge`, `Protocol` before the `Challenge`) writes nothing. A tagged room (relay protocol 5,
  criterion 41) refuses the probe's protocol 3 `Hello` with `Protocol` after its `Proof` verified for a
  member and before any keyring entry: the probe counts that as the same cloud without the genesis
  comparison (plan stage 2 of c2/c3, **Proposal**). What the probed server learns is what any reconnect
  tells it: the room id, a public identity key, the source address, and, if it holds the room, a
  brief `Peer` entry for the other members; no content, no key. A device the server removed is
  told `Removed` and nothing is rewritten.
- **Server**: `listen` and `metrics.listen` default to `127.0.0.1` when nothing is configured; an
  address the operator sets explicitly (flag, environment variable or config file), loopback or not,
  is used as it is: no refusal, no exit code, no extra setting, no warning at start (customer,
  2026-12-09, Frage 4vp1; ADR 7xv5 decision 5). Built in a0 for `listen`
  (`curvyo-sync-server/src/config.rs:10` `DEFAULT_LISTEN`, no refusal path exists); `metrics.listen`
  follows the same rule (Built in stage e1: unset, no metrics port is open; set, it is used as it is,
  `curvyo-sync-server/src/config_metrics.rs`). Past a non-loopback address the rule is the operator's
  responsibility (X5).

### 12.3 Exceptions, one by one

- **X1 Loopback hops.** Plain HTTP or WebSocket between processes of one computer or one pod:
  the desktop app or a browser at `localhost` to a cloud on the same computer; a proxy in the
  server's network namespace or a TLS sidecar in its pod to the server; the desktop app's OpenID
  redirect `http://127.0.0.1:<port>/curvyo-signin` (ADR k68q decision 5, Built in PR b3, 7.2); the Vite dev server
  `http://localhost:1420` and its HMR socket (development only; never started with `--host`);
  `perfProbe.ts` (development builds only); test servers on `127.0.0.1`. By the rule's definition
  these bytes do not leave the machine.
- **X2 Discovery announcements (confirmed by the customer on 2026-12-09: "yes, discovery is
  plaintext").** DNS-SD over multicast DNS cannot be encrypted. In clear: service type
  (`_curvyo-conn._tcp`, `_curvyo-cloud._tcp`), instance name, port, TXT `txtvers`, `proto`, `name`
  (for a connector the maker's name, default its host name; for a cloud the setting `name`, default the
  host of its public URL, never the machine's host name), for a cloud `url` (its public URL); Avahi publishes the host name and addresses regardless of Curvyo; the app's browse queries
  name the service type only and run only while the list is open (Frage 537 A). No user, document,
  job, key, token or machine state, except one mark: *2026-12-22 (Built, `specs/crx6-connector-three-ways`
  slice 4, Frage jf5e A)*, a connector in maintenance mode (no `connector.toml`) adds TXT `setup=open`
  and announces under its host name, from its start until its first setup or the close of its
  30-minute window. The mark says only that it waits for its first setup; every peer on the link
  could learn as much from its unauthenticated `Hello` (ADR 0071 decision 2). It makes the
  unclaimed connector easier to find and a fake "not set up yet" row possible; both are ADR 0071's
  accepted setup risk with its guard, the fingerprint the setup form shows (ADR 0112 and ADR 7xv5,
  amendments 2026-12-22).
- **X3 Metadata of encrypted connections (Proposal).** DNS queries through the operating
  system's resolver (the host names of the model host, catalogues, OpenID providers, the cloud),
  the TLS server name (SNI; Encrypted Client Hello is not used), IP and TCP headers, sizes and
  timing. Curvyo runs no resolver; DNS over TLS or HTTPS is the operating system's setting.
- **X4 The `grbl-tcp` controller link (documented exception; customer, 2026-12-09, Frage xznn, a
  variant of A).** Plain TCP to the controller (`tcp_link.rs`), because GRBL network firmware (ESP32
  boards, the Ortur Laser Master 3's Wi-Fi module) speaks no TLS and asks no password. The connector
  connects as it does today: no `plain_network` key, no config format 4, no confirm, no refusal at
  start; existing setups work unchanged. Only documentation is added: a visible warning in
  `README.md` and in `docs/guides/connector-service-linux.md` (the firmware has no TLS and no
  password; anyone on the controller's network can drive the laser directly, with or without
  Curvyo; the connector connects without complaint; the link is unencrypted; recommended setup: the
  controller on its own isolated network, for example a Raspberry Pi as access point running the
  connector, reachable over the LAN through the connector's TLS). What an **observer** on that
  network can do: read the whole job text (the design's geometry, power, speed), the controller's
  status and `$$` settings. What an **active attacker** there can do: all of that, and send commands
  to the controller at any time (start, stop, move, fire the laser, change settings) with no
  password, without Curvyo and without the connector noticing; alter or drop the lines of a running
  job. Neither reaches documents, keys or tokens. The customer, translated: "yes and no: the Ortur
  is a catastrophe; my solution is a Raspberry Pi as access point for the Ortur with the connector
  reachable over LAN, but that is only my setup and other users have other setups; built like that
  the laser cutter can be written to from anywhere, and our connector connects without complaining;
  a good point for a warning in the README."
- **X5 A listen address the operator sets on purpose (customer, 2026-12-09, Frage 4vp1, a variant
  of A).** The server speaks plain HTTP only. When nothing is configured it binds `127.0.0.1:8787`;
  when the operator names another address (`0.0.0.0`, a pod or LAN address, an interface), that is
  explicit and deliberate enough, and the server listens there without refusal, special key or
  warning. Once it does, **whether the hop from the proxy or ingress to the server is encrypted is
  outside Curvyo's control and is the operator's responsibility**; the guide says so in plain words
  and names the ways: proxy on the same host or in the same pod, a TLS sidecar, a service mesh with
  mTLS, an encrypted cluster network (Cilium or Calico with WireGuard). Curvyo cannot check any of
  it. **What an observer on an unencrypted hop sees:** the room records stay sealed (ciphertext,
  sizes, times, room ids and envelope headers as in §6), but everything else of the HTTP exchange is
  in clear: session cookies, bearer tokens, relay tickets, OpenID callback parameters (authorization
  code and state), request paths and headers. An active attacker there can replay a captured
  session or ticket, hence act as that account, and can drop, delay or inject frames (§6); neither
  reaches content or keys. **Residual risk, owned by the operator.** The same holds for
  `metrics.listen`. The container image bakes in no non-loopback default **(Proposal)**; the compose
  and Kubernetes examples set `listen` explicitly.
- **Known gap, unauthenticated memory (architect review S7, PR a1):** a stranger may hold up to
  `UNAUTHENTICATED_TOTAL` connections, and each may send one message of up to `MAX_MESSAGE_LEN`
  before its proof; `INBOUND_BUDGET` applies only after the WebSocket layer has read a whole
  message, so the worst case is 512 × 64 MiB in memory at once. Not an encryption gap, a capacity
  one; debt entry "Unauthenticated connections can hold a 64 MiB message each".

### 12.4 Audit of every network path

Verdict: **complies**, **violates** (action needed), **exception** (12.3), **out of scope** (not a
network or not Curvyo's traffic).

| # | Path | Crate and file | Peer | Transport today | Verdict | Action |
|---|---|---|---|---|---|---|
| 1 | Relay socket, desktop app | `frontend/src/hooks/useDevices.ts`, `useCollaboration.ts`, `lib/backgroundWorkspace.ts`; address form `curvyo-sync-core/src/server_address.rs` | relay, cloud | `wss://`, or `ws://` to loopback only; a bare `host:port` is read as `wss://` | **complies (Built, a0)**: a stored plain address is never dialled | `server_address.rs:102` `check_encrypted`; `lib/openRelaySocket.ts:28`; migration after the same-cloud room probe (`client/probe.rs:53`, ADR 7xv5 decisions 3, 4) |
| 2 | Relay socket, browser | same files | relay, cloud | `wss://` from an https page (the browser's rule); `ws://` to loopback only | **complies (Built, a0)** | as 1 |
| 3 | Device pairing (CPace) | `curvyo-sync-core/src/pairing/`, `curvyo-crypto-core/src/pair_channel.rs`, over the relay socket | relay, other device | the relay socket of 1 (messages sealed by K10) | **complies (Built, a0)**: `PairOpener::new` and `PairJoiner::new` refuse before any frame (`pairing/opener.rs:68`, `pairing/joiner.rs:62`) | as 1 |
| 4 | Passkey backup, recovery restore | `frontend/src/lib/keyBackup.ts` | relay | its own relay socket | **complies (Built, a0)**: `lib/keyBackup.ts` `runPort` (and `runExchange` over it, for the recovery code's record read, put, delete and link too) opens through the rule; a plain address is never written into a record (`curvyo-editor-wasm/src/wasm_backup.rs`); a record that names a plain address makes the restore ask for the `wss://` address in "Change address..." (`hooks/useKeyBackup.ts`), the proof being a read of the same backup record at the typed server (it holds no keyring yet, so the room probe cannot apply; a read creates nothing) | `frontend/tests/plainAddressUi.test.ts`, `lib/plainRestore.ts` |
| 5 | Invite links | `curvyo-sync-core/src/invite_link.rs` | (carries an address) | may name `ws://<LAN>` | **complies (Built, a0)**: refused on parse with "Ask for a new invite." (`invite_link.rs:91`) | none |
| 6 | Cloud web app, `/.well-known`, `/api` | `curvyo-sync-server/src/web.rs`, `web_response.rs`, `well_known.rs`, `headers.rs` (Built in a2); `api.rs`, `api_oidc.rs`, `cookies.rs` (Built in b1, ADR 1zr0 decision 2, ADR k68q note 2026-12-14) | browser, app | plain HTTP on the server's port (loopback by default, 7); `https://` at the proxy | **complies (Built, a2)**: the server has no TLS and answers a TLS handshake with no TLS record (`tests/web_socket.rs` `a_tls_handshake_gets_no_tls_answer`); every answer carries the CSP with `connect-src 'self' blob: https://models.curvyo.org` and HSTS behind an `https` `public_url` (headers below) | **Built (a2)**: the page asks its own origin for `/.well-known/curvyo-cloud` by a relative path, and only when `check_encrypted` accepts the origin's relay address (`https`, or `http` on loopback) and the page is a secure context (`frontend/src/lib/cloudOrigin.ts` `originAddress`, `asksWellKnown`; `hooks/useCloudOrigin.ts`); a `public_url` the rule refuses is never followed; every other-origin URL in the built `dist/` is on a reviewed list (`frontend/scripts/distOrigins.ts`, a CI step after the build). **Built (b2a)**: the page also calls `POST /api/ticket` (a relative path, JSON, body `{}`, one per relay socket of a browser with a session; `frontend/src/lib/relayCredentialState.ts`) and `GET /api/account` (the linked device group room of the signed-in account; `hooks/useAccount.ts`), both on its own origin with the session cookie; **Built (b4a)**: `GET /api/account` also answers `backups: [{id, bytes}]`, the ids (32 hex) and sizes of the backup records linked to the account (criterion 33 c; the page does not show them); **Built (b4b)**: `GET /api/account` also answers `old` (the account's old cloud space: counts, bytes, the last write day and the room ids of its old device groups, no names; §7.3), and the page calls `POST /api/account/start-over` and `POST /api/account/delete-old` (relative paths, JSON `{"name": ...}`, the session cookie, the same origin; the answer is a provider authorization URL the page navigates to, as for `POST /api/account/delete`); **Built (c1b)**: `POST /api/account/found` (JSON `{}`, the same kind of answer) and `POST /api/account/confirmed` (JSON `{"act": ...}`, answered `200`, `409` or a refusal), relative paths on the same origin with the session cookie (§7.4) |
| 7 | Relay and HTTP listener | `curvyo-sync-server/src/config.rs` `DEFAULT_LISTEN` | anyone | plain HTTP and WebSocket on `127.0.0.1:8787` by default (`config.rs:10`) | **complies (Built, a0)**; an address the operator sets on purpose is used, the hop is then X5 | none (ADR 7xv5 decision 5) |
| 8 | Proxy or ingress to server | operator's proxy (ADR 49wc decision 6); examples `docs/guides/proxy-examples/` (Built in a2) | proxy | plain HTTP | complies on loopback (X1): every example sets `listen = "127.0.0.1:8787"` and puts the proxy on the same host, in the server's network namespace (`network_mode: "service:cloud"`) or in its pod; beyond a non-loopback bind the hop's encryption is outside Curvyo's control and the operator's responsibility (X5) | none in code; guide states it; the examples are linted in the gate (`curvyo-sync-server/tests/proxy_examples.rs`) and run nightly (`proxy-examples.yml`, harness `tests/proxy_harness.rs`) |
| 9 | Metrics | `metrics.listen` (Built in stage e1, ADR rz9m decision 5; off unless set, its own listener, never the relay port) | Prometheus | plain HTTP, `Authorization: Bearer <token>` compared in constant time, else 401 with no body | as 7 | same rule; scrape through the sidecar or the mesh; the token crosses that hop |
| 10 | `/healthz`, `healthcheck` | `curvyo-sync-server/src/health.rs`; subcommand `healthcheck.rs` (Built in a2, ahead of E1a: the Kubernetes example's probes need it) | image, kubelet | plain HTTP to the listen address, a wildcard one asked on loopback | complies on loopback (X1) | exec probes only |
| 11 | Connector LAN listener and maintenance mode | `curvyo-connector-io/src/server.rs`, `server_tls.rs` (ADR 0035, 0071) | apps, `curvyoctl` | TLS 1.3, self-signed key pinned by SPKI; maintenance mode on the same TLS listener, key captured at first contact (`--insecure`); Built (`specs/crx6-connector-three-ways` slice 4): maintenance mode is announced (row 21) | complies (first-contact authentication is ADR 0071's fingerprint check, also for a connector picked from Find connectors) | none |
| 12 | Connector pairing (SPAKE2) | `curvyo-connector-io/src/spake.rs` | app | inside 11 | complies | none |
| 13 | App to connector | `curvyo-connector-io/src/client.rs` | connector | TLS 1.3 pinned (`pin_verifier.rs`) | complies | none |
| 14 | `curvyoctl` | `curvyo-connector-ctl/src/connect.rs` over `client::connect` | connector | TLS 1.3, pinned or captured | complies | none |
| 15 | App-started local connector | `curvyo-app/src/connector_local_run.rs` (ADR 0107) | `127.0.0.1:7447`, or `0.0.0.0` with Reachable | TLS as 11 | complies | none |
| 16 | Connector to cloud | Built in stage d2b: `curvyo-connector-io/src/cloud/tls_client.rs` `dial` (ADR m3wr decision 2) | cloud | `wss://`: TLS 1.3 only (ring provider, no `tls12`), the host's roots from `rustls-native-certs` loaded at each dial, SNI from the host; `ws://` only to loopback (`check_encrypted` before any byte or name lookup) | complies | `ws://` to another computer in `link.json` stops the start: exit 2 with criterion 125's sentence (`curvyo-connector-server`) |
| 17 | Built-in relay | Planned (ADR 0070 decision 8b) | apps | Planned `ws://` on the LAN | would violate | not built in this epic |
| 18 | App to connector channel | Built in stage d2b (connector side): Noise `KK` (C15) inside 16, `curvyo-sync-core/src/machine_member/mod.rs` with `channel/` | connector | Noise inside the relay socket; every connector frame inside it | complies | none |
| 19 | `grbl-tcp` controller link | `curvyo-connector-io/src/tcp_link.rs` (`specs/0173`) | GRBL controller | plain TCP: job text, status, `$$` | exception (X4, customer, 2026-12-09) | warning in README and connector guide; no code change |
| 20 | Serial and USB controller links | `serial_link.rs`, `usb_link.rs` | cable | not a network | out of scope | none |
| 21 | Connector announcement | `curvyo-dnssd-io/src/advertise.rs`; TXT `curvyo-connector-core/src/dns_sd.rs`; Built (slice 4): the record follows the mode in `curvyo-connector-io/src/announce.rs` | multicast | clear (X2) | exception (confirmed 2026-12-09; `setup=open` in maintenance mode, Frage jf5e A, 2026-12-22, Built in `specs/crx6-connector-three-ways` slice 4) | none |
| 22 | Discovery browse | `curvyo-dnssd-io/src/browse.rs`, `curvyo-app/src/connector_discover.rs`, `curvyo-app/src/cloud_discover.rs` | multicast | queries in clear (X2) | exception (confirmed 2026-12-09) | none; the cloud list's browse runs only while the list is open (Built in PR a3) |
| 23 | Cloud announcement and the confirm-time request | **Built (a3):** `curvyo-sync-server/src/announce.rs`, `curvyo-sync-core/src/discovery.rs` (records), `curvyo-dnssd-io/src/advertise.rs`; the app's `curvyo-app/src/cloud_discover.rs`, `curvyo-storage-io/src/http.rs` `get_once` | multicast (the announcement); the cloud's own `https` address (the confirm) | announcement: clear, with `url` (X2); the confirm: `https` with a checked certificate | announcement: exception (confirmed 2026-12-09); confirm: complies | announcement only with `public_url` and setting `discovery` on, never an `http` loopback URL (see below); a found cloud's name is shown as text with control and bidi characters removed; the confirm only after the maker's click and never to a plain address |
| 24 | Model download | `frontend/src/lib/modelDownload.ts`, URL from `curvyo-imageai-core` manifest (ADR 0076) | `https://models.curvyo.org` | https | complies; on a cloud's origin the server's CSP allows exactly this host in `connect-src` (Frage fhad A, answered 2026-12-12), so the download works in the web app there too; it starts only when the maker runs Remove background, Upscale or Denoise in Adjust, is a `GET` with `credentials: "omit"` and `referrerPolicy: "no-referrer"`, and sends no document data (`tests/modelDownload.test.ts`) | none |
| 25 | Online library, Git catalogues, Iconify | `curvyo-storage-io/src/http.rs` (`https_only`, redirects to https only, bearer to its origin only), `online_fetch.rs`; `curvyo-library-core` refuses `http` (`RequestError::NotHttps`) | catalogue hosts | https, OS roots | complies | none (its tests use `http://127.0.0.1`, X1) |
| 26 | Fonts, wasm and app files | `frontend` `fetch` of `BASE_URL` (`useText.ts`, `fontFaceLoader.ts`, `traceJobs.ts`, ...) | the app's own origin | desktop: Tauri asset protocol, no network; browser: the page's origin | complies (follows 6 for a cloud origin) | none |
| 27 | OpenID provider calls | **Built (PR b1)** `curvyo-sync-server/src/oidc_http.rs` (`ureq` 3), `oidc.rs`, `oidc_registry.rs` (ADR k68q decision 8) | provider | https, OS roots; `http` issuer only on loopback | complies | none |
| 28 | OpenID redirect to the desktop app | **Built (PR b3)** `curvyo-app/src/cloud_signin_listener.rs` (ADR k68q decision 5, note b3; 7.2) | system browser | `http://127.0.0.1:<port>/curvyo-signin`, IPv4 loopback only | exception X1 | none |
| 28a | Desktop calls to its cloud's `/api` | **Built (PR b3)** `curvyo-storage-io/src/cloud_http.rs` (`UreqCloud`), `curvyo-app/src/cloud_account.rs` (7.2) | the cloud | https only (`https_only`), OS roots, no redirect, bearer in `Authorization` only | complies | none (its tests use `http://127.0.0.1`, X1) |
| 29 | Tauri dev server | `curvyo-app/tauri.conf.json` `devUrl`; `frontend/vite.config.ts` (no `server.host`) | webview | `http://localhost:1420`, development only | exception X1 | guide: never `--host` |
| 30 | Performance probe | `frontend/src/lib/perfProbe.ts` (`VITE_CURVYO_PERF`) | local probe | `ws://127.0.0.1` by convention, checked | **X1 (Built, a0)**: `lib/perfProbe.ts` opens its socket through `openChecked`, so the rule runs | none |
| 31 | Name resolution, TLS server name | operating system | resolver, any TLS peer | clear (the OS's choice) | exception X3 (Proposal) | none |
| 32 | Links opened in the system browser | `tauri-plugin-opener` in `curvyo-app` | any | the browser's own traffic, the maker's act | out of scope | none |

Cloud HTTP answers (`curvyo-sync-server/src/headers.rs`, Built in a2, ADR 1zr0 decision 3, ADR 49wc
decision 4): every answer of the server's port, the WebSocket upgrade, `/healthz` and
`/.well-known/curvyo-cloud` included, carries `Content-Security-Policy` (Appendix A
`CONTENT_SECURITY_POLICY_VALUE`: `default-src 'self'`, `script-src 'self' 'wasm-unsafe-eval'`,
`style-src 'self'`, `img-src` and `font-src 'self' data: blob:`, `worker-src 'self'`,
`connect-src 'self' blob: https://models.curvyo.org`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`,
`frame-ancestors 'none'`; the sources beyond ADR 1zr0's four are the editor's own drawings and
fonts, never another origin; `blob:` in `connect-src` lets the page read back an object URL it
made itself, the material test photo's crop in `frontend/src/components/panel/TestPhoto.tsx`, which
is no network request, Proposal of PR a2's fix round; `https://models.curvyo.org` in `connect-src`
is the one foreign origin of the policy, no other directive names a host, no wildcard, no
`huggingface.co`, no `raw.githubusercontent.com`: Frage fhad A, answered 2026-12-12, so that the
three AI steps of Adjust can download their model in the web app on a cloud's origin; the host is
`MODEL_HOST` of `curvyo-imageai-core`, ADR 0076), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, and
`Strict-Transport-Security: max-age=31536000` only when `public_url` is `https://` (never
`includeSubDomains` or `preload`). A proxy may replace this header with its own: ingress-nginx does, by
default with `includeSubDomains`, and the Kubernetes example therefore patches the controller's
ConfigMap (`docs/guides/proxy-examples/kubernetes/ingress-nginx-hsts.yaml`); the nightly proxy run
checks the value the browser receives. No answer of slice a sets a cookie (`tests/web_socket.rs`
checks every answer for `Set-Cookie`). The web app is read from the `web` directory per request
(`web.rs`): the path is percent-decoded and refused when a segment is empty, `.`, `..`, starts
with `.`, or holds `/`, `\`, `:` or NUL; the file is resolved with its links and must stay inside
the directory; a directory is never listed; only a fixed table of types is served (`web.rs`
`CONTENT_TYPES`: `html`, `js`, `mjs`, `wasm`, `css`, `svg`, `png`, `woff2`, `json`, `ico`,
`webmanifest`, and the editor's `otf`, `ttf`, `txt`, `bin`, `gz`, `onnx`); a `%` escape must be two hex digits; a missing web app or one
whose `version.txt` names another version answers every page with one static notice without a
script, a path or a version list.

Desktop webview CSP (`curvyo-app/tauri.conf.json`, Built in a0): `connect-src` allows `wss:` and
plain `ws:` only to `ws://localhost:*`, `ws://127.0.0.1:*` and `ws://[::1]:*` (Appendix A,
`curvyo-app/src/main.rs` `LOOPBACK_SOURCES`; the test
`the_content_security_policy_allows_plain_sockets_to_loopback_only` fails on a bare `ws:`). A second
fence behind the page's one socket helper; confirmed on WebKitGTK only (see the a0 notes of
`specs/yccg-cloud/plan.md` for the other two webviews). On WebKitGTK the `ws://[::1]:*` source is
ignored, so a socket to the literal `[::1]` is blocked there; `localhost` and `127.0.0.1` connect.
Both policies also name `http://ipc.localhost`: this is Tauri's in-process IPC alias, answered
inside the application and never sent to a network interface. It is listed here because its
spelling is `*.localhost`, which the loopback definition of ADR 7xv5 decision 2 does not accept for
a server address; no server address check ever sees it.

PR c1 adds no network path: the browser's New workspace, Save to cloud and the next-start sweep
(`lib/heldSweep.ts`) dial the workspace's room through the background runner's transport, whose
socket factory is `relaySocketFor` -> `openChecked` -> `openRelaySocket(address, check_server_address)`
(`lib/relaySocket.ts`), and `check_server_address` is `check_encrypted` (row 1), exactly as Share and
Sync these do, and the desktop's cloud sections read replicas that are on the
machine. Nothing unencrypted leaves the machine: every new byte (the list registers, the devices-list
summaries, the first snapshot of a new workspace) is inside an E1 envelope inside TLS, or loopback.
The relay rows (12.4 rows 1 to 5) are unchanged: no frame, no reason and no protocol number is new
(protocol stays 4, data directory format stays 3). Since the note "c1: stored means acknowledged"
(2026-12-17) nothing new is sent or stored, and less is sent again: a change is sent again only when
the room has not acknowledged it (the client keeps the E1 nonce of every envelope it sent for an
unanswered push, in memory only, with the push; dropped at its answer (an `Ack`, or a `Nack`, after
which no send of it is in the room) or when the session ends; never stored; and it takes a catch-up
record carrying one of them as that push's `Ack`, `curvyo-sync-core/src/client/inbound.rs`
`own_push`, `client/answers.rs` `on_nack`), a picture only when the acknowledged version
does not show it, no asset record of the room brought it and none is in flight
(`session/workspace_sends.rs` `workspace_send_unsent`, `session/workspace_sync.rs`
`bind_workspace_stream`), and a reconnect's `since_seq` never passes an unanswered push
(`ClientSession::cursor`), so a reconnect may ask from an earlier sequence and receive records it had,
sealed as before; the marker's stored `server_seq` likewise never passes an unanswered push, or an
acknowledged push whose mark is not yet in its file (`session/workspace_channel.rs`
`persisted_cursor`); since c1 fix round 8 this holds for the open document's own acknowledged
pushes too: a save releases only those whose version the saved document holds
(`session/workspace_marks.rs` `open_packed`). Share files are rewritten once more after an `Ack` (row of 5.2). Since c1 fix
round 6 a device group's devices-list changes that were saved but not acknowledged when the app
stopped (a summary held by the 15 s window, a push without its `Ack`) go out once more after the next
start, from the `synced_version` of `devices/group.json` (the browser's `group` record): bytes that
were to be sent anyway, in an E1 envelope inside TLS like every group record; without a stored version
the whole list goes out once (`device_group_glue.rs` `set_acknowledged`). Since c1 fix round 7 a
received record that a document cannot take (it builds on a change the document lacks) is never
counted as written: a save of the open document stops before it (`session/workspace_channel.rs`
`applied_through`) and the background writer keeps it (as before), so the marker's `server_seq`
stays before it; the device then reads the room again from its snapshot, the existing resync of
criterion 25 (a reconnect with `since_seq` 0, once per room head): the same sealed records and
snapshot parts it was entitled to, inside TLS, nothing new leaves the device
(`session/sync_records.rs` `retry_unapplied`, `session/workspace_files.rs`
`background_write_failed`). Round 7 raised criterion 25's one-time "rejected" notice with it; since
round 8 a read for missing history raises none (`ClientSession::refetch`, the same once-per-head
rule; a refused record still raises it through `record_rejected`), and it also runs when an opened
document or a closed file lacks an own acknowledged edit (`session/workspace_left.rs`
`opened_mark_lacking`, `session/sync_stored.rs` `workspace_mark_stored`) and on a 2 s retry of a
record the open document could not take (`session/workspace_retry.rs`). Since round 8 a workspace
snapshot is built only when no own acknowledged change and no record the open document lacks lies
at or below what it covers, as the relay drops the records a snapshot covers
(`session/workspace_channel.rs` `snapshot_holds`). Since c1 fix round 13 it carries the open document
without the edits that did not go out, held or discarded (`session/workspace_files.rs`
`snapshot_open_document`).

#### Row 23 in full: the cloud's announcement and the confirm (Built in PR a3)

**What is announced** (`announce.rs` `plan`, `curvyo-sync-core/src/discovery.rs` `txt_strings`). Only when
the server has a `public_url` **and** the setting `discovery` is on (default on; file key, flag
`--discovery` and `CURVYO_SYNC_DISCOVERY`), and the public URL is not `http://` on loopback (a
loopback address is useless to another computer; the start line says "public URL is this computer
only: nothing is announced on the network"). Avahi registers one service:

| Part | Content |
|---|---|
| Service type | `_curvyo-cloud._tcp` |
| Instance label | the cloud's name, at most 63 bytes (cut at a character boundary), the DNS label limit |
| Port | the port of the public URL (443 when it names none), never the server's own port |
| TXT `txtvers` | `1` |
| TXT `proto` | the newest relay protocol the server speaks (`PROTOCOL_VERSION`, 6 since stage d2a of slice d) |
| TXT `name` | the setting `name`, else the host of the public URL, else "Curvyo cloud" (`well_known.rs` `cloud_name`; the machine's host name is never read), cut so that `name=` and the value fit one 255-byte TXT string |
| TXT `url` | the public URL as the operator wrote it, `https://...`; a URL that does not fit one TXT string (251 bytes) is not announced and the start line says so |

Exactly these four TXT keys; a test with a fake Avahi on a private bus asserts the type, the port and
every TXT string (`curvyo-sync-server/tests/announce_socket.rs`). There is no user, device,
document, job, key, token, account or machine state in it. Without `public_url` nothing is announced
and the plain port never is (criterion 130).

**What a listener on the LAN learns.** In total: from Curvyo's own four TXT values, that a Curvyo
cloud exists, its name (`name`), its public URL (`url`; a name the operator already chose to
publish, the cloud answers the same to anyone who reaches the URL), the TXT version (`txtvers`) and
the newest relay protocol number (`proto`); plus, from Avahi's own records next to ours (the A and
AAAA records and the SRV record's target and port, which Curvyo does not control and cannot
suppress), the host name of the computer the server runs on, its addresses and the announced port
(the public URL's port) (X2). A listener learns nothing about who uses the cloud, what rooms,
devices or documents exist, or about the machine beyond what Avahi publishes. Announcements are
unauthenticated: anyone on the LAN can announce a name and a URL of their own. That is why the app
lists a found cloud only as an offer (below), and a name read from the network is shown as text
with control characters (C0, DEL, C1) and bidirectional formatting characters (U+061C, U+200E,
U+200F, U+202A to U+202E, U+2066 to U+2069) removed, never opened; the address shown next to it is
the transport rule's own form (an ASCII host and port), which is what the maker confirms. A key
repeated in the TXT records counts once, the first (RFC 6763 section 6.4).

**When it stops.** The registration is freed before the process ends (shutdown frees it first). Without
D-Bus or Avahi the server logs one line `event=advertise-unavailable msg="<reason>"` at `warn` and runs on; it never starts
the Avahi daemon (every call carries `NoAutoStart`) and never retries in a loop. In a container the
announcement needs the host's D-Bus and host networking; in Kubernetes the pod is not on the LAN and
the example sets `discovery = false`.

**What the desktop app does with it** (`cloud_discover.rs`; criterion 5). The list "Connect to a
Curvyo cloud" browses `_curvyo-cloud._tcp` only while it is open (multicast queries naming the
service type, X2) and lists the name and the announced `url`. An entry whose `url` is not `https://`
(or that the rule refuses: `ws://`, a path, user information) is shown disabled with the rule's
refusal text and can never be picked, in the page and again in the host's confirm. **Nothing is sent
to a found cloud before the maker confirms** (R-SYS-007). On the confirm the host makes exactly one
request: `GET <url>/.well-known/curvyo-cloud` over `https` (`UreqTransport::get_once`: the system's
trust roots, no redirect followed, no cookie, no `Authorization`, no token, no body sent, at most
16 KiB read, 10 s to connect and 60 s in all; a plain address is refused before any connection).
It reads `name`, `protocols` and `public_url`; when `public_url` differs from the confirmed address
and itself passes the same rule (`https`, no path), the app uses that one and says so; otherwise the
confirmed address stays. The result is the Server field only: a stored address of a device group or
a workspace is never rewritten by discovery (ADR 7xv5 decision 4; that is "Change address..."). The
web app cannot discover; on a cloud's origin it shows the cloud's address and a QR code drawn from
that address by `curvyo-codes-core`'s encoder in the page (no request, the code holds exactly the
public `https` URL).

### 12.5 Kubernetes with a TLS sidecar (the loopback layout of Frage 4vp1): the sketch the tested files follow

The server listens on `127.0.0.1:8787` inside the pod; an nginx sidecar in the same pod (containers
of a pod share one loopback) terminates TLS on `8443` with a certificate from cert-manager; the
ingress re-encrypts to it and checks that certificate; a NetworkPolicy admits only the ingress
controller. The hop ingress to pod is TLS, sidecar to server is loopback (X1). The Ingress's `tls`
and `rules` sections are the usual ones and left out; the guide ships the full files
(`docs/guides/proxy-examples/kubernetes/`, Built in a2: the same layout, with the config and the
sidecar's `default.conf` as files of a kustomization, probes by the `healthcheck` subcommand) and
the nightly workflow `proxy-examples.yml` runs them on kind (criterion 2). Not run on the machine
the examples were written on (no cluster there).

```yaml
apiVersion: cert-manager.io/v1
kind: Certificate                     # from a cluster-internal CA issuer; the Secret gets ca.crt
metadata: {name: curvyo-cloud-backend, namespace: curvyo}
spec:
  secretName: curvyo-cloud-backend-tls
  issuerRef: {kind: ClusterIssuer, name: cluster-internal-ca}
  dnsNames: [curvyo-cloud.curvyo.svc]
---
apiVersion: apps/v1
kind: Deployment
metadata: {name: curvyo-cloud, namespace: curvyo}
spec:
  replicas: 1
  strategy: {type: Recreate}
  selector: {matchLabels: {app: curvyo-cloud}}
  template:
    metadata: {labels: {app: curvyo-cloud}}
    spec:
      volumes:                        # plus the data volume, config and client secret (ADR rz9m)
        - {name: tls, secret: {secretName: curvyo-cloud-backend-tls}}
        - {name: nginx-conf, configMap: {name: curvyo-cloud-tls-sidecar}}
      containers:
        - name: cloud                 # config: listen = "127.0.0.1:8787",
          image: ghcr.io/curvyo/curvyo-sync-server:<version>   # public_url = "https://cloud.example.org",
          readinessProbe:             # trusted_proxies = ["127.0.0.1/32", "<ingress pod range>"]
            exec: {command: [curvyo-sync-server, healthcheck]}
        - name: tls
          image: nginxinc/nginx-unprivileged:<pinned>
          ports: [{containerPort: 8443}]
          volumeMounts:
            - {name: tls, mountPath: /tls, readOnly: true}
            - {name: nginx-conf, mountPath: /etc/nginx/conf.d, readOnly: true}
---
apiVersion: v1
kind: Service
metadata: {name: curvyo-cloud, namespace: curvyo}
spec: {selector: {app: curvyo-cloud}, ports: [{port: 443, targetPort: 8443}]}
---
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: curvyo-cloud
  namespace: curvyo
  annotations:
    nginx.ingress.kubernetes.io/backend-protocol: "HTTPS"
    nginx.ingress.kubernetes.io/proxy-ssl-verify: "on"
    nginx.ingress.kubernetes.io/proxy-ssl-secret: "curvyo/curvyo-cloud-backend-tls"
    nginx.ingress.kubernetes.io/proxy-ssl-name: "curvyo-cloud.curvyo.svc"
    nginx.ingress.kubernetes.io/proxy-ssl-server-name: "on"
    nginx.ingress.kubernetes.io/proxy-read-timeout: "300"
    nginx.ingress.kubernetes.io/proxy-send-timeout: "300"
    nginx.ingress.kubernetes.io/proxy-body-size: "64m"
---
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy                   # only the ingress controller reaches 8443
metadata: {name: curvyo-cloud, namespace: curvyo}
spec:
  podSelector: {matchLabels: {app: curvyo-cloud}}
  ingress:
    - from: [{namespaceSelector: {matchLabels: {kubernetes.io/metadata.name: ingress-nginx}}}]
      ports: [{port: 8443}]
```

The sidecar's `default.conf`:

```nginx
server {
    listen 8443 ssl;
    ssl_certificate     /tls/tls.crt;
    ssl_certificate_key /tls/tls.key;
    ssl_protocols       TLSv1.2 TLSv1.3;
    location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_read_timeout 300s;
        proxy_send_timeout 300s;
        client_max_body_size 64m;
    }
}
```

What A means for the cluster, in short:

- `X-Forwarded-For`: the ingress adds the client, the sidecar adds the ingress pod; the server
  trusts `127.0.0.1/32` and the ingress pod range and walks right to left (ADR 49wc decision 3).
- Certificate renewal: cert-manager renews the Secret; nginx reads it at start, so a renewal needs a
  rollout (a reloader such as Stakater Reloader, or a `kubectl rollout restart` scheduled before
  expiry). `Recreate` means a few seconds offline per rollout; clients reconnect by themselves.
- Metrics: the sidecar gets a second `server` block on another TLS port that proxies `/metrics` to
  the server's loopback metrics address; Prometheus scrapes it over TLS with the cluster CA.
- traefik instead of ingress-nginx: a `ServersTransport` with the cluster CA as `rootCAs` and the
  service scheme `https`. ingress-nginx was announced for retirement by Kubernetes SIG Network;
  the tested files follow the controller the customer runs.
- Mesh alternative (X5, the operator's responsibility): with Linkerd or Istio mTLS on both the
  ingress and the cloud pod, the operator sets `listen = "0.0.0.0:8787"` explicitly and runs no
  sidecar of ours; documented, not run by the tester.

## Appendix A. Constants checked against the code

Each row: file, constant name, and the text right of `=` in its definition, verbatim. The check of
ADR rz9m decision 9 finds `const <name>` in the file and compares the text.

| File | Constant | Defined as |
|---|---|---|
| `curvyo-crypto-core/src/envelope.rs` | `ENVELOPE_VERSION` | `1` |
| `curvyo-crypto-core/src/envelope.rs` | `HEADER_LEN` | `39` |
| `curvyo-crypto-core/src/envelope.rs` | `NONCE_LEN` | `24` |
| `curvyo-crypto-core/src/envelope.rs` | `SIGNED_FLAG` | `1` |
| `curvyo-crypto-core/src/envelope.rs` | `SIGNATURE_BLOCK_LEN` | `32 + 64` |
| `curvyo-crypto-core/src/envelope.rs` | `SIGNATURE_TAG` | `b"curvyo-envelope-sig-v1"` |
| `curvyo-crypto-core/src/aead.rs` | `TAG_LEN` | `16` |
| `curvyo-crypto-core/src/wrap.rs` | `WRAP_LEN` | `8 + 32 + 32 + aead::TAG_LEN` |
| `curvyo-crypto-core/src/wrap.rs` | `WRAP_INFO` | `b"curvyo-wrap-v1"` |
| `curvyo-crypto-core/src/keys.rs` | `KEY_ID_TAG` | `b"curvyo-epoch-id-v1"` |
| `curvyo-crypto-core/src/keyring/entry.rs` | `ENTRY_VERSION` | `1` |
| `curvyo-crypto-core/src/keyring/entry.rs` | `HASH_TAG` | `b"curvyo-keyring-entry-v1"` |
| `curvyo-crypto-core/src/keyring/entry.rs` | `SIGNATURE_TAG` | `b"curvyo-keyring-sig-v1"` |
| `curvyo-crypto-core/src/keyring/log.rs` | `MAGIC` | `b"CYKR"` |
| `curvyo-crypto-core/src/keyring/log.rs` | `LOG_VERSION` | `1` |
| `curvyo-crypto-core/src/invite.rs` | `INVITE_INFO` | `b"curvyo-invite-key-v1"` |
| `curvyo-crypto-core/src/backup.rs` | `BACKUP_RECORD_VERSION` | `1` |
| `curvyo-crypto-core/src/backup.rs` | `BACKUP_SERVER_MAX` | `1024` |
| `curvyo-crypto-core/src/noise/mod.rs` | `NOISE_PROTOCOL_NAME` | `"Noise_KK_25519_ChaChaPoly_SHA256"` |
| `curvyo-crypto-core/src/noise/mod.rs` | `CHANNEL_PROLOGUE_LABEL` | `b"curvyo-connector-channel-v1"` |
| `curvyo-crypto-core/src/noise/mod.rs` | `CHANNEL_VERSION` | `0x01` |
| `curvyo-crypto-core/src/noise/mod.rs` | `NOISE_MAX_MESSAGE` | `65_535` |
| `curvyo-crypto-core/src/noise/mod.rs` | `NOISE_TAG_LEN` | `16` |
| `curvyo-crypto-core/src/noise/mod.rs` | `NOISE_MAX_PLAINTEXT` | `NOISE_MAX_MESSAGE - NOISE_TAG_LEN` |
| `curvyo-crypto-core/src/noise/mod.rs` | `NOISE_HANDSHAKE_LEN` | `32 + 1 + NOISE_TAG_LEN` |
| `curvyo-sync-core/src/channel/mod.rs` | `CHANNEL_WINDOW` | `4` |
| `curvyo-sync-core/src/channel/mod.rs` | `CHANNEL_HANDSHAKE_MS` | `10_000` |
| `curvyo-sync-core/src/channel/mod.rs` | `CHANNEL_FRAME_MAX` | `1024 * 1024` |
| `curvyo-sync-core/src/channel/pace.rs` | `CHANNEL_FRAMES_PER_SECOND` | `50` |
| `curvyo-sync-core/src/channel/pace.rs` | `CHANNEL_FRAME_BURST` | `200` |
| `curvyo-sync-core/src/channel/pace.rs` | `CHANNEL_QUEUE_RECORDS` | `1_024` |
| `curvyo-sync-core/src/channel/pace.rs` | `CHANNEL_QUEUE_BYTES` | `4 * 1024 * 1024` |
| `curvyo-sync-core/src/channel/record.rs` | `RECORD_MORE` | `0x01` |
| `curvyo-sync-core/src/channel/record.rs` | `RECORD_LAST` | `0x02` |
| `curvyo-sync-core/src/channel/record.rs` | `RECORD_CREDIT` | `0x03` |
| `curvyo-sync-core/src/channel/record.rs` | `RECORD_PRIORITY` | `0x04` |
| `curvyo-sync-core/src/channel/record.rs` | `CHANNEL_RECORD_BODY_MAX` | `NOISE_MAX_PLAINTEXT - 1` |
| `curvyo-crypto-core/src/backup.rs` | `BACKUP_LABEL_MAX` | `256` |
| `curvyo-crypto-core/src/backup.rs` | `CONTEXT` | `b"curvyo-backup-v1"` |
| `curvyo-crypto-core/src/backup.rs` | `WRITE_CONTEXT` | `b"curvyo-backup-write-v1"` |
| `curvyo-crypto-core/src/backup.rs` | `NONCE_LEN` | `24` |
| `curvyo-crypto-core/src/backup.rs` | `LINK_CONTEXT` | `b"curvyo-backup-link-v1"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `RECOVERY_CODE_CONTEXT` | `b"curvyo-recovery-v1"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `RECOVERY_CODE_BYTES` | `16` |
| `curvyo-crypto-core/src/recovery_code.rs` | `RECOVERY_CODE_CHARS` | `26` |
| `curvyo-crypto-core/src/recovery_code.rs` | `RECOVERY_CODE_GROUPS` | `[5, 5, 5, 5, 6]` |
| `curvyo-crypto-core/src/recovery_code.rs` | `INFO_IDENTITY` | `b"identity"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `INFO_WRAP` | `b"wrap"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `INFO_ID` | `b"id"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `INFO_WRITE` | `b"write"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `RECOVERY_CODE_LABEL` | `"Recovery code"` |
| `curvyo-crypto-core/src/recovery_code.rs` | `RESTORE_SEEDS_LABEL` | `b"curvyo-restore-seeds-v1"` |
| `curvyo-sync-core/src/relay/backups.rs` | `BACKUPS_PER_ACCOUNT_MAX` | `64` |
| `curvyo-crypto-core/src/pair_channel.rs` | `PAIR_CONTEXT` | `"curvyo-pair-v1"` |
| `curvyo-crypto-core/src/pair_channel.rs` | `ENROL_MACHINE_CONTEXT` | `"curvyo-enrol-machine-v1"` |
| `curvyo-connector-core/src/cloud.rs` | `KEYRING_ENTRIES_MAX` | `256` |
| `curvyo-crypto-core/src/pair_channel.rs` | `PAIR_MESSAGE_VERSION` | `1` |
| `curvyo-crypto-core/src/pair_channel.rs` | `KIND_SHARE` | `1` |
| `curvyo-crypto-core/src/pair_channel.rs` | `KIND_CONFIRM` | `2` |
| `curvyo-crypto-core/src/pair_channel.rs` | `KIND_WELCOME` | `3` |
| `curvyo-crypto-core/src/crockford.rs` | `ALPHABET` | `b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"` |
| `curvyo-crypto-core/src/pair_code.rs` | `SLOT_CHARS` | `3` |
| `curvyo-crypto-core/src/pair_code.rs` | `SECRET_CHARS` | `5` |
| `curvyo-crypto-core/src/pair_code.rs` | `PAIR_SLOTS` | `1 << 15` |
| `curvyo-crypto-core/src/pair_code.rs` | `SECRET_COUNT` | `1 << 25` |
| `curvyo-crypto-core/src/pake.rs` | `DSI` | `b"CPaceRistretto255"` |
| `curvyo-crypto-core/src/pake.rs` | `DSI_ISK` | `b"CPaceRistretto255_ISK"` |
| `curvyo-crypto-core/src/pake.rs` | `HASH_BLOCK` | `128` |
| `curvyo-sync-core/src/relay/admission.rs` | `PROOF_TAG` | `b"curvyo-relay-v1"` |
| `curvyo-sync-core/src/frame/mod.rs` | `PROTOCOL_VERSION` | `6` |
| `curvyo-sync-core/src/frame/mod.rs` | `PROTOCOL_TAGS` | `5` |
| `curvyo-sync-core/src/frame/mod.rs` | `PROTOCOL_MACHINE` | `6` |
| `curvyo-sync-core/src/frame/mod.rs` | `CHANNEL_BODY_MAX` | `65_535` |
| `curvyo-sync-core/src/frame/codec_channel.rs` | `OWNER_NAME_MAX` | `255` |
| `curvyo-sync-core/src/relay/channels.rs` | `CHANNELS_PER_CONNECTION` | `16` |
| `curvyo-sync-core/src/relay/channels.rs` | `CHANNEL_OPENS_PER_MINUTE` | `30` |
| `curvyo-sync-core/src/relay/channels.rs` | `CHANNEL_MESSAGES_PER_SECOND` | `400` |
| `curvyo-sync-core/src/relay/channels.rs` | `CHANNEL_MESSAGE_BURST` | `2_000` |
| `curvyo-sync-core/src/frame/mod.rs` | `PROTOCOL_CLOUD` | `4` |
| `curvyo-sync-core/src/frame/mod.rs` | `FETCH_TAGS_MAX` | `256` |
| `curvyo-sync-core/src/frame/mod.rs` | `BLOB_GET_MAX` | `64` |
| `curvyo-sync-core/src/frame/mod.rs` | `BLOB_ENVELOPE_MAX` | `65_536` |
| `curvyo-sync-core/src/stream_tag.rs` | `LABEL` | `b"curvyo-stream-tag-v1"` |
| `curvyo-sync-core/src/stream_tag.rs` | `THUMB` | `b"thumb"` |
| `curvyo-sync-core/src/thumbnail.rs` | `THUMBNAIL_BLOB_MAX` | `16_384` |
| `curvyo-sync-core/src/thumbnail.rs` | `MAGIC` | `b"CVTHUMB1"` |
| `curvyo-sync-core/src/thumbnail.rs` | `PNG_SIGNATURE` | `b"\x89PNG\r\n\x1a\n"` |
| `curvyo-sync-core/src/client/probe.rs` | `PROBE_FALLBACK_PROTOCOL` | `3` |
| `curvyo-sync-core/src/client/mod.rs` | `NACK_RETRY_MS` | `1_000` |
| `curvyo-sync-core/src/relay/guard.rs` | `REFUSED_HELLO_WAIT_MS` | `1_000` |
| `curvyo-sync-core/src/relay/limits.rs` | `UNAUTHENTICATED_PER_SOURCE` | `16` |
| `curvyo-sync-core/src/relay/limits.rs` | `UNAUTHENTICATED_TOTAL` | `512` |
| `curvyo-sync-core/src/relay/limits.rs` | `ADMISSION_MS` | `10_000` |
| `curvyo-sync-core/src/relay/limits.rs` | `FAILED_PROOFS` | `30` |
| `curvyo-sync-core/src/relay/limits.rs` | `FAILED_PROOF_WINDOW_MS` | `60_000` |
| `curvyo-sync-core/src/relay/limits.rs` | `REFUSAL_MS` | `60_000` |
| `curvyo-sync-core/src/relay/limits.rs` | `RECORDS_PER_SECOND` | `100` |
| `curvyo-sync-core/src/relay/limits.rs` | `RECORD_BURST` | `1_000` |
| `curvyo-sync-server/src/data_dir.rs` | `MARKER` | `"curvyo-data.toml"` |
| `curvyo-sync-server/src/data_dir.rs` | `DATA_FORMAT` | `5` |
| `curvyo-account-core/src/links_file.rs` | `LINKS_FORMAT` | `2` |
| `curvyo-account-core/src/links_file.rs` | `LINKS_FORMAT_ROOMS` | `1` |
| `curvyo-sync-server/src/socket.rs` | `KEEPALIVE_PING` | `Duration::from_secs(20)` |
| `curvyo-sync-server/src/socket.rs` | `KEEPALIVE_DEAD` | `Duration::from_secs(50)` |
| `curvyo-sync-server/src/store.rs` | `TOMBSTONES` | `"tombstones"` |
| `curvyo-sync-server/src/admin_socket.rs` | `ADMIN_SOCKET` | `"admin.sock"` |
| `curvyo-sync-server/src/admin_socket.rs` | `SOCKET_MODE` | `0o600` |
| `curvyo-sync-server/src/admin_wire.rs` | `REQUEST_MAX` | `64 * 1024` |
| `curvyo-sync-core/src/relay/delete.rs` | `DELETE_TAG` | `b"curvyo-delete-room-v1"` |
| `curvyo-sync-server/src/data_dir.rs` | `LOCK` | `"lock"` |
| `curvyo-sync-server/src/hub.rs` | `TICK_MS` | `1_000` |
| `curvyo-sync-server/src/config.rs` | `CONFIG_VARIABLE` | `"CURVYO_SYNC_CONFIG"` |
| `curvyo-sync-core/src/frame/mod.rs` | `OLDEST_PROTOCOL_VERSION` | `1` |
| `curvyo-sync-core/src/frame/mod.rs` | `MAX_MESSAGE_LEN` | `64 * 1024 * 1024` |
| `curvyo-sync-core/src/relay/backups.rs` | `BACKUP_RECORD_MAX` | `4096` |
| `curvyo-sync-core/src/relay/pair_slots.rs` | `PAIR_SLOT_LIFETIME_MS` | `5 * 60 * 1000` |
| `curvyo-sync-core/src/relay/pair_slots.rs` | `PAIR_JOINS_PER_SLOT` | `5` |
| `curvyo-sync-core/src/relay/pair_slots.rs` | `PAIR_SLOTS_PER_SERVER` | `4096` |
| `curvyo-sync-core/src/relay/pair_slots.rs` | `PAIR_MESSAGE_MAX` | `4096` |
| `curvyo-sync-core/src/pairing/opener.rs` | `PAIR_WRONG_TRIES` | `5` |
| `curvyo-sync-core/src/client/link.rs` | `PING_MS` | `2_000` |
| `curvyo-sync-core/src/client/link.rs` | `OFFLINE_MS` | `4_000` |
| `curvyo-sync-core/src/workspace_stream.rs` | `PART_BYTES` | `4 * 1024 * 1024` |
| `curvyo-sync-core/src/workspace_stream.rs` | `PART_PADDING` | `64 * 1024` |
| `curvyo-sync-core/src/workspace_stream.rs` | `INNER_HEADER` | `16 + 8` |
| `curvyo-sync-core/src/library_blob.rs` | `BLOB_STREAM_ID` | `*b"curvyo.fontblob1"` |
| `curvyo-sync-server/src/room_files.rs` | `RECORD_HEAD` | `8 + 1 + 4` |
| `curvyo-sync-core/src/relay/snapshot.rs` | `STAGED_BYTES_MAX` | `2 * 1024 * 1024 * 1024` |
| `curvyo-sync-server/src/outbox.rs` | `OUTGOING_MAX` | `16 * 1024 * 1024` |
| `curvyo-sync-server/src/server.rs` | `LARGE_MESSAGE` | `1024 * 1024` |
| `curvyo-sync-server/src/server.rs` | `INBOUND_BUDGET` | `128 * 1024 * 1024` |
| `curvyo-sync-server/src/snapshot_file.rs` | `MAGIC` | `b"CVYSNAP2"` |
| `curvyo-sync-server/src/backup_file.rs` | `FILE_VERSION` | `1` |
| `curvyo-storage-io/src/credentials.rs` | `FILE_MAGIC` | `b"CVYKEYS1"` |
| `curvyo-storage-io/src/credentials.rs` | `FILE_FORMAT` | `1` |
| `curvyo-storage-io/src/credentials.rs` | `ARGON2_MEMORY_KIB` | `19_456` |
| `curvyo-storage-io/src/credentials.rs` | `ARGON2_PASSES` | `2` |
| `curvyo-storage-io/src/credentials.rs` | `ARGON2_LANES` | `1` |
| `curvyo-storage-io/src/credentials.rs` | `ARGON2_MAX_MEMORY_KIB` | `1 << 20` |
| `curvyo-storage-io/src/credentials.rs` | `SALT_LEN` | `16` |
| `curvyo-storage-io/src/credentials.rs` | `NONCE_LEN` | `24` |
| `curvyo-storage-io/src/credentials.rs` | `SLOT_FILE` | `"credential-slot"` |
| `curvyo-storage-io/src/credentials.rs` | `KEY_FILE` | `"device-keys.bin"` |
| `curvyo-storage-io/src/credentials.rs` | `NAME` | `"device-identity"` |
| `curvyo-connector-io/src/spake.rs` | `APP_ID` | `b"curvyo-connector-app/0"` |
| `curvyo-connector-io/src/spake.rs` | `APP_CONFIRM` | `b"curvyo-connector pair confirm app"` |
| `curvyo-connector-io/src/spake.rs` | `CONNECTOR_CONFIRM` | `b"curvyo-connector pair confirm connector"` |
| `curvyo-connector-io/src/pairing_code.rs` | `CODE_LEN` | `8` |
| `curvyo-connector-io/src/pairing_code.rs` | `VALID_FOR` | `Duration::from_mins(10)` |
| `curvyo-connector-io/src/pairing_code.rs` | `ATTEMPTS` | `3` |
| `curvyo-connector-io/src/identity.rs` | `IDENTITY_FILE` | `"identity.pem"` |
| `curvyo-connector-io/src/identity.rs` | `VALID_DAYS` | `3650` |
| `curvyo-connector-io/src/record.rs` | `FORMAT` | `1` |
| `curvyo-connector-core/src/assembly.rs` | `MAX_JOB_BYTES` | `64 * 1024 * 1024` |
| `curvyo-connector-core/src/assembly.rs` | `MAX_CHUNK_BYTES` | `256 * 1024` |
| `frontend/src/lib/deviceKeyStore.ts` | `KEY_RECORD_FORMAT_VERSION` | `1` |
| `frontend/src/lib/deviceKeyStore.ts` | `DATABASE` | `"curvyo-keys"` |
| `frontend/src/lib/deviceKeyStore.ts` | `WRAP_KEY` | `"aes-gcm-256"` |
| `curvyo-sync-core/src/server_address.rs` | `NOT_ENCRYPTED_TEXT` | `"Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address."` |
| `curvyo-sync-server/src/config.rs` | `DEFAULT_LISTEN` | `"127.0.0.1:8787"` |
| `curvyo-sync-server/src/config.rs` | `NAME_CHARS_MAX` | `64` |
| `curvyo-sync-server/src/headers.rs` | `CONTENT_SECURITY_POLICY_VALUE` | `"default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; font-src 'self' data: blob:; worker-src 'self'; connect-src 'self' blob: https://models.curvyo.org; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"` |
| `curvyo-sync-server/src/headers.rs` | `CONTENT_TYPE_OPTIONS` | `"nosniff"` |
| `curvyo-sync-server/src/headers.rs` | `REFERRER_POLICY_VALUE` | `"no-referrer"` |
| `curvyo-sync-server/src/headers.rs` | `STRICT_TRANSPORT_SECURITY_VALUE` | `"max-age=31536000"` |
| `curvyo-sync-server/src/web.rs` | `VERSION_FILE` | `"version.txt"` |
| `curvyo-sync-server/src/web.rs` | `INDEX` | `"index.html"` |
| `curvyo-sync-server/src/web.rs` | `CACHE_HASHED` | `"public, max-age=31536000, immutable"` |
| `curvyo-sync-server/src/web.rs` | `CACHE_OTHER` | `"no-cache"` |
| `curvyo-sync-server/src/well_known.rs` | `WELL_KNOWN_PATH` | `"/.well-known/curvyo-cloud"` |
| `curvyo-sync-server/src/well_known.rs` | `FALLBACK_NAME` | `"Curvyo cloud"` |
| `curvyo-sync-server/src/healthcheck.rs` | `HEALTHCHECK_TIMEOUT` | `Duration::from_secs(5)` |
| `curvyo-sync-core/src/discovery.rs` | `SERVICE_TYPE` | `"_curvyo-cloud._tcp"` |
| `curvyo-sync-core/src/discovery.rs` | `TXT_VERSION` | `1` |
| `curvyo-sync-core/src/discovery.rs` | `MAX_LABEL_BYTES` | `63` |
| `curvyo-sync-core/src/discovery.rs` | `MAX_TXT_STRING_BYTES` | `255` |
| `curvyo-app/src/cloud_discover.rs` | `WELL_KNOWN_MAX` | `16 * 1024` |
| `curvyo-app/src/cloud_discover.rs` | `WELL_KNOWN_PATH` | `"/.well-known/curvyo-cloud"` |
| `frontend/src/lib/cloudOrigin.ts` | `WELL_KNOWN_PATH` | `"/.well-known/curvyo-cloud"` |
| `curvyo-ui-core/src/cloud_text.rs` | `PROXY_GUIDE_URL` | `"https://github.com/curvyo/curvyo/blob/main/docs/guides/sync-server.md#behind-a-proxy"` |
| `curvyo-app/src/main.rs` | `LOOPBACK_SOURCES` | `["ws://localhost:*", "ws://127.0.0.1:*", "ws://[::1]:*"]` |
| `curvyo-account-core/src/account.rs` | `ACCOUNTS_MAX` | `10_000` |
| `curvyo-account-core/src/accounts_file.rs` | `ACCOUNTS_FORMAT` | `1` |
| `curvyo-account-core/src/sessions_file.rs` | `SESSIONS_FORMAT` | `1` |
| `curvyo-account-core/src/settings.rs` | `ROOM_QUOTA_DEFAULT` | `Bytes(2_000_000_000)` |
| `curvyo-account-core/src/settings.rs` | `QUOTA_MIN` | `Bytes(1_000_000)` |
| `curvyo-account-core/src/ids.rs` | `REFERENCE_ALPHABET` | `b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"` |
| `curvyo-account-core/src/ids.rs` | `PROVIDER_ID_MAX` | `32` |
| `curvyo-account-core/src/time.rs` | `DAY_SECONDS` | `86_400` |
| `curvyo-account-core/src/session.rs` | `SESSION_IDLE` | `Seconds(604_800)` |
| `curvyo-account-core/src/session.rs` | `SESSION_ABSOLUTE` | `Seconds(2_592_000)` |
| `curvyo-account-core/src/session.rs` | `LAST_USE_STEP` | `Seconds(3_600)` |
| `curvyo-account-core/src/session.rs` | `ADMIN_WINDOW` | `Seconds(43_200)` |
| `curvyo-account-core/src/session.rs` | `SESSIONS_PER_ACCOUNT_MAX` | `100` |
| `curvyo-account-core/src/transaction.rs` | `TRANSACTION_LIFETIME` | `Seconds(600)` |
| `curvyo-account-core/src/transaction.rs` | `TRANSACTIONS_MAX` | `10_000` |
| `curvyo-account-core/src/confirmed.rs` | `CONFIRMED_LIFETIME` | `Seconds(300)` |
| `curvyo-account-core/src/start_over.rs` | `START_OVER_HEADROOM` | `Bytes(1024 * 1024)` |
| `curvyo-account-core/src/callback.rs` | `IAT_FUTURE` | `Seconds(60)` |
| `curvyo-account-core/src/callback.rs` | `AUTH_TIME_MAX_AGE` | `Seconds(300)` |
| `curvyo-account-core/src/callback.rs` | `IAT_PAST` | `Seconds(600)` |
| `curvyo-account-core/src/callback.rs` | `SUBJECT_MAX` | `255` |
| `curvyo-account-core/src/claims.rs` | `NAME_CHARS_MAX` | `64` |
| `curvyo-account-core/src/claims.rs` | `NAME_BYTES_MAX` | `255` |
| `curvyo-account-core/src/jwks.rs` | `JWKS_REFRESH_MIN` | `Seconds(300)` |
| `curvyo-account-core/src/jwks.rs` | `RSA_BITS_MIN` | `2048` |
| `curvyo-account-core/src/refused.rs` | `REFUSED_KEPT` | `20` |
| `curvyo-account-core/src/refused.rs` | `REFUSED_WINDOW` | `Seconds(86_400)` |
| `curvyo-account-core/src/refused.rs` | `DRAWS_MAX` | `64` |
| `curvyo-account-core/src/throttle.rs` | `STARTS_MAX` | `30` |
| `curvyo-account-core/src/throttle.rs` | `STARTS_WINDOW` | `Seconds(60)` |
| `curvyo-account-core/src/throttle.rs` | `CALLBACK_WINDOW` | `Seconds(60)` |
| `curvyo-account-core/src/throttle.rs` | `CALLBACK_FREE` | `50` |
| `curvyo-account-core/src/throttle.rs` | `BLOCK_MAX` | `Seconds(900)` |
| `curvyo-account-core/src/throttle.rs` | `CALLBACK_QUIET` | `Seconds(1_800)` |
| `curvyo-account-core/src/throttle.rs` | `SOURCES_MAX` | `65_536` |
| `curvyo-sync-server/src/cookies.rs` | `TRANSACTION_COOKIE` | `"__Host-curvyo-oidc"` |
| `curvyo-sync-server/src/cookies.rs` | `SESSION_COOKIE` | `"__Host-curvyo-session"` |
| `curvyo-sync-server/src/api.rs` | `BODY_MAX` | `1024` |
| `curvyo-sync-server/src/oidc_http.rs` | `CALL_TIMEOUT` | `Duration::from_secs(10)` |
| `curvyo-sync-server/src/oidc_http.rs` | `BODY_MAX` | `1024 * 1024` |
| `curvyo-sync-server/src/oidc_registry.rs` | `RETRY_AFTER` | `Duration::from_secs(10)` |
| `curvyo-sync-server/src/config_accounts.rs` | `PROVIDERS_MAX` | `16` |
| `curvyo-sync-server/src/config_accounts.rs` | `ADMINS_MAX` | `64` |
| `curvyo-sync-server/src/config_accounts.rs` | `ISSUER_MAX` | `512` |
| `curvyo-sync-server/src/config_accounts.rs` | `SECRET_MAX` | `4096` |
| `curvyo-sync-server/src/accounts_store.rs` | `ACCOUNTS_DIR` | `"accounts"` |
| `curvyo-sync-server/src/accounts_store.rs` | `ACCOUNTS_FILE` | `"accounts.json"` |
| `curvyo-sync-server/src/accounts_store.rs` | `SESSIONS_FILE` | `"sessions.json"` |
| `curvyo-sync-server/src/accounts_store.rs` | `AUDIT_FILE` | `"audit.log"` |
| `curvyo-sync-server/src/accounts_store.rs` | `DIR_MODE` | `0o700` |
| `curvyo-sync-server/src/accounts_store.rs` | `FILE_MODE` | `0o600` |
| `curvyo-sync-server/src/admin_text_accounts.rs` | `NAME_SHOWN` | `24` |
| `frontend/src/lib/account.ts` | `ME_TIMEOUT_MS` | `5000` |
| `frontend/src/lib/account.ts` | `SIGNED_IN_FLAG` | `"curvyo.cloud-signed-in"` |
| `frontend/src/lib/account.ts` | `ME_PATH` | `"/api/me"` |
| `frontend/src/lib/account.ts` | `START_PATH` | `"/api/oidc/start"` |
| `frontend/src/lib/account.ts` | `SIGN_OUT_PATH` | `"/api/signout"` |
| `frontend/src/lib/account.ts` | `SIGN_OUT_EVERYWHERE_PATH` | `"/api/signout-everywhere"` |
| `frontend/src/lib/account.ts` | `PROVIDER_FLAG` | `"curvyo.cloud-signed-in-provider"` |
| `frontend/src/lib/relayCredential.ts` | `TICKET_PATH` | `"/api/ticket"` |
| `frontend/src/lib/relayCredential.ts` | `ACCOUNT_PATH` | `"/api/account"` |
| `frontend/src/lib/relayCredential.ts` | `TICKET_BODY` | `"{}"` |
| `frontend/src/lib/relayCredential.ts` | `READY_MS` | `12_000` |
| `frontend/src/lib/relayCredentialState.ts` | `TICKET_TIMEOUT_MS` | `5000` |
| `frontend/src/lib/linkAccount.ts` | `LINK_ANSWER_MS` | `30_000` |
| `frontend/src/lib/linkAccount.ts` | `LINK_GUARD_MS` | `400` |
| `frontend/src/lib/cloudAccess.ts` | `ACCESS_RETRY_MS` | `600_000` |
| `frontend/src/lib/cloudAccess.ts` | `GRACE_ALERT_MS` | `7 * 24 * 3_600_000` |
| `curvyo-account-core/src/app_code.rs` | `APP_CODE_LIFETIME` | `Seconds(60)` |
| `curvyo-account-core/src/app_code.rs` | `APP_CODES_MAX` | `10_000` |
| `curvyo-account-core/src/app_signin.rs` | `LOOPBACK_PATH` | `"/curvyo-signin"` |
| `curvyo-account-core/src/app_signin.rs` | `PORT_MIN` | `1024` |
| `curvyo-account-core/src/app_signin.rs` | `WAIT_DIGITS_MAX` | `6` |
| `curvyo-storage-io/src/cloud_session.rs` | `ACCOUNT_PREFIX` | `"cloud-session:"` |
| `curvyo-storage-io/src/cloud_http.rs` | `REPLY_MAX` | `64 * 1024` |
| `curvyo-app/src/cloud_signin.rs` | `WAIT_LIMIT` | `Duration::from_secs(600)` |
| `curvyo-app/src/cloud_signin.rs` | `REDEEM_TIMEOUT` | `Duration::from_secs(10)` |
| `curvyo-app/src/cloud_signin.rs` | `WAIT_DEFAULT` | `60` |
| `curvyo-sync-server/src/accounts_sessions.rs` | `ID_DIGITS` | `16` |
| `curvyo-app/src/cloud_signin_listener.rs` | `HEAD_MAX` | `8 * 1024` |
| `curvyo-app/src/cloud_signin_listener.rs` | `READ_LIMIT` | `Duration::from_secs(5)` |
| `curvyo-app/src/cloud_signin_listener.rs` | `TICK` | `Duration::from_millis(25)` |
| `curvyo-app/src/cloud_signin_listener.rs` | `READ_TICK` | `Duration::from_millis(100)` |
| `curvyo-app/src/cloud_account.rs` | `ME_TIMEOUT` | `Duration::from_secs(5)` |
| `curvyo-app/src/cloud_account.rs` | `CALL_TIMEOUT` | `Duration::from_secs(10)` |
| `curvyo-document-core/src/workspace_list.rs` | `WORKSPACE_LIST_FORMAT_VERSION` | `1` |
| `curvyo-document-core/src/devices_list.rs` | `DEVICES_LIST_FORMAT_VERSION` | `1` |
| `curvyo-document-core/src/summary_export.rs` | `SUMMARY_EXPORT_WINDOW_MS` | `15_000` |
| `curvyo-document-core/src/devices_list_recent.rs` | `RECENT_KEPT` | `50` |
| `curvyo-document-core/src/devices_list_recent.rs` | `RECENT_REPEAT_MS` | `60_000` |
| `curvyo-editor-wasm/src/cloud_recent_glue.rs` | `RECENT_SHOWN` | `12` |
| `frontend/src/lib/snapshotFiles.ts` | `SNAPSHOT_RETRY_MS` | `60_000` |
| `frontend/src/lib/newWorkspaceFlow.ts` | `DELETE_TIMEOUT_MS` | `15_000` |
| `curvyo-connector-io/src/slots.rs` | `UNAUTHENTICATED_PER_ADDRESS` | `2` |
| `curvyo-connector-io/src/slots.rs` | `UNAUTHENTICATED_TOTAL` | `16` |
| `curvyo-connector-io/src/slots.rs` | `UNAUTHENTICATED_MS` | `10_000` |
| `curvyo-connector-io/src/slots.rs` | `MAX_CONNECTIONS` | `32` |
| `curvyo-connector-io/src/clients.rs` | `FORMAT` | `3` |
| `curvyo-connector-io/src/clients.rs` | `TOKEN_LIFETIME_DAYS` | `90` |
| `curvyo-connector-io/src/clients.rs` | `TOKEN_RENEW_AFTER_DAYS` | `45` |
| `curvyo-connector-core/src/log_chain.rs` | `CHAIN_HEADER` | `"#chain v1 id="` |
| `curvyo-connector-core/src/log_chain.rs` | `CHAIN_ID_BYTES` | `16` |
| `curvyo-connector-io/src/connector/common.rs` | `LOG_FAILURE_EVERY` | `Duration::from_secs(60)` |
| `curvyo-connector-io/src/connector/exit.rs` | `EXIT_STOP` | `Duration::from_secs(6)` |
| `curvyo-connector-core/src/machine/mod.rs` | `EXITS_AFTER_JOB` | `"The connector exits after this job"` |
| `curvyo-connector-core/src/machine/mod.rs` | `SEEN_JOBS` | `4_096` |
| `curvyo-sync-core/src/machine_member/mod.rs` | `CHANNELS_PENDING` | `4` |
| `curvyo-sync-core/src/machine_member/mod.rs` | `CHANNELS_MAX` | `8` |
| `curvyo-sync-core/src/machine_member/mod.rs` | `MEMBER_PING_MS` | `20_000` |
| `curvyo-sync-core/src/machine_member/mod.rs` | `MEMBER_DEAD_MS` | `50_000` |
| `curvyo-sync-core/src/machine_member/mod.rs` | `MEMBER_ADMISSION_MS` | `10_000` |
| `curvyo-connector-io/src/cloud/files.rs` | `LINK_FORMAT` | `1` |
| `curvyo-connector-io/src/cloud/link.rs` | `BACKOFF_FIRST` | `Duration::from_secs(1)` |
| `curvyo-connector-io/src/cloud/link.rs` | `BACKOFF_MAX` | `Duration::from_secs(60)` |
| `curvyo-connector-io/src/cloud/link.rs` | `REFUSED_RETRY` | `Duration::from_secs(60)` |
| `curvyo-connector-io/src/cloud/link.rs` | `STEADY` | `Duration::from_secs(60)` |
| `curvyo-connector-io/src/cloud/channels.rs` | `SESSION_BACKLOG` | `1_024` |
| `curvyo-connector-io/src/cloud/tls_client.rs` | `DIAL_TIMEOUT` | `Duration::from_secs(10)` |
| `curvyo-connector-io/src/cloud/enrol.rs` | `ENROL_WAIT` | `Duration::from_secs(30)` |
| `curvyo-connector-io/src/cloud/enrol.rs` | `CODE_WAIT` | `Duration::from_secs(5 * 60 + 15)` |
| `curvyo-connector-io/src/cloud/runtime.rs` | `LEAVE_WAIT` | `Duration::from_secs(10)` |
| `curvyo-sync-core/src/machine_record.rs` | `MAGIC` | `b"CMR\x01"` |
| `curvyo-sync-core/src/machine_record.rs` | `MACHINE_NAME_MAX` | `255` |
