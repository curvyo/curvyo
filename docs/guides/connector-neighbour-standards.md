# Neighbouring standards for the connector: OPC UA, MTConnect, umati, raydriver

What four outside standards and projects are, and what each would mean for the Curvyo connector. Asked by the
customer on 2026-12-17 ("on the connector topic, also look at OPC UA, MTConnect, umati and Raydriver Daemon").
Researched by the architect on 2026-12-17 from primary sources (links under "Sources"). Every recommendation here
is **(Proposal)**. Where a step would need the customer's decision (a new feature, data leaving the machine), it
is a question candidate at the end, not a decision.

The connector itself: `specs/1n95-open-machine-connector` (open connector, published protocol, other programs may
pair), `specs/bkdk-canonical-machine-interface` (canonical RS274/NGC text as the one job format; the connector owns
the machine config, Frage 3drq C), [connector hooks](connector-hooks.md), [controller settings](connector-settings.md).

## Two directions

- **Northbound**: the connector reports to a shop system (a dashboard, an MES, a monitoring tool). Data flows out of
  the connector; nothing comes back.
- **Southbound**: the connector talks to a machine or controller (today GRBL and grblHAL over serial or TCP; HPGL and
  GPGL plotters; LinuxCNC, Smoothieware and Duet for settings and Stop).

What a northbound bridge would read already exists in the connector's protocol (`curvyo-connector-core/src/message.rs`):

| Connector piece | Holds |
|---|---|
| `Status` | `state` (NoController, Idle, Receiving, Ready, AwaitingLocalStart, Homing, Jogging, Framing, Focusing, Pulsing, Running, Paused, Done, Alarm), `job` progress (`line` of `lines`, elapsed time), `position` in mm, `alarm` text, `detail`, `job_name`, `sent_by` |
| `Welcome` | connector name; controller name, firmware, dialect, mode |
| Service tasks | maintenance counters and due tasks (`GetServiceTasks`) |
| Machine config (bkdk slice 1b) | dialect key, tool-change strategy, outputs; machine identity through its database entry (1n95 slice A) |

`Status` carries no feed rate and no spindle speed today.

**One pattern for every northbound bridge (Proposal).** Once 1n95 slice B publishes the protocol, a bridge does not
have to live inside the connector. It can be a small separate program that pairs as a **member** (read only, can never
move the machine; 1n95 "What a third-party program can do"), reads `Status`, and speaks the outside standard. The
connector keeps no new code, no new dependency and no new open port. Every recommendation below follows this pattern.

## OPC UA

**What it is.** OPC UA (IEC 62541) is the OPC Foundation's platform-independent client-server (and publish-subscribe)
architecture for industrial data exchange, with its own security model (certificates, signed and encrypted sessions).
Industries describe their machines in it through **companion specifications**: information models that name the nodes a
server must offer.

**The companion specifications that matter here:**

