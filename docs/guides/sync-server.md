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
the hop from the proxy to it never leaves the computer. A `public_url` setting is not needed yet.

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
- Nothing else: no config file, no database, no other service.
- Exactly one server process per data directory (one replica).

Configuration, flag wins over environment:

| Flag | Environment | Default |
|---|---|---|
| `--listen <address:port>` | `CURVYO_SYNC_LISTEN` | `127.0.0.1:8787` |
| `--data <directory>` | `CURVYO_SYNC_DATA` | `/data` |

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

Build by hand from the repository root (Docker or Podman):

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
```

`200` once the startup scan is done and the data directory is writable, `503` otherwise. The
start output names the listen address, the version and, for a loopback address, "only this
computer can use this cloud".

In both Curvyo apps, set the server address to the proxy's `wss://` address (`cloud.example.org`
is read as `wss://cloud.example.org:443`). On the computer that runs the server, `localhost:8787`
works without a proxy (read as `ws://localhost:8787`).

## Data, backup and restart

Everything the server stores is in the data directory: one subdirectory per room (the room id in
hex) with `keyring.log`, `log` and `snapshot`. To back it up, stop the server and copy the
directory; starting the server on the same directory restores every room. The apps keep the
complete document in their own `.curvyo` files, so losing the server loses no document.

The log goes to stdout and holds lifecycle lines only (listening, startup scan, shutdown); no
client address and no message body.

## Later: Kubernetes

The same image runs unchanged: one replica (`replicas: 1`, `strategy: Recreate`), a
`PersistentVolumeClaim` mounted on `/data`, `securityContext.fsGroup: 65532`, readiness and
liveness probes `httpGet /healthz` on port 8787, and either a TLS sidecar in the same pod (the
containers of a pod share one loopback, so the server keeps `127.0.0.1:8787`) or an ingress
terminating TLS that forwards WebSocket upgrades to a server you started with an explicit
`CURVYO_SYNC_LISTEN`; in the second case the hop from the ingress to the pod is yours to encrypt
(a mesh with mTLS, an encrypted cluster network such as Cilium or Calico with WireGuard).
