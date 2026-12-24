# ADR zway: Accounts and the end-to-end world: room links, admission with a login, recovery code, revocation

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slices b and c. Was
`needs-customer` (accounts, persistence/sync); settled by the customer's answers of 2026-12-08
(below). Revises on acceptance: [ADR 0007](0007-asset-library-connector-and-credential-storage.md)
"No user accounts of ours" (with ADR k68q) and [ADR 0004](0004-persistence-and-cross-machine-sync.md)
§10 "Collaboration identity vs. user accounts" (lines 214 to 222: collaboration identity stays the
device key; an account is a login on one self-hosted cloud that may own rooms, never a key holder);
executes the "Hybrid" door of [ADR 0040](0040-own-devices-pairing-and-device-group.md) (lines 386
to 388); amends ADR 0031 decision 5 (admission) and decision 11 ("Any client may create a room")
by notes.

## Customer answers 2026-12-08

- **Frage sw00 A**: end-to-end encryption stays; a login never unlocks a key (decision 4, option B
  rejected for good).
- **Frage kvpe B**: OpenID Connect only (ADR k68q). Nothing here relied on a local password except
  the rejection reason of option C, which is now stronger: no password exists to derive from.
  Signing in for a restore, a link or a self-deletion is a provider sign-in; a self-deletion needs
  a fresh one (ADR k68q decision 8 check 9).
- **Frage d62p A**: the admin chooses whether a login is required (decision 3).
- **Frage 183b A**, with the customer's remark that his company may run a public paid instance
  outside this project: decisions 2, 3 and 6 hold for a public instance too (no admission rule
  trusts the network; quotas and disables are per account); nothing bills.

## Context

A login proves who somebody is; it carries no document key (R-COLLAB-006). Today membership is
decided by signed keyrings (ADR 0010) and the relay admits any keyring member; the relay is
defence in depth, never the authority (ADR 0010 §10). The cloud must (1) know which rooms belong
to which account, for quotas, deletion and a disabled user (criteria 11, 30, 34, 35, 36), (2)
refuse strangers when the admin requires a login (criterion 29), and (3) let a fresh browser of a
signed-in maker get keys without an online device (criterion 31). ADR 0040 decision 13 already
stores a passkey-sealed backup record (identity entropy and group pointer) under an opaque id.

### Options: key source of a fresh browser

**A. A recovery member: a code derives an identity that is a member of the device group**
(chosen), next to the passkey restore of ADR 0040 decision 13 and pairing with an online device.
**B. Escrow by the server, unlocked by the login.** That is Frage sw00 B; rejected under A.
**C. A key derived from a login secret** (Argon2 or OPAQUE). Rejected: there is no password of
ours (Frage kvpe B) and the provider's is never seen; a reset would lose the keys, and the server
would hold a record it can attack offline.
**D. The code restores a copy of an existing device's identity** (ADR 0040 decision 13 with the
code in place of the PRF output). Rejected: two live copies of one identity cannot be told apart or
removed one at a time, and criterion 31 asks for a new device with its own keys.

### Options: how the server knows a room's account

**A. An admitted admin member links a room by a frame on an authenticated connection** (chosen).
**B. A keyring payload naming the account.** Rejected: a new payload in every keyring (ADR 0010
§3), visible to other makers in shared workspaces, for a fact only the server needs.

## Decision

1. **Tickets on the relay** (protocol 4). A connection's first frame may be `Ticket{bytes}` (ADR
   k68q decision 10); the hub resolves it to an account or refuses `login-required`. New refusal
   reasons: `login-required`, `account-disabled`, `linked`, `deleted`, plus the non-fatal `Nack`
   reasons of ADR 17n3.
2. **Room links.** The server keeps `room id → account` in `accounts.json`. A room is linked:
   at genesis on a connection that carries a ticket; or by `Link` sent on a connection that carries
   a ticket and is admitted as a current **admin** of that room. "Link to my account" sends `Link`
   on the device group room, and from then the app sends `Link` on every room where the device is
   admin (workspace and machine rooms) once. A room linked to another account answers `linked`
   (criterion 30); an account links one device group room, a second one answers `linked` too
   (spec "Words", **Proposal**). A shared workspace stays linked to the account that created it; joining it
   links nothing. The account is charged for its linked rooms (ADR 17n3).
