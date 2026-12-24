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

## Note 2026-12-14 (`yccg-cloud` PR b1, architect pre-build pass)

- Decision 1, the files of data format 3 (ADR rz9m note 2026-12-14). `accounts/` mode `0700`; the three
  files mode `0600`, each created at its first write. `accounts.json` keeps `format` 1 and gains the
  settings `login` (`"off"` | `"optional"`, default `"off"`; `"required"` comes with PR b2 and the b1
  reader refuses it as damaged, so a b1 binary never runs a required cloud weaker) and
  `create_on_first_login` (default `false`), and the account records. Written by hand, fixed key order,
  every string through `serde_json::to_string`, accounts sorted by id; an a4 file (no `login`, no
  `create_on_first_login`) reads with the defaults. Golden `accounts_v1_two_accounts.json`:

  ```json
  {
    "format": 1,
    "settings": {
      "room_quota": 2000000000,
      "total_quota": null,
      "login": "optional",
      "create_on_first_login": false
    },
    "accounts": [
      {
        "id": "00112233445566778899aabbccddeeff",
        "provider": "keycloak",
        "issuer": "https://id.example.org/realms/main",
        "subject": "f81d4fae-7dec-11d0-a765-00a0c91e6bf6",
        "display_name": "marc",
        "created": "2026-12-14",
        "last_sign_in": "2026-12-14"
      },
      {
        "id": "ffeeddccbbaa99887766554433221100",
        "provider": "authentik",
        "issuer": "https://auth.example.org/application/o/curvyo/",
        "subject": "a81f00c4e5d2",
        "display_name": "ben",
        "created": "2026-12-14",
        "last_sign_in": "2026-12-14"
      }
    ]
  }
  ```

  The per-account quota, the disabled flag (b2), room links (b2) and backup links (b4) join later, each
  read with its default when absent; between b1 and b4 no release is cut (the release block of decision
  8), so data format 3 is fixed at the release that first ships it. `sessions.json` (golden
  `sessions_v1_two.json`; empty: `{"format": 1, "sessions": []}` pretty-printed the same way):

  ```json
  {
    "format": 1,
    "sessions": [
      {
        "hash": "<64 lower-case hex: SHA-256 of the 32 token bytes>",
        "account": "00112233445566778899aabbccddeeff",
        "kind": "browser",
        "created": 1765699200,
        "last_use": 1765699200,
        "admin_until": 1765742400
      }
    ]
  }
  ```

  Times are Unix seconds (UTC); `last_use` is rounded down to the hour, so the file is rewritten at
  most once an hour per active session; `admin_until` is `null` without admin rights; sorted by
  `hash`; at most 100 live sessions per account (the oldest goes, **Proposal**); ended sessions are
  dropped at load and at every write. `kind` is only `browser` until b3 adds `app`.
- Decision 1, `audit.log`: one UTF-8 line per event, `\n`-ended, `<YYYY-MM-DDTHH:MM:SSZ> event=<word>`
  followed by that event's keys only, in the order `account=<32 hex>`, `provider=<id>`,
  `source=<client address of ADR 49wc decision 3>`, `reason=<word>`, `ref=<reference>`, `key=<setting>`.
  b1 events: `signin`, `account-created` (account, provider, source); `signin-refused` (provider,
  source, reason `no-account` | `email-domain` | `group` | `full`, ref); `signin-failed` (provider or
  `-`, source, reason `no-transaction` | `state` | `issuer` | `provider-error` | `token` | `id-token` |
  `store`); `signin-throttled` (source, reason `starts` | `callbacks`, once per block); `signout`,
  `signout-everywhere` (account, source); `settings-set` (key; the admin socket, no account or source).
  Every value is hex, an address, a configured id or a fixed word, so nothing is escaped and no claim
  value, subject, token, code, state or nonce can appear (criterion 39). Each append opens the file
  (`O_APPEND | O_CREAT`, `0600`), writes the line in one call, `sync_data`, closes (a renamed file
  is never written again, so the operator rotates by rename); a tail without `\n` gets one first.
  The line is appended **before** the change it records; a failed append changes nothing.
- Decision 1, ownership: one task owns settings, accounts, sessions, transactions, throttle and the
  refused list (`curvyo-sync-server/src/accounts_task.rs`); the hub keeps the quotas only and gets
  them from that task after the file is written.
- Decision 3, admin rights, exactly: a sign-in that the `[[admin]]` names match stores `admin_until =
  now + 12 h`; a session holds admin rights only while `now < admin_until` **and** `admin_until − 12 h`
  is not before the process's start, so every restart drops the admin rights of existing sessions (the
  file is read only at start). Both forms create the account at the first sign-in, also with
  `create_on_first_login` off (**Proposal** for the group form).
