# ADR 49wc: The cloud speaks plain HTTP; TLS is the reverse proxy's; one public URL; discovery through Avahi

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slice a, rewritten the same day
after the customer's direction, revised 2026-12-09 after **Frage eypw A** (answered, below) and the
customer's transport rule ([ADR 7xv5](7xv5-no-unencrypted-data-on-the-network.md)). No longer
`needs-customer` for eypw; the hop from proxy to server was **Frage 4vp1** of ADR 7xv5, answered
2026-12-09 (decision 6 below). Keeps
ADR 0031 decision 11 ("no TLS in the binary") instead of superseding it. Resolves ADR 0070
decision 9's open question on root certificates (native roots, ADR m3wr decision 2). Adds one
crate, `curvyo-dnssd-io` (decision 8), and no dependency to `Cargo.lock`.

## Customer answers 2026-12-09

- Frage eypw (CLOUD-TLS), answered **A**: the server speaks HTTP only; TLS is always the reverse proxy's or
  ingress's. His reasons, translated: a self-signed certificate is a rabbit hole, after it come a
  cert-manager integration and an EST client; nobody has to run a cloud server (with one computer
  you do not need one, and a stand-alone connector can be connected directly); the connector will
  later need the full TLS programme with an EST client anyway. Direction, not this epic: that
  programme is a later connector story; ADR 0035 already names EST.
- **Rule: no unencrypted data on the network**, internet or local (ADR 7xv5). Decision 5 below
  (plain `ws://` for the desktop app on the LAN) is withdrawn; decisions 1, 2, 6, 8 and 10 are
  amended in place and marked "(2026-12-09)".

## Customer answers 2026-12-08

- Direction for Frage eypw (open, default A): the server does not do TLS; it speaks plain HTTP and
  TLS belongs to a reverse proxy or ingress (nginx, traefik, his Kubernetes cluster). He asked
  whether HTTP is "performant enough": answered in decision 9.
- Frage 183b A with his remark: Curvyo runs no public instance; his company may run a public paid
  one outside this project. Nothing below assumes a trusted household: the proxy rules hold for a
  public ingress as for a LAN box.
- The first draft of this ADR (a built-in local certificate authority, `tokio-rustls`, a webview
  trust spike) is now option B below, kept so the customer can still choose it.

## Context

A browser page needs a secure context for `crypto.subtle`, passkeys (ADR 0040 decision 13),
`Secure` cookies and `wss://` from an `https://` page. Today the relay speaks plain `ws://` and the
desktop app talks to it from its webview (ADR 0031 decision 2). The customer runs services behind
an ingress in Kubernetes and wants the same for the cloud. Every record, snapshot, keyring wrap,
pairing message and backup record is sealed or signed end to end already
(`docs/security/cloud-cryptography-and-data.md` §2 to §4); TLS on this path protects login
material and metadata, not content.

### Options

**A. Plain HTTP in the binary; TLS by the operator's reverse proxy or ingress** (chosen, the
customer's direction).
**B. rustls in the binary with a name-constrained local certificate authority (default), operator
files, or off** (the first draft). Rejected under eypw A: a CA key in the data directory, a new
dependency (`tokio-rustls`), per-platform webview trust code with an open spike (WebView2,
WKWebView), and a trust step per computer and per Firefox and Linux Chrome profile; its one gain is
a browser on a LAN box without a proxy. Rejected by the customer (eypw A, 2026-12-09).
**C. ACME built in.** Rejected: needs public reachability or a DNS plug-in per provider; a proxy
does it better (Caddy, traefik, cert-manager).
**D. Names and certificates from a project-run service.** Rejected: Frage 183b A, the project runs
no service.

## Decision

1. **HTTP only.** The server listens on one TCP port with HTTP/1.1 and the WebSocket upgrade on
   `GET /`; it has no TLS code and no TLS setting. (2026-12-09) The default listen is
   `127.0.0.1:8787` when nothing is configured; an address the operator sets on purpose is used as
   it is, loopback or not, with no refusal and no extra key (ADR 7xv5 decision 5). Its start output names the listen address, the version and the public
   URL (decision 2) or "no public URL: login is off; only this computer can use this cloud".
