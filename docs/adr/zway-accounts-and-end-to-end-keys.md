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
