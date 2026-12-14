# Running curvyo-sync-server on a local VM

The relay of cooperative editing (ADR 0031 decision 11, `specs/0092-cooperative-editing`
criteria 35 to 39). It stores only sealed bytes and keyring entries; it never sees a document.

The server speaks plain HTTP and WebSocket and never does TLS itself. **No unencrypted data
leaves a computer** (ADR 7xv5, requirement R-SYS-015): the Curvyo apps open a plain `ws://` or
`http://` address only on their own computer (`localhost`, `127.0.0.1`, `::1`) and use `wss://`
everywhere else. So the server listens on loopback by default, and a cloud that other computers
use needs a TLS proxy in front of it (the sections below). With one computer you need no proxy.

## Upgrading from a plain LAN address

Until now the desktop app could use a relay on a LAN address over plain `ws://`, and the server
listened on every address by default (`0.0.0.0:8787`). Both ended with the transport rule:

- **The server now listens on `127.0.0.1:8787` unless you set another address.** Nothing on
  another computer can reach it until you put a TLS proxy in front or name an address yourself.
- **A typed `ws://192.168...` address is refused** in every Curvyo app with "Not encrypted:
  Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss://
  address." A bare `host:port` or `host` is read as `wss://` (port 443 when you give none).
- **A plain address that a device stored before the update is never dialled.** My devices and each
  affected workspace show "Not encrypted: this server's address must change" with **Change
  address...**. On every device, enter the cloud's `wss://` address once. The app first connects
  to it and checks that it holds the device group's room (or the workspace's) with the keyring
  the device holds, and only then rewrites the address; if you typed another server or made a
  typo, nothing changes and no room is created there. Rooms, keys, members and local documents
  stay as they are and sync resumes without pairing again.

What you do on the server's side, for a LAN box with a TLS proxy on the same computer (Caddy
here; any proxy that forwards WebSocket upgrades works):

```text
cloud.example.org {
	reverse_proxy 127.0.0.1:8787
}
```

