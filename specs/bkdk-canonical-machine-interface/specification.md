# Canonical machine interface: one G-code language into the connector, dialects in one place

Status: Done (PR #775; slices 2 to 5, the cut to `curvyo/machine-formats` v0.1.0 and slice 2b Outputs from operations and the wider hand switch, criteria S2b-C1 to S2b-C16, Fragen 0rf4 B and 4bxh B + C answered 2026-12-27, built and verified 2026-12-27). Before: In progress (PR #775; slice 2b Outputs from operations and the wider hand switch: Ready 2026-12-27, criteria S2b-C1 to S2b-C16, Fragen 0rf4 B and 4bxh B + C answered 2026-12-27, built 2026-12-27 in steps Q1 to Q8, PR pending). Before: Done (PR #775; slices 2 to 5 and the cut to `curvyo/machine-formats` v0.1.0, 2026-12-27; Fragen 0rf4 and 4bxh carry built defaults). Before: In progress (slice 5 The other families' writers: criteria S5-C1 to S5-C11 written 2026-12-27, built 2026-12-27 in steps W1 to W6, PR pending, no Frage open; slice 4 Further G-code laser dialects: criteria S4-C1 to S4-C15 written 2026-12-27, built 2026-12-27 in steps L1 to L8, PR pending, no Frage open; slice 3 Smoothie and Duet jobs: criteria S3j-C1 to S3j-C16 written 2026-12-27, built 2026-12-27 in steps Q1 to Q8, PR pending; slice 2 Outputs, criteria S2-C4, C7, C11, C12, C15 restated 2026-12-27 to the built words: criteria S2-C1 to S2-C17 written 2026-12-27, UX notes section to follow, Fragen 0rf4 and 4bxh carry built defaults; slice 1: PR #763 merged; slice 1b: PR #767; Frage r4q1 answered 2026-12-26 (no fallback: what canonical cannot say gets an extension, E6 to E8, criteria S1b-C32 to S1b-C36) and Frage ndek answered A (as built)). History: concept 2026-12-15; `linuxcncrsh` probe 2026-12-23 (see "Probe result"); spike 2026-12-17; revised 2026-12-17 for Frage mhd0 B and Frage 3drq C; revised 2026-12-23 by the product owner: slices 1 and 1b have numbered acceptance criteria, restated after the architect's ADRs and three reviews. Revised again 2026-12-23 for the customer's answers given in chat that day: Fragen fssz C, hcqq B, 0wpc B, 7c26 A, js0z A, 2xpa B and vg4t B are answered; Frage 0faj is answered in his words and is moot, because the probe found the file run (nothing to confirm); Frage 9xh5 was answered C on 2026-12-24, so every Frage of the 2026-12-23 batch is answered. None blocks the start of slice 1, and nothing is built before it.
Priority: Could (Should once a second live G-code controller kind is scheduled)
Origin: Customer, 2026-12-15 ("only an idea for now: plan it in theory, refine it, play it through, carry it out later if it fits"). The measurements are the architect's; every design choice below is **(Proposal)**.

## Revision of 2026-12-23 (product owner): what changed since the concept

Read this before the concept text below. The concept stays as the design record; where it disagrees with this section,
this section wins and the concept paragraph carries a "Replaced" note. Everything marked **(Proposal)** is the product
owner's and vetoable at the demo; the customer's own words are only Frage mhd0 B, 3drq C, ete8 A and the rest of
"Customer questions".

Facts read in the code and in the specs on 2026-12-23 that the concept did not have:

- **Restart is now "Continue job".** `specs/x0k2-continue-job` slice 1 is on main (the row offers **Continue job** in
  place of **Restart from line**; a mill job can be continued, PR 719's retract and spin-up are built, Frage zgx8 A is
  done). The concept's "restart is refused for mill jobs until the fix is tried" and its R2 (measured against
  `restart_line`) are **replaced** by "Resume on the sent text", S1-C24 and S1-C25 below. PR 752 (x0k2 slices 2 to 8,
  open) adds the connector's rewriting of **sent lines** under a shift or a turn (`curvyo-connector-core/src/turn/`, not
  on main). It acts on the dialect text the connector holds, so a canonical job is first translated and then shifted or
  turned: no conflict, and no criterion here asks for a turn of canonical text.
- **The job map exists.** `SubmitJobMap` (x0k2 adrs X1) names a mill job's operations and pass starts by **line**
  (`curvyo-connector-core/src/job_map.rs`, `fits(lines)`); `SubmitChangePlan` names hold lines. Both are keyed to lines
  of the sent text today; a canonical job's map is keyed to **blocks** (S1-C23), and the connector plans its tool change itself, so `SubmitChangePlan` is not used for it.
- **LinuxCNC takes Stop and settings only.** `curvyo-connector-io/src/hub/stop_only.rs` answers every job, point and
  motion message `NotForController` ("Not for LinuxCNC yet", `3q0n` S10a-C9). Slice 1 lifts this for the **job**
  messages only (S1-C27); jog, home, probe and points stay refused.
- **`curvyoctl` has no `send` command** (commands read in `curvyo-connector-ctl/src/args.rs`: `analyse`, `identify`, `ports`, `apply-config` and
  `get-config` for `connector.toml`, `status`, `confirm-start`, `stop`, `unlock`, `fixed`, `jobs`, `audit`, `pair`,
  `clients`, `revoke`, `reset`, `login`, `logout`, `points`, `goto`, `hook`, `jog`, `settings`; `jobs` only lists). The concept's `curvyoctl send part.ngc` is **not built**
  (Frage fssz C, 2026-12-23): there is no `send` command; a hand-written file reaches the connector through the app's
  Send job... (S1b-C30).
- **The machine database is vendored** in `curvyo-connector-core` (cac8 slice 3; `curvyo-connector-core/machine-database/`
  on `story/continue-job-and-machine-database`, PR 752). A new machine config may start from an entry's controller kind
  (S1b-C24); its entries carry a controller and no dialect key today, so a new config takes the controller kind's default dialect key.
- **`3q0n` S1-C12 was amended by `cac8`** (Frage 0bj4 B, 5e5q A): a read of settings no longer fills the profile. The
  concept's sentence "the profile's maximum power stays filled from the read (3q0n S1-C12)" is **replaced**: the
  translator scales a laser `S` with the maximum the connector read from the controller; the profile holds the number the
  maker accepted through **Take from machine**; a difference between the two is shown by `cac8`'s block "Differs from
  machine" and is not this story's. No third copy is made.
- **The tool table is `cac8` slice 4** (Frage fr9x, default A). It uses the config's store and mechanism as a second
  record and therefore waits for slice 1b of this story; this story builds nothing of it.
- **`Dialect` on the wire is `gcode | hpgl | gpgl`** (`curvyo-connector-core/src/dialect.rs`), `SubmitJob` carries
  `dialect`, an optional `mode` and `RejectReason` has no case for text that is not canonical. `rs274ngc` is a new
  format word and `NotCanonical` a new reason: additive minors under ADR e7py.

**How the customer tries each slice.** Slice 1: send a CNC job from Curvyo to the LinuxCNC simulator
(`curvyo/machine-simulations`), watch it run, stop it and continue it. That is the whole slice-1 demo: there is no
`curvyoctl send` (Frage fssz C), and the canonical wire is shown by gate tests only. `linuxcncrsh` runs a job
(probe of 2026-12-23, see "Probe result"), so slice 1 does not wait; there is no second demo to fall back on. Slice 1b: pair two
clients (two Curvyo installs) with one connector, edit a header line in one and
see it in the other, move a profile's setup to the connector with one press, send a hand-written `.ngc` that begins
with the E1 line through Send job... to the virtual GRBL and to the LinuxCNC simulator, and export an SD-card file
offline.

**Slice shape.** Slice 1 and slice 1b are two PRs, 1b directly on main after 1 (never stacked, never one on the other's
branch). Invisible work (the formats crate, the typed program, the text form, the translator) is commits on slice 1's
branch. Slice 1 is tryable by itself (its demo is LinuxCNC); slice 1b is tryable by itself (its demo is the shared
config) and changes accepted `3q0n` behaviour.

## Problem and goal

Customer, 2026-12-15 (translated): get the G-code dialects out of Curvyo and build a proper interface to the connector that
not only Curvyo but other programs (for example RayForge) can use; stay close to NIST RS274/NGC, with switches for PWM,
relays and a camera connection. The connector moves to its own repository `curvyo/machine-connector`; the machine database
exists (`curvyo/machine-database`). Purpose: relieve Curvyo and bundle machine dependence in **one** place. "If in the end
we complicate everything, we gain nothing." The connector can pre-process cameras, must map G-code to the canonical functions
so an aborted or paused job resumes easily, and the G-code must stay downloadable for machines that cannot be connected (SD card).

His sketch: app → canonical RS274/NGC → HTTPS → connector (dialect translation, streaming over USB, serial, Ethernet, TCP;
relays, PWM; cameras, air pump, lights) → GRBL, LinuxCNC, Smoothieware ...

## What exists (measured on main and on PR #685, 2026-12-15)

| Where | What | Size |
|---|---|---|
| `curvyo-cnc-core/src/gcode/` | One move loop over the typed `CncJob` (`write`, `move_lines`: move index to output line). 12 dialects are **already data**: one `Dialect` table each (`Rules`: preamble, tool change `ManualPause{stop, probe}` or `M6(LengthOffset)`, drill plain or canned `G98 G81/G83`, dwell unit, comment style, end, arcs helical/flat/chords), ADR g7d3 | 1,590 lines; tables 507 (12 files of 16 to 33 lines + registry 180); loop 304 |
| CNC goldens `curvyo-cnc-core/tests/fixtures` | 60 files: 12 dialects x {two parts, tool change, drill peck}, plus GRBL-only cases. Dialects differ in three places: tool change (`M0` pause with retract vs `T<n> M6` + `G43`/`G43 H`), drills (expanded moves vs canned cycle), dwell/comment/preamble/end words | 4 of 12 dialects can be sent live (GRBL, GRBL M3, GRBL-STM, grblHAL); 8 are export only |
| `curvyo-laser-core/src/job_write*.rs` | One GRBL writer for both laser formats (`grbl`, `grblhal`); they differ only in the air pump: `M67 E Q` (grblHAL) or the connector marker `(curvyo addon <id> <value>)` (`AirOut`) | 669 lines; 857 on #685 (+ramp, ticks, which import test recipes: generator code inside the writer) |
| Writer edges | What the writers import from their family: CNC `CncJob`, `Move`, `DrillCycle`, `ToolRun`, `Tool`, `ToolChange`/`change_steps`, `FeedMmMin`, `Rpm`, `WorkPoint`; laser `Job`, `Block`, `Move`, `PointUm`, `run_power`, `Role`, `ProfileValues`, add-on types, `FrameShape`, test recipes | about 12 and 15 types: **this is the boundary a canonical type has to replace** |
| `curvyo-cutter-core` | HPGL 125, GPGL 94, CutCutGo 171 lines | not RS274 |
| `curvyo-embroidery-core/src/formats/` | DST, EXP, JEF, PES, U01, VP3, XXX (files only, no machine link) | 2,637 lines |
| Ruida, Epilog, xTool | No code (1n95 slices H to J) | 0 |
| `curvyo-connector-core` G-code interpretation | Checks per line (`gcode_line`), modal state before line N (`modal`, GRBL defaults), restart line over GRBL's planner blocks (`restart`, `machine/restart`), frame check (`frame_text`), add-on markers | 1,867 lines; virtual GRBL 2,948 more. #685 adds the tool-change guide keyed to **hold lines of the sent text** (`machine/change.rs`), probe, points |
| `curvyo-connector-io` on #685 | Links to LinuxCNC (`linuxcncrsh`), Smoothieware and Duet: settings files and Stop only, every job and motion refused (`stop_only`, S10a-C9) | no non-GRBL controller takes a job yet |
| Wire | `Dialect {gcode, hpgl, gpgl}` + `JobMode {laser, spindle}`; a job is text | closed, GRBL-shaped (1n95 row 8) |
| Download | `curvyo-editor-wasm/src/session/cnc/export.rs` calls `write_gcode` **in wasm** | a pure core crate already serves the SD-card case |

The sizes are of 2026-12-15; the spike's counts (below) are of 2026-12-17, after #685 merged. A review of 2026-12-16 read
the same code and agrees on two points: the CNC writer is already well abstracted (`rules.rs`: `ChangeStyle`,
`DrillStyle`, `DwellUnit`), so it is **extracted, never rewritten**, and the cost sits in the writer edges row; the restart
is real GRBL-shaped control logic (`modal` defaults, planner blocks in `machine/restart.rs`), not a renaming of line ids.

## Verdict (Proposal)

Two decisions, kept apart (customer, Frage ete8 A, 2026-12-16):
- **Where the writers live.** The writers of **all** families move into one formats crate, family by family, G-code
  first: lasers, mills, plotters, Ruida-class lasers and, if it fits, embroidery. The crate lives in its own repository
  `curvyo/machine-formats` (customer, 2026-12-17; crate `machine-formats-core`, **(Proposal)**); Curvyo and the connector
  both pin it by tag. The generators stay in Curvyo (1n95).
- **What the canonical form covers.** RS274/NGC is the canonical form of the **G-code families only**. Every other family
  keeps a job type of its own (a plotter path list, a stitch list, a Ruida job). There is no universal machine language.

What goes over the wire (customer, Frage mhd0 B, 2026-12-17):
- Canonical RS274/NGC text (the subset below with E1 to E5) is the **one job format** for G-code machines, for Curvyo's
  own jobs and for foreign programs alike. The connector translates it to the controller's dialect with the formats
  crate and the machine config it holds (Frage 3drq C), and streams the dialect text. The app translates with the same
  crate for download, without the connector.
- Dialect text stays accepted as a second input, for files people already have (ADR C5).
- Restart stays on the dialect text the controller was sent, with today's logic; the canonical program names the
  blocks (see "Resume").

Order:
1. The debts the spike found are paid first ("Debts before slice 1"), as commits on slice 1's branch.
2. Slice 1 lands the canonical wire together with the first non-GRBL controller that takes jobs (LinuxCNC per Frage
   8dpk). On the GRBL family the translator writes today's bytes, so the canonical wire alone shows nothing in the demo
   (CLAUDE.md §4).
3. Slice 1b moves the machine config into the connector (Frage 3drq C) and with it Curvyo's own jobs onto the
   canonical wire. Until then Curvyo sends dialect text from its profile ("Machine config", "Before slice 1b").
4. The other families follow one at a time, each when a machine of that family is scheduled. Cameras stay with 785t.

The spike passed K1 and K2: the writers extract byte for byte. K3 to K5 hit; after Frage mhd0 B they are no reasons to
stop but the requirements R1 to R3 that slice 1 must meet.

## What lives where (target)

| Part | Holds | Does not hold |
|---|---|---|
| App (family `-core` crates, editor) | generators: document, operations, toolpaths, raster rows, tool runs → a **canonical program**; the profile's generator values; for a machine without a connector its machine config, for a connected one a copy of the connector's (download, preview of a change); preview drawing | dialect words, tool-change style, which output drives the air pump, the home of a connected machine's config |
| Formats crate (`curvyo/machine-formats`, crate `machine-formats-core` **(Proposal)**, `forbid(unsafe_code)`, wasm32; ADR at slice 1), one module per family **(Proposal)**: `gcode` first, later `hpgl`, `gpgl`, `ruida`, `embroidery` | per family its job type and its writers. For `gcode`: the canonical program type, its text form (writer and parser), the dialect tables (12 CNC tables, 2 laser formats), the change strategies, the frame writers, translation canonical → dialect text with a **line map**, the subset's checks | I/O, the document, materials, tools as a library, anything of a family's generator, a type shared between families, UI texts |
| Connector (`-core`, `-io`, `-server`) | the **machine config** of each machine it serves, stored and served to every client (Frage 3drq C, slice 1b); streaming, modal state and restart on the sent dialect text, tool-change guide at run time, outputs and hooks, frames from a frame intent (1n95 row 6), cameras (785t) | dialect tables of its own (it calls the crate); the type of the config (the crate's) |
| Machine database | per machine: controller kind, tool-change kind, outputs present (data with source; no dialect key today: a new config starts from the controller kind's default dialect key, S1b-C24) **(Proposal)** | code |

Translator inputs: the canonical program; a **job tool table** beside it (number, description, speed), as a
controller's tool table sits outside the program; a **machine config**, a type of the formats crate and never a Curvyo
document type (see "Machine config"). A job carries no config.

Dialect keys name one writer each: `mill-<dialect>` (12, e.g. `mill-grbl`, `mill-linuxcnc`), `laser-grbl` and
`laser-grblhal`. Bare `grbl` meant two writers and is not a key.

## Machine config (Frage 3drq C)

**Home.** For a machine connected through a connector, the connector is the home of the config it translates with
(customer, Frage 3drq C, 2026-12-17). The app reads and edits it there. The reason: two clients on one machine (two
Curvyo installs, or Curvyo and a foreign program) see **one** config, so a job from either is translated the same way.
Under option A each install would push its own profile and the last push would win unseen.

**What the config holds.** The dialect key; the tool-change strategy and its numbers (3q0n's scenario A to D with safe
Z in machine Z, change position, spin-down, plate and sensor positions, plate thickness, probe feed and travel, route;
the changer's pockets with their tools, drawbar word and dwell; *2026-12-27, cac8 slice 4: a pocket's `tool` is a T number of the machine's tool table when the connector holds one; the field is unchanged*); today's air choice (format 1; the logical output map with each output's timing class
and safe value, point 4, is format 2 and slice 2's); the maker's header and footer lines, kept apart for laser and CNC
jobs; the manual pause's probe fields. "Home first" stays `connector.toml`'s Require Home and no peck re-entry is in
format 1 (the app has no field for it). The config holds
**no** laser `S` maximum (Frage 7c26 A, 2026-12-23): the translator scales a laser `S` with the maximum the connector
read from the controller (`$30` on the GRBL family), so the value has one copy. The profile keeps the number the maker
accepted through **Take from machine** (`cac8`, which amended `3q0n` S1-C12); a difference between the two is shown by
`cac8`'s block "Differs from machine", which is not this story's. A controller that reports no maximum gets no laser
job (S1b-C21).

**What the app reads, and how.** The generators stay in Curvyo and need part of the same values. Two sources, both the
existing message protocol of `curvyo-connector-core`:
- **Reported by the controller, unchanged:** work area (travel X Y Z), `S` maximum, laser mode, rapid rates and
  acceleration, through `Welcome`'s controller settings and `ReadSettings`/`SettingsRead`. These are never config.
- **The machine config, new (Proposal, additive minors under ADR e7py), on the pattern of `GetAddons` and
  `GetServiceTasks`** (any paired client reads; every connection that asked gets a push on each change; owners write):
  - `GetMachineConfig`, any paired client, answered `MachineConfig { config, base }`: the config (absent when the
    connector holds none) and `base`, the SHA-256 of the stored config. From then on the connection gets a
    `MachineConfig` on every change.
  - `SetMachineConfig { config, base }`, an owner's only: stored, answered and pushed as `MachineConfig`, one
    `admin.log` line with client and time. Refused with `InvalidConfig` and the field when a position or number breaks
    a rule (a position outside the travel the connector knows: 3q0n S7-C4). Header and footer lines are never refused:
    a doubtful line is stored as typed and the app shows its warning (3q0n S3-C2). Refused with a new code
    `ConfigChanged` plus the current `MachineConfig` when `base` is not the stored one, so two owners never overwrite
    each other unseen (the `file_base` rule of ADR rgmg decision 5).
  - An older connector answers `UnknownType`; the app treats it as one that holds no config.
  - Stored in the connector's state directory (`machine-config.json`, beside `service.json`), not in `connector.toml`:
    `ApplyConfig` replaces the whole of `connector.toml` and `GetConfig` is an owner's, while a member must read the
    machine config to build a job.
  - Per machine: today a connector serves one machine; with 0177 each message gains the machine's key.
  - There are no terminal commands for the config (Frage 9xh5 C, 2026-12-24); a foreign program sends the messages itself.

Of the config the app uses: the strategy with its safe Z and positions (the Play bar and the Tool change pane draw the
change, 3q0n S7-C18, S9-C17; the route check against the page's fixtures, S9-C3 and S9-C4, which needs the page and so
runs in the app on its copy before send); the changer's pockets and their tools (which tools a job can use without a
manual change); the logical outputs (what an operation may switch, and the export check of point 4); the dialect key
(export, "needs a newer Curvyo"); the header and footer lines for download only. The profile keeps the generator's own
values, never in the config: the work-Z Change height, spindle range and spin-up, tools, materials, fixtures, own
points, the assistant's answers and the power curve.

**Who edits (Proposal).** An owner, from any client: Curvyo or a foreign program (`curvyoctl` has no verb for it, Frage 9xh5 C). A member reads only
(3q0n Frage qytx B: "a member can never change anything on the machine"). The config is not lockable; 3q0n S3-C8's
"never locked" stands.

**The app's copy, and when it differs (Proposal).**
- A machine without a connector (SD card only, or never connected): its config lives in the app's profile record as
  today, edited there; download uses it (Frage w2m7 A).
- A connected machine (its profile names a connector that holds a config): the app keeps a copy in the profile record,
  and the page copy follows it by today's rules (ADR 0039): the pages keep their copy and "Update n pages" is offered (Frage vg4t B, 2026-12-23; they never follow silently). A push replaces its copy without
  asking and without a notice; a difference found at connect is shown once and the copy stays untouched until the owner
  picks (S1b-C19): **at send the connector's config wins.**
- Offline (Frage hcqq B, 2026-12-23), the copy of a connected machine stays editable as `3q0n` accepts today (in the
  browser build too) and download from it is never blocked (R-SYS-002); at the next connect a difference is shown once
  and the owner picks (S1b-C19). No "moved" mark is stored (S1b-C18).
- At send the connector translates with its own config; the copy is never sent. Download from the copy writes what the
  connector would stream when both link the same crate release, except a laser `S` where the profile's Max power and
  the controller's `$30` differ (Export scales with Max power, Proposal, adrs.md C15) and a page not yet updated (Frage
  vg4t B, S1b-C13); another release can differ by a dialect fix ("Versions").

**Before slice 1b (Proposal).** From slice 1 on, a connector takes canonical text. Holding no config, it translates with
its controller kind's defaults: the kind's dialect key, the dialect's own change (manual pause on the GRBL family,
`T<n> M6` on LinuxCNC), no header or footer lines, no output map, the `S` maximum the controller reports. Curvyo sends
canonical text only to a machine whose connector holds a config; to every other machine it sends dialect text, written
in the app by the formats crate from its profile (the format `gcode`, ADR C5). Until slice 1b no connector holds a
config, so Curvyo's jobs keep their header lines, change descriptions and air choice byte for byte (3q0n S3-C1, S3-C3,
S7-C2). The switch to canonical text comes with the migration, never before it.

**Migration (slice 1b, Proposal).** Whenever an owner's app is connected to a connector that holds no section for
the machine's mode, the app offers to move the profile's translation values there (one press). On the press the app sends
`SetMachineConfig` on the current base (`null` when the connector holds no config) with the profile's mode section added to the sections the connector already holds, and the profile's values become the copy. Until the press the machine keeps the path of "Before slice
1b", and the offer stays a row (Setup, with Move) in the machine's Connection group, never a dialog, and is offered whenever the connector
holds no config for that mode ("holds no config" is per mode). A member's app never offers. When the connector
already holds a config (another install moved first, or a foreign program set one) and the profile differs, an owner
sees the differing values once and picks "Keep the connector's" (the one choice, Frage 9xh5 C; there is no "Use mine"); a
member gets the connector's. After that the connector's config wins without asking.

**Accepted 3q0n criteria slice 1b touches** (changes accepted behaviour; 3q0n is not edited here): replaced 2026-12-23
by the table with old and new text under "Accepted behaviour this story changes". The set is the same: S3-C1, S3-C2,
S3-C3, S3-C6, S3-C7, S3-C8, S7-C1, S7-C2, S7-C4, S7-C24, S7-C25, S9-C1, S9-C3, S9-C4, S9-C22.

## The canonical form (point 1)

**Level.** Use RS274/NGC **input blocks**, not the NIST canonical machining functions. Chapter 4 of NIST RS274NGC v3 is the
interpreter's *output*. Its outline (verified, section 4.3) lists `STRAIGHT_TRAVERSE`, `STRAIGHT_FEED`, `ARC_FEED`, `DWELL`,
`STRAIGHT_PROBE`, spindle, `SELECT_TOOL`, `CHANGE_TOOL`, `USE_TOOL_LENGTH_OFFSET`, `FLOOD_ON`, `MIST_ON`, `PROGRAM_STOP` and
`PROGRAM_END`. It has **no canned-cycle function**, while the input language has G81 to G89 (section 3.5.16). Six of the
12 dialects (grblHAL, LinuxCNC, Mach3, Mach4, Masso, UCCNC) are written today with `G98 G81/G83`, the other six with
expanded moves. A stream at the CMF level would lose the cycle, so the translator could no longer write it. The input
level keeps the cycle, and expanding it is easy; recovering it is not.

**Form (Frage j9h1 A).** The **typed program is the model**; the text is its spelling on the wire. They say the same and
need not be built alike.
- The typed program is a list of instructions that name what happens, never which word says it: a move (traverse, feed,
  arc), a raster line, a dwell, a **drill cycle** hole, a **tool change**, spindle on (with direction) and off, **laser
  arming**, coolant or air assist, an **output change**, a pause, the end. The spike's `program.rs` is the starting list.
