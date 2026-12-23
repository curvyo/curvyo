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
curvyo-sync-server: new data directory, format 4
curvyo-sync-server: startup scan done: 0 rooms, 0 backups, room quota 2000000000 bytes, total quota off
```

With `public_url` set the third line is `public URL https://cloud.example.org`, and a line about
discovery follows the web app line (see [Finding the cloud](#finding-the-cloud)). Without a web app
of the server's own version the fourth line reads `no web app of version 0.1.0 in <directory>:
browsers get a notice, devices keep syncing` (see [The web app](#the-web-app)). A data directory
of an older relay (rooms but no `curvyo-data.toml`) prints `data directory opened as is, format 4`:
the server adds only the marker file and the lock file and changes nothing else. A directory
written by a newer Curvyo cloud is refused ("this data directory was written by a newer Curvyo
cloud (format n)") before the server listens, and nothing in it is written.

### Upgrading the data directory (format 1, 2 or 3 to 4)

This version writes data directory format 4. Format 3 declared, beside what format 2 declared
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
of format 3.

A directory marked `format = 1`, `format = 2` or `format = 3`, as the earlier cloud versions left
it, is migrated at the start, under the lock: the server rewrites the marker `curvyo-data.toml` to
`format = 4` and nothing else (no room file, tombstone or settings file is rewritten, copied or
added; no mode is changed) and prints `data directory migrated from format 3 to format 4: only its
marker was rewritten` (a directory of the first cloud slices:
`data directory migrated from format 1 to format 4: only its marker was rewritten`; one of format 2
likewise). There is no copy to take first and
nothing to run. An `accounts/` directory and an `accounts.json` of format 2 get their modes
(`0700`, `0600`) when this version first writes them.

**Going back.** A server of an earlier version refuses a format 4 directory ("written by a newer
Curvyo cloud (format 4)") rather than ignore data it does not know. As long as no device has
written tagged data (no room has a `snapshots/`, `staged/` or `blobs/` directory and no `log`
holds a record of kind 2 or 3), the directory is still a format 3 directory: stop the server,
write `format = 3` into `curvyo-data.toml`, and start the earlier version. Once tagged data is
written, restore a copy of the directory taken before the upgrade; the earlier version cannot read
a log with tagged records. Devices of Curvyo versions before protocol 5 are refused (`protocol`)
by a room that holds tagged data, so they show "needs a newer Curvyo" rather than see part of a
workspace. A directory of a format above 4 is refused by this version.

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
of each session token, the account, its kind (`browser` or `app`), the time it was made, the hour of the
last use and, for a browser session of an admin, until when (an `app` session never has that). In
`accounts/audit.log`: one line per sign-in, account creation, sign-out, refusal, failure, throttle and
settings change, with the time, the account id, the provider id and the address of the browser.
**Kept nowhere:** e-mail address (it is read only when `email_domain` is set, to compare its domain,
and dropped), groups, picture, any other claim, the access token, the refresh token, the ID token,
the authorization code, the session token itself (only its hash) and the client secret. A sign-in
never touches rooms, keys or documents.

**Sessions.** A session ends after 7 days without use, after 30 days in all, by Sign out, or by Sign
out everywhere (every session of the account). There are two kinds: a **browser** session, kept by the
cookie `__Host-curvyo-session` (`HttpOnly`, `Secure`, `SameSite=Strict`), and an **app** session, made
by a desktop sign-in (next subsection) and kept by the desktop app in the system key store. Both have
the same limits, count together towards the 100 live sessions one account may have, and are listed
and ended in the Account block (**Sessions**, below). The cookie of a sign-in under way,
`__Host-curvyo-oidc`, lives 10 minutes. The cloud limits sign-ins per address: 30 starts a minute, and after 50 failed
callbacks in a minute the address must wait 2 seconds, doubling up to 15 minutes; the person sees
"Try again in N minutes".

**Signing in from the desktop app.** A desktop app can sign in to the cloud too, for what needs an
account: **Link to my account**, starting a device group on a cloud that requires a login, and seeing and
ending the account's sessions. A desktop whose devices are already linked needs no sign-in to sync.
There is nothing to set up: the same `[[oidc]]` providers serve the web app and the desktop, and the
provider needs no second redirect address (the app's own address is never sent to it).

1. In the app's Share tab, under the Server row, the Account block shows **Sign in with <provider>**.
   Pressing it opens the cloud's sign-in in the computer's own browser, so the provider's page is
   never shown by the app. The block shows "Signing in with Keycloak in your browser..." and **Cancel**.
2. After the provider login the cloud sends the browser to a short-lived address on the same computer,
   `http://127.0.0.1:<port>/curvyo-signin?...`, where the app is listening for exactly one request. The
   browser shows one line, "Signed in to cloud.lan. You can close this tab.", and the app is signed in.
3. The app keeps the session in the system's key store (Secret Service, Keychain, Credential Manager),
   under a name that includes the cloud's address. It sends it only to that address, only in an
   `Authorization` header, and never writes it to a file, a log or a web address. After a restart the
   app is still signed in.

If the computer has no key store (a Linux desktop without a secret service), the app says "This
computer has no key store to keep a sign-in. Your devices can still be linked from a browser at
cloud.lan." before it opens any browser, and stays signed out: it never keeps a sign-in in a file or only
in memory. Cancel, or ten minutes without an answer (the life of the cloud's sign-in), closes the
listener; the block shows "Sign-in did not complete. Try again." after the ten minutes. A refusal, a
provider that does not answer and a throttle read as in the web app, with the same reference
(`admin identities`), and the page in the browser says the same sentence.

**What a desktop sign-in can and cannot do.** The session is of kind `app`. It can read who is signed
in, read the account's linked group, fetch the tickets that Link and a new room need, list and end sessions,
and sign out. It never holds admin rights, so the desktop has no **Open cloud admin** (an admin opens the
cloud in a browser), and it has no **Delete my account** (deleting needs a fresh sign-in and returns to the
web app's page, so it is in the browser). A signed-in desktop presents a ticket on every connection to
this cloud's relay, as a signed-in browser does, so signing in alone readmits a desktop that the cloud
refused with "login required" (it connects again within seconds); **Link to my account** makes that last
beyond the session. A cloud's session never goes to another cloud: the app keeps one per cloud address.

**Sessions.** The Account block of a signed-in browser and a signed-in desktop has a **Sessions** row
(closed until opened). It lists the account's live sessions on this cloud, newest use first and this
device's first, each with its kind (**Browser** or **Desktop app**), the day it was made and the day
of its last use ("today", "yesterday" or the date; the cloud keeps the hour of the last use, the app
shows the day). The cloud keeps no address, device name or browser name for a session (see "What the
cloud keeps"), so two desktops differ only by their days. **Sign out** on a row ends that one session at
once; the other device finds out at its next request and shows "Your sign-in has ended." (a desktop
whose group is linked keeps syncing; a session's end closes no connection). This device's row has no button: **Sign out** above it is that act.
**Sign out everywhere** ends every row. More than ten sessions show ten and "Show all".

**Sign out needs the cloud.** A desktop deletes its stored session only after the cloud answered the
sign-out (the same order as the browser). Offline, the sign-out says so and the session stays on this
computer until the device is connected again or the session is ended from the Sessions list of another
device; there is no "forget on this computer" without the cloud.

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
pairing and sync never need a sign-in unless you required one (next section), and then
`admin settings set login optional` lifts the requirement at once. To stop offering sign-in, on the server's computer run
`curvyo-sync-server admin settings set login off --data /srv/curvyo`. Every account route then answers 404 and the
Account block leaves the web app at its next check; accounts and sessions stay on disk for when you
turn it on again. If the provider is gone for good, also remove its `[[oidc]]` entry. To name another
admin, let that person try to sign in, read `admin identities` and follow the first-admin steps.

**Rotating the audit log.** The server never rotates `accounts/audit.log`. Rename it
(`mv accounts/audit.log accounts/audit.log.1`): every event opens the file anew, so the next event
starts a fresh file with mode `0600` and nothing is written to the renamed one. No test renames it;
the rule follows from how each line is appended (`accounts_store::append_audit`).

### Requiring a login, the grace period and linking your devices

By default signing in is optional and a cloud without a login stays open to everyone who can reach
it (a room is created by any device). To close it, the operator requires a login:

```text
curvyo-sync-server admin settings set login required --data /srv/curvyo
```

The answer says what that does to the rooms that exist: `Login is now required. 12 of 40 rooms have
no account; they keep syncing until 2027-01-13 (30 days), then they are refused until an account
links them. Their data stays.` (or `Every room has an account.`). The end of that **grace period** is
the first 00:00 UTC at or after now plus `grace_days` (default 30; `admin settings set grace_days
14`, 0 to 365; a running grace is not moved by it). `admin settings set grace_end 2027-02-01` moves
the end to a day (today or later) while login is required: use it to rescue rooms that are not
linked yet. `admin settings set login optional` ends the requirement at once (`Rooms without an
account sync again.`). Login only turns on with a provider and an `https` `public_url`, as `optional`
does. `admin settings` shows `Login: required (rooms without an account sync until 2027-01-13)`
and `Grace period: 30 days`; the start line says the same.

What a required login means, for the three kinds of device:

- **A browser that is signed in** asks the cloud for a *ticket* (`POST /api/ticket`) before it opens
  the relay socket, and the relay admits it as that account. A ticket is 32 random bytes, valid
  60 seconds and for one connection; the cloud keeps only its SHA-256, in memory, never in a log or
  file, and a restart forgets every ticket (the page asks for a new one). An account holds at most 64
  tickets at once (its oldest goes). A ticket that is used, expired or unknown is refused `login-required`,
  whatever the login mode. The page asks only for its own cloud's relay, never for another one.
- **A device group that is linked to an account.** In the web app, "Link to my account" links the
  signed-in account's device group; from then on every device of that group, desktop or browser,
  acts for that account on its own: it syncs, pairs and **creates rooms (charged to the account)
  with no sign-in, before, during and after the grace period.** Rooms it creates are linked to the
  account at once. A room that is linked is refused to everyone while its account is disabled.
- **A device that is not linked** (a desktop whose device group nobody linked yet, an old app)
  keeps syncing the rooms it already has until the grace ends, cannot create a room, and shows the
  end of the grace; afterwards it is refused ("Login required"), its data stays on the device and in
  the room. **Link before the grace ends**: pair a browser with the desktop, sign in there, press
  "Link to my account". A desktop-only maker who missed it asks the operator for
  `admin settings set grace_end <later day>`. An app from before the relay's protocol 4 is refused
  at once on a required cloud, also during the grace (`Needs a newer Curvyo`). The desktop app
  cannot sign in itself yet (that is a later step); until then a linked group is how it acts.

Linking is one-way in this step (a link ends when its room or its account is deleted) and one
account links at most one device group; a room that belongs to another account answers "linked to
another account" and a second group "this account already links a device group". A backup written
by a device needs its account (a ticket, or a browser's own sign-in: a backup connection proves
no identity) after the grace; reading one never does. Since PR b4a the app sends that ticket with every backup write, delete and link.

**Linking from the app's side.** Open the web app at the cloud's address, sign in (Share tab, Account
block) and press **Link to my account**. It is there only in a browser or a signed-in desktop that is a device
of a device group and only while that group is not the account's, and a member who is not an admin of
the group sees it greyed ("Only an admin device can link My
devices."). The confirm says what the cloud learns (which rooms are yours and their sizes, not what is
in them) and that a device group belongs to one account; Cancel is focused and Link ignores presses
for the first 400 ms. The answer comes in a few seconds and never stops the sync:

- **Done**: the provider line reads `Keycloak · Linked`, the row goes. The app then links every room
  its devices administer too, now and at each later connection (a workspace that another account made
  stays theirs; that answer is silent).
- `Not linked: these devices belong to another account on this cloud. Sign in with that account.`
  The group was linked by someone else.
- `Not linked: this account already has other devices on this cloud. Ask your cloud admin.` One
  account links one device group.
- `Could not link: the cloud could not save it. Try again.` or, after 30 seconds without an answer,
  `Could not link: the server did not answer in time.` (both with Try again).

Every connection of a device names its device group room first, in the browser and in the desktop app;
a browser with a session also fetches a fresh ticket for each socket and presents it instead. A
device that is signed out, or never signed in, connects with the group's name alone. Nothing about
the device group, a ticket or a session is written to a log by the app.

**What a device shows when the cloud refuses it.** Local work never stops: documents open, edit and
save on the device, and what changed waits and is sent when the cloud admits the device again.

| The cloud says | State word (rows, File tab, pill) | Line in My devices (and the workspace) |
|---|---|---|
| a login is required, a browser never signed in | Login required | "This cloud requires a login. Sign in to keep syncing." |
| the same, the browser's session ended | Sign in again | "Your sign-in has ended. Changes wait on this device until you sign in again." and the button **Sign in again** (the provider of the ended session; none known: the focus goes to the Account block) |
| the same, the desktop app | Login required | "This cloud requires a login. Sign in to this cloud and choose Link to my account. Your work stays on this device." |
| the account was disabled | Account disabled | "The cloud admin disabled the account your devices belong to." (a shared workspace of another account: "<name> is closed on this cloud: the account it belongs to is disabled.") |
| the account was deleted (by the cloud admin, by the person, or at the admin command; also while the deletion still runs), or the person deleted their old cloud space | Deleted on the server | "The cloud space of your devices was deleted. Every device keeps its work as local files." with **OK**; after OK this device is alone again and Add device starts a new group |
| the cloud speaks a newer protocol | Needs a newer Curvyo | "This cloud requires a newer Curvyo. Update this app." |

While a **grace period** runs, a device with no owner syncs the rooms it has and shows the day it
ends: a desktop in My devices ("Your devices need an account on this cloud from 13 Jan 2027. Sign in
and choose Link to my account."), a signed-out browser above the provider buttons; from seven days
before the end the line becomes an alert. A device that is linked or signed in never sees it, and it
leaves at the next connection after a link. A refused device asks again when the app starts, when the
window gets the focus and every ten minutes (a link or an Enable elsewhere is found without a press),
never in a loop; a workspace the cloud refused asks again at the same times.

**The way out after the grace.** On the desktop: **Sign in with <provider>** in the Account block (the
browser opens, the page there says "Signed in to cloud.lan. You can close this tab."), then **Link to my
account** and **Link** in the confirm; the state and the line leave by themselves as soon as the desktop
is signed in, because it then presents a ticket on its next connection. The group is the account's for
good after the link, with or without a session. A desktop that has no device group yet on a required
cloud signs in the same way and then starts its group (Add a device, or the switch Sync to my
devices): the new room is made with its ticket and linked to the account at once. No browser is needed;
a browser at the cloud's address (*Join with a device code*, sign in, **Link to my account**) works as
before. Sharing a workspace on a required cloud before that says `This cloud requires a login to add
rooms. Sign in to this cloud. Your work stays on this device.` The operator's way to rescue a desktop-only group is still to move `grace_end` (see above); it is no longer the only one.

**Disabling an account** (the operator, on the server's computer):

```text
curvyo-sync-server admin disable <account> --data /srv/curvyo
curvyo-sync-server admin enable <account> --data /srv/curvyo
curvyo-sync-server admin quota <account> 5GB      # or: none
```

`<account>` is the 32-digit id from `admin accounts` or its first 8 or more digits. `admin
disable` ends the account's sessions and its tickets, closes every connection of the account **within
a second** (browsers by ticket, devices of its linked group, and everybody in its rooms), and answers
`Disabled marc (9c2e41d0). Their sessions ended; these rooms are refused now:` followed by a table of the
rooms (short id, size, last write, members, connections now, and the other accounts whose device
group shares a member with that room). Nothing is deleted: `admin enable` opens the rooms again at
once (sessions do not come back; the person signs in again). A disabled person's sign-in is refused
with a reference and listed as `disabled account` by `admin identities`. `admin quota` limits what
all rooms linked to one account store together (at least 1 MB); a push that would pass it is told
the room is full, nothing is deleted. `admin accounts` shows the STATE of each account; `admin rooms`
shows the account of each room. The audit log has a line for every link, disable, enable and quota change.

A disable ends a stolen device key's open connections and its owner within a second, but it does not stop a
key holder who leaves out the name of the device group: that connection has no owner and still enters the
rooms not linked to the disabled account wherever connections without an owner are admitted (login `off` or
`optional`, or a `required` cloud during the grace period). Only "Remove device" in the group ends that.

**The admin view.** A person your configuration file names as an admin (`[[admin]]`, see above) who signed in
within the last 12 hours finds **Open cloud admin** in the web app's Account block (the page at
`<public URL>/#admin`). It does what the operator's command does, without the server's computer: the
accounts (provider, created, last sign-in, rooms, stored size, quota, state), disable (with the table of
rooms the account's rooms hold, as the command prints it), enable, a quota per account, **Delete** (the admin types
the person's name), the refused sign-ins of the last 24 hours with **Allow**, the switch between login
`optional` and `required` with the grace period (it counts the rooms without an account before you switch),
the room and total quotas and whether accounts are created at the first sign-in. The providers and admins are
shown, never changed: they stay in the configuration file, so nobody can make themselves an admin from the
page. Turning login `off` is the operator's command only, so the page cannot lock its own admin out. An
admin whose 12 hours ended (or after a restart of the server) must sign in again; for everybody else every
`/api/admin` address is the same "not found" as an address that does not exist.

In the app: **Open cloud admin** is a small link in the Account block that only an admin sees; it opens the view in a
new browser tab, so the editor tab keeps its unsaved work and its connections, and the view's tab starts no editor and
no sync connection. Somebody who is no admin, or signed out, who types `/#admin` gets the editor and sees nothing of
the admin. An admin whose 12 hours ended sees only "Admin functions need a sign-in from the last 12 hours." and a
**Sign in with <provider>** button (the provider of the session); after the sign-in the page is the view again. The
same happens when a call is refused while the page is open ("Your admin rights ended. Sign in again."). **Disable**
shows the table of the account's rooms (the 10 largest, then the rest in one line) before it asks; **Delete** asks the
admin to type the person's name. The accounts table keeps working with 10,000 accounts: type in "Find account", or
move between the names with the arrow keys, Home, End, PageUp and PageDown.

**Deleting an account** (the operator, or an admin in the page, or the person in the Account block after
signing in again at the provider):

```text
curvyo-sync-server admin delete-account <account> --data /srv/curvyo
curvyo-sync-server admin delete-account <account> --confirm <the 32-digit id> --data /srv/curvyo
```

Without `--confirm` the command deletes nothing: it prints the table of the account's rooms and the exact
command that deletes (exit 2). With `--confirm` it ends the account's sessions and tickets, closes its
connections, deletes **every room linked to the account** (its device group and every room its devices
created, a shared workspace it created included: the other people in that room lose it too) and then the
account, and answers `Deleted marc (9c2e41d0) and 3 rooms (1.4 GB). Their devices are told when they
connect.` Rooms of other accounts the person was only a member of are not touched. Every device keeps its
own copy of its documents; the person's next sign-in makes a new, empty account. A person deleting their
own account must sign in at the provider again (the provider is asked to, and its answer must say the
sign-in happened within the last 5 minutes and be the same identity); in the web app the Account block has **Delete my account**: the person types their display name, reads how
many rooms and how much data go with it, and presses **Sign in and delete**, which first asks about unsaved changes
of the open project. They come back with "Your account was deleted. Every device keeps its work as local files." or
with the reason nothing was deleted (another account signed in, the provider did not ask again, the provider could
not be reached, the sign-in did not complete). A provider that ignores `prompt=login` and `max_age=0` and sends
an old `auth_time` (or none) makes **Delete my account** always answer "not fresh": for that person the operator's
`admin delete-account` is the way. An admin cannot disable or delete his own account in the admin page (both are greyed
on his row); he uses **Delete my account** like anybody else. If the server cannot delete a room (a full or read-only disk) the account stays, listed with the
state `deleting` (the Accounts table says "Deleting" and offers only Delete, the retry), its rooms are refused `deleted`, which
its devices show at once as "Deleted on the server", and running the command again (or a
restart) finishes it; the start line is `account <id>: deletion finished`. A deleted account's devices
are told their rooms were deleted (a device group's room too: My devices says "The cloud space of your devices was deleted." (a desktop adds "Every device keeps its work as local files."), OK lets the device go of the dead group, and the same words come whoever deleted the account, also while the deletion still runs, and when a person deletes their old cloud space, see "Start over and the old cloud space"); with login `optional` they stay members of other people's rooms
until the admins of those rooms remove them, and on a `required` cloud after the grace period they are
refused until their group is linked to an account again. Every deletion has an audit line
(`account-deleted`, with who did it). The backups linked to the account (see "The recovery code and restoring
your devices") are deleted with it, after its rooms and before the account itself; the dry run lists them as `backup <short id>  <size>` lines and its sentence counts them ("... and 2 backups"). A backup that could not
be deleted keeps the account in state `deleting`, like a room.

**Allowing a refused sign-in.** `admin identities` lists the refused sign-ins of the last 24 hours with the
four-character reference the person was shown. If a person has no account only because your cloud does not
create accounts at the first sign-in, `curvyo-sync-server admin allow <reference> --data /srv/curvyo` (or
**Allow** in the admin view) creates their account (`Allowed K7QD: an account for marc (keycloak) was
created. They sign in again.`) and nothing else changes. It does not override a provider's e-mail domain
or group filter (change the configuration file), a disabled account (`admin enable`) or the limit of 10,000
accounts (delete one first); a reference that is not listed, or was allowed already, answers `No refused
sign-in K7QD in the last 24 hours.` (exit 1).

**Busy cloud.** The part of the cloud that decides sign-ins has a bounded queue (1,024 requests); in a
flood the next requests are answered `503 busy` with `Retry-After: 1` and the page tries again.
The cloud has **no per-source rate limit on `/api`** (known gap, `docs/technical-debt.md`): a stranger who sends
`GET /api/me` or `POST /api/ticket` in a flood can keep that queue full, so sign-ins and tickets answer 503 for as long
as it lasts, while the relay and the devices of a linked group keep syncing. Rate-limit `/api` per source at your
reverse proxy (for example nginx `limit_req` on `location /api/`).

### Start over and the old cloud space

A person who has lost every key of their documents (no passkey, no recovery code, no device) can **Start over with an empty
cloud space** (Share tab, Account, in a browser that holds no device group, behind "Restore my devices", "I have none of these").
It needs the person's display name typed and a fresh sign-in at the provider (the same two checks as **Delete my account**:
a browser session, not the desktop app's; `auth_time` within 300 seconds and the account's own identity). Start over
**deletes nothing**: every room and backup record the account has on your cloud at that moment becomes the account's **old cloud
space**. It stays stored, **keeps counting to the account's quota**, and cannot be opened by that browser or by you. The browser
then founds a new, empty device group, which becomes the account's one current group. Devices of the old group keep working
exactly as before, also on a cloud that requires a login, until the old space is deleted. A repeated Start over adds to the same
old space.

The person deletes the old space with **Delete old cloud space** (Account, from any signed-in browser of the account; again
the typed name and a fresh sign-in). It deletes every old room from the server, **shared rooms for every member** (they keep
their local copies and can share the room again as a new one), and every old backup record, so the old recovery code and passkey
backups stop working. The devices of the old group are told "The cloud space of your devices was deleted. Every device keeps
its work as local files." If some rooms could not be deleted (a full or read-only disk) they stay old and listed and the person
presses again. You cannot do either act for a person; to remove the old rooms yourself use `delete-room` (rooms of an account
are listed in the admin view) or delete the account, which deletes old and current links alike.

What you see and can do:

- **Quota:** the old space counts to the account's storage (`admin accounts` SIZE, the admin view). Start over is refused with
  "Your account's storage on this cloud is full: ..." when the account has a quota and less than 1 MiB (1,048,576 bytes) of it is
  left; the person is told to delete the old space or ask you for more. A quota of 1,000,000 bytes (the smallest you can set) is
  below that, so such an account always gets this answer: set a larger quota (`docs/technical-debt.md`).
- **Audit lines** in `accounts/audit.log`: `start-over account=<id> rooms=<n> backups=<n>` (the number of room and backup links that
  were set aside; written before `accounts/links.json` is), `old-space-deleted account=<id> rooms=<n> backups=<n>` (the first step of
  deleting the old space), and `fresh-signin-refused act=start-over|delete-old account=<id> provider=<id> source=<ip>
  reason=not-fresh|other-account` (the sign-in of either act did not count; nothing changed). A line `start-over` also tells you that,
  and when, a person had no key left.
- **Data:** `accounts/links.json` marks the links of the old space with `"old": true`; the data format stays 3. A server of an
  earlier build refuses that file at start (it knows no `old` key); to go back to an earlier server, restore the data directory from a
  backup made before the upgrade.
- **Cannot:** open an old room or backup, or tell which old room was which workspace. Rooms that were never linked to an account are
  not part of any old space.

### Start in this browser

A person who signs in from a browser and has no device yet (no desktop app) can press **Start in this browser** (Share tab,
Account). It shows only to a browser that holds no device group, on an account that has no device group and no old cloud space. After a
confirm the person signs in at the provider again (a browser session, not the desktop app's; `auth_time` within 300 seconds and
the account's own identity, as for Start over, but no name is typed, because nothing is overwritten). The browser then founds a new device group, is its first
device, and offers to make a recovery code at once. Until the person makes a code, backs up with a passkey or adds another device, only that
browser holds the keys: when its site data is cleared, neither the person nor you can open what it synced.

What you see and can do:

- **Rooms:** one new room linked to the account (`room-linked`), then linked as its device group, with one member. When two browsers of one account
  start at the same moment one of them wins; the other deletes its own empty room (you see its tombstone in `tombstones/`) and shows the person
  "Restore my devices".
- **Audit lines** in `accounts/audit.log`: `fresh-signin-refused act=found account=<id> provider=<id> source=<ip>
  reason=not-fresh|other-account` when the second sign-in did not count; nothing changed then. One that failed at the provider, or was refused as too many attempts, writes
  `signin-failed` or `signin-throttled` like any sign-in. An accepted one writes no line of its own; the founding then writes `room-linked ... kind=room` and `room-linked ... kind=group`.
- **Quota:** it is refused when the account has a quota and less than 1 MiB (1,048,576 bytes) of it is left, as Start over is; the person
  is told to ask you for more. The smallest quota you can set (1,000,000 bytes) is below that.
- **An empty room can stay:** if the page closes or the network drops in the moment between making the room and storing its keys, or the browser that lost the race cannot delete its room, an empty room of
  a few kilobytes stays linked to the account and nobody can open it. The person starts again and gets a new one. Remove the left one with
  `delete-room` if you want to; it goes with the account otherwise.
- **A link cannot start it:** the page asks the server (`POST /api/account/confirmed`) whether this browser's own sign-in confirmed the act, so an
  address such as `https://cloud.example.org/#found=done` sent to a person starts nothing. One exception: opened in the same browser session within 5 minutes of the
  person's own accepted sign-in for this, before the page used it, it finishes what the person asked for. An address with another outcome can show a false line ("You signed in as
  another account. Nothing changed. ..."), but changes nothing. The answer is kept in memory for 5 minutes; after a
  restart of the server in that time the person signs in once more.

### The recovery code and restoring your devices

A person can make **one recovery code** for their device group (Share tab, My devices, "Make a recovery code", in the
browser and in the desktop app). It is 26 characters (128 random bits) shown once and typed again to confirm it was
written down; Curvyo keeps it nowhere. The cloud stores one thing for it: a sealed record under an id derived from the
code (`backups/<id>`, up to 4,096 bytes, the same kind of file a passkey backup is). With the code, a **fresh browser**
(no keys, no device group) can join the person's devices with no other device online ("Restore my devices"; the desktop
app does not restore in this step); the workspaces are added to the browser by the recovery identity the code derives, and
then arrive as after a pairing. A login alone never unlocks anything: signing in shows "Restore my devices" and the three
ways (the code, a passkey, one of the person's devices), and the sentence "Your documents are encrypted. Without a passkey,
your recovery code or one of your devices, they cannot be opened: not by signing in, not by the cloud admin."

What you, the operator, see and can do:

- **See:** that a record exists (its id, its size, its times) and, for a signed-in account that listed it, which account it
  belongs to (`accounts/links.json` `backups`, the audit line `backup-linked account=... backup=...`); `admin accounts` counts
  the bytes in SIZE and `admin delete-account` (dry run) lists the records as `backup <short id>  <size>`; the account itself
  sees the ids and sizes in `GET /api/account`. Whether a record is a recovery record or a passkey backup is not stated, but
  its size and a restore's traffic can hint it; you never see the code. A restore shows in the traffic: a read of a stored
  id, then the recovery member in the group room adding a new device, from one address, so you can tell that and when a
  code was probably used. A record read carries no login ticket, so the read alone names no account.
- **Cannot:** read or open a record, restore anyone, or reset a person's keys. A record that you delete makes its code stop
  working (the app then says "This code does not work on this server"); the person makes a new one from any of their devices.
  Deleting an account deletes its linked records.
- **Limits:** at most 64 backups are listed under one account. A restore reads a record by its id: a code is guessed with
  2^128 attempts, so reads are not rate limited beyond the cloud's per-source connection limits (`limits.unauthenticated_per_source`).
- **No rollback past this version:** `accounts/links.json` gains a `backups` list with the first linked record, and a
  server of an earlier version refuses that file at start (it knows no `backups` key). The data format stays 3; to go back
  to an earlier server, restore the data directory from a backup made before the upgrade.
- **A required login:** a browser that restores signs in first only on a cloud whose login is `required` and past the grace; the
  code is the credential otherwise. The ticket of a signed-in browser also lists the person's passkey backup and recovery
  record under their account (once per session, silently).
- **Removing:** "Remove" in My devices, "New recovery code", and Leave on the last device delete the old record. A device that
  was removed from the group earlier can still delete the current record (a known gap in `docs/technical-debt.md`); the
  code then stops working until the person makes a new one.

Where the code can leak outside Curvyo (the clipboard after Copy, the saved text file) is in the security document, 5.5.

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
| in a room with tagged data (protocol 5): each record's, snapshot's and blob's 16-byte stream tag, so which records belong to the same stream, how many streams a room has and each blob's size; which streams a device fetches and when | what a document stream is (its tag is a hash of the room id and a document id the server does not know), any thumbnail. A workspace room's id is the workspace's id and its list stream's id is the same id, so the server can compute the list's tag and tell list changes (new, renamed, moved and deleted documents and folders, summaries) from document changes, never what they are |
| connection times and counts, and client addresses (in memory for the limits; never logged or stored) | the pairing code, any key |
| that passkey backups and recovery code records exist, their ids, sizes and times, and which account listed them; whether a record is a passkey's or a code's is not stated, but its size and a restore's traffic can hint it | what a backup holds, the recovery code |
| anyone who reaches the address: the cloud's `name`, protocols, login mode and `public_url` (`/.well-known/curvyo-cloud`), the web app's version | anything stored |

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
hex) with `keyring.log`, `log` and `snapshot` (and, in a room with tagged data, `snapshots/`, `staged/`
and `blobs/`, see [format 4](#upgrading-the-data-directory-format-1-2-or-3-to-4)), the format marker `curvyo-data.toml`, the lock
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
  account it is linked to (`-` for a room without an account).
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