Caddy gets a certificate by itself for a public name. For a name only your LAN knows, use
`tls internal` and install Caddy's root certificate on every device, because the apps check the
certificate against the operating system's trusted roots. The server keeps `127.0.0.1:8787`:
the hop from the proxy to it never leaves the computer. Set `public_url` to the proxy's address and
`trusted_proxies = ["127.0.0.1/32"]` as [Behind a proxy](#behind-a-proxy) shows.

**Setting another listen address is your deliberate statement.** If you start the server with
`--listen 0.0.0.0:8787` (or any other address, in the flag or in `CURVYO_SYNC_LISTEN`), it simply
listens there: no refusal, no extra setting, no warning at start. The hop from your proxy or
ingress to the server is then **your responsibility**: keep it on one host or in one pod (a
sidecar), or put it inside a service mesh with mTLS, or on an encrypted cluster network. Curvyo
cannot check this. An observer on an unencrypted hop sees sealed room records, but also cleartext
HTTP: session cookies, OpenID callback parameters and relay tickets in transit (security
document §12.3, exception X5). The same holds for `metrics.listen` once it exists.

## What it needs

- One open TCP port (default 8787) and one writable data directory (default `/data`).
- Nothing else: no database, no other service. A settings file is optional.
- Exactly one server process per data directory (one replica); a second process on the same
  directory is refused (the lock file `<data>/lock`).

## First start and what it prints

```text
curvyo-sync-server --data /srv/curvyo
```

prints, one line each:

```text
curvyo-sync-server: listening on 127.0.0.1:8787
curvyo-sync-server: version 0.1.0
curvyo-sync-server: No public URL set: login and discovery are off.
curvyo-sync-server: web app /usr/share/curvyo-cloud/web
curvyo-sync-server: new data directory, format 3
curvyo-sync-server: startup scan done: 0 rooms, 0 backups, room quota 2000000000 bytes, total quota off
```

With `public_url` set the third line is `public URL https://cloud.example.org`, and a line about
discovery follows the web app line (see [Finding the cloud](#finding-the-cloud)). Without a web app
of the server's own version the fourth line reads `no web app of version 0.1.0 in <directory>:
browsers get a notice, devices keep syncing` (see [The web app](#the-web-app)). A data directory
of an older relay (rooms but no `curvyo-data.toml`) prints `data directory opened as is, format 3`:
the server adds only the marker file and the lock file and changes nothing else. A directory
written by a newer Curvyo cloud is refused ("this data directory was written by a newer Curvyo
cloud (format n)") before the server listens, and nothing in it is written.

### Upgrading the data directory (format 1 or 2 to 3)

This version writes data directory format 3. It declares, beside what format 2 declared (the
directory `tombstones/` and the file `accounts/accounts.json` with the instance settings), the
accounts inside `accounts/accounts.json`, the file `accounts/sessions.json` and the file
`accounts/audit.log`, the directory `accounts/` with mode `0700` and those three files with mode
`0600`. Each is created at its first write; nothing is created at the start. A directory marked
`format = 1` or `format = 2`, as the earlier cloud versions left it, is migrated at the start,
under the lock: the server rewrites the marker `curvyo-data.toml` to `format = 3` and nothing else
(no room file, tombstone or settings file is rewritten, copied or added; no mode is changed) and
prints `data directory migrated from format 1 to format 3: only its marker was rewritten` (or
`from format 2`). There is no copy to take first and nothing to run. An `accounts/` directory and
an `accounts.json` of format 2 get their modes (`0700`, `0600`) when this version first writes
them. **The step is one way:** a server of an earlier version refuses a format 3 directory
("written by a newer Curvyo cloud (format 3)") rather than ignore an account or a login setting it
does not know, so to go back to an earlier version restore a copy of the directory taken before
the upgrade. A directory of a format above 3 is refused by this version in the same way.

## Settings

Every setting can be given in a TOML settings file (`--config <file>` or `CURVYO_SYNC_CONFIG`) or
as an environment variable `CURVYO_SYNC_<KEY>` (`limits.record_burst` is
`CURVYO_SYNC_LIMITS_RECORD_BURST`); `--listen`, `--data` and `--discovery` are also flags. A flag wins over the
environment, the environment over the file, the file over the default. An unknown key in the
file is refused at start; the keys of later slices (`log_level`) are not known yet.
The file holds process settings only; nothing in it is a secret (a provider's client secret is a
file the file names, see [OpenID providers and admins](#openid-providers-and-admins)).

| Key | Default | Meaning |
|---|---|---|
| `listen` | `127.0.0.1:8787` | Where the server listens. Any address you set is used as it is (see above for the hop). |
| `data` | `/data` | The data directory. |
| `public_url` | none | The `https://` address people use, without a path (`https://cloud.example.org`); `http://` only for `localhost`. Without it only this computer can use the cloud, and login and discovery are off. |
| `web` | `web/` beside the executable | The web app's directory (the frontend build, with its `version.txt`). The image sets `/usr/share/curvyo-cloud/web`. |
| `name` | the host of `public_url`, else `Curvyo cloud` | The cloud's name in `/.well-known/curvyo-cloud`, 1 to 64 characters. Anyone who reaches the cloud reads it; the machine's own host name is never used. |
| `discovery` | `true` | Whether a cloud with a `public_url` announces itself on the local network (see [Finding the cloud](#finding-the-cloud)). `true` or `false`. |
| `trusted_proxies` | none | Addresses or networks (`127.0.0.1/32`, `10.0.0.0/8`) of your proxies. Only from these is `X-Forwarded-For` read; from anywhere else it is ignored. |
| `limits.unauthenticated_per_source` | `16` | Connections one address (an IPv6 address: its /64) may hold before it is admitted to a room; pairing and backup connections count too. |
| `limits.unauthenticated_total` | `512` | The same over all addresses. |
| `limits.admission_ms` | `10000` | Time from connect to admission; the connection is closed within it (checked every second). |
| `limits.failed_proofs` | `30` | Failed admission proofs per address within the window before it is refused. |
| `limits.failed_proof_window_ms` | `60000` | That window. |
| `limits.refusal_ms` | `60000` | How long such an address is refused. |
| `limits.records_per_second` | `100` | Records a room may store per second. |
| `limits.record_burst` | `1000` | Records a room may store in a burst above that rate. |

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

### OpenID providers and admins

Two tables of the settings file, read from the file only (no environment variable, no flag), name the
OpenID providers people sign in with and who is an admin. People sign in from the web app this
cloud serves (Share tab, "Account"); the desktop app signs in in a later release. Without an
`[[oidc]]` entry nothing changes: no account route, no account file, no new start line.

```toml
[[oidc]]
id = "keycloak"                       # [a-z0-9-], 1 to 32 characters, unique; at most 16 providers
name = "Keycloak"                     # the button's text, 1 to 64 characters
issuer = "https://id.example.org/realms/main"   # https; http only for localhost; no query or fragment
client_id = "curvyo"
client_secret_file = "/etc/curvyo/keycloak.secret"  # the secret alone in a file; one trailing newline is cut
scopes = ["openid", "profile"]        # optional; "openid" comes first when missing
email_domain = "example.org"          # optional: only a verified e-mail of this domain signs in; adds "email" to the scopes
group_claim = "groups"                # optional: the claim that lists a person's groups
allow_group = "curvyo-users"          # optional: only members of this group sign in; needs group_claim

[[admin]]
provider = "keycloak"
subject = "f81d4fae-7dec-11d0-a765-00a0c91e6bf6"   # or: group = "curvyo-admins" (needs the provider's group_claim)
```

A wrong entry stops the start with exit code 2 and names the key and the provider, never the secret:
`[[oidc]] keycloak: cannot read client_secret_file /etc/curvyo/keycloak.secret (permission denied)`,
`[[oidc]] keycloak: issuer must be https (http only for localhost)`, `[[admin]] names provider "kc",
which no [[oidc]] entry defines`. Keep the secret file readable by the server's user only.

The start prints one line about it after the startup scan: `login off; OpenID provider keycloak is
configured (admin settings set login optional turns sign-in on)`, `login optional; sign-in with
keycloak`, `login off: sign-in needs an https public_url (it is not set)`, or `login off: no OpenID
provider is configured`; with a provider and no `[[admin]]` entry it adds `no admin named: nobody is
admin; name one in an [[admin]] entry and restart`. Admin rights are computed at each sign-in from
the `[[admin]]` entries and nothing else; a change of the file takes effect at the next restart.

Login is **off** until you turn it on, and it stays off while no provider is configured or
`public_url` is not `https://` (`/.well-known/curvyo-cloud` shows the login in force):

```text
curvyo-sync-server admin settings set login optional --data /srv/curvyo   # Login is now optional.
curvyo-sync-server admin settings set login off --data /srv/curvyo        # Login is now off.
curvyo-sync-server admin settings set create_on_first_login on --data /srv/curvyo
curvyo-sync-server admin accounts --data /srv/curvyo
curvyo-sync-server admin identities --data /srv/curvyo
```

`--data <directory>` goes after the words of the command (`admin identities --data /srv/curvyo`);
before `admin` the command is refused. Leave it out when the data directory is the default `/data`
(the examples below do), and use the directory the server runs on otherwise.

`set login optional` is refused with `Login stays off: configure an OpenID provider first.` or
`Login stays off: sign-in needs an https public_url.` (exit 1). `create_on_first_login` (off by
default): with it on, a person who passes the provider's e-mail domain and group filters gets an
account at the first sign-in; with it off only the people named in an `[[admin]]` entry do.
`admin settings` lists the login (with the login in force in brackets when it differs) and this
setting; `admin accounts` lists the accounts (id, provider, name, first and last sign-in day, admin,
live sessions; no e-mail, group or token is stored); `admin identities` lists the last 20 refused
sign-ins of the last 24 hours with their subjects, kept in memory only. A cloud holds at most 10,000
accounts. Every settings change is one line in `accounts/audit.log`.

### Signing in: the first admin, two providers, what the cloud keeps

**Naming the first admin.** Nobody is admin until an `[[admin]]` entry names them, and a provider
tells the cloud who someone is only when they sign in, so the first admin is named in two rounds.
The cloud has no first-run form, no default account and no password to guess.

1. Register the cloud at the provider as a confidential client with the **exact** redirect address
   `https://cloud.example.org/api/oidc/callback` (your `public_url` plus `/api/oidc/callback`; no other
   redirect address is ever sent), write the `[[oidc]]` entry and the secret file, and start the
   server. With no `[[admin]]` entry it prints `no admin named: nobody is admin; name one in an
   [[admin]] entry and restart`.
2. `curvyo-sync-server admin settings set login optional --data /srv/curvyo`, then sign in once from the web app. With
   `create_on_first_login` off (the default) and nobody named, the cloud refuses the sign-in and shows
   a four-character reference (`K7QD`).
3. `curvyo-sync-server admin identities --data /srv/curvyo` lists the refused sign-ins of the last 24 hours, newest
   first, with that reference, the reason, the display name and the **subject**. Copy the subject of
   the row with your reference into `[[admin]] subject` and restart the server (admin names are read
   at start). The list is kept in memory only and a restart forgets it, so read it before the restart.
4. Sign in again: the account is created and the Account block shows "Admin". The reference is all a
   person sees on a refusal, so a stranger learns nothing about your rules.

If you already know the subject (in Keycloak it is the user's ID in the admin console), name it in the
file before the first start and skip rounds 2 and 3. Never copy a subject from a display name: the
name is chosen by the person at the provider, the subject is what the provider vouches for.

**By group instead of by subject.** An `[[admin]]` entry with `group = "curvyo-admins"` names everyone
the provider lists in that group when they sign in. It needs that provider's `group_claim`, a
top-level claim of the ID token whose value is a string or an array of strings (a claim nested inside
another, such as Keycloak's `realm_access.roles`, is not read). The group is read at each sign-in,
gives that sign-in admin rights for 12 hours (and not past a restart), and is never stored.
`allow_group` uses the same claim to let only a group sign in.

**Keycloak** (settings as its documentation names them; **not run here**): create an OpenID Connect
client with "Client authentication" on and the standard flow only, valid redirect URI exactly
`https://cloud.example.org/api/oidc/callback`, and put the client secret from its Credentials tab
into the secret file. The issuer is the realm's address, `https://keycloak.example.org/realms/main`,
written exactly as the realm's `/.well-known/openid-configuration` names it. For groups add a "Group
Membership" mapper to the client with token claim name `groups`, "Full group path" off and "Add to ID
token" on.

**Authentik** (**not run here**): create an OAuth2/OpenID provider and an application for it, client
type confidential, redirect URI matching the callback above strictly, and an RSA or P-256 signing key
(the cloud accepts RS256 and ES256 only; an HS256 token is refused). The issuer is the one in the
provider's OpenID configuration address (`https://authentik.example.org/application/o/curvyo/`; the
trailing slash is part of it and is kept exactly). Make sure the group claim you name in
`group_claim` is in the ID token (Authentik adds it through a scope mapping; see its documentation).

Both have only been checked against the cloud's own test provider. Run one by hand before you rely on
it and report what differs. The OpenID Foundation conformance plan was not run.

**What the cloud keeps about an account.** In `accounts/accounts.json`: the provider's id and issuer,
the **subject**, the display name (`preferred_username`, else the subject, at most 64 characters and
255 bytes, without control and direction-changing characters, set at the first sign-in and never
updated) and the day of the first and of the last sign-in. In `accounts/sessions.json`: the SHA-256
of each session token, the account, the hour of the last use and, for an admin, until when. In
`accounts/audit.log`: one line per sign-in, account creation, sign-out, refusal, failure, throttle and
settings change, with the time, the account id, the provider id and the address of the browser.
**Kept nowhere:** e-mail address (it is read only when `email_domain` is set, to compare its domain,
and dropped), groups, picture, any other claim, the access token, the refresh token, the ID token,
the authorization code, the session token itself (only its hash) and the client secret. A sign-in
never touches rooms, keys or documents.

**Sessions.** A session ends after 7 days without use, after 30 days in all, by Sign out, or by Sign
out everywhere (every session of the account). The session cookie is `__Host-curvyo-session`
(`HttpOnly`, `Secure`, `SameSite=Strict`); the cookie of a sign-in under way, `__Host-curvyo-oidc`,
lives 10 minutes. The cloud limits sign-ins per address: 30 starts a minute, and after 50 failed
callbacks in a minute the address must wait 2 seconds, doubling up to 15 minutes; the person sees
"Try again in N minutes".

**What a sign-out or a change at the provider does.** Sign out ends the cloud's session only; the
provider's own session stays (the page says "You are still signed in at Keycloak."), so on a shared
computer sign out at the provider too. A user who is disabled, removed from a group or signed out at
the provider keeps their cloud session until it ends by itself or by Sign out everywhere: the cloud
never calls the provider after the sign-in. If the provider is unreachable, signed-in people keep
working and nobody new can sign in until it answers: a sign-in start asks the provider again each
time and tells the person at once that it cannot be reached. Removing a provider's `[[oidc]]` entry
ends the sessions of its accounts at the next restart (the accounts stay on disk); a new sign-in
while a browser holds a session replaces that session.

**The admin forgot who they are, or the provider is gone.** Nothing locks you out of the cloud: rooms,
pairing and sync never need a sign-in. To stop offering sign-in, on the server's computer run
`curvyo-sync-server admin settings set login off --data /srv/curvyo`. Every account route then answers 404 and the
Account block leaves the web app at its next check; accounts and sessions stay on disk for when you
turn it on again. If the provider is gone for good, also remove its `[[oidc]]` entry. To name another
admin, let that person try to sign in, read `admin identities` and follow the first-admin steps.

**Rotating the audit log.** The server never rotates `accounts/audit.log`. Rename it
(`mv accounts/audit.log accounts/audit.log.1`): every event opens the file anew, so the next event
starts a fresh file with mode `0600` and nothing is written to the renamed one. No test renames it;
the rule follows from how each line is appended (`accounts_store::append_audit`).

## Finding the cloud

The desktop app (Linux; other systems follow with the connector's discovery) lists the clouds on the
same network under "Connect to a Curvyo cloud" in the Share tab, by name and address, so nobody
types the address. A browser cannot find a cloud: the web app that the cloud serves shows its own
address and a QR code instead.

A cloud announces itself through Avahi (DNS-SD over multicast DNS) **only when `public_url` is set
and `discovery` is on** (the default). The announcement is one service of type
`_curvyo-cloud._tcp` at the port of the public URL (not the server's own port), with exactly four
text records:

| Record | Content |
|---|---|
| `txtvers` | `1` |
| `proto` | the newest relay protocol the server speaks |
| `name` | the setting `name`, else the host of `public_url` |
| `url` | the `public_url`, `https://...` |

Nothing else: no user, device, document or machine state. Multicast DNS is not encrypted: everyone
on the same network can read these four records, and next to them Avahi publishes, in its own
records that Curvyo does not control, the host name and the addresses of the computer and the
announced port; that is everything a listener learns (security document §12.3 X2, confirmed by the
customer on 2026-12-09). The app shows a found cloud's name without control and bidirectional
formatting characters, next to the address it will use. A cloud with no
`public_url` announces nothing, and neither does one whose `public_url` is `http://localhost`
(another computer cannot use it): the start line says so. The app never contacts a found cloud
until the maker confirms its name and address, and then only reads `/.well-known/curvyo-cloud` over
`https`; it never changes an address already stored for My devices or a workspace (that is "Change
address...").

The start line names what is announced, for example:

```text
curvyo-sync-server: discovery: announcing _curvyo-cloud._tcp as "Workshop" at https://cloud.lan (port 443), with txtvers, proto, name and url
```

Without D-Bus or without Avahi the server prints one line `advertise-unavailable: Avahi is not
running` (or `no D-Bus: ...`) and runs on; it never starts the Avahi daemon and does not retry.
Turn announcing off with `discovery = false` (or `CURVYO_SYNC_DISCOVERY=false`, or `--discovery
false`).

**In a container or Kubernetes** the announcement needs the host's system D-Bus and the host's
network: run the container with `--network host` and the host's D-Bus socket
(`-v /run/dbus/system_bus_socket:/run/dbus/system_bus_socket`), with Avahi running on the host. On
the usual bridge network there is no multicast to the LAN and no Avahi in the container, so the
server logs `advertise-unavailable` and the maker types the address. A Kubernetes pod is not on the
workshop's network at all: the example in `proxy-examples/kubernetes/cloud.toml` sets
`discovery = false`, and the maker types the cloud's address. The hand-built image contains no
Avahi.

## The web app

The server serves the Curvyo web app on the same port and origin as the relay: `GET /` with a
WebSocket upgrade is the relay (stored addresses keep working), any other `GET` is a file of the
`web` directory. Build it from the repository root and put `frontend/dist` where `web` points:

```text
cd frontend && npm ci && npm run build
sudo mkdir -p /usr/share/curvyo-cloud && sudo cp -r dist /usr/share/curvyo-cloud/web
```

The build writes `version.txt`; the server serves the files only when it names the server's own
version. Otherwise every page shows one notice ("No web app of version 0.1.0 is installed on this
server. Devices keep syncing. The operator installs it as the guide describes.") and the relay
works on. Files are read from disk per request; no directory is listed and no path leaves the
directory (links included). The server's user must not own the `web` directory or be able to
write in it (in the image it belongs to root, the server runs as 65532). Every answer carries a content security policy that lets the page load
and connect to its own origin, plus exactly one other: `https://models.curvyo.org` in `connect-src`,
where the AI steps of Adjust (Remove background, Upscale, Denoise) download their model when the
maker runs one (a `GET` with no cookie and no referrer; that host sees the IP address, the time,
which model and the user agent, never a document). No fonts, scripts or telemetry from anywhere
else, `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`; with an
`https://` `public_url` also `Strict-Transport-Security: max-age=31536000` (never
`includeSubDomains` or `preload`: the domain is yours). `/.well-known/curvyo-cloud` tells the apps
the cloud's name, its relay protocols, whether login is on (off for now) and the `public_url`.

Where a browser may open it:

- **On the server's own computer**, `http://localhost:8787` (also `127.0.0.1` and `[::1]`) works
  without a proxy: browsers treat these addresses as secure, and the bytes never leave the computer.
- **On any other computer, only through the TLS proxy** at its `https://` address. A browser needs
  a secure context for the key store and passkeys and cannot open `ws://` from an `https` page;
  the desktop app on another computer needs the proxy too (it refuses `ws://` to anything but
  `localhost`). The machine's plain LAN address `http://<address>:8787` answers nothing, because
  the server listens on loopback.
- A page opened over plain `http://` on a LAN address (a proxy set up without TLS) shows "This
  cloud needs https for browsers." with a link to [Behind a proxy](#behind-a-proxy).
- When `public_url` names another address than the one the browser opened, the page says "This
  cloud's address is cloud.example.org." with **Open it there**, because pairing binds the
  address text.

On the cloud's own origin the Share tab shows the cloud's address read-only, with a Copy button.

## Behind a proxy

The server never does TLS. A cloud that other computers use runs behind a reverse proxy or an
ingress that terminates TLS; the tested files are in
[`proxy-examples/`](proxy-examples/). Every example keeps the server on its loopback default and
puts the proxy where loopback reaches it:

| Example | Files | When | Trade-offs |
|---|---|---|---|
| Caddy on a LAN box | `caddy/Caddyfile` (`tls internal` for a `.lan` name), `caddy/Caddyfile.public` (ACME for a public name), `compose/caddy.yaml` | one small machine in the workshop | the least to write; a `.lan` name needs Caddy's root certificate on every device once |
| nginx on the host | `nginx/curvyo-cloud.conf`, `compose/nginx.yaml` | you run nginx already | certificates are yours to renew (certbot) |
| traefik v3 on the host | `traefik/traefik.toml`, `traefik/curvyo-cloud.toml`, `compose/traefik.yaml` | you run traefik already | ACME built in; `forwardedHeaders.trustedIPs` lists only hops in front of traefik |
| Kubernetes with a TLS sidecar | `kubernetes/` (`kubectl apply -k`) | a cluster with cert-manager and ingress-nginx | the recommended cluster layout: TLS all the way into the pod; a certificate renewal needs a rollout |

All of them use the server settings of `proxy-examples/cloud.toml`:

```toml
listen = "127.0.0.1:8787"
public_url = "https://cloud.example.org"
trusted_proxies = ["127.0.0.1/32"]
```

What each example does, and what any other proxy must do (ADR 49wc decision 8):

- pass `Upgrade` and `Connection: upgrade` on `GET /` (nginx: `proxy_http_version 1.1` and the two
  `proxy_set_header` lines); Caddy and traefik do it by themselves;
- not buffer or cap WebSocket messages (the relay takes messages up to 64 MiB); nginx's
  `client_max_body_size 64m` is for plain HTTP requests;
- an idle timeout of at least 60 s (300 s in the examples); the apps send a `Ping` every 2 s;
  traefik v3's 60 s default read deadline on the entry point is switched off
  (`readTimeout = "0s"`), because it can cut a WebSocket however often it pings;
- pass `Origin` unchanged, and set `X-Forwarded-For`.

**Forwarded headers.** The server reads only `X-Forwarded-For`, and only from a proxy listed in
`trusted_proxies`; the client is the right-most entry that is not itself a listed proxy.
`Forwarded`, `X-Real-IP`, `X-Forwarded-Proto` and `X-Forwarded-Host` are never read: scheme and
host come from `public_url`. With a proxy on the same host, in the same network namespace or pod,
list `127.0.0.1/32`; in Kubernetes add the ingress controller's pod range. A proxy that is not
listed makes every client count as the proxy's address.

**The hop.** Each example keeps the hop from the proxy to the server on loopback: the proxy on the
same host, in the server's network namespace (`network_mode: "service:cloud"`), or as a sidecar in
the server's pod. A compose file with the proxy on a bridge network is not an example: that hop
would leave the namespace in clear. Setting another `listen` address is your deliberate statement,
and encrypting the hop is then your responsibility (see the upgrade section above).

**Kubernetes.** The server listens on `127.0.0.1:8787` in the pod; an `nginx-unprivileged` sidecar
terminates TLS on 8443 with a certificate cert-manager issues from a cluster-internal CA; the
ingress re-encrypts to it and checks that certificate (`backend-protocol: "HTTPS"`,
`proxy-ssl-verify: "on"`); a NetworkPolicy admits only the ingress controller; one replica,
`strategy: Recreate`, a `ReadWriteOnce` volume. The probes run `curvyo-sync-server healthcheck`
inside the container (the server is not reachable on the pod address); a startup probe gives the
startup scan up to 10 minutes before the liveness probe counts. The NetworkPolicy admits only the
ingress controller's pods, and trusting the controller's pod range in `trusted_proxies` is safe
only while that policy is enforced. ingress-nginx adds its own `Strict-Transport-Security` header, by
default with `includeSubDomains`; apply `kubernetes/ingress-nginx-hsts.yaml` to the controller's
ConfigMap so that the browser gets `max-age=31536000` only (found by the first run of the example
against a real ingress, 2026-12-12). nginx reads the
certificate at start, so a renewal needs a rollout (a reloader such as Stakater Reloader, or a
scheduled `kubectl rollout restart`). With a service mesh that does mTLS for both the ingress and
the pod you may instead set `listen = "0.0.0.0:8787"` and run no sidecar: that hop is then yours
(above). Metrics, once they exist, go through a second TLS port of the sidecar.

**Cookies and HSTS, for the day accounts exist.** Nothing sets a cookie yet. When login comes, its
cookies are `Secure`, `HttpOnly`, `Path=/`, without `Domain`, with the `__Host-` prefix; that works
behind the proxy because the browser sees `https`. Login needs an `https://` `public_url`. HSTS is
sent from the moment `public_url` is `https://`; serve the cloud on a name you will keep on https.

The examples are checked in the gate (they parse, and they keep the hop and the headers above) and
run against the real proxies by the nightly workflow `.github/workflows/proxy-examples.yml`.

## What the operator can and cannot see

| The server and its operator see | They never see |
|---|---|
| room ids, member public keys and the whole keyring (roles, membership changes, invite ids and expiries) | the content of any record, snapshot or presence message |
| record sizes and times, envelope headers (kind, epoch, key id, signer) | names of documents, devices or workspaces |
| connection times and counts, and client addresses (in memory for the limits; never logged or stored) | the pairing code, any key |
| that passkey backups exist, their sizes and times | what a backup holds |
| anyone who reaches the address: the cloud's `name`, protocols, login mode and `public_url` (`/.well-known/curvyo-cloud`), the web app's version | anything stored |

The full list, per file and per party, is the security document
(`docs/security/cloud-cryptography-and-data.md` §5 and §6).

## Option A: the static binary

On the build machine (Linux, from the repository root):

```text
rustup target add x86_64-unknown-linux-musl
cargo build --release --locked -p curvyo-sync-server --target x86_64-unknown-linux-musl
scp target/x86_64-unknown-linux-musl/release/curvyo-sync-server vm:/usr/local/bin/
```

The binary is statically linked and runs on any x86-64 Linux VM. On the VM, as a systemd
service (`/etc/systemd/system/curvyo-sync-server.service`):

```text
[Unit]
Description=Curvyo sync relay
After=network-online.target

[Service]
ExecStart=/usr/local/bin/curvyo-sync-server --data /var/lib/curvyo-sync
DynamicUser=yes
StateDirectory=curvyo-sync
Restart=on-failure
KillSignal=SIGTERM
TimeoutStopSec=15

[Install]
WantedBy=multi-user.target
```

```text
sudo systemctl daemon-reload
sudo systemctl enable --now curvyo-sync-server
journalctl -u curvyo-sync-server -f
```

## Option B: the container image

Build by hand from the repository root (Docker or Podman), after building the web app
(`cd frontend && npm run build`; the image copies `frontend/dist` to `/usr/share/curvyo-cloud/web`):

```text
docker build -f curvyo-sync-server/Dockerfile -t curvyo-sync-server .
docker volume create curvyo-sync-data
docker run -d --name curvyo-sync --restart unless-stopped \
  -v curvyo-sync-data:/data curvyo-sync-server
docker logs -f curvyo-sync
```

The image keeps the server's default: it listens on `127.0.0.1:8787` inside the container, so
nothing outside reaches it. Run the TLS proxy in the server's network namespace (Docker
`--network container:curvyo-sync`, compose `network_mode: "service:cloud"`) and publish the
proxy's port on the server container. Only if you want another container or host to reach the
server directly, add `-e CURVYO_SYNC_LISTEN=0.0.0.0:8787` and `-p 8787:8787`: that is the
deliberate statement above, and the hop is then yours to encrypt.

The image runs as the distroless `nonroot` user (uid 65532). A named volume is writable as is;
for a bind mount, give the host directory to that user first
(`sudo chown 65532:65532 /srv/curvyo-sync`). `docker stop` sends SIGTERM; the server closes every
socket with code 1012 and exits within 10 s, and the apps reconnect on their own.

## Check it

```text
curl -i http://127.0.0.1:8787/healthz
curvyo-sync-server healthcheck    # the same question, for images without curl; exit code 0 when ready
```

`healthcheck` takes the same settings as the server (`--config`, `--listen`, the environment) and
asks its listen address (a wildcard one on loopback). `200` with `ok` once the startup scan is done and the data directory is writable, `503`
otherwise; it says nothing else (no version, no counts). A full or read-only disk keeps the
server up: devices are told "the server cannot store" (`Nack`), reads go on, and the next write
tries again.

In both Curvyo apps, set the server address to the proxy's `wss://` address (`cloud.example.org`
is read as `wss://cloud.example.org:443`). On the computer that runs the server, `localhost:8787`
works without a proxy (read as `ws://localhost:8787`).

## Data, backup and restart

Everything the server stores is in the data directory: one subdirectory per room (the room id in
hex) with `keyring.log`, `log` and `snapshot`, the format marker `curvyo-data.toml`, the lock
file `lock`, the directory `tombstones/` once a room was deleted, the directory `accounts/` (mode `0700`, with `accounts.json`, `sessions.json` and `audit.log`, mode
`0600`, each created at its first write) once the instance settings were changed, and, while the server runs, the socket file `admin.sock` (a
backup of the directory does not need it). The data directory's path is at most 92 bytes long (83
with the admin socket's private directory): the admin socket is a file in it, and a Unix socket's
path is at most 107 bytes. A longer path stops the start with `bind <path>: path must be shorter
than SUN_LEN`. To back it up, stop the server and copy the
directory; starting the server on the same directory restores every room. The apps keep the
complete document in their own `.curvyo` files, so losing the server loses no document.

The log goes to stdout and holds lifecycle lines only (listening, version, public URL, data
directory, startup scan, a failed store write, shutdown); no client address and no message body.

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
```

Add `--data <directory>` (or `--config <file>`) after the words of the command when the server's data
directory is not the default `/data` (`admin rooms --data /srv/curvyo`; before `admin` it is refused); in a container: `docker exec <container> curvyo-sync-server admin rooms`.

- `admin rooms` prints a header and one line per room, newest activity first: the room id, its size,
  record count, device count and last activity (UTC, `2026-12-09 14:02`).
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

## Kubernetes

See [Behind a proxy](#behind-a-proxy) and `proxy-examples/kubernetes/`.
