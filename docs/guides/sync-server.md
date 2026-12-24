# Running curvyo-sync-server on a local VM

The relay of cooperative editing (ADR 0031 decision 11, `specs/0092-cooperative-editing`
criteria 35 to 39). It stores only sealed bytes and keyring entries; it never sees a document.

The server speaks plain HTTP and WebSocket and never does TLS itself. **No unencrypted data
leaves a computer** (ADR 7xv5, requirement R-SYS-015): the Curvyo apps open a plain `ws://` or
`http://` address only on their own computer (`localhost`, `127.0.0.1`, `::1`) and use `wss://`
everywhere else. So the server listens on loopback by default, and a cloud that other computers
use needs a TLS proxy in front of it (the sections below). With one computer you need no proxy.

This guide is one of four (`specs/yccg-cloud` criterion 106):

- this one: the server on a LAN or behind a TLS proxy, finding it, the web app, the static binary;
- [Cloud accounts](cloud-accounts.md): OpenID providers, admins, login, the recovery code;
- [The connector through the cloud](connector.md): enrolment, states, rotation, what the cloud sees;
- [Cloud operations](cloud-operations.md): the image, compose, Kubernetes, upgrades, every setting,
  backup and restore, metrics, logs, quotas, the hardening checklist and what the operator can and
  cannot see.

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
document §12.3, exception X5). The same holds for `metrics.listen`.

## What it needs

- One open TCP port (default 8787) and one writable data directory (default `/data`).
- Nothing else: no database, no other service. A settings file is optional.
- Exactly one server process per data directory (one replica); a second process on the same
  directory is refused (the lock file `<data>/lock`).

## First start and what it prints

```text
curvyo-sync-server --data /srv/curvyo
```

prints, one line each (see [Logs](cloud-operations.md#logs) for the form of a line):

```text
time=2026-12-23T14:02:11Z level=info event=listening address=127.0.0.1:8787 msg="listening on 127.0.0.1:8787"
time=2026-12-23T14:02:11Z level=info event=version msg="version 0.1.0"
time=2026-12-23T14:02:11Z level=info event=setting msg="No public URL set: login and discovery are off."
time=2026-12-23T14:02:11Z level=info event=web-app msg="web app /usr/share/curvyo-cloud/web"
time=2026-12-23T14:02:11Z level=info event=data-opened msg="new data directory, format 5"
time=2026-12-23T14:02:11Z level=info event=startup-scan msg="startup scan done: 0 rooms, 0 backups, room quota 2000000000 bytes, total quota off"
```

The sentences below are the `msg` of these lines. With `public_url` set the third line is `public URL https://cloud.example.org`, and a line about
discovery follows the web app line (see [Finding the cloud](#finding-the-cloud)). Without a web app
of the server's own version the fourth line reads `no web app of version 0.1.0 in <directory>:
browsers get a notice, devices keep syncing` (see [The web app](#the-web-app)). A data directory
of an older relay (rooms but no `curvyo-data.toml`) prints `data directory opened as is, format 5`:
the server adds only the marker file and the lock file and changes nothing else. A directory
written by a newer Curvyo cloud is refused ("this data directory was written by a newer Curvyo
cloud (format n)") before the server listens, and nothing in it is written.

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
time=2026-12-23T14:02:11Z level=info event=announce msg="discovery: announcing _curvyo-cloud._tcp as \"Workshop\" at https://cloud.lan (port 443), with txtvers, proto, name and url"
```

Without D-Bus or without Avahi the server prints one line `event=advertise-unavailable msg="Avahi
is not running"` (or `msg="no D-Bus: ..."`) at `warn` and runs on; it never starts the Avahi daemon and does not retry.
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
(above). Metrics go through a second TLS port of the sidecar.

**Cookies and HSTS, for the day accounts exist.** Nothing sets a cookie yet. When login comes, its
cookies are `Secure`, `HttpOnly`, `Path=/`, without `Domain`, with the `__Host-` prefix; that works
behind the proxy because the browser sees `https`. Login needs an `https://` `public_url`. HSTS is
sent from the moment `public_url` is `https://`; serve the cloud on a name you will keep on https.

The examples are checked in the gate (they parse, and they keep the hop and the headers above) and
run against the real proxies by the nightly workflow `.github/workflows/proxy-examples.yml`.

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