- Decision 3, the refused list: entries `{time, provider, reference, reason, display name, subject}`,
  at most 20 of the last 24 hours, memory only. The reference: 4 characters of
  `0123456789ABCDEFGHJKMNPQRSTVWXYZ` from 20 bits of the server's `getrandom`, redrawn on a clash with
  a listed one, never derived from a claim; the person sees it, the operator finds it in `admin
  identities`, b2's "Allow" names it (case-insensitive).
- Decision 4: 10,000 accounts is enforced: one more is refused with reason `full`. Display name: control
  and bidirectional formatting characters dropped, then cut to 64 characters and 255 UTF-8 bytes; empty
  → the subject, cut the same way. `sub` with a control character is refused like a missing one.
- Decision 5, routes of PR b1 (browser only; `/api/oidc/start?app=` and the bearer are b3):
  `POST /api/oidc/start` (`{"provider":"<id>"}`; 200 `{"location":"<authorization URL>"}` and the
  transaction cookie, 429 `{"outcome":"throttled","wait":<s>}` with `Retry-After`, 503
  `{"outcome":"unreachable"}`); `GET /api/oidc/callback`; `GET /api/me` (always 200:
  `{"signed_in":false,"providers":[{"id":..,"name":..}]}` or `{"signed_in":true,"display_name":..,
  "provider_id":..,"provider":..,"admin":bool}`); `POST /api/signout`; `POST
  /api/signout-everywhere` (200 `{"ok":true}` and the cleared cookie, also without a session). Every
  `/api` answer is JSON with `Cache-Control: no-store`; with the effective login off every `/api` path
  and method, and with it on an unknown path or method, answers the same 404
  `{"error":"not-found"}`. Cookies, exactly: `__Host-curvyo-oidc=<43>; Path=/; Max-Age=600; Secure;
  HttpOnly; SameSite=Lax` and `__Host-curvyo-session=<43>; Path=/; Max-Age=2592000; Secure; HttpOnly;
  SameSite=Strict`; cleared by an empty value with `Max-Age=0` and the same attributes. The session
  token is 32 `getrandom` bytes, base64url without padding; only its SHA-256 (of the 32 bytes) is
  stored.
- Decision 6, the end of a sign-in (ux-notes 14.10 item 2): the callback answers `303 See Other` to
  `<public_url>/#signin=<outcome>&provider=<id>` plus `&ref=<reference>` (refused) or `&wait=<s>`
  (throttled), outcome `ok` | `refused` | `unreachable` | `throttled` | `incomplete`, and clears the
  transaction cookie. The fragment never reaches a server or proxy and holds no token, code, state,
  claim or name. It replaces "a same-origin page that navigates" (security document §7 step 5): the
  `Strict` cookie is not sent on the redirected navigation itself, but the page's same-origin
  `/api/me` carries it. The transaction's `return` is dropped (always `/` in b1).
- Decision 7: the start is a `POST` under the CSRF rule. `Origin` is compared byte for byte with the
  origin of `public_url` (lower-case scheme and host, the port only when not the default). Failure: 403
  `{"error":"forbidden"}`. The bearer alternative comes with app sessions (b3).
- Decision 8, transport (ADR 7xv5): every request of the HTTP closure (discovery, JWKS, token) and the
  discovery document's `authorization_endpoint` must be `https`, or `http` to a loopback host only when
  the configured issuer itself is a loopback `http` issuer; otherwise the provider is not usable and
  the start line says why. Agent: `ureq` 3 on `rustls` with the `ring` provider and the OS roots,
  10 s overall per call, no redirect, no proxy, answers read up to 1 MiB. The claims' group value is
  read through an `AdditionalClaims` type, RFC 9207 support through an `AdditionalProviderMetadata`
  type with `authorization_response_iss_parameter_supported`; weak keys are dropped by inspecting each
  key's JSON (`kty`, `n`, `crv`), because the crate has no getters; everything that verifies stays the
  crate's. A callback's `iss` parameter, when present, must equal the issuer; when the provider
  announces RFC 9207 it must be present. Item 6 (`auth_time`) is built in PR b2 with its only caller
  (deletion, criterion 36).
- Decision 8, dependency: re-resolved offline on 2026-12-14 for `x86_64-unknown-linux-gnu`: 32 new
  crates (the list above without `serdect`, no longer reached) and the same three second majors; the
  local advisory database of 2026-12-11 reports only RUSTSEC-2023-0071 among them. The server's new
  direct edges are `openidconnect`, `ureq`, `rustls`, `rustls-native-certs` and `chrono` (the
  `set_time_fn` type), all locked except `openidconnect` (the architect's review of 2026-12-14 found
  `base64` and `sha2` unused in the server's code: `base64` is a dev-dependency of its test provider,
  `sha2` is not an edge of the server).
