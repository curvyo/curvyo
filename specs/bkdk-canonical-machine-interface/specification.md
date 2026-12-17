# Canonical machine interface: one G-code language into the connector, dialects in one place

Status: Draft (concept 2026-12-15; spike 2026-12-17; revised 2026-12-17 for Frage mhd0 B: canonical text is the one wire format; nothing is built before slice 1)
Priority: Could (Should once a second live G-code controller kind is scheduled)
Origin: Customer, 2026-12-15 ("only an idea for now: plan it in theory, refine it, play it through, carry it out later if it fits"). The measurements are the architect's; every design choice below is **(Proposal)**.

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
  crate and streams the dialect text. The app translates with the same crate for download, without the connector.
- Dialect text stays accepted as a second input, for files people already have (ADR C5).
- Restart stays on the dialect text the controller was sent, with today's logic; the canonical program names the
  blocks (see "Resume").

Order:
1. The debts the spike found are paid first ("Debts before slice 1"), as commits on slice 1's branch.
2. Slice 1 lands the canonical wire together with the first non-GRBL controller that takes jobs (LinuxCNC per Frage
   8dpk). On the GRBL family the translator writes today's bytes, so the canonical wire alone shows nothing in the demo
   (CLAUDE.md §4).
3. The other families follow one at a time, each when a machine of that family is scheduled. Cameras stay with 785t.

The spike passed K1 and K2: the writers extract byte for byte. K3 to K5 hit; after Frage mhd0 B they are no reasons to
stop but the requirements R1 to R3 that slice 1 must meet.

## What lives where (target)

| Part | Holds | Does not hold |
|---|---|---|
| App (family `-core` crates, editor) | generators: document, operations, toolpaths, raster rows, tool runs → a **canonical program**; the profile as the maker's intent; preview drawing | dialect words, tool-change style, which output drives the air pump |
| Formats crate (`curvyo/machine-formats`, crate `machine-formats-core` **(Proposal)**, `forbid(unsafe_code)`, wasm32; ADR at slice 1), one module per family **(Proposal)**: `gcode` first, later `hpgl`, `gpgl`, `ruida`, `embroidery` | per family its job type and its writers. For `gcode`: the canonical program type, its text form (writer and parser), the dialect tables (12 CNC tables, 2 laser formats), the change strategies, the frame writers, translation canonical → dialect text with a **line map**, the subset's checks | I/O, the document, materials, tools as a library, anything of a family's generator, a type shared between families, UI texts |
| Connector (`-core`, `-io`, `-server`) | streaming, modal state and restart on the sent dialect text, tool-change guide at run time, outputs and hooks, frames from a frame intent (1n95 row 6), cameras (785t) | dialect tables of its own (it calls the crate) |
| Machine database | per machine: controller kind, dialect key, tool-change kind, outputs present (data with source) | code |

Translator inputs: the canonical program; a **job tool table** beside it (number, description, speed), as a
controller's tool table sits outside the program; a **machine config**, data of the formats crate and never a Curvyo
document type: the dialect key, the tool-change strategy and its numbers, the logical output map, the laser `S` maximum,
the maker's header and footer lines, "home first" (`$H`), the safe height for tool changes, the peck re-entry.

Dialect keys name one writer each: `mill-<dialect>` (12, e.g. `mill-grbl`, `mill-linuxcnc`), `laser-grbl` and
`laser-grblhal`. Bare `grbl` meant two writers and is not a key.

**Open: whose machine config the connector translates with.** With mhd0 B the connector translates Curvyo's jobs, but
the config's values (header lines, heights, `S` maximum) are the maker's intent in the app's profile (1n95). Proposal:
the app pushes the config it builds from the profile to the connector for each machine; the connector stores it and
uses it for every job to that machine, Curvyo's and foreign; a job carries no config. A question for the customer is
proposed to the lead.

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
- The text form is an RS274/NGC subset in the LinuxCNC spelling. Each instruction is one source block (a raster line is
  its marker and its stretch blocks), so both forms share the block index. A written program parses back equal; foreign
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

**Declared Curvyo extensions.** Places where the text means something RS274/NGC does not say. Five; the list is closed
(R1).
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

