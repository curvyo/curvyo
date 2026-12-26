# Operating a Curvyo cloud

The container image, compose and Kubernetes, upgrades, every setting, backup and restore, metrics,
logs, quotas and room deletion, the hardening checklist, and what the operator can and cannot see
(`specs/yccg-cloud` criterion 106). Installing the server on a LAN and putting a TLS proxy in front
of it are in [the server guide](sync-server.md); accounts are in [Cloud accounts](cloud-accounts.md).

## Option B: the container image

The image is built for amd64 and arm64 with an SBOM and build provenance; the licences are in
`/licenses` (`LICENSE`, and `THIRD-PARTY.tsv` with every crate and its licence). There is never a
`latest` tag. What is published depends on the tag (customer decision of 2026-12-26, Frage qa5n B):

- **Pre-release, today's way to a published image.** A tag `v<version>-rc.<n>` pushes
  `ghcr.io/curvyo/curvyo-sync-server:<version>-rc.<n>` (for example `1.0.0-rc.1`) as one multi-arch
  image, and nothing else: no `:<major>.<minor>` tag, so a pre-release never moves the tag of a full
  release. It is marked as a pre-release by the image label `org.curvyo.release-channel=pre-release`
  and the same annotation on the image index; the registry has no pre-release flag of its own, so
  the `-rc.` in the tag is what you see in the package list. Pull it with
  `docker pull ghcr.io/curvyo/curvyo-sync-server:1.0.0-rc.1`; pin that exact tag in your compose file
  and expect changes between candidates.
- **Full release, blocked for now.** A full `v<version>` tag builds and tests both images, but pushes
  nothing while a release blocker stands: `scripts/check_release_blockers.py` fails while
  `deny.toml` ignores RUSTSEC-2023-0071 (`rsa` through `openidconnect`; ADR k68q decision 8: no
  release ships while that ignore is present). The run attaches the image as an OCI archive
  (`curvyo-sync-server-<version>.oci.tar`; `docker load -i` it) instead. Once the ignore is removed
  the same tag pushes `:<version>` and `:<major>.<minor>` by itself.

To build it yourself from the repository root (Docker with buildx, or Podman), with
`cargo-zigbuild` and `cargo-deny` installed:

```sh
(cd frontend && npm run build:wasm && npm run build)
scripts/cloud-image-context.sh amd64
docker build -f curvyo-sync-server/Dockerfile -t ghcr.io/curvyo/curvyo-sync-server:0.1 target/cloud-image
```

Run it with a read-only root and a named volume:

```sh
docker volume create curvyo-sync-data
docker run -d --name curvyo-sync --restart unless-stopped --read-only \
  -v curvyo-sync-data:/data ghcr.io/curvyo/curvyo-sync-server:0.1
docker logs -f curvyo-sync
```

The image keeps the server's default: it listens on `127.0.0.1:8787` inside the container, so
nothing outside reaches it. Run the TLS proxy in the server's network namespace (Docker
`--network container:curvyo-sync`, compose `network_mode: "service:cloud"`) and publish the
proxy's port on the server container. Only if you want another container or host to reach the
server directly, add `-e CURVYO_SYNC_LISTEN=0.0.0.0:8787` and `-p 8787:8787`: that is the
deliberate statement above, and the hop is then yours to encrypt.

The image runs as the distroless `nonroot` user (uid 65532) and has a health check
(`curvyo-sync-server healthcheck`; `docker ps` shows `healthy`, and `unhealthy` once `/data` cannot
be written). A named volume is writable as is;
for a bind mount, give the host directory to that user first
(`sudo chown 65532:65532 /srv/curvyo-sync`). `docker stop` sends SIGTERM; the server closes every
socket with code 1012 and exits within 10 s, and the apps reconnect on their own.

## Compose

