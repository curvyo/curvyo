# Connector network: GRBL over TCP and the connector found by mDNS

Status: Done (PR #586)
Priority: Should
Origin: Customer request of 2026-12-05. Translated: "(1) The connector needs network support to the machine: the only thing I can test is the Ortur Laser Master 3, and that one is reachable over Wi-Fi only. (2) The connector should announce itself with mDNS so the app finds it without typing an address; on Linux through Avahi over D-Bus with zbus, other platforms later." Decided by the customer: `zbus` on Linux (2026-12-05). Answers of 2026-12-05: Frage 534 A, Frage 535 A (advertise on by default, the customer's choice against the Proposal B), Frage 536 A.

## User value

As a maker whose laser is reachable only over Wi-Fi I want the connector to drive a GRBL machine at `host:port` and the app to find the connector on my network, so that I can run a job without a USB cable and without typing an address (`R-MFG-011`, `specs/0064-machine-connector/`).

What other tools do: LightBurn and LaserGRBL offer "TCP/IP" next to USB for Wi-Fi boards; OctoPrint and Mainsail are found by their Bonjour name. **We do better:** the connector keeps its one job, safety and status behaviour (a network machine behaves like the serial one) and advertises only a name and a protocol number.

## What changes in the demo

- A controller kind **`grbl-tcp`** in `connector.toml` (`CONFIG_FORMAT` goes to 3 with a `host` and a `port` key for this kind only, see Format below). The connector connects to the machine at `host:port`; Home, jog, frame, job, progress, status line, Require Home and the pause/stop behaviour are those of `grbl-serial` (`0127`, `0118`). (Slice 1, connector.)
- **Slice 1b (app):** the Connector program group of `0169` gets a **Network machine** choice in its Controller pick, with Host and Port rows, in the Start form (desktop app) and in the Copy form (both builds). The pick reads **"Controller"** instead of "Serial port" (NW1). (Proposal; `ux-notes.md` sections 2 and 6 decide the form.)
- **Slice 2 (app):** the Connector program group gets the switch **Announce on the local network** beside Reachable from other computers, on by default (Frage 535 A), shown only while Reachable is on (Frage 538 A).
- **Slice 3 (app):** the connector address of the Machines tab gets a **Find connectors** button (Linux desktop only) that opens a **Discovered** list of connectors found on the local network; the search runs only while the list is open (Frage 537 A); choosing one fills the address and starts pairing as today (`0064`, `0128`). Typing an address still works.
- Nothing else changes: the wire protocol, jobs, roles and pairing are the same.

## New operations (one-line meanings, for the customer to veto)

- **Connect to a network machine (`grbl-tcp`):** the connector opens a TCP connection to the machine's `host:port` and sends the same GRBL lines it would send down a USB cable.
- **Advertise on the network:** the connector tells the local network "a Curvyo connector with this name is at this port", so apps can list it; it sends no secret and no machine details.
- **Discover connectors (app):** the app asks the local network which Curvyo connectors are there and lists them; it never pairs by itself.

## Slices

1. **Slice 1, `grbl-tcp` (connector; no app change in this slice):** criteria 1 to 11. The app changes of the Network machine pick are slice 1b, so this slice is tried with a hand-written `connector.toml`: `kind = "grbl-tcp"`, start the connector, check what the Ortur answers to `?` on `host:port`, and drive it from the existing app over Wi-Fi.
1b. **Slice 1b, Network machine pick (app):** criteria 29 to 37; depends on slice 1. Try: Machines tab, Connector program group, Controller: Network machine, Host and Port typed, Start; the Ortur over Wi-Fi with no file editing.
2. **Slice 2, advertise on Linux (connector) and the Announce switch (app):** criteria 12 to 22, 28, and 38 to 40.
3. **Slice 3, Discovered list (app):** criteria 23 to 27 and 41 to 48; depends on slice 2; Frages 536 and 537 answered A.

Slices 1 and 2 are testable without the Discovered list: slice 1 with a hand-written file, slice 2 with `avahi-browse -r _curvyo-conn._tcp`. Slices 1b, 2 and 3 are the first changes the maker sees in the Machines tab; slice 3 is the first with the Find connectors button. One PR per slice that can be tried (CLAUDE.md §4).

## Decisions (answered 2026-12-05)

**Frage 534 (CONNECTOR-GRBL-NET): Which transport does `grbl-tcp` speak? (Answered A, 2026-12-05.)**
- A: A raw TCP line stream: GRBL lines out, replies in, the same bytes as over serial. `host` and `port` are configurable.
- Customer: does not know the Ortur module's protocol; LightBurn talks to it, and LightBurn's GRBL "Ethernet/TCP" device is a raw TCP line stream, hence A. The transport stays behind one small seam (criterion 11) so a WebSocket (ESP3D) or other transport is a swap of that one module. Whether the Ortur speaks A is checked in slice 1 on the customer's machine (first step: report what `host:port` answers to `?`).

**Frage 535 (CONNECTOR-ADVERTISE): Does the connector advertise by default? (Answered A, 2026-12-05.)**
- A: On by default (the app finds it at once). Customer's choice against the Proposal B (off by default). The TXT carries only `name`, `proto`, `txtvers`; the `advertise = false` key in `connector.toml` switches it off (and the Announce switch of slice 2 in the Connector program group).
- Consequence: a launch file written by the app contains no `advertise` key unless the owner turns the switch off. Under Frage 538 A a default start has Reachable off, so the app's own connector announces once the maker turns Reachable on.

**Frage 536 (CONNECTOR-DISCOVER-APP): When does the app list discovered connectors? (Answered A, 2026-12-05.)**
- A: Slice 3 follows slices 1, 1b and 2 on the same epic (Discovered list beside the connector address).

**Frage 537 (CONNECTOR-BROWSE): When does the app search the network for connectors? (Answered A, 2026-12-05.)**
- A: Only while the Find connectors list is open (nothing is browsed otherwise). Built as `ux-notes.md` section 5.2.
- B: Always, in the background.
- C: A Search button in the add flow.
- Recommendation: A. Answered: A.

**Frage 538 (CONNECTOR-ANNOUNCE-REACHABLE): Is Announce shown next to Reachable, and is Reachable on by default? (Answered A, 2026-12-05.)**
- A: Announce sits next to Reachable and is shown only while Reachable is on. Reachable stays off by default, so with the defaults the app's own connector does not announce until the maker turns Reachable on (UX M2, NW5).
- B: Reachable is on by default. This changes accepted 0169 behaviour and opens the listen port to the LAN on every default start.
- Recommendation: A. Answered: A.

**Frage 539 (CONNECTOR-SOCKET-NOTE): Does the Network machine form say anything about the open GRBL socket and buffered lines? (Answered A, 2026-12-05.)**
- A: No text (NW14). The fact belongs to the machine, and a standing sentence is a hint; the customer's rule of 2026-10-16 forbids hint labels.
- B: One muted 12px line under Port while Network machine is chosen.
- Recommendation: A. Answered: A.

## Format

- `CONFIG_FORMAT` goes to **3** (architect, PL30 rule; `needed_format()` is applied by every writer, so a file gets format 3 only when it uses a key that needs it). New: `kind = "grbl-tcp"` with `host` (name or IP) and `port` (1 to 65535), and the top-level `advertise` (bool; absent means true, Frage 535 A). The 0169 launch files stay format 2 unless they use a new key. Under Frage 535 A, a writer returns format 3 when an `advertise` key is present, that is when it is `false`; `advertise = true` is never written by the app. The Copy form's text follows the same rule (criterion 36).
- `adrs.md` NT4 and ADR 0112 still read Frage 535 B (off by default, absent means off); the architect amends them to A (UX M7).
- `grbl-serial` keys (`port`, `baud`) are refused on `grbl-tcp` and the reverse, naming the key, as the parser does today for `fake` with `homing_timeout_s`.

## Service (mDNS / DNS-SD)

- **Service type (architect, ADR 0112):** `_curvyo-conn._tcp` (the longer name exceeds the 15-character service-name limit of RFC 6335), instance name = the connector's `name`, port = its listen port.
- **TXT records, a strict minimum:** `name=<connector name>`, `proto=<connector protocol version>` and `txtvers=1`. Never a pairing code, key, fingerprint, role, machine make, serial port, host name of the controller, job or status. Any new key needs a spec change.
  - *2026-12-22 (Frage jf5e, answer A, `specs/crx6-connector-three-ways` slice 4):* one new key, `setup=open`, only while the connector is in maintenance mode; a configured connector keeps exactly `name`, `proto`, `txtvers`.
- **Linux only in this story:** Avahi over the system D-Bus with the `zbus` crate (customer's decision; a permissive dependency per CLAUDE.md §3, licence checked with `cargo deny`). The connector registers an entry group and removes it on exit.
- **Without Avahi** (no `avahi-daemon` running, no D-Bus, the service name not owned): the connector never starts a stopped Avahi daemon, so "no Avahi" means "not running". No error, the connector starts and works, and `admin.log` gets one line (`advertise-unavailable: <reason>`) per start. It is not retried in a loop.
- **Discovery:** the app browses the same service type through the same Avahi interface (desktop app on Linux, slice 3); the browser build cannot browse mDNS and keeps typing the address.

## Acceptance criteria

Slice 1, `grbl-tcp`:

1. Given `kind = "grbl-tcp"`, `host = "127.0.0.1"`, `port = <p>` and a test TCP server that plays GRBL (the virtual GRBL of `0161`, the controller `fake` behind a socket), when the connector starts, then it connects, the status line shows Idle and the machine state as for `grbl-serial`.
2. Given the same server, when a job, Home, jog and frame run, then the bytes the server receives and the progress the app sees equal those of the serial run on the same virtual GRBL (golden transcript compared; no line differs).
3. Given a running job, when the server closes the connection (or the socket errors), then the connector stops the job safely as for a serial unplug (job ends as Aborted with the reason, no further lines are sent, the status shows the connection lost) and `jobs.log` records it.
4. Given the connection lost while idle, when the machine comes back, then the connector reconnects within 10 s (same retry as the serial open) and the status returns to Idle; a job is never resumed by itself.
5. Given an unreachable `host:port` at start, then the connector starts, the status shows "Cannot reach <host>:<port>" and retries; no panic, no busy loop (at most one attempt per second).
6. Given a connect that does not answer, then it times out after 5 s, the status says so, the next attempt follows.
7. Given `host` empty, `port` 0 or 65536, a `baud` key on `grbl-tcp` or a `host` key on `grbl-serial`, then `connector.toml` is refused at start, naming the key (tests like `config_file.rs`' existing cases).
8. Given `grbl-tcp`, then `Require Home before a job`, the homing timeout and the job queue of `0132` work as for serial (one test each against the virtual GRBL).
9. Given `curvyoctl get-config` and `ApplyConfig` (`0128`), then `grbl-tcp` round-trips through text and back without loss, and `ListPorts` is unchanged.
10. Given the connector log or `admin.log`, then no line contains the controller's `host` outside the status line the owner already sees (a Proposal: the address of a machine is not logged by default).
11. Given the code, then the byte stream of the GRBL controller is behind one small seam (the existing serial link and the new TCP link are its two implementations; no new trait beyond what two implementations need, CLAUDE.md §5); swapping the TCP link for another transport touches only that module.

Slice 1b, Network machine pick (app; `ux-notes.md` sections 2 and 6, NW1 to NW4, NW14):

29. Given the Start form on the desktop app, when Controller is Network machine with Host `192.168.1.50` and Port `23`, then Start writes `kind = "grbl-tcp"`, `host`, `port` and `format = 3`, and no `baud` key.
30. Given a `connector.toml` written that way, when the Machines tab reopens the machine (and `curvyoctl get-config` reads it), then the pick reads back Network machine with the same Host and Port.
31. Given Network machine chosen, then: Port empty greys Start with the cause "No port"; Host empty greys it with "No host"; a refused Port (0, 65536, or text) greys it with "Port is invalid". Port never gets a default value (NW3).
32. Given a pasted Host of `192.168.1.50:23`, `name:23` or `[2001:db8::5]:23`, then Host and Port change together in one commit, the Host holds the address without brackets or port, and Port holds `23`; a bare IPv6 address stays whole; a `%` zone id is refused with "Zone ids are not supported".
33. Given the Controller pick, then its label reads "Controller: <value>" in both forms, and "Controller: none" gives the cause "No controller" (NW1, the 0169 text change). The rows are the detected ports, then "Other port…" (`0169` criterion 29), then "Network machine" (detail `<host>:<port>` once both are set), then "Fake controller (no machine)" last. The 0169 tests that assert "Serial port" or "No serial port" are updated in this slice.
34. Given Network machine chosen, then Baud rate is hidden, not greyed. Homing timeout stays visible, because criterion 8 applies it to a network machine (a Proposal that corrects `ux-notes.md` section 2.2). Host and Port keep their values while hidden and are written only while Network machine is chosen. Choosing a port again brings Baud rate back with its last value.
35. Given Network machine chosen, then no sentence about the open socket or the buffered lines appears (NW14; Frage 539 A; under B, one muted line under Port).
36. Given the Copy form, then its Controller pick offers Network machine (NW2), and its `connector.toml` text carries `kind = "grbl-tcp"`, `host` and `port`, and `format = 3` whenever it holds `grbl-tcp` or an `advertise` key (format 2 otherwise). A test parses the text with core and compares the settings.
37. Given the browser build, then the Copy form shows the pick and its text, and no Start form appears (as built for 0169).

Slice 2, advertise (Linux) and the Announce switch (app):

12. Given `advertise` true or absent and a fake Avahi on a private D-Bus session bus (a test double of the `org.freedesktop.Avahi.Server` and EntryGroup interfaces, no real daemon), when the connector starts, then exactly one service of type `_curvyo-conn._tcp`, name = `name`, port = the listen port is registered and committed.
13. Given that service, then its TXT records are exactly `name`, `proto`, `txtvers`; a test fails if another key appears.
    - *2026-12-22: changed by Frage jf5e A (crx6 slice 4, criteria 20 to 22): in maintenance mode the TXT also carries `setup=open`; in configured mode this criterion stands as written.*
14. Given the connector exits (SIGINT, `Shutdown`), then the entry group is freed (the fake sees the free call) before exit.
15. Given a connector whose listen port or name changes (restart), then the new entry replaces the old one; no duplicate.
    - *2026-12-22: extended by Frage jf5e A (crx6 slice 4): the first Apply is such a change too; with `advertise` on, the `setup=open` record is replaced at once by the configured record, not at the next start.*
16. Given no D-Bus session or no Avahi name owner (daemon not running), then the connector does not start the daemon (no activation request is made), and the connector starts and serves as without `advertise`, `admin.log` gets one `advertise-unavailable` line with the reason, and there is no error on the terminal at default log level.
17. Given Avahi disappears while the connector runs (the fake drops the connection), then the connector keeps running, `admin.log` gets one line, and no retry loop starts.
18. Given `advertise = false`, then nothing is registered and no D-Bus connection is opened (the fake sees no call).
19. Given a name that Avahi renames on a collision (`name #2`), then the connector keeps its own `name` and only the instance label differs; pairing and `Hello` are unaffected.
20. Given the connector is in maintenance mode (no `connector.toml`, `0071`), then it does not advertise.
    - *2026-12-22: replaced by Frage jf5e A (crx6 slice 4): on Linux with advertising on, a connector in maintenance mode does advertise, with `setup=open`, until it is configured or the window closes. Without Avahi it registers nothing (criterion 16); maintenance mode has no off switch, since no `connector.toml` exists there; `advertise = false` speaks of the applied config only.*
21. Given `curvyoctl get-config`, then `advertise` is shown and set like any other key.
22. Given a non-Linux build, then the code compiles with advertising absent (no `zbus` linked), and `advertise` (default true) is accepted with one `admin.log` line `advertise-unavailable: not supported on this platform`. (Other platforms are a later story.)
38. Given Reachable on, then the switch **Announce on the local network** (`RadioTower`, icon look, 28 x 28, right after Reachable, on by default) writes no `advertise` key when on and `advertise = false` when off, in the Start form and in the Copy form.
39. Given Reachable off, then the switch is hidden, not greyed. Its value is kept, and it returns with that value when Reachable is turned on (NW5, Frage 538 A).
40. Given a change of the switch while the connector runs, then the built line "Applies at the next start" shows, and no state line says that the connector is announced (no notice after a success).

Slice 2, added by the architect:

28. Given a connector whose listen address is loopback only (127.0.0.1 or ::1), then it does not advertise (the fake sees no registration) and `admin.log` gets one line saying so.

Slice 3, Discovered list (app; criteria written to default Frage 536 A):

23. Given the desktop app on Linux and two connectors advertising, when the Find connectors list opens (the search runs only while it is open, Frage 537 A), then the Discovered list shows both by name and address; choosing one fills Connector address, closes the list and moves focus to the Code field (or to Test connection when the connector is already paired).
    - *2026-12-22: extended by Frage jf5e A (crx6 slice 4, criteria 23 and 24): an entry with `setup=open` reads "<address> · not set up yet" and its pick runs Test and focuses the setup form's Name instead.*
24. Given a connector that is stopped or crashes, then its entry leaves the list within 10 s (on the connector going away, not when its whole computer goes off, which can take up to 75 minutes).
25. Given no Avahi on the app's computer (no system bus, no Avahi name owner, or Avahi gone during the search), then the list shows "Not available on this computer: <reason>" with the host's fixed reason words (NW11; shown on Linux, M8), and typing an address works as before.
26. Given the browser build, macOS or Windows, then no Find connectors button and no Discovered list appear, and the connector address field keeps its 228 width (NW7).
27. Given a discovered entry, then the app shows only its `name` and address; nothing is paired, stored or sent until the customer chooses and confirms the pairing code as today.
    - *2026-12-22: extended by Frage jf5e A (crx6 criterion 25): and "not set up yet" for a `setup=open` entry; picking it runs Test, which sends only what Test connection sends; nothing is paired or stored before Test and Apply.*
41. Given the Linux desktop app, then Find connectors (`Radar`, 28 x 28, the connector address field narrows to 196 beside it) toggles the list with Enter or Space, carries `aria-expanded` and `aria-controls`, and shows the pressed look while the list is open.
42. Given the list is closed, then no search runs. The search starts when the list opens and stops on each of these, one test each: a pick; Escape; Tab out of the list; a second press on Find connectors; a press outside the list and its button (NW9); Collapse all or the machine's body folding; the machine being deleted; leaving the Machines tab; the panel or the window closing; unmount.
43. Given the list is open, then the webview reads the list every 500 ms (NW10, by polling as the status watcher does); a new entry shows within 1 s of the host seeing it.
44. Given an open list with no entries, then "Searching" shows until Avahi's `AllForNow` arrives or 3 s pass, whichever is first (NW12, Proposal: the host adds a `searching` flag); then "No connectors found" shows while the search goes on, and a connector that appears later replaces that line.
45. Given entries, then rows sort by name, then by address; two connectors with the same name are two rows; a new entry takes its sorted place and the rows around it do not move.
46. Given an entry whose `proto` the app does not speak, then its row stays listed and can be picked, with the detail "<address> · newer version" or "<address> · older version" (NW8).
47. Given this computer's own connector (NW13, Proposal: the host marks entries `local`), then its row shows `127.0.0.1:<port>`, and picking it writes that address, so the Start form stays.
48. Given the list's keyboard use: opening focuses the first row (otherwise the button); Down from the button enters the list; Up, Down, Home and End move; Enter, Space or a press picks; Escape closes and returns focus to the button; Tab leaves and closes. A focused row that leaves moves focus to the next row, else the previous, else the button; focus never drops to the body, and rows that arrive later never take focus.

## Out of scope

- mDNS on Windows and macOS, and any non-Avahi Linux resolver (later story; no question now).
- A machine behind a TLS or authenticated network link, ESP3D WebSocket (Frage 534 B/C), serial-over-network device naming, auto-finding the machine itself by scan.
- Feed hold beyond what exists, a second connector per machine, Wi-Fi setup of the laser.
- Authenticating the network machine: a raw GRBL socket is open to anyone on that network. That is the machine's property; no text says so in the settings form unless Frage 539 B.
- Hostname resolution beyond what the OS resolver does; IPv6 zone ids.
- An add-connector dialog or flow of its own: the Find connectors list beside the connector address is the flow (`ux-notes.md` M3).

## Open questions

Fragen 534 to 539 are answered (537 A, 538 A, 539 A; see Decisions). Nothing is open.

Proposals, vetoable at the demo: TXT keys (criterion 13), no host in logs (10), Network machine pick in the Controller pick (29 to 37), Homing timeout stays visible under Network machine (34), `searching` and `local` fields in the host's answer (44, 47; the architect fixes the shape, `ux-notes.md` M6), and NW1 to NW14 of `ux-notes.md` section 6.

## UX notes

See `specs/0173-connector-network/ux-notes.md` (ux-engineer, 2026-12-05): the Network machine pick and its rows (sections 2 and 2.2), the Announce switch (section 3), the Find connectors button and its list with states and keyboard rules (section 5), the design-system rows (section 8). Its mismatches M1 to M8 are resolved in this spec: M1 and M2 by Frages 539 and 538 (answered A), M3 by the Find connectors list (Out of scope), M4 and M5 by slice 1b and criteria 33 to 36, M7 by the architect's ADR amendment (Format), M8 by criterion 25.

## Links

Requirements: R-MFG-011. Related: `specs/0064-machine-connector/`, `specs/0118-machine-control/`, `specs/0127-connector-grbl-serial/`, `specs/0128-connector-api-and-ctl/`, `specs/0169-connector-launch/`, `specs/0171-machine-list-and-pills/`, ADR 0071, ADR 0107, ADR 0112. Plan: `plan.md` (slices 1 and 2, connector side). UX: `ux-notes.md`. PR: -
