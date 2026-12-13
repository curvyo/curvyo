# ADR k68q: Cloud accounts by OpenID Connect only: admins named in the config, server-side sessions, the `openidconnect` crate

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slice b, rewritten the same day
after the customer's answers (below). The accounts question is settled by Fragen kvpe B, d62p A
and 183b A and its library by Frage qe0w B, so it is no longer `needs-customer`. With [ADR zway](zway-accounts-and-end-to-end-keys.md) it is
the "new ADR" ADR 0004 §10 asks for before collaboration identity grows into accounts; on
acceptance it supersedes the line "No user accounts of ours" of ADR 0007 as far as OpenID Connect
logins on a self-hosted cloud go: no passwords, local users or password reset of ours, no payment,
subscription or entitlement, never asset-provider accounts (R-ASSET-004/005/008 unchanged).

## Customer answers 2026-12-08

- **Frage kvpe B: OpenID Connect only.** No local users, no passwords, no reset, no e-mail. Removed
  from the first draft: the password store, Argon2id, the common-password list, password lockout,
  the setup, invitation and reset codes, the "break glass" local admin.
- **Frage d62p A:** the instance admin chooses whether a login is required (default off).
- **Frage 183b A**, with the remark that Curvyo runs no public instance while the customer's
  company may later run a paid public one outside this project: no shortcut below relies on a
  trusted household; the file store's size bound (decision 1) is a capacity limit, not a trust
  assumption; nothing here bills.
- **Frage sw00 A:** a login never unlocks keys (ADR zway).
- **Frage qe0w B: the `openidconnect` crate, not a hand-written relying party.** The customer's
  reasoning: OpenID Connect being the only door is exactly why we do not build it ourselves; it is
  good that we know about RUSTSEC-2023-0071; he is fairly sure `rsa` will be fixed; we are far from
  a release and can wait it out. Recorded in decision 8 with the verified facts (the fix exists in
  `rsa` 0.10.0; `openidconnect` 4.1.0 does not use it yet), the `cargo deny` ignore, its re-check
  and the release rule.

## Context

The cloud needs sign-in for criteria 21 to 26, 28 to 43 and 110 to 112, with Keycloak, Authentik
or a company provider. With no local users, the provider is the only way in, so the relying party
code is the whole authentication of the cloud, and the first admin cannot come from a first-run
form. `ureq` 3 (native roots), `http` 1, `sha2`, `base64` and `serde_json` are locked.

### Options: the OpenID Connect code

**A. Hand-written relying party on locked crates** (`ring` for RS256 and ES256, ten numbered
checks over OpenID Connect Core §3.1, Discovery §4.3, RFC 6749, 7515, 7517, 7518, 7636, 8252,
9207; an estimated 700 lines and 900 lines of tests; no new crate). Rejected by the customer
(Frage qe0w B): with the provider as the only door, maintained, widely used claim validation is
worth more than a smaller tree, and our own code would carry the whole review burden.
**B. The `openidconnect` crate** (chosen). Cost: 33 new crates and three second majors (decision
8), a second RSA implementation under advisory RUSTSEC-2023-0071 with a `cargo deny` ignore until
`openidconnect` moves to `rsa` 0.10, and `chrono`. Its HTTP layer is our closure on `ureq` 3.
**C. Login delegated to the reverse proxy** (oauth2-proxy, forward-auth headers). Rejected: header
trust is fragile and the desktop flow (criterion 40) needs our own endpoints.

### Options: naming the admin(s) without a local account

