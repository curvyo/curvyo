# ADR rz9m: Cloud operations: data directory format and upgrade, online backup, metrics, logs and the release image

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slice e (decisions 1 and 9
already in slice a), revised the same day. Not `needs-customer`. Amends on acceptance ADR 0031
decision 11 ("Container", "Storage") by a note there.

## Revision 2026-12-09

- Frage eypw A (answered) and the transport rule (ADR 7xv5): `metrics.listen` follows the server's
  listen rule (decision 5: default loopback, an explicit address is used); the examples keep the
  hop on loopback (decision 7).
- Criterion 14 against the 1-to-2 migration (implementer's open point 6): decision 1 now numbers
  the formats per slice so slice a opens an old directory as is.
- `tombstones/` against the format numbers (implementer's open point 8, 2026-12-09): the room
  deletion of ADR 17n3 ships in slice a (plan task Q3, PR a4), so `tombstones/` gets its own format
  step 2 in a4; accounts become 3 (slice b) and tags 4 (slice c). Rejected: tombstones inside
  format 1 (an a1 binary would open an a4 directory, ignore the tombstones and let a deleted id be
  created again, which breaks "an older server refuses a newer directory"), and room deletion after
  slice c (it moves criterion 12 and the admin socket's `delete-room` three slices for a one-constant
  step).

## Customer answers 2026-12-08

- Frage eypw (open, default A): no `tls/` in the data directory, no TLS metric; the examples run
  the server behind a proxy (decision 7).
- Frage kvpe B: `accounts/` holds no password hash; the OpenID client secret is a file named in
  the config, never in the data directory or a backup.
- The customer asked that everything about encryption and data be documented exactly, for an
  audit: decision 9.
- Frage 183b A with his remark on a later public paid instance of his company: backups, metrics
  and logs below assume no trusted household (no address in logs, metrics without ids).

## Context

The data directory has no version marker; the server opens what it finds. The Dockerfile is
built by hand (amd64, musl, distroless); there is no backup path, no metrics and a 31-line logger.
ADR 17n3 changes the room format, ADR k68q adds `accounts/`. One process owns
the directory (ADR 1zr0 decision 7). Clients hold the full state of every room they sync (Loro),
which a restore can lean on.

### Options: backup

**A. An online backup command that copies a consistent cut** (chosen).
**B. Stop, copy, start.** Rejected: criterion 101 asks for no downtime.
**C. File-system snapshots only** (LVM, ZFS, btrfs). Rejected as the only way: a Pi on ext4 has
none; documented as an alternative.

### Options: metrics

**A. Prometheus text format, hand-written, on a separate address** (chosen; a few counters and
gauges). **B. `prometheus-client` or `metrics` crates.** Rejected: new crates for under 150
lines. **C. A token-protected path on the main port.** Rejected: a second secret to handle; a
local address is one setting.

## Decision

1. **Data directory format.** `<data>/curvyo-data.toml` with `format = <n>`. Absent with room
   directories present: format 1 (today's relay). Absent and empty: new, written as the current
   format. Newer than the binary: refused with "this data directory was written by a newer
   Curvyo cloud (format n)", never opened (criteria 14, 103). (2026-12-09) Formats per change of the
   layout, so each step is the smallest that protects an older binary from a newer directory and no
   binary writes anything its format does not declare:
   - **1**, slice a: today's layout; slice a writes the marker `format = 1` (a new file, nothing
     rewritten) and keeps room files as they are. Criterion 14 holds as written: "opened as is".
     Until format 4 the relay refuses a non-zero stream tag (`Refused{protocol}`); slice a's
     clients send none.
   - **2**, slice a, plan task Q3 (PR a4), the first binary that deletes rooms: adds `tombstones/`
     (ADR 17n3 decision 7), one empty file per deleted room, created at the first deletion. Migration
     1 to 2 rewrites, copies and adds nothing; it exists so that an a1 to a3 binary refuses a
     directory in which a deleted room id must stay refused, instead of letting it be created again.
   - **3**, slice b: adds `accounts/` (ADR k68q). Migration 2 to 3 rewrites nothing and copies
     nothing; it exists so that a binary of slice a refuses a directory whose rooms may need a
     login, instead of serving them without their account rules.
   - **4**, slice c, the first binary that stores tags: records gain the tag, per-stream snapshot
     directories and `blobs/` (ADR 17n3; `tombstones/` is format 2's). Migration 3 to 4 is the
     rewriting step below (criterion 103).
   **Migration** runs at start under the lock, one step per format: each step copies every file it
   rewrites into `<data>/pre-migration/<from>-to-<to>/` first, lists the files it adds there, writes
   the new format number last, and prints what it did. 3 to 4 rewrites each room's `log` with zero
   tags and moves its snapshot parts into the zero-tag stream directory; rooms keep their ids,
   keyrings and devices. A start on format 1 with a format-4 binary runs the steps in order. Downgrade: stop, move the pre-migration files back, delete the listed
   added files, run the old binary; the guide shows the commands. A whole-directory copy before
   migrating (criterion 103's wording) is not made: it doubles the disk need of a large cloud for
   files the migration never touches.
2. **Online backup** (criterion 101). `curvyo-sync-server admin backup <empty directory>` over the
   admin socket. The hub takes a consistent cut in its single task: per room the byte lengths of
   `keyring.log` and `log`, open handles on the current snapshot parts and blobs; the account files
   are copied at the cut. A background task then copies each file up to its cut length, `fsync`s,
   and writes `curvyo-data.toml` last, so an interrupted backup is not a data directory. Writing
   goes on meanwhile. The result **is** a data directory: restore is starting a server on it.
   Clients after a restore: a client whose cursor is past the relay's head (`Welcome{head_seq}` is
   lower than its `since_seq`) uploads a fresh signed snapshot of each stream it holds and re-sends
   keyring entries the relay's heads lack (a rule in `curvyo-sync-core`'s client, tested in the
   simulator). Every record held by at least one returning device comes back; one held by none is
   lost (stated in the guide). A CI test backs up 20 rooms under writes, restores, reconnects three
   clients and compares every document.
3. **Crash safety** (criterion 102) as today: an `fsync` per append before the acknowledgement, the
   startup scan drops torn tails, account files by temp-then-rename. A CI test kills the server
   with SIGKILL under writes of 5 clients and checks every acknowledged record.
4. **Shutdown** (criterion 105) as ADR 0031 decision 11: close with code 1012, finish appends,
   flush the account store, exit within 10 s (today's limit is 8 s).
5. **Metrics** (criterion 98). Setting `metrics.listen` (unset = off; when set, any address
   the operator names is used as it is, the server's rule of ADR 7xv5 decision 5 with no refusal;
   the guide's example uses loopback; in Kubernetes Prometheus scrapes through the TLS sidecar's second port or the
   mesh); answers `GET /metrics` in
   the Prometheus text format: `curvyo_connections{kind=room|pairing|backup|channel}`,
   `curvyo_rooms`, `curvyo_stored_bytes`, `curvyo_refusals_total{reason}`,
   `curvyo_nacks_total{reason}`, `curvyo_logins_total{result}`, `curvyo_build_info{version}`. No room id, user name, address or document data; reasons and
   results are fixed word lists.
6. **Logs** (criterion 99). Standard output, one line per event in `key=value` form with time,
   level and event; setting `log_level` (`error`, `warn`, `info` default, `debug`). Never a secret,
   a token, a code, a password or content; no client address in the log (the audit log of ADR k68q
   is the one place for addresses); room ids only at `debug`.
7. **Release image** (criteria 96, 97). On a `v*` tag a workflow builds the web app, then static
   musl binaries for `x86_64` and `aarch64` with `cargo zigbuild` (a CI tool, not a product
   dependency; `ring`'s C part needs a cross C compiler), and `docker buildx` builds
   `linux/amd64` and `linux/arm64` images with `--sbom=true --provenance=true`, pushed to
   `ghcr.io/curvyo/curvyo-sync-server:<version>`. Base `gcr.io/distroless/static-debian12:nonroot`;
   `USER nonroot`; `/data` the only volume; `/usr/share/curvyo-cloud/web`; `HEALTHCHECK` runs
   `curvyo-sync-server healthcheck` (a subcommand that asks the local `/healthz`; distroless has no
   shell); `/licenses/` holds `LICENSE` and the output of `cargo deny list`. The examples run the
   image with `read_only: true` behind a proxy, as ADR 49wc decision 8 lists them: a compose file
   with Caddy (the LAN box) in the server's network namespace (`network_mode: "service:cloud"`,
   2026-12-09), nginx and traefik files, and Kubernetes manifests (Deployment with
   `replicas: 1` and `strategy: Recreate`, the server on `127.0.0.1:8787` and an nginx TLS sidecar
   in the pod with a cert-manager certificate, a `ReadWriteOnce` volume, a Service, an
   ingress-nginx Ingress re-encrypting to the sidecar, a NetworkPolicy, the config as a ConfigMap
   and the client secret as a Secret mounted as a file; security document §12.5). The image's
   `HEALTHCHECK` and the pod's probes run `curvyo-sync-server healthcheck` (exec), never an HTTP
   probe to the pod address. The image release is an `ops` job, not part of the
   per-PR gate; a smoke job in the gate builds the amd64 image and runs the healthcheck.
   **(Proposal)** The image bakes in no non-loopback default (it keeps the code default
   `127.0.0.1:8787`); the compose and Kubernetes examples set `listen` explicitly (loopback, in the
   server's namespace or pod), so the operator's manifest carries the deliberate statement.
8. **Resource budget** (criterion 104), confirmed with ADR 1zr0 decision 6: 100 idle devices on
   10 rooms under 256 MB resident and under 5 percent of one core over 10 minutes. Measured as
   process CPU time (`getrusage` of the server process, all threads), since a server's work spans
   threads; the CI test runs on amd64 with the same budget; the Raspberry Pi 4 figure is measured
   by the tester at release and recorded in the guide.

9. **The normative security document** (criteria 120 to 123). `docs/security/cloud-cryptography-and-data.md`
   is the one normative description of keys, primitives, labels, byte layouts, stored data,
   visibility, the OpenID flow, the threat model and the known gaps, for the existing sync and this
   epic; no better home existed (`docs/security/` is new). Every statement names its ADR decision
   and its code item; unbuilt parts are marked Planned; code-versus-ADR disagreements are listed,
   never smoothed. **Keeping constants equal to the code:** its Appendix A lists file, constant
   name and the verbatim text of the definition; `scripts/check_docs.py` gains a function
   `security_constants` that finds `const <name>` in each named file (Rust and TypeScript) and
   fails on a missing file, a missing constant or a different text. Because a code-only PR must
   fail too, the code gate (`ci.yml`) also runs `python3 -I scripts/check_docs.py` (a second of
   CI; the docs workflow keeps its own paths filter). A Rust test was rejected: it cannot reach
   private constants of several crates or the TypeScript ones without exporting them for the test.
   Values that have no named constant (an HKDF info string inside a function, a cookie name not
   yet built) are covered by criterion 123's review rule: a PR that changes one updates the
   document. Slice a builds the check; until then Appendix A was compared by hand on 2026-12-08
   (81 rows, no difference).

## Consequences

- Upgrades are forward-only with a recorded way back; the upgrade to format 4 (slice c) rewrites
  every room log once; slices a and b (formats 1 to 3) rewrite nothing.
- Backups need no downtime and restore needs no tool; completeness after a restore depends on
  devices coming back, as for any sync system whose clients hold the data.
- Two new CI jobs (restore and kill tests in the gate; image build on tags) and one CI tool
  (`cargo-zigbuild`); one more step in the gate (the docs check with the constants table).

## Notes 2026-12-11 (`yccg-cloud` PR a1, architect review)

- Decision 1: The marker is read before the lock is taken, so a directory with a newer format is refused before anything is written in it, the `lock` file included, and before the server listens. (The architect's review text said the lock file is still written; the fix differs because the acceptance test of criterion 14 requires a refused directory to stay unchanged.)

## Notes 2026-12-11 (`yccg-cloud` PR a2, architect review)

- Decision 7: The `healthcheck` subcommand is built in a2, ahead of E1a (Kubernetes exec probes).

## Note 2026-12-13 (`yccg-cloud` PR a4, architect pre-build pass)

- Decision 1: format 2 declares, beside `tombstones/`, the file `accounts/accounts.json` holding the
  instance settings only, with an empty `accounts` list (ADR k68q note 2026-12-13). Each is created at
  its first write (the first deletion; the first `admin settings set`); a missing file means the
  defaults. Migration 1 to 2 still rewrites, copies and adds nothing. Format 3 (slice b, B1.0)
  declares accounts inside that file, `accounts/sessions.json` and `accounts/audit.log`; migration 2
  to 3 still rewrites and creates nothing. Why: a quota must survive a restart in a4 (criterion 11),
  and ADR k68q decision 1 already fixes the file of the settings, so writing them there now needs no
  move later. Rejected: `settings.json` in format 2 and a move into `accounts.json` in B1.0 (a
  rewriting step in a migration that otherwise rewrites nothing); writing `accounts/` under format 2
  without declaring it here (no binary writes what its format does not declare). An a1 to a3 binary
  refuses format 2, so it never ignores a quota or a tombstone.

## Note 2026-12-14 (`yccg-cloud` PR b1, architect pre-build pass)

- Decision 1, format 3 exactly: `DATA_FORMAT` becomes 3. It declares, beside format 2, accounts inside
  `accounts/accounts.json`, `accounts/sessions.json`, `accounts/audit.log` (texts in ADR k68q note
  2026-12-14), the directory `accounts/` with mode `0700` and those three files with mode `0600`, each
  created at its first write. A marker of 1 or 2 is migrated at the start, under the lock, by rewriting
  the marker alone (temp file, `fsync`, rename, directory `fsync`); 1 to 3 is that one write, because
  the steps between write nothing else. The start prints `data directory migrated from format <n> to
  format 3: only its marker was rewritten`. A marker above 3 is refused before anything is written. The
  migration changes no mode: an a4 `accounts/` (umask mode) is set to `0700`, and an a4 `accounts.json`
  is replaced by a `0600` file, at the first write of a b1 binary. Every JSON file is written through
  a temporary file created with mode `0600` (a leftover temporary file is removed first, never
  reused) and renamed; a crash leaves the old file or the new one, and a leftover is removed at load.

## Note 2026-12-14 (`yccg-cloud` PR b2, architect pre-build pass)

- Decision 1: data format 3 also declares `accounts/links.json` (mode `0600`, created at the first room link,
  written by the hub; ADR k68q note 2026-12-14 (b2)), and `accounts.json` gains settings and account keys that read
  with defaults when absent. The number stays 3 and nothing is migrated: format 3 was never released (the release
  block of ADR k68q decision 8), so its declaration is fixed at the first release that ships it. A b1 build refuses
  a b2 `accounts.json` as damaged (`required`, unknown keys), which no release can meet.

## Note 2026-12-15 (`yccg-cloud` PR b4, architect pre-build pass)

- Decision 1: `accounts/links.json` gains the `backups` array (ADR k68q note 2026-12-15 (b4)); `backups/<id hex>`
  is unchanged and now also holds recovery-code records, which the server cannot tell from passkey records. Data
  format stays 3 (unreleased), nothing is migrated.

## Note 2026-12-22 (`yccg-cloud` PRs c2 and c3, architect pre-build pass)

- Decision 1, **format 4 rewrites nothing** (corrects "3 to 4 rewrites each room's `log` with zero tags and
  moves its snapshot parts"; **Proposal**): format 4 declares new record kinds instead of a new record head,
  so every format 3 file is already a valid format 4 file:
  - `log`: kinds 0 (update) and 1 (asset) keep `seq u64 ‖ kind u8 ‖ len u32 ‖ envelope [len]` and mean the
    zero tag; kinds 2 (tagged update) and 3 (tagged asset) are `seq u64 ‖ kind u8 ‖ len u32 ‖ tag [16] ‖
    envelope [len]`; any other kind is damage, as today;
  - the zero tag's snapshot stays `snapshot` with staging `snapshot.part/`; a tag's snapshot is
    `snapshots/<tag 32 hex>` (the multi-part file format of `snapshot`), its staging `staged/<tag 32 hex>/`;
  - a blob is `blobs/<tag 32 hex>`, the envelope's bytes, written to a temporary file, `fsync`ed, renamed,
    directory `fsync`ed;
  - each directory is created at its first write.
  Migration 1, 2 or 3 to 4 is the marker alone, under the lock (temp file, `fsync`, rename, directory
  `fsync`), and the start prints `data directory migrated from format <n> to format 4: only its marker was
  rewritten`. No step rewrites a file, so `pre-migration/` is never made; the machinery of decision 1 waits
  for the first step that rewrites. Why: the plan's rewrite of every room's `log` was the riskiest task of
  slice c and bought nothing, since a format 3 binary must refuse a format 4 directory either way (an unknown
  kind would read as a torn tail and be cut off).
- Decision 1, **downgrade from 4**: a format 3 binary refuses the directory (`Newer(4)`). While no tagged
  record, tagged snapshot or blob exists (`snapshots/`, `staged/` and `blobs/` absent and no kind 2 or 3 in
  any `log`), writing `format = 3` back is a safe downgrade (the guide gives the command and the check).
  Afterwards the only downgrade is restoring a copy of the stopped data directory taken before the upgrade
  (the guide says to take it); what was written since is lost on the server, and devices bring back only what
  they still hold (the client rule of decision 2, slice e). The product owner rewords criterion 103 ("first
  copies every file the migration rewrites": none in c; "downgrade means restoring those copies": the copy
  taken before the upgrade). Golden fixtures: `data-dir-format-3/` opened as 4 with every file byte-identical
  but the marker; `data-dir-format-4-tagged/` (one tagged room with records of kinds 0 to 3, two tag
  snapshots, a blob) read back and served; a format 3 binary refused by it.
- Decision 2 (slice e): the online backup copies `snapshots/`, `blobs/` and the `log` cut as for `snapshot`;
  staged parts are not copied.

## Note 2026-12-23 (`yccg-cloud` slices d and e, architect build design)

- Decision 1: **format 5** (slice d) adds `accounts/links.json` format 2 (the link kind `machine`).
  Migration 4 to 5 writes the marker only; downgrade before the first machine link is the marker
  back to 4, after it the copy taken before the upgrade. A format 4 binary refuses a format 5
  directory (exit 2).
- Decision 5: `metrics.listen` comes with `metrics.token_file` (criterion 98's token; the start is
  refused without it when `listen` is set); its own listener; `curvyo_connections{kind="channel"}`
  counts open channels.
- Decision 6: lines `time= level= event= key=value`, `log_level` by file and
  `CURVYO_SYNC_LOG_LEVEL`.
- Decision 7: the release job builds both images on every `v*` tag after `check_release_blockers.py`.
  **Answered 2026-12-26, Frage qa5n B (customer):** a pre-release tag `v*-rc.*` pushes the multi-arch image
  to `ghcr.io/curvyo/curvyo-sync-server:<version>` (version tag only, never `latest`, never `<major>.<minor>`),
  marked pre-release by the label and index annotation `org.curvyo.release-channel=pre-release`, whatever
  the blocker check says; a full `v*` tag pushes only when no blocker stands, so while RUSTSEC-2023-0071 is
  ignored it pushes nothing and attaches the OCI archive to the run, and the push starts by itself once the
  ignore is gone (`specs/yccg-cloud/adrs.md` §e.1). The `Dockerfile` becomes copy-only over the
  `cargo zigbuild` outputs; no `latest` tag.
- Decision 8: the budget test reads `/proc/<pid>/stat` (`utime + stime`) and `VmRSS` of the server
  child process; nightly, Linux only, no new dependency.
Details: `specs/yccg-cloud/adrs.md`, "Slices d and e, build design (2026-12-23)".