| Spec | Title | Models |
|---|---|---|
| [OPC 40001-1](https://reference.opcfoundation.org/specs/OPC-40001-1/1) v1.04.2 | Machinery, Part 1: Basic Building Blocks | nameplate (`MachineIdentificationType`), components, `MachineryItemState` (NotAvailable, OutOfService, NotExecuting, Executing), operation mode, operation and lifetime counters, monitoring, equipment, notifications |
| [OPC 40001-3](https://reference.opcfoundation.org/specs/OPC-40001-3/8.1) v1.0.1 | Machinery, Part 3: Job Management | `JobOrderControl` ("add job orders and control them (pausing, aborting, etc.)") and `JobOrderResults`, both from ISA-95 job control (OPC 10031-4) |
| [OPC 40501-1](https://reference.opcfoundation.org/specs/OPC-40501-1/1) v1.02.0 (2024-11-01) | Machine Tools, Part 1: Machine Monitoring and Job Management | identification, monitoring (machine, channel, spindle, operation mode), production (jobs, programs, part sets, state machines), equipment (tools), notifications (messages, prognoses: maintenance, tool change, job end); its own words: "monitoring the machine tool and giving an overview of the jobs on it" |
| [OPC 40502](https://reference.opcfoundation.org/specs/OPC-40502/1) v1.0 | CNC Systems (OPC Foundation and VDW) | channels, axes (positions, referencing, zero offsets), spindles (speed, override), program name, line, block and status, actual and commanded feed rate and overrides, alarms, drives |
| [OPC 40530-1](https://reference.opcfoundation.org/specs/OPC-40530/1) v1.0.0 (VDMA 40530:2024-02) | Laser Systems (OPC Foundation and VDMA) | laser system identity, status and state machine, operation counters, activity, consumption, maintenance prognoses, recipe overview |
| [OPC 30070-1](https://opcfoundation.org/markets-collaboration/mtconnect/) v2.00 (2019) | MTConnect Devices (OPC Foundation and MTConnect Institute) | the MTConnect device and stream models in OPC UA |

**Monitoring or control.** These models are mainly for monitoring: state, counters, alarms, an overview of jobs.
Part 3 adds control of **job orders** (add, pause, abort a job that names a program), not motion. None of them moves
an axis, streams G-code or transfers a program as such. OPC 40502 names commanded values and overrides; whether they
are writable was not read.

**What it would mean for Curvyo.**
- Northbound: an OPC UA server exposing one machine as 40001-1 (nameplate from the machine database entry, state from
  `Status`, counters from service tasks), with 40530 for a laser or a 40501-1 subset for a mill. A proposed state
  mapping: NoController → NotAvailable; Alarm → OutOfService; Idle, Ready, AwaitingLocalStart, Done → NotExecuting;
  Running, Homing, Jogging, Framing, Focusing, Pulsing, Paused → Executing **(Proposal)**.
- Southbound: reading an industrial CNC that has an OPC UA server (40502). It gives state, never jobs. No GRBL-family,
  plotter or embroidery machine has an OPC UA server.
- It touches `Status`, `Welcome`, service tasks and the machine database entry. It does not touch the canonical job
  text, the machine config or hooks.

**What it does not give.** No job transfer standard for G-code, no motion, no streaming, no restart.

**Fit for the customer's machines.** Low. Hobby lasers, plotters, embroidery machines and GRBL mills have no OPC UA, and
a hobby shop rarely runs an OPC UA client. A small shop with an MES that already speaks OPC UA would gain a GRBL machine
in its overview.

**Effort: large.** An information model generated from NodeSet2 files, a certificate store and its trust handling,
security policies, and conformance to several companion specs; the Rust libraries are before 1.0.

**Dependencies and licence.** Every Rust option is **MPL-2.0**:
- [`async-opcua`](https://github.com/FreeOpcUa/async-opcua) 0.19.0 (2026-07-18; repository active 2026-12-17): client and
  server, a fork of `opcua`, with a code generator for companion standards.
- [`opcua`](https://github.com/locka99/opcua) 0.12.0 (2024-01-01; repository last pushed 2025-04-08): the original.
- [`open62541`](https://github.com/HMIProject/open62541) 0.12.1: Rust bindings to the C library open62541; needs a C build.

`deny.toml` allows MPL-2.0, with a comment naming `serialport` as the approved case. The connector is moving to its own
repository (`MIT OR Apache-2.0`, ADR 72h7), whose `cargo deny` policy was not read. As a separate bridge program (the
pattern above) the question does not reach the connector.

**Recommendation: watch (Proposal).** If a customer's shop asks, an adapter later: a separate member-client bridge,
never code in the connector. Question candidate 1.

## MTConnect

**What it is.** An open, royalty-free (the institute's words) standard of the MTConnect Institute (AMT) for reading
data from manufacturing equipment. Current model: 2.8 ([model.mtconnect.org](https://model.mtconnect.org/)).
- **Agent and adapter.** An **adapter** sits at the machine and sends raw values. The **agent** gives them meaning from
  a `Devices.xml` and serves them over HTTP (`/probe`, `/current`, `/sample`, XML or JSON) and, in agent 2.x, MQTT.
- **Read only by design.** The reference agent "follows a one-way, read-only information model, meaning it never sends
  instructions back to machines" ([cppagent README](https://github.com/mtconnect/cppagent)).
- **The data.** `Availability` (AVAILABLE, UNAVAILABLE); `Execution` (READY, ACTIVE, INTERRUPTED, FEED_HOLD, STOPPED,
  OPTIONAL_STOP, PROGRAM_STOPPED, PROGRAM_COMPLETED, WAIT); `ControllerMode` (AUTOMATIC, MANUAL, MANUAL_DATA_INPUT,
  SEMI_AUTOMATIC, EDIT); `Program`, `LineNumber`, `Block`; `PathFeedrate`, `PathPosition`; conditions (alarms). Names
  and values read in the institute's [MTConnectStreams 2.0 schema](https://schemas.mtconnect.org/schemas/MTConnectStreams_2.0.xsd).
- **SHDR**, the adapter protocol: plain text over TCP, one timestamped line of `key|value` pairs per change, for
  example `2025-05-01T10:24:31.123Z|Xpos|12.345`; the agent connects to the adapter, port 7878 in the reference
  configuration.

**Licences.** The reference C++ agent [cppagent](https://github.com/mtconnect/cppagent) is Apache-2.0 (v2.8.0.7,
2026-12-07). The XML schemas carry an AMT copyright with a BSD-style licence. The model documentation is AMT copyright,
redistributable only unmodified, and points implementers to the "MTConnect Implementer License or IP Policy".
"MTConnect" is a registered trademark of AMT. **Relation to OPC UA:** OPC 30070-1 models MTConnect in OPC UA, and
umati's [umatiConnect](https://github.com/umati/connect) (Apache-2.0) bridges OPC 40501 and MTConnect both ways.

**What it would mean for Curvyo.** Northbound only. An SHDR adapter is the smallest step of all four topics. A
proposed mapping **(Proposal)**:

| SHDR key | From |
|---|---|
| `avail` | AVAILABLE unless `state` is NoController |
| `execution` | Running → ACTIVE; Paused → FEED_HOLD; Idle, Ready → READY; AwaitingLocalStart → WAIT; Done completed → PROGRAM_COMPLETED; Done stopped or failed, Alarm → STOPPED |
| `mode` | Running, Paused → AUTOMATIC; Homing, Jogging, Framing, Focusing, Pulsing → MANUAL |
| `program`, `line` | `job_name`, `job.line` |
| `Xpos`, `Ypos`, `Zpos` | `position` |
| a condition | `alarm` |
| `path_feedrate` | not available: `Status` has no feed rate today |

It touches only `Status`. Not the machine config, the canonical text or hooks.

**What it does not give.** No job transfer, no control, no motion, by design.

**Fit for the customer's machines.** Medium for small shops that already run shop-floor monitoring; none for a hobby
user. It works the same for every family, because it only reports state.

**Effort: small.** A member client (1n95 slice B) that writes text lines to a TCP socket, plus one `Devices.xml`. No
dependency: SHDR needs none, and a crates.io search for `mtconnect` found no crate. The shop runs the agent itself.

**Recommendation: adapter later (Proposal).** A separate program on the published protocol, after 1n95 slice B, and
only on the customer's word, since it is a new feature that hands machine data to another program on the network.
Question candidate 1.

## umati

**What it is.** Not a protocol. umati ("universal machine technology interface") is a community and brand, started by
the VDW (German machine tool builders), with the VDMA as a core partner, that promotes OPC UA companion specifications:
"the global initiative for open communication interfaces for the machine building industries"
([umati.org](https://umati.org/)). About 25 companion specifications are published under it and about 30 are in work
(robotics, measuring systems, plastics, woodworking, machine tools, with OPC UA for Machinery at the centre). VDW's
brochure says the standards are published "with no license fee"
([umati info brochure](https://vdw.de/wp-content/uploads/2023/11/062343_umati_info-brochure_web.pdf)).

**What "umati-ready" asks.** No label or certification of that name was found. A partner "provide[s] machines or
software which implement OPC UA specifications that are endorsed by umati", following the community's guidelines on
security, access management and configuration ([partners](https://umati.org/partners/)); joining is by e-mail, and
fees were not found. Tools: [Sample-Server](https://github.com/umati/Sample-Server) (open62541, MPL-2.0),
[umatiGateway](https://github.com/umati/umatiGateway) (Apache-2.0: subscribes to an OPC UA server and publishes JSON
over MQTT to the demo dashboard [umati.app](https://umati.app)), umatiConnect (above).

**What it would mean for Curvyo.** Technically nothing beyond OPC UA: an umati machine is an OPC UA server with the
endorsed companion specs. Showing a machine on umati.app means sending its data over MQTT to an outside broker, which is
data leaving the machine (1n95 and R-SYS-007 exclude telemetry). A hobby or small-shop machine gains visibility at
trade-fair demos and the umati community's tools; it gains no function.

**Effort: large** (it is OPC UA's effort, plus the guidelines). **Dependencies:** as OPC UA.

**Recommendation: not for us now (Proposal)**; it follows OPC UA if that is ever built.

## raydriver daemon

**What it is.** The customer's "Raydriver Daemon" is the **raydriver daemon** of the RayForge project. It is a
process that runs next to the machine (for example on a Raspberry Pi in the workshop) and hosts the machine connection,
while RayForge runs on another computer on the network.
- **The repository is archived.** [`rayforge-org/raydriver`](https://github.com/rayforge-org/raydriver) (MIT, Rust
  with Python bindings, created 2026-09-21) is archived on GitHub (read-only); its last commit and last update are of
  2026-12-13, its last release v1.23.1 of 2026-11-26. Its README, since 2026-11-27: "Legacy repository. raydriver has
  been merged into raygeo and is no longer maintained."
- **What replaced it.** The drivers and the daemon live on in
  [`rayforge-org/raygeo`](https://github.com/rayforge-org/raygeo) (MIT, active: pushed 2026-12-17, release v2.9.3 of
  2026-12-10; `raygeo.driver.remote` in Python, `src/driver/core/remote/` in Rust; crate `raygeo` on crates.io, whose
  repository field still names `barebaric/raygeo`). The command keeps its name, `raydriver daemon`, and so do the
  config paths, `_raydriver._tcp` and `raydriver://` URLs. RayForge's remote driver imports
  `raygeo.driver.remote.client` (`rayforge/machine/driver/remote_driver.py`); its user docs:
  [Remote Devices](https://github.com/rayforge-org/rayforge/blob/main/website/docs/machine/remote.md).
- **What the archiving means.** Only the stand-alone package ended. The daemon, its protocol and RayForge's use of it
  are alive in raygeo. Everything below holds for raygeo; any future link or port targets raygeo, never the archived
  repository.
- **Wire.** "Length-prefixed JSON frames over TCP (optionally TLS): a 4-byte big-endian payload length followed by one
  UTF-8 JSON object. The envelope is a stable, versioned wire format, so third parties can drive daemons without this
  library" ([`protocol.rs`](https://github.com/rayforge-org/raygeo/blob/main/src/driver/core/remote/protocol.rs),
  protocol version 1). Messages: `auth`, `device/list`, `driver/list`, `session/open|attach|detach|close|command|property`,
  `client/list`, `welcome`, `event`, `ping`/`pong`.
- **Security.** One shared **token** per daemon (printed by `raydriver daemon add`); loopback may run without TLS; a
  non-loopback bind refuses to start without both a token and TLS; the client pins a self-made certificate.
- **Control.** One client at a time holds a **control lease**; others watch. Jobs run on the daemon and survive a
  client's disconnect; a reconnecting client resyncs progress from an event ring.
- **What it drives.** GRBL, a simple GRBL, Smoothieware, Marlin, OctoPrint, ESP3D and FluidNC sessions; Ruida jobs
  as rpascript. A job is the G-code text the client wrote (`run(gcode, op_map, op_estimates)`). The **client sends
  the dialect** (command templates) when it opens a session; the daemon resolves the device's protocol.
- **Also.** mDNS discovery (`_raydriver._tcp`, port 8765), advertised camera stream endpoints (video never crosses
  the control protocol), a protocol analyser with capture, replay and proxy.

**Compared with the Curvyo connector.**

| | raydriver daemon | Curvyo connector |
|---|---|---|
| Where it runs | next to the machine, Linux, macOS, Windows | next to the machine (Linux service, or started by the desktop app) |
| Wire | length-prefixed JSON over TCP, TLS off loopback | JSON over WebSocket, TLS 1.3 off loopback (ADR 7xv5) |
| Who may connect | anyone with the shared token | a client paired once by a SPAKE2 code, each with its own token; owner sees and revokes it |
| Roles | one control lease, others watch | owner and member; machine locks, settings locks, armed jog (#685) |
| Job | dialect G-code written by the client | today dialect text; after bkdk canonical RS274/NGC, translated by the connector |
| Dialect and machine config | the client's (sent per session) | the connector's (bkdk Frage 3drq C) |
| Safety limits | in the driver session (cancel and safety shutdown) | in the connector: travel box, locks, motion rules, laser off while jogging |
| Survives disconnect | yes | yes: a job in flight survives every disconnect (ADR 0070, m3wr) |
| Cameras | advertises stream URLs | 785t (concept) |
| Controllers | GRBL family, Smoothie, Marlin, OctoPrint, ESP3D/FluidNC, Ruida | GRBL family, HPGL, GPGL; LinuxCNC, Smoothie, Duet settings and Stop |
| Protocol spec | the Rust source, "stable, versioned" | golden messages today; a published spec in 1n95 slice B |

**What this means for bkdk and 1n95.**
- **It is a competitor, not a neighbour.** The raydriver daemon is RayForge's own answer to the problem the Curvyo
  connector solves. The 1n95 and bkdk premise that "foreign programs such as RayForge may use our connector" is
  weaker: RayForge now has its own remote path and needs ours only if its author wants it.
- **The directions are opposite where bkdk decided.** raydriver keeps the dialect in the client and streams the text it
  gets. bkdk keeps the machine config in the connector and translates canonical text there. A connector that spoke the
  raydriver protocol would either take dialect text from RayForge (bkdk's second input, ADR C5) without its own config,
  or need a mapping layer. Its single shared token and single lease are weaker than pairing with owner and member roles,
  so a raydriver front would have to keep Curvyo's pairing anyway.
- **1n95's "Python, so a reference to read and to port from, not a library to link" is out of date for the drivers.**
  raygeo is Rust (MIT, on crates.io, with feature flags to leave out the daemon and Python). For 1n95 slices H to J
  (Ruida, Epilog, xTool) linking raygeo's drivers becomes an option beside porting them. The customer accepted
  "port" with the 1n95 concept (PR #690), so a change is his: question candidate 3. Its size, its `tokio` stack and
  the drivers' maturity (Ruida marked buggy, xTool M2 "not yet validated against physical hardware") weigh against
  linking.

**Fit for the customer's machines.** It covers the same GRBL-family lasers and adds Marlin, Smoothie and Ruida. It has
no plotter (HPGL, GPGL), no embroidery and no mill dialect handling beyond streaming what it is given.

**Effort.** A raydriver-protocol front on the connector: **medium** (a small protocol, but its dialect, lease and token
semantics must be mapped onto bkdk and the role model). Curvyo as a raydriver client: **medium** (a second machine
link in the app beside the connector). Neither: none.

**Dependencies and licence.** MIT throughout (raydriver, raygeo, RayForge); the S-RF1 attribution rule of 1n95 applies
to any ported code. The protocol could be implemented without any of their code.

**Recommendation: neither now; watch (Proposal).** The customer talks to the RayForge author himself (1n95); the
answer decides the route. Question candidate 2.

## Comparison

| | OPC UA | MTConnect | umati | raydriver daemon |
|---|---|---|---|---|
| Kind | protocol and information models | read-only reporting standard | community and brand for OPC UA companion specs | a project's remote machine driver |
| Direction for Curvyo | northbound (southbound only for industrial CNCs, state only) | northbound | northbound | both: a competitor to the connector |
| Carries jobs or motion | job orders (40001-3), no motion, no G-code | no | as OPC UA | yes: G-code jobs, jog, home |
| Touches | `Status`, `Welcome`, service tasks, database entry | `Status` | as OPC UA | the whole protocol; dialect and config ownership (bkdk) |
| Fit for hobby and small shop | low | medium (small shops with monitoring) | low | high overlap |
| Effort | large | small | large | medium for either link |
| Licence | Rust crates MPL-2.0 | agent Apache-2.0; model AMT copyright | standards free of fee; tools Apache-2.0 and MPL-2.0 | MIT |
| Recommendation (Proposal) | watch; bridge later on demand | adapter later, as a member client | not for us now | neither now; watch |

## Question candidates

For the lead to put to the customer when it fits; ids are given when asked. None blocks current work.

**Question candidate 1: northbound reporting to shop systems.** Should a Curvyo-connected machine report its state to
shop software?
- A: not now.
- B: an MTConnect SHDR bridge as a separate program that pairs as a member client, after 1n95 slice B (small).
- C: an OPC UA server for the machine (40001-1 plus 40530 or a 40501-1 subset; large; feeding umati.app on top would be
  data leaving the machine and a decision of its own).

Recommendation A until a user asks; B first when one does. Default if unanswered: A.

**Question candidate 2: how RayForge and the Curvyo connector relate.**
- A: neither speaks the other's protocol; watch, and wait for the customer's talk with the RayForge author.
- B: the connector also speaks the raydriver protocol, so RayForge's "Remote machine (raydriver)" drives it (Curvyo's
  pairing and roles stay in front; RayForge sends dialect text, not canonical text).
- C: the Curvyo app also drives raydriver daemons, as a second kind of machine link.
- D: a RayForge driver or add-on that speaks Curvyo's published protocol (RayForge has a driver guide and an add-on
  template), written by the RayForge side or by us.

Recommendation A, with D as the route if the author is interested. Default if unanswered: A.

**Question candidate 3: RayForge's driver code for 1n95 slices H to J (Ruida, Epilog, xTool).** Only when slice H is
scheduled.
- A: port from RayForge's code with the S-RF1 attribution, as 1n95 says.
- B: link the `raygeo` crate's drivers (MIT, Rust) with default features off.

Recommendation A (one stack, no `tokio` driver layer beside the connector's own; their Ruida and xTool code is marked
buggy or unvalidated). Default if unanswered: A.

## Not verified

- Whether OPC 40502's commanded values and overrides are writable, and which ISA-95 job-control methods OPC 10031-4
  defines for 40001-3; both read only from tables of contents.
- OPC 40530's dependence on 40001-1, and its publication date beyond "VDMA 40530:2024-02".
- `async-opcua`'s companion-spec code generator and its supported security policies; its maturity beyond its version.
- The `cargo deny` policy of `curvyo/connector` (MIT OR Apache-2.0).
- The SHDR grammar beyond the one example line (conditions, multi-key lines, `* PING`); the terms of the "MTConnect
  Implementer License or IP Policy". Whether MTConnect 2.5 or later is approved as an ANSI standard.
- MTConnect "royalty-free" (from search summaries quoting the institute, not read on its page); OPC 30070-1 "v2.00
  (2019)" (from a search summary of the OPC Foundation page); the umati brochure's "no license fee" (from a search
  summary of the PDF).
- The exact day raydriver was archived: GitHub shows the repository archived with its last update on 2026-12-13, not
  the archive event itself.
- The exact wording "umati = companion specification + communication default requirements + quality assurance" (from a
  search summary, not read on a page); umati partner fees; who formally runs umati today (VDW's page names VDW contacts,
  umati.org names VDW and VDMA as partners).
- raydriver: whether `rayforge-org/rayforge` and `barebaric/rayforge` (1n95's source) are the same repository moved;
  the full message fields of protocol version 1; how safety limits work inside a hosted session; which machines it has
  been run against.
- Every state mapping above is a proposal, not checked against a running agent, client or dashboard.

## Sources

- OPC Foundation reference: [OPC 40001-1](https://reference.opcfoundation.org/specs/OPC-40001-1/1),
  [40001-1 §12 MachineryItemState](https://reference.opcfoundation.org/specs/OPC-40001-1/12),
  [OPC 40001-3](https://reference.opcfoundation.org/specs/OPC-40001-3/1),
  [OPC 40501-1](https://reference.opcfoundation.org/specs/OPC-40501-1/1),
  [OPC 40502](https://reference.opcfoundation.org/specs/OPC-40502/1),
  [OPC 40530-1](https://reference.opcfoundation.org/specs/OPC-40530/1),
  [MTConnect at the OPC Foundation](https://opcfoundation.org/markets-collaboration/mtconnect/).
- MTConnect: [model.mtconnect.org](https://model.mtconnect.org/),
  [MTConnectStreams 2.0 schema](https://schemas.mtconnect.org/schemas/MTConnectStreams_2.0.xsd),
  [cppagent](https://github.com/mtconnect/cppagent).
- umati: [umati.org](https://umati.org/), [partners](https://umati.org/partners/),
  [VDW on umati](https://vdw.de/en/technology-and-standardization/umati-universal-machine-technology-interface),
  [github.com/umati](https://github.com/umati), [umati.app](https://umati.app).
- Rust OPC UA: [async-opcua](https://github.com/FreeOpcUa/async-opcua), [opcua](https://github.com/locka99/opcua),
  [open62541 bindings](https://github.com/HMIProject/open62541).
- raydriver: [rayforge-org/raydriver](https://github.com/rayforge-org/raydriver) (README, `docs/daemon.md`),
  [rayforge-org/raygeo](https://github.com/rayforge-org/raygeo),
  [RayForge](https://github.com/rayforge-org/rayforge) (README, `website/docs/machine/remote.md`).