**Resume (Proposal after the spike's K4).** Restart works on the dialect text the controller was sent, with today's
logic. The canonical program only names the blocks. Four things are kept apart:
- **Source block:** the index of the instruction in the canonical program. It is the instruction id.
- **Output line:** a line the controller was sent. The translator returns a map from output line to source block
  (today's `move_lines` does this for CNC). It shows which operation a line belongs to and keys the change plan.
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
  job's safe height; until that fix is built and tried, restart is refused for mill jobs (Frage zgx8 A).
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
| **A. Pure formats crate, linked by the app and the connector (chosen, Frage w2m7; own repository `curvyo/machine-formats`)** | yes, in wasm as today | yes | a release there per dialect fix and a bump in app and connector; the moved code is relicensed (sole human author plus AI co-authors on `cnc-core/src/gcode` and `laser-core/src/job_write*`, checked 2026-12-15, as ADR 72h7 decision 3) |
| B. Translator only in the running connector; download through it or `curvyoctl translate` | no: a maker with an SD-card machine needs a connector to export | yes | breaks today's Export job file offline (R-SYS-002) |
| C. Writers stay in Curvyo (1n95 as is) | yes | no: a third party writes its own dialects, and every new controller is written in the app | none now |

A downloaded file is dialect text, written in the app from the typed program; canonical text never reaches a controller.

**Versions.** The same code is linked into two programs, so three things can be of different age: the formats crate in
the app, the one in the running connector, and the machine database. Each has one number:
- the **canonical form**: the `1` of the header line E1; a new instruction or extension raises it;
- the **formats crate**: its release tag, which the app and the connector each pin (as Curvyo does for vectrace) and
  the connector reports in `Welcome`; a dialect fix is one PR there and one bump in each of the two;
- the **machine database**: its `schema` (1n95, ADR 5wxg), synchronised by release.

A machine entry names its dialect by key. An app whose linked crate does not know the key, or a connector that does not,
says so and writes nothing: "This machine needs a newer Curvyo" (or connector) at export and at send. It never falls back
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
| Curvyo and third parties send one format; the connector decides the strategy where the machine is known | The tool-change plan of #685 is keyed to lines of the sent text; it must be keyed to blocks |
| Machine words leave the app: header lines, change strategy and output map are machine config | The machine config is a schema that app and connector share, and the connector needs the maker's copy (open point above) |
| | Every job is parsed and translated in the connector before it streams (R3 bounds the cost) |
| | Restart stays per controller kind on dialect text: a modal reader per kind that takes jobs |

## Requirements for slice 1 (after Frage mhd0 B)

These replace the spike's K3 to K5. Each is checked by a test in slice 1. A miss goes to the customer with the measured
number before slice 1's PR is opened; it is never passed silently.

| # | Requirement | Measured on |
|---|---|---|
| R1 | The extensions are E1 to E5. A sixth goes to the customer with the list and the reason before it is built | the parser refuses any other `(curvyo ...)` comment |
| R2 | For every interrupted output line, the restart is at today's `restart_line` with today's state, or refused where today refuses. One exemption: a line inside a tool change or a probe restarts before that change, because an interrupted change or probe is never assumed done | the spike's three fixtures (`two_parts`, the tool-change job, the grey raster) and a described tool-change job, on the virtual GRBL |
| R3 | The canonical text is at most 1.2 times the dialect text sent today, and build + write text + parse + translate take at most 10 ms thread CPU time for `cnc_grbl_adaptive` and 1 ms for the grey raster, in a release build | `cnc_grbl_adaptive` (dialect text 128 KB) and `raster_grey_m4`, the spike's two cost fixtures |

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

Prerequisites: #685 merged (done); the spike (done); Fragen v003, j9h1, w2m7, ph7q, 2sqz, ete8 and mhd0 answered; 1n95
slice B (version negotiation, so a new job format is an additive minor). 1n95 slice D (the connector's own repository) is
no longer one: the formats crate has a repository of its own, and the connector can pin it wherever it lives.

1. **A CNC job runs on LinuxCNC** (per 8dpk; the `linuxcncrsh` link of #685 gains jobs). The demo is a CNC job sent from
   Curvyo to LinuxCNC, held at a tool change and restarted after a Stop. Moving the writers and the canonical wire alone
   are invisible, so they are not PRs of their own (CLAUDE.md §4). They come as milestones on this one branch:
   - the formats crate's first release in `curvyo/machine-formats` (ADR for the repository and the crate), with the 12
     CNC and 2 laser writers, the typed program, the text form with E1 to E5 and the three debts paid; export, preview
     line map and send go through it, byte for byte except the listed comments;
   - the job format `rs274ngc` (1n95 slice E's format names): from now on the app sends canonical text to every G-code
     controller and the connector translates it; GRBL controllers receive today's bytes; R3 is measured;
   - the machine config reaches the connector (as the customer decides the open point); `SubmitChangePlan` names blocks;
   - restart on the sent dialect text with the block map and the change exemption; R2 on the virtual GRBL;
   - LinuxCNC takes jobs: the link, its modal reader for restart, its "motion complete" function;
   - `curvyoctl send part.ngc` (a hand-written LinuxCNC-style file) to the virtual GRBL and to LinuxCNC.
2. **Outputs.** Logical outputs (`M62` to `M65`, `M67`, `M68`) with their timing class and safe value; the air pump
   re-expressed through them (old markers still accepted); one relay or light on a hook, switchable by hand in the
   Machine pane.
3. **Smoothie and Duet jobs**, each as one more dialect and link, in 8dpk's order.
4. **Further G-code laser dialects** (Smoothie, FluidNC, Marlin-like) as dialect tables, when a laser of that kind is
   scheduled (1n95's RayForge idea, in the crate).
5. **The other families' writers** (Frage ete8 A), one slice per family, each with a machine of that family the customer
   can try: plotters (HPGL, GPGL, CutCutGo) with their first live plotter; Ruida, Epilog and xTool as 1n95 slices H to
   J, written in `curvyo/machine-formats` from the start; embroidery only if moving it gains something.

## Relation to other specs

**1n95** (`specs/1n95-open-machine-connector`):
- What stands: the target split; generators stay in the app; the profile is the maker's intent; slices A to J; ADRs
  5wxg and e7py; the RayForge rules; row 6 (frame intent), which this concept uses for frames.
- What this concept supersedes, as edits to make in 1n95 when slice 1 starts (not made here):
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
- The change guide's rows come from the crate's typed steps; `SubmitChangePlan` names blocks, not lines: a minor
  addition in slice 1.
- The grblHAL native `T<n> M6` stays unverified, as #685 says; E4 lets the config choose host-managed until it is
  verified.

**785t** (PR #697): see point 4. No camera word in G-code.

## Customer questions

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

**Frage 3drq (CONFIG): Whose machine config does the connector translate with? Open (asked 2026-12-17).**
- A. The app pushes the config built from its machine profile to the connector, per machine. A foreign program then
  works on every machine Curvyo has set up, and on no other.
- B. Every job carries its config. A foreign program must know the change heights and the `S` maximum itself.
- C. The connector owns the config and the app edits it there (1n95 row 5's direction). Foreign programs work
  everywhere; this changes accepted behaviour and the profile.
- Recommendation and default: **A**; nothing is built before slice 1.

## Out of scope

- Generators, materials, tools, test grids and anything of the document in the connector (1n95 stands).
- HPGL, GPGL, embroidery, Ruida, Epilog, xTool spelled as RS274/NGC, or one job type for several families; a machine
  trait or universal abstraction (§6). Their **writers** are in scope (Frage ete8 A, slice 5); their language is not.
- `M66` and any other input wait inside a job; an output that a hook must switch in the middle of a move.
- Translation between dialects of pass-through text; a restart model on the canonical program.
- G-code import into the editor; macros, O-words, variables, subroutines; camera functions in G-code (785t).

## Not verified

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
- How LinuxCNC takes a job over `linuxcncrsh` (a whole file with its own run-from-line, or streamed blocks); it decides
  the size of LinuxCNC's modal reader and restart in slice 1.
- That every dialect table writes `M4` and `M7` in spindle mode; a table that lacks one refuses the block.
- What a controller output does on alarm, reset or a lost link, per controller and board.
- That `G4 P0` and its `ok` mean "every earlier move is finished" on any controller but GRBL (for GRBL: ADR gy9m).
- The review of 2026-12-16 is a second reading, passed on by the customer; its two code findings were checked on main
  (`rules.rs`, `writer.rs`, `modal.rs`, `machine/restart.rs` exist as it says), nothing more.
- Per board: grblHAL `M62` to `M68` and native `M6`; controller words beyond today's dialect files; laser `S` scale on
  LinuxCNC; the background notes' firmware claims (Redline `T31 M6`, MASSO laser mapping).

## Links

- Specs: `1n95`, `3q0n` (PR #685), `785t` (PR #697), `0161`, `t049`, `qg91`. ADRs: 0035, 0064, 0071, 0097, g7d3, gy9m,
  72h7, 5wxg, e7py; per-feature notes in [adrs.md](adrs.md).
- External: https://linuxcnc.org/files/RS274NGCv3.pdf (NIST IR 6556), https://linuxcnc.org/docs/html/gcode/m-code.html,
  https://github.com/grblHAL/core/wiki/Additional-G--and-M-codes, https://github.com/curvyo/machine-formats,
  https://github.com/curvyo/machine-connector, https://github.com/curvyo/machine-database.