- The text form is an RS274/NGC subset in the LinuxCNC spelling. A source block is named by the 1-based line of the
  canonical text where its instruction starts (ADR bw87; a raster line is its marker and its stretch blocks, named by the
  marker's line). A written program parses back equal; foreign
  text is normalised on the way in (it need not come back byte for byte).

The app builds the typed program, writes its text and sends it; the connector parses it and translates it. For download
the app translates the typed program directly, without text. Borrowing the meaning of `G81`, `G83` and `G98` ties the
form to RS274/NGC; that is the customer's choice (close to NIST) and what makes a hand-written LinuxCNC file run.

**Numbers (Proposal).** The text spells numbers as the CNC writer does today, so it is no larger than it must be:
- Lengths in the typed program are whole micrometres, as both writers hold them today; the text writes millimetres with at
  most three decimals and no trailing zeros (`12.5`, `0`, `-1.25`), the CNC writer's `push_micrometres`. Feeds are on the
  same 0.001 grid, laser power is whole per mille, a dwell is seconds with at most three decimals.
- Arc centres `I J` are differences of whole micrometres, so they are exact too.
- `F` and `S` are written only when they change; they are modal in RS274/NGC and every dialect omits them the same way.
  So in laser mode a `G1` without `S` burns at the power in force, and `G1 ... S0` is a dark feed; the parser reads it
  so (the spike refused a laser `G1` without `S`). The one exception: every stretch block of E5 carries its `S`.
  The motion word (`G0` to `G3`) is on every motion block, so one block reads as one instruction. Axis words are those
  the typed program gives.
- On this grid a written program parses back equal without a tolerance. A foreign number off the grid is rounded to the
  micrometre once, on the way in.

The spike wrote the shortest `f64` spelling and `F` and `S` on every block; its 340 KB text is measured with that.

**The subset (the text spelling, Proposal after the spike).**
- With an instruction: `G0 G1 G2 G3`, `G4 P` (seconds), `G98 G81` and `G98 G83` (one hole per block, the holes after it
  modal), `M0`, `M2`/`M30`, `M3`/`M4` with `S`, `M5`, `T<n> M6`, `M7 M8 M9`, `M62` to `M65`, `M67`, `M68`, comments in
  parentheses.
- Once per program: `G21`, `G90` or `G91`, `G17`, `G94`, `G91.1`, and `G54`. The canonical preamble is `G21 G90 G17
  G94` only; `G40 G49 G80` and `G64 P0.01` (LinuxCNC, Masso) come from those dialect tables. A `G54` in the program is
  a field of it and is written into the dialect text, so a file that selects it runs in it; Curvyo's jobs leave it out
  and run in the offset the machine stands in, as today.
- Read and dropped with a warning, because the dialect table or the change strategy writes its own: `G40`, `G43`/`G49`
  (length offsets are the strategy's), `G64 P`, `G80`.
- Refused with their line, never dropped silently: `G38.2` and `G10 L20` (probe and work-zero set are written by the
  change strategy, never by a program); `G20`; `G55` to `G59`; `M1`; `M66` (an input wait, no output); `$` lines (`$H` is
  the config's "home first"); O-words, parameters, expressions, subroutines, `M100` to `M199`.
- **`G98`** means what RS274/NGC says: after each hole the tool returns to the Z it stood at before the first hole of the
  cycle, or to `R` if that is higher. The return height is part of the drill instruction, read from the program; the
  config's safe height no longer decides it. Curvyo's generator therefore stands at its safe height before a cycle.
- **Spindle mode** gains what the spike lacked: `M4` is the spindle counter-clockwise, `M7`/`M8`/`M9` are mist, flood
  and off. A dialect table without the word refuses the block at translation; it is never dropped.
- The maker's header and footer lines and `$H` belong to the machine config, never to the program. A foreign file's own
  comments stay comments.

**Declared Curvyo extensions.** Places where the text means something RS274/NGC does not say. Eight (E6 to E8 added
2026-12-26 for Frage r4q1, canonical version 2); the list is closed (R1).
- **E1** A header line `(curvyo canonical 1 laser)` or `(curvyo canonical 1 spindle)`: the version of the form (see
  "Versions") and the **job mode**. The mode is a required part of every canonical job, today's wire `JobMode {laser,
  spindle}` carried on: a field of the typed program and this word in the text. The parser never guesses it from the
  words; text without it is refused.
- **E2** The mode decides what `S`, `M3`, `M4` and `M7` to `M9` mean. `spindle`: `S` is revolutions per minute, `M3`
  clockwise, `M4` counter-clockwise, `M7`/`M8`/`M9` coolant, as RS274/NGC says. `laser`: `M3 S0` arms constant power and
  `M4 S0` dynamic power, as in GRBL laser mode; `S` on a `G1` is per mille of the machine's maximum, and the translator
  scales it to the controller's `S` range; `M8`/`M9` is air assist, which the translator switches on with the next burn
  (today's writer); `M7` is refused. In the typed program these are different instructions.
- **E3** `M62` to `M65`, `M67` and `M68` take **logical** output numbers, which the machine config maps (point 4).
- **E4** `T<n> M6` means "this tool next". The change strategy in the machine config decides how: a native `M6`, a
  host-managed hold with the guide of #685, a described sequence or a changer. This replaces today's per-dialect
  `ChangeStyle` choice made at export.
- **E5** A raster line, laser mode only (Proposal, defined after the spike):
  - Spelling: a comment `(curvyo raster N)`, then exactly N blocks `G1 X Y S`; the first may carry `F`, no block carries
    another word. The marker and its N blocks are one instruction.
  - A **stretch** is the straight move from where the head stands to the block's `X Y` at power `S` (per mille; 0 is
    dark). All stretches lie on one straight line and go one way, within 1 µm; the parser refuses others with the line.
  - What the marker allows the translator, and nothing more: scale each `S` to the controller's range first, then merge
    neighbouring stretches whose scaled `S` is equal into one move; a merged stretch at scaled `S0` is dark. Under `M4`
    a dark stretch is `G1 ... S0` at the line's feed. Under `M3` it is the laser off (`M5`) and a rapid `G0`, with
    `M3 S` again before the next burn, as today's writer does.
  - Why the generator cannot do this itself: whether two powers merge and whether a power is dark depends on the
    controller's `S` range, which the program does not know. 1 per mille is `S0` on a controller whose maximum is 255.
  - Without E5: a foreign program sends the same blocks as plain `G1 X Y S` in laser mode. Each is its own block and is
    translated one to one with `S` scaled: no merge, and a dark stretch moves at the feed. The burn is the same; the file
    is longer. A reader that ignores the marker, which is a comment, gets exactly this, so E5 degrades safely.
- **E6 to E8 (canonical 2; Frage r4q1 answered 2026-12-26; job data of a moved machine's job; grammar and refusals in ADR bw87's
  note of that date, ADR x7wr decisions 9 to 12; S1b-C32 to S1b-C36).** Each stands alone on a comment-only line.
  - **E6** `(curvyo change_safe_z <z>)`, spindle jobs only: the changer's safe Z, in machine Z, for the change of the `T<n> M6`
    on the next line that is not blank (not the program's first). The connector checks it against the changer; it never
    clamps.
  - **E7** `(curvyo stock_centre <x> <y>)`, spindle jobs only, once, before the first move: the centre of the stock top in
    work X and Y, read only for a plate on the workpiece without a stored touch point.
  - **E8** `(curvyo home)`, laser jobs only, once, before the first move: the controller's homing cycle first (not `G28`).
  - The writer writes `canonical 2` only for a job that holds one of them; version 1 keeps its meaning and refuses them.

**Resume (Proposal after the spike's K4).** Restart works on the dialect text the controller was sent, with today's
logic. The canonical program only names the blocks. Four things are kept apart:
- **Source block:** the 1-based line of the canonical text where the instruction starts (ADR bw87). It is the instruction id.
- **Output line:** a line the controller was sent. The translator returns a map from output line to source block
  (today's `move_lines` does this for CNC). It shows which operation a line belongs to and keys the change plan.
  **Replaced 2026-12-23:** no change plan is keyed to blocks; for a canonical job the connector plans the change itself
  and only `SubmitJobMap` names blocks (adrs.md C12, S1-C23).
- **Restart candidate:** an output line at which the job *could* begin again. Today's rules decide on the dialect
  text, plus two from the map: no line inside a tool-change or probe block (the candidate is the line before the block),
  and none where the program does not give the start position (`G91`, a job written from the head position; 0118
  criterion 38). A candidate is no promise.
- **Restart point:** a candidate the **connector has released** for this machine, now. Only a released point is offered.

The connector releases a candidate at run time, with today's restart logic reused:
- **What the controller did:** the last acknowledged line, less what may still sit in the controller's planner (today's
  `restart_line` and `machine/restart.rs`, built on GRBL's planner blocks), then back to the nearest candidate. A
  controller that cannot say what it executed gets the start of the operation, or no restart.
- **Where the machine is:** homed since connect, the same work offset, the state not Alarm (today's refusals of 0118
  criteria 38 and 39: "Alarm", "Not homed", "Work offset changed"). After an alarm, a reset or a lost link nothing is
  released until that holds again.
- **Can it get there:** a way from where the tool stands to the candidate's start. Today's restart travels there with
  the laser off, which is right for a laser. A mill interrupted in the material must first retract straight up to the
  job's safe height; until that fix is built and tried, restart is refused for mill jobs (Frage zgx8 A). **Replaced 2026-12-23:** the fix is
  built (PR 719, `specs/x0k2` slice 1 on main); a mill job is continued with **Continue job**, which retracts to the safe
  height first. Resume here means that flow (S1-C24).
- **Which tool, how long:** the tool in the spindle and its length offset must be the ones the candidate expects, or
  the connector asks for the tool and its length again (the guide of #685) and probes again. It never assumes an
  interrupted change or probe ended.
- **What is switched on:** spindle, laser mode, coolant and every output are set to their state at that line before the
  first move (today's rebuilt modal state, plus the outputs). A state that cannot be rebuilt refuses the restart with
  its word, as today.

Why on the dialect text and not at (block, step) candidates on the canonical program: merged raster stretches and
expanded pecks exist only after translation, so a step would be an output line anyway. A canonical state model would have
to match today's rebuild line for line, and pass-through dialect text would still need today's reader: two interpreters
instead of one. What it costs: the modal reader stays per controller kind (`modal::before` is GRBL's). Each kind that
takes jobs brings one for the words its dialect table writes; LinuxCNC's comes with slice 1. The concept no longer
promises one interpreter for every controller.

Further: source object ids are optional, as a list beside the text in the job message (`ops: [{id, first_block}]`),
never inside the G-code. A third party may leave it out.

## Download and SD card (point 2)

| Option | Download without a connector | One place | Cost |
|---|---|---|---|
| **A. Pure formats crate, linked by the app and the connector (chosen, Frage w2m7; own repository `curvyo/machine-formats`)** | yes, in wasm as today | yes | a release there per dialect fix and a bump in app and connector; the moved code is relicensed to MIT OR Apache-2.0 on his answer to Frage js0z A of 2026-12-23 (sole human author plus AI co-authors on `cnc-core/src/gcode` and `laser-core/src/job_write*`, checked 2026-12-15, as ADR 72h7 decision 3); the cut publishes the full history of the moved files (git filter-repo), and his answer is recorded as the sole human author's written consent that commit messages and author e-mail addresses become public |
| B. Translator only in the running connector; download through it or `curvyoctl translate` | no: a maker with an SD-card machine needs a connector to export | yes | breaks today's Export job file offline (R-SYS-002) |
| C. Writers stay in Curvyo (1n95 as is) | yes | no: a third party writes its own dialects, and every new controller is written in the app | none now |

A downloaded file is dialect text, written in the app from the typed program; canonical text never reaches a controller.

**Versions.** The same code is linked into two programs, and the connector stores a config that outlives a build, so
four things can be of different age. Each has one number:
- the **canonical form**: the `1` of the header line E1; a new instruction or extension raises it;
- the **formats crate**: its release tag, which the app and the connector each pin (as Curvyo does for vectrace) and
  the connector reports in `Welcome`; a dialect fix is one PR there and one bump in each of the two;
- the **machine database**: its `schema` (1n95, ADR 5wxg), synchronised by release;
- the **machine config**: its own `format` number, owned by the formats crate with the type, raised when a field is
  added (Frage 3drq C, **Proposal**). A release tag cannot serve: a stored config must say what it holds.

The config's `format` follows `connector.toml`'s rules (`CONFIG_FORMAT`, `needed_format`) **(Proposal)**:
- A reader reads every format from 1 to its own. A writer writes the lowest format that holds the content, so an older
  reader still reads a config that uses no new field. An unknown field within a known format is refused with its name,
  never dropped: these are heights and safety values.
- An older config is read with defaults for the missing fields, chosen so they write today's bytes.
- A connector sent a newer config (`SetMachineConfig`) refuses it with `InvalidConfig`, "written by a newer version (this
  one reads 1 to N)", and stores nothing.
- A connector that finds a newer stored config (it was downgraded) keeps the file untouched and never rewrites it. It
  translates no canonical job for that machine ("This machine's config needs a newer connector"); dialect text is still
  taken.
- An app whose crate is older than the config shows it read-only ("Needs a newer Curvyo to edit"); sending still works,
  because the connector translates; download from that copy says "This machine needs a newer Curvyo", as for an unknown
  dialect key.

A machine entry names its dialect by key. An app whose linked crate does not know the key greys Export with its cause
("This machine needs a newer Curvyo") and writes nothing; Send stays enabled, because the connector translates. A connector
that does not know the key refuses the send with "This machine needs a newer connector". Neither falls back
to another dialect. The connector lists the dialect keys and canonical versions it takes in its capabilities (1n95
slice B).

## The other families (point 3)

HPGL and GPGL plotters, embroidery files and Ruida, Epilog and xTool are not RS274 and are not bent into it: a G-code
superset for them would be the universal machine abstraction that CLAUDE.md §6 forbids. What changes with Frage ete8 A
is **where their writers live**, never their language:
- Each family gets a job type of its own in the formats crate (a plotter path list, a stitch list, a Ruida job) and its
  writers beside it. Curvyo's generator ends in that type; the connector takes it by format name (1n95 slice E).
- Moving a family is the same extraction as for G-code: today's writer (HPGL 125, GPGL 94, CutCutGo 171 lines;
  embroidery 2,637) moves with its goldens, byte for byte, and the family's generator types are cut from its edge.
- A family moves when a machine of it is scheduled. Ruida, Epilog and xTool have no code yet; their writers are written
  in `curvyo/machine-formats` from the start (1n95 slices H to J).
- Embroidery is the doubtful one: its seven writers are file formats with no machine link. Whether moving them gains
  anything is judged when an embroidery machine is scheduled (the spike covered G-code only).

RayForge's "template per command" for new G-code laser controllers (1n95, RayForge section) becomes dialect tables in
the `gcode` module: the same idea, in one place.

## Outputs, devices, camera (point 4)

- **Inside a job (Frage 2sqz):** `M62`/`M63` (digital, synchronised with motion), `M64`/`M65` (digital, immediate) and
  `M67`/`M68` (analog, synchronised and immediate), with logical numbers. This is LinuxCNC's meaning, verified in the
  LinuxCNC M-code docs. The machine config maps each logical output to one of:
  - a controller pin: grblHAL lists `M62` to `M68` "if driver or plugins support them" (verified in the grblHAL wiki; per
    board **unverified**);
  - a coolant word (`M7`/`M8`, NIST v3 section 3.6.4);
  - a **connector hook** (ADR gy9m, qg91): a program the connector calls, for example a USB-HID relay on the
    Raspberry Pi. The translator writes today's `(curvyo addon <id> <value>)` marker.

  Today's `AirOut::{Analog, Marker}` is exactly this mapping for one device. An exported file for a controller without the
  pin carries the marker and a header warning, as today.
- **When an output switches.** A line the controller has acknowledged is not a move it has finished, so the two kinds
  of mapping differ, and the config says which one an output has. Two classes, no more **(Proposal)**:
  - **with the motion:** a controller pin or coolant word; the controller switches it in step with its own planner.
  - **between moves:** a hook. The connector never fires it on sending a line: it first waits until the controller has
    finished every move before the block, then runs the hook, so the machine stands still for it. How "finished" is
    known is the **controller link's own** (one function per controller kind, "wait until motion is complete"), never
    one rule for all. For GRBL it is today's way (qg91 criterion 49, ADR gy9m): `G4 P0` before the marker, the hook after
    that dwell's `ok`. A controller kind without a verified way takes no hook-mapped output inside a job.
  - A hook cannot switch while the tool works. An output change on a hook-mapped output at a place where the machine
    may not stop (the beam is on across it, or a cut is in progress) is **refused** with its block at send and at
    export, never passed with a warning. Today's writer already puts the air marker only where the laser is off.
- **When things go wrong.** Each hook-mapped output has a safe value (off unless the config says otherwise). The
  connector sets it when a job ends, is aborted or stops on an alarm, when the controller's link is lost, and once at
  its own start (today: `end` after every job with its result, and `end stopped` at start, qg91 criterion 54). This
  matters for an air pump or an extractor, less for a light. What a controller pin does on alarm or reset is the
  controller's own and is **unverified** per board.
- **Outside a job:** lights or a relay switched by hand go as one protocol message (owner only, motion rules of #685).
  They are never G-code.
- **Camera:** not part of the canonical form; 785t (PR #697) owns it. They meet in the connector (785t's capture and
  stored calibration), in the capability list, and at a hold (`M0`) where 785t's messages take a snapshot. The
  customer's "the connector can pre-process cameras" reads like an answer to 785t's open **Frage bh7y** (where fusion
  runs; default: in the app). The lead should confirm bh7y with him there, not here.

## What gets simpler, what gets more complex (point 5)

| Simpler | More complex |
|---|---|
| The app loses the two `OutputFormat` enums, the 12 CNC dialect tables, the laser format `match` and the export-time tool-change and air choices (about 2,500 lines **move**; they do not vanish) | A second language with a spec, parser, checks and conformance cases, and five declared extensions |
| A new G-code controller is added once, for export and streaming | Every dialect fix is a PR in `curvyo/machine-formats`, a tag and a bump in the app and in the connector |
| Curvyo and third parties send one format; the connector decides the strategy where the machine is known | The tool-change plan of #685 is keyed to lines of the sent text; it must be keyed to blocks. **Replaced 2026-12-23:** for a canonical job the connector plans the change itself and only `SubmitJobMap` names blocks (adrs.md C12) |
| Machine words leave the app: header lines, change strategy and output map are machine config, held once at the connector for every client (Frage 3drq C) | The machine config is a stored type with its own `format` that app and connector share; the app keeps a copy for download, three messages read and write it, and moving today's profiles there is a slice of its own (1b) that changes accepted 3q0n behaviour |
| | Every job is parsed and translated in the connector before it streams (R3 bounds the cost) |
| | Restart stays per controller kind on dialect text: a modal reader per kind that takes jobs |

## Requirements for slice 1 (after Frage mhd0 B)

These replace the spike's K3 to K5. Each is checked by a test in slice 1. A miss of R1 or R2 goes to the customer with the measured
number before slice 1's PR is opened; it is never passed silently. R3 is measured and reported only.

| # | Requirement | Measured on |
|---|---|---|
| R1 | The extensions are E1 to E5. A sixth goes to the customer with the list and the reason before it is built | the parser refuses any `(curvyo ...)` comment other than the E1 line, `(curvyo raster N)` and `(curvyo addon <id> <value>)` |
| R2 (**restated 2026-12-23 by S1-C24**: against the entry Continue job proposes for the same job as dialect text) | For every interrupted output line, the restart is at today's `restart_line` with today's state, or refused where today refuses. One exemption: a line inside a tool change or a probe restarts before that change, because an interrupted change or probe is never assumed done | the spike's three fixtures (`two_parts`, the tool-change job, the grey raster) and a described tool-change job, on the virtual GRBL |
| R3 | The canonical text's size and the thread CPU time of build + write text + parse + translate are measured and reported in the PR; the spike's guess was at most 1.2 times the dialect text, 10 ms and 1 ms; a larger value is a technical-debt entry, never a block (no self-made budgets) | `cnc_grbl_adaptive` (dialect text 128 KB) and `raster_grey_m4`, the spike's two cost fixtures |

R2 holds by the design of "Resume": candidates are today's lines less those inside a change or probe, and a candidate is
released only where today's rebuild of the state succeeds, so "offered where today refuses" cannot occur. R3's bounds:
the text and the parse happen once per send, 10 ms on the largest golden is far below what a maker notices, and the
size matters for the wire and the connector's job store; 1.2 leaves room for the E1 line and the E5 markers.

## Debts before slice 1 (Proposal)

The spike found three, all paid in the formats crate's first release, before the LinuxCNC link:
- **UI texts and the change guide.** The crate keeps only text that is part of the output file (G-code comments such as
  the change pause's "Tool change: T2 ..."), in neutral English and without a product name; the sentence that names
  the Curvyo connector is reworded. The change guide's rows leave the crate: a strategy returns its typed steps (raise,
  pause for tool n, probe, set length) with their output lines, and the guide (#685's `machine/change.rs`) builds its
  rows from them. The goldens then differ in comments only, listed in the PR, as "What the same means" allows.
- **Frames.** No frame in the canonical form. A frame is 1n95's frame intent (row 6, slice D): the connector writes it
  at run time from the head position it knows, with the family's frame writer in the formats crate. Until slice D the
  app calls the same frame writer as today. The job rule stays: a job starts at work zero, or under `G91` from the head
  position, which gives no restart candidate.
- **Flattening tolerance.** The crate owns the chord tolerance, one public constant of the writer.
  `curvyo-cnc-core/src/checks.rs`, which predicts the writer's chords, imports it from the crate. The generator's
  `FLATTEN_TOLERANCE_MM` stays the generator's own; it has the same value today but is no longer a copy.

## Spike (point 6, done 2026-12-17)

The plan as it was run; the results follow. Branch `spike/canonical-gcode` from main after #685, never merged. Two
stages, measured and written up apart: is **extracting the writers** hard, or is it the **new protocol**?

**Stage 1: the writers behind the typed program.** No text form, no parser, no wire.
1. The typed program and a job tool table. The CNC generator's `CncJob` and the laser `Job` are converted into it.
2. Today's writers (the move loop, the 12 dialect tables, the two laser formats) read the typed program and a machine
   config instead of the family types.
3. **Parity from the same input, never fixture against fixture.** For the `CncJob` of each CNC fixture and each of the
   12 dialects, today's `write_gcode` must equal the new path byte for byte; likewise `write_grbl`/`write_grbl_air` for
   the laser `.gcode` fixtures.

**Stage 2: the text form, the wire and the restart.**
4. The text writer and parser of the subset with E1 to E4; a written program parses back equal.
5. **Resume.** Interrupt three fixtures (`two_parts`, `tool_change`, a laser raster) at every output line and compare
   the restart at canonical candidates with today's `restart_line` and `modal::before` on the dialect text.
6. **Cost.** Thread CPU time (CLAUDE.md §5) of canonical write, parse and translate, against today's write, on the
   largest laser raster fixture and on `cnc_grbl_adaptive`.

**What "the same" means.** Byte parity is the measure of the move: it proves nothing changed by accident. Where bytes
differ, both texts run through the virtual GRBL and the modal interpreter, and what is compared is what the machine
does: the moves with feed and power, the tool at every move, the outputs at every move. A difference only in comments,
blanks or word order is listed and allowed; a difference in what the machine does is K1. This compare exists only for
the GRBL family; for LinuxCNC, Mach3, Mach4, Masso, UCCNC, Duet, Smoothie and the generic dialect the goldens stay the
only measure, byte for byte, until the slice that lets each take jobs.

**The spike's criteria.** K1 and K2 still stand; K3 to K5 are replaced by R1 to R3.

| # | Criterion | Result |
|---|---|---|
| K1 | What the machine does differs (a move, a feed, power, a tool, an output), and the dialect table plus the config cannot fix it | passed |
| K2 | Parity needs Curvyo-shaped data beyond the job tool table and `ops` (operation settings, role, material, tool library) | passed |
| K3 | The text needs a fifth extension | hit (raster); now E5 and R1 |
| K4 | Restart by restart point is worse than today's for any interrupted line | hit (block too coarse); now "Resume" and R2 |
| K5 | The canonical path costs more than 2x today's write | hit by the ratio; now R3 |

## Spike results (2026-12-17)

Branch `spike/canonical-gcode` (pushed for reference, never merged; 13 commits). Built by one implementer; checked
there with `cargo nextest` over the four touched crates (2,795 tests) and the wasm32 build of the throwaway crate
`machine-formats-core`. No full gate, no clippy, no hardware, nothing streamed to the virtual GRBL.

**Stage 1, extracting the writers: it works.**
- All 92 CNC and 86 laser goldens come out byte for byte the same through the typed program, for all 12 CNC dialects and
  both laser formats, holds and line map included. No difference of any kind, so the compare of machine behaviour was
  never needed. **K1 and K2 did not hit.**
- The new crate depends on no Curvyo crate. Of about 3,900 copied lines about 2,400 are unchanged; the typed program is
  about 320 new lines; the conversions in `cnc-core` and `laser-core` are about 330 and 230 lines.
- The tool-change strategy (manual pause, native `M6`, described sequence, changer) and its numbers now come from the
  machine config; the dialect table keeps spellings only. The stock top and a per-change raise are job data and sit in
  the program.
- Dialect keys name one writer each: `mill-<dialect>` (12) and `laser-grbl`, `laser-grblhal`. Bare `grbl` meant two.
- Debts found: Curvyo's own texts moved into the crate with the strategies ("Tool change: T2 ...", a sentence naming the
  Curvyo connector); the strategies' step lists also carry the rows of the app's change guide; the flattening tolerance
  is copied; frames keep their own writers (the job writer assumes the head starts at work zero).
- Cost of the typed path against today's write, thread CPU time: 1.53x (`cnc_grbl_adaptive`, 284 to 433 µs) and 1.28x
  (grey raster, 17 to 22 µs).

**Stage 2, the text form: it works as a format, and three criteria hit.**
- A written program parses back equal for the program of every golden job (4,778 CNC jobs, 369 laser jobs), and the
  parsed program writes the same bytes. A hand-written LinuxCNC-style file translates to `mill-grbl` (manual change,
  expanded pecks) and `mill-linuxcnc` (`T2 M6`, `G43`, `G83`); it needs the E1 line.
- **K3 hit: a fifth extension.** Seven of the eight instructions without an RS274 spelling went away: spelled with
  subset words (positioning, retract, drill cycles, air assist) or moved to the config (the maker's header and footer
  lines, `$H`, safe height, outputs off). The raster line did not: stretches merge only after the `S` scaling, and a dark
  stretch is a travel under `M3` but `G1 S0` under `M4`. It became `(curvyo raster N)`.
- **K4 hit: restart by block is coarser than today's.** Every output line interrupted:

  | Fixture | lines | same | earlier than today | offered where today refuses | both refuse |
  |---|---|---|---|---|---|
  | `two_parts` | 97 | 75 | 0 | 1 | 21 |
  | tool change | 148 | 91 | 34 (32 inside a drill hole, 2 inside the change) | 1 | 22 |
  | grey raster | 266 | 32 | 210 (inside a raster line) | 0 | 24 |

  Where both restart at the same line the state is the same every time. "Earlier" is the cost of a whole drill hole or
  a whole raster line being one candidate; today restarts in the middle of a line. Per the criterion: **restart stays
  on the dialect text.** The line → block map stays useful for showing which operation a line belongs to.
- **K5 hit by the letter: 13.96x and 5.46x** for build + write text + parse + write dialect. In absolute terms that is
  3.96 ms for the largest CNC golden and 95 µs for the raster, in unoptimised spike code; the text is 340 KB against the
  dialect's 128 KB. The ratio was a poor criterion: the time does not matter, the size might. Per the criterion the app
  passes the typed program in process, and text is for foreign programs.
- Subset corrections the spike made: `G38.2` and `G10 L20` are written by the change strategy and refused in a program;
  coolant and counter-clockwise spindle have no instruction in spindle mode yet; `G98` takes its return height from the
  config, which differs for a foreign file.

**What the three hits say together (Proposal, Frage mhd0).** The valuable part is stage 1: one crate with all writers,
linked by the app and the connector. The costly part is making canonical text the wire format for Curvyo's own jobs:
it needs the fifth extension, finer restart points than a block and a second copy of every job as text. The simple
shape keeps both: Curvyo builds the typed program and the linked crate writes the dialect text, which is what goes over
the wire, as today. Canonical text is an **input for foreign programs only**; the connector translates it with the same
crate. A foreign raster is plain `G1 S` blocks, so four extensions suffice. Restart stays as it is.

**Decided 2026-12-17 (Frage mhd0 B).** The customer chose canonical text as the one wire format, for Curvyo too. The
three hits become work to do before slice 1, no longer reasons to stop: the raster extension E5 is accepted; restart
points must be finer than a block inside a raster line and a drill cycle, so that no restart lands earlier than
today's; the text must come down in size (number spelling). The paragraph above stays as the record of the
recommendation that was not taken. The concept above was revised for it the same day.

**Found on the way, not part of this concept (Frage zgx8).** Today's restart is offered for spindle jobs and enters as
for a laser (`curvyo-connector-core/src/restart.rs`, `entry`): `M5 M9`, then the travel `G1 X Y ... S0`; Z moves first
only when the target is higher than the tool. A mill stopped in the material therefore travels sideways at depth with
the spindle off, and `S M3` comes last without a spin-up dwell. Read in the code, not run.

**Not verified.** Streaming on the virtual GRBL; refusals after an alarm or reset; described tool-change jobs (`G53`,
probing) in the restart count; strategies on dialects outside the GRBL family (no golden exists); any real controller.

## Slices (each one PR the customer can try)

**Replaced 2026-12-23** (the concept's slice text is in git history). Prerequisites: #685 merged (done); the spike
(done); Fragen v003, j9h1, w2m7, ph7q, 2sqz, ete8, mhd0 and 3drq answered; PR 752 (x0k2 slices 2 to 8 and the
vendored machine database) is merged; the repository `curvyo/machine-formats` exists and is empty, and during slice 1
the crate is a workspace member of this repository (ADR g155): the cut to the new repository, with its CI and a first
tag, is its own `chore/` PR after slice 1 (Frage js0z A, 2026-12-23) and is not part of slice 1. The lead shows the customer what will be published before the first push, because it cannot be taken back. 1n95 slice B is no prerequisite: the wire
additions are optional fields (additive minors, ADR e7py). 1n95 slice D (the connector's own repository) is no prerequisite: the
connector pins the formats crate wherever it lives. `cac8` slice 4 (the tool table, Frage fr9x) waits for slice 1b.

| Slice | One line | How the customer tries it |
|---|---|---|
| **1** LinuxCNC job, format `rs274ngc` | The formats crate (all writers, canonical form E1 to E5), the connector takes canonical text, LinuxCNC takes jobs (spindle jobs, stop, continue per Decision 8g5t), no `curvyoctl send` (Frage fssz C) | A CNC job from Curvyo runs on the LinuxCNC simulator |
| **1b** One machine config, held by the connector | Config type, store, three messages, Machine pane edits it at the connector, migration offer, Curvyo's jobs go canonical, Send job... takes a canonical file; changes accepted `3q0n` behaviour | Two clients see one config; one press moves a profile's setup; a hand-written `.ngc` runs on the virtual GRBL and on LinuxCNC through Send job...; SD-card export works offline |
| **2** Outputs (criteria S2-C1 to S2-C17) | Logical outputs `M62` to `M65`, `M67`, `M68` with timing class and safe value; the air pump re-expressed through them (old markers still read); one relay or light on a hook, switchable by hand | The air pump and one hook-driven relay run from the job on the virtual GRBL |
| **2b** Outputs from operations and the wider hand switch (criteria S2b-C1 to S2b-C16) | An operation names one machine output and a value, switched on for it and back to its safe value after it (laser and mill, hook or pin; a stored field, feature `machine.operation_output`); the hand switch also works while a job is held and also for pins; Resume restores the job's value | A laser and a mill operation with an output run on the virtual GRBL with a hook add-on and on a grblHAL-keyed connector; the hand switch sets a hook and a pin while a job is held |
| 3 Smoothie and Duet jobs (criteria S3j-C1 to S3j-C16) | Each a dialect and a link that takes jobs, in 8dpk's order (Smoothie, then Duet), with its modal reader; a virtual controller of each as the simulator (none exists) | A CNC job runs on the Smoothie simulator, then the Duet one |
| 4 Further G-code laser dialects (criteria S4-C1 to S4-C15) | Smoothie, FluidNC and Marlin laser dialects as tables the one laser writer reads (GRBL and grblHAL become rows, bytes unchanged), selectable for a laser, FluidNC on the GRBL link, Smoothie on the slice 3 link, Marlin export only; what a dialect cannot say is refused by name | A laser job exports in each; the FluidNC one runs on the virtual GRBL, the Smoothie one on `smoothie_virtual` |
| 5 The other families' writers (criteria S5-C1 to S5-C11) | The plotter writers (HPGL, GPGL, CutcutGo, with DXF and Design Space SVG) move into the formats crate on a `PlotterJob` of their own, goldens renamed byte for byte; embroidery's seven writers move on a `StitchJob` unless the architect records a reason to stay; the builders stay and end in the job types; Ruida, Epilog, xTool are `1n95` H to J, not built | Exports of each plotter format equal the files from before; an HPGL page runs on the fake cutter, a CutcutGo page on the virtual GRBL; no GP-GL fake exists |

Slices 2 to 5 and 2b have their criteria below (2026-12-27). Slices 3 and 4 are Ready for the architect's ADR and the UX notes, slice 5 for the architect's ADR only (no UI changes) (decisions marked Proposal; no Frage is open).

### Slice 1: LinuxCNC job (format `rs274ngc`)

The demo is a CNC job that runs on LinuxCNC. The crate, the typed program, the text form and the translator are
invisible and are commits on this slice's branch, never their own PR (CLAUDE.md §4). On the GRBL family the translator
writes today's bytes, so the canonical wire alone shows nothing; the visible part is LinuxCNC taking jobs (there is no
`curvyoctl send`, Frage fssz C). Step 0 (the `linuxcncrsh` probe) ran on 2026-12-23 and settled it: `linuxcncrsh` runs a file (`set open`, `set run`) and
also takes queued MDI lines (see "Probe result"), so slice 1 does not wait. Had it done neither, slice 1 would have waited
(Frage 0faj; customer: "LinuxCNC is mandatory. But the connector must be able to do it."); slice 1 never ships without LinuxCNC jobs, and no separate program is put on the LinuxCNC
host. Curvyo's own jobs stay dialect text written by the crate from the profile until slice 1b ("Before
slice 1b"), so no header line, change description or air choice is lost. Tests that need a controller run on the
virtual GRBL (`curvyo-connector-core/src/virtual_grbl`) and, for LinuxCNC, on the recording double of
`curvyo-connector-io` plus the LinuxCNC simulator of `curvyo/machine-simulations` (the tester marks which). Timing is
thread CPU time, never wall time (CLAUDE.md §5).

**The formats crate and parity (invisible; each is a test)**

- **S1-C1** Given the typed program of every CNC fixture in `curvyo-cnc-core/tests/fixtures` (12 dialects x two parts,
  tool change, drill peck, program lines, and the GRBL-only cases), when written by the crate with the dialect key
  `mill-<dialect>` the fixture was written for, then the bytes equal the fixture, except the lines the PR lists. The
  list is closed to the one sentence of S1-C4, each with fixture, line, old and new text; the fixtures are re-blessed
  for those lines in the commit that moves the writer and in no other. A test also checks that the generator stands at
  its safe height before every drill cycle, because the crate's `G98` takes its return height from the program (S1-C14).
- **S1-C2** Given every laser `.gcode` fixture of `curvyo-laser-core` in `tests/fixtures/output/grbl`, `addons` and
  `program_lines`, when written with the key it was written for (`laser-grbl` or `laser-grblhal`), then the bytes equal
  the fixture, and the hold lines and the move-to-line map equal today's (`move_lines`, the hold lines of the change
  guide). The frame fixtures (`grbl_frame`) are not part of this criterion: their writers stay in Curvyo until 1n95
  slice D.
- **S1-C3** Given the editor, then Export job file, the preview's line map and Send to machine give the same bytes as
  before for every fixture (the existing export, preview and send tests pass without edits, except the lines S1-C1
  lists), and `curvyo-cnc-core` and `curvyo-laser-core` hold no dialect table and no writer any more; `OutputFormat`
  stays as the stored profile pick and maps to a dialect key in Curvyo (an API listing test of both crates).
- **S1-C4** Given the crate, then it builds for `wasm32-unknown-unknown`, depends on no `curvyo-*` crate of this workspace
  (a `cargo tree` check in the gate or CI's `dependency-edges` job, the architect's choice), and writes no UI sentence
  and no product name of its own in any output file. The only `(curvyo ...)` words it writes are the declared markers
  (`(curvyo canonical ...)`, `(curvyo raster N)`, `(curvyo addon ...)`); the job title line is data of the program (the
  generator passes today's text, `Curvyo CNC job: <page>` and `Curvyo job: <name>`), so the first line of every output
  stays as it is **(Proposal)**. The change guide's rows, built from the strategy's typed steps (raise, pause for
  tool n, probe, set length) with their output lines, equal today's rows for every `3q0n` guide golden. The one
  sentence that names the Curvyo connector in a change pause, "Set Z again: no tool length offset without the Curvyo
  connector", is reworded to "Set Z again: no tool length offset" **(Proposal)**; it is the only text difference
  S1-C1 may list.
- **S1-C5** Given the crate's public chord tolerance constant, then the writer's chords and the prediction in
  `curvyo-cnc-core/src/checks.rs` both use it (a test that an arc's predicted chord count equals the written count for
  arcs of two radii), and the generator's own `FLATTEN_TOLERANCE_MM` is a separate constant.

**The canonical text (parser, writer, translator)**

- **S1-C6** Given the typed program of every golden job (CNC and laser), when written as canonical text and parsed,
  then it parses back equal without a tolerance, and the parsed program written as dialect text gives the same bytes
  as the original (the spike's round trip over all goldens, now a permanent test). The test needs the generators, so
  it lives in `curvyo-cnc-core` and `curvyo-laser-core` and stays there after the cut.
  **Amended 2026-12-25 (lead's decision, product owner; Proposal, vetoable at the demo):** the text round trip is exact
  in every dialect except one place: on the `G1` chord lines of an arc in the `generic` dialect a coordinate of a
  written line may differ by at most 1 micrometre (0.001 mm) between the original and the round trip, because the
  generator chords the unrounded arc centre and the canonical text holds it on the micrometre grid. Nothing else may
  differ: not a word, not a line, not another dialect (`tests/support/round_trip.rs` of both crates; the assertion
  `acceptance_bkdk_s1_step3_tester::s1_c6_cnc_job_round_trips_strictly_in_all_twelve_dialects` is changed to this text).
  The accepted `cnc_generic_*` goldens are not re-blessed (S1-C1, S1-C3); the PR lists the exception.
- **S1-C7** Given lengths in whole micrometres, then the text writes millimetres with at most three decimals and no
  trailing zeros (`12.5`, `0`, `-1.25`, never `12.500` or `-0`), a dwell in seconds with at most three decimals, `F`
  and `S` only when they change, and a motion word on every motion block; given the foreign number `1.0004` it is
  rounded once to `1` (the micrometre), `1.0005` to `1.001`, and parsed text then writes the rounded value.
- **S1-C8** Given text whose first line that is not blank and not `%` is not `(curvyo canonical 1 laser)` or `(curvyo canonical 1 spindle)`,
  then it is refused with line 1 and "the job mode is missing" and the mode is never guessed from the words; given
  `(curvyo canonical 2 ...)` it is refused with "canonical 2 needs a newer connector"; the mode is a field of the typed
  program.
- **S1-C9** Given any `(curvyo ...)` comment other than the E1 line, `(curvyo raster N)` and `(curvyo addon <id> <value>)`,
  then it is refused with its line (R1: the list of extensions is closed; E6 to E8 of canonical 2 are added by Frage r4q1, S1b-C32 to S1b-C36); an ordinary comment in parentheses is kept
  as a comment.
- **S1-C10** Given a file using each word of the subset (`G0 G1 G2 G3`, `G4 P`, `G98 G81`, `G98 G83`, `M0`, `M2` and
  `M30`, `M3`/`M4` with `S`, `M5`, `T<n> M6`, `M7 M8 M9`, `M62` to `M65`, `M67`, `M68`, and once per program `G21`,
  `G90` or `G91`, `G17`, `G94`, `G91.1`, `G54`; one file `all_words.ngc` with a golden per key, placed as ADR bw87
  says), then it parses and translates to each dialect that has the words, except `M62` to `M65`, `M67` and `M68`:
  they parse, and translation refuses them with "Line N: output K is not mapped on this machine" until slice 2 maps
  them. A `G54` is written into the dialect text, and without one the text selects no offset.
- **S1-C11** Given `G40`, `G43`/`G49`, `G64 P` or `G80`, then the block is read and dropped and the job's answer carries
  a warning naming line and word (the dialect table or the change strategy writes its own).
- **S1-C12** Given `G38.2`, `G10 L20`, `G20`, `G55` to `G59`, `M1`, `M66`, a `$` line, an O-word, a parameter (`#`), an
  expression (`[`), or `M100` to `M199`, then the whole job is refused with the first such line and its word and nothing
  is translated or dropped silently.
- **S1-C13** Given job mode `laser`, then `M3 S0` arms constant power, `M4 S0` dynamic power, `S` on a `G1` is per mille
  of the machine's maximum and is scaled to the controller's `S` range (the same value today's laser writer writes for
  the same power and maximum, golden), `M8`/`M9` is air assist switched on with the next burn and written as today's
  default air choice of the profile writes it (golden of a fixture with and one without an air pump), and `M7` is
  refused; given job mode `spindle`, then `S` is rpm, `M3` clockwise, `M4` counter-clockwise, `M7`/`M8`/`M9` mist,
  flood and off; given a dialect table that lacks a word the job uses (for example `M4` on a dialect that has none),
  then the translation is refused naming dialect, word and line, never dropped.
- **S1-C14** Given a `G98 G83` or `G98 G81` hole, then a dialect with canned cycles gets the cycle once and the holes
  after it modal, a dialect without gets expanded moves (fixtures `cnc_linuxcnc_drill_peck.ngc` and `cnc_grbl_drill_peck.nc`
  as the two shapes), the return height is the Z the tool stood at before the first hole or `R` if higher, taken
  from the program and not from any config.
- **S1-C15** Given `(curvyo raster N)` followed by exactly N blocks `G1 X Y S` on one straight line (within 1 micrometre)
  and one way, when translated for a controller whose `S` maximum is 255, then each `S` is scaled first and neighbouring
  stretches of equal scaled `S` become one move; a stretch of 1 per mille becomes `S0` and is dark; the first block may
  carry `F`, no block carries another word (goldens for a maximum of 255 and of 1000).
- **S1-C16** Given a merged dark stretch, then under `M4` it is `G1 ... S0` at the line's feed, and under `M3` it is `M5`,
  a rapid `G0`, and `M3 S` again before the next burn (the grey raster golden `raster_grey_m4` and an `M3` twin of it,
  added in this slice if none exists).
- **S1-C17** Given N blocks that are not on one line, or go back, or carry another word, or a marker `(curvyo raster 0)`,
  then the job is refused with the marker's line; given the same blocks without the marker, then each is its own block
  translated one to one with `S` scaled, no merge, and a dark stretch moves at the feed (the burn is the same, the
  file longer).
- **S1-C18** Given a hand-written file `hello_mill.ngc` (two tools, a pocket, a drill cycle; one copy, in the place ADR
  bw87 names), then its translation to each of the 12 `mill-` keys equals a golden next to it, line for line, and the
  line map names for every output line the canonical block it came from, a block being the 1-based line of the
  canonical text where its instruction starts; lines the translator adds (preamble, a safe-height raise) name no block,
  the lines of a tool change, its hold pause included, name the `T<n> M6` block (2026-12-24: so Continue stays out of a
  change, 3vpj decision 7), and the lines of one canned cycle or one merged raster line name the same block.
- **S1-C19** Given the largest CNC fixture `cnc_grbl_adaptive` (dialect text 128 KB) and the grey raster
  `raster_grey_m4`, then a test measures the canonical text's size against the dialect text and the thread CPU time of
  build, write text, parse and translate, and the PR reports the numbers (R3). It is the first task of the text form,
  so a large value is known early. A value above the spike's guess (1.2 times, 10 ms, 1 ms) is an entry in
  `docs/technical-debt.md` and never a block.
- **S1-C41** Given text with a line over 255 bytes, nested parentheses, a block-delete `/`, text after `M2`/`M30`, a
  once-per-program word repeated or after the first move, a `T` without `M6`, a `G98 G81`/`G83` without `R` (or without
  `Q` for `G83`), an arc without `I J`, or a file without a mode (an E1 line is required; the `mode` field of
  `SubmitJob` is optional for `rs274ngc`), then the job is refused with its line and the text of ADR bw87's refuse
  table (one golden each in its `refuse/` directory); a CR LF line end is read as a newline.

**The connector takes canonical text**

- **S1-C20** Given a connector on a GRBL controller and a client sending `SubmitJob` with the format `rs274ngc`
  (canonical text, E1 line, size and hash as for any job) for the typed program of a CNC fixture of `mill-grbl` or a
  laser fixture of `laser-grbl` that carries no tool-change description (descriptions travel in `SubmitJob.tools` from
  slice 1b) and whose maximum power equals the virtual GRBL's `$30`, when the job is held, started and finished on the
  virtual GRBL, then the streamed text is, byte for byte, the dialect text the same job streams today as `gcode`
  (golden per fixture), because a connector with no machine config translates with its controller kind's defaults
  (the kind's dialect key, the dialect's own change: manual pause on the GRBL family, `T<n> M6` on LinuxCNC; no header
  or footer; no output map; the `S` maximum the controller reports). A fixture of another key (for example
  `mill-grblm3`), with header lines or with a described tool change holds in slice 1b (S1b-C9, S1b-C10, S1b-C26).
  **Narrowed 2026-12-25 (Proposal, product owner):** the byte equality holds for jobs with one tool. For a job with
  several tools, the lines that name a tool (the header's `(T<n>: <name>)` and the change pause's `Tool change: <name>`)
  read `T<n>` until the tool names travel in `SubmitJob.tools` (slice 1b); every other line is equal. The header line
  "Work zero: front left corner of the page" is a comment that is untrue for a foreign job; it stays in slice 1 (a
  comment, no effect on any machine) and is worded neutrally for a canonical job in slice 1b with the header lines. **Restated 2026-12-26 (Proposal):** it stays in
  canonical jobs in slice 1b too, because S1b-C20's byte equality with the dialect text wins; the neutral wording waits for
  the formats cut (`curvyo/machine-formats`).
- **S1-C21** Given canonical text that breaks a rule of S1-C8 to S1-C12, S1-C17 or S1-C41, a byte outside printable ASCII,
  newline and CR LF, a size above the limit, or a hash that does not match, then the job is answered `Rejected` with the
  reason (`NotAscii`, `TooLarge`, `HashMismatch` as today; the new reason `NotCanonical` with line, word and text for
  the canonical rules), nothing is held and the controller gets no byte; given an E1 mode different from the
  controller's laser mode state, then `ModeMismatch`; given a `mode` field on `SubmitJob` and an E1 line that
  disagree, then `ModeMismatch`.
- **S1-C22** Given a job sent with the format `gcode` (dialect text), then it is held and streamed unchanged, never
  translated, checked by the existing line rules, and every existing job-intake test passes without edits.
- **S1-C23** Given a canonical job, then `SubmitJobMap` names blocks (the canonical lines of S1-C18) and the connector
  maps them to the output lines of its translation; a map that names a block the program does not have is answered
  with the refusal today's `SubmitJobMap` gives for a line the job does not have (code and text as in `job_map.rs`,
  golden; **2026-12-25, aligned to the code on main:** the text is "The map names a line that is no pass of a spindle job
  or no mark of a laser job.", for a block that starts no block as for any line the job does not have; ADR 3vpj decision
  6, `adrs.md` C-table and the tester's literal follow); `SubmitChangePlan` for a canonical job is answered `UnexpectedMessage` ("The connector plans the tool
  change of a canonical job"), because the connector plans the change from its own translation; for a dialect-text
  job both name lines as today; an older connector answers `SubmitJob` with the format `rs274ngc` with `Malformed` and
  never holds a canonical job (golden messages for all forms).
- **S1-C24** Given the three spike fixtures (`two_parts`, the tool-change job, the grey raster), sent as canonical text
  to the virtual GRBL and interrupted at every output line, then for each line the entry that Continue job proposes
  (with the job's map) is the entry the same job sent as dialect text proposes (comment text apart), except where that
  line lies inside a tool change or a probe, where the entry is the line before it; it is never offered where the
  dialect-text job refuses (Alarm, Not homed, Work offset changed), and the state rebuilt at the entry (tool,
  spindle, units, plane, offset, outputs) equals the dialect job's (R2, restated). The same check for a described
  tool-change job is S1b-C26.
- **S1-C25** Given a canonical job sent by a program that sends no map, then Continue job proposes today's line by today's
  rule, Earlier and Later are absent and nothing is refused for the missing map (`specs/x0k2` criterion 10).
- **S1-C26** Given a canonical job sent to the virtual GRBL with two reference points confirmed at a moved and turned
  workpiece, then the lines sent from the entry equal those of the same job sent as dialect text with the same
  confirms (the shift and turn act on the translated text; PR 752 is on main before this slice starts), and the
  refusals of `specs/x0k2` criterion 32 hold in their words.

**LinuxCNC takes jobs (per Frage 8dpk, `rgmg`)**

Criteria marked *Double* are gate tests on the recording double of `curvyo-connector-io` (lines and commands sent, in
order). Criteria marked *Simulator* are a checklist the tester runs on the LinuxCNC simulator of
`curvyo/machine-simulations`; the PR lists each with its result, and they are not gate tests. How `linuxcncrsh` takes a
job was probed on 2026-12-23 (step 0, "Probe result"): the connector writes the job file and runs it with `set open` and
`set run`; the traps listed there (an ACK only means "received") are part of S1-C30 to S1-C32 and S1-C42.

- **S1-C27** *Double.* Given a LinuxCNC controller (controller kind `linuxcnc`, link `linuxcncrsh`), then `SubmitJob`,
  `JobChunk`, `SubmitJobMap`, `Start`, `Pause`, `Resume`, `Stop` and, per Decision 8g5t, `ContinueJob` are accepted
  under today's roles, unchanged (`access.rs`, `3q0n` "Roles today": a member sends a job and sees status, Pause and
  Stop go at once, Start and Resume of a member wait for an owner, `ContinueJob` is owner-only; **2026-12-25: the
  words "owner starts, member reads" were wrong and are dropped, this slice changes no access rule**);
  `SubmitChangePlan` answers as in S1-C23 for a canonical job and `NotForController` for a dialect-text job (the native
  change is the controller's, no plan); `RestartFromLine` answers `NotForController` (Continue job replaces it); a
  LinuxCNC connector with no INI answers every job message of this list `NotForController` ("Jobs need the Curvyo
  adapter on the LinuxCNC host") with no byte sent and no file written (2026-12-25; ADR 3vpj decision 9); `Home`, `Jog`, `JogBy`,
  `JogKeep`, `JogStop`, `MovePath`, `GoToPoint`, `SetZero`, `ReadPoints`, `SetPoint`, `FireTest`, `Probe`, `Unlock`,
  `ConfirmChangeRow` and `RetryChange` still answer `NotForController` ("Not for LinuxCNC yet") with no byte sent; the
  connector never sends `set machine on` or `set estop off`; Settings read and write (`rgmg`) behave as before.
- **S1-C28** *Double.* Given a job whose mode is `laser` (Decision z3bf), then a LinuxCNC controller answers
  `ModeMismatch` ("LinuxCNC takes spindle jobs only for now"); a spindle-mode job is taken.
- **S1-C29** Given a CNC page whose machine has the controller kind LinuxCNC and is connected, when the owner presses Send
  to machine, then the button is enabled (not greyed), and the job sent is dialect text of `mill-linuxcnc` equal to
  Export job file for the same page (`T<n> M6`, `G43`, `G98 G83` where the fixture has them: `cnc_linuxcnc_*.ngc`); a
  Send is offered to whoever may send a job today (a member can, `3q0n` "Roles today"; 2026-12-25: "a member sees no Send"
  was not an accepted rule and is dropped); `can_send` is true for `mill-linuxcnc` and stays false for the other export-only dialects
  (`3q0n` S10a-C1, changed by this slice).
- **S1-C30** *Double and Simulator.* Given a held two-part job on LinuxCNC, when the owner presses Start, then the
  status shows Running with the line count, and the job ends Done when the controller reports the program finished,
  with no executing-line claim at Done (Done is IDLE with no error, E-stop off, machine on and no Stop of its own,
  ADR 3vpj decision 9; `get program_line` after a normal end is not verified); the job list keeps its result and `jobs.log` records the send
  and the start with client and time ("Sent by", "Started by") as for every controller, not `admin.log` (F5, 2026-12-25).
- **S1-C31** *Simulator.* Given a job with a second tool, then the file holds `T2 M6` (the dialect's native change, E4
  without a config) and the connector offers no change guide of its own (as for grblHAL's native change); when the
  connector reads `iocontrol.0.tool-change` TRUE with `halcmd getp` on the host (read-only, never `setp`; `linuxcncrsh`
  reports no wait, "Probe result"), the status shows the job as paused with the words "Paused at line <n>: Waiting for
  the tool change at the controller" (UX words), and when the change is confirmed at the controller the pin falls and
  the job shows Running again. Curvyo's Resume does not end the wait (probe: `set resume` leaves it standing). The wait
  is never inferred from the job text: an `M6` for the loaded tool does not wait. *Double:* given `halcmd` not found
  or failing, the job shows plain Running and nothing is guessed; the PR then reports S1-C31 as not met on that host,
  never passed (lead's decision 2026-12-23, Proposal; ADR 3vpj decision 9). On the wire the wait is `Paused` with a
  new optional field naming it (golden, additive minor). *Simulator precondition:* the stock simulator never waits
  (its HAL loops `tool-change` back to `tool-changed`), so the tester first breaks the loop
  (`halcmd unlinkp iocontrol.0.tool-changed`, `halcmd setp iocontrol.0.tool-changed 0`) and answers the change with
  `halcmd setp iocontrol.0.tool-changed 1`, as the probe did (`s3.py`).
- **S1-C32** *Double and Simulator.* Given a running job, when the owner presses Stop, then the abort goes to the
  controller (as the existing Stop does) and the status ends Stopped with the executing line; the job is back in the
  list as interrupted; given Pause, the controller pauses and Resume continues from the paused line (file run: the executing line never goes back).
  **Added 2026-12-25 (Proposal, product owner; from the step 6 reviews, the words of ADR 3vpj decision 9):** a Stop with a
  held job that never started discards it and also sends the abort (`3q0n` S10a-C9 stays); an end is Done only when the
  controller read IDLE with no error, E-stop off and machine on; an end whose reads timed out or failed, a `set run` that
  was not answered, or a link lost during the run ends the job *interrupted* (list entry, Continue possible), never Done
  and never "Not started"; only a `NAK` or a step before `set run` is "Not started".
- **S1-C33** *Double.* Given each of the fixtures `cnc_linuxcnc_two_parts.ngc`, `_tool_change.ngc`, `_drill_peck.ngc` and
  `_program_lines.ngc`, then the LinuxCNC modal reader's state before a stated line equals the hand-written expectation
  table next to the test (units, distance mode, plane, work offset, tool, spindle and direction, feed, coolant, the active
  canned cycle with `R` and `Q` between `G83` and `G80`, and the position as far as the text gives it), including the
  line inside a drill hole and the line after the cycle. (2026-12-25: the test is the unit test
  `the_state_before_a_line_of_the_four_fixtures_is_the_hand_table` in `curvyo-connector-core/src/modal/linuxcnc_tests.rs`,
  inside the crate because the reader is private; the *Double* mark means no controller is needed.)
- **S1-C34** *Double* (**Decision 8g5t**, Proposal.) Given a LinuxCNC job stopped at a line and an owner, when Continue
  job is confirmed, then the connector writes the entry sequence of `specs/x0k2` criterion 7 in the LinuxCNC dialect
  (retract to the safe height in machine coordinates, travel above the entry, spindle on with its dwell, descend at
  feed, then the job from the entry), checked on the recording double line by line, and refuses where the state cannot be
  rebuilt with its word as on GRBL. The entry sequence is written as an entry file, opened by the verify-before-run sequence and run from its first
  line, with progress mapped back by the entry's offset (ADR 3vpj decision 9); never `set run <n>` (its modal rebuild
  is not verified) and not queued MDI. **Added 2026-12-25 (Proposal, product owner; as built, the spec had no words for it):**
  homing is the operator's at the LinuxCNC screen, so Continue needs every axis homed (`get joint_homed`) and answers
  `WrongState` "LinuxCNC is not homed" otherwise (never `HomeRequired`, which belongs to Curvyo's own Home); the retract
  height is the top of the Z travel read from the INI, or the change plan's safe Z, and without either the row says
  "Retract height unknown" and writes no entry; the tool in the spindle (`get tool`) must be the job's at the line, else
  "Tool n is in the spindle, the job is at tool m"; an active canned cycle is rebuilt as `G80` and `G98`/`G99` and `G64 P`
  are not restored (a limit, listed in the PR); a refused start of the entry or an interruption before the entry line
  gives the job back to the list. The row is
  greyed "Not for LinuxCNC yet" only if the Simulator run of this criterion fails, and the PR says so.
- **S1-C42** *Double.* Given a LinuxCNC machine that is off or in E-stop, when the owner presses Start, then the answer is
  `WrongState` with the words "LinuxCNC is off" (an instruction such as "turn it on first" is not written: no tips),
  no `set` command is sent (only `get estop` and `get machine` are read), and the app greys Start with the cause "Controller state: Machine off", or "Controller state: E-stop" for a machine in E-stop
  (adrs.md C18). Given the machine on and not in E-stop and the controller answering `NAK` to the first `set` (the
  connector has lost control to another session), then Start answers `WrongState` with
  "No control of LinuxCNC" (a cause, no instruction), nothing runs, the connector sends `set enable` again only at
  the owner's next Start and never during a run (default, Proposal, confirmed by the architect; ADR 3vpj decision 9 "A `NAK`").
  Homing is not part of this criterion: it was not tested (the simulator has `NO_FORCE_HOMING = 1`), and a not-homed
  refusal surfaces through the `get error` text like any other refusal (S1-C30's end classification; Proposal).
  **(F8, 2026-12-25)** A Start refused because another session holds control leaves the job held (it is not failed or
  dropped) and the status shows "Not started: No control of LinuxCNC" as its detail, the form every refused Start has in the app.

- **S1-C43** (added 2026-12-25, Proposal; blocks the slice PR, see "Review decisions"). Given a program or a canonical
  text whose first move targets 0 on an axis (`G0 X0 Y5`), then the written line carries that axis' word, never
  `G0 Y5`: the writer does not assume where the head stands before the first move. A test per dialect writes a first
  move to 0 on each axis and reads the word back. The goldens of today's fixtures that start that way (for example
  `cnc_grbl_face_work_area.nc`, line 7) are re-blessed in the commit that fixes it and in no other; S1-C1's list adds
  exactly those lines, each with fixture, line, old and new text (Frage, default: fix here).

**`curvyoctl send` (not built: Frage fssz C, 2026-12-23)**

- **S1-C35** Not built (Frage fssz C). There is no `curvyoctl send` command; other programs and scripts talk to the
  connector's protocol directly, and a hand-written canonical file reaches it through the app's Send job... (S1b-C30).
- **S1-C36** Not built (Frage fssz C).
- **S1-C37** Not built (Frage fssz C). The hand-written `hello_mill.ngc` stays the golden input of S1-C18; its run on
  the virtual GRBL and on the LinuxCNC simulator is checked by S1b-C30.

**Wire, version, format**

- **S1-C38** Given the protocol, then `rs274ngc` (the format word), `NotCanonical` (the reason) and the block-keyed job
  map (`SubmitJobMap`) of S1-C23 are additive minors (the change plan is not block-keyed: the connector plans the change
  of a canonical job itself, adrs.md C12) with golden messages in `curvyo-connector-core/tests`, an older client's messages
  still parse, `Welcome` carries the optional `formats { version, canonical }` (the crate's version, `0.1.0` while it
  is a workspace member and its release tag after the cut, and the canonical versions taken) and `ControllerInfo` the
  optional `dialect_keys` (golden `welcome_formats.json`). **2026-12-25:** the keys are those of the attached controller's
  family: the GRBL family lists its six (`mill-grbl`, `mill-grblm3`, `mill-grblstm`, `mill-grblhal`, `laser-grbl`,
  `laser-grblhal`), LinuxCNC lists `mill-linuxcnc`; the golden on the branch holds the six and is right (ADR 3vpj decision
  2 and the golden agree; a note that the two keys of an earlier draft were fewer is void).
- **S1-C39** Given the project file, then `format_version` is unchanged, no feature is added, and every project
  round-trip test passes without edits.
- **S1-C40** Given the gate, then the crate and the translator have no test that sleeps on wall time, the crate has
  unit tests per rule of S1-C7 to S1-C17 and S1-C41, and `cargo doc` with `-D warnings` is clean.

### Slice 1b: One machine config, held by the connector (Frage 3drq C)

Right after slice 1, directly on main. The demo is two clients on one connector seeing one config, and the one-press
move of a profile's setup. It changes accepted `3q0n` behaviour (list below) and goes to the customer with the PR.
Until a machine is moved, Curvyo sends it dialect text from the profile and nothing a maker sees changes
("Before slice 1b"). All config messages carry no machine key (a connector serves one machine; 0177 adds the key).
The UI texts are those of `ux-notes.md`; the rows that follow a Frage default are named.

**The record, its store and its messages**

- **S1b-C1** Given the config type in the formats crate, then it has a `format` number (1 at the start) and holds exactly:
  one optional section per job mode: `spindle` (its own dialect key, a `mill-*` key; the CNC header and footer lines; the
  tool-change description, scenario A to D with the manual pause's probe fields; the changer's pockets with tools,
  drawbar word and dwell) and `laser` (its own dialect key, a `laser-*` key; the laser header and footer lines; today's
  air choice). It holds no laser maximum power and no `S` maximum (Frage 7c26 A: the translator scales with the
  controller's `$30`), no logical output map (format 2, slice 2), no "home first"
  (`connector.toml`'s Require Home stays its one home) and no peck re-entry (the app has no field for it; the translator
  keeps today's constant). A golden JSON file per format exists, a config of format 1 read back writes the same bytes,
  and a config that uses no field of a newer format is written at the lowest format that holds it.
- **S1b-C2** Given an owner's `SetMachineConfig { config, base }` with the current `base` (`null` for the first store),
  then the connector stores it in its state directory as `machine-config.json` (not in `connector.toml`), answers
  `MachineConfig { config, base }` with the SHA-256 of the stored file, pushes the same to every connection that has
  asked, writes one `admin.log` line with client and time, and keeps it across a restart.
- **S1b-C3** Given any paired client including a member, when it sends `GetMachineConfig`, then it is answered
  `MachineConfig` (config absent when the connector holds none) and from then on gets a `MachineConfig` on every change;
  given a member's `SetMachineConfig`, then `Error { OwnerRequired }`, no state change and no request waiting.
- **S1b-C4** Given a config where a position or number breaks a rule (change, plate or sensor position outside the travel
  the connector knows; safe Z above the Z travel or below its lower limit, the rule of `3q0n` S7-C4; a pocket repeating
  a position within 1 mm; a number outside the field's range), then `SetMachineConfig` is refused with `InvalidConfig`
  and the field named as a dotted path with its value and the rule in words, as adrs.md C18 writes it
  ("spindle.change.safe_z_mm: 5 is above the Z travel (Z -60 to 0)"), nothing stored; where the connector
  knows no travel, positions are not checked there (the app's check stays); given a header, footer or change-description
  line that is doubtful (not printable ASCII, over the line length, an unknown `{name}`, a modal change
  `G20 G91 G18 G19 G93`), then it is stored as typed and never refused; the one exception is a header or footer line
  that holds CR or LF, which is refused with its path (`spindle.header[1]`), because the translator would stream it as extra
  commands (2026-12-26 **(Proposal)**, built).
- **S1b-C5** Given a `SetMachineConfig` whose `base` is not the stored one, then it is refused with the new error code
  `ConfigChanged`, nothing stored, and the current `MachineConfig` follows as the next message to that connection (two owners never overwrite each other unseen).
- **S1b-C6** Given a config of a format higher than the connector reads, then `SetMachineConfig` is refused with
  `InvalidConfig` ("written by a newer version (this one reads 1 to N)") and nothing stored; given a stored config of a
  newer format (a downgraded connector), then the file is left untouched and never rewritten, canonical jobs for that
  machine are refused with "This machine's config needs a newer connector" and dialect-text jobs are still taken; given an
  unknown field inside a known format, then it is refused with the field's name and never dropped.
- **S1b-C7** Given an older connector, then `GetMachineConfig` and `SetMachineConfig` are answered `UnknownType` and the
  app treats the machine as holding no config.
- **S1b-C8** *Not built (Frage 9xh5 C, 2026-12-24).* There is no `curvyoctl machine-config get` or `set`; the id stays so references resolve.

**Translation with the config**

- **S1b-C9** Given a config with header lines and footer lines, when a canonical job is streamed, then they appear exactly as
  typed, header lines after the dialect's own start-up lines and before the first move, footer lines after the last move,
  one per row (golden per dialect; `3q0n` S3-C1 spelled for the connector), and `{tool}` and `{rpm}` are replaced
  by the translator at the connector, every other text written unchanged. `{s_max}` is replaced in a laser job's lines, from the `S`
  maximum (`$30`) it translates with; in a spindle job's lines it stays as typed, as the `3q0n` S3-C6 golden has it
  (as built, adrs.md C18, 2026-12-26 **(Proposal)**: a spindle job has no `S` maximum of its own to name).
- **S1b-C10** Given a config with a tool-change description (scenario A to D) or a changer, and a job that carries its tool
  table (`SubmitJob.tools`: number, description, speed), then the streamed change lines and the tool comments are those
  of `3q0n` S7-C2 and S9's goldens (`cnc_grbl_tool_change.nc`, `cnc_grbl_toolchange_a.nc` to `_d.nc`,
  `cnc_grblhal_toolchange_a.nc` to `_d.nc`) for the same job; given a machine with no description, the bytes are the
  same as without a config.
- **S1b-C11** Given a connector that holds no config for the machine, then a canonical job is translated with the defaults
  of slice 1 (S1-C20) and a dialect-text job is untouched, so a machine nobody moved behaves as after slice 1.
- **S1b-C12** Given two owners' clients (two Curvyo installs) paired with one
  connector, when one of them stores a changed header line, then the other receives the push without reconnecting, and
  its next job uses the new line; the second owner's write on the old `base` gets `ConfigChanged`.

**What Curvyo does with it**

- **S1b-C13** Given a connected machine whose connector holds a config, then a push replaces the profile record's copy
  without asking and without a notice, the page copy follows it by ADR 0039's rules (Frage vg4t B, 2026-12-23: the pages keep their copy and "Update n
  pages" is offered after the config was taken; until it is pressed a page shows "Differs from profile" and Export
  writes its old lines; the pages never follow by themselves, and the option A of adrs.md C22 is not built), and the Machine pane shows the
  copy; at connect the copy is compared once: equal, nothing happens; different, S1b-C19 applies and the copy stays
  untouched until the owner picks. While S1b-C19's choice block stands, the rows of `ux-notes.md` 2.1 are read-only
  **(Proposal, UX)**, so the screen, Export job file and Send cannot differ unseen (the pane and Export show the
  untouched copy, Send uses the connector's config: the connector wins, narrowed by Frage ndek A: while the page's copy differs, Send is greyed until the page is updated); after the pick all three agree, except for a laser `S` where the profile's maximum power and the controller's `$30` differ (7c26 A, S1b-C21).
- **S1b-C14** Given an owner editing the Program group (header and footer lines), the Output format pick, or the Set up
  steps Tool change, Change position and Tool changer of a connected machine with a config, then the edit is sent as
  `SetMachineConfig`, the field keeps the typed text until the answer and takes the value then (the connector's rows also include the probe
  fields of the tool-change description and the air choice, S1b-C1), a refusal
  (`InvalidConfig`) shows its cause in the field, and a `ConfigChanged` keeps the owner's typed text, takes the current
  values for every other row and shows "Changed by another owner" (a failure notice, as no notice follows a success);
  a second commit writes on the new `base`; a connection lost before the answer returns the field to the copy's value
  with "Not saved: Connection lost"; a push that arrives while a field has focus never overwrites its uncommitted text.
- **S1b-C15** Given a member, then the Program group and the Set up steps are read-only or absent exactly as in S3-C8 and
  S7-C25 (no write, no armed button).
- **S1b-C16** Given a connected machine whose connector is out of reach, or the browser build (Frage hcqq B,
  2026-12-23), then its copy stays editable as `3q0n` accepts today, Export job file writes from the copy (never
  blocked, R-SYS-002), and what was edited is kept in the copy; at the next connect to a connector whose config differs,
  S1b-C19 applies once and the owner picks. No "moved" mark is stored and no read-only state is shown for this.
- **S1b-C17** Given a machine without a connector (SD card only, or never connected), then everything of `3q0n` S3 and
  S7 to S9 works as accepted: lines in the profile record, edited there, export from the profile.
- **S1b-C18** Given an owner's app connected to a connector that holds no config for the machine, then, for the job mode of the profile (a machine is
  moved per mode: the connector holds the section of that mode), the machine's Connection group shows the row Setup with the value "In this Curvyo" and one button Move (`ux-notes.md` 2.2), whether
  or not the profile holds only defaults; on the press the app sends `SetMachineConfig` on the current base (`null` when the connector holds no config at all) with the profile's mode section added to the sections the connector already holds, and the profile's values become the
  copy and the value reads "On <connector>"; before the press jobs are sent as dialect text with today's bytes; a
  member's app never shows the button; while the connector is out of reach the row is absent (the state is not stored);
  the button is offered whenever the connector holds no section for the job mode (Reset keeps the config, Frage 2xpa B).
  "Moved" is never stored (Frage hcqq B).
- **S1b-C19** Given the connector holds a config and at connect the copy differs (another install moved first, a foreign
  program set one, or this app's copy was edited offline, Frage hcqq B), then an owner sees the differing values once and picks
  **Keep the connector's** alone (one press; the copy takes the connector's values; Frage 9xh5 C, there is no "Use mine"); a member's app takes
  the connector's silently; until the pick the copy is untouched, so no value is held aside anywhere else.
- **S1b-C20** Given a moved machine (per mode: the connector holds the section of the job's E1 mode; a job of the other mode goes as
  dialect text from the profile), then Curvyo sends canonical text (format `rs274ngc`) with the job's tool table, and
  its GRBL jobs reach the virtual GRBL as the same bytes as the golden dialect text for the same job (for a laser job where the profile's maximum power equals the virtual GRBL's `$30`, Frage 7c26 A), header lines,
  change descriptions and air choice included (the `3q0n` goldens: S3-C1, S3-C3, S7-C2), with only the lines
  S1-C1 lists. **No fallback (Frage r4q1, answered 2026-12-26: "That should not exist. If it cannot be expressed canonically we need a fitting
  extension"; **(Proposal)** for the design, architect C25):** every moved machine's job goes canonical and the connector
  translates it; no job goes as dialect text from the copy while the connector holds the section of its mode. What
  canonical text and the config could not say before has its place now: a tool change raised over a fixture (job data, E6),
  a profile's change height or spin-up (config, S1b-C33), the stock's centre of a plate on the workpiece (job data, E7), a
  laser job that homes first (job data, E8) and reference marks (the canonical lines name them); S1b-C32 to S1b-C36. A key
  the copy's dialect lacks is checked for every job (S1b-C24). The equality with the dialect text, and the Continue entry of
  S1-C24 (including the drill-continue entry, which S1b-C20 names for the first hole only), hold for every job of a moved machine.
- **S1b-C21** Given a laser machine on a controller that reports `$30` (Frage 7c26 A, 2026-12-23), then the translator
  scales a laser `S` with the controller's `$30` (golden for `$30=1000` and `$30=255`), the config holds no maximum, and
  the output changes where the profile's maximum power and `$30` differ (Export job file from the copy scales with the
  profile's Max power **(Proposal**, adrs.md C15), so Export and Send differ exactly there); `cac8`'s block "Differs from machine" shows
  that difference. Given a controller that reports no maximum, then a laser job is refused with "The controller reports
  no S maximum" (words in `ux-notes.md`) **(Proposal)**.
- **S1b-C22** Given a change route that crosses a fixture's keep-out or a safe Z that needs the page, then the check runs in
  the app on the copy before send (S9-C3, S9-C4 unchanged in words), and the connector checks only positions against
  the travel it knows (S1b-C4).
- **S1b-C23** Given a machine whose config names a dialect key the app's linked crate (or the connector's) does not know,
  then, for a key the app's linked crate does not know, Export is greyed with the cause "This machine needs a newer Curvyo" and Send stays enabled (the connector translates); for a key the connector does not know, Send is refused with "This machine needs a newer connector"; never falling back to
  another dialect; given a config of a newer format than the app reads, then it shows read-only with "Needs a newer
  Curvyo to edit", sending still works and download says "This machine needs a newer Curvyo".
- **S1b-C24** Given a new config started from a machine-database entry, then its dialect key is the controller kind's
  default (a `controller` to key table in `curvyo-connector-core`; the vendored database holds no dialect key today),
  and the config the owner confirms is what is stored.
- **S1b-C25** Given the project file, then the features `laser.program_lines`, `cnc.program_lines`, `cnc.tool_change` and
  `cnc.tool_changer` stay, `format_version` is unchanged, every project round-trip test passes without edits, and the
  amended `3q0n` criteria and ADRs hg07, 5r7c and qyhc carry a note for the copy.
- **S1b-C26** Given a described tool-change job (scenario with `G53` and probe lines) in the config, sent as canonical text
  to the virtual GRBL and interrupted at every output line, then the check of S1-C24 holds for it.
- **S1b-C27** Given a moved machine's Program lines, Output format pick or Set up steps (Tool change, Change position,
  Tool changer) (Frage 0wpc B, 2026-12-23), then an edit is a connector write and no History step: Ctrl+Z skips these
  rows and undoes the last History step before them, the rows keep the value the connector holds, and "Edit machine"
  shows no undo entry for them; the owner edits the field back by hand (a normal `SetMachineConfig`, which can end in
  `ConfigChanged`). An edit made while not connected (connector out of reach, or the browser build; Frage hcqq B) is a History step as
  today; while connected, Ctrl+Z and Ctrl+Shift+Z pass over such steps, so an undo never writes to the connector
  (`ux-notes.md` 2.4). For a machine that is not moved, every edit is a History step as today.
- **S1b-C28** Given a Reset of the connector (Frage 2xpa B, 2026-12-23), then the stored machine config is kept, a client
  reads the same `MachineConfig` after it, and S1b-C18's button is not offered again.
- **S1b-C29** Given a held job and a later change of the config, then the job streams the translation made when it was
  assembled and its row shows nothing new; the job's counts (`Running 120 / 412`, "Interrupted at line n") are lines
  the connector streams, never canonical blocks.
- **S1b-C30** Given an owner's app connected to a connector, when Send job... (a file from disk) is given a file whose
  first line that is not blank and not `%` begins with `(curvyo canonical` (the E1 line; Frage 0wpc B, 2026-12-23), then the file is sent
  as format `rs274ngc` (mode from the E1 line, size and hash as for any job), held, and translated by the connector
  with the machine's config (the defaults of S1-C20 where it holds none); a file whose E1 line names another mode than the controller's (a laser file to a spindle controller or the
  reverse) is refused `ModeMismatch` before its body is read (2026-12-26 **(Proposal)**, built; a fault of the E1 line itself keeps
  its own words); another refusal (`NotCanonical` with line and word, S1-C21) is shown with its reason and nothing is held; when the connector's `formats.canonical` is
  absent or lacks the file's E1 version (a newer canonical version, an older connector, S1-C23), the app refuses the
  file locally with the words of `ux-notes.md` 1.4 and sends nothing, never as `gcode`; the cloud transport (the browser build's Send job...) makes the same file check, and it is required: an E1 file is never sent as `gcode` there either (decision of the lead, 2026-12-26). Given the hand-written `hello_mill.ngc` of S1-C18, then Send job... followed by Start streams to the virtual GRBL
  the text of its `mill-grbl` golden (manual change pause, expanded pecks) and, *Simulator*, to the LinuxCNC simulator the
  text of its `mill-linuxcnc` golden (`T2 M6`, `G43`, `G98 G81`), and both jobs end Done. Who may send is unchanged.
- **S1b-C31** Given Send job... with a file whose first line that is not blank and not `%` does not begin with `(curvyo canonical` (a file with an E1 line further
  down included), then it is sent as plain text, format `gcode`, exactly as today (a `(curvyo ...)` word in it is a
  comment to the controller) and every existing Send job... test passes without edits.
- **S1b-C32** *Raised change (case 1, E6).* Given a moved CNC machine whose changer has written moves and a job with two tools whose
  second change is raised over a fixture (job data, `3q0n` S9-C4), then Curvyo sends canonical text in which the line
  `(curvyo change_safe_z <z>)` (machine Z, three decimals at most) stands on the line before that `T<n> M6`, never before the
  program's first, and the file's E1 line reads `canonical 2`; the job reaches the virtual GRBL as the same bytes as the dialect
  golden of the same job (`mill-grbl`, `canonical/change_raised.ngc`), the probe's travel grown by the raise as `with_safe_z`
  does. The connector refuses with the line, in these words, and sends no byte: a machine without a changer with written moves
  "Line n: a raised change needs a changer with written moves", a z below the changer's safe Z "Line n: change safe Z -20 is
  below the changer's safe Z (Z -10)", a z above the Z travel's top where it is known "Line n: change safe Z 5 is above the
  Z travel (Z -60 to 0)"; it never clamps. A job whose changes are not raised carries no E6 and stays `canonical 1`.
- **S1b-C33** *Change height and spin-up (case 2, config).* Given a profile whose change height is 45 mm and spin-up 7 s, then
  Move stores both in the connector's spindle section (`change_height_mm` 0.5 to 1 000 mm on a micrometre grid, default 30;
  `spin_up_s` 0 to 30 s, default 3; each written only when it is not the default, so a stored config without them keeps its
  bytes and the config format stays 1, unreleased), the pair of `curvyo-cnc-core` carries both without loss (a round trip over
  the `3q0n` goldens and a profile with 45 mm and 7 s), a job with more than one tool reaches the virtual GRBL as the same bytes
  as the dialect golden of that profile, and a value outside its range is refused at `SetMachineConfig`
  ("spindle.change_height_mm: 0.2 is outside 0.5 to 1000", "spindle.spin_up_s: 40 is outside 0 to 30"; the change height is a
  work Z and is not checked against the travel). The pair of `curvyo-laser-core` does not change. Both rows join the key list of
  the copy comparison (S1b-C19): a differing page gets the block and the grey-out of Frage ndek A, and a write of either row is
  no History step (0wpc B).
- **S1b-C34** *Stock centre (case 3, E7, scenario D).* Given a moved CNC machine whose measure is a plate on the workpiece with no
  stored touch point and a job with more than one tool, then Curvyo sends `(curvyo stock_centre <x> <y>)` (work X and Y, once,
  after the header comments and before the first move; `canonical 2`), the job reaches the virtual GRBL as the same bytes as the
  dialect golden of the same job (`canonical/stock_centre.ngc`), and with a touch point stored the line is absent and the stored
  point wins (golden `cnc_*_toolchange_d.nc`, equal as before). A hand-written file with a plate on the workpiece and neither
  the point nor E7 is refused "Line n: a plate on the workpiece needs its touch point in the machine config or the job's
  stock centre". A job with one tool carries no E7.
- **S1b-C35** *Home first (case 4, E8).* Given a moved laser machine and a job whose Start is "Home, then machine origin" (a page
  register, not the config: two pages of one laser may differ), then Curvyo sends `(curvyo home)` (laser only, once, before the
  first move; `canonical 2`) and the translator writes `$H` where the dialect writer writes it, so the job reaches the virtual
  GRBL as the same bytes as the dialect golden (`canonical/laser_home.ngc`, `laser-grbl`); Require Home is unchanged. A job with
  another Start carries no E8.
- **S1b-C36** *Reference marks (case 5, no new datum) and the shared rules of E6 to E8.* Given a moved laser machine and a job
  with reference marks, then Curvyo sends canonical text with the marks' map named in canonical lines, and the map the
  connector returns equals the dialect map of the same job (a test of its own), the bytes equal the dialect golden. For E6
  to E8 as a group: the writer writes the lowest version that holds the job, so every job without one stays `canonical 1`
  and every existing golden keeps its bytes; an E6, E7 or E8 line in a `canonical 1` file, E6 or E7 in a laser job, E8 in a
  spindle job, one given twice, E7 or E8 after the first move, E6 without `T<n> M6` on the next line that is not blank, and
  a malformed number are each refused by name with their line (the table of ADR bw87's note of 2026-12-26, for example
  "Line n: (curvyo home) needs canonical 2"); a connector that reads canonical 1 only refuses a version-2 job "Line 1:
  canonical 2 needs a newer connector" and sends no byte; before that, Send is greyed "This machine needs a newer
  connector" from the connector's announced canonical versions (`Welcome.formats.canonical`); the wire gains no message, field
  or error code; and the app's tests of the five cases assert the canonical path, no test keeps a `None` branch of
  `canonical_of` or `canonical_text`.

### Slice 2: Outputs

Added 2026-12-27 by the product owner; directly on the branch of slices 1b to 5, one PR at the end. Concept: "Outputs, devices,
camera (point 4)" and Frage 2sqz A (customer, 2026-12-16). Related: `specs/qg91-machine-heads` slice 4 (hooks, ADR gy9m;
its criteria 40, 42, 48 to 54 are reused, 42 is amended below). Everything marked **(Proposal)** is vetoable at the demo;
Frage 0rf4 and Frage 4bxh each carry a default that is built.

**What exists today (read in the code on 2026-12-27).** The canonical program already parses `M62` to `M65`, `M67`, `M68`
(`Instruction::Output`) and the marker (`Instruction::Addon`); both translators refuse every `Output` ("output k is not
mapped on this machine", S1-C10) and the spindle translator refuses the marker too. The laser translator writes
`G4 P0` and the marker for the one add-on `air`. The connector knows add-ons only from `connector.toml` (`[[addons]]`, at
most 2, kind `air-pump` only) and runs their hooks (`start`, `set`, `end`, 5 s, qg91 criteria 48 to 54). The config has no
output map (format 1) and no message switches anything by hand. A job whose add-on is unavailable is sent without its
markers and with a warning (qg91 criterion 42).

**One line.** A job (or a hand) names a *logical output*; the machine config says what it is on this machine: a controller
pin, or a connector hook; the air pump is one such output; one relay or light on a hook is the second.

**Decisions of the product owner (Proposal each).**
- **Targets in this slice: controller pin and connector hook.** The coolant word of the concept's list stays what it is
  (`M7`/`M8`/`M9`, `Coolant`); mapping an output to it waits for a machine that needs it (out of scope).
- **The timing class is derived from the target, not stored:** a pin switches **with the motion**, a hook **between moves**
  (the connector waits for the controller to finish, then runs the hook). The config stores the target; the class is shown
  next to it. This keeps "two classes, no more" without a field that could disagree with the target.
- **On a hook all six words mean the same:** the hook can only switch with the machine standing, so `M62` and `M64` both
  mean "on, between moves"; the word is kept in the program, and `M67`/`M68` carry a level 0 to 100 (percent, the unit
  of the hook value). A switch-kind hook (below) treats any level above 0 as 100.
- **Hook kinds:** the connector's add-on gets a second kind, `switch` (on and off only, the hook's `set` receives 0 or 100),
  beside `air-pump`. No new hook protocol: `switch` is an `air-pump` with `flow = false` that a maker names for what it is.
  At most 2 add-ons stays (two 5 s `end` calls fit the unit's 15 s stop), so the demo (air pump and relay) fills it.
- **LinuxCNC takes no output in this slice** (neither a hook, whose "wait until motion is complete" is unverified there,
  nor a pin): it stays refused as in S1-C10 with a sharper reason (S2-C7).
- **The air pump stays the one output a Curvyo job writes by itself.** A Curvyo operation that switches another output
  (an extractor while milling) is Frage 0rf4 (answered B, 2026-12-27: built in slice 2b).

**The config, format 2.**
- **S2-C1** Given the config type, then format 2 adds one optional top-level list `outputs` (at most 16 entries; outputs are
  the machine's, not a job mode's) and one variant of the laser section's air choice, `air: output { output, default_flow_pct }`
  naming an analog logical output. An entry holds: `output` (the logical number, 1 to 999, unique), `name` (1 to 24
  printable ASCII characters, shown in the app, optional), `kind` (`digital` or `analog`), `target` and, for a hook,
  `safe` (0 to 100, default 0). A target is `pin { number }` (the controller's own `P` or `E` number, 0 to 15) or
  `hook { id }` (an add-on id, `[a-z0-9-]{1,32}`). A golden JSON file for format 2 exists; a config that uses neither is
  written at format 1 and every format-1 golden keeps its bytes; a connector that reads format 1 only refuses a format-2
  config with the existing copy comparison and the words "format: 2 was written by a newer version"; the app greys the edit
  and Send of a job that needs outputs "This machine needs a newer connector" as for E6 to E8 (S1b-C36).
- **S2-C2** Given a config that breaks a rule, then `SetMachineConfig` is refused with `InvalidConfig` and the dotted path
  as C18 writes it, nothing stored: a repeated number (`outputs[1].output: 3 is also outputs[0]`); a pin number above 15;
  an id that is not `[a-z0-9-]{1,32}`; two entries on one hook ("outputs[2].target.hook: air is already driven by
  outputs[0]"); `safe` on a pin or above 100; a digital entry used as the air output or an air output that no entry holds;
  more than 16 entries. A hook id the connector has not announced is **not** refused (the add-on may be installed later);
  a job that needs it is (S2-C6).

**Translation.**
- **S2-C3** *Hook target.* Given a hook-mapped output on a GRBL-family laser or mill machine and a job that sets it with any
  of the six words, then the connector writes `G4 P0` and its marker line `(curvyo addon <id> <value>)`, value 0 for `M63`
  and `M65`, 100 for `M62` and `M64`, the level of `M67`/`M68` (0 to 100; for a switch above 0 is 100), and the marker
  never reaches the controller: the hook runs after the `ok` of the dwell and the next block is sent after the hook
  returned (qg91 criteria 48 and 49, now also for a spindle job, which refused the marker). A Q outside 0 to 100 is refused
  with its line ("Line n: Q 130 is outside 0 to 100").
- **S2-C4** *Pin target.* Given a pin-mapped output on a controller whose dialect table lists the word (grblHAL; per board
  unverified, a Not verified row), then the job's word is written with the pin's number (`M64 P3`, `M67 E1 Q50`) at the
  place the job has it, and a controller that does not list the word (GRBL 1.1 and every other dialect) refuses the block
  with its line ("Line n: output 2 is a pin and mill-grbl writes no M64", the dialect key named), no byte sent, never dropped.
- **S2-C5** *Not mapped.* Given an output number the config does not hold (or a connector that holds no config, or one
  with no `outputs`), then the block is refused as today ("Line n: output k is not mapped on this machine").
- **S2-C6** *Hook unavailable.* Given a job that changes a hook-mapped output whose add-on the connector did not announce or
  announced unusable, then Send is refused with "Line n: output 2: add-on relay is not available (Hook missing)", before
  the first byte, naming output, add-on and the cause the `Addons` list gives; a job that does not touch the output is not
  affected. For a moved machine this replaces qg91 criterion 42 (a warning and a job without markers) and is the "no
  silent fallback" rule of Frage r4q1; a machine that is not moved keeps criterion 42.
- **S2-C7** *Where the machine may not stop.* Given a hook-mapped output change and a job in which the nearest motion before it
  or the nearest motion after it is, in a spindle job, a feed, arc or drill move (a cut in progress), then the job is
  refused with its block at send and at export ("Line n: output 2 is on a hook and the machine cannot stop here");
  between rapids, at a dwell or a pause on either side of the change (not the `G4 P0` the switch writes itself) and at
  the job's start and end it is allowed; a laser job is never refused, its beam is off at the stop (restated 2026-12-27
  after the build, adrs.md C28 item 1; ADR 57jb decision 2). A pin-mapped output is never refused by this rule. Given a
  LinuxCNC connector, then every output block is refused "Line n: LinuxCNC takes no outputs yet" (S1-C10's refusal, sharper).
- **S2-C8** *The air pump through outputs.* Given a laser section with `air: output { n }` whose output is a hook (analog
  kind) or a grblHAL pin, then Curvyo's job carries the flow at each operation boundary as `M68 E<n> Q<flow>`
  (hook) or `M67 E<n> Q<flow>` (pin, as today with the laser off and `Q0` after the last operation) in place of
  `(curvyo addon air <flow>)`, canonical stays version 1, and the translated bytes equal today's: the dialect golden of the
  same machine (`G4 P0`, marker, or `M67 E<pin> Q<flow>`) is the oracle for both drives. A config with the format-1 air choice
  keeps carrying the marker, and a hand-written file with `(curvyo addon <id> <value>)` is still read, in any config; where
  the marker names an add-on that an output also drives, both run in file order.
- **S2-C9** *Export and download.* Given a job with outputs exported from the app's copy, then it writes the same lines as
  Send would stream (one writer), the export check names each hook output ("Output 2 runs on a connector hook: a
  controller that is not a Curvyo connector ignores it") as a warning, and export is never blocked by a missing connector
  (R-SYS-002); S2-C7's refusal does apply, because it is about the job, not the connector.

**The connector.**
- **S2-C10** *The safe value.* Given a hook-mapped output with `safe` v, then the connector sets it to v when a job ends
  (done, stopped, failed), when an alarm or a reset aborts the job, when the controller's link is lost, and once at its own
  start: after the hook's `end` it runs `set v` when v is above 0 (a 0 needs nothing more than `end`, which every
  hook already turns off); a test with a recording hook shows the order `end`, `start`, `set v` in each of the five cases (a `set` never follows an `end` without a `start`, ADR 57jb decision 4), and a
  hook that fails here is a log line, never a blocked job end. What a pin does on alarm is the controller's (Not verified).
- **S2-C11** *Continue and restart.* Given Continue job or Restart from line, then each hook output's last value before the
  restart point is set first (qg91 criterion 50, for all hook outputs, not only the air pump); a restart point after a
  pin word (`M62` to `M68`) is refused with the rule of Resume above, the word named: "Cannot rebuild the state before
  line n: M64" (restated 2026-12-27 **(Proposal)**: the reader knows words, not output numbers, and the generic
  refusal is the one the tests pin).
- **S2-C12** *Switching by hand (Frage 4bxh; widened 2026-12-27 by S2b-C10 to C12: pins too, and while a job is held; the text below is the hook case with the busy rule of slice 2).* Given a hook output, then a new owner-only message `SetOutput { output, value }`
  (value 0 to 100; 0 or 100 for a switch) runs the add-on's `set` (after `start`, once since its last `end`; an add-on the connector started to set its safe value
  needs none) and
  answers by pushing `Addons` to every connection that asked for it, whose entries gain an optional `value`
  (what the connector last set; left out when unknown, for example after its start). A member's message is refused
  `OwnerRequired`; an output that is a pin or is not in the config, `NotForController` or `InvalidConfig` naming
  `output`; a moment when a job runs, is held or paused, `Busy` (restated by S2b-C11: a held job no longer answers `Busy`) (never a hand switch beside a running job: the connector
  has one thing to say to the hook at a time); a hook that fails answers its cause ("exit 1", "timed out") and leaves
  `value` as it was. A job's end sets the output to its safe value also where a maker switched it on by hand. A hook's `start` and `end` stay
  paired: the connector's safe value starts the add-on, a job's gate and a hand switch send no second `start`; a config
  stored while the connector runs sets its safe values at once (restated 2026-12-27, ADR gy9m).
- **S2-C13** *The wire.* The message and the field are additive minors (ADR e7py); `Addons` carries kind `switch`; each has
  a golden file; a connector that predates them answers `UnknownType` and the app greys the switch with "Update the connector
  for outputs"; an older app never receives the new field it did not ask for; no error code is added.

**The app.**
- **S2-C14** *Machine pane, Outputs.* Given a connected machine, then its pane has the group **Outputs** (texts and layout:
  `ux-notes.md`, section "Slice 2", written by the ux-engineer before the build): one row per output with its name (the
  number when it has none), its target and its timing class ("Between moves" for a hook, "With the motion" for a pin),
  an owner can add, edit and delete a row (inline delete confirm, one `SetMachineConfig`, no History step, 0wpc B), a
  member sees the rows read-only; a hook row has an **On/Off** switch (a level field for an air pump's flow) that
  sends `SetOutput`, is greyed "A job is running" while the machine is busy, shows a hook's failure cause under the row
  and shows no notice after a success. The air pump's row is the output its Drive pick writes: the Air pump's
  Drive strip of the laser machine stays as it is (Controller (analog), Connector hook) and, on a moved machine, writes
  `air: output { n }` and the entry that goes with it.
- **S2-C15** *Moving the air pump.* Given a moved laser machine whose profile has an air pump and a config of format 1, when
  the owner edits its Drive or picks **Move** again, then the app writes format 2 with the air as an output (the number is
  the lowest unused one from 1 for a pin and a hook alike, kept once written; the pin's own number is only the target); a profile with no air
  pump or a config with nothing changed stays at format 1.

**Trying it and the proof.**
- **S2-C16** *End to end without hardware.* Given the virtual GRBL (laser), a connector started with `--hooks-dir` holding two
  fixture hooks that append their environment to a file (`air`, flow, and `relay`, switch, both in
  `docs/guides/connector-without-a-machine.md`'s new section "Hooks without hardware", written with the build), a config
  that maps output 1 to the hook `air` (the air pump) and output 2 to the hook `relay` with `safe = 0`, then: a Curvyo laser
  job with an air flow shows in the fixture's file `start`, then `set <flow>` before each operation and after the dwell's
  `ok`, then `end done`; a hand-written canonical file with `M64 P2` before an operation and `M65 P2` after it, sent
  through Send job... (slice 1b), shows `set 100` and `set 0` of the relay at those places; the virtual GRBL's log holds
  `G4 P0` and no marker, no `M64`, no `M67`; the relay's hand switch in the Machine pane shows `set 100` and `set 0`
  with no job; stopping the job in the middle leaves the relay at its safe value.
- **S2-C17** *Nothing else moves.* Given every golden and acceptance test of slices 1 and 1b and of qg91 slice 4, then each
  passes unchanged (S2-C8 is their oracle); `format_version` of the project is not touched and no project field is added.

**Out of scope for slice 2.**
- (Lifted 2026-12-27: a Curvyo operation that switches an output is slice 2b, Frage 0rf4 B.) Output rows in a page's machine copy (the config is the
  connector's; the app's copy follows by S1b-C19, as the rest).
- The coolant word as a target; more than 2 add-ons; a hook that reports its own state (the connector knows only that a
  call succeeded, `connector-hooks.md`); (lifted 2026-12-27: a pin by hand is slice 2b, Frage 4bxh C.)
- Outputs on LinuxCNC (hooks or pins), Smoothie, Duet (refused by name in slice 3, S3j-C6); pin words on dialects other than grblHAL's.
- A new hook protocol number; any hook installation by message (qg91 criterion 47 stands).
- Cameras (785t); lights as part of a frame or focus test.

**Accepted behaviour this slice changes** (also in the table "Accepted behaviour this story changes"):
qg91 criterion 42 for a moved machine (a job whose add-on is unavailable is refused, no longer sent without markers); the
laser section's air choice may be written as an output (the profile's own Drive pick is unchanged); `S1-C10`'s sentence
"output k is not mapped" now holds only for an unmapped output; `connector.toml` accepts the add-on kind `switch`.

**How the customer tries it (no hardware).** Follow `docs/guides/connector-without-a-machine.md`: start the built-in virtual
GRBL as a laser (`grbl_virtual`, laser variant), start the connector with `--state-dir` and `--hooks-dir` on the two fixture
hooks, pair the app, open the Machine pane's **Outputs** and add the two rows (air pump on `air`, relay on `relay`), press
the relay's switch and look at the fixture's file; then Send a laser job with an air flow, and Send job... with the
two-line file of the guide (`M64 P2`, a short rapid, `M65 P2`). The file shows each call at its place, the virtual GRBL
shows only the dwells. The simulator of `machine-simulations` shows the same through its GRBL, where the guide's steps are
taken from its README and not run, as the guide says of itself.

### Slice 3: Smoothie and Duet jobs

Added 2026-12-27 by the product owner; on the branch of slices 1b to 5, one PR at the end. Frage 8dpk (customer,
2026-12-13): GRBL family, then LinuxCNC, then Smoothie, then Duet; each a controller kind of its own, one machine family at a
time (CLAUDE.md §6). The criteria prefix is S3j (spec `3q0n` has an S3). Related: slice 1 (the LinuxCNC link is the pattern
for what a job on a non-GRBL controller needs), slice 2 (the output rule), `3q0n` slices 10b and 10c (settings and Stop
stay as built), ADR `xc9v`. Everything marked **(Proposal)** is vetoable at the demo; no Frage is open.

**What exists today (read in the code on 2026-12-27).** The kinds `smoothie-serial`, `smoothie-tcp` and `duet-http` are
built for settings and Stop only: `SmoothieController` (`curvyo-connector-io/src/smoothie/`, console `cat`, `config-set`,
`config-get`) and `DuetController` (`duet/`, `config.g` as a file on the connector's host; `duet/http.rs` is a stub, the
board's HTTP interface is not used) answer `stop_only` and the hub refuses every job, point and motion message
(`hub/stop_only.rs`, S10a-C9). The crate has the two dialects as export writers (`mill-smoothie`: `;` comments, `G4 S`, pause
`M600`, no `M6`, `M0`, `M2`, no coolant words, plain drills; `mill-duet`: `M453` first, `G4 P` ms, pause `M226`, no
`M7` to `M9`, plain drills), each with goldens (`cnc_smoothie_*.gcode`, `cnc_duet_*.g`: two parts, tool change, drill
peck, program lines), and `can_send` is false for both. `Family` (`canonical/translate.rs`) knows Grbl, GrblHal and LinuxCnc
only; the modal reader (`curvyo-connector-core/src/modal.rs`) has GRBL's and LinuxCNC's. **No Smoothie or Duet simulator
exists** (`curvyo/machine-simulations` has grblHAL and LinuxCNC; ADR `xc9v`: issues 58, 64, 65), and the connector's
guide names none. The machine config (slice 1b) already stores per-machine dialect and setup; no new config field is needed.

**One line.** A CNC job (canonical or dialect text) from Curvyo or Send job... runs on a Smoothieware board, then on a Duet,
through the connector, with Start, Pause, Resume, Stop and Continue job; the rest of the motion messages stay refused.

**Decisions of the product owner (Proposal each).**
- **Order and size.** Smoothie first (S3j-C1 to C9), then Duet (S3j-C10 to C13), each with its own virtual controller; one
  family at a time inside the one PR (two commit series). Spindle jobs only: a laser job on either answers `ModeMismatch`
  ("Smoothieware takes spindle jobs only for now", "Duet takes spindle jobs only for now"); Smoothie as a laser is slice 4.
- **How the job reaches the controller (the architect confirms in the ADR against the firmware documentation).** *Smoothie:*
  the connector streams the dialect text line by line on the existing link (serial or telnet) and waits for `ok` of each,
  as for GRBL; Stop is Smoothie's own abort. *Duet:* the connector uploads the text as a file to the Duet's `gcodes`
  folder and runs it with `M32`, over the Duet's HTTP interface of RepRapFirmware 3 in standalone mode (`rr_connect`,
  `rr_upload`, `rr_gcode`, `rr_model`), because `duet-http` already means that link and a Duet takes jobs from files; Pause
  `M25`, Resume `M24`, Stop `M0`. SBC mode and USB-serial streaming are out of scope. Every firmware word here is
  **unverified against real firmware**: the ADR cites the Smoothieware documentation (`smoothieware.org`: supported G-codes,
  console commands `play`, `abort`, `suspend`, `resume`, `progress`, `M119`) and the RepRapFirmware G-code dictionary and
  object-model documentation (`docs.duet3d.com`) and lists each line it takes from them.
- **Outputs refuse by name, never drop.** Neither controller takes an output in this slice: every block of `M62` to `M68`
  and the add-on marker is refused with its line ("Line n: Smoothieware takes no outputs yet", "Line n: Duet takes no
  outputs yet"), at send and at export of a moved machine, as S2-C7 does for LinuxCNC. Reasons: a Duet runs a file and the
  connector cannot stop it between two blocks for a hook; on Smoothie `ok` means the line was queued, not that the motion
  finished, so a hook's "between moves" is unverified (S2-C3); the dialects' `pin_outputs` stays false (S2-C4 would refuse a
  pin word anyway).
- **Tool change = the dialect's own pause, no guide.** A job with a second tool carries the dialect's pause word (`M600`
  on Smoothie, `M226` on Duet) where today's export writes it. The job shows Paused at that line and **Resume** continues
  (Smoothie: the connector does not send `M600` and holds the stream there, as for GRBL's `M0`; Duet: the controller pauses
  itself and Resume sends `M24`). The change guide's rows (`ConfirmChangeRow`, `RetryChange`, `SubmitChangePlan`), probing
  and points stay `NotForController` ("Not for Smoothieware yet", "Not for Duet yet"); the guide row reads "Controller does
  this" as for LinuxCNC (`ux-notes.md` to say).
- **Continue job** is built for both (it is what the modal reader is for; S1-C34 and `specs/x0k2` criterion 7 are the
  pattern). Smoothie reports no homed flag, so it takes the retract the way a GRBL that cannot home does (the highest work Z
  a `G0` reached, `modal.rs`); the Duet reports `move.axes[].homed`, so an unhomed Duet answers `WrongState` "Duet is not
  homed" (as LinuxCNC's "LinuxCNC is not homed"). Home, Jog, JogBy, JogKeep, JogStop, MovePath, GoToPoint, SetZero,
  ReadPoints, SetPoint, FireTest, Probe, Unlock and `RestartFromLine` stay `NotForController`.
- **The virtual controllers are test doubles in the virtual GRBL's style:** `virtual_smoothie` and `virtual_duet`, each a
  pure state machine in `curvyo-connector-core` (no I/O, builds for wasm32) with an example program in
  `curvyo-connector-io/examples` that serves it (`smoothie_virtual` on a pseudo-terminal and on a TCP port, `duet_virtual` on
  a TCP port speaking the HTTP calls above). They speak the documented protocol, run the job's moves with times and answer
  `M119`, the config console and the object model enough for settings, status and jobs; they are not firmware, and each
  criterion that rests on one says so in the PR.

**The Smoothie link.**
- **S3j-C1** *Double.* Given a Smoothie controller (kind `smoothie-serial` or `smoothie-tcp`), then `SubmitJob`, `JobChunk`,
  `SubmitJobMap`, `Start`, `Pause`, `Resume`, `Stop` and `ContinueJob` are accepted under today's roles (S1-C27's wording:
  owner-only `ContinueJob`, Start and Resume of a member wait for an owner); every message of the list at the end of
  "One line" answers `NotForController` ("Not for Smoothieware yet") with no byte sent; Settings read and write behave as before
  (`3q0n` S10b); a job is refused while a settings write runs and the reverse (`Busy`).
- **S3j-C2** *Double.* Given a canonical spindle job, then the connector translates it with the kind's default key
  `mill-smoothie` (`default_key` and `Family` know Smoothie; `ControllerInfo.dialect_keys` lists `mill-smoothie` and nothing
  else), and the lines streamed equal the golden bytes of the same program (`cnc_smoothie_two_parts.gcode`,
  `_tool_change`, `_drill_peck`, `_program_lines`) for every fixture, line by line, except the lines S1-C1's list names. A
  dialect-text job (`SubmitJob` with dialect `gcode`) is streamed unchanged. A laser job answers `ModeMismatch` with the
  words above.
- **S3j-C3** *Double.* Given a job and Start, then the connector sends one line at a time and the next only after `ok` of the previous one (ADR C29 decision 10: no receive-buffer size is documented, so none is assumed; the planner holds up to 32 moves). An `error:` reply stops the stream and ends the job *interrupted* (Continue possible) with the controller's text and the line number. `!!` (halt) ends it *interrupted* with `ControllerReset` and Continue is refused with the position words (ADR C29 decision 1: a halt loses the position). A job is never Done on a reply alone; it ends Done only when the last `ok` came and the controller then reports Idle on `?`, never on the last `ok` alone.
- **S3j-C4** *Double.* Given a running job, then Pause holds the stream (Smoothieware V1 has no feed hold, ADR C29 decision 1) and the job shows Paused once the board reports `Idle` after its queue; Resume continues from the paused line (the line count never goes back). Stop of a Paused job sends `M5` and no halt, so the position is kept; Stop while the board moves sends Ctrl-X and then `M999`, which lose the position, so `ControllerReset` follows and Continue is refused with the position words. A Stop of a held job that never started discards it: on Smoothie it sends `abort` (decision 3, `Controller::abort_held`), on the Duet nothing (S3j-C12), as S1-C32 for LinuxCNC (`3q0n` S10a-C9 stays).
- **S3j-C5** *Double.* Given a job with a second tool, then the stream holds at the line of `M600` without sending it, the
  status says "Paused at line n: Tool change" (`ux-notes.md` words), Resume continues after it, and no guide row is
  offered. A job whose machine config asks for the guide's probing or plate (S7 scenarios that need `ConfirmChangeRow`) is
  refused at its first tool change with the scenario's label as the Set up tab shows it, never a letter ("Line n: the Touch plate change is not for Smoothieware yet"; "the Tool length sensor change", "the Plate on the workpiece change"; "... for Duet yet"; fix round 2, `ux-notes.md` 8.5 and 8.9), never run without it.
- **S3j-C6** *Double.* Given a block `M62` to `M68` or an add-on marker in a job, then the job is refused with its line
  ("Line n: Smoothieware takes no outputs yet"), no byte sent; a job without such a block is not affected; a hand-written
  canonical file with one is refused the same at Send job... and at export (S2-C9's check names it).
- **S3j-C7** *Double.* Given each fixture `cnc_smoothie_two_parts.gcode`, `_tool_change.gcode`, `_drill_peck.gcode` and
  `_program_lines.gcode`, then the Smoothie modal reader's state before a stated line equals a hand-written expectation table
  next to the test (units, distance mode, plane, work system, spindle and direction, feed, the position as far as the
  text gives it, the dwell word `G4 S`), including a line inside a drill series (plain drills: each hole is moves, so the
  state is the moves') and the line after the pause; the reader's own unit test lives in `curvyo-connector-core/src/modal/`
  (S1-C33's way). A word the reader does not know makes the state unrebuildable and the restart refuses with its word ("Cannot
  rebuild the state before line n: G92").
- **S3j-C8** *Double.* Given a Smoothie job stopped at a line and an owner, when Continue job is confirmed, then the
  connector streams the entry sequence of `specs/x0k2` criterion 7 in the Smoothie dialect (retract to the highest work Z
  reached, travel above the entry, spindle on with its `G4 S` dwell, descend at feed, the job from the entry), checked line
  by line on the recording double, and refuses by word where the state cannot be rebuilt (S3j-C7); a restart point after
  an output word cannot occur (S3j-C6).
- **S3j-C9** *Virtual Smoothie.* Given the example `smoothie_virtual` (serial pseudo-terminal and TCP) and a connector pointed
  at it with `kind = "smoothie-serial"` or `"smoothie-tcp"`, then the two-part fixture job runs to Done, Pause, Resume and
  Stop work, the tool-change fixture holds at its pause and continues on Resume, an `error` the double raises at a chosen line
  (`--error-at-line n`) ends the job interrupted with that line, and a settings Read and Write (`3q0n` S10b) still pass
  against the same double. The test of the double itself checks that the moves it ran equal the job's moves in order.

**The Duet link.**
- **S3j-C10** *Double.* Given a Duet controller (kind `duet-http`), then the messages of S3j-C1 are accepted and the others
  answer `NotForController` ("Not for Duet yet"); a connector with no `config.g` path configured still takes jobs (a job
  needs the HTTP link, not the settings file; the Settings group says as today that no file is set).
- **S3j-C11** *Double.* Given a canonical or dialect-text spindle job, then the connector translates with `mill-duet`
  (`dialect_keys` lists it alone), uploads the text once as one of two fixed files, `0:/gcodes/curvyo-job.g` for a job and `0:/gcodes/curvyo-continue.g` for a Continue job (ADR C29 decision 4: an operator's file is never overwritten; the name of the job is not used), reads the file back (`rr_download`) and compares it with what was sent, and only then runs it
  with `M32`; a mismatch or a refused upload is "Not started: <cause>" with nothing run. The bytes of the file equal the
  goldens `cnc_duet_*.g` (S3j-C2's rule). A laser job answers `ModeMismatch`.
- **S3j-C12** *Double.* Given a running Duet job, then the status follows `state.status` of the object model: Running while
  `processing`, Paused while `paused` or `pausing`, Done only when the status returned to `idle` after `processing`, `job.lastFileName` is the uploaded file,
  neither `lastFileAborted` nor `lastFileCancelled` is set and no `Error:` reply came since `M32` (ADR fmbs decision 5; `job.filePosition` is the reader's byte, not an executed line);
  a lost link, a timeout, an unknown status or a `cancelling` ends the job *interrupted*, never Done (S1-C32's rule for LinuxCNC). Pause sends `M25`, Resume `M24`,
  Stop sends `M25` and then `M0` once the board is `paused` (decision 6); an `Error:` reply while processing runs that Stop and ends the job *interrupted*. A Stop of a held job that never started discards it without any byte to the board. A tool change (`M226` in the file) shows
  Paused at that line and Resume continues (S3j-C5's words); the guide rows and probing are refused as in S3j-C5 ("Line n: the Touch plate change is not for Duet yet").
- **S3j-C13** *Double.* Given an output block or marker, then the job is refused as in S3j-C6 with "Duet takes no outputs
  yet", before the upload; given the Duet's modal reader and the four `cnc_duet_*.g` fixtures, then its state before a stated
  line equals the hand table (S3j-C7's list with `G4 P` in milliseconds and the `M453` start-up line), and Continue job
  writes its entry sequence as an entry file uploaded and run by the same steps as the job, progress mapped back by the
  entry's offset (S1-C34's way); it needs the axes homed (`move.axes[].homed` read through `rr_model`) and answers
  `WrongState` "Duet is not homed" otherwise; the retract is 2 mm below the top of the Z travel the board reports (`move.axes[].max` of
  `rr_model`, ADR fmbs decision 7; `config.g`'s `M208` is not read), else the change plan's safe Z, else the row says "Retract height unknown" and writes no entry (as S1-C34).

**The app and the proof.**
- **S3j-C14** Given a CNC page whose machine has the controller kind Smoothie or Duet and is connected, then Send to machine is
  enabled and the job sent is the dialect text of `mill-smoothie` or `mill-duet` equal to Export job file for the same page
  (S1-C29's rule); `can_send` is true for these two dialects and false for the other export-only ones (`3q0n` S10b and S10c,
  changed by this slice); Send is greyed with the causes of S1-C29 and vd22 ("This connector's controller does not take this
  dialect", a laser job "Smoothieware takes spindle jobs only for now"), with Jog, Home, Frame, Unlock, New tool and the
  guide greyed "Not for Smoothieware yet" or "Not for Duet yet" (the words of LinuxCNC's, `ux-notes.md`).
- **S3j-C15** *End to end without hardware.* Given `docs/guides/connector-without-a-machine.md`, whose new section "Smoothie and
  Duet without hardware" is written with the build and names the commands, then: start `smoothie_virtual`, start the
  connector against it, pair the app, open a CNC page whose machine is `mill-smoothie`, press Send and Start: the job runs to
  Done on the double and its log of moves shows the page's moves; add a second tool and see Paused at the change and Resume;
  press Stop in the middle and Continue job. Then the same with `duet_virtual` and `mill-duet`. The guide says that both
  doubles are written from the firmware documentation, not from firmware, and that the simulators of
  `curvyo/machine-simulations` have neither (a spike there is the next step, not this slice).
- **S3j-C16** *Nothing else moves.* Given every golden and acceptance test of slices 1, 1b and 2, then each passes with its assertions unchanged (the GRBL and LinuxCNC links, the export writers and every `.gcode` and `.g` fixture keep their bytes). Two test rigs changed, no assertion: `curvyo-cnc-core/tests/acceptance_bkdk_s1_step6_tester.rs` (the INI the rig writes) and `curvyo-cnc-core/tests/support/round_trip.rs` (its filter for the S3j-C5 refusal, whose words are the Set up label since fix round 2). `format_version`
  of the project is not touched and no project field is added; the connector's `connector.toml` format stays 11 (`CONFIG_FORMAT`; the two controller kinds need 9, which they already did; no new key);
  the wire gains no message and no field (an older app sees `NotForController`; `mill-smoothie` and `mill-duet` are new values in the existing `dialect_keys` list, and `Status.wait` gains the value `"draining"`, `Wait::Draining`, golden `status_running_draining.json`: an older app decodes it as an unknown wait and shows "Pause after homing" while a Smoothie or Duet job's pending Pause drains); no dependency is added (a minimal HTTP/1.1 client over `std`, as ADR `xc9v` set, stays under ~500 lines or is
  justified in the PR).

**Out of scope for slice 3.**
- Outputs on either controller (refused by name above; a later slice, with a simulator that shows the motion's end); the
  `M6` guide, probing, plate measuring, points, Home, Jog, Frame and Fire test on both; a laser job on Smoothie or Duet
  (slice 4 for Smoothie's laser dialect); Duet in SBC mode and Duet over USB serial; a real board or a vendor simulator;
  settings changes (`3q0n` S10b and S10c stand); firmware update; a machine key in the messages.
- Pin words (`M64 P`, `M67 E`) on these dialects (`Words.pin_outputs` stays false).

**Accepted behaviour this slice changes** (also in the table "Accepted behaviour this story changes"): `3q0n` S10a-C9
and `S10b-C7`, `S10c-C8` ("no motion is sent", "Stop is the only motion message it takes") now allow the job messages of
S3j-C1 and S3j-C10 for spindle jobs on Smoothie and Duet; `3q0n` S10a-C1's `can_send` false for `mill-smoothie` and
`mill-duet` becomes true (S3j-C14), and with it their body line "Tool change scenarios · Manual only, no live link" reads "Tool change · Manual" **(Proposal)**; slice 2's "Outputs on ... Smoothie, Duet (slice 3)" is answered: refused by name. No access rule
changes.

**How the customer tries it (no hardware).** Follow the new section of `docs/guides/connector-without-a-machine.md`: start
`smoothie_virtual` (it prints its pseudo-terminal path and a TCP port), start the connector with `--serial <path>` or a
`connector.toml` with `kind = "smoothie-serial"`, pair the app, pick a CNC page with the Smoothie output format, press Send,
Start, Pause, Resume, Stop and Continue job, and read the double's log of moves next to the page. Then start `duet_virtual`,
set `kind = "duet-http"` with its host and port, and repeat with a Duet page. Both doubles are written from the firmware's
documentation and are not the firmware: whether a real board agrees is what the customer's own board shows later.

### Slice 4: Further G-code laser dialects

Added 2026-12-27 by the product owner; on the branch of slices 1b to 5, one PR at the end. The concept's "when a laser of that
kind is scheduled" is met by the customer's order of 2026-12-27 (all slices now). Related: slice 1b (the config's `laser`
section and S1b-C21 `$30`), slice 2 (outputs, the air drive), slice 3 (the Smoothie link and its double; its S3j-C2 answers a
laser job `ModeMismatch` until this slice), `cac8` (controller keys, S1b-C24), `1n95` (RayForge's "template per command" idea
for new G-code lasers; the templates are our own text), ADR g7d3 (a dialect is a table). The criteria prefix is S4. Everything
marked **(Proposal)** is vetoable at the demo; no Frage is open (the built defaults are below).

**What exists today (read in the code on 2026-12-27).** `machine_formats_core::laser::Dialect` has two values, `Grbl` and
`GrblHal` (keys `laser-grbl`, `laser-grblhal`), and **no table**: `laser::write` is one GRBL-spelled writer
(`laser/grbl.rs`, 468 lines) with GRBL's words written into the code (`$H`, `G21`, `G90/G91`, `G17`, `M5`, `M3 S0` or `M4 S0`,
`M8`/`M9`, `S` as an integer of `$30`, `G0`/`G1` with `F` and `S`); the two dialects differ only in `pin_outputs` and the air
drive (`air_of` in `canonical/translate.rs`). The CNC side has the table the slice copies in spirit (`gcode/dialects/*.rs`, 12
files, `Rules`). `Family` knows no laser on LinuxCNC, Smoothie or Duet (`default_key` is `None`; `family::row(..).laser` is
false; `dialect_keys` lists no `laser-*` key for them). The laser profile's `OutputFormat` is a closed pair (`Grbl`, `GrblHal`)
stored as a record value and, for grblHAL, the project feature `laser.grblhal` (readonly). The machine database knows no
laser with controller `fluidnc`, `marlin` or `smoothieware`; `cac8` lists those keys as "not supported yet" and tests that they
are "never silently GRBL". The virtual Smoothieware double (slice 3) runs moves only; it models no spindle or laser words. The
connector's guide has no laser section for them.

**One line.** A laser job exports in three more G-code dialects, `laser-smoothie`, `laser-fluidnc` and `laser-marlin`, each a
table in the formats crate that the one laser writer reads; a laser machine can be set to any of them; a FluidNC laser runs
over the existing GRBL link and a Smoothie laser over the slice 3 link; a Marlin laser exports only.

**Decisions of the product owner (Proposal each).**
- **Tables, not three writers.** `laser::write` becomes a reader of a table per dialect (RayForge's template per command, as our
  own table: one column per word or rule, the CNC `Rules` pattern). `laser-grbl` and `laser-grblhal` become rows of the same
  table and **keep their bytes**: every existing laser golden passes unchanged (S4-C1). A new column is added only when one of
  the five dialects needs it (CLAUDE.md §5: no speculative options). The columns the ADR must settle from the documentation:
  the home line (`$H`, `G28`, none), the way laser power is switched on and off (`M3`/`M4`/`M5` as in GRBL, or Marlin's inline
  `M3 I` ... `M5 I`), which of constant and dynamic power the firmware has, the scale of `S` (an integer up to the controller's
  maximum, a fraction of 1, or a fixed integer), the air assist words (`M8`/`M9` or none), the comment style, and the lines of
  start and end. Which firmware does what is **the architect's to cite** in the ADR from the vendors' documentation
  (`smoothieware.org` laser module and supported G-codes; the FluidNC wiki's G-code, laser and `$` pages; the Marlin laser/spindle
  documentation, `M3`, `M4`, `M5`, `M3 I`); every word is marked **unverified against real firmware**, and each is listed in
  `docs/technical-debt.md` as slice 3 did.
- **Nothing a dialect cannot say is dropped; it is refused by name.** A job needs a word the dialect's table lacks, then the job
  is refused with the line of the first block and the dialect's name, at export and at send, as S2-C7 and S3j-C6 do: an output
  or add-on marker ("Line n: Smoothieware takes no outputs yet", the same words for FluidNC and Marlin), air assist where the
  table has no air words ("Line n: Marlin has no air assist word yet"), and a power mode the firmware lacks ("Line n: ... has no
  constant power mode"). The three dialects' `pin_outputs` is false (no `M62` to `M68`, no `M67`), so S2-C4 refuses a pin word
  there; FluidNC does document `M62` to `M68`, and writing them is a later slice **(Proposal)**. The air pump's analog drive
  and marker are refused on all three; a laser with such an air choice picks no one of them without the refusal showing in the
  pick (ux-notes to say).
- **`S` scale and the controller maximum, no guess.** FluidNC scales like GRBL: `$30`-style maximum reported by the controller
  at send, the profile's Max power at export, and "The controller reports no S maximum" when it reports none (S1b-C21 stands;
  whether FluidNC answers `$30` is unverified and listed). Smoothieware's `S` is a fraction of the laser's full power and Marlin's a
  fixed integer of its power unit; both ignore `$30` and the profile's Max power (the pick greys that field with "Set by the
  dialect", ux-notes to say) and the table states the assumed maximum (Smoothie `laser_module_maximum_s_value` 1.0, Marlin
  `SPEED_POWER_MAX` 255); a board configured otherwise burns at another power, which is a debt entry, never a silent rescale.
- **Links.** *FluidNC speaks the GRBL protocol*: no new controller kind; it is a GRBL-family kind (`grbl-serial`, `grbl-tcp`)
  whose machine config names `laser-fluidnc`, and `dialect_keys` of the GRBL family lists it. *Smoothieware* takes laser jobs
  on the slice 3 link: `family::row(Smoothie).laser` becomes true for the laser key only, `dialect_keys` lists `laser-smoothie`
  next to `mill-smoothie`, and S3j-C2's `ModeMismatch` for a laser job is answered by this slice (an unknown laser key still
  refuses). The rest of slice 3's link rules apply to a laser job unchanged (one line at a time, Pause, Stop, Done only on
  Idle, no outputs, tool change n/a). *Marlin* has no controller kind and none is added: its dialect is export only, `can_send`
  false, Send greyed with "This connector's controller does not take this dialect".
- **Selectable.** The laser profile's Output format pick lists the three beside GRBL and grblHAL (record value and project
  feature: the architect decides the record version step and the feature's name and level, `docs/guides/format-features.md`;
  the level is Readonly or stricter, so an older build never writes another dialect's file as GRBL, no `format_version` bump,
  ADR dqvc); the machine database gets `default_key(Kind::Laser, "fluidnc" | "smoothieware" | "marlin")` = the three keys
  (S1b-C24 extended; `cac8`'s "not supported yet" for those three keys on a laser ends), every other key stays unmapped, and an
  unknown key is still refused, never GRBL. The tables for the CNC mill dialects are not touched.
- **Smoothie double.** `virtual_smoothie` learns the laser words of the table (`M3`, `M5`, `S` as a fraction on `G1`) and logs
  `burn to X Y at S`; this is a test double written from the documentation, not firmware (as S3j-C9). **FluidNC runs on the
  virtual GRBL** (it has no FluidNC double: the virtual GRBL speaks the protocol FluidNC speaks and reports `$30`; it is not
  FluidNC, and the guide says so). Marlin has no double.

**The tables.**
- **S4-C1** *Double.* Given every existing laser golden (`laser-grbl`, `laser-grblhal`, with and without air, header and footer
  lines, raster, reference marks, a homing job, constant power) and the canonical laser tests of slices 1 to 3, then each passes
  with its assertions unchanged and the bytes equal; the laser writer holds no dialect word outside the table (a guard test in
  the crate lists the words found outside it, as `extension_points_guard` does for the CNC dialects).
- **S4-C2** *Double.* Given one laser program (two operations: a cut with air and a raster; the program of the existing
  `laser-grbl` golden), when it is translated with `laser-smoothie`, `laser-fluidnc` and `laser-marlin`, then each gives a golden
  file of its own (`tests/fixtures/laser_<dialect>_*.gcode`) that the architect's table reproduces exactly, and each golden's
  comment header names the dialect; the golden of an operation with air on a dialect without air words is a refusal fixture
  instead (S4-C5), never the same bytes without the air.
- **S4-C3** *Double.* Given `laser-fluidnc`, then its golden differs from `laser-grbl`'s only where the architect's ADR cites a
  documented difference (the ADR lists each row and its source; a row with no citation is `GRBL's` and equal), and the
  comparison test says which lines differ. Given `laser-smoothie`, then `S` is a fraction (`S0.500` for 50 percent) with the
  table's decimals and no `M4`; given `laser-marlin`, then `S` is an integer 0 to 255 and the power is switched by the table's
  inline words. (The exact spellings are the ADR's, each marked unverified; the criterion is that the golden and the table agree and that these three facts hold.)
- **S4-C4** *Double.* Given a laser job that homes first (E8) on each dialect, then the first line is the table's home word
  (or, for a table with none, the job is refused "Line n: ... cannot home from a job yet", never silently without homing), and a
  header or footer line typed by the owner is written as typed after the dialect's start-up lines, `{s_max}` filled with the
  scale the dialect's table states (S1b-C9's rule, per dialect). Order (restated 2026-12-27 to the built, pinned by a round-1 test):
  the owner's header comment first, then the home word.
- **S4-C5** *Double.* Given a laser job with an output block, an add-on marker, an analog air pump or air assist on a dialect
  whose table has no such word, then the translation (export from the app's copy and translate at the connector) is refused
  with the line, the word and the dialect's name in the words above, no byte is written and none is sent; the same job on
  `laser-grblhal` is unchanged; a job without the block is unaffected. A dialect-text job (`SubmitJob` dialect `gcode`) is
  streamed as given on all three (no translation), so its words are the sender's.
- **S4-C6** *Double.* Given a table that lacks a power mode the job asks for, then the job is refused by name (S4-C5's way), and
  the pick's cause line says which mode ("Smoothieware has no constant power mode", words from the ADR); no mode is substituted.
- **S4-C7** *Double.* Given a key `laser-xyz` the crate does not know, `laser-` with a CNC job, or `mill-smoothie` with a laser
  job, then the answers of S1-C10 stand (`UnknownDialect`, `DialectMode`), never another dialect's text; `Dialect::ALL` and the
  stored spellings have one place each and the existing `laser.grblhal` project feature and record keep reading as before.

**Pick, config, database.**
- **S4-C8** *Double.* Given a laser profile, then the Output format pick lists GRBL, grblHAL, Smoothieware, FluidNC and Marlin;
  a profile set to one of the three round-trips through the library record and through a project file; an older reading (the
  new feature removed) opens the file view-only or refuses by the feature's level and never exports it as GRBL (the feature's
  golden `tests/fixtures/<area>_<thing>_v1.curvyo` and its older-reading test, `format-features.md` steps 2 to 4);
  `format_version` of the project is unchanged.
- **S4-C9** *Double.* Given a machine config (slice 1b) whose laser section names one of the three keys, then Set accepts it
  at a connector whose controller family lists the key (FluidNC on a GRBL kind, Smoothie on a Smoothie kind) and refuses it
  with "laser.dialect: laser-marlin is not for a GRBL controller" (the words of the controller's kind, at `Set` and at every job; restated 2026-12-27 to the built) at any other (Marlin on every controller: none lists it), at `Set` and at
  every job (S1b-C4's re-check); the machine database's `default_key` gives the three keys for laser entries of controller
  `fluidnc`, `smoothieware` and `marlin` and `None` for any other, and the `cac8` test that "fluidnc", "marlin", "smoothieware" are
  never silently GRBL keeps its meaning: they are never GRBL, and are now their own keys.
- **S4-C10** *Double.* Given the machine pane of a laser whose dialect is one of the three, then Send is enabled exactly for
  `laser-fluidnc` on a GRBL connector and `laser-smoothie` on a Smoothie connector, the pick for `laser-marlin` shows no caption
  but the row's "Untested on hardware" and offers no Send and no Connection group, which is how the CNC export-only dialects read
  (restated 2026-12-27 to the built, ux-notes 9.2), Frame, Jog and Home follow the controller's row (greyed "Not for Smoothieware yet"
  there, as slice 3), and no new hint or success text is added.

**Links and the simulators.**
- **S4-C11** *Double.* Given a Smoothie connector and a canonical laser job, then it is translated with `laser-smoothie`, the
  lines streamed equal the golden of S4-C2 line by line, and the stream follows S3j-C3 and S3j-C4 (one line, the next after `ok`;
  Pause holds; Done only on Idle); a laser job on `mill-smoothie` or a spindle job on `laser-smoothie` refuses by the mode rule
  (S4-C7); the S3j-C2 sentence "A laser job answers `ModeMismatch`" now reads "... for a controller whose kind takes no laser
  key", which is LinuxCNC and the Duet only.
- **S4-C12** *Virtual Smoothie.* Given the example `smoothie_virtual` (serial pseudo-terminal and TCP) and a laser job, then the
  job runs to Done, the double's log shows the burn moves with their power as a fraction, an `error` at a chosen line ends the job
  interrupted with that line (as S3j-C9), Stop of a burning job writes `M5` (or the table's off word) before anything else, and
  the double's own test checks that the burns it ran equal the job's burns in order. Continue job on a laser job on this link is
  `NotForController` ("Not for laser jobs yet") **(Proposal)**: a laser restart entry is a separate matter (`x0k2`), and the
  existing S3j-C8 entry writes a spindle's lines.
- **S4-C13** *Virtual GRBL.* Given a FluidNC laser machine, a GRBL connector pointed at the built-in virtual GRBL and a
  canonical laser job, then the lines it receives equal the `laser-fluidnc` golden with the virtual GRBL's `$30` as the scale, the
  job runs to Done with the virtual GRBL's laser model, and the same job with a controller that reports no `$30` is refused
  "The controller reports no S maximum" (S1b-C21); the guide says the virtual GRBL is not FluidNC. (Test coverage, 2026-12-27: the virtual GRBL always holds `$30`, so the
  "reports no `$30`" half is covered at the connector core only, `s4_c13_a_fluidnc_machine_whose_controller_reports_no_s_maximum_is_refused`.)
- **S4-C14** *End to end without hardware.* Given `docs/guides/connector-without-a-machine.md` with a new section "Laser
  dialects without hardware (bkdk slice 4)", whose commands are written with the build, then: Export job file for a laser page
  of each of the three dialects gives its file (the three golden files are the expected bytes); a FluidNC laser page sent to the
  built-in virtual GRBL runs to Done; a Smoothieware laser page sent to `smoothie_virtual` runs to Done with its log of burns; a
  Marlin laser page offers Export only. The guide says all three tables are written from documentation, not firmware, and
  that neither double is the firmware.
- **S4-C15** *Nothing else moves.* Given every golden and acceptance test of slices 1, 1b, 2 and 3, then each passes with its
  assertions unchanged, except the tests that name the sentence S3j-C2 and the `cac8` "not supported yet" list for the three laser
  keys (their words are changed, listed in the PR); no CNC dialect byte changes; the wire gains no message and no field
  (`laser-smoothie`, `laser-fluidnc`, `laser-marlin` are new values in the existing `dialect_keys` list; an older connector
  refuses them by S1b-C23's words; an older app greys Export "This machine needs a newer Curvyo"); `connector.toml` format stays
  11 and the machine config's `format` stays 2 (a laser section names its key, the field exists); no dependency is added;
  `format_version` of the project is not touched. The save dialog's file type line of GRBL and grblHAL does not change either: only the three dialects of record 17 read ", untested on
  hardware" (fix round 2, 2026-12-27). Coverage note (tester, 2026-12-27): the wire and config half of this criterion is covered by `curvyo-connector-core` `bkdk_s4_fix2_wire_additive`; the guide's literal commands (S4-C14) are not run by a test.

**Out of scope for slice 4.**
- `M62` to `M68` and `M67` on FluidNC, any output, air pump drive or add-on on the three dialects (refused by name above);
  a Marlin, OctoPrint or ESP3D link (no controller kind; Marlin exports only); a FluidNC double or a vendor simulator; a
  FluidNC or Smoothie laser restart entry (Continue job); Smoothie's or FluidNC's own web or settings protocol for lasers; a
  universal laser abstraction beyond the one table; plotters and the other families (slice 5); reading a Smoothie or Marlin power
  maximum from the board; Ruida, Epilog, xTool and other non-G-code lasers (`1n95` H to J); camera and framing words per
  dialect beyond what the GRBL writer's frame lines already are (the table carries them only if the ADR finds them needed).

**Accepted behaviour this slice changes** (also in the table "Accepted behaviour this story changes"): `cac8`'s list of
laser controller keys "not supported yet" (`fluidnc`, `marlin`) and the table of `Controller keys` that has `smoothieware` for CNC
only now give a laser machine its own key (S4-C9); slice 3's S3j-C2 "A laser job answers `ModeMismatch` ('Smoothieware takes
spindle jobs only for now')" no longer holds for Smoothie with the `laser-smoothie` key (S4-C11), and `family::row(Smoothie).laser`
(a column that was false) is now per key; the laser profile's Output format pick has three more values (S4-C8); S3j-C14's Send
rule "a laser job 'Smoothieware takes spindle jobs only for now'" now holds for the Duet and LinuxCNC only. No access rule
changes and no existing byte changes.

**How the customer tries it (no hardware).** Follow the new section of `docs/guides/connector-without-a-machine.md`: with a laser
page and the Output format set to each of Smoothieware, FluidNC and Marlin, press Export job file and read the three files
(or the refusal by name when the page holds air assist and the dialect has none); start the built-in virtual GRBL, connect a
GRBL connector, set the machine's laser dialect to FluidNC and send the page; start `smoothie_virtual` (as in slice 3's
section), connect a Smoothie connector, set the laser dialect to Smoothieware, send the page, Start, Pause, Resume and Stop,
and read the double's log of burns next to the page. Whether a real FluidNC, Smoothieware or Marlin board agrees is what the
customer's own board shows later; every word is listed as unverified.

### Slice 5: The other families' writers

Added 2026-12-27 by the product owner; on the branch of slices 1b to 5, one PR at the end. The concept says a family moves
"when a machine of it is scheduled" (point 3); the customer's order of 2026-12-27 (all slices now) and the concept answer of
2026-12-16 (Frage ete8 A: all families' writers move, the generators stay; after this slice the crate is cut to
`curvyo/machine-formats`, MIT OR Apache-2.0) schedule the families that have code. Related: `0159-cutting-plotter` (the
writers, their goldens and the plotter send path), `0160-embroidery` (the seven file writers), `1n95` (slice E takes jobs by
format name; slices H to J are the Ruida, Epilog and xTool writers), ADR g155 (the crate), ADR g7d3. The criteria prefix is S5.
Everything marked **(Proposal)** is vetoable at the demo; no Frage is open.

**What exists today (read in the code on 2026-12-27).**
- *Plotters.* `curvyo-cutter-core` holds five writers on one job type, `CutterJob` (`job.rs`: operations with kind, settings,
  path options, material text and path pieces in um): `write_hpgl` (125 lines), `write_gpgl` (94), `write_cutcutgo` (76),
  `write_dxf` (192, ScanNCut) and `write_svg` (223, Design Space). HPGL, GPGL and CutcutGo are sent: `plotter_send_job` hands the
  same text to the connector as dialect `hpgl`, `gpgl` or `gcode`; the wire has no plotter job format. The writers read the
  machine's values from `CutterValues` (origin, force range, GP-GL step and speed levels, carriages, CutcutGo Z values and Left
  margin). `gcode_text.rs` is "a copy of `curvyo-cnc-core`'s text rule by design" (ADR 0097 decision 2), which has no reason left
  once both live in one crate. Goldens: `curvyo-cutter-core/tests/fixtures` (7 `.plt`, 6 `.gpgl`, 2 `.nc`, 2 `.dxf`, 6 `.svg`).
  The CutcutGo goldens also pass the connector's line check and run on the virtual GRBL, which needs `curvyo-connector-core` (a
  dev-dependency of the cutter crate); the formats crate may not depend on it.
- *Links.* HPGL has the `hpgl-serial` controller and a fake cutter (`curvyo-connector-io` example `hpgl_fake`, tests
  `hpgl_pty_0159`, `hpgl_stream_budget`). GPGL has the `gpgl-serial` controller and **no fake cutter**. CutcutGo runs on the GRBL
  link and so on the built-in virtual GRBL. Neither a Ruida, Epilog nor xTool controller exists.
- *Embroidery.* `curvyo-embroidery-core/src/formats/` holds seven formats (DST, EXP, JEF, PES, VP3, XXX, U01) as one table
  (`FileFormat`: key, labels, `write`, `read`); a writer takes `WriteInput` (label, stitch list, thread per colour block, colour
  block names) and returns bytes or `DstError`. The writers are about 1,100 of the folder's 2,468 lines (the rest are readers and
  the PES thumbnail). There is no machine link: the files are carried to the machine on a stick or card.

**One line.** The plotter writers (HPGL, GPGL, CutcutGo, and with them DXF and Design Space SVG) move into
`machine-formats-core` on a plotter job type of their own, byte for byte with their goldens; embroidery's seven writers move
the same way unless the architect records a reason to leave them (S5-C8); Curvyo's job builder stays in the app and ends in
the new type.

**Decisions of the product owner (Proposal each).**
- **All five plotter writers move, not three.** The job type feeds all five. Leaving DXF and Design Space SVG in the cutter crate
  would keep a second job type or make a file writer in the app read the crate's type. They are file-only like embroidery, so
  this is the cheaper whole. The architect may cut them out; then S5-C3 reads "stay" with the reason in the ADR.
- **The job type is the writers' reading, not the builder's.** `PlotterJob` holds what a writer reads (per operation: name,
  tool kind, speed, pressure, passes, cut-through, material text, carriage, the path pieces in um) and a `PlotterMachine` part holds the
  machine's numbers the writers read (origin corner, force range, GP-GL values, CutcutGo values); both are newtypes, never bare
  `f64` (CLAUDE.md §5). The knife path, dashes, ordering, weeding, material records and the profile record stay in
  `curvyo-cutter-core`, which ends in `PlotterJob` through one conversion function. The profile's record format is not touched.
- **Embroidery moves, as the customer's answer says; the readers decide themselves.** The writers go with a `StitchJob` type
  (label, stitches, threads, names). The readers (import) stay in `curvyo-embroidery-core` unless a format's reader and writer
  share code that cannot be split without a copy; then the architect says which side holds it. The gain the architect weighs:
  a crate that publishes only G-code and plotter writers is not "all families' writers"; the cost is a 1,100-line move with no
  hardware link to show it. Default if the architect finds no gain: they stay, recorded (S5-C8).
- **Ruida, Epilog and xTool are not built here.** They have no code; they are `1n95` slices H to J with their own criteria.
- **No universal abstraction.** The crate gets `plotter` (and `embroidery`) beside `gcode` and `laser`; no trait or enum spans
  families (CLAUDE.md §6).

**The move.**
- **S5-C1** *Double.* Given every existing golden of the five plotter writers (`cutter_hpgl_*.plt`, `cutter_gpgl_*.gpgl`,
  `cutter_graphtec_square.gpgl`, `cutter_cutcutgo_*.nc`, `cutter_scanncut_*.dxf`, `cutter_mat*.svg`), when they move to
  `machine-formats-core/tests/fixtures/` and the tests that compare them move with them, then each file is a pure rename
  (`git diff -M` shows 100 percent similarity, no byte regenerated) and every comparison passes with its assertions unchanged.
  *Restated (ADR C31 decision 1, Proposal):* the goldens stay in `curvyo-cutter-core/tests/fixtures`, each file unchanged and
  every assertion unchanged except the writer call line; the crate gets goldens of its own from a hand-written `PlotterJob`.
- **S5-C2** *Double.* Given the crate after the move, then `plotter::PlotterJob` and `PlotterMachine` exist with the fields
  above in units that are newtypes; the crate depends on nothing it did not before (no Curvyo crate, no new external one); it
  builds for `wasm32-unknown-unknown`; and a guard test (as `laser_dialect_guard`) fails when the crate names a Curvyo type.
  *Restated (ADR C31 decision 2, Proposal):* no new guard (the `dependency-edges` CI step fails on a Curvyo dependency); each operation carries its resolved force and level; the job carries the caller's whole `title` line and `StitchJob` the `producer` text, so the crate writes no product name (S1-C4); the bare integers of the Cutcutgo numbers are newtyped at the cut (`technical-debt.md`, Frage js0z A).
- **S5-C3** *Double.* Given a plotter page of each built-in machine (Generic HPGL cutter, Silhouette Cameo 4, Cricut Maker
  (CutcutGo), Brother ScanNCut SDX, Cricut Maker 3) and the page's job, when it is converted to `PlotterJob` and written, then the
  text equals what `curvyo-cutter-core` wrote on main for the same job and machine (the tester takes the bytes from main's
  writers before the move and pins them as a test; this adds goldens for any writer a fixture does not reach, such as the
  two-carriage GP-GL and a Cut-through CutcutGo).
- **S5-C4** *Double.* Given the moved code, then obsolete code is gone in the same step: `write_hpgl.rs`, `write_gpgl.rs`,
  `write_cutcutgo.rs`, `write_dxf.rs`, `write_svg.rs`, their public re-exports and `gcode_text.rs` (the crate has one number and
  comment rule for CutcutGo; if one rule changes a golden byte the copy stays with the reason in the ADR) are not in
  `curvyo-cutter-core`; a guard test lists any writer text (`IN;`, `PU`, `\u{3}` command ends, `POLYLINE`, `<svg`) found in it
  and finds none; the connector-dependent checks of the CutcutGo goldens (line check, virtual GRBL) stay in a crate that
  may depend on both and read the golden from the formats crate.
  *Restated (ADR C31 decision 3, Proposal):* the checks stay unchanged in `curvyo-cutter-core` on its own goldens.
- **S5-C5** *Double.* Given the plotter page's Export job file, then for each of the five formats the file is byte-equal to
  before; a page with an item outside the cut area, or nothing that runs, still exports nothing (the refusal is the builder's and stays).
  Every plotter test of `curvyo-editor-wasm` that compares an export (`plotter_page_format*`, `acceptance_0171_tester`,
  `gpgl_tests`, `send_tests`) passes with its assertions unchanged.

**Sending.**
- **S5-C6** *Virtual.* Given the plotter send path, then the connector's tests of the three links pass unchanged: an HPGL page sent
  to a connector on `hpgl-serial` against the fake cutter writes the export's bytes in order and ends Done (`hpgl_pty_0159`,
  `hpgl_stream_budget`); a GP-GL page sent on `gpgl-serial` is streamed command by command with its ETX ends equal to the
  export; a CutcutGo page sent over the GRBL link to the virtual GRBL runs to Done with the lines of the golden. The wire gains no
  message, field or dialect word (`Dialect` stays `gcode | hpgl | gpgl | rs274ngc`); a plotter job is still sent as the text the
  writer produced, and the connector does not read `PlotterJob` (that is `1n95` slice E, not built here).

**Embroidery.**
- **S5-C7** *Double.* Given every embroidery golden (`embroidery_*.dst`, `.exp`, `.jef`, `.pes`, `.vp3`, `.xxx`, `.u01` in
  `curvyo-embroidery-core/tests/fixtures`) and every import golden and round trip, then each passes with the bytes and
  assertions unchanged, whichever way S5-C8 falls; the Output pick, the save dialog's file types and the file extensions do not
  change.
- **S5-C8** *Double.* Given the architect's decision (an ADR section "Embroidery writers", written before the move), then it
  names move or stay and the reason in a few lines. If **move**: `embroidery::StitchJob` and the seven writers are in the crate
  with their goldens renamed (S5-C1's rule), `curvyo-embroidery-core` holds no writer (a guard lists the format magic and header
  words found there and finds none, readers excepted), the stitch planner ends in `StitchJob` through one function, and the `FileFormat` table's
  `write` column points into the crate. *Restated (ADR C31 decisions 4 and 5, Proposal): moved; the readers move with the writers, so there is no "readers excepted"; the goldens stay in `curvyo-embroidery-core` and the crate has one hand-written list in all seven formats.* If **stay**: nothing moves, the ADR's reason is quoted in the PR, and the crate's cut
  does not wait for embroidery (it publishes `gcode`, `laser` and `plotter`).

**The cut and the rest.**
- **S5-C9** *Double.* Given the finished crate, then `docs/guides/rust-workspace-blueprint.md`, ADR g155 (its family list) and the
  crate's README list the families it holds and name Ruida, Epilog and xTool as `1n95` H to J, not built; the "Debts before the cut"
  list of ADR g155 and `docs/technical-debt.md` carry what the cut still needs (the units trimmed to what the writers read,
  the bare `f64` of slice 1's `Program`, the licence change), and the moved plotter types add no entry.
  *Restated 2026-12-27 (adrs.md C33):* since the cut the crate's README and debt list are in `curvyo/machine-formats` and no test reads them; the tests here check the ADR and the blueprint.
- **S5-C10** *Double.* Given every golden and acceptance test of slices 1, 1b, 2, 3 and 4, then each passes with its
  assertions unchanged; `format_version` of the project, the cutter profile record's format, the embroidery record's format,
  `connector.toml`'s format and the machine config's format do not change; no dependency is added or bumped (*Restated, ADR C31*: `machine-formats-core` gains the wasm32 dev-dependency `wasm-bindgen-test 0.3`, MIT OR Apache-2.0, already in the lock, so CI runs the moved embroidery goldens in the wasm build); no CNC or laser
  byte changes.
- **S5-C11** *End to end without hardware.* Given `docs/guides/connector-without-a-machine.md` with a new section "Plotters
  without hardware (bkdk slice 5)", whose commands are written with the build, then: Export job file for a plotter page of each
  of the five formats gives its file (the goldens are the expected bytes), an HPGL page sent to the `hpgl_fake` example
  (`--record <file>`) leaves a record equal to the export, and a CutcutGo page sent to the built-in virtual GRBL runs to Done. The
  section says that there is no GP-GL fake cutter (its send is shown by the connector's tests only), that embroidery files have no
  link, and that no simulator is Graphtec, Silhouette, Cricut or Brother hardware.

**Out of scope for slice 5.**
- Ruida, Epilog and xTool writers, controllers and jobs (`1n95` slices H to J: no code exists; their writers are written in
  `curvyo/machine-formats` from the start under their own criteria).
- The connector taking `PlotterJob` by format name, the planner reading it, a plotter job format on the wire (`1n95` slice E);
  a GP-GL fake cutter; any change to the HPGL, GP-GL or CutcutGo language, the units, margins, forces or the builder's
  rules (the knife path, dashes, ordering, weeding, materials); a new machine or embroidery format; reading a file back into a plotter job.
- The cut to `curvyo/machine-formats` itself (its own `chore/` PR after the slices, Frage js0z A; the lead shows the customer
  what will be published before the first push); trimming the crate's units to what the writers read (a debt for the cut).
- Any universal machine or writer abstraction beyond one job type per family.

**Accepted behaviour this slice changes** (also in the table "Accepted behaviour this story changes"): none visible. `0159`'s
and `0160`'s writers, goldens, send path and files are unchanged; what changes is where the code lives. Two documents are
corrected: ADR 0097 decision 2 (the CutcutGo text rule is a copy "by design") ends with the move, and ADR 0064's note says the
plotter and embroidery writers live in the formats crate too.

**How the customer tries it (no hardware).** Follow the new section of `docs/guides/connector-without-a-machine.md`: with a
plotter page of the Generic HPGL cutter, press Export job file and compare it with the same page exported before the move
(the PR lists the commit to build for the comparison); start the fake HPGL cutter, connect an `hpgl-serial` connector, send the
page and read the record; with the Cricut Maker (CutcutGo), start the built-in virtual GRBL and send; export a GP-GL, a DXF and a
Design Space file and an embroidery file of each format. What the customer cannot try is a real plotter, and the GP-GL send
(no fake); both are the connector's tests and the byte-equal files.

### Slice 2b: Outputs from operations and the wider hand switch

Added 2026-12-27 by the product owner; on the branch of slices 1b to 5, one PR at the end (PR 775). Customer answers of
2026-12-27: Frage 0rf4 B (an operation may switch an output other than the air pump; the operation field is built now) and
Frage 4bxh B + C (the hand switch also works while a job is held, and also for pin outputs, not only hooks). Related:
slice 2 above (S2-C1 to S2-C17, restated by this slice where it says so), `qg91-machine-heads` (the Air flow field, hooks),
`docs/guides/format-features.md` (the stored field is a feature with a level). Everything marked **(Proposal)** is
vetoable at the demo; no Frage is open.

**What exists today (read in the code on 2026-12-27).** A Curvyo job writes an output only for the air pump
(`curvyo-laser-core/src/job_write_addon.rs`, `AirWord`). The operation's only output field is `air_flow_pct` (project
feature `laser.air_pump`, Readonly; `curvyo-editor-wasm/src/session/operations/air_flow.rs`), shown only while the page's
copy has an Air pump; plotter and embroidery operations have no outputs. `SetOutput` (`addon/hand.rs`,
`hub/addons/outputs.rs`) refuses every pin (`NotForController`) and, by `job_blocks_hand_switch`, every state except
no controller, Idle, Receiving, Ready and Done: a held (Paused) job answers `Busy`. `values_before` rebuilds only hook
values; the modal reader refuses any `M6x` before a restart point (S2-C11, ADR 57jb). The crate
`machine-formats-core` is no longer a workspace member (`curvyo/machine-formats`, tag v0.1.0, ADR g155): canonical
already has `Output` instructions, config format 2 holds `outputs`, and the translator resolves hooks and pins
(S2-C3, S2-C4), so this slice needs **no crate change** unless the architect finds one (a crate change is reported
OPEN for the lead, never made from here).

**One line.** An operation can name one of the machine's outputs and a value, which the job switches on for that operation
and back to its safe value after it; the hand switch also works while a job is held and also for pin outputs.

**Meaning of the hand switch (Frage 4bxh B + C, restated).** *Switch output sets one output of the machine, a hook or a
pin, on, off or to a level by hand, for the owner only, while no job runs or while a job is held; never while a job is
running.* (Before: hook outputs only, never while a job runs or is held.)

**Decisions of the product owner (Proposal each; safe defaults, no Frage).**
- **Operation kinds:** every laser operation kind and every CNC (mill) operation kind gets the field; plotter and embroidery
  have no outputs and show none.
- **One output per operation.** Several outputs per operation wait for a maker who needs them (the field is one pick and one
  value; the stored key can grow into a list under a new feature level).
- **The value:** a digital output is On (the operation switches it on, then to its safe value, which is off for a pin and the
  entry's `safe` for a hook); an analog output takes a level 0 to 100 %, default 100. The words are the ones the air pump
  already uses for that target kind (S2-C8): hook `M64`/`M65` (digital) and `M68 E<n> Q<v>` (analog); pin `M62`/`M63`
  and `M67 E<n> Q<v>`. A pin has no safe value in the config (S2-C2): its safe value is off (0), by definition, for what an operation or a hand switched.
- **The air pump's field is unchanged:** `air_flow_pct` and the Air pump's Drive pick stay as slice 2 built them; an operation
  with an Output that names the air pump's own output is allowed and is written after the flow word (the last word wins).
- **Nothing is switched twice:** when the next operation names the same output at the same value directly after this one, the off
  and on words between them are left out, so a hook is not called for nothing (each hook call can take 5 s).
- **Pause leaves the output as it is** (the operation is not over); Stop, end, alarm and link loss use the safe-value rule of
  slice 2 (S2-C10), for pins too (S2b-C8).
- **Continue job keeps S2-C11's rule:** hook outputs are rebuilt, a restart point after any pin word is refused with the word
  named (ADR 57jb); making pins rebuildable is out of scope (a debt, below).
- **A stored field on a machine without that output** is refused by name at Send and at export (S2b-C5); no silent drop.

**The stored field.**
- **S2b-C1** *The field.* Given a laser or a CNC page whose machine's connector config, as the session holds it, lists at least one output (a moved
  machine on config format 2; the app's copy holds no output list, ADR 0hq1, restated 2026-12-27), then the operation's settings show one row **Output** in the place
  of the Air flow row (the laser) and in the operation's own option place (the mill: next to its coolant and spindle
  options), with a pick (**None**, then each output by its name, the number when it has none) and, once an output is picked,
  a value (**On** for a digital one; a level field 0 to 100 % for an analog one, 88 px, unit "%"). Picking is one step "Edit
  output" in History; **None** removes the key. The row is not shown on a page whose held config has no output (a stored field then shows by its number, and Export of such a job is refused by name until the machine is connected), on a plotter or
  an embroidery page; no hint text, no success notice (design-system.md); a value outside 0 to 100 is refused in the
  field with "0 to 100". Texts and layout: `ux-notes.md`, section "Slice 2b" (the ux-engineer, before the build).
- **S2b-C2** *The project file.* Given an operation with an Output, then the file holds one key in the operation's settings
  (`output: { n, pct }`, `pct` left out for a digital output) written only when set, under the new feature
  `machine.operation_output` v1 at level `Readonly` **(Proposal)** (an older build would write a job without the
  switch, and Send and Export are off for a Readonly document, so no wrong job is made); a golden
  `tests/fixtures/machine_operation_output_v1.curvyo` exists with a test that the same file with the key removed opens in
  an older reading; a file without the field is written byte for byte as before; `format_version` and every other
  project field stay as they are; the field survives copy, paste, duplicate and Undo.

**The job text.**
- **S2b-C3** *The words.* Given a laser or mill job whose operation 2 names output 1 (value v) and whose neighbours name none,
  then the job carries, in this order, the operation's own air-flow word (if any), the output's on word (v), the operation's
  moves, the output's safe word, and then the next operation's air-flow word; a hook carries the pair as slice 2 writes a hook
  (`G4 P0` and the marker on GRBL-family controllers, S2-C3), a pin as its word on grblHAL; the canonical version stays 1; two
  operations in a row with the same output and the same value carry the words once around both (the decision above); a golden
  per kind (laser hook, laser grblHAL pin, mill hook, mill grblHAL pin, analog and digital each) fixes the bytes.
- **S2b-C4** *Where a controller cannot.* Given an operation whose output is a pin and a dialect that lists no pin words
  (GRBL 1.1 and every other key), then Send and Export are refused with the operation named and the dialect key
  ("Operation Cut 1: output 2 is a pin and mill-grbl writes no M62"), S2-C4's words with the operation in front, no byte sent;
  an output on LinuxCNC, Smoothie or the Duet is refused as S2-C7 and S3j-C6 say, with the operation named.
- **S2b-C5** *An output the machine lacks.* Given an operation whose stored output is not in the config the session holds, or in the
  connector's config at Send (or the connector holds no config), then Send and Export are refused before the first byte with
  "Operation Cut 1 switches output 2, which this machine does not have"; the operation's row shows the number with its cause
  (the pick reads "Output 2 · missing"); nothing is dropped and nothing falls back (Frage r4q1). With no config held at all
  (the connector out of reach) the stored output stays the selected last row of the pick with the detail word **"Not connected"**
  **(Proposal)**; "Missing" is said only where a config is held and lacks the output.
- **S2b-C6** *A hook that is not there.* Given an operation whose output is a hook the connector did not announce or announced
  unusable, then Send is refused as S2-C6 says, with the operation named: "Operation Cut 1: output 2: add-on relay is not
  available (Hook missing)", before the first byte; an operation without the field is not affected; export is not blocked
  (S2-C9) and names the hook as a warning.
- **S2b-C7** *Where a mill may not stop.* Given a mill operation with a hook output, then the on word sits between the last
  rapid and the first feed, and the off word after the last retract rapid, so S2-C7 (as restated by ADR 57jb decision 1: refused
  only when the nearest motion before and after are both feed, arc or drill) never refuses a job Curvyo wrote; a hand-written
  file keeps that refusal; a laser job is never refused by it.

**The connector.**
- **S2b-C8** *Safe values, pins too.* Given a job that switched outputs by an operation, then at Done, Stop, a failed job and
  a lost link each hook goes to its safe value as S2-C10 says (the recording-hook order `end`, `start`, `set v`), and each
  pin an operation or a hand switched since the last job's end or since the link opened (so a pin switched by hand before the job
  too, ADR 0hq1 decision 8, S2b-C10) gets its off word as soon as the controller takes lines (Idle),
  not in Alarm (the controller's own, Not verified); a pin whose word the controller refuses is a log line and the cause in
  the job's final status, never a blocked job end.
- **S2b-C9** *Pause, Stop and Continue.* Given a job paused inside an operation that switched an output, then the output stays
  as it is until Resume or Stop; Stop acts as S2b-C8; Continue job from a point inside or after an operation that switched a hook sets
  that hook's last value before the point first (S2-C11, now for operation outputs), and from a point after a pin word is
  refused "Cannot rebuild the state before line n: M62" (S2-C11 stands); a restart point before the first switch is allowed.

**The hand switch.**
- **S2b-C10** *Pins by hand.* Given a pin output in the config and no job (no controller job: Idle, Receiving, Ready, Done),
  then `SetOutput { output, value }` from the owner writes the immediate word to the controller (`M64 P<n>` or `M65 P<n>`
  digital, `M68 E<n> Q<v>` analog; the pin word the dialect lists) and the answer is the controller's `ok`; a dialect that
  lists no pin words, or a controller that answers `error:n`, gives the cause by name and leaves the value as it was
  (`NotForController` naming the dialect key, or the controller's error text); a member's message is `OwnerRequired`.
  A pin switched by hand is off again at the next job's end (S2b-C8). This replaces "a pin answers `NotForController`" of S2-C12.
- **S2b-C11** *While a job is held.* Given a job that is Paused (a feed hold, or the hold at a tool change) and no add-on call
  in flight, then `SetOutput` for a hook or a pin is accepted; a Running, Homing, Jogging or Alarm state still answers `Busy`
  (or the alarm's cause), as does a moment with a hook call in flight (the connector speaks to a hook one call at a time);
  a hook's `start` and `end` stay paired (S2-C12). A pin word by hand is written only while the controller has taken every
  sent job line (restated 2026-12-27, ADR 0hq1 decision 5: a word behind unanswered lines would act only after Resume); that
  is always so at a tool-change hold or `M0`, and in a feed hold only once the planner has room; otherwise the answer is `Busy`,
  "The controller is still taking the job's lines" (a job's last `M5` waits for the planner, so a feed hold of a short job
  often answers it). On a real controller whether the word acts at once is **Not verified** and the answer shown is the controller's.
- **S2b-C12** *Resume restores the job's value.* Given outputs switched by hand while the job was held, then Resume first sets each
  of them back to **the job's own value at the held place** (the last word or marker of the job before the acked line, or its
  safe value when none), hook by `set`, pin by its word, and only then lets the job go on; the hand value is never what the
  job runs with; a restore that fails keeps the job held and shows the cause (never a silent resume with the wrong
  value); Stop while held takes S2b-C8's safe values; a restart by Continue job takes S2-C11's rebuilt values, not the hand's.
- **S2b-C13** *Readout.* Given any output, then the connector tells the app the last value it set (hook or pin, by a job or by
  hand), left out when unknown (after its start, after a pin the connector did not set); the push is additive (ADR e7py; the
  architect names the carrier, `Addons.value` stays for hooks), has a golden and is ignored by an older app; the
  message `SetOutput` keeps its shape; no new error code.
- **S2b-C14** *The Machine pane.* Given a connected machine, then every Outputs row has the hand switch of ux-notes 7.4, a pin row
  too (an On/Off pair or a level, as its kind); the switch is greyed with the state's own cause (restated 2026-12-27: "A job is running" while a job runs, "Alarm" while an alarm stands, "Homing" while homing, "Resuming" while this app's Resume sets the outputs back),
  works while a job is held and when none runs, shows a failure cause under the row, and shows no notice after a success; a
  pin row's line "With the motion" stays its timing class. This replaces 7.4's "a pin row has none".

**Trying it and the proof.**
- **S2b-C15** *End to end without hardware.* Given the guide's new section "Outputs from operations" in
  `docs/guides/connector-without-a-machine.md` (written with the build) and the two fixture hooks of "Hooks without hardware":
  (a) the virtual GRBL as a laser and a connector with the hook add-on `relay`: a laser page with one operation whose Output
  is the relay (On) and one without, sent from Curvyo, shows in the fixture's file `relay set 100` before the first and
  `relay set 0` after it and none around the second; the virtual GRBL's log shows `G4 P0` and no marker; (b) the same page
  against a connector whose config is keyed `laser-grblhal` and an output on pin 3: the log shows `M62 P3` before and `M63 P3`
  after the operation's moves; (c) a mill page, the same, on the virtual GRBL (CNC) with the hook, and on the grblHAL key with the pin;
  (d) hold the job (the relay in a feed hold; the pin at a tool-change hold or `M0`, restated 2026-12-27), press the relay's hand switch (a hook) and the pin's switch: the file shows `relay set 0`,
  the log shows the pin's word; press Resume: `relay set 100` and the pin's job value come first, then the job goes on;
  (e) Stop in the middle leaves the relay at its safe value and the pin off.
- **S2b-C16** *Nothing else moves.* Given every golden and acceptance test of slices 1 to 5 and of qg91, then each passes
  unchanged; the air pump's Air flow field and Drive pick behave as before; a project without the field is byte-equal;
  `format_version` is not touched; the crate `machine-formats-core` stays at v0.1.0, or any change it needs is named by the
  architect (file, type, bytes) and reported OPEN for the lead.

**Out of scope for slice 2b.**
- Several outputs per operation; an output on a plotter or an embroidery operation; an output in a frame, a focus test, a
  probe or a tool change; the coolant word as a target; more than 2 add-ons.
- Rebuilding a pin for Continue job (a restart after a pin word stays refused; the connector's modal reader learning
  `M62` to `M68` is its own change, a debt in `docs/technical-debt.md` from the build).
- A pin switched while a job runs (`Busy`); a hook that reports its own state; any change to the hook protocol.
- Outputs on LinuxCNC, Smoothie and the Duet (refused by name); pin words on dialects other than grblHAL's.

**Accepted behaviour this slice changes** (also in the table "Accepted behaviour this story changes"): the hand switch meaning
(S2-C12: now also while a job is held and also for pins; "Busy" only while running, homing, jogging or in alarm); ux-notes 7.4's "a pin
row has no control"; a pin by hand is no longer `NotForController`; Resume of a held job first restores hand-switched outputs;
S2's out-of-scope lines "A Curvyo operation that switches an output (Frage 0rf4)" and "an analog or digital pin switched by hand
outside a job" are lifted; a project can now hold an operation's `output` (new feature, Readonly).

**How the customer tries it (no hardware).** Follow the guide's new section: start the built-in virtual GRBL as a laser, start
the connector with `--hooks-dir` on the two fixture hooks, map output 2 to the hook `relay`, pick **Output: Relay · On** on one
operation of a laser page and Send: the fixture's file shows the relay on before the operation and off after it, the virtual
GRBL shows only dwells. Change the connector's config key to `laser-grblhal` with output 3 on pin 3 and Send again: the
words `M62 P3` and `M63 P3` stand around the operation's moves. Repeat with a CNC page. Press Pause, press the relay's and the pin's
switch in the Machine pane, press Resume, and read that the job's value comes back before the job goes on.

## Accepted behaviour this story changes

Each needs the customer's veto at the demo. Customer decisions behind them: Frage mhd0 B, 3drq C, ete8 A. The customer
answered the questions about these changes on 2026-12-23 (hcqq B, 0wpc B, 7c26 A, vg4t B; "Customer questions"), so the
rows below carry the decided text.

**Slice 1**
- **`3q0n` S10a-C9** (LinuxCNC takes Stop and settings only). Old: "Stop (abort) works ... every other motion message (jog,
  `MovePath`, home, points, jobs, `ProbeZ`, `Probe`, `FireTest`) answers `NotForController` ('Not for LinuxCNC yet') with
  no byte sent, ... and no job, jog, home or MDI is sent in this slice". New: the job messages of S1-C27 are accepted
  for spindle jobs (Decision z3bf); jog, home, probe, points, fire test, unlock and the guide's confirms stay refused; no
  `set machine on` and no `set estop off`.
- **`3q0n` S10a-C1** (`can_send`). Old: the controller kind LinuxCNC has `can_send` false and no live connection, so no
  Connection group, no Send and no pane toggle. New: `mill-linuxcnc` is sendable (S1-C29); the body line "Tool change
  scenarios · Manual only, no live link" reads "Tool change · Controller does this" on a LinuxCNC machine; the other
  export-only dialects are unchanged.
- **`3q0n` slice 10a "no job sending ... for LinuxCNC"** and the guide's "Controller does this" for LinuxCNC (S9-C16):
  a job on LinuxCNC now exists; the guide row stays "Controller does this" for the native change.
- **Output comments:** the one sentence in a change pause comment that names the Curvyo connector is reworded neutrally
  (S1-C4); every other byte of every export, preview and send is unchanged (S1-C1 to S1-C3).
- **A canonical job for every G-code connector** is a new input, not a change: dialect text stays accepted unchanged.

**Slice 1b** (`3q0n` is amended in slice 1b's PR, not here)

| Criterion | Old text (summary) | New text |
|---|---|---|
| S3-C1 | The output writes Header and Footer lines exactly as typed, after the start-up lines and before the first move, after the last move, with a golden per dialect | For a connected machine whose connector holds a config the lines are written from the connector's config at send and from the app's copy at download; "exactly as typed", the positions and the goldens stay; one writer (the crate) |
| S3-C2 | A doubtful line shows a warning in the field and is still written as typed, never refused in the editor | Unchanged for the warning (the app's); the connector stores a doubtful line as typed and never refuses it (S1b-C4) |
| S3-C3 | Send to machine and Export job file write the same lines (one writer) | Same lines from the same crate; for a connected machine the send uses the connector's config and the export the copy, equal when both link the same crate release, except a laser `S` where the profile's Max power and `$30` differ (Export scales with Max power, Proposal, adrs.md C15) and a page not yet updated (vg4t B, S1b-C13); another release can differ by a dialect fix (S1b-C23) |
| S3-C6 | `{s_max}`, `{tool}`, `{rpm}` are replaced in a header or footer line | Replaced by the translator at the connector for a connected machine, `{s_max}` from the `S` maximum it translates with; otherwise in the app as before |
| S3-C7 | The lines are stored in the profile record and its page copy as features `laser.program_lines` and `cnc.program_lines`, readonly, `format_version` unchanged | For a connected machine the record holds a copy of the connector's; features, levels and format stay as before |
| S3-C8 | A member: the pane is read-only incl. the Program group; the fields are profile data, so no connector write is involved; not part of Write or Load/Save; never locked | A member: the same read-only rule. An owner's edit of a connected machine **is a connector write**; Write and Load/Save still do not carry the lines; never locked; offline editing stays (hcqq B, answered 2026-12-23) |
| S7-C1 | The tool-change description is stored as feature `cnc.tool_change` v1 in the project, scenario A to D with safe Z in machine Z and the rest | For a connected machine the description is stored at the connector and the record holds a copy; the feature, golden `cnc_tool_change_v1.curvyo` and the format stay |
| S7-C2 | A profile without a description writes today's bytes; with one the writer writes `M5`, `G4 P<spin-down>`, `G53 G0 Z<safe>`, the change position, `M0`, the measuring lines, `M3 S` with dwell, then XY at safe Z and Z down | The translator writes the same lines from the connector's config; without a description the bytes are today's (S1b-C10) |
| S7-C4 | A safe Z below the Z limit or above the travel, or a position outside the travel, refuses the description with the number and the words, and no job is written | Also refused at the connector on `SetMachineConfig` (`InvalidConfig` with the field); in the app the refusal in the field stays |
| S7-C24 | Set up steps Tool change, Change position, Plate/Sensor position store the description once at Next of the last step; Skip stores none; positions outside the travel are refused in the field | Store it at the connector (owner's only) for a connected machine; the rest unchanged |
| S7-C25 | A member has no Set up steps and a read-only guide; browser build or no connection: no guide, Set from here greyed | Unchanged (hcqq B, answered 2026-12-23): offline the copy stays editable, in the browser build too (S1b-C16) |
| S9-C1 | The ATC description is project content `cnc.tool_changer` v1 with the refusals of pockets, sensor and safe Z | Stored at the connector for a connected machine, the copy in the record; refusals also at `SetMachineConfig` |
| S9-C3, S9-C4 | The route check against the page's fixtures runs when the editor passes a work offset; the warning, "Raise safe Z" and "Not checked" | The check runs in the app on the copy before send, words unchanged; the connector does not run it |
| S9-C22 | The Set up Tool changer step stores the ATC description; a member has none of it | Stores it at the connector, an owner's only; the member rule stays |
| History (Ctrl+Z, "Edit machine") | Every edit of these rows (Program lines, Output format pick, Set up steps Tool change / Change position / Tool changer, probe fields, air choice) is an Edit machine step undone by Ctrl+Z | For a moved machine, connected, none is a History step and Ctrl+Z skips these rows (0wpc B, answered 2026-12-23; S1b-C27); an offline edit is a step as today that Ctrl+Z passes over once connected (hcqq B); a machine that is not moved is unchanged |
| ADR 0098 decision 5 (Frage 434 C): page copies follow the library profile on local edits only, via "Update n pages" | A page copy follows a record change after a local edit, by the offer "Update n pages"; the library never writes a page by itself | Unchanged (vg4t B, answered 2026-12-23): the page copies of a moved machine keep their copy and "Update n pages" is offered (S1b-C13); the option A of adrs.md C22 is not built |
| Laser `S` scale | The laser writer scales with the profile's maximum power | For a moved machine the writer scales with the controller's `$30` and the config holds no maximum (7c26 A, answered 2026-12-23; S1b-C21); the output changes where profile and `$30` differ |
| Send to machine while the page's copy differs from the connector's setup (Frage ndek A) | Send is enabled | Greyed "Keep the connector's setup first" while the block of S1b-C19 stands, then "Update this page to the connector's setup" until the page is updated (after Keep or a push); S1b-C13's "the connector wins" holds for what the connector translates, not for a differing page |
| Send job... (a file from disk) | The file is sent as plain text, whatever it holds | A file whose first line that is not blank and not `%` begins with `(curvyo canonical` (the E1 line) is sent as a canonical job (format `rs274ngc`); every other file as plain text as before (0wpc B, answered 2026-12-23; S1b-C30, S1b-C31) |

Not touched: `3q0n` S1-C12 (as amended by `cac8`), `3q0n`'s own S1b-C13, S4c-C7 (the profile keeps its Change height), S12-C4 and
S12-C11; `cac8` slices 1 to 3.

**Slice 1b, as built 2026-12-26 (what the built branch changes beyond the table; for the PR; Proposal each unless named)**
- **Refusal words.** A laser job on a controller that reports no `$30` is now "The controller reports no S maximum" (slice 1
  said a bare `NotCanonical`; S1b-C21). A config that breaks a rule is refused at Send with the field path first, for example
  "Not received: spindle.dialect: mill-linuxcnc is not for a GRBL controller" (adrs.md C18). Other new job-time words: "a plate on
  the workpiece needs its touch point in the machine config or the job's stock centre" (only for a hand-written canonical file; the app's own multi-tool job without a stored touch point sends E7 instead, scenario D, S1b-C34), "T2 is in no pocket of the magazine", "spindle.changer.path: ...",
  "The air add-on air-pump is not configured on this connector". A canonical job whose text holds a byte outside printable ASCII
  is refused `NotAscii`, without a line ("Not received: ...").
- **Send greyed** (the app, before anything is sent): "The controller reports no S maximum" for a laser job on a controller that
  reports none (S1b-C21); "This machine needs a newer connector" for a stored key the connector does not know (S1b-C23).
  Send was enabled before in both cases. Closing round of slice 1b, built to default A of the architect's pending customer
  question "Send while this page's copy differs from the connector's setup" (Frage ndek), three more:
  "Reading the connector's setup" while a connector that announced dialect keys has not answered `GetMachineConfig` (the
  browser path asks it too), "Saving the connector's setup" while a config write is on its way or queued, "Keep the connector's setup first" while the
  block of S1b-C19 stands, and "Update this page to the connector's setup" while the page's copy differs from the section the
  connector drives (after "Keep" until the pages are updated); the causes come in one order for CNC and laser (waiting, the `S`
  maximum, the key, the copy): the checks and the text would be the copy's, the machine's would not. An app of a
  release before slice 1b does not read the config and streams the copy's dialect text to a connector that holds one; that
  older-app case is not covered by the connector and is accepted.
- **Send greyed, more (Frage r4q1, 2026-12-26).** "This machine needs a newer connector" also for a job that needs canonical 2
  (E6 to E8) when the connector announces only version 1 (S1b-C36).
- **Export greyed** "This machine needs a newer Curvyo" for a key the app's crate does not know (S1b-C23); Send stays enabled.
- **A header or footer line with CR or LF** is refused at `SetMachineConfig` (`InvalidConfig` with the path) and by the reader
  (S1b-C4); a doubtful line otherwise is stored as typed.
- **A probe distance** is held to 1 to 1 000 mm when a profile is written to the config (Move); a larger or smaller value in the
  profile is stored at the nearest bound, and the distance is on a micrometre grid.
- **A file whose E1 line names the other mode** is refused `ModeMismatch` before its body is read (S1b-C30).
- **Send and Export differ** in one place only: a laser `S` where the profile's Max power and `$30` differ (S1b-C21). The
  fallback of the first build is gone (Frage r4q1, 2026-12-26: no fallback, extensions E6 to E8, S1b-C32 to S1b-C36), so a
  moved machine's job always goes canonical and no other difference arises.
- **Scenario D, a plate on the workpiece (restated 2026-12-26 for Frage r4q1).** Move stores the profile's description as it
  is: the touch point is stored when the profile has one (work X and Y) and absent when the profile means the stock's centre;
  Move does not refuse the second. The connector checks no position of a plate on the workpiece (a work position, not a machine
  one). Send of a job with **one tool** is unaffected (it has no change). Send of a job with **more than one tool** and no
  stored touch point goes canonical with the stock's centre as job data, `(curvyo stock_centre <x> <y>)` (E7, S1b-C34), so Send
  and Export agree. With a touch point stored, Send and Export agree too (golden `cnc_*_toolchange_d.nc`). The earlier
  build's dialect-text fallback is withdrawn.

**Slice 2** (2026-12-27; criteria S2-C6, S2-C8, S2-C5, S2-C1)
- `qg91` criterion 42, for a moved machine: old, a job whose add-on is not announced is sent without its markers and with a warning; new, it is refused with the output, the add-on and the cause (S2-C6).
- `S1-C10` sentence "output k is not mapped on this machine": holds only for an output the config does not hold; a mapped output translates (S2-C3, S2-C4).
- The laser air choice may be written as an output (format 2, S2-C8, S2-C15); the profile's Drive pick and every existing job byte are unchanged.
- `connector.toml` accepts the add-on kind `switch` (S2-C13); an older connector refuses it naming the key.

**Slice 3** (2026-12-27; criteria S3j-C1, C10, C14)
- `3q0n` S10a-C9, S10b-C7, S10c-C8 (Smoothie and Duet take Stop and settings only): old, every job, point and motion message is
  refused; new, the job messages of S1-C27 are accepted for spindle jobs (S3j-C1, S3j-C10); Home, Jog, probe, points, guide
  confirms, Unlock and `RestartFromLine` stay refused.
- `3q0n` S10a-C1 (`can_send`): `mill-smoothie` and `mill-duet` are sendable (S3j-C14); the other export-only dialects are unchanged.
- **(Proposal)** `3q0n` 11.13 body line of a machine on a dialect that was export-only: old, "Tool change scenarios · Manual only, no live
  link" for `mill-smoothie` and `mill-duet`; new, "Tool change · Manual" (UX 8.2, `manual_change_field`, as LinuxCNC's row says
  for its own line), because both are sendable now. Vetoable at the demo.
- `3q0n` S10c-C8 (Duet Stop with no job), added with Q6 (ADR fmbs item 14): old, the request is `GET /rr_gcode?gcode=M112` with
  `Connection: close` and no session; new, it is the same line on the session stream with `X-Session-Key` and no
  `Connection: close` (the session's `rr_connect` goes first when none is open). The link also asks `rr_connect` and
  `rr_model?key=move.axes` while it is up, so "nothing is sent to the Duet" now means no request but those two. Tests changed:
  `src/duet/tests.rs` (`s10c_c08_stop_is_one_request_and_names_the_host` is now `..._with_no_job_is_one_m112_on_the_session_stream_...`),
  `tests/duet_3q0n_s10c.rs::s10c_c08_only_stop_is_sent...` (Pause is a job message now), and in the tester's
  `tests/acceptance_3q0n_s10bc_tester.rs`: `s10c_c08_the_duet_controller_sends_the_stop_request_only...`,
  `s10c_c08_stop_from_owner_and_member_is_one_request_each...`, `motion_refused` (job messages skipped for the Duet as for
  Smoothieware; the compared bytes are the commands, not the polls), the three `bytes().is_empty()` checks of `s10c_c05` (now
  "no request but the session's and the axes' polls"), and the Duet test double there answers as the virtual Duet. The
  copy of those tests in `curvyo-connector-ctl/tests/acceptance_3q0n_s10bc_tester.rs` changes in one place only: `Dev::lines()`
  leaves out the polls.

**Slice 1, added 2026-12-25 (what the built branch changes beyond the rows above; for the PR)**
- **`3q0n` S10a-C9, wider than the row above:** LinuxCNC now also takes Pause, Resume, Start and Continue job; Home,
  Jog, JogKeep, JogStop, Unlock, ReadPoints, FireTest, Probe, MovePath, `RestartFromLine` and `SubmitChangePlan` for a dialect
  job stay `NotForController` "Not for LinuxCNC yet". No access rule changes.
- **A canonical laser job on a controller that reports no `$30`** (or 0, or above 65535) is refused (`NotCanonical`);
  today a laser job is scaled to 1000 (a dialect-text job is untouched). New input, listed because it is a refusal.
- **Send to machine on a LinuxCNC machine** adds causes (`0125`): "This connector drives a LinuxCNC machine" and the
  reverse, "LinuxCNC takes spindle jobs only for now", "Jobs need the Curvyo adapter on the LinuxCNC host" (no INI);
  New tool, Workpiece moved, Unlock, Home, Jog pad and Frame are greyed "Not for LinuxCNC yet" on LinuxCNC. Unchanged
  elsewhere.
- **Toolbar Jog, the Machine pane's Set up and Jog tabs and Unlock** are greyed "Not for LinuxCNC yet" on a LinuxCNC
  connector (the connector refused these before as well; Proposal, 2026-12-25).
- **Send for a page whose dialect the connected controller does not take** is greyed "This connector's controller does
  not take this dialect" (Frage vd22 A; Send was enabled before, GRBL 1.1 refuses G81/G98/M6 mid-job with error 20).
- **The job status words** gain "Paused ... Waiting for the tool change at the controller" and "Not started:
  No control of LinuxCNC" (additive wire field `Status.wait`).
- **`mill-linuxcnc` Export and Send** write bytes equal to today's (S1-C29); the first move of a program that starts at
  0 on an axis now writes that axis (S1-C43) in every dialect: this changes today's bytes for the goldens that start
  so, the one change of accepted output beyond the reworded sentence; it needs the customer's veto (default: fix).

**Slice 4** (details in "Slice 4: Further G-code laser dialects")
- **`cac8` laser controller keys.** Old: `fluidnc` and `marlin` (and `smoothieware` on a laser) are "not supported yet", never
  a key. New: each maps to its own key `laser-fluidnc`, `laser-marlin`, `laser-smoothie` (S4-C9); every other key stays unmapped
  and nothing is silently GRBL.
- **S3j-C2 and S3j-C14** (a laser job on Smoothieware answers `ModeMismatch`, "spindle jobs only for now"). New: accepted with
  the key `laser-smoothie` (S4-C11); LinuxCNC and the Duet keep the refusal.
- **Laser Output format pick.** Old: GRBL and grblHAL. New: three more values, a record value and a project feature with its own
  level; `format_version` unchanged (S4-C8).

**Slice 5** (details in "Slice 5: The other families' writers"): no accepted behaviour changes; the writers' code moves, the files, the send path and the goldens stay. ADR 0097 decision 2 (the CutcutGo text rule copy) and ADR 0064's note are corrected.

**Slice 2b** (details in "Slice 2b: Outputs from operations and the wider hand switch")
- **S2-C12 hand switch** (Frage 4bxh B + C). Old: hooks only; `Busy` while a job runs, is held or is paused; a pin answers
  `NotForController`. New: hooks and pins; allowed while a job is held (Paused); `Busy` only while running, homing, jogging or
  in alarm; Resume of a held job first sets hand-switched outputs back to the job's value (S2b-C10 to C12).
- **`ux-notes.md` 7.4** ("a pin row has no control"). New: a pin row has the switch too (S2b-C14).
- **Operation field** (Frage 0rf4 B): a laser or mill operation may hold one output and its value; new project feature
  `machine.operation_output` v1, Readonly, `format_version` unchanged (S2b-C2).

**Slice 4, changed tests as built (for the PR; each changes only a sentence or a spelling, never a golden byte)**
- `curvyo-laser-core`: the "newer record" probes moved from format 17 to 18 (record 17 is known now; fixture `newer_format.json`);
  `job_builder` (`OutputFormat::ALL`, `parse("marlin")`); `laser_output_goldens::c32` (the v48 golden's `marlin` spelling is a
  known format now, one damaged value instead of two; unknown-spelling damage stays covered by `machine_profile_copy` and a new
  test with "reprap").
- `cac8`: `machine_db_cac8` and `acceptance_cac8_slice3_tester` say the three keys are their own formats and never GRBL.
- `curvyo-editor-wasm`: `acceptance_0029_tester::c4c_c39` builds its page copy with the unknown spelling "reprap";
  `acceptance_0026_tester` and `device_group_library_tests` probe format 18; `formats_edge_bkdk::s1_c3` file list gains `job_write_lacks.rs`.
- Slice 3: the tests that name the S3j-C2 sentence for a laser job on Smoothieware now expect acceptance with `laser-smoothie`.

## Review decisions of 2026-12-25 (product owner, after steps 1 to 6)
Proposal each, vetoable at the demo.
- **(a) S1-C6** amended (1 micrometre on Generic arc chords). **(b) S1-C23** text aligned to the code on main. **(d)
  S1-C38** the six keys are right. **(e)** `svg_export_property` is a bug on main, not part of this branch.
- **(f)** Access: this slice changes none (S1-C27, S1-C29 reworded to the accepted rules). A job with no INI is refused
  with the adapter words; Home, JogStop, JogKeep, Unlock, ReadPoints, FireTest, Probe and MovePath answer
  `NotForController` on LinuxCNC; Continue's refusals are S1-C34's added words. The body line "Tool change · Controller
  does this" and the cause "This connector drives a LinuxCNC machine" are `ux-notes.md` 1.2 and 1.3 and are acceptance
  items of S1-C29 (built in closing rounds 1 and 2). S1-C33 has its test (`modal/linuxcnc_tests.rs`).
- **(i)** Tool names of a multi-tool job: S1-C20 narrowed above. The header line "Work zero: front left corner of the
  page" stays in canonical jobs after slice 1b (2026-12-26, S1-C20). **The writer's start at 0, 0, 0 blocks the slice PR** (S1-C43): the connector now sends a
  foreign canonical job, and `G0 X0 Y5` written as `G0 Y5` moves only Y from wherever X stands.
- **(j)** `units.rs`: the units are not trimmed in this slice; a dated note in ADR g155's C9 says the published crate's
  unit types are to be cut to what the writer reads at the cut (architect). Bare `f64`, `&'static str` and integers in the
  public `Program` are accepted for slice 1 because the shape was moved unchanged from the generators; they are an entry
  in `docs/technical-debt.md` that must be paid before the crate's first release tag (CLAUDE.md §5).

## Out of scope for slices 1 and 1b

- The shift and the turn of canonical text itself (they act on translated text; PR 752).
- LinuxCNC jog, home, probe, points, fire test, laser jobs (Decision z3bf), `MovePath`; outputs on a hook on LinuxCNC (slice 2).
- Smoothie and Duet jobs (slice 3, now specified above); further laser dialects (slice 4); every other family's writers (slice 5).
- `curvyoctl machine-config get` and `set`, and Use mine (Frage 9xh5 C, 2026-12-24); `curvyoctl send` (Frage fssz C: there is no such command), `curvyoctl translate`, a library for foreign programs, any sender but the app's Send job...; a machine key in the messages (0177).
- The cut of the crate to `curvyo/machine-formats` (its own `chore/` PR after slice 1, Frage js0z A; the lead shows the
  customer what will be published before the first push); a separate Curvyo program on the LinuxCNC host and a slice 1
  without LinuxCNC jobs (both ruled out by Frage 0faj; the connector itself runs the job).
- A maximum power or `S` maximum in the machine config (Frage 7c26 A); undo of connector writes (Frage 0wpc B); page
  copies that follow the connector by themselves (Frage vg4t B); deleting the machine config by Reset (Frage 2xpa B); a
  stored "moved" mark or a read-only offline state (Frage hcqq B).
- The tool table (`cac8` slice 4), any new field of the project file, a new `format_version`.
- Frames in the canonical form (1n95 slice D), cameras (785t), embroidery moving.
- Restart on a canonical state model (the sent dialect text stays the restart's ground).

## Relation to other specs

**1n95** (`specs/1n95-open-machine-connector`):
- What stands: the target split; generators stay in the app; the profile is the maker's intent for the generators;
  slices A to J; ADRs 5wxg and e7py; the RayForge rules; row 6 (frame intent), which this concept uses for frames.
- What this concept supersedes, as edits to make in 1n95 when slice 1 starts (not made here):
  - "the profile is the maker's intent" gets "(the translation config of a connected machine is the connector's, bkdk
    Frage 3drq C)". Row 5 (the connection moves to the connector) points the same way and stays 1n95's own decision;
    3drq does not decide it;
  - map row 10 ("dialect tables stay in the app") → the tables move into the formats crate;
  - the Out-of-scope bullet "moving the job generators" gets "(the dialect writers excepted, bkdk)";
  - RayForge's "template per command" → dialect tables in the formats crate;
  - slice E's format list gains `rs274ngc`, the format Curvyo itself sends for G-code machines; its planner may later
    read canonical text;
  - ADR 72h7: the formats crate is not one of the connector repository's crates; it has its own repository and ADR;
    decision 7: "the job generators" stay, the writers do not;
  - ADR g7d3: a reader's note on the new location;
  - ADR 0064: a note on where the writers now live.
- Slices that shift: none move earlier. B is a prerequisite. H to J keep their own formats (not RS274); their writers
  are written in `curvyo/machine-formats` (slice 5 here). Slice 1 here is the live LinuxCNC that 1n95 leaves to 3q0n
  slice 10.

**3q0n / PR #685** (merged):
- The change guide's rows come from the crate's typed steps; `SubmitJobMap` names blocks for a canonical job and the connector plans the change itself (S1-C23): a minor
  addition in slice 1.
- Slice 1b moves the home of the Program lines, the tool-change description and the changer description of a
  connected machine from the profile record to the connector (Frage 3drq C). The 3q0n criteria it touches are listed
  under "Machine config"; 3q0n itself is amended in slice 1b's PR, not here.
- The grblHAL native `T<n> M6` stays unverified, as #685 says; E4 lets the config choose host-managed until it is
  verified.

**785t** (PR #697): see point 4. No camera word in G-code.

**Neighbouring standards**: OPC UA, MTConnect, umati and RayForge's raydriver daemon, and where each would meet the
connector, are in [connector-neighbour-standards.md](../../docs/guides/connector-neighbour-standards.md) (2026-12-17).

## Customer questions

**Customer's word, 2026-12-27 (air pump as a level), recorded by the product owner:** "Die Luftpumpe kann auch ein Wert sein"
(the air pump can also be a level, not only on or off). It is **accepted behaviour** and needs no new criterion: it is carried by
S2-C8 and S2-C9 (the air pump as an output of the machine writes the operation's air flow percent, `FlowPercent` or the
pump's default, as the analog word `M68 E<n> Q<v>`, `M67 E<n> Q<v>` for an analog pin, or the hook's marker with the value) and by
S2b-C3 and S2b-C4 (an operation's Output on an analog output writes its level, `LevelPct`, and the row shows it). Tests: the
`l7_` tests of `curvyo-editor-wasm` (level 60, not the default 50 and not a bare on).

**Frage 0rf4 (OUTPUT-SOURCE, slice 2): Which Curvyo jobs switch an output other than the air pump?**
- A. None in slice 2. B. Also an operation field "Output on" (a format feature). C. As A, and the field as its own slice.
- **Answered 2026-12-27: B** (an operation may switch an output other than the air pump; the field is built now, as slice 2b:
  S2b-C1 to S2b-C9). Slice 2 itself kept the default A.

**Frage 4bxh (HAND-SWITCH, slice 2): One-line meaning of the new operation "Switch output".**
Slice 2's meaning: sets one hook-driven output on, off or to a level by hand, owner only, while no job runs or is held; never
a pin. Answered 2026-12-25: A (that meaning; Send was enabled before, listed under "Accepted behaviour this story changes").
- **Answered again 2026-12-27: B + C** (B: the hand switch also works while a job is held; C: also for pin outputs, not only
  hooks). **Restated meaning:** *Switch output sets one output of the machine, a hook or a pin, on, off or to a level by
  hand, for the owner only, while no job runs or while a job is held; never while a job is running.* (S2-C12 as widened by
  S2b-C10 to C12.)

**Frage v003 (SCOPE): How far does the "canonical interface" go? Answered B, then made precise by Frage ete8 A (customer, 2026-12-16): all writers of all families, not the generators.**
- A. Part: the G-code writers move into one shared crate in the connector repository. Generators stay in Curvyo. Plotters,
  embroidery and Ruida stay their own formats. All of it lands with the first non-GRBL controller that takes jobs.
- B. Everything: one typed machine language for all families (plotters, embroidery, Ruida too), and generators in the
  connector.
- C. Nothing beyond 1n95: the dialects stay in Curvyo.
- Recommendation: **A**, if the spike passes. B is the universal abstraction that costs most; C leaves third parties to
  write their own dialects.
- Default if unanswered: only the spike, after #685; nothing else is built.

**Frage j9h1 (CANON): What do other programs send to the connector? Answered A (customer, 2026-12-16).**
- A. RS274/NGC text, a LinuxCNC-spelled subset with at most four declared Curvyo extensions (laser power, logical outputs,
  tool change by need, header); the same program is typed inside the crate.
- B. NIST canonical machining functions as a typed JSON stream (loses canned cycles; a third party must convert its
  G-code).
- C. Plain RS274/NGC without extensions; lasers and outputs keep the dialect text.
- Recommendation and default: **A**.

**Frage w2m7 (SDCARD): Where does the dialect translation live, so that download for SD-card machines keeps working? Answered A (customer, 2026-12-16); 2026-12-17: in a repository of its own, `curvyo/machine-formats`).**
- A. One pure crate in the connector repository (MIT OR Apache-2.0), linked by the app (export, also offline) and by the
  connector (streaming). The moved code is relicensed like the connector under ADR 72h7.
- B. Only in the running connector; export through it or `curvyoctl`.
- C. It stays in Curvyo.
- Recommendation and default: **A**.

**Frage ph7q (REPONAME): Which repository is the connector's? Answered A (customer, 2026-12-16: "`curvyo/connector` no longer exists").** At the time of asking both `curvyo/connector` (ADR 72h7, 2026-12-14) and
`curvyo/machine-connector` (2026-12-15) exist and are empty.
- A. `curvyo/machine-connector`; ADR 72h7 gets an amendment; `curvyo/connector` is archived.
- B. `curvyo/connector` as decided; `machine-connector` is deleted.
- C. Both: the translator crate in `machine-connector`, the server in `connector` (more releases, more bumps).
- Recommendation and default: **A**, the newer name and his own words.

**Frage 2sqz (OUTPUTS): How do relays, PWM, lights and air reach the machine? Answered A with a correction (customer, 2026-12-16).**
His words, translated: `M62` to `M68` is one selectable possibility, but other relays and PWMs must also connect directly
to the connector; his laser cutter has no free relay, so he would plug a USB-HID relay into a Raspberry Pi. The connector
only calls a program as a hook, configurable; or `M62` to `M68`. Reading of the lead **(Proposal)**: a job names a logical
output; per machine each logical output is set to either a controller output (`M62` to `M68` on that controller) or a
connector hook (a program the connector calls, as the add-on hooks of ADR gy9m do); the connector ships no relay or PWM
driver of its own.
- A. Inside a job as `M62` to `M68` with logical outputs, mapped per machine to a controller pin, a coolant word or a
  connector hook; switching by hand outside a job is one protocol message.
- B. Only protocol messages; the connector switches at operation boundaries from a list beside the job.
- C. Only inside the job.
- Recommendation and default: **A**: synchronised with motion where the controller can, a hand switch otherwise.

**Frage ete8 (SCOPE-B): What does "everything" mean? Answered A (customer, 2026-12-16): all writers of all families move, the generators stay in Curvyo.** Three steps lie between a drawing and a machine: (1) the generator
makes moves from the document (CAM strategies, fills, tabs, stitch planning); (2) the writer turns moves into the machine's
language (a G-code dialect, HPGL, Ruida bytes, a stitch file); (3) the transport sends it.
- A. All writers of all families move (2 and 3 in the connector repository): Curvyo sends canonical moves for lasers, mills,
  plotters, Ruida-class lasers and, if it fits, embroidery; the generators (1) stay in Curvyo. Machine knowledge is in one
  place; Curvyo keeps CAM, tools and preview.
- B. The generators move too (1, 2 and 3): Curvyo sends shapes and operations, the connector does CAM. Preview, tool
  library and materials then need the connector or a second copy.
- C. Only the G-code writers (the earlier option v003 A).
- Recommendation: **A**, family by family, G-code first, each family only when its canonical moves need no more than a few
  declared extensions (embroidery is the doubtful one and is judged in the spike's write-up, not assumed).
- Default if unanswered: the spike covers G-code only; nothing else is decided.

**Frage mhd0 (WIRE): What does Curvyo itself send to the connector? Answered B (customer, 2026-12-17), against the recommendation: canonical text for everyone, Curvyo included.**
- A. Dialect text as today, written in the app by the shared formats crate. Canonical RS274/NGC text is only what
  foreign programs send; the connector translates it with the same crate. Four extensions, restart unchanged.
- B. Canonical text for everyone, Curvyo included: needs the fifth extension (raster), restart points finer than a
  block, and a smaller text.
- C. No text form at all for now: only the shared crate; foreign programs send dialect text as today.
- Recommendation: **A**. It keeps the gain (one place for all writers, an open input format) and drops what the spike
  showed to be costly.
- Default if unanswered: nothing is built.

**Frage zgx8 (MILL-RESTART): What happens to "Restart from line" for mill jobs until it can leave the material safely? Answered A (customer, 2026-12-17): the fix is built; until it is tried on a machine, restart is refused for mill jobs.**
- A. A fix now: before the travel the restart retracts straight up to the machine's safe height, and the spindle gets
  its spin-up dwell before the first cut. Until that is built and tried on a machine, B applies.
- B. Restart is refused for spindle jobs ("Restart is not available for mill jobs yet").
- C. Leave it as it is.
- Recommendation: **A**. Default if unanswered: nothing changes (C), because it changes accepted behaviour.

**Frage 3drq (CONFIG): Whose machine config does the connector translate with? Answered C (customer, 2026-12-17), against the recommendation: the connector owns the machine config; the app reads and edits it there.**
What the lead put to him and he agreed to: for a machine connected through a connector, the connector is the home of the
translation config, and the app reads and edits it there; the generators stay in Curvyo and read the values they need;
download runs without a connector, from the profile for a machine without one and from the app's copy for a connected
one, and when the machine is connected the connector's config wins; at the first connect the app offers its profile to
the connector once, in a slice of its own that changes accepted 3q0n behaviour; two clients on one machine see one
config, which is the reason for C. The rest is in "Machine config" and slice 1b, marked **(Proposal)**.
- A. The app pushes the config built from its machine profile to the connector, per machine. A foreign program then
  works on every machine Curvyo has set up, and on no other.
- B. Every job carries its config. A foreign program must know the change heights and the `S` maximum itself.
- C. The connector owns the config and the app edits it there (1n95 row 5's direction). Foreign programs work
  everywhere; this changes accepted behaviour and the profile.
- Recommendation and default: **A**; nothing is built before slice 1.

**Open questions of the 2026-12-23 revision.** The customer answered them in chat on 2026-12-23, and on 2026-12-24 for Frage 9xh5 (C). Frage 0faj is answered in his words
and moot, because the probe found the file run; nothing is left to confirm. Every answer is carried into the criteria above. Js0z
and 2xpa are the architect's ADR questions (`adrs.md`), stated here in the form that went to the customer. The options
not chosen stay listed as the record.

**Frage [fssz] (CTL-SEND): What does the new command `curvyoctl send <file>` do? Answered C (customer, 2026-12-23): there is no `send` command.**
Proposed meaning was: it puts the file into the connector's job list as a held job, as Send to machine in Curvyo does,
and never starts the machine.
- A. `curvyoctl send part.ngc` puts the file into the connector's job list and holds it; it never starts the machine.
- B. Same, and with `--start` it also starts the job (one more way to start a machine from a terminal).
- C. There is no `send` command; other programs and scripts talk to the connector directly.
- Recommendation was **A**. Answered 2026-12-23: **C**. S1-C35 to S1-C37 and `ux-notes.md` 1.8 are not built; step 7 of
  the slice order drops; a hand-written file reaches the connector through Send job... (Frage 0wpc B, S1b-C30).

**Frage [9xh5] (CONFIG-MEANINGS): What do the new operations of slice 1b mean? Answered 2026-12-24: C.**
- Move: copies this Curvyo's setup to the connector once, one press; nothing is deleted here.
- Keep the connector's: this Curvyo drops its differing values and takes the connector's.
- Use mine: replaces the config that every client of the connector uses with this Curvyo's (an armed button, two presses).
- `curvyoctl machine-config get` prints the stored config; `set -f <file> --base <hash>` replaces it, owners only.
- A. All four exist: Move, Keep, Use mine and the two terminal commands.
- B. Move, Keep and Use mine, but no terminal commands (the demo uses two Curvyo installs).
- C. Only Move and Keep. Consequence: if you edited a machine's setup while the connector was out of reach, the connector
  gets those edits only if you type them again after pressing Keep (hcqq is B).
- Recommendation was **A**. Answered 2026-12-24: **C**, the consequence accepted together with hcqq B. Use mine and the two
  terminal commands are not built (S1b-C8 not built; S1b-C12 and S1b-C19 as written above).

**Frage [hcqq] (OFFLINE-EDIT): May a connected machine's config be edited while the connector is out of reach? Answered B (customer, 2026-12-23).**
Today the Program lines and the change descriptions are edited offline (3q0n S3-C8, S7-C24, also in the browser build);
1b can take that away.
- A. No: while the connector is out of reach the setup rows are read-only ("Edit while connected to <connector>"; in the
  browser "Not available in the browser"), and export still works. To know a machine was moved, this Curvyo must
  remember it on this device (a stored "moved" mark; S1b-C18 would change).
- B. Yes, as today: you edit the copy offline, and at the next connect you see the difference once and pick (S1b-C16,
  S1b-C19).
- C. Yes, and Curvyo sends your offline edit silently on reconnect (it can overwrite another owner's newer edit).
- Recommendation was **A**. Answered 2026-12-23: **B**. No "moved" mark is stored (S1b-C18); the browser build's editing
  follows this answer (S1b-C16).

**Frage [vg4t] (PAGE-COPIES-FOLLOW): Do the page copies of a moved machine follow the connector's config by themselves? Answered B (customer, 2026-12-23).**
Answer A would have changed your answer Frage 434 C (ADR 0098 decision 5: page copies follow on local edits only); B
keeps it. Once a machine is moved, its config changes at the connector (another owner's Curvyo or a foreign program), not by a local edit.
- A. Yes: the page copies of a moved machine follow the connector's values by themselves, without the "Update n pages"
  offer for these rows and without an undo step.
- B. No, as answered in Frage 434 C: the pages keep their copy, and Curvyo offers "Update n pages" after the config was
  taken (S1b-C13); until you press it a page shows "Differs from profile" and Export writes the old lines.
- Recommendation was **A**. Answered 2026-12-23: **B**. The option A of adrs.md C22 is not built.

**Frage [0wpc] (CHANGES-1B): Three more changes to accepted behaviour in slice 1b: which stay? Answered B (customer, 2026-12-23).**
- Ctrl+Z on a moved machine's Program lines and Output format pick.
- The browser build's editing of those rows (follows hcqq).
- Send job... (a file from disk) with a file that begins with the E1 line.
- A. Nothing changes: Ctrl+Z undoes a setup edit by writing the old value back to the connector; Send job... sends the
  file as plain text, as today (the E1 line is a comment to the controller).
- B. Setup edits on the connector are not undoable (Ctrl+Z skips them); Send job... sends a file that begins with the E1
  line as a canonical job.
- Recommendation was **A**. Answered 2026-12-23: **B**. A connector write is no History step (S1b-C27); Send job... sends a
  file that begins with the E1 line as a canonical job and every other file as plain text as today (S1b-C30, S1b-C31);
  the browser build's editing follows hcqq B. This changes accepted behaviour on his word.
- Inherent in Frage w2m7 A, listed for the record: for a connected machine, send and export can differ by a dialect
  fix when the app and the connector link different releases of the crate (S3-C3).

**Frage [7c26] (LASER-SMAX): Which maximum scales a laser's `S` for a moved machine when the profile's maximum power and the controller's `$30` differ? Answered A (customer, 2026-12-23).**
- A. The controller's own maximum (`$30`): one value, no third copy; the laser output changes where profile and
  controller differ, and the machine-differences block shows it.
- B. The profile's maximum power, copied into the config at the move: the output stays as today. Consequence: the
  config's maximum and the profile's Max power can drift apart unseen, because the config keeps the copy from the move.
- Recommendation was **A**. Answered 2026-12-23: **A**. The config holds no maximum (S1b-C1, S1b-C21).

**Frage [0faj] (LINUXCNC-NEITHER): If `linuxcncrsh` can neither run a file nor take queued lines, does slice 1 still ship? Answered 2026-12-23 in his words: "LinuxCNC is mandatory. But the connector must be able to do it." Moot.**
Settled by the probe of 2026-12-23: LinuxCNC runs a file and takes queued MDI lines (see "Probe result"), so the
neither-case did not arise and the reading below decides nothing; nothing is left to confirm. The options and the
reading stay as the record.
- A. Yes: slice 1 ships without LinuxCNC jobs (new job format, GRBL, and `curvyoctl send` if you allow it); LinuxCNC
  follows later when a way is found.
- B. No: slice 1 waits until a way is found.
- C. A small Curvyo program on the LinuxCNC machine takes the job (a new piece of software and a new decision).
- Reading (the record; moot): A is ruled out (slice 1 never ships without LinuxCNC jobs); C is ruled out (no separate Curvyo
  program on the LinuxCNC host; the connector itself, which already runs on that host for settings per rgmg decision 6,
  must run the job). So if `linuxcncrsh` can do neither, slice 1 waits (B) while the architect finds another way inside
  the connector and the lead puts it to the customer. With fssz C the slice-1 demo is the LinuxCNC job alone, so the old
  path "neither demo: no PR, ask again" becomes "the slice waits".

**Frage [js0z] (FORMATS-LICENCE): Under which licence, and with which history, does `curvyo/machine-formats` publish the moved writers? Answered A (customer, 2026-12-23).**
- A. Free for anyone under MIT or Apache-2.0 (as the connector), with the full history of the moved files: commit messages
  and author e-mail addresses become public, and your written consent as the only human author is recorded.
- B. The same free licence, as one fresh first commit with no history.
- C. The same licence as Curvyo (AGPL-3.0-or-later); then the connector, which is more permissive, could not use it
  without becoming AGPL too.
- D. Free under Apache-2.0 only, otherwise as B.
- Recommendation was **B**. Answered 2026-12-23: **A**. `curvyo/machine-formats` is MIT OR Apache-2.0 with the full
  history of the moved files (git filter-repo). His answer of 2026-12-23 is recorded as the written consent of the only
  human author that commit messages and author e-mail addresses become public. The cut stays its own `chore/` PR after
  slice 1; the lead shows him what will be published before the first push, because it cannot be taken back. Until
  then the crate is a workspace member under AGPL.

**Frage [2xpa] (CONFIG-RESET): Does Reset of the connector delete the stored machine config? Answered B (customer, 2026-12-23).** The file
lives in the connector's state directory beside `service.json` (decided: a `connector.toml` table is ruled out, a member
must read it).
- A. Reset deletes it; the owner's Curvyo offers Move again at the next connect, and a job from another program is
  translated with the controller's defaults until then.
- B. Reset keeps it: heights and safety values survive a re-pairing.
- Recommendation: **B**. Answered 2026-12-23: **B** (S1b-C28).

**Frage [vd22] (KEYS): Send for a page whose dialect the connected controller does not take (for example a grblHAL page on a GRBL 1.1 controller, whose text holds G81/G98/M6 that GRBL 1.1 refuses mid-job with error 20).** (2026-12-25)
- A. Send is greyed "This connector's controller does not take this dialect" (built).
- B. Send stays enabled as before this slice.
- Recommendation: **A**. Answered 2026-12-25: **A**. It changes accepted behaviour (Send was enabled) and is listed in
  "Accepted behaviour this story changes" and in the PR.

**Frage [r4q1] (FALLBACK): A moved machine's job that the connector's config cannot express (a tool change raised over a fixture, a changed change height or spin-up, a laser job that homes first or has reference marks, a multi-tool job with a plate on the workpiece and no stored touch point (scenario D)).** (2026-12-26)
- A. It is sent as before, as finished dialect text from this Curvyo's copy; nothing tells the operator (built first).
- B. Send is refused with the cause named.
- C. It is sent canonical and the part the config cannot say is dropped.
- Recommendation and default was **A**. **Answered 2026-12-26, in the customer's words (translated): "That should not exist. If it
  cannot be expressed canonically we need a fitting extension."** So none of A to C: no fallback. What canonical text and the
  config cannot say gets an extension (E6 to E8 and two config fields, S1b-C32 to S1b-C36; architect C25, ADR x7wr decisions 9
  to 12, ADR bw87's note of 2026-12-26). S1b-C20's fallback is gone, scenario D sends E7, and the cost is canonical version 2:
  an older connector refuses such a job by name and the app greys Send beforehand.

**Frage [ndek] (COPYDIFF): Send to machine while this page's copy differs from the connector's setup (after "Keep the connector's" and before "Update n pages", or while the block of S1b-C19 stands).** (2026-12-26)
- A. Send is greyed until the page is updated, with the cause named (built).
- B. Send goes out canonical and the checks (change route, safe Z, fixtures) run on the connector's setup.
- C. Send goes out with the connector's setup while the checks ran on the page's copy (the first build).
- Recommendation and default: **A** (2026-12-26). **Answered 2026-12-26: A (as built).** The checks and the text then always come from one setup. A narrows S1b-C13's
  sentence "Send uses the connector's config: the connector wins" and is listed under "Accepted behaviour this story changes"
  (Send was enabled).

**Decisions of the product owner (Proposal; each was a Frage and is now reported in the PR):**
- **Decision 8g5t (LINUXCNC-CONTINUE):** Continue job works on LinuxCNC in slice 1: the connector writes an entry file
  and runs it from its first line (ADR 3vpj decision 9; never `set run <n>`, queued MDI not chosen), so the grey-out fallback applies only if the Simulator run of
  S1-C34 fails (then the row is greyed "Not for LinuxCNC yet" and Continue follows as a fix/ PR). It adds no behaviour
  that exists today.
- **Decision z3bf (LINUXCNC-LASER):** LinuxCNC takes spindle jobs only; a laser job is refused with `ModeMismatch`
  (S1-C28). The laser `S` scale on LinuxCNC is unverified and out of scope.

## Probe result (step 0, 2026-12-23)

The `linuxcncrsh` probe ran against LinuxCNC 2.9.9 in the simulator of `curvyo/machine-simulations` (log:
`target/machine-simulations/probe-linuxcncrsh.log`; scripts `target/machine-simulations/probe/scripts/`). No code
changed. Verified unless marked.

- **File run works.** Session: `hello EMC connector 1.0`, `set enable EMCTOO`, `set verbose on`, `set mode auto`,
  `set open <absolute path>` (a path outside the config directory is fine), `set run`; the program ends at X0 Y0.
  **Trap:** an ACK only means "received". `set open` of a missing file is ACKed, `get error` then says "Unable to open
  file", and the next `set run` runs the OLD program. A G-code error shows only in `get error` after the run ends IDLE.
  So before `set run` the connector drains `get error` to `ERROR OK`, sends `set open`, then requires `ERROR OK` and
  `get program` equal to its own path; after the run it reads `get error` too.
- **Queued MDI works.** `set mode mdi`, then `set mdi G1 ...` lines are queued and blended (no stop at line boundaries);
  60 lines pipelined in one write were all ACKed, paced about 0.1 s each, so the ceiling is about 10 lines per second
  (1 mm lines sent one by one starved). Each line needs its own `F`. Refusals: `set mdi` in auto mode, `set mode mdi`
  while a file runs; `set mode auto` while MDI moves drops the queue. No per-line progress in MDI.
- **Executing line.** `get program_line` gives the 1-based physical line of the opened file (sampled about every 0.45 s);
  in non-motion blocks it stays at the last motion line; after abort or E-stop it jumps to the read-ahead line or 0, so the
  connector keeps the last sample taken before IDLE.
- **Tool change wait is not visible** in `linuxcncrsh` (status RUNNING, line before the `M6`, old tool, no error); only HAL
  shows it (`iocontrol.0.tool-change` TRUE, `iocontrol.0.tool-prep-number` the tool). `set pause` and `set resume` work
  during the wait, and the wait stays until the changer answers. An `M6` for the loaded tool does not wait.
  **Decided (lead, 2026-12-23, Proposal):** the connector reads `iocontrol.0.tool-change` with `halcmd getp` on the host,
  read-only, and never infers the wait from the job text; without a working `halcmd` the job shows Running and S1-C31
  is reported as not met on that host (S1-C31, ADR 3vpj decision 9).
- **Pause, resume, abort.** `set pause` decelerates (about 2 mm past), PAUSED, position held; `set resume` continues the
  same line; `set abort` stops at once, IDLE, mode stays AUTO, the file stays open; a plain `set run` then restarts from
  line 1. IDLE does not tell finished from aborted, E-stopped or failed: check `get error`, `get estop`, `get machine`.
- **Machine on is somebody else's job (S1-C42).** From a cold start (ESTOP ON, MACHINE OFF) or with the machine off,
  every command from `set mode` on, `set abort` included, answers NAK with no reason, and `get error` stays `ERROR OK`.
  The cause is read with `get estop` and `get machine`. `set machine on` during E-stop is ACKed and does nothing.
  **Not tested:** homing (the simulator's ini has `NO_FORCE_HOMING = 1`); real configs usually need homing before AUTO
  and MDI run. **Decided (architect, Proposal):** a not-homed refusal surfaces through the `get error` text like any
  other refusal, so the job ends with LinuxCNC's own words; no extra criterion in slice 1 (S1-C42, ADR 3vpj decision 9).
- **One enabled session at a time.** Another client's `set enable` silently takes control and the connector's next
  `set` gets NAK: the connector treats a NAK as "lost control" as well as "machine off" and re-checks. Not verified (read in
  `emcrsh.cc`): errors are one global queue, one `get error` pops one, so a second reader can take an error away. Without `set verbose on` a successful
  set answers only with its echo, so the connector sends it.
- **Other ways in** (moot for running jobs, file run and MDI both work): `halcmd` on the host (verified for iocontrol
  pins; used read-only for the `M6` wait only, S1-C31), the Python
  `linuxcnc` module (documentation), libnml over FFI (documentation; GPL-2.0 code and `unsafe`, so an ADR and the
  customer's licence decision).

## Out of scope (concept, still holds)

- Generators, materials, tools, test grids and anything of the document in the connector (1n95 stands).
- HPGL, GPGL, embroidery, Ruida, Epilog, xTool spelled as RS274/NGC, or one job type for several families; a machine
  trait or universal abstraction (§6). Their **writers** are in scope (Frage ete8 A, slice 5); their language is not.
- `M66` and any other input wait inside a job; an output that a hook must switch in the middle of a move.
- Translation between dialects of pass-through text; a restart model on the canonical program.
- G-code import into the editor; macros, O-words, variables, subroutines; camera functions in G-code (785t).

## Not verified

- **Slice 2b (all of it, Proposal):** whether a real grblHAL applies a pin word (`M62`/`M63`/`M64`/`M65`/`M67`/`M68`) at once
  while a job is in a feed hold or a tool-change hold, or queues it behind the held planner (S2b-C11: the virtual GRBL applies
  it; the answer shown is the controller's); whether a pin keeps its level after an alarm or a reset (S2b-C8: the controller's);
  whether `M62`/`M63` on a pin is exactly synchronised with the first move of an operation on every board. Read for this section:
  `addon/hand.rs`, `hub/addons.rs`, `addon/marker.rs`, `operations/air_flow.rs`, `features.rs`, ADR 57jb as C28 reports it, the
  guide's "Hooks without hardware". Not read: the formats crate's source at v0.1.0 (the architect checks whether a
  change is needed), the mill operation option place in the editor.

- **Slice 4 (all of it, Proposal):** every Smoothieware, FluidNC and Marlin laser word the three tables use (`M3`/`M4`/`M5`,
  `M3 I` inline power, the `S` scale and its assumed maximum, `$H` or `G28` homing, `M8`/`M9`, whether FluidNC answers `$30`, whether
  Smoothie has a constant power mode) is taken from the vendors' documentation and run only against the virtual GRBL and
  `smoothie_virtual`; no board was used and no Marlin double exists. The code read for this section: `laser/mod.rs`,
  `laser/grbl.rs`, `gcode/config/laser.rs`, `canonical/translate.rs`, `machine_db/default_key.rs`, `canonical/family.rs`,
  `canonical/intake.rs`, `machine_profile.rs` (OutputFormat), `virtual_smoothie/run.rs`. Not read: how the editor's Output format
  pick and the laser profile record are versioned (the architect decides the step), and how the connector decides GRBL against grblHAL
  from the banner (whether a FluidNC banner is read as the GRBL family).
- **Slice 3 (all of it, Proposal):** every Smoothieware and RepRapFirmware word the slice relies on (`ok` and buffer behaviour of
  Smoothie's stream, `abort`, `suspend`, `M600` and `M601`, `G4 S`; Duet's `rr_upload`, `rr_download`, `rr_model`, `M32`, `M24`,
  `M25`, `M0`, `M226`, `state.status`, `move.axes[].homed`, `M453`) is taken from the vendors' documentation and run only against
  the two virtual controllers written for it; no board and no vendor simulator was used. Whether Smoothie's `ok` follows the
  motion (the outputs refusal), whether the Duet's `M0` stops a running file cleanly, and whether `stop.g` runs are open.
- LinuxCNC `canon.hh` (404 at the given path, not read). NIST v3 lists and section numbers are from the PDF outline only.
- Inferred, not read: NIST expands canned cycles into feeds (chapter 4 has no cycle function); v3 has no `M62` to `M68`
  (section 3.6 lists none; Table 7's body not seen).
- The `G98` rule ("the Z before the first hole of the cycle, or `R` if higher") is from memory of the LinuxCNC docs,
  not read in this revision; that Curvyo's generator stands at its safe height before every cycle is not read either.
- Where the spike's 340 KB comes from (numbers, repeated `F` and `S`, or full axis words) is not broken down; the size of
  the canonical text under the new number spelling is not measured, and no raster text size was reported. R3's bounds
  are set, not measured.
- That the raster generator's stretches of an angled line lie within 1 µm of one straight line (E5).
- That a program other than Curvyo sends dialect-text jobs to the connector today (`curvyoctl` has no send; ADR e7py is
  Proposed); ADR C5 keeps the input either way.
- (Settled by "Probe result" of 2026-12-23: `linuxcncrsh` runs a whole file; Continue writes an entry file, never
  `set run <n>`; ADR 3vpj decision 9.) How LinuxCNC takes a job over `linuxcncrsh` is no longer unknown.
- That every dialect table writes `M4` and `M7` in spindle mode; a table that lacks one refuses the block.
- What a controller output does on alarm, reset or a lost link, per controller and board.
- That `G4 P0` and its `ok` mean "every earlier move is finished" on any controller but GRBL (for GRBL: ADR gy9m).
- The review of 2026-12-16 is a second reading, passed on by the customer; its two code findings were checked on main
  (`rules.rs`, `writer.rs`, `modal.rs`, `machine/restart.rs` exist as it says), nothing more.
- Per board: grblHAL `M62` to `M68` and native `M6`; controller words beyond today's dialect files; laser `S` scale on
  LinuxCNC; the background notes' firmware claims (Redline `T31 M6`, MASSO laser mapping).
- Machine config (Frage 3drq C), checked in code on 2026-12-17: `message.rs` (`GetAddons`, `GetServiceTasks`,
  `GetConfig`, `ApplyConfig`, `WriteSettings`' `file_base`, `ControllerSettings`), `access.rs` (`GetConfig` is an
  owner's; `GetServiceTasks`, `GetAddons` and `MarkServiceDone` any paired client's), `config.rs` (one controller per
  `ConnectorConfig`, `CONFIG_FORMAT` 10, `needed_format`, `deny_unknown_fields`) and `admin.rs` (roles owner and
  member). Not checked:
  - which profile fields the CNC and laser generators and the editor read today, and so whether the split of "What
    the app reads" is complete (taken from the 3q0n criteria and ADRs hg07, 5r7c, qyhc, not from the code);
  - how a page copy follows the profile record (ADR 0039 not read), and whether a record field can be made read-only
    per machine without a record format step;
  - how the app writes `connector.toml` from the profile (`launch.rs` read only at its head, ADR 0107 not read), and
    whether a profile names its connector in a way that can say "connected machine";
  - how 0177 (Draft) keys machines in messages, so the machine key of the new messages is a placeholder;
  - how `service.json` handles its formats 1 and 2 (only its doc comment read);
  - whether LinuxCNC, Smoothie and Duet report travel and an `S` maximum through `SettingsRead` (their file sources);
  - whether 3q0n's Change height of S4c-C7 is the work-Z value of D25 that stays in the profile.

- **Revision 2026-12-23 (product owner), read in code or specs:** `hub/stop_only.rs` and `controller.rs` (LinuxCNC stop-only),
  `message.rs` (`SubmitJob`, `Dialect`, `RejectReason`, `SubmitChangePlan`, `SubmitJobMap`), `job_map.rs`,
  `curvyo-connector-ctl/src/args.rs` (no `send`), `specs/x0k2` slice 1 criteria and the head of `turn.rs` on
  `story/continue-job-and-machine-database` (PR 752), `specs/cac8` slices 1 to 4, `specs/3q0n` criteria named above. **Not
  verified there:** the rest of PR 752; that `story/continue-job-and-machine-database` equals PR 752's head; how
  `linuxcncrsh` reports a pause at `M6` (probe: it does not, see "Probe result"; S1-C31 reads HAL instead) and whether `set run <n>` rebuilds the modal state (S1-C34); whether
  Welcome or a capability list can carry the crate tag and dialect keys (S1-C38); that the machine database's entries hold no dialect key (read on PR 752 by the architect, S1b-C24); the LinuxCNC `S` scale for lasers (Decision z3bf); how an older connector answers a
  `SubmitJob` whose format word it does not know (decided in ADR 3vpj: `Malformed`, S1-C23; not run); that Frage 8dpk has no file in
  `specs/` (it is recorded in ADRs rgmg and xc9v only); whether the editor's `can_send` is true for the controller kind
  `linuxcnc` today (S1-C29 asks for it); that `curvyo/machine-formats` has CI and a releasable first tag (it is empty).

## Links

- Specs: `1n95`, `3q0n` (PR #685), `785t` (PR #697), `0161`, `t049`, `qg91`, `0177`, `zxzg`. ADRs: 0035, 0039, 0064, 0071,
  0097, g7d3, gy9m, 72h7, 5wxg, e7py, hg07, 5r7c, qyhc, rgmg; per-feature notes in [adrs.md](adrs.md).
- External: https://linuxcnc.org/files/RS274NGCv3.pdf (NIST IR 6556), https://linuxcnc.org/docs/html/gcode/m-code.html,
  https://github.com/grblHAL/core/wiki/Additional-G--and-M-codes, https://github.com/curvyo/machine-formats,
  https://github.com/curvyo/machine-connector, https://github.com/curvyo/machine-database.