3. **Admission.** The keyring rule of ADR 0031 decision 5 is unchanged and always applies. On top:
   - *Login not required* (default): a ticket is optional; it only enables linking.
   - *Login required*: every room, pairing and backup connection needs a ticket of an enabled
     account; a genesis needs one; a room connection is admitted if its room is linked to an
     enabled account, or is unlinked while the grace period runs (setting, default 30 days from
     the switch, criterion 29). Unlinked rooms after the grace answer `login-required` and keep
     their data. Switching back off restores today's rule at once.
   - *Any mode*: a room linked to a disabled or deleted account answers `account-disabled` to
     every connection, and the hub closes that account's ticketed connections and the connections
     to its rooms at once (criteria 21, 34). A removed device is refused by the keyring whatever
     its login (criterion 34).
   An old app (protocol 3) on a login-required cloud gets `Refused{protocol}`, which it shows as
   "update Curvyo" (criterion 41; the implementer confirms the old text).
4. **Recovery code** (criterion 31). On an admin device of the group, "Make a recovery code"
   draws 128 random bits, shown once as 26 Crockford characters in groups. HKDF-SHA-256 over the
   16 code bytes with salt `"curvyo-recovery-v1"` derives, with info `identity`, `wrap`, `id` and
   `write`, the 64-byte entropy of a **recovery identity**, a 32-byte record wrap key, a 16-byte
   record id and the 64-byte entropy of an Ed25519 write key (security document P1). The device adds the recovery identity to the
   group room (`AddMember{admin}`, devices list entry `{label: "Recovery code", recovery: true}`,
   an optional field old readers ignore) and stores a **backup record v1** (ADR 0040 decision 13's
   format and relay route, unchanged) holding the recovery identity's entropy and the group
   pointer. `reconcile` then makes the recovery identity a member of every synced workspace and
   machine room like any group device. Restore on a fresh browser: sign in if required, enter the
   code, read the record, connect as the recovery identity, write `AddMember{own new identity,
   admin, wraps}` in the group room, run `reconcile` as the recovery identity so the new device
   enters every workspace, then forget the recovery keys. The browser is a new device with its own
   keys. One code per group at a time **(Proposal)**: "New recovery code" removes the old recovery
   identity (`RemoveMember`, `NewEpoch`) and deletes its record. Crates: `crypto-core::backup`
   gains the code derivation (vectors), `sync-core` the restore steps, no new format.
   *A stolen code is an admin device of the group*, as a stolen passkey is (ADR 0040 decision 13);
   the confirm says so, and removing "Recovery code" in My devices revokes it.