- Decision 9, throttling exactly: starts, at most 30 in any 60 s per client source (`source_bytes`);
  callbacks, the failures of the last 60 s; the 50th in the window, and each failure after it, raises
  `strikes` and blocks the source for `min(2^strikes, 900)` s (so the 51st callback is the first one
  refused; the first wording of this decision let the 51st failure itself through, the tester's
  finding F2 of 2026-12-13, fixed 2026-12-14); a callback while blocked is refused with
  the wait, not counted; `strikes` resets after 1,800 s without a failure. Counted: no or a used or
  expired transaction, a wrong `state` or `iss`, an `error` parameter, a token endpoint 4xx, a failed ID
  token check. Not counted: provider unreachable or 5xx, a policy refusal, a store failure. At most
  65,536 sources, the least recent dropped.
- Decision 11: the `login` switch of PR b1 is the admin socket's `settings-set` with key `login`
  (`off` | `optional`): turning it on is refused `no-provider` without an `[[oidc]]` entry ("configure
  an OpenID provider first", criterion 110) and `no-https` without an https `public_url`; otherwise
  every provider not yet read is discovered once before the answer, which names those that cannot be
  reached. `create_on_first_login` is the key of the same name (`true` | `false`).
- Decision 2, the config tables exactly (file only, no `CURVYO_SYNC_` variable; every error exits with
  code 2 and names the key and provider id, never the secret): `[[oidc]]` at most 16, keys `id`
  (`[a-z0-9-]`, 1 to 32, unique), `name` (1 to 64 characters, no control character), `issuer` (`https`,
  or `http` when `is_loopback_host` accepts its host; no query or fragment; at most 512 bytes; kept as
  written and compared exactly), `client_id` (1 to 255 printable ASCII), `client_secret_file` (read at
  start; one trailing `\n` or `\r\n` removed; 1 to 4,096 bytes; held as a type whose `Debug` prints
  `[secret]`), `scopes` (RFC 6749 scope tokens; `openid` put first when missing; `email` added with
  `email_domain`), `email_domain` (ASCII, compared without case with the part after the last `@` of a
  verified e-mail), `group_claim` (a top-level claim, a string or an array of strings), `allow_group`
  (needs `group_claim`); unknown keys refused. `[[admin]]` at most 64, keys `provider` (an `[[oidc]]`
  id) and exactly one of `subject` (1 to 255 characters, no control character) or `group` (needs that
  provider's `group_claim`).
  - Amendment 2026-12-23 (`yccg-cloud` stage e1 leftovers, **(Proposal)** of the lead; criterion 100
    wins over "file only"): every key of the n-th entry is also the variable
    `CURVYO_SYNC_OIDC_<n>_<KEY>` (n 1 to 16) or `CURVYO_SYNC_ADMIN_<n>_<KEY>` (n 1 to 64), `scopes`
    comma-separated; when the environment names any entry of a table, its entries replace the
    file's list of that table as a whole; the client secret stays a file path in both forms; the
    checks and messages are the same (`curvyo-sync-server/src/config_accounts.rs`
    `RawTables::with_env`). Still no flag. Architect's condition (review of 2026-12-24): a variable
    that begins `CURVYO_SYNC_OIDC_` or `CURVYO_SYNC_ADMIN_` with an unknown key or a number out of
    range (or with a leading zero) stops the start like an unknown file key ("unknown setting
    `<name>`", exit 2; `check_trust_root_variables`), so a typo never drops a provider or an
    admin without a word.
- Note 2026-12-14, review fixes of b1 (architect's review and tester's findings): a sign-in start reads the
  provider's discovery document and key set again (one read at a time per provider, shared by the
  starts that arrive meanwhile) so that a provider that is down is answered `unreachable` at once
  (criterion 25, finding F1); the read runs in a task of its own so that a dropped request cannot leave
  the provider stuck (review R1); the new read keeps the time of the last unknown-`kid` fetch, so the
  5-minute rule of decision 8 item 7 holds. At load the accounts task ends every admin right and drops
  the sessions of accounts whose provider is no longer configured (criterion 111, finding F3: the
  stored time alone could not tell a restart within the second of the sign-in).
- Note 2026-12-14, the OpenID Foundation Basic RP plan: decision 8 had b1 run it once. It was not run in
  b1: the suite needs a callback address reachable from it over public https, which the build machine
  does not have. It moves to the first slice-b PR that is built where such an address exists. G-SEC b1
  is otherwise done by the architect's review of this date (the nine items of decision 8 and the rest,
  `specs/yccg-cloud/plan.md`).

## Note 2026-12-14 (`yccg-cloud` PR b2, architect pre-build pass)

- Decision 10, tickets exactly. `POST /api/ticket`: effective login `optional` or `required`, the CSRF rule of
  decision 7, body exactly `{}`; cookie session only (the bearer is b3's). The accounts task vouches for the
  session (live, account `enabled`, `last_use` touched by its hourly step) and returns the account id; the handler
  draws 32 bytes from `getrandom`, hands SHA-256 of the 32 raw bytes and the account to the hub
  (`ToHub::Ticket`, awaited) and answers 200 `{"ticket":"<43 base64url>","account":"<32 hex>","expires_in":60}`,
  401 `{"error":"signed-out"}` or 503 `{"error":"busy"}` with `Retry-After: 1`. The table is
  `curvyo-account-core/src/ticket.rs` held by the hub: `TICKET_LIFETIME = Seconds(60)`, `TICKETS_MAX = 65_536`,
  `TICKETS_PER_ACCOUNT_MAX = 64` (the account's oldest goes), expired entries dropped at each issue, removed at
  the first lookup whatever follows, tickets of accounts no longer enabled dropped at every gate change; memory
  only. Bound to the account, not to a room, an address or the session. No audit line per ticket. A stolen ticket
  gives one relay connection as that account if used first within 60 s (a genesis charged to it, a backup write, a
  `Link` of a room where the thief's own identity is admin); never a room's content, an `/api` call or a session.
- Decision 10, note 2026-12-14 after Frage n3zg answered A: a ticket is no longer what every connection on a
  required cloud needs. A connection that names its device group (`DeviceGroup{room}`) and is a current member of
  that linked group acts for the group's account without one (ADR zway note "Frage n3zg answered A"). A ticket is
  needed only for `Link` (every mode); on a required cloud, for a connection without such a group, for a genesis
  (also during the grace) and every room connection after the grace; and for a backup write after the grace. A
  ticket wins over a named group. The browser fetches a ticket before each socket while it holds a session; a 401
  does not by itself show "Sign in again": the browser connects naming its group, and only a relay refusal
  `login-required` of a browser that had a session shows it (criterion 42).
- Decision 1, `accounts.json` of PR b2 (`format` 1; data format 3 unchanged: never released; absent keys read with
  their defaults; the encoder writes every key in this order; golden `accounts_v1_b2.json`, the b1 goldens stay
  read fixtures): settings `room_quota`, `total_quota`, `login` (`"off"` | `"optional"` | `"required"`),
  `grace_days` (0 to 365, default 30), `grace_end` (Unix seconds or `null`), `create_on_first_login`; account
  `id`, `provider`, `issuer`, `subject`, `display_name`, `created`, `last_sign_in`, `quota` (bytes, at least
  1,000,000, or `null`), `status` (`"enabled"` | `"disabled"` | `"deleting"`). Switching to `required` sets
  `grace_end` to now when `grace_days` is 0, else to the first 00:00:00 UTC at or after now plus `grace_days` ×
  86,400 s; leaving `required` sets `null`; `grace_end` can be set to a day (today or later, 00:00:00 UTC) only
  while `required`.
- Decision 1, `accounts/links.json` (new, mode `0600`, written by the hub through the same temp, fsync, rename and
  directory fsync helper, created at the first link; codec and golden `links_v1_two.json` in
  `curvyo-account-core/src/links_file.rs`): `{"format": 1, "links": [{"room": "<32 hex>", "account": "<32 hex>",
  "kind": "group" | "room"}]}`, pretty-printed as the other files, sorted by room, at most one `group` per account;
  at load, links of tombstoned or absent rooms are dropped and the file rewritten. Holds only room ids, account
  ids and the group flag (criterion 30's "account to room ids").
- Decision 1, audit of PR b2. New keys after b1's, in this order: `room=<32 hex>`, `kind=group|room`,
  `by=<32 hex>|operator`. Events: `room-linked` (account, room, kind; appended by the hub before `links.json` is
  written), `account-disabled`, `account-enabled`, `account-quota`, `account-deleted` (account, by),
  `account-allowed` (account, provider, ref, by), `account-delete-refused` (account, provider, source, reason
  `not-fresh` | `other-account`), `signin-refused` reason `disabled`, `settings-set` keys `grace_days`,
  `grace_end`. Appends of the accounts task and the hub are serialised by one mutex in `accounts_store.rs`.
- Decisions 3 and 7, routes of PR b2 (JSON, `no-store`, the 404 of b1 with login off; POST under decision 7, body
  at most 1 KiB, unknown keys 400). `GET /api/me` answers `"admin": "active" | "renew" | "none"` instead of the
  boolean (`renew`: the sign-in was named admin and the 12-hour window or a restart ended it; the load at start
  therefore sets `admin_until` to the start time instead of `null`); `GET /api/account` →
  `{"rooms":n,"bytes":n,"linked_group":"<32 hex>"|null}` (401 signed out); `POST /api/oidc/start` takes an
  optional `"return":"admin"`, which ends the 303's fragment with `&view=admin`. `/api/admin/*` answers the same
  404 as an unknown path to every session without admin rights at that request (criterion 37): `GET
  /api/admin/overview` (settings, effective login, `rooms{total, unlinked, unlinked_bytes}`, providers read only
  with `id`, `name`, `issuer`, `email_domain`, `allow_group`, the `[[admin]]` entries), `GET /api/admin/accounts`
  (rows: `account`, `name`, `provider`, `created`, `last_sign_in`, `rooms`, `bytes`, `quota`, `status`,
  `sessions`), `GET /api/admin/rooms?account=<32 hex>` (the disable warning of criterion 34: per linked room `room`
  as its first 8 hex digits, `bytes`, `last_write` day, `members`, `online`, `also_used_by` names,
  `members_without_account`), `GET /api/admin/identities`, `POST /api/admin/settings` (`login` only `optional` or
  `required`: `off` is the operator's command, so the view cannot lock its own user out), `POST
  /api/admin/account` (`action` `disable`, `enable`, `quota`, `delete` with `name` byte-equal to the display name),
  `POST /api/admin/allow` (`{"ref"}`, case-insensitive; only a `no-account` entry; creates the account from the
  entry and removes it). Counts are rooms: the server cannot tell a device group's room from a workspace's. The
  admin view is the fragment `/#admin` of the one web app (no new server path, CSP unchanged).
- Decision 4, admin socket of PR b2: `account-disable`, `account-enable`, `account-delete`, `account-quota`
  (`{"command":..,"account":"<32 hex>"[,"quota":n|null]}`), `allow` (`{"command":"allow","ref":"<REF>"}`);
  `settings-set` key `login` accepts `required`, new keys `grace_days`, `grace_end`; `accounts` rows gain `rooms`,
  `bytes`, `quota`, `status`; `rooms` rows gain `account` and `group`; `settings` gains `grace_days`,
  `grace_end` and the room counts.
- Decision 5, disable, enable, delete exactly. Disable: audit, `accounts.json` (`disabled`), `sessions.json`
  without the account's sessions, then the gate change to the hub (awaited), which closes the account's ticketed
  connections, its rooms' connections and its device group's identities' connections within 1 s. Enable: audit,
  write, gate. Delete (admin, the person, or the operator): (1) audit `account-deleted`; (2) `status` `deleting`
  and the sessions removed; (3) the gate without the account; (4) the hub deletes every linked room in the order of
  ADR 17n3 note 2026-12-13 (each tombstone is that room's commit point) and writes `links.json` once; (5) with no
  room failed, `accounts.json` without the account. A crash after (2), (3) or (4) leaves `deleting`, which the
  start finishes once the hub runs (start line `account <32 hex>: deletion finished`); a failed room leaves the
  account `deleting` and listed, and Delete retries. The start's gate never counts a `deleting` account. A session
  that ends by sign out or expiry closes no relay connection (criterion 42).
- Decision 8 item 6, built in PR b2 with its caller. `POST /api/account/delete` (`{"name":"<typed display name>"}`,
  a session) answers the authorization URL like a start, with `prompt=login` and `max_age=0` set through the
  crate's request builder; the transaction carries `Delete{account}`. The callback runs every b1 check, then
  requires `auth_time` with `now − 300 s ≤ auth_time ≤ now + 60 s` (`AUTH_TIME_MAX_AGE = Seconds(300)`,
  `IAT_FUTURE`; `callback::auth_time_ok` given to the crate's `set_auth_time_verifier_fn`) and the identity (issuer,
  subject) of the transaction's account, then deletes as above. 303 to
  `<public_url>/#delete=<outcome>&provider=<id>`, outcome `deleted` | `other-account` | `not-fresh` |
  `unreachable` | `incomplete` | `failed` | `throttled`; `deleted` also clears the session cookie. `not-fresh` and
  `other-account` are policy refusals: audited, not counted by the throttle.
- Decision 1, ownership: the accounts inbox is bounded (`ACCOUNTS_INBOX = 1_024`, `accounts_task.rs`): HTTP
  handlers `try_send` and answer 503 `{"error":"busy"}` (the callback `#signin=incomplete`) when it is full; the
  admin socket waits. The hub never waits on the accounts task. This closes the debt entry of the b1 review (S5).

## Note 2026-12-14 (`yccg-cloud` PR b2b, architect review R1)

The audit line `settings-set` names who changed the setting: `key=<setting> by=<account id>` for an
admin in the browser and `by=operator` for the admin socket. This replaces "(key; the admin socket, no
account or source)" in the b1 note above: since b2b a signed-in admin can change settings through
`/api/admin/settings`, so the line has to say who did.

## Note 2026-12-15 (`yccg-cloud` PR b3, architect pre-build pass)

Refines decisions 5, 7, 9 and 10 for the desktop sign-in (criterion 40); the implementer's file-level guide is the
b3 pre-build pass. No new crate or dependency; data format 3 stays unreleased, so `sessions.json` keeps `format` 1.

- Decision 5, the start: `GET /api/oidc/start?provider=<id>&app=<port>&state=<43>&challenge=<43>`, opened by the
  app in the system browser. Exactly these four keys, each once, no `%`; `app` decimal 1024 to 65535 without sign or
  leading zero; `state` and `challenge` canonical 43-character base64url, 32 bytes each; else 400
  `{"error":"invalid"}`. Not under the CSRF rule (it changes no account, as a POST start makes only a transaction).
  Throttle, discovery re-read, transaction and cookie as the POST start; the answer is `303` to the authorization
  URL. The transaction carries `Intent::App{port, state, challenge}` and no `replaces`: a desktop sign-in never ends
  the browser's session, whose `Strict` cookie may reach this navigation.
- Decision 5, the code: the callback runs every check and the sign-in rules, then issues a one-time code (32 bytes
  of the server's `getrandom`; held as SHA-256 of the raw bytes with the account, the challenge and `now + 60 s`;
  single use, removed at the first lookup; at most 10,000; memory only; `curvyo-account-core/src/app_code.rs`) and
  answers `303` to `http://127.0.0.1:<port>/curvyo-signin?state=<43>&outcome=<word>&provider=<id>` plus `&code=<43>`
  (`ok`), `&ref=<REF>` or `&wait=<s>`; the words of `#signin=`. The host is always the literal `127.0.0.1` (RFC 8252
  §7.3), built from the stored port. Throttled, unreachable and busy starts go to the same address. No cookie but the
  cleared transaction cookie.
- Decision 5, the redeem: `POST /api/oidc/redeem`, body exactly `{"code":"<43>","verifier":"<43>"}`, JSON content
  type, no `Origin`, no cookie or bearer read. Valid when unused, unexpired, `SHA-256(ASCII of the verifier)` equals
  the challenge (RFC 7636 §4.2; not `Secret::hash`, which hashes the raw bytes) and the account is enabled: 200
  `{"token":"<43>"}` and a session of kind `app`. Every failure is the one 400 `{"error":"invalid"}`. Audit
  `signin` with `kind=app` as its last key; a failure `signin-failed` reason `code`.
- Decision 5, app sessions: `kind` `"app"` in `sessions.json`; the same idle, absolute and per-account limits;
  **never admin rights** (`admin_until` always `null`, `/api/me` says `none`; **Proposal**): the admin view and
  "Delete my account" stay in the browser. A bearer counts only for an `app` session and a cookie only for a
  `browser` session.
- Decision 7, the bearer: `Authorization: Bearer <43>` (scheme case-insensitive); when present the cookie is not
  read and a malformed one is 401 `signed-out`. A bearer request passes the CSRF rule with a JSON content type and
  **no** `Origin` (one with an `Origin` is 403). Bearer routes: `GET /api/me`, `GET /api/account`, `POST /api/ticket`,
  `POST /api/signout`, `POST /api/signout-everywhere`, `GET /api/sessions`, `POST /api/sessions/revoke`; any other
  `/api` path with an `Authorization` header answers the one 404.
- Decision 5, sessions list (criterion 40's "revoked from the account page"): `GET /api/sessions` → the caller's
  live sessions `{"id":"<first 16 hex of the stored hash>","kind","created","last_use","current"}`, newest first;
  `POST /api/sessions/revoke` `{"id"}` → `{"ok":true,"current":bool}`, only among the caller's own sessions, else 400
  `unknown`; revoking the current one is a sign-out. Audit `session-revoked` (account, source, `kind=browser|app`).
  A row stores and shows no address, user agent or device name (criterion 38; nothing is added to `sessions.json`).
- Decision 9: a failed redeem is a counted failure of its source; a blocked source gets 429 with the wait.
- Decision 10: with a session, the desktop asks its host for tickets like the browser (a ticket before each socket
  to that cloud's relay, **Proposal**), so it can send `Link{group}` and `Link{room}` itself and, on a required cloud,
  own the genesis of its group (ux-notes 15 items 6 and 12). The ticket rules of ADR zway note "Frage n3zg answered
  A" are unchanged.
- The desktop host: the token is an `AccessToken` (ADR 0090) in the OS key store only (service `curvyo/<slot>`,
  account `cloud-session:<public origin>`; no key file, no memory-only fallback), sent only by
  `curvyo-storage-io/src/cloud_http.rs` to that origin over `https`, no redirect followed. The host makes every
  `/api` call; the webview receives no token, code, verifier or app state. The loopback listener binds
  `127.0.0.1:0` (exception X1), answers only `GET /curvyo-signin` with the app's `state`, ignores everything else,
  and ends at the first match, at 600 s or on Cancel.
- Residual (recorded as debt): another user of a shared computer who lures the person into opening a start URL with
  his own port and challenge gets an app session of that person when the provider signs in silently; it holds no
  admin rights, cannot delete the account, and shows as `app` in the sessions list.

## Note 2026-12-15 (`yccg-cloud` PR b4, architect pre-build pass)

- Decision 1, `accounts/links.json`: gains `"backups": [{"backup": "<32 hex>", "account": "<32 hex>"}]`, sorted by
  backup id, absent read as empty, `format` stays 1 (unreleased); links of backup files that are gone are dropped at
  load. Audit event `backup-linked` (keys `account`, then `backup=<32 hex>`), appended by the hub before the write.
- Decision 5, deletion order: step 4 is "the hub deletes every linked room (tombstones) and every linked backup
  file, then writes `links.json` once"; the rest is unchanged, a crash still leaves `deleting` for the start.
- Decision 7: `GET /api/account` gains `"backups": n` (a count, no ids; Proposal).
- Decision 10: a backup connection presents a ticket like a room connection when the device holds a session (fixes
  the debt "b2a: a key backup write carries no login ticket"); a backup read still needs none.
- For b4b only, after the customer's answer: `POST /api/account/start-over` with the fresh-sign-in rule of decision
  8 item 6 (`Intent::StartOver`), which turns the account's `group` link into a `room` link (audit
  `group-released`) and deletes nothing.

## Note 2026-12-16 (`yccg-cloud` PR b4b, architect pre-build pass)

- **Supersedes the last bullet of the note of 2026-12-15 (b4)** (`group-released`, the group link turned into a
  `room` link): the link moves and the old links are marked old (ADR zway note 2026-12-16).
- Decision 8 item 6 (fresh sign-in, `auth_time` within 300 s, the account's own issuer and subject) covers three
  intents: `Delete`, `StartOver`, `DeleteOld` (`Intent::fresh_account()`). Routes `POST /api/account/start-over` and
  `POST /api/account/delete-old`: body exactly `{"name": "<display name>"}`; browser session only (not in the bearer
  list, so an `Authorization` header is the 404 of an unknown path); the CSRF rule of decision 7; the start and
  callback throttles unchanged; answers `200 {"location"}` (or `begin`'s throttled answer), `400 invalid|name`, `401`, `409 none` (no link at all /
  no old link), `409 full` (start over only, quota headroom below 1 MiB, **Proposal**), `503`. The callback neither
  ends nor replaces the session. Fragments `#start-over=<outcome>&provider=<id>[&wait=<s>]` and
  `#delete-old=<outcome>&provider=<id>[&wait=<s>]`.
- Decision 1, `accounts/links.json`: optional `"old": true` on a room link and a backup link (written only when
  true; `false` is damaged); at most one non-old `group` link per account; `format` 1, data format 3 (unreleased).
- Decision 5: "Delete old cloud space" runs account deletion's step 4 on the old links only (audit line
  `old-space-deleted`, each old room's tombstone, then the old backup files, then `links.json` once), with no
  `deleting` status; the account, its sessions and its current links stay. Account deletion is unchanged (it
  deletes every link, old included).
- Decision 7: `GET /api/account` gains `"old": null | {"rooms", "bytes", "last_write", "backups"}`;
  `linked_group` is the current group; `backups` lists the current records. Audit events `start-over account rooms
  backups` (hub, before the write), `old-space-deleted account rooms backups`, `fresh-signin-refused act account
  provider source reason`.

## Note 2026-12-21 (`yccg-cloud` PR c1b, architect; Frage r6cn A, criterion 133)

- Decision 8 item 6 covers a fourth intent, `Found(AccountId)` (in memory like the others, no stored format):
  the fresh sign-in that confirms "Start in this browser" (ADR 0040 note 2026-12-21). Route `POST
  /api/account/found`, with the start-over rules of the note of 2026-12-16 (body `{"name"}`, browser session
  only, CSRF rule, throttles, callback keeps the session), fragment `#found=<outcome>&provider=<id>[&wait=<s>]`.
  Answers: `409 linked` when the account has a current `group` link or any old link, `409 full` below 1 MiB of
  quota headroom (**Proposal**, as start-over), stale or foreign sign-in as `Delete`; refusals are audited as
  `fresh-signin-refused`. The route writes nothing: the founding is the browser's genesis and `Link{group}`,
  which decides a race. `links.json` format 1 and data format 3 are unchanged.

## Note 2026-12-22 (`yccg-cloud` PR c1b, architect pre-build pass)

Corrects and completes the note of 2026-12-21. **(Proposal)**, no stored format, relay frame or dependency.

- **`POST /api/account/found`**: the body is exactly `{}` (as `/api/ticket`), not `{"name"}`: nothing is typed
  (criterion 133 c). Checks in this order: login on and no `Authorization` header (`404`), `csrf_ok` (`403`), body
  (`400 invalid`), browser session of an enabled account (`401`), the hub's answer (`503 busy`), no current `group`
  link and no old link (`409 linked`), headroom (`409 full`), then `begin`: throttle (`429`), provider (`503
  unreachable`), `200 {"location"}`.
- **Callback of `Found`**, in this order: account enabled, else `failed` with no line; `auth_time` within 300 s, else
  `not-fresh`; the account's own identity, else `other-account` (both append `fresh-signin-refused act=found`); the
  hub answers, else `failed`; still no current group link and no old link, else `linked`; headroom, else `full`; then
  the confirmation below and `done`. Outcome words of `#found=`: `done`, `other-account`, `not-fresh`, `linked`,
  `full`, `failed`, `unreachable`, `incomplete`, `throttled` (with `&wait=`). A transaction that ran out names no act,
  so it answers `#signin=incomplete&provider=` as for every act.
- **The confirmation.** The transaction of a `Found` and of a `StartOver` remembers the digest of the session that
  started it (the field `replaces`, renamed `session`; a sign-in still replaces that session, a fresh act only names
  it). When the callback ends in `done`, the accounts task keeps in memory `session digest -> (act, time)`: one per
  session, dropped after `CONFIRMED_LIFETIME` = 300 s, at a take or at a restart, never written or logged.
  **`POST /api/account/confirmed`**, body exactly `{"act":"found"}` or `{"act":"start-over"}`, browser session only
  (not in `bearer_route`), `csrf_ok`: `200 {"ok":true}` takes it, once; `409 {"error":"none"}` when this session has
  none for that act; `400`, `401`, `403`, `404`, `503 busy` as its neighbours. The page founds on `200` only.
- **Why the server and not the page.** The session cookie is `SameSite=Strict`, so the callback, a redirect from the
  provider, does not carry it unless the provider is on the cloud's own site; it cannot rely on knowing whose browser
  it answers. A request of the returned page carries it. The confirmation
  exists only after a start this session made and a fresh sign-in of its own account, so a link opened in any tab or
  window, a link timed after a cancelled press, or a page signed in as another account by then all get `409`. The one exception is
  the residual under "Limits".
- **Rejected:** (a) a time mark in `sessionStorage`: after a cancelled press the mark lies there for its lifetime and
  a link in that tab passes; it fails with storage off; it does not notice another account. (b) A random value given
  at the start and repeated in the fragment: closes the cancelled press, but still needs `sessionStorage`, puts a
  secret into the address and does not notice another account. (c) Skipping the second sign-in when the session is
  younger than 5 minutes: an ordinary sign-in asks for neither `prompt=login` nor `max_age=0` and its `auth_time` is
  not checked, so a new session proves no login; it would also need a new field in `sessions.json`.
- **Limits, stated for the audit.** `auth_time` is checked at the callback; the page may take the confirmation up to
  300 s later, so a founding can start up to 600 s after the login. The server does not enforce that a group is
  founded only this way: the genesis and `Link{group}` ask for a ticket, not for a confirmation (as since b2a). A link opened in
  the session that just confirmed the act, within the 300 s and before the page took the confirmation, takes it and founds the group
  that person asked for. Whoever holds the session's cookie can take it too; the page then gets `409`. A retry of the page founds without
  asking `confirmed` again for less than 300 s after its `200`; the page alone keeps that time and binds the retry to the provider and
  display name `GET /api/me` answers, not to an account id.