2. **The public URL.** Process setting `public_url` (config file, ADR 1zr0 decision 4): the one
   absolute URL under which browsers and apps reach the cloud, scheme, host and optional port, no
   path (`https://cloud.example.org`). It is the cloud's **canonical address**: the web app, the
   redirect URI of every OpenID provider (`<public_url>/api/oidc/callback`), the CSRF origin
   check (ADR k68q decision 7) and the relay address clients store (`wss://<host>[:port]/`) are
   derived from it, never from a `Host` or forwarded header. (2026-12-09) The relay address is
   `normalize_server_address("wss://<host>:<port>")` with the port of `public_url`, or 443 when it
   names none (the normal form always carries a port, `server_address.rs`), so every client binds
   the same text into CPace and the Noise prologue. Rules:
   - Login (setting "login required", any account route, any OpenID provider) is refused unless
     `public_url` is `https://` (criterion 4). A config file with providers and a non-https or
     missing `public_url` starts with login off and says why (criterion 110).
   - Because the relay address text is bound into CPace (ADR 0040 decision 4) and into the Noise
     prologue (ADR 0070), every client of a cloud with a `public_url` uses exactly that address:
     the app takes it from `/.well-known/curvyo-cloud` (ADR 1zr0 decision 2), read only over
     `https://` or from loopback (ADR 7xv5 decision 3), and stores it; a device that kept a LAN
     `ws://` address changes it once by hand, rooms unchanged (ADR 7xv5 decision 4).
   - (2026-12-09) Without `public_url` the cloud is usable only on its own computer: the desktop
     app over `ws://localhost:<port>` and a browser at `http://localhost:<port>`.
3. **Trusted proxies and forwarded headers.** Process setting `trusted_proxies`: a list of
   addresses or CIDR ranges, default empty. The server reads exactly one forwarded header,
   `X-Forwarded-For`, and only when the TCP peer is in `trusted_proxies`; then the client address
   is the right-most entry that is not itself in `trusted_proxies` (entries walked right to left),
   or the peer address when the header is missing or malformed. From any other peer the header is
   ignored and the peer address counts (criterion 109). `Forwarded`, `X-Real-IP`,
   `X-Forwarded-Proto` and `X-Forwarded-Host` are never read: scheme and host come from
   `public_url`. The client address feeds the per-source limits (ADR 17n3 decision 6), sign-in
   throttling (ADR k68q decision 9) and the audit log; it is in no other log (ADR rz9m decision 6).
4. **Cookies and headers behind a proxy.** Every cookie is `Secure; HttpOnly; Path=/`, without
   `Domain`, with the `__Host-` prefix (ADR k68q): the browser sees `https` at the proxy, so the
   flag holds although the server's own hop is plain. When `public_url` is `https://` every
   response carries `Strict-Transport-Security: max-age=31536000` (no `includeSubDomains`, no
   `preload`: the operator owns the domain policy). Every page carries the security headers of
   ADR 1zr0 decision 3. The server never answers a cookie-setting route when `public_url` is not
   `https://` (decision 2).