5. **Backups under an account** (criterion 33). The record stays where ADR 0040 put it; the
   account keeps a list of backup ids it holds proof for (`BackupLink` over the backup connection,
   signed by the record's write key over `"curvyo-backup-link-v1" ‖ account id ‖ nonce`). The list
   serves deletion of the account and the quota; the server cannot open a record. With a login
   required, a backup connection needs a ticket, which also bounds anonymous backup storage.
6. **Revocation.** Device: `RemoveMember` and `NewEpoch` as today; the relay closes it. Account
   disabled: sessions deleted, connections closed, rooms refused (decision 3), connectors bound to
   it show "owner disabled" (ADR m3wr). Account deleted (by the admin or by the user): after the
   typed confirmation (for the user himself, after a fresh provider sign-in) its linked rooms are
   deleted (tombstones, ADR 17n3) and its linked backup
   records removed; devices keep their local copies (criteria 35, 36).
7. **What the server learns** in addition to ADR 0040 decision 10: the account's name and sign-in
   display name, provider, issuer and subject; which room ids, sizes and activity times belong to
   which account (the sentence of criterion 30); which backup ids an account holds; login times
   and source addresses (audit log); that a recovery identity joined the group (its `Hello` after a
   backup read links it to the restoring browser's first `Hello`). Not: device names, document
   names, content, the code, any key.

## Under the answers not given

- **kvpe C** (no accounts) would have dropped decisions 1 to 3, 5 and 6; decision 4 needs no
  account and can ship with slice c alone if slice b slips.
- **d62p B or C** would remove the "login not required" branch and the grace, or never require a
  ticket; linking would stay for quotas and deletion.

## Consequences

- No new keyring payload, no new record format: the recovery code reuses ADR 0040's backup record
  and `reconcile`. A fresh browser needs a key source; a login alone never unlocks (criterion 32).
- Disabling an account also stops other makers' access to the shared workspaces that account
  created, because the rooms are refused, not the devices. The admin view says so before a disable
  (spec `adrs.md`, objection to criterion 34).
- The server's knowledge grows from "which devices belong together" to "which account owns which
  rooms"; the Sync block's sentence and the guide state it.
- Protocol 4 must be on the server before apps use tickets (upgrade the server first, as ADR 0040).

## Note 2026-12-14 (`yccg-cloud` PR b2, architect pre-build pass)

- Decision 1, wire (protocol stays 4: no release since PR a1). Client `Ticket` tag `0x12`, `ticket [32]`, only as
  a connection's first frame (anywhere else `Refused{protocol}`); client `Link` tag `0x13`, `kind u8` (1 device
  group, 2 room) ‖ `signature [64]`; relay `LinkDone` tag `0x92`, `outcome u8` (1 `done`, 2 `linked-room`, 3
  `linked-account`, 4 `store`); relay `Grace` tag `0x93`, `end u64` (Unix seconds, the first second refused);
  refusal reasons 13 `login-required`, 14 `account-disabled` (12 `deleted` exists). Golden
  `curvyo-sync-core/tests/fixtures/frames_v4_accounts.bin`. **`linked` is not a `Refused` reason**: a refusal ends
  the client's session (ADR 0031 decision 5), which would stop the device group room over a bookkeeping answer; it
  is the non-fatal `LinkDone` outcome, split so the person knows the next step (`linked-room`: the room belongs to
  another account; `linked-account`: this account already links another device group room).
- Decision 2, the `Link` proof: Ed25519 signature of the connection's admitted identity over
  `"curvyo-link-v1" ‖ room [16] ‖ account [16] ‖ kind u8 ‖ nonce [32]`, nonce = the connection's own `Challenge`
  nonce, account = the account of the connection's ticket (the client learns its id from `POST /api/ticket`).
  Accepted only from a ticketed connection whose identity is a current admin (`Keyring::role == Some(Admin)`);
  otherwise `Refused{forbidden}` (the `DeleteRoom` rule). A room linked to the same account answers `done` without
  a write; a `room` link of the same account may become `group` when the account has none; a `group` link never
  goes back. Linking is never refused by a quota. No unlink in PR b2 **(Proposal)**: a link ends with its room or
  its account. A genesis on a ticketed connection links `{owner, group: false}` in every login mode.
- Decision 2, storage: the links are **not** in `accounts.json` but in `accounts/links.json`, written by the hub
  (the relay's owner) in the same handling as the admission decision that needs them. The accounts task already
  waits on the hub (`SetQuotas`), so the hub must never wait on the accounts task. Exact file in ADR k68q note
  2026-12-14 (b2).
- Decision 3, admission, made consistent (the reading of the default until the customer answers the question
  CLOUD-DESKTOP-LOGIN the lead asks, `specs/yccg-cloud/adrs.md` dated note): the relay gets a pure `Gate`
  (`curvyo-sync-core/src/relay/gate.rs`: `Login::{Open, Required{grace_end}}`, the enabled owners as 16 opaque
  bytes, and its own link table; no trait, no session or OpenID notion). The **owner** of a connection is the
  account of its ticket. On a required cloud: during the grace every existing room admits a connection without an
  owner, linked or not (so a browser's `Link` never cuts a device off); a genesis always needs an owner; after the
  grace every room connection needs one, and an unlinked room still admits an owned member, whose app links it if
  it is an admin (the rescue). **Pairing needs no login** (it stores nothing, the a1 limits bound it, and a joined
  device enters rooms only through a member's `AddMember`); a backup write needs an owner after the grace, a
  backup read never **(Proposal; deviation from "every pairing and backup connection needs a ticket")**. Any mode:
  a room linked to an owner that is not enabled, and an identity that is a current member of a device group room
  linked to such an owner, are refused `account-disabled` (criterion 34). A protocol 1 to 3 `Hello` to a required
  cloud is refused `protocol` at once, also during the grace (criterion 41: an old app can never link). Where each
  check sits: ticket at the first frame (a bad ticket counts as a failed proof, ADR 17n3 decision 6); protocol at
  `Hello`; tombstone, disabled room, disabled identity, then the login rule at `Proof`; the owner rule again at a
  genesis. `Relay::set_gate` re-checks every open connection, and the first tick at or after the grace end does
  the same once, so a disable closes within 1 s and unowned connections end at the grace end. `Grace{end}` follows
  `Welcome` on a protocol 4 connection admitted without an owner while the grace runs.
- If the customer chooses "a device of a linked group acts for its account" (option A of CLOUD-DESKTOP-LOGIN): at
  `Proof` the owner is the ticket's account, else the enabled owner of a device group link whose room's keyring
  lists the proven identity as a current member; nothing else changes. Security assessment in `adrs.md`.
  **Superseded:** the customer answered A (Frage n3zg, 2026-12-14); the owner rule, the identity rule of criterion
  34 and the ticket rule are those of the note "Frage n3zg answered A" below, which replaces this bullet and the
  sentence "The owner of a connection is the account of its ticket" above.
- Decision 6: an account deletion runs in the order of ADR k68q note 2026-12-14 (b2); a session that ends (sign
  out, expiry) does not close open relay connections (criterion 42: the app learns at its next call or
  reconnection); a disable and a deletion close the account's connections within 1 s.

## Note 2026-12-14, Frage n3zg (CLOUD-DESKTOP-LOGIN) answered A

Customer, 2026-12-14: on a cloud that requires a login, a device of a device group that is linked to an account
acts for that account; it does not sign in itself. This note replaces, in the note above, the sentence "The
**owner** of a connection is the account of its ticket", the rule that refuses `account-disabled` an identity
that is a current member of a device group room linked to an owner that is not enabled, and the "If the customer
chooses" bullet. Everything else in that note stands.

- **Owner of a connection, decided at `Proof`.** (1) The account of the connection's ticket, if its first frame
  was `Ticket`. (2) Else, if its first frame was `DeviceGroup{room}` (new client frame, tag `0x14`, `room [16]`,
  protocol 4, only as a connection's first frame and only followed by `Hello`, anything else `Refused{protocol}`;
  a connection sends `Ticket` or `DeviceGroup`, never both): the account of that room's `group` link in the
  relay's link table (`accounts/links.json`), provided the room's keyring, as the relay replays it, lists as a
  current member (any role) the identity whose `Proof` just verified (Ed25519 by the device's identity key over
  `"curvyo-relay-v1" ‖ room ‖ nonce`, security document §2.1). (3) Else none. A named room that has no `group`
  link, or whose keyring does not list the identity, gives no owner and is not itself a refusal. The relay
  re-derives the owner and re-checks the connection whenever the named room's keyring gains an entry, its link
  changes (a `Link{group}`, the room's deletion, an account deletion) or the gate changes. So a device acts for
  the account exactly while it is a current member of the linked device group it names, and a ticket wins.
- **Why the device names its group (deviation from the pre-build pass, which read "any linked group room listing
  the identity"; Proposal).** An admin writes `AddMember` for any public key without that key's consent (ADR 0010
  §3; with DEV-ROLE A of ADR 0040 every group device is an admin), and member keys are visible to every
  co-member of a shared workspace. With a keyring-only rule a co-maker who has a linked group could add another
  maker's device key to it and so (a) have that device's new rooms linked to his own account (and deleted with
  it), (b) give the device two accounts and so none (refused after the grace), or (c) by having his own account
  disabled, get that device refused `account-disabled` everywhere. With the named group only the group the
  device's own app names counts, and that group's admin consented by `AddMember`.
- **Criterion 34, disable "all its devices"** (replaces the keyring identity rule): a connection whose owner is
  an account that is not enabled is refused `account-disabled` at `Proof` and at every gate change; under (2)
  that is every device naming a group linked to that account. A room linked to such an account is refused
  `account-disabled` to every connection, as before. An altered app that names no group has no owner: on a
  required cloud it is refused `login-required` after the grace, and it never enters the disabled account's
  rooms.
- **When a ticket is still needed** (a signed-in browser, `POST /api/ticket`, ADR k68q decision 10), and only
  then: (a) `Link`, `group` or `room`, in every login mode (the admin's consent bound to one account; a device
  acting by its group never links); (b) on a required cloud, for a connection without an owner by (2), that is a
  browser not yet paired, any device of an unlinked group, a device whose group is linked but that is not a
  current member of it: a genesis (also during the grace) and every room connection after the grace. This is
  also the rescue after the grace: a browser already in an unlinked group signs in, its ticket admits it to the
  group room (an unlinked room admits a connection with an owner) and it sends `Link{group}`; (c) on a required
  cloud after the grace, a backup write (`BackupBegin`): a backup connection proves no device identity, so (2)
  cannot apply. Never: pairing, a backup read, `DeleteRoom` (the keyring's admin rule only), or any connection
  of a current member of a linked device group, in any mode, during or after the grace.
- **The grace** now concerns only connections without an owner (devices of unlinked groups, browsers outside a
  linked group without a ticket, other makers' devices outside a linked group): they are admitted to existing
  rooms until `grace_end` and told it by `Grace{end}` after `Welcome`; a genesis needs an owner during the grace
  too. A current member of a linked group has an owner, never receives `Grace`, and `grace_end` does not affect
  it. When re-derivation gives an open protocol 4 connection an owner while the grace runs (its group was just
  linked, or it was just added to a linked group), the relay sends `Grace{end: 0}` (0: no grace applies to this
  connection; the app removes the grace line); when it takes the owner away while the grace runs, `Grace{end}`;
  after the grace, losing the owner is `Refused{login-required}` at once (Proposal; the frame layout is
  unchanged).
- **Disable, enable, delete, "Remove device", for devices without a ticket.** Disable: the gate without the
  account; in the same hub handling (within 1 s) every connection whose owner is the account, by ticket or by
  its named group, and every connection to a room linked to it gets `Refused{account-disabled}` and is closed;
  the account's tickets are dropped. Enable: the gate with the account; nothing reopens by itself (the refusal
  ended those sessions); each device is admitted at its next connection (the app's retry rule, ux-notes 15).
  Delete: as disable, then the account's linked rooms are deleted (ADR k68q note 2026-12-14 (b2)), its group
  room among them, so its devices lose their owner: on a required cloud after the grace they are refused
  `login-required`; otherwise they stay members of other accounts' rooms until those rooms' admins remove them
  (criterion 34 as reworded). "Remove device" (`RemoveMember` and `NewEpoch` in the group room): the relay closes
  the removed device's group room connection (keyring rule, ADR 0031 decision 6a); that keyring change
  re-derives the owner of the device's other connections naming the group to none, so on a required cloud after
  the grace they are refused `login-required` in the same handling (within 1 s), and otherwise they last until
  `reconcile` removes the device from each room (`removed`), as on a cloud without a login. A removed device
  cannot create a room on a required cloud.
- **A stolen device key** (the identity key of E8 or E9, with the device's group room id): until it ends, the
  thief acts for the account: syncs every room the device is a member of (whose keys it already holds), writes,
  creates rooms linked to and charged to the account (up to the account's quota), pairs further devices and, as
  an admin of the group (DEV-ROLE A), adds identities of his own, which act for the account too. It cannot send
  `Link`, call `/api`, obtain a session or a ticket, administer, delete the account, or read what is sealed to an
  epoch after its removal. It ends with "Remove device" (as above; every identity the thief added is shown in My
  devices and removed the same way), or with a disable or deletion of the account (within 1 s); in a frozen group
  (ADR 0040 decision 8, Frage 146), where a removal does not take effect, only with a disable or deletion.
  Compared with reading B, the key alone (without a session cookie) now reaches the account's storage and room
  creation; what it can read is unchanged (the device's own keys open it either way).
- **A stolen ticket**: unchanged (ADR k68q note 2026-12-14 (b2)): one relay connection as that account if used
  first within 60 s; beyond what a device of a linked group has, it adds only `Link` of a room where the thief's
  own identity is admin.
- **A ticketed connection after a sign-out (Proposal, lead, UX review of b2a)**: A relay connection keeps the account of the ticket it was opened with until it closes: Sign out and Sign out everywhere end the session and close no relay connection, so a `Link` sent on such a connection is still accepted. The accounts task will tell the hub to close the account's
  ticketed connections (debt entry "Sign out everywhere does not close the account's ticketed relay connections").
- **What the server learns in addition**: per open connection, the group room it names and whether it acts for
  an account by ticket or by group, in memory only (never stored, logged or audited). Both follow already from
  the public keyrings and the link table (ADR 0040 decision 10, criterion 30). No new file, field or audit line.
- **Pairing and backup connections**: pairing needs no login in any mode (it stores nothing; a joined device
  enters rooms only through a member's `AddMember`); a device joined to a linked group acts for the account from
  its first connection naming the group. The opener must be admitted to its group room to write `AddMember`, so
  a device of an unlinked group cannot pair after the grace. A backup read never needs a login; a backup write on
  a required cloud after the grace needs a ticket ((c) above). The restore of PR b4 connects as the recovery
  identity, a current member of the group, naming the group: on a linked group the relay asks no ticket; the app
  still asks for the sign-in where the UX notes say so, and the code is the credential (decision 4: a code holder
  is an admin device of the group).
- **A desktop-only maker before PR b3** (desktop sign-in): during the grace he pairs a browser with the desktop
  (no login), signs in there and presses "Link to my account"; the browser, an admin of the group room (DEV-ROLE
  A), sends `Link{group}` with its ticket. From that handling every desktop naming the group acts for the account
  (re-derived on its open connections, `Grace{end: 0}`, no reconnect): it keeps syncing after the grace, creates
  rooms (linked to the account) and pairs. The browser then sends `Link{room}` on each room where it is admin,
  which links the rooms the desktop created before. After the grace a desktop of an unlinked group is refused
  `login-required` on every room (its session ends; the app asks again by the rule of ux-notes 15.3), cannot
  create a room or pair, and keeps working locally. The rescue: a browser already in the group signs in and links
  ((b) above); else the cloud admin moves `grace_end` to a later day or sets login `optional`, and the maker
  pairs and links as above. From PR b3 a desktop may sign in itself; its ticket then wins over the named group.
- **No second customer decision.** Everything here is the answer's one line or a reversible protocol choice
  inside the accepted story (`DeviceGroup`, `Grace{end: 0}`, the re-derivation, the ticket list; protocol stays
  4, nothing released). Two consequences to say at the demo: a stolen device key alone reaches the account's
  storage until "Remove device" or a disable, and on a linked group the relay does not itself require a login
  for a restore (the app asks for it).

## Note 2026-12-15 (`yccg-cloud` PR b4, architect pre-build pass)

Refines decisions 4, 5 and 7 for criteria 31 to 33 (reconciled with ux-notes 17 the same day). No new crate or
dependency; one new client frame (`BackupLink`, decided in decision 5); relay protocol stays 4 (unreleased);
backup record v1, the backup file v1 and the devices list `format_version` 1 are unchanged.

- **Decision 4, the code exactly.** 16 bytes from the page's `crypto.getRandomValues` (browser and desktop webview),
  passed into `curvyo-crypto-core/src/recovery_code.rs`. Text: the 16 bytes as one unsigned 128-bit big-endian
  integer in Crockford base 32, most significant symbol first, exactly 26 symbols, so the first is `0` to `7`; no
  check symbol **(Proposal)**: the relay's `unknown` is the check. Typed input reads as the pairing code's (`-` and
  whitespace ignored, case folded, `I`/`L` → `1`, `O` → `0`, `U` and anything else refused), plus "exactly 26
  symbols, the first at most `7`". HKDF-SHA-256, IKM the 16 bytes, salt `"curvyo-recovery-v1"`, infos `identity`
  (64), `wrap` (32), `id` (16), `write` (64), as decided; no stretching (128 uniform bits). The recovery record is
  backup record v1 with the derived identity entropy, the group room, the server and the label `Recovery code`;
  on opening, the identity in the record must equal the derived one. Vectors: `curvyo-crypto-core/tests/fixtures/
  recovery_code_v1.json` (bytes `00…0f` → `00041061050R3GG28A1C60T3GF`, computed independently of the Rust code).
- **Decision 4, Make.** Refused in a frozen group (a third admin would make both earlier removals take effect and
  drop the making device, ADR 0040 decision 8). Order at Save: record put (and `BackupLink` with a ticket), then
  `AddMember{admin}` and the devices-list entry, then `reconcile`; Save again with the same code is idempotent.
- **Decision 4, Restore.** The restoring browser connects as the recovery identity with its own credentials (a
  ticket if signed in, else `DeviceGroup`), never sends `Link` there, writes `AddMember` of its new identity in the
  group room and, in each workspace room where the recovery identity is a member, carries out only the `Add` of its
  new identity that `reconcile` plans (everything else is left to the group's devices). The record's server must be
  the origin's relay address. The code is not used up by a restore **(Proposal)**. A wrong, removed or replaced code
  gets one answer (criterion 31a). Cut off during `reconcile`, the restore retries from memory while the tab is open,
  and the code may be entered again on a browser already in the same group to finish (only the workspace adds). A
  passkey restore stays the same device (ADR 0040 decision 13, `0096` criterion 36). No throttle on backup reads.
- **Decision 4, the recovery member's devices-list entry** (optional keys, format 1): `label` `"Recovery code"`,
  `recovery: true`, `made`, `used`, `used_for` (sealed days and the device the last restore added, for the row),
  `backup_id` and `backup_write` (the record's id and write entropy, so any group device can link and delete it).
  Code drawn and shown first, nothing written until the person retyped it and pressed Save (ux-notes 17.3).
- **Decision 4, "New recovery code" and "Remove":** as decided, the old member is removed (`RemoveMember`,
  `NewEpoch`) and **its record deleted** with `backup_write`; New removes only the members that existed when its
  form opened. Residual (debt entry): a removed device that synced the devices list can delete or replace the
  current record, so the code fails until "New recovery code". Make and New are refused in a frozen group; the last
  device's Leave first removes the code.
- **Decision 5, `BackupLink` exactly:** client tag `0x15`, body `signature [64]`, sent after `Challenge` on a
  connection opened `Ticket` → `BackupBegin{id}`; message `"curvyo-backup-link-v1" ‖ account [16] ‖ id [16] ‖
  nonce [32]` (85 bytes), checked against the pinned write key; answers `BackupDone`, `Refused{login-required}` (no
  owner), `unknown`, `forbidden`. Record bytes untouched; a put never links; `BackupDelete` drops the link; a link
  by another account moves it; at most 64 linked backups per account (Proposal). No passkey prompt: a browser keeps
  its passkey record's id and write entropy in its sealed key store (`backup-keys`, from b4 on), the recovery record's
  are in the devices list; a signed-in device links at "Link to my account", after a backup or code write, and once
  per record and account per session. A passkey backup made before b4 is linked at its next use. The links live in
  `accounts/links.json` (`backups`), written by the hub.
- **Decision 6:** an account deletion deletes its linked backups in the hub's step with its rooms (ADR k68q note
  2026-12-15 (b4)).
- **Decision 7:** unchanged in substance; "which backup ids an account holds" is now a stored fact, also for a
  passkey record never used for a restore.
- Criterion 32's "Start over with an empty cloud space" (b4b, after the customer's answer on the old data): the
  account's `group` link becomes a `room` link after a fresh provider sign-in, nothing is deleted, the browser
  starts a new group (revises ADR 0040 decision 9's Proposal that a browser cannot start one). File-level guide:
  the b4 pre-build pass.

## Note 2026-12-15 (`yccg-cloud` PR b4a, architect security review)

- **The recovery member's role, option not taken in b4a:** a keyring role "may AddMember only" (no `RemoveMember`,
  `DeleteRoom`, `SetRole`, `NewEpoch`). A restore needs only to add the new browser to the group and, when no device
  is online, to the workspaces; such a role would keep a holder of the code from removing the person's devices,
  deleting rooms, starting an epoch or replacing the code. Not taken in b4a because it changes the keyring format (a
  new role every replica must replay, a dqvc feature level) and the relay's admission, and because today only admins
  add, so the recovery member must be an admin for the case "all devices lost". Recorded as the debt entry "The
  recovery member is a group admin"; the security document §8 lists what the admin role allows.
- **Restore sessions:** every client session a restore builds (the group's and each workspace's in each pass) takes
  its seeds from `restore_session_seeds` (HKDF-SHA-256, info `"curvyo-restore-seeds-v1" ‖ room ‖ session number`)
  over the page's 64 fresh bytes, so no two share a seed; the group session in a restore never renews the group key.
- **Backup reads carry no ticket:** a read needs no login, so the app sends none, and the server does not learn the
  account of a record id at read time. Writes, deletes and links keep the ticket.

## Note 2026-12-16 (`yccg-cloud` PR b4b, architect pre-build pass; Frage bg64 A)

- **Decision 2 / criterion 30, "an account links one device group"** now reads "one **current** device group". At
  "Start over with an empty cloud space" every link the account holds (its group, its rooms, its backup records) is
  marked old (`links.json` `"old": true`) and the browser's new group becomes the current one by an ordinary
  genesis and `Link{group}`. The old links form the account's **old cloud space**: counted to its quota, deleted
  with the account or by "Delete old cloud space" (fresh sign-in), never turned back into current links.
- **Frage n3zg A applies to old groups unchanged:** a connection naming an old group whose keyring lists it acts
  for the account, so old devices keep working until the old space is deleted. Relay rules: `Link{group}` for an
  old group of the same owner is `linked-account`, `Link{room}` for an old room `done` without a change; a genesis
  by an unticketed connection whose owner comes from an old group is linked old; a `BackupLink` leaves an old link
  as it is. What a ticketed connection of an old device adds is current (the relay cannot tell its group).
- Residual: a stolen old-group device acts for the account after Start over until "Delete old cloud space"
  (the person no longer holds an admin key of the old group to remove it). Security document §8.

## Note 2026-12-23 (`yccg-cloud` slice d): the machine link

`Link` gains the kind `machine` (wire value 3, relay protocol 6; **corrected 2026-12-24**, review S7:
this note first said 2, which is `room` since protocol 4, `frame/codec.rs` `LinkKind::tag`): an admin of a room acting for
account A links an unlinked room, or turns A's `room` link, into a `machine` link; anything else
answers `linked-room`. A proven member of a machine-linked room whose owner is enabled is admitted
acting for that owner without a ticket, after the grace too, so an enrolled connector (which never
signs in) keeps working on a login-required cloud (criterion 86); no other room kind gets this, so
b2's rule that collaborators sign in after the grace stands. A disabled owner refuses the room
`account-disabled` as before. `accounts/links.json` format 2 writes the kind word `machine` (a
file without one is written as format 1); data directory format 5 (ADR rz9m note 2026-12-23). The
relay sends the owner's display name (`Owner` frame) only in machine-linked rooms (ADR m3wr note
2026-12-23).