**A. Issuer and subject in the config file** (chosen, primary form). `[[admin]] provider = "<id>",
subject = "<sub>"`. Exact, immutable at the provider (OIDC Core §2: `sub` is never reassigned within
an issuer), set by whoever controls the host. Cost: the operator must learn the subject, which
providers show as an opaque id; decision 3 gives him a host-side listing.
**B. A group claim in the config file** (chosen as the second form). `[[admin]] provider = "<id>",
group = "<value>"`: admin is whoever's ID token carries that value in the provider's configured
group claim. Fits organisations that manage roles at the provider; the provider's admins then
decide who is cloud admin, and a removal there takes effect at the next sign-in (bounded by
decision 3's admin window). Risk: a provider where users can edit their own group claim would make
everybody admin; the guide names the two documented providers' settings.
**C. E-mail address.** Rejected: mutable, reusable after deletion, often unverified (criterion 23).
**D. First sign-in or a setup code becomes admin.** Rejected by criterion 111: whoever is first on
the network, or sees the console or the code, wins.
**E. Promotion in the admin view or by the admin socket only.** Rejected as the root: the first
admin needs an account first, and a stolen admin session could make itself permanent. The admin
socket lists identities (decision 3) but grants nothing.

### Options: storage

**A. Plain files in `<data>/accounts/`, rewritten whole** (chosen). **B. SQLite.** Rejected: C code
in the cross build and a second format for a few hundred KB. **C. `redb`.** Rejected: a third-party
format with migrations.

### Options: provider-side revocation

**A. Sessions are the cloud's own; no provider token is kept** (chosen). **B. Keep the refresh token
and re-check daily.** Rejected: stores a provider credential (a backup then holds a key to the
provider account), more claims, and a provider outage would end sessions. **C. OpenID Connect
Back-Channel Logout 1.0.** Deferred: needs the provider to reach the cloud and a logout-token
verifier; recorded as the resolution of the debt entry of decision 6.

## Decision

1. **Store.** `<data>/accounts/accounts.json` (`format = 1`): instance settings (`login` =
   `"off"` | `"optional"` | `"required"`, default `"off"`; grace end, create on first login,
   quotas) and accounts; `sessions.json` (`format = 1`); both
   rewritten as temp file, `fsync`, rename, directory `fsync`; (2026-12-09) the **effective**
   login is the setting, forced to `"off"` while no `[[oidc]]` provider is configured or
   `public_url` is not `https://` (ADR 49wc decision 2), with the reason in the start output;
   `/.well-known/curvyo-cloud` and the admin view show the effective value; codec and golden files in
   `curvyo-account-core`. `audit.log`: one line per event (time, actor account id, event,
   subject id, client address of ADR 49wc decision 3), appended and synced; never a token, code,
   claim value or key (criterion 39). One task owns the store. Capacity bound 10,000 accounts
   **(Proposal)**; beyond it a new ADR on storage, not on trust.
2. **Providers are process settings** in the config file (ADR 1zr0 decision 4), because the admin
   naming of decision 3 depends on them and a client secret belongs in a file: `[[oidc]] id`
   (`[a-z0-9-]`, at most 32), `name` (shown on the button), `issuer` (https URL; `http` only when
   its host is a loopback address, for tests), `client_id`, `client_secret_file`, `scopes`
   (default `["openid"]`; the operator adds what his group claim needs), optional `email_domain`
   (sign-in only for a verified e-mail of that domain; adds `email` to the scopes), optional
   `group_claim` and `allow_group` (sign-in only with that value). The admin view shows them read
   only. A provider's discovery document is fetched when the server starts and when an admin
   turns login on; an unreachable provider is logged and does not stop the server (criterion 110).
3. **Admins.** The admin set is computed at each sign-in from the config file's `[[admin]]`
   entries (forms A and B above) and nothing else: the account store has no admin flag and the
   view cannot grant one. An identity named by subject gets its account on its first sign-in even
   when "create accounts on first login" is off. With login on and no `[[admin]]` entry, the
   server starts, logs "no admin named", and nobody is admin (criterion 111); the operator's tools
   are the admin socket (ADR 1zr0 decision 5). To learn a subject the operator runs
   `curvyo-sync-server admin identities`: the last 20 refused sign-ins of the last 24 hours with
   provider, subject and display name, kept in memory only, readable only through the socket.
   Admin functions need a session whose sign-in is less than 12 hours old **(Proposal)**; after
   that the view asks for a new sign-in, which recomputes the admin set (a removed group member
   loses admin within 12 hours; a subject removed from the config at the next restart, which
   drops the admin rights of every existing session).
4. **Accounts.** An account is created at the first sign-in of an identity that is named as an
   admin, or when "create accounts on first login" is on (default off) and the provider's filters
   pass, or when an admin presses "Allow" on a refused sign-in in the admin view (the same
   in-memory list as decision 3; this replaces invitation codes). Identity is the pair (issuer,
   subject) (criterion 23). Stored per account: a 16-byte random id, provider id, issuer, subject,
   display name (from `preferred_username`, else the subject, cut to 64 characters and to 255
   UTF-8 bytes at a character boundary, set once; it travels in the relay `Welcome`, ADR m3wr
   decision 3),
   created day, last sign-in day, quota, disabled flag, room links and backup links of ADR zway.
   No e-mail, group, profile, picture or provider token (criterion 38).
5. **Sessions.** 32 random bytes, base64url. Browser: cookie `__Host-curvyo-session` with
   `HttpOnly; Secure; SameSite=Strict; Path=/`. Desktop app (criterion 40): the system browser
   signs in through `/api/oidc/start?app=<loopback port>&challenge=<S256>`; after the callback the
   server redirects to `http://127.0.0.1:<port>/` with a one-time code (60 s) that the app's Rust
   host redeems with its verifier for a session of kind `app` (RFC 8252 §7.3); the host keeps the
   token in its credential store and sends it only in `Authorization: Bearer` to `/api/...`.
   Stored: SHA-256 of the token, account id, kind, admin-until time, created, last use rounded to
   the hour. Limits: idle 7 days, absolute 30 days (criterion 26). Sign out deletes one record,
   "Sign out everywhere" all; disable and delete delete all and tell the hub, which closes the
   account's relay connections within 1 s (criterion 21; ADR m3wr decision 7 keeps running jobs).
6. **The provider unreachable, logout and revocation.**
   - *Provider unreachable*: sessions and relay tickets keep working, because after the sign-in
     the cloud never calls the provider again (criterion 25). A new sign-in fails within 10 s per
     call with "<provider> cannot be reached"; when it is back, sign-in works without a restart.
     There is no local fallback; the operator can turn login off or disable an account with the
     admin socket at any time.
   - *Sign out* ends the cloud session only; the page says "you are still signed in at
     <provider>" **(Proposal)**: no RP-initiated logout, so no ID token is kept for it.
   - *Provider-side revocation*: the cloud does not notice a user disabled, a password reset or a
     group removed at the provider until that user's cloud session ends (idle 7 days, absolute 30
     days); admin rights follow within 12 hours (decision 3); new sign-ins are refused at once by
     the provider. The cloud admin's disable is immediate. Recorded as debt ("A sign-out or group
     change at the OpenID provider reaches the cloud only when the session ends").