5. **Plain HTTP without a proxy (no `public_url`).** (2026-12-09) **Withdrawn** by ADR 7xv5 for
   every address that is not loopback: the desktop app refuses `ws://<LAN address>` with ADR 7xv5's
   text, and the server no longer listens on a LAN address by default. What stays is the loopback
   case: the desktop app and a browser on the server's own computer (`http://localhost`,
   `http://127.0.0.1`, `http://[::1]` are secure contexts, W3C Secure Contexts). The original text
   follows for the record.
   - *Desktop app* (withdrawn): works over `ws://host:port`. The "Connect to a Curvyo cloud" confirm says the
     link is not encrypted and that the documents stay end-to-end encrypted. A LAN eavesdropper
     then sees what the operator sees (security document §6: room ids, the public keyrings,
     envelope headers, sizes, times, pairing slot numbers, backup ids and write keys) and an
     active attacker on the path can also drop, delay, replay and inject frames on a connection it
     sits on: store junk records counted against the quota, replace a room's snapshot (clients
     refuse it on opening; the relay prunes the tail it claims to cover, so devices that hold the
     full state re-upload, ADR rz9m decision 2), try one code guess per pairing try (5 per code,
     1 in 2^25 each). It cannot read content, forge a record, keyring entry, backup write or job,
     or learn a pairing code. Login is never offered on such a cloud (decision 2), so no session or
     ticket travels in clear.
   - *Browser*: only on the server's own machine. Browsers treat `http://localhost`,
     `http://127.0.0.1` and `http://[::1]` as secure contexts (W3C Secure Contexts, "potentially
     trustworthy origin"), so the web app served there has `crypto.subtle`, passkeys and `ws://`
     to the same origin. From any other LAN address the page is not a secure context: `crypto.subtle`
     and WebAuthn are unavailable, so the app shows "This cloud needs https for browsers" with the
     guide's link. An `https://` page can never open `ws://` (mixed content).
6. **The proxy-to-server hop.** It is plain HTTP and carries session cookies, bearer tokens,
   relay tickets and OpenID authorization codes. (2026-12-09) By default it stays on loopback (a
   proxy in the server's network namespace, a TLS sidecar in the same pod). When the operator binds
   another address on purpose, the server simply listens there (customer, 2026-12-09, Frage 4vp1 of
   ADR 7xv5 decision 6, a variant of A): encrypting the hop (same host or pod, a sidecar, a mesh
   with mTLS, an encrypted cluster network) is then the operator's responsibility, and the guide
   says so in plain words. A container bridge network or the plain pod network is not encrypted and
   is not Curvyo's to police. Debt entry "The server cannot check that the hop to it is encrypted".
7. **What the desktop app pins.** Nothing. With a `public_url` the webview opens `wss://` and
   checks the certificate against the operating system's trust store (a public CA, or the
   operator's own CA installed there by the operator). Against a malicious or compromised proxy
   this means: the proxy is a TLS endpoint the app trusts, so it sees everything the operator
   sees plus every session, bearer and ticket in transit and can act as any signed-in account,
   including an admin, for as long as those are valid; it still cannot read content, forge
   records or keyring entries, pass a pairing without the code and the check words, or open a
   machine channel (sealing, ADR 0010 keyrings, CPace, Noise `KK`). The threat model of the
   security document §8 lists it as its own actor.
8. **WebSocket through the tested proxies** (criterion 2; the guide ships each as a tested file).
   Shared requirements: pass `Upgrade` and `Connection: upgrade` on `GET /`; do not buffer or cap
   WebSocket messages (the relay accepts messages up to 64 MiB, `MAX_MESSAGE_LEN`); an idle
   timeout of at least 60 s (clients send `Ping` every 2 s, `PING_MS`, and treat 4 s of silence as
   offline, `OFFLINE_MS`, so a live connection is never idle for 60 s); pass `Origin`
   unchanged; set `X-Forwarded-For`. No sticky sessions: the cloud is one process per data
   directory (ADR 1zr0 decision 7).
   - *nginx*: `proxy_http_version 1.1; proxy_set_header Upgrade $http_upgrade; proxy_set_header
     Connection "upgrade"; proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
     proxy_read_timeout 300s; proxy_send_timeout 300s; client_max_body_size 64m;` (the last for
     the HTTP API; after the upgrade nginx relays the WebSocket bytes and applies no body limit).
   - *traefik* (v3): a router to the service; WebSocket needs no middleware; the entry point's
     `forwardedHeaders.trustedIPs` lists the hops in front of traefik.
   - *Kubernetes ingress-nginx*: annotations `nginx.ingress.kubernetes.io/proxy-read-timeout:
     "300"`, `proxy-send-timeout: "300"`, `proxy-body-size: "64m"`; the Deployment has
     `replicas: 1`, `strategy: Recreate` and a `ReadWriteOnce` volume (one process holds the data
     lock), `trusted_proxies` = the ingress controller's pod network range.
   - *Caddy* (the LAN box example): `reverse_proxy 127.0.0.1:8787` with its internal CA for a
     `.lan` name or ACME for a public one; in compose Caddy runs with `network_mode:
     "service:cloud"` so the hop stays on loopback (2026-12-09).
   - (2026-12-09) *Kubernetes*: the server listens on `127.0.0.1:8787` with a TLS sidecar in the
     pod and the ingress re-encrypts to it (security document §12.5), or a mesh with an explicit
     non-loopback `listen`, the operator's responsibility. The
     ingress-nginx annotations above apply to the ingress; `trusted_proxies` then also lists
     `127.0.0.1/32` (the sidecar).
   The tester runs each example with a 64 MiB message and a 10-minute session (criterion 2).
9. **Is plain HTTP performant enough?** Yes. TLS moves from the server to the proxy; the server's
   work per byte does not grow and loses the encryption it would otherwise do. The added cost is
   one hop on the same host or pod network (a loopback or bridge copy, well below a millisecond)
   and the proxy's TLS, which nginx, traefik and Caddy do with AES-GCM or ChaCha20-Poly1305 at
   network speed on any machine that runs Kubernetes, and with ChaCha20 on a Raspberry Pi 4
   without AES instructions. The relay's load is small and bounded by other things: an idle device
   sends one `Ping` frame every 2 s; a record costs an `fsync` before its acknowledgement (ADR rz9m
   decision 3), which dominates; content is sealed by the clients. HTTP/1.1 with one WebSocket per
   room connection is the protocol the relay uses with or without TLS. The proxy can add HTTP/2
   and compression for the web app's files towards the browser, which the server alone would not.
   No benchmark is needed; criterion 104's resource budget is measured on the server process and
   is unchanged.
10. **Discovery** (criterion 5). Linux, Avahi over D-Bus as ADR 0112, service `_curvyo-cloud._tcp`.
    (2026-12-09) Announced only when `public_url` is set: TXT exactly `txtvers`, `proto` (newest
    relay protocol), `name` (setting `name`, default the host name) and `url` (the `public_url`);
    the announced port is the public URL's port, never the server's plain port. Setting
    `discovery` (default on). The desktop app lists name and URL; on the maker's confirm (and not
    before, R-SYS-007) it reads `/.well-known/curvyo-cloud` from that `https://` URL and uses the
    URL (decision 2). The announcement is in clear by nature (ADR 7xv5 exception X2, confirmed by the
    customer on 2026-12-09). In Kubernetes
    the pod is not on the workshop LAN, discovery is off and the maker types the URL. The advertise
    and browse code of `curvyo-connector-io::avahi` and the generic helpers of
    `curvyo-connector-core::dns_sd` move into **new crate `curvyo-dnssd-io`** (authorized here;
    doc comment "It announces and finds DNS-SD services through Avahi."; dependency `zbus`,
    locked) with the service type as a parameter; `curvyo-connector-io`, `curvyo-app` and
    `curvyo-sync-server` depend on it; a refactorer moves it first with the connector's tests as
    the net. Rejected: the server depending on `curvyo-connector-io`, and a 620-line copy.

## Consequences

- No TLS code, no CA key, no new dependency, no webview trust spike; the server stays the
  ADR 0031 decision 11 shape plus a public URL, a proxy list and a loopback listen.
- (2026-12-09) Every computer other than the server's own needs the proxy and `public_url`; the
  guide and the app say so (criterion 2). A LAN relay of today changes its address once (ADR 7xv5
  decision 4).
- The proxy is trusted with sessions; its compromise is account impersonation, not content
  disclosure. The hop to the server is loopback by default; past an address the operator binds
  on purpose its encryption is the operator's responsibility (Frage 4vp1).
- One canonical address per cloud: pairing and channels keep working because every client uses
  the same address text.
- The server gains no certificate files and no `tokio-rustls` (Frage 4vp1 B declined, 2026-12-09).

## Notes 2026-12-11 (`yccg-cloud` PR a1, architect review)

- Decision 2: An `http://` `public_url` is accepted only for a loopback host.
- Decision 3: When every `X-Forwarded-For` entry is a trusted proxy, the left-most entry counts.

## Notes 2026-12-11 (`yccg-cloud` PR a2, architect review)

- Decision 10: `name` defaults to the host of `public_url`, else 'Curvyo cloud'; the machine's host name is never sent.

## Notes 2026-12-12 (`yccg-cloud` PR a3, implementer)

- Decision 10: `name` is cut to what one TXT string allows and the instance label to 63 bytes. A
  `public_url` too long for one TXT string (`url=` and the URL over 255 bytes) is not announced and
  the start line says so (it is never cut: a cut URL would send the app to another address).
- Decision 10: an `http://` loopback `public_url` announces nothing (a loopback address is useless
  to another computer); the start line says "public URL is this computer only: nothing is announced
  on the network". With `discovery = false` the line is "discovery off: this cloud is not announced
  on the network". `advertise-unavailable` is logged once as `advertise-unavailable: <reason>`.
- Decision 10: the app lists only `https` announcements as pickable: an announced `url` that is
  not `https://` (loopback `http` included, which the transport rule alone would accept) is shown
  disabled with the rule's text and can never be picked; the host checks again before the confirm.
  The confirm's request is `UreqTransport::get_once` (no redirect, no credentials, 16 KiB, https
  only). Nothing is sent to a found cloud before the confirm. A `public_url` in the answer that
  differs from the confirmed address is taken over only when it passes the same rule; one that does
  not is ignored and the confirmed address stays.
- Decision 10: the web app shows the cloud's address as a QR code drawn from `curvyo-codes-core`'s
  encoder through the wasm module (`curvyo-ui-core::cloud_qr`): the code holds exactly the public
  `https` URL, error correction M, a 4-module quiet zone; no npm package, no request.

## Notes 2026-12-13 (`yccg-cloud` PR a3, architect review)

- Decision 10: the cloud's DNS-SD records (service type `_curvyo-cloud._tcp`, `txtvers`, the four TXT keys, the 63-byte label and 255-byte TXT caps, the reader) are `curvyo-sync-core::discovery`, pure; `curvyo-dnssd-io` is Linux-only I/O and takes the service type and records from its caller.
- Decision 10: a found cloud's `name` is untrusted LAN text: control and bidirectional formatting characters are removed before it is shown; the confirm's trust anchor is the address line, normalised by the transport rule to an ASCII host and port.
- Decision 10: a `public_url` in the well-known answer that the rule refuses is ignored and the confirmed address stays; no byte is sent to it (criterion 125).