`docs/guides/proxy-examples/compose/caddy.yaml` starts the published image with Caddy in the
server's network namespace: the server listens on `127.0.0.1:8787`, the root is read-only, the data
is the volume `cloud-data`, the settings file `config.toml` next to it is mounted read-only at
`/etc/curvyo-cloud/config.toml` (the admin and a commented provider block), and the provider's client
secret is a compose secret (`/run/secrets/oidc-client-secret`). Ports 80 and 443 are published on
the `cloud` service, which owns the namespace. `nginx.yaml` and `traefik.yaml` are the same with the
other proxies.

```sh
cd docs/guides/proxy-examples/compose
docker compose -f caddy.yaml up -d
docker compose -f caddy.yaml exec cloud /curvyo-sync-server healthcheck
```

## Kubernetes

See [Behind a proxy](sync-server.md#behind-a-proxy) and `proxy-examples/kubernetes/`.

## Upgrade and downgrade

Stop the server (`docker stop`, SIGTERM) and start the new version on the same data directory. A
newer server migrates an older data directory at its first start, under the lock, as below; an
older server refuses a newer directory instead of ignoring what it does not know. Take a backup
first ([Backup and restore](#backup-and-restore)); going back is described at the end of the next
section, and where it says "restore a copy taken before the upgrade" that is this backup.

### Upgrading the data directory (format 1, 2, 3 or 4 to 5)

This version writes data directory format 5. Format 3 declared, beside what format 2 declared
(the directory `tombstones/` and the file `accounts/accounts.json` with the instance settings),
the accounts inside `accounts/accounts.json`, the file `accounts/sessions.json` and the file
`accounts/audit.log`, the directory `accounts/` with mode `0700` and those three files with mode
`0600`. Format 4 adds what a room of the cloud's workspaces stores: in a room's `log` the record
kinds 2 and 3 (an update or an asset of one stream, with the stream's 16-byte tag before the
envelope), and in a room's directory `snapshots/<tag>` (one stream's snapshot, in the format of
`snapshot`), `staged/<tag>/` (the parts of a stream's snapshot being uploaded) and
`blobs/<tag>` (a thumbnail, as its sealed envelope). The server reads none of them: tags are
opaque numbers and every envelope is sealed on the devices. Each is created at its first write;
nothing is created at the start, and a room nobody writes tagged data to keeps exactly the files
of format 3. Format 5 adds one word to `accounts/links.json`: the link kind `machine`, a
connector's machine room whose members act for the account that linked it (so a connector keeps
working on a cloud that requires a login, after the grace too). A links file that holds a machine
link is written as `"format": 2`; one without keeps `"format": 1` and its bytes. Nothing else
changes; no file is created at the start.

A directory marked `format = 1` to `format = 4`, as the earlier cloud versions left it, is
migrated at the start, under the lock: the server rewrites the marker `curvyo-data.toml` to
`format = 5` and nothing else (no room file, tombstone or settings file is rewritten, copied or
added; no mode is changed) and prints `data directory migrated from format 4 to format 5: only its
marker was rewritten` (a directory of the first cloud slices:
`data directory migrated from format 1 to format 5: only its marker was rewritten`; one of format 2
or 3 likewise). There is no copy to take first and
nothing to run. An `accounts/` directory and an `accounts.json` of format 2 get their modes
(`0700`, `0600`) when this version first writes them.

**Going back.** A server of an earlier version refuses a format 5 directory ("written by a newer
Curvyo cloud (format 5)") rather than ignore data it does not know. As long as no connector's room
is linked as a machine (`accounts/links.json` has `"format": 1` or does not exist), the directory
is still a format 4 directory: stop the server, write `format = 4` into `curvyo-data.toml`, and
start the earlier version. Once a machine link is written, restore a copy taken before the upgrade,
or remove the machine links by hand and write `"format": 1` (the connectors of those rooms are then
refused after the grace on a cloud that requires a login); a server of format 4 does not start on
a links file of format 2 ("the links file has format 2, this build reads 1"). For a format 4
directory going back to format 3: as long as no device has
written tagged data (no room has a `snapshots/`, `staged/` or `blobs/` directory and no `log`
holds a record of kind 2 or 3), the directory is still a format 3 directory: stop the server,
write `format = 3` into `curvyo-data.toml`, and start the earlier version. Once tagged data is
written, restore a copy of the directory taken before the upgrade; the earlier version cannot read
a log with tagged records. Devices of Curvyo versions before protocol 5 are refused (`protocol`)
by a room that holds tagged data, so they show "needs a newer Curvyo" rather than see part of a
workspace. A directory of a format above 5 is refused by this version.

## Settings

Every setting can be given in a TOML settings file (`--config <file>` or `CURVYO_SYNC_CONFIG`) or
as an environment variable `CURVYO_SYNC_<KEY>` (`limits.record_burst` is
`CURVYO_SYNC_LIMITS_RECORD_BURST`); `--listen`, `--data` and `--discovery` are also flags. A flag wins over the
environment, the environment over the file, the file over the default. An unknown key in the
file is refused at start; an instance setting (`login`, `room_quota`, `total_quota`, `grace_days`,
`grace_end`, `create_on_first_login`) in the file is refused with "set this in the admin view",
because it lives in the data directory (see [Room size, quotas and the admin
command](#room-size-quotas-and-the-admin-command)). `curvyo-sync-server --help` prints this table's
keys, variables and defaults.
The file holds process settings only; nothing in it is a secret (a provider's client secret is a
file the file names, see [OpenID providers and admins](cloud-accounts.md#openid-providers-and-admins)).

| Key | Environment | Default | Meaning |
|---|---|---|---|
| `listen` | `CURVYO_SYNC_LISTEN` | `127.0.0.1:8787` | Where the server listens. Any address you set is used as it is (see above for the hop). |
| `data` | `CURVYO_SYNC_DATA` | `/data` | The data directory. |
| `public_url` | `CURVYO_SYNC_PUBLIC_URL` | none | The `https://` address people use, without a path (`https://cloud.example.org`); `http://` only for `localhost`. Without it only this computer can use the cloud, and login and discovery are off. |
| `web` | `CURVYO_SYNC_WEB` | `web/` beside the executable | The web app's directory (the frontend build, with its `version.txt`). The image sets `/usr/share/curvyo-cloud/web`. |
| `name` | `CURVYO_SYNC_NAME` | the host of `public_url`, else `Curvyo cloud` | The cloud's name in `/.well-known/curvyo-cloud`, 1 to 64 characters. Anyone who reaches the cloud reads it; the machine's own host name is never used. |
| `discovery` | `CURVYO_SYNC_DISCOVERY` | `true` | Whether a cloud with a `public_url` announces itself on the local network (see [Finding the cloud](sync-server.md#finding-the-cloud)). `true` or `false`. |
| `log_level` | `CURVYO_SYNC_LOG_LEVEL` | `info` | How much the log says: `error`, `warn`, `info` or `debug` (see [Logs](#logs)). Another word is refused at start naming the key. |
| `trusted_proxies` | `CURVYO_SYNC_TRUSTED_PROXIES` | none | Addresses or networks (`127.0.0.1/32`, `10.0.0.0/8`) of your proxies. Only from these is `X-Forwarded-For` read; from anywhere else it is ignored. |
| `limits.unauthenticated_per_source` | `CURVYO_SYNC_LIMITS_UNAUTHENTICATED_PER_SOURCE` | `16` | Connections one address (an IPv6 address: its /64) may hold before it is admitted to a room; pairing and backup connections count too. |
| `limits.unauthenticated_total` | `CURVYO_SYNC_LIMITS_UNAUTHENTICATED_TOTAL` | `512` | The same over all addresses. |
| `limits.admission_ms` | `CURVYO_SYNC_LIMITS_ADMISSION_MS` | `10000` | Time from connect to admission; the connection is closed within it (checked every second). |
| `limits.failed_proofs` | `CURVYO_SYNC_LIMITS_FAILED_PROOFS` | `30` | Failed admission proofs per address within the window before it is refused. |
| `limits.failed_proof_window_ms` | `CURVYO_SYNC_LIMITS_FAILED_PROOF_WINDOW_MS` | `60000` | That window. |
| `limits.refusal_ms` | `CURVYO_SYNC_LIMITS_REFUSAL_MS` | `60000` | How long such an address is refused. |
| `limits.records_per_second` | `CURVYO_SYNC_LIMITS_RECORDS_PER_SECOND` | `100` | Records a room may store per second. |
| `limits.record_burst` | `CURVYO_SYNC_LIMITS_RECORD_BURST` | `1000` | Records a room may store in a burst above that rate. |
| `metrics.listen` | `CURVYO_SYNC_METRICS_LISTEN` | none | Where the metrics endpoint listens (see [Metrics](#metrics)); unset: off, no port open. Used as it is, loopback or not, without a warning; set `127.0.0.1:9090` unless a scraper elsewhere reads it through your proxy or mesh. |
| `metrics.token_file` | `CURVYO_SYNC_METRICS_TOKEN_FILE` | none | A file holding the token a scrape sends as `Authorization: Bearer <token>` (16 to 4096 bytes of text without spaces). Required with `metrics.listen`; one without the other is refused at start. |
| `oidc.<n>.id` | `CURVYO_SYNC_OIDC_<N>_ID` | none | The n-th provider's id (`[[oidc]]` `id`, see [OpenID providers and admins](cloud-accounts.md#openid-providers-and-admins)); `n` from 1 to 16. |
| `oidc.<n>.name` | `CURVYO_SYNC_OIDC_<N>_NAME` | none | Its button text. |
| `oidc.<n>.issuer` | `CURVYO_SYNC_OIDC_<N>_ISSUER` | none | Its issuer. |
| `oidc.<n>.client_id` | `CURVYO_SYNC_OIDC_<N>_CLIENT_ID` | none | Its client id. |
| `oidc.<n>.client_secret_file` | `CURVYO_SYNC_OIDC_<N>_CLIENT_SECRET_FILE` | none | A file holding its client secret (the secret itself is never a setting). |
| `oidc.<n>.scopes` | `CURVYO_SYNC_OIDC_<N>_SCOPES` | none | Its scopes, comma-separated (`openid,profile`). |
| `oidc.<n>.email_domain` | `CURVYO_SYNC_OIDC_<N>_EMAIL_DOMAIN` | none | Its e-mail domain filter. |
| `oidc.<n>.group_claim` | `CURVYO_SYNC_OIDC_<N>_GROUP_CLAIM` | none | Its group claim. |
| `oidc.<n>.allow_group` | `CURVYO_SYNC_OIDC_<N>_ALLOW_GROUP` | none | Its group filter. |
| `admin.<n>.provider` | `CURVYO_SYNC_ADMIN_<N>_PROVIDER` | none | The n-th admin's provider (`[[admin]]` `provider`); `n` from 1 to 64. |
| `admin.<n>.subject` | `CURVYO_SYNC_ADMIN_<N>_SUBJECT` | none | Its subject. |
| `admin.<n>.group` | `CURVYO_SYNC_ADMIN_<N>_GROUP` | none | Or its group. |

**Whenever a proxy runs on the same host or in the same pod, set
`trusted_proxies = ["127.0.0.1/32"]`** (and `::1` if it connects over IPv6). Without it every
client is counted as the proxy's address and shares one address's limits; the server warns about
this at start when `public_url` is `https://` and no proxy is listed.

```toml
# /etc/curvyo/cloud.toml
listen = "127.0.0.1:8787"
data = "/srv/curvyo"
public_url = "https://cloud.example.org"
trusted_proxies = ["127.0.0.1/32"]
```

## Data, backup and restart

Everything the server stores is in the data directory: one subdirectory per room (the room id in
hex) with `keyring.log`, `log` and `snapshot` (and, in a room with tagged data, `snapshots/`, `staged/`
and `blobs/`, see [format 4](#upgrading-the-data-directory-format-1-2-3-or-4-to-5)), the format marker `curvyo-data.toml`, the lock
file `lock`, the directory `tombstones/` once a room was deleted, the directory `accounts/` (mode `0700`, with `accounts.json`, `sessions.json` and `audit.log`, mode
`0600`, each created at its first write) once the instance settings were changed, and, while the server runs, the socket file `admin.sock` (a
backup of the directory does not need it). The data directory's path is at most 92 bytes long (83
with the admin socket's private directory): the admin socket is a file in it, and a Unix socket's
path is at most 107 bytes. A longer path stops the start with `bind <path>: path must be shorter
than SUN_LEN`. The apps keep the complete document in their own `.curvyo` files, so losing the
server loses no document.

### Backup and restore

Back the data directory up while the server serves, into an empty directory outside it:

```sh
curvyo-sync-server admin backup /backup/2026-12-23 --data /srv/curvyo
```

```text
Backing up 20 rooms (1.4 GB) to /backup/2026-12-23 while serving
Backup written: 20 rooms, 1.4 GB, consistent at 2026-12-23 14:02:11 UTC
```

The copy is consistent at the moment the server took it (each room as it was between two of its
writes, the accounts files as they were then); what devices write afterwards is not in it. The
server creates the directory if it is missing (its parent must exist), with mode `0700` and every
file `0600`, as the data directory. It refuses a directory that is not empty (`/backup/2026-12-23
is not empty. Choose an empty directory.`) and one inside the data directory (`... is inside the
data directory. Choose a directory outside it.`); a failure prints `Could not write
/backup/2026-12-23: <cause>. The data directory is unchanged.` Every refusal and failure exits
with code 1. While it copies, the server keeps hard links to the copied files in
`backup-cut.<n>/` inside the data directory (no extra space; removed when the copy ends, and at
the next start after a crash).

The copy writes `backup-unfinished` first and the format marker `curvyo-data.toml` last: a backup
that was interrupted (a full disk, a stop of the server, which abandons a running backup) has no
marker, and a server refuses to start on it (`this directory is an unfinished backup, not a data
directory; take the backup again`). A server older than this one does not know the rule; never
start one on an unfinished copy.

**Restore** is starting a server on the copy (on a fresh machine, copy the directory there first,
keeping its modes): nothing says "restored", and the devices come back without pairing again.
A device that holds more than the copy (it wrote after the backup) uploads a fresh snapshot of what
it holds when it reconnects, so those writes come back too; a write that no returning device holds
is lost. A device that was paired after the backup is not in the copy's keyring and must be added
again. Restore only onto a stopped server's directory or an empty one.

A copy taken before a connector's member list changed (a Rotate credentials, a removal, another
owner's enrolment) serves the older list: the apps of the group carry the heads they accepted in their
devices list and refuse it, and the connector refuses it too (`Rollback`), so every device shows
that connector as "Not verified" and sends it nothing. This is the check working, not a fault of the
copy: the way out is **Remove** on the connector in the app and enrol it again. A running job on a
channel that is already open is not touched.

**After a crash** (a SIGKILL, a power loss) start the server again on the same directory; it needs
no repair. Every write a device was told was stored (its `Ack`) is on disk, because each one is
synced before the answer goes out; a write cut short by the crash was never acknowledged, and the
device sends it again. When the start cut such writes off, it says so in one line with no room id,
`Cut unfinished writes in 2 rooms; they were never acknowledged.` (`event=cut-unfinished-writes`);
otherwise it prints the usual lines, because the server cannot tell a crash from a clean stop.

The copy holds what the data directory holds, the sessions and the audit log included: keep it as
safe as the data directory (anyone with it can read the account names and the session hashes, and
start a cloud with these rooms).

### Resources

100 idle devices on 10 rooms, each sending its `Ping` every 20 s, cost the server under 256 MB of
resident memory and under 5 percent of one core over 10 minutes (criterion 104; the nightly test
`curvyo-sync-server/tests/server_idle_budget.rs` measures the server process's CPU time over all
its threads and its `VmRSS`). Measured on the development machine (amd64, debug build, a 60 s
window): 0.23 percent of one core and 27 MB. The figure for the reference machine, a Raspberry Pi 4
class device, is measured at the release and written here.

### Metrics

Off unless `metrics.listen` is set; then the server opens a second listener there (never the relay
port) and answers `GET /metrics` in the Prometheus text format to a request with `Authorization:
Bearer <token>`, the token being the content of `metrics.token_file`; any other request gets 401 and
no body. Keep it on loopback (`127.0.0.1:9090`) and scrape through your proxy, sidecar or mesh:
the token and the figures cross that hop.

```toml
[metrics]
listen = "127.0.0.1:9090"
token_file = "/etc/curvyo/metrics-token"
```

```sh
curl -H "Authorization: Bearer $(cat /etc/curvyo/metrics-token)" http://127.0.0.1:9090/metrics
```

| Family | Labels | What it counts |
|---|---|---|
| `curvyo_connections` | `kind`: `room`, `pairing`, `backup`, `channel` | open connections now; a connector channel counted once |
| `curvyo_rooms` | none | rooms the server holds |
| `curvyo_stored_bytes` | none | bytes every room stores |
| `curvyo_refusals_total` | `reason`: `used`, `expired`, `not-a-member`, `too-large`, `protocol`, `removed`, `unknown`, `locked`, `busy`, `forbidden`, `rate`, `deleted`, `login-required`, `account-disabled` | `Refused` frames sent since the start |
| `curvyo_nacks_total` | `reason`: `rate`, `store`, `full`, `tagged` | records not stored since the start |
| `curvyo_logins_total` | `result`: `ok`, `refused`, `provider-error` | sign-ins since the start (`provider-error`: the provider answered an error or refused the code) |
| `curvyo_build_info` | `version` | always 1 |

No label holds an id, a name, an address or a document name.

### Logs

The log goes to stdout, one event per line, `key=value` fields: `time` (UTC, RFC 3339, whole
seconds), `level` (`error`, `warn`, `info`, `debug`), `event` (a fixed word), then the event's
fields; most events carry `msg`, the operator's sentence. A value with a space, a quote or an `=` is
quoted, a quote inside it is written `\"`, and a line break `\n`, so one event is always one line.
`log_level` (or `CURVYO_SYNC_LOG_LEVEL`) sets the lowest level written, `info` by default. The
events are lifecycle and failures only: listening, version, settings, web app, data directory,
startup scan, unfinished writes cut at the start, providers, sign-in limits, a failed write (its cause; the file's path only at
`debug`, because a room's path holds its id), account deletions (the account id), shutdown. A
room id (its first 8 hex digits) appears at `debug` only (`event=room-deleted room=3fa9c2d1`); no
level ever has a client address (those are in `accounts/audit.log` only), a secret, a ticket, a
code, a session id, a cookie or a received byte.

## Room size, quotas and the admin command

Every room has a size limit. The default is 2 GB per room (decimal: 2,000,000,000 bytes of
sealed records, the current snapshot and the keyring, as `admin rooms` counts them); the
instance has no total limit until you set one. A device that writes into a room that is full is
told the room is full, keeps its changes and tries again, and every other device keeps syncing
what fits; a snapshot that makes a full room smaller is always accepted, so a full room can compact.
Nothing already stored is ever deleted by a quota, also when you lower it below what a room
holds. A raised quota takes effect at once, without a restart or a new pairing.

The operator's command runs on the computer that runs the server, as the user the server runs as
(or root), through the file `<data>/admin.sock`, which only that user can open (mode 0600). It
never leaves the machine, uses no password and prints ids, sizes, counts and times, never a
document, device or workspace name:

```text
curvyo-sync-server admin rooms
curvyo-sync-server admin delete-room <room id> --confirm <room id>
curvyo-sync-server admin settings
curvyo-sync-server admin settings set room_quota 5GB
curvyo-sync-server admin settings set total_quota off
curvyo-sync-server admin settings set login <off|optional|required>
curvyo-sync-server admin settings set grace_days <days>
curvyo-sync-server admin settings set grace_end <YYYY-MM-DD>
curvyo-sync-server admin accounts
curvyo-sync-server admin disable <account>
curvyo-sync-server admin enable <account>
curvyo-sync-server admin quota <account> <size|none>
curvyo-sync-server admin delete-account <account> [--confirm <account id>]
curvyo-sync-server admin allow <reference>
curvyo-sync-server admin identities
```

Add `--data <directory>` (or `--config <file>`) after the words of the command when the server's data
directory is not the default `/data` (`admin rooms --data /srv/curvyo`; before `admin` it is refused); in a container: `docker exec <container> curvyo-sync-server admin rooms`.

- Long lists are read page by page (500 accounts, 1,000 rooms per page, each reply at most 1 MiB), so `admin accounts`,
  the account argument of `disable`, `enable`, `quota` and `delete-account`, and `admin rooms` work with the 10,000 accounts a
  cloud may hold and with any number of rooms; the exact limits of the socket are in the security document ("The admin
  socket"). The dry run of `delete-account` lists all rooms of the one account in one reply, which holds several thousand
  rooms.
- `admin rooms` prints a header and one line per room, newest activity first: the room id, its size,
  record count, device count, last activity (UTC, `2026-12-09 14:02`) and the display name of the
  account it is linked to (`-` for a room without an account). When a connector's room is listed,
  a CONNECTOR column follows at the right: `online since 2026-12-23 09:14` (UTC) while its
  connector is connected, `offline` otherwise, empty for any other room. A room is a connector's
  when it is linked as a machine room, or on a cloud without accounts once its connector has
  connected since the server started (within a minute of a restart).
- `admin delete-room <id> --confirm <id>` deletes a room as an admin of it would (see
  [Deleting a room](#deleting-a-room)): the confirmation has to be the room id again, a mismatch is
  refused by the command itself with exit code 2 and nothing is sent. Done: `Deleted room <id> (412
  MB). Its devices are told when they connect.`; unknown id: `No room <id> on this server.` (exit 1).
- `admin settings` prints the two quotas; `admin settings set room_quota 5GB` answers `Room quota is
  now 5 GB.` Sizes are whole numbers with `kB`, `MB`, `GB` or `TB` (decimal) or plain bytes; a quota
  is at least 1 MB, `total_quota` can be `off`, `room_quota` cannot. The settings are in
  `<data>/accounts/accounts.json` (created at the first change) and survive a restart; the start line
  `startup scan done: ... room quota <bytes> bytes, total quota off|<bytes> bytes` shows what was read.
- Exit codes: 0 done, 1 the server said no or no server runs on that data directory (`No Curvyo
  cloud is running on <data>.`), 2 the command line is wrong.

## Deleting a room

An admin of a room deletes it from the app (the Workspace block of the Share tab, "Delete from
server"). The server then removes the room's directory (`keyring.log`, `log` and `snapshot` with it)
and leaves one empty file, `tombstones/<room id in hex>`, so that nobody who knows the room id can
create the room again; it never removes a tombstone and a tombstone holds nothing but the id. Every
device connected to the room is told it was deleted and a device that was offline is told when it
next connects; each keeps its own copy of the document, which can be shared again as a new room.
The server writes the tombstone first and removes the directory second: if the server stops
between the two, the next start removes the directory before it reads any room, so a deleted room
never comes back. If the server cannot write the tombstone (the data directory is read-only or full) the
deletion fails, the room stays as it was and the requesting app is told the server cannot store. If it can
write the tombstone but not remove the room's directory (that directory is read-only), the deletion
stands: the room is gone from `admin rooms` and refused to every connection at once, its files stay on the
disk until the next start removes them, and the server log names the directory.

## Hardening checklist

- The server listens on loopback (the default); only a TLS proxy in the same host or network
  namespace reaches it, and `trusted_proxies` names only that proxy.
- `public_url` is the `https://` address the devices use; the proxy sends HSTS
  ([Behind a proxy](sync-server.md#behind-a-proxy)).
- The container runs with a read-only root (`read_only: true`, `docker run --read-only`) as uid
  65532, with `/data` the only writable path.
- Client secrets are files readable by the server's user only (`chmod 600`); never a setting.
- The data directory and every backup copy are as sensitive as each other: `0700` directories,
  `0600` files, encrypted storage for the copies.
- Metrics are off unless `metrics.listen` is set; then they need the token and listen on loopback.
- The log level stays `info`; `debug` adds room ids.
- `curvyo-sync-server admin` works only on the machine that runs the server (its socket is `0600`
  in the data directory).

## What the operator can and cannot see

| The server and its operator see | They never see |
|---|---|
| room ids, member public keys and the whole keyring (roles, membership changes, invite ids and expiries) | the content of any record, snapshot or presence message |
| record sizes and times, envelope headers (kind, epoch, key id, signer) | names of documents, devices or workspaces |
| in a room with tagged data (protocol 5): each record's, snapshot's and blob's 16-byte stream tag, so which records belong to the same stream, how many streams a room has and each blob's size; which streams a device fetches and when | what a document stream is (its tag is a hash of the room id and a document id the server does not know), any thumbnail. A workspace room's id is the workspace's id and its list stream's id is the same id, so the server can compute the list's tag and tell list changes (new, renamed, moved and deleted documents and folders, summaries) from document changes, never what they are |
| connection times and counts, and client addresses (in memory for the limits; never logged or stored) | the pairing code, any key |
| on a cloud with accounts: the account names (each account's display name, its provider and subject, in `accounts/`) and the account-to-room link: which rooms each account owns, with their kind (`room`, `group`, `machine`; `accounts/links.json`), as `admin accounts` and `admin rooms` show them | the account's documents, device names or keys, and what its rooms hold |
| that passkey backups and recovery code records exist, their ids, sizes and times, and which account listed them; whether a record is a passkey's or a code's is not stated, but its size and a restore's traffic can hint it | what a backup holds, the recovery code |
| anyone who reaches the address: the cloud's `name`, protocols, login mode and `public_url` (`/.well-known/curvyo-cloud`), the web app's version | anything stored |
| of a connector enrolled in the cloud: its one connection to its machine room (member id, address, a ping every 20 s, its reconnects), which members open channels to it, when, and the sizes of their encrypted messages; the linking account's display name goes only to the members of that machine room | any job, job name, G-code, status or log line, the connector's name or its machines: every frame between an app and the connector is end-to-end encrypted inside its channel |

Since the File tab lists workspaces from the cloud (PR c1), each save also adds one sealed record
to the workspace's room and, at most once per 15 seconds per device, one sealed record to the device
group's room, which carry a workspace's size, time and number of documents. You see those records
as sizes and times like any other; you never see their content. A browser can now make a workspace
room itself (**New workspace**), with no desktop involved: its genesis looks like a desktop's, the
room is linked to the maker's account and counts to the account's quota, and when the cloud is full
the browser says "this cloud is full" and keeps its work. A New workspace that failed after the room
was made and before the browser stored it can leave a room with only its keyring, which counts to the
account until the account (or its old cloud space) is deleted. `admin rooms` shows such a room as a
few hundred bytes with one member. No setting, frame, protocol number or data directory format
changed.

The full list, per file and per party, is the security document
(`docs/security/cloud-cryptography-and-data.md` §5 and §6).
