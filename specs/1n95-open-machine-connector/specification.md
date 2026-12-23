# Open machine connector: machine knowledge moves into the connector, and other programs can use it

Status: Draft (concept epic, 2026-12-14; not buildable as a whole. Only slice A's database repository and its first entries may start before PR #685 merges; everything in a crate, including slice A's loader, copy and sync in `connector-core`, only after it. Fragen ez1f, hp73, 438y, y7ax, 5tsb, zys6 answered by the customer 2026-12-14; ADRs 72h7, 5wxg, e7py. The concept was accepted by the customer on 2026-12-14 with the approval of PR #690. Slice A's database repository exists: 53 entries (19 placeholders), variants, LightBurn import and export, downloads on https://curvyo.org/machines/; tag `v1` is still open.)
Priority: Should
Origin: Customer (the direction, 2026-12-14); the concept below accepted by the customer 2026-12-14 (PR #690); a slice's details stay **(Proposal)** until that slice is Ready

## Problem and goal

Customer, 2026-12-14: push the machine-specific things further into the connector; keep in the app only a machine-specific
job (G-code) generator; use the code and knowledge in RayForge (MIT) to support more laser cutters; pull the connector
and the machine database out so that **other programs can use them** ("a really great interface").

Today the connector is a clean pipe for GRBL-family, HPGL and GPGL, but the *meaning* of a machine is spread over the app:

- the app interprets controller settings (`take_read`, `controller_warnings`, `readFromMachine.ts`);
- the front end repeats the controller's state rules (`machineControls.ts`);
- the profile holds a second copy of the connection (port, baud) that the app writes into `connector.toml`;
- the GRBL planner exists twice, and the wire set (`Dialect`, `JobMode`) is closed and GRBL-shaped;
- `curvyo-connector-ctl` links `curvyo-laser-core`, so the connector cannot be built or used alone;
- the protocol is only defined by `tests/golden_messages.rs`, version 1 means exact equality, and a client does not
  say who it is.

Goal: after this epic a maker who owns a Ruida, xTool or Epilog laser (or a LinuxCNC, Smoothie or Duet machine) can use it
from Curvyo, and a third-party program can pair with the same connector, read the same device knowledge and send its own job,
with no Curvyo crate in between.

## What lives where (target)

| Part | Holds | Does not hold |
|---|---|---|
| **App** (`*-core` family crates, editor) | per family **job generator**: Curvyo document to G-code / HPGL / GPGL / Ruida job bytes; the profile (what the maker wants: operations, origin, heads); UI | what a controller setting means; controller state rules; port or baud; how a frame or jog is made safe |
| **Connector** (`connector-core`, `-io`, `-server`) | device behaviour per controller kind; settings catalogue and meaning, with warnings; live control (state, jog, home, frame, zero, hold, stop); safety limits (travel box, locks, motion rules); device knowledge it reads from the machine database; the connection; one planner for preview and checks | document, layers, operations, materials, anything of the editor |
| **Machine database** (own repo, CC0, pure data) | per machine: kind, controller kind, work area, travel, power and speed limits, settings the vendor recommends, tool-change description, each value with its source | code, logic, templates that run |

Rule of thumb: a fact about a machine is data in the database. A rule about how a controller type behaves is code in
the connector. A rule about what the maker wants drawn is the app.

## What moves (map from main, 2026-12-14)

| # | Today | Target | Risk | Slice |
|---|---|---|---|---|
| 1 | `connector_settings.rs` -> `laser-core::machine_profile_read::take_read` interprets `$$` into profile values | The connector answers a **settings view**: named, grouped, with unit, meaning and range, per controller kind; the app copies the answer into the profile and no longer parses controller text | Medium: `take_read` has laser tests and a profile format; the view must carry what the profile needs. Builds on #685's `$` catalogue (fv64, xw54), so after the merge | C |
| 2 | `ui-core/controller_warnings.rs` decides which readings are warnings | Warnings come from the connector with the view (same text, same severity) | Low | C |
| 3 | `frontend/src/lib/readFromMachine.ts` tests `name !== "GRBL"` | Test replaced by the connector's controller kind and capability list | Low (front end, guarded by tests) | C |
| 4 | `frontend/src/lib/machineControls.ts` repeats GRBL state rules (which button in which state) | The connector's status carries the allowed actions; the front end only draws them | Medium: a wrong rule moves the head, so every rule keeps its existing test (#685 hg07, 2sak) | C |
| 5 | Profile `Connection` (port, baud) duplicates `ControllerConfig`; the app writes `connector.toml` from it (ADR 0107, `launch.rs`) | The connector owns the connection; the profile keeps at most a connector reference (name or id) | High: accepted behaviour changes and a profile `format_version` step; **customer asks first (CLAUDE.md §3)** | D |
| 6 | Frame text written by the app (`job_write_frame.rs`, `gcode/frame.rs`) and policed by the connector | The app sends a frame **intent** (rectangle, speed, power rule) and the connector writes the lines for its controller kind; for a controller it does not know it still accepts text with the checks of today | Medium: an additive message; older connectors answer `UnknownType`, the app falls back | D |
| 7 | Two GRBL planners: `connector-core::virtual_grbl` (editor-wasm CNC session) and `laser-core/job_motion.rs` | One planner in `connector-core` (pure, wasm32), used by the editor preview and the connector's checks | High: the preview's numbers must not change; golden preview timings pin the move | E |
| 8 | Wire `Dialect` (gcode, hpgl, gpgl) and `JobMode` (laser, spindle) closed | A job carries a **format name** and the connector lists the formats and modes it takes (`capabilities`); unknown name is refused with a clear error, never guessed | Medium: wire change, additive and optional; version negotiation (slice B) first | B, E |
| 9 | `connector-ctl` depends on `laser-core` (`analyse`) | `analyse` lives in `connector-core` or a small `-core` crate; `ctl` builds with no Curvyo family crate | Medium: moving code across crates; one ADR on the crate layout (architect) | D |
| 10 | Dialect tables per family (cnc-core 13 descriptors, laser grbl and grblhal writers) | Stay in the app: they are the generator. RayForge's template-per-command idea is considered for the *new* laser formats only (see RayForge) | Low | G |

Not moved (decision of this concept): the job generators, the machine profile as the maker's intent, materials, test
grids, the editor's own preview drawing.

## The open connector

Where it lives (Frage hp73 B, [ADR 72h7](../../docs/adr/72h7-connector-in-its-own-repository.md)): the connector crates
(`connector-core`, `-io`, `-server`, `-ctl`) and `curvyo-dnssd-io` move with their history to the public repository
https://github.com/curvyo/connector, after #685 merges and after `-ctl`'s edges to `laser-core` and `storage-io` are cut.
Curvyo takes them as a git dependency pinned by tag, like `vectrace`. The app's use of the client, the editor glue, the
Machine pane and this spec stay here. Licences (Frage 438y A): crates MIT OR Apache-2.0, protocol spec and conformance
cases CC0; precondition: written consent of every copyright holder of the moved code (ADR 72h7 decision 3).

What a third party gets, in this order of delivery (slice B first; details [ADR e7py](../../docs/adr/e7py-open-connector-protocol.md)):

1. **A published protocol spec** (`docs/protocol/connector-protocol.md` in `curvyo/connector` plus one example JSON per
   message as the machine-readable part): framing (WebSocket over
   TLS 1.3, one JSON frame per message, `ws://` only on loopback, ADR 7xv5), every message and field, errors, the job
   state machine, the pairing handshake (SPAKE2 code to token), roles and lock rules. Today only the golden file defines it.
2. **Version negotiation instead of exact equality.** Hello carries the client's lowest major (`protocol`, as today) and
   optional `protocol_max` and `minor`; the connector answers the major and minor it will speak or refuses with the range
   it supports. New messages stay additive (serde
   optional); a message a peer does not know is answered `UnknownType`, never a dropped connection. Rule: one major
   version number, minor additions never break an older client.
3. **Client identity.** `Hello.software` (name, version) is recorded when a client pairs and shown in the owner's client
   list. It is **information, not authentication**: the token and role decide what a client may do.
4. **A client library** (Rust crate, `curvyo-connector-client`: connect, pair, status, jobs, jog, with no dependency on
   Curvyo family crates, builds for wasm32 where I/O allows) and `curvyoctl` as its first user and as the working example.
5. **Conformance tests**: a language-neutral suite (recorded message sequences and expected answers, run against the
   virtual GRBL and the fake controller) so another implementation, client or server, can be checked.
6. **Docs for third parties**: how to pair, how to submit a job, what the roles allow, how to read the database, a
   minimal example program.

What a third-party program can and cannot do (**Proposal**, same rules as `curvyoctl` today):

- It pairs by the one-time code the owner issues; the owner sees its name and may revoke it. It never pairs by itself.
- Its role is what the owner chose: **member** (read status, queue and read jobs) or **owner** (motion, settings write,
  config). Motion-class messages need owner and the machine locks of #685 (slice 2 there) apply to it like to Curvyo.
- It cannot bypass the connector's safety limits (travel box, laser off while jogging, locks, hold on disconnect); those
  are enforced in the connector, never in a client.
- It cannot read other clients' tokens, the config of another machine, or anything of a Curvyo document. The connector
  holds no document.
- Nothing leaves the machine through the connector: it listens on the local network only, has no cloud and no telemetry;
  `Hello.software` is stored locally. Publishing the spec and the crates is not data leaving the machine (Frage 438y A).
- Frage 5tsb A: this is all; no capability limit per client and no allow-list.

## Machine database

**This epic takes over slice 8's database from `specs/3q0n-machine-setup-and-jog`** (impa will not build it and drops
slice 8 from the plan text; [ADR 5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md)
supersedes decisions 3 to 5 of ADR qhxy, keeps 1 and 2, and moves 6 to slice F). Reused unchanged: the public repository
`curvyo/machine-database` (CC0 1.0, Frage nzc7 A), curated from vendors' public manuals, every value with its source,
the device files that ship inside LightBurn or Fusion never read (Frage 7z3y A; a LightBurn profile the machine's vendor publishes counts as a vendor source, and `scripts/lightburn.py` imports from and exports to LightBurn, Frage w5wf A), one TOML per machine `data/machines/<id>.toml`, `schema = 1`,
values `{ v, src, at }`, unknown key is an error, releases are tags `vN`, `scripts/check.py` as a contributor courtesy,
S8-C1 to S8-C8 and S8-C15 to S8-C17 as the criteria for the data and the app's loading.

What changes by the concept (only these, as ADR qhxy amendments):

- Entries gain what the connector needs: **controller kind** (an open slug; the known names are listed in the
  database's `SCHEMA.md`, for example `grbl`, `grblhal`, `fluidnc`, `linuxcnc`, `mach4`, `masso`, `ruida`,
  `smoothieware`), maximum power and speed, laser data (optical power, wavelength, S value scale), and an optional
  **connection hint** (`[connection]`: transport and baud), never a user's own address.
- **Placeholders** (`status = "placeholder"` with a `note`): a machine known to exist but not yet described by vendor
  documents. It is listed, never picked and never drives a machine.
- **Variants** (`[[variants]]` with `axis`, `id`, `name` and their own values): interchangeable modules and extensions
  in one entry. A combination is one variant per axis laid over the base; when chosen variants disagree on a key, the
  key is unknown for that combination. The first variant of each axis is the default. `scripts/machines.py` is the
  reference expansion; the Rust parser in `connector-core` gives the same combinations (golden test against it).
- **One database, a copy in the app and one in the connector** (Frage ez1f C). There is one source copy with its parser,
  in `curvyo-connector-core`; the app embeds it through its connector dependency and the connector binary embeds it too.
  The two can differ in the field ("connector and app can have different states; they must then be synchronised",
  customer). **Sync rule:** `Hello` and `Welcome` carry `machine_db { schema, release, sha256 }`; with the same schema the
  higher release wins as a whole, and the older side takes it over the paired connection, checks the hash, parses every
  entry and keeps its own copy on any failure. The app keeps a fetched release for the session; the connector takes a
  push only from an owner and stores it until its own embedded release catches up. Nothing comes from the internet, and an
  entry is never a safety limit (ADR 5wxg).
- The new fields enter `schema = 1` before tag `v1`.
- The assistant's tool-change steps and `ProbeZ` (S8-C9 to S8-C14, S8-C18) are not data; they are slice F here, after
  impa's slices 7 and 1b are merged.

## RayForge

Source: `barebaric/rayforge`, commit 02037c8, MIT (no copyright-holder line; author Samuel Abels), no GPL, AGPL or LGPL anywhere;
dependencies `raygeo` (MIT, holds the Epilog encoder) and `ruida-pa` (MIT, Steve Isaacs). Python, so it is a reference to
read and to port from, not a library to link.

**We take:**

- Protocol knowledge for the new laser controller kinds: **Ruida** (UDP, TCP, USB; magic byte 0x88, `.rd` files, captures
  from `ruida-pa`), **Epilog** (job encoder from `raygeo`), **xTool D1 and M2** (Wi-Fi). RayForge marks Ruida as known
  buggy and xTool as experimental, so every port is checked against a simulator or captures first.
- The idea of **dialect as data**: a template string per command (laser on, linear move, air assist, home, preamble,
  postscript) as the way to describe the *new* G-code laser controllers (Smoothie, Marlin-like, FluidNC) without a Rust
  function each. The templates are our own text.
- Its list of laser models as a **hint of which machines exist**, not as data, and its values as a **cross-check**: a
  value entered from a vendor manual that differs from RayForge's is looked at again (Frage zys6 A).

**We do not take:**

- The device profile YAML (43 folders, 75 files). It is MIT, which cannot be relicensed to CC0, and copying it
  systematically carries database-right risk in the EU. Values enter the database only from vendor manuals with a source
  per value, RayForge's number serving at most as a pointer to the right manual page (Frage zys6 A). The customer contacts
  the RayForge author himself; we do not.
- Its Python code as a dependency, and add-ons that RayForge sells.

**Attribution rule for ported code (binding, S-RF1):** every ported file keeps RayForge's MIT notice and names the
source file and commit in a header comment; the repo's `NOTICE` (or third-party licence list that `cargo deny` and the
about page already use) lists RayForge, `raygeo` and `ruida-pa` with their MIT texts; a PR with ported code names the
files in its review guide; the MIT notice stays in files that are ported and later changed. No RayForge text enters the
CC0 database repository.

RayForge's own remote path, the raydriver daemon (`rayforge-org/raydriver` archived; it lives on in `rayforge-org/raygeo`, Rust, MIT), and how it compares with
this connector: [connector-neighbour-standards.md](../../docs/guides/connector-neighbour-standards.md) (2026-12-17).

## Slices (ordered)

A slice is one PR the customer can try end to end. Invisible parts are commits on the same branch.

| Slice | Delivers (demo) | Needs |
|---|---|---|
| **A** Machine database | Maker picks a ready-made machine in Set up and the profile fills; public CC0 repository exists; app and connector sync their releases | ADR 5wxg. The data repository and the first entries (52 on 2026-12-14) may start **before** #685 merges (no Curvyo crate touched). The picker needs the Set up tab of #685, so the PR waits for the merge |
| **B** Open protocol | The Machine pane shows the connector's protocol version and the paired clients by name (curvyoctl, Curvyo); an older or newer client now works; `docs/protocol/connector-protocol.md` and the conformance suite exist | After #685 merges (messages and `Hello` change there); built in `curvyo/connector` once moved (ADR 72h7, e7py) |
| **C** Settings meaning in the connector | The Settings tab and "Read from machine" behave as before for GRBL and now come entirely from the connector's view; controller warnings appear from the connector | After #685 (fv64, xw54 are the base) and slice B |
| **D** Standalone connector | `curvyo-connector-server` and `curvyoctl` build and run without any Curvyo family crate; one connection record; frame intent | The crate edges come first, right after #685, as the precondition of the move (ADR 72h7 decision 4); the rest after slices B, C; Frage on profile `Connection` change (row 5) |
| **E** One planner, open formats | The preview and the connector's checks give identical numbers from one planner; the connector lists the formats it takes | Slice D |
| **F** Pick a machine and probe trial | The Set up tab's pick-a-machine step (fills the profile from a database entry) and the `ProbeZ` trial of the tool-change assistant. The Tool change, Change position and Plate or Sensor position steps are built by impa in 3q0n slice 7 (UX decision D24), not here | Slice A, impa's 1b and 7 merged |
| **G** Third-party client | `curvyo-connector-client` crate, the docs and an example program that jobs a file to a fake controller | Slices B to E; licence and rules settled (Frage 438y A, 5tsb A) |
| **H to J** New laser controller kinds | One kind per PR, each with a simulator or captured trace and hardware tried by the customer when available | Slices B to E; ADR per kind; order (Frage y7ax A): after 8dpk's GRBL family, LinuxCNC, Smoothie, Duet come Ruida, then xTool, then Epilog; every kind is done ("we have to go through all of them anyway", customer) |

## Acceptance criteria (draft, numbered per slice; binding only when a slice is Ready)

**Slice A: machine database**

1. Given the repository `curvyo/machine-database`, then it holds `LICENSE` with CC0 1.0, a README naming the licence
   and the entry shape, `data/machines/`, `scripts/check.py`, and tag `v1` (as S8-C1; the CI pin job `machine-database-pin`
   as in qhxy).
2. Given an entry, then every value other than `schema`, `id`, `name`, `sources` is `{ v, src, at }`, `src` names a
   source, an unknown key fails the gate with file and field (as S8-C3).
3. Given an entry with `controller` of a kind the app does not know yet, then it is listed as "not supported yet" and
   never silently turned into GRBL; given a placeholder entry, then it is listed as "known, not yet described" and
   cannot be picked.
4. Given Set up, step 1, when the maker picks an entry, then the profile is filled, no byte is sent to a machine, and
   the vendor-recommended settings appear as changed rows that only Write sends (as S8-C7).
5. Given the build, then no network access happens and no URL of the repository appears outside `PIN`, scripts and docs
   (as S8-C2); no LightBurn or Fusion file name appears in the tree (as S8-C6).
6. Given an app and a connector with the same `schema` and different releases, when the app connects, then afterwards
   both use the higher release: a newer connector's entries appear in the app's picker for the session; an owner app with
   the newer release pushes it and the connector serves it to other clients; a member or third-party client never pushes
   (one test per case against the fake connector).
7. Given a received release with a wrong hash, another `schema` or one entry that does not parse, then the receiving side
   keeps its own release and the Machine pane names both releases; given a pushed release, then no connector limit
   changes (ADR 5wxg decision 6).
8. Given an entry with variants, when the maker picks it, then Set up shows one choice per axis with the first variant
   preselected and fills the profile from the chosen combination; a value the chosen variants disagree on stays unset,
   and a combination without a work area cannot be picked.

**Slice B: open protocol**

1. Given a client with `protocol_min..max` containing a version the connector speaks, when it says Hello, then the
   connector answers the chosen version and minor and the session works; given today's connector (exact equality) and a
   client sending `protocol: 1, protocol_max: 2`, then the session works; given no overlap, then the answer names the connector's
   range and the connection closes cleanly (test with a fake older and a fake newer client).
2. Given a message type the peer does not know, then the answer is `UnknownType` and the connection stays up (golden).
3. Given Hello with `software { name, version }`, when the client pairs, then the owner's client list shows the name and
   version; given a client paired before this slice, then the list shows "unknown client" until its next Hello, and
   everything else is unchanged (`software` and `version` are required in Hello already, ADR e7py).
4. Given `docs/protocol/connector-protocol.md`, then a test lists every message in `tests/golden_messages.rs` and fails when one
   has no section in the document (the spec cannot rot).
5. Given the conformance suite, then it runs against the fake controller and the virtual GRBL in CI and a deliberately
   broken server (a test double) fails it.
6. Given `curvyoctl --version`, then it prints its protocol range and the connector's it talked to.

**Slice C: settings meaning in the connector**

1. Given a GRBL or grblHAL controller, when the maker reads from the machine, then the profile values equal those of today
   for the fixtures of `machine_profile_read` (golden: same inputs, same profile).
2. Given the connector's settings view, then each row has name, unit, meaning, range and an optional warning; a setting
   unknown to the catalogue is shown raw, never dropped.
3. Given `take_read`, `controller_warnings` and `readFromMachine.ts` after the slice, then none parses controller text or
   tests a controller name; a test greps for it (like S8-C6's check).
4. Given a controller kind other than GRBL, when the connector gives a view, then the front end shows it with no change
   in code (checked with the fake controller declaring another kind).

**Slice D: standalone connector**

1. Given `cargo tree -p curvyo-connector-ctl`, then no `curvyo-*-core` other than `curvyo-connector-core` appears
   (CI check).
2. Given a profile with a connector reference instead of port and baud, when the app starts, then the connection of the
   connector is used and `launch.rs` writes no `connector.toml` from the profile (only after the customer's answer to the
   open Frage on row 5; a profile with the old keys still opens and converts).
3. Given a frame intent, then the connector's lines for GRBL equal the lines the app wrote before (golden), the laser is
   off while moving, and an older connector answers `UnknownType` so the app falls back to its text.

**Slice E: one planner and open formats**

1. Given the golden preview timings and move counts of the laser and CNC preview, then they equal today's after the
   planner moves (same fixtures, tolerance stated per fixture).
2. Given `Capabilities`, then it lists format names and modes; a job with a format not listed is refused with
   "format not supported by this machine" before any byte is sent.

**Slice F: assistant steps** as S8-C9 to S8-C14 and S8-C18 of `3q0n`, unchanged and renumbered here; not repeated.

**Slice G: third-party client**

1. Given the example program built against the client crate only, when it pairs with a connector running the fake controller
   and sends a job, then the job state is `Done` and no Curvyo family crate is in its dependency tree.
2. Given a client with member role, when it sends a motion message, then it gets `OwnerRequired` and the controller sees
   no byte.

**Slices H to J: a new controller kind** (per kind; the numbers repeat for each)

1. Given a simulator or a recorded trace of the controller, then the connector connects, shows status, accepts a job from the
   app's generator and runs it to `Done` (test with the simulator; no hardware needed for the test).
2. Given the controller, then jog, home, hold and stop follow the same rules as the GRBL family and every safety limit
   of the connector (a table of rules with one test per row).
3. Given the controller's settings, then the settings view shows them with meanings and warnings (slice C's rules).
4. Given ported RayForge code, then S-RF1 holds (headers, `NOTICE`, review guide).
5. Given a machine in the database with this controller kind, when picked, then Set up fills the profile (slice A).
6. Given a real machine of the kind, then the customer tries it and a cut matches the preview (checked by the customer,
   marked in the PR).

## Customer questions (answered by the customer 2026-12-14)

**Frage ez1f (DBHOME): Where does the machine database live at run time? Answered C (customer, 2026-12-14).**
- A. Vendored copy in the app only (ADR qhxy as it stands); the connector reads what the app sends it.
- B. The connector holds the data and serves it to clients; the app asks the connector (needs a connection to pick a machine).
- C. One database, two vendored copies at the same tag: the app (for Set up, works without a connector) and the connector
  (for settings meaning, limits and for third parties); a CI check keeps the tags equal.
- Recommendation: **C**. The maker can pick a machine before any connector is running, and the connector is usable alone.
- Answer: C, with "connector and app can have different states; they must then be synchronised". Sync rule and home: ADR 5wxg.

**Frage hp73 (REPO): Where does the open connector live? Answered B (customer, 2026-12-14).**
- A. Stays in this monorepo; publish the spec document and the client crate from here.
- B. Own repository `curvyo/connector` now (core, io, server, ctl, spec, conformance suite), taken in here as a pinned
  git dependency like `vectrace` (ADR 0048).
- C. Monorepo now, split into its own repository when the protocol has been stable for one full version (slices B to E done).
- Recommendation: **C**. The protocol still changes with #685; a split before B to E costs two repositories of churn.
- Answer: B; the repository https://github.com/curvyo/connector exists (public, empty). The move waits for #685 and the crate edges: ADR 72h7.

**Frage 438y (LICENCE): Under which licence do we publish the protocol, the client crate and the connector? Answered A (customer, 2026-12-14).**
- A. Protocol spec CC0, client crate and connector crates MIT or Apache-2.0 (permissive, any program may use it).
- B. The licence this repository has today for everything (no new decision).
- C. Spec CC0 and client crate permissive; server crates under the repository's licence.
- Recommendation: **C**. A third-party program must link the client freely; the server is not needed by them.
- Answer: A. Precondition: written consent of every copyright holder of the moved AGPL code (ADR 72h7 decision 3).

**Frage y7ax (ORDER): Where do the laser controller kinds fit in the order of Frage 8dpk (GRBL family, LinuxCNC, Smoothie, Duet)? Answered A (customer, 2026-12-14).**
- A. Keep 8dpk and append the lasers: ... Duet, then Ruida, xTool, Epilog.
- B. Ruida right after the GRBL family (most CO2 lasers use it and it is what the epic is for), then LinuxCNC, Smoothie,
  Duet, then xTool and Epilog.
- C. All lasers first: Ruida, xTool, Epilog, then LinuxCNC, Smoothie, Duet.
- Recommendation: **B**. The customer's goal is more laser cutters; 8dpk's CNC order stays intact. Smoothie also serves
  lasers (RayForge has two Smoothie profiles), so its place stays third.
- Answer: A, "we have to go through all of them anyway".

**Frage 5tsb (CLIENTS): What may a third-party client do? Answered A (customer, 2026-12-14).**
- A. As `curvyoctl` today: pairs by one-time code, role set by the owner, name shown (information only), safety limits in the
  connector. No new mechanism.
- B. A plus an owner-chosen **capability limit** per client (for example read-only, or no settings write) enforced in the connector.
- C. A plus an allow-list: only clients whose `software` name the owner approved may connect.
- Recommendation: **A** now, **B** later if a real third party asks. `Hello.software` can be forged, so C gives
  no security.
- Answer: A (ADR e7py decisions 3 and 6).

**Frage zys6 (RAYDATA): How do we get RayForge's device knowledge into the database? Answered A (customer, 2026-12-14).**
- A. Never copy; re-enter facts from vendors' manuals with their source (RayForge only as a pointer).
- B. A, and also ask the RayForge author for a CC0 release of `resources/devices/` (an e-mail; no app data leaves the machine);
  if granted, import with credit.
- C. Import the YAML under MIT as a separate, non-CC0 data pack with its `NOTICE`.
- Recommendation: **B**. It costs one e-mail, and A carries on whatever the answer.
- Answer: A; RayForge's values serve as a cross-check hint; the customer contacts the RayForge author himself.

Also for the customer later (not a blocking Frage): row 5 (profile `Connection` replaced by a connector reference) changes accepted
behaviour and the profile format; it is asked in slice D's own spec before it is built.

## Out of scope

- Any change to `specs/3q0n-machine-setup-and-jog` or to the connector crates before #685 merges.
- A universal machine abstraction (CLAUDE.md §6: one machine family at a time, no trait before a second implementation).
- A cloud relay, remote access over the internet, accounts, telemetry, an online database service.
- Moving the job generators, materials, test grids or any document logic into the connector.
- Machine families other than lasers for the new kinds (LinuxCNC, Smoothie, Duet stay in 3q0n slice 10 and Frage y7ax's order).
- Embroidery machine communication.
- Making the protocol binary or replacing WebSocket, TLS or SPAKE2.
- Selling or supporting third-party programs; the spec is published as is.

## UX notes

(filled in by ux-engineer before a slice is Ready; visible changes are the pick in Set up (A), client names and protocol
version in the Machine pane (B), and nothing new for D and E. Settings rows keep today's look in C.)

## Links

Requirements: R-SYS-002 (offline), R-SYS-007 (no telemetry), R-MFG-007.
Specs: `specs/3q0n-machine-setup-and-jog` (slices 1b, 7, 8, 10; PR #685), `0118`, `0161`, `qg91`.
ADRs: 0035, 0071, 0070, m3wr, 0107, 0112, g7d3, 7xv5, 0048 (vectrace as the pattern for an external crate), fv64, xw54,
qhxy (superseded in part by 5wxg), [72h7](../../docs/adr/72h7-connector-in-its-own-repository.md) (own repository,
licence, move), [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md) (database home and
sync), [e7py](../../docs/adr/e7py-open-connector-protocol.md) (open protocol). Still to come per slice: planner location
(E), controller kind extension (H). Per-feature notes: [adrs.md](adrs.md).
External: https://github.com/barebaric/rayforge (MIT), https://github.com/curvyo/connector, https://github.com/curvyo/machine-database, https://github.com/curvyo/machine-simulations.
PR: #690 (concept).

Relation (2026-12-22): `specs/cac8-machine-follows-the-controller` slice 3 (Ready) builds this epic's slice A on the app side (vendored copy with `PIN`, loader, picker; criteria A-1 app half, A-2, A-3, A-4, A-5, A-8 are carried there as its criteria 29, 30, 17, 18, 31, 32) before the rest of this epic; A-6 and A-7 (release sync with the connector) stay here. Open there: Frage sd6m (pin to tag `v1` or to main's commit; default main's commit until the tag exists).