7. **Cross-site request forgery.** `SameSite=Strict`, and every state-changing `/api` request must
   carry `Content-Type: application/json` and either an `Origin` equal to the origin of
   `public_url` (ADR 49wc decision 2) or a bearer token. No form posts, no CSRF token.
8. **The relying party** (criteria 22 to 25): the `openidconnect` crate (Frage qe0w B, answered
   2026-12-08), only in `curvyo-sync-server`, module `oidc`.
   - *Crate and features:* `openidconnect = { version = "4.1", default-features = false }`: no
     `reqwest`, no `rustls-tls`, no `curl`, no `ureq` feature (that one is `ureq` 2). HTTP goes
     through a closure `Fn(http::Request<Vec<u8>>) -> Result<http::Response<Vec<u8>>, E>` on our
     locked `ureq` 3 agent (native roots, 10 s overall per call, answers capped at 1 MiB, redirects
     off so no provider answer can make the server fetch another URL); `oauth2` 5 implements
     `SyncHttpClient` for such closures (`oauth2-5.0.0/src/endpoint.rs`, `impl<E, T>
     SyncHttpClient for T`), so no HTTP crate is added. Calls run on `spawn_blocking`.
   - *Where it lives:* never in `curvyo-account-core`. The crate pulls `getrandom` 0.2 and 0.4,
     `rand` 0.8 and `chrono`, which a `*-core` crate that builds for `wasm32-unknown-unknown` with
     `getrandom` banned must not have (ADR 1zr0 decision 1). `curvyo-account-core` keeps the pure
     rules (below) and does not depend on it; the split of ADR 1zr0 is adjusted accordingly.
   - *Dependency delta* against our `Cargo.lock` (this feature set, resolved 2026-12-08 for
     `x86_64-unknown-linux-gnu`: 163 crates, 127 already locked in a compatible version). New crates:
     `openidconnect` 4.1.0 (MIT), `oauth2` 5.0.0 (MIT OR Apache-2.0), `rsa` 0.9.10 (MIT OR
     Apache-2.0), `num-bigint-dig` 0.8.6 (MIT/Apache-2.0), `pkcs1` 0.7.5, `pkcs8` 0.10.2 and 0.11.0,
     `spki` 0.7.3 and 0.8.1, `der` 0.7.10 and 0.8.3, `pem-rfc7468` 0.7.0 and 1.0.0, `p256` 0.14.0,
     `p384` 0.14.0, `ecdsa` 0.17.0, `elliptic-curve` 0.14.3, `primefield` 0.14.0, `primeorder`
     0.14.0, `sec1` 0.8.1, `rfc6979` 0.6.0, `wnaf` 0.14.1, `crypto-bigint` 0.7.12, `base16ct` 1.0.0,
     `serdect` 0.4.3, `utf_types` 1.0.0 (each Apache-2.0 OR MIT), `ff` 0.14.0, `group` 0.14.0,
     `serde_plain` 1.0.2 (each MIT/Apache-2.0), `cpubits` 0.1.1, `serde_path_to_error` 0.1.20 (each
     MIT OR Apache-2.0), `serde-value` 0.7.0 and `ordered-float` 2.10.1 (each MIT): 33 crates. Second
     major versions of locked crates: `const-oid` 0.9.6, `itertools` 0.14.0, `signature` 2.2.0 (each
     Apache-2.0 OR MIT or MIT OR Apache-2.0). Already locked and newly reached: `chrono`
     (`deny.toml` already ignores RUSTSEC-2026-0543, unmaintained), `getrandom` 0.2 and 0.4,
     `rand` 0.8, `hmac` 0.12, `serde_with`, `url`, `http` 1. All licences pass `deny.toml`; the
     implementer re-resolves at build time and the PR lists the final set (criterion 107).
   - *Algorithms:* the ID token verifier gets `set_allowed_algs([RsaSsaPkcs1V15Sha256,
     EcdsaP256Sha256])`: RS256 and ES256 only; `none`, HS256/384/512 (so the client secret is never
     a verification key), RS384/512, PS256/384/512, ES384, ES512 and EdDSA are refused. Before a
     key set reaches the verifier, `oidc` drops RSA keys with a modulus below 2,048 bits and EC keys
     not on P-256.
   - *What the crate does:* discovery with the issuer check (OpenID Connect Discovery 1.0 §4.3,
     `openidconnect-4.1.0/src/discovery/mod.rs`), the token request with `client_secret_basic` (or
     `client_secret_post` when it is the only method announced) and the code verifier, JWS parsing,
     the `alg` allow-list, the signature with the key chosen by `kid`, `iss`, `aud` (other audiences
     refused), `azp` when there are several audiences or one is present, `exp` against our clock
     (`set_time_fn`), `nonce` through our verifier closure.
   - *What stays ours* (pure part in `curvyo-account-core`, I/O in `oidc`, tests for each):
     1. `state`, `nonce` and the PKCE verifier: 32 bytes each from `getrandom` in the server,
        passed in as `CsrfToken::new`, `Nonce::new`, `PkceCodeVerifier::new` (the crate's own
        `new_random` helpers are not used, so one entropy source serves the whole server); the
        challenge is `S256` only;
     2. the transaction: in memory (`{verifier, nonce, provider, return}`), 10 minutes, single use,
        at most 10,000 at once, named by a 32-byte id in the cookie `__Host-curvyo-oidc`
        (`HttpOnly; Secure; SameSite=Lax; Path=/`; `Lax` because the callback is a cross-site
        top-level navigation from the provider);
     3. the redirect URI, exactly `<public_url>/api/oidc/callback` (ADR 49wc decision 2), never
        derived from a request header;
     4. the callback: transaction cookie present, record unused, `state` equal in constant time,
        `iss` equal to the issuer when the provider announces RFC 9207, an `error` parameter ends
        the transaction;
     5. `iat` not later than now plus 60 s and not earlier than now minus 10 minutes
        (`set_issue_time_verifier_fn`); `sub` 1 to 255 characters;
     6. the fresh sign-in for an account deletion (criterion 36): the request carries
        `prompt=login` and `max_age=0`, and `auth_time` must be within 300 s of now
        (`set_auth_time_verifier_fn`);
     7. JWKS caching: fetched at start and on an unknown `kid`, at most once per 5 minutes;
     8. claims mapping: identity (issuer, subject), display name, the `email_domain` filter only on
        `email_verified: true`, `allow_group` and admin groups on the configured claim (decisions 3
        and 4);
     9. sessions, tickets, throttling and the audit log (decisions 5, 9, 10).
     No userinfo call, no access or refresh token kept, `at_hash` not checked (the access token is
     never used). Each check of the crate and each of ours is a test case against a local test
     provider, named after the OpenID Foundation's RP certification test where one exists
     (`rp-id_token-sig-none`, `rp-id_token-bad-sig-rs256`, `rp-id_token-bad-sig-es256`,
     `rp-id_token-kid-absent-*`, `rp-id_token-issuer-mismatch`, `rp-id_token-aud`,
     `rp-id_token-iat`, `rp-id_token-sub`, `rp-nonce-invalid`), and the slice b build runs the
     OpenID Foundation's conformance suite (open source, self-hosted) Basic RP plan once before its
     PR.
   - *RUSTSEC-2023-0071, verified facts* (2026-12-08): "Marvin Attack: potential key recovery
     through timing sidechannels" (CVE-2023-49092), crate `rsa`. A non-constant-time
     implementation leaks timing information about the **private** key during private-key
     operations (PKCS#1 v1.5 decryption and signing); an attacker who times many of them may
     recover the key. Signature verification uses only the public key and handles no secret, so a
     relying party that only verifies RS256 ID tokens, as this server does, holds no RSA private
     key and has nothing for the attack to recover. Patched in `rsa` `>= 0.10.0` (advisory
     database, local copy fetched 2026-11-29 and the current file in `rustsec/advisory-db`, both
     read 2026-12-08); `rsa` 0.10.0 is on crates.io since 2026-11-08 (sparse index, read
     2026-12-08). The fix exists; what we wait for is an `openidconnect` release that depends on
     it: 4.1.0 requires `rsa ^0.9.2` and resolves to 0.9.10.
   - *The `cargo deny` ignore* (`deny.toml`, `[advisories] ignore`, added in the slice b PR):
     ```toml
     # rsa 0.9 via openidconnect 4.1 (ADR k68q decision 8). Marvin timing attack on RSA
     # private-key operations; curvyo-sync-server only verifies RS256 ID-token signatures with
     # the provider's public key and holds no RSA private key. Fixed in rsa 0.10.0 (2026-11-08);
     # remove this line when openidconnect resolves to rsa >= 0.10.0. Release-blocking: no Curvyo
     # release ships while this ignore is present unless the customer decides otherwise.
     "RUSTSEC-2023-0071",
     ```
     Re-check: at every Renovate update of `openidconnect` or `rsa` and before every release
     (`cargo tree -i rsa` names the version). The release rule is a **(Proposal)**. Tracked in
     `docs/technical-debt.md` "`openidconnect` pulls `rsa` 0.9 under a `cargo deny` ignore".
9. **Throttling** (criterion 27 as replaced). Per client address (ADR 49wc decision 3): 30
   sign-in starts per minute; after 50 failed or replayed callbacks within a minute each further
   callback first waits 2^(n−50) s, at most 15 minutes, with a named reason. In memory; a restart
   forgets it (logged). Failures go to the audit log without any token or code.
10. **Relay tickets.** `POST /api/ticket` (cookie or bearer) answers a 32-byte ticket, single use,
    60 s, bound to the account, held in memory as SHA-256. A relay connection presents it in its
    first frame (`Ticket`, ADR zway decision 1). Tickets are issued only through `public_url`
    (https), so none travels on a plain LAN link (ADR 49wc decision 5).
11. **A cloud with login off** (criterion 112): no provider needed; account routes answer 404,
    `/.well-known/curvyo-cloud` says `login: "off"`, the admin socket works, slice a and `0096`
    behave as today. `"optional"` (providers configured, login not required): sign-in is offered
    for linking (ADR zway decision 2) and nothing requires it. `"required"`: ADR zway decision 3.
    The three words are the one vocabulary of ADR 1zr0 decision 2, this ADR and the admin socket's
    `settings` (2026-12-09).

## Consequences

- No password or password hash exists anywhere; the provider is the only authentication and the
  config file the only source of admin rights, both under the operator's control.
- 33 new crates and three second majors in `Cargo.lock`, all in `curvyo-sync-server`'s tree; one
  advisory ignore that blocks a release until removed (decision 8, Proposal).
- Provider-side changes are seen late (decision 6); the cloud admin's disable is immediate.
- Our part of the relying party (decision 8, nine items) and the session handling join ADR 0008's
  focused review with ADR 0070's Noise; the crate's part is covered by its tests and ours.
- The operator is the data controller of account names, sign-in days and the audit log's
  addresses; the guide says so.

## Note 2026-12-13 (`yccg-cloud` PR a4, architect pre-build pass)

- Decision 1: `accounts.json` exists from PR a4 (data format 2, ADR rz9m note 2026-12-13), holding
  the instance settings only, created at the first settings change (absent: the defaults). Its
  exact text, written by `curvyo-account-core` (pretty JSON, two-space indent, a final newline;
  golden `curvyo-account-core/tests/fixtures/accounts_v1_settings.json`):

  ```json
  {
    "format": 1,
    "settings": {
      "room_quota": 2000000000,
      "total_quota": null
    },
    "accounts": []
  }
  ```

  Bytes as integers; `total_quota` `null` is unset; the room quota is always set (default
  `ROOM_QUOTA_DEFAULT` = 2,000,000,000, the specification's "2 GB" in the decimal units of ux-notes
  7.1), and a set quota is at least 1,000,000 bytes **(Proposal)**. The a4 reader refuses an unknown
  key and a non-empty `accounts` list as damaged. Slice b adds the account records to `accounts` and
  the settings `login`, grace end, create on first login and the per-account quota, each read with
  its default when absent, so an a4 file reads unchanged and `format` stays 1 (a slice-b file never
  reaches an a4 binary: data format 3).
