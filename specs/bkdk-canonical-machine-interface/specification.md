# Canonical machine interface: one G-code language into the connector, dialects in one place

Status: Draft (concept, 2026-12-15; nothing buildable. A spike decides first, after PR #685 merges; Fragen v003, j9h1, w2m7, ph7q, 2sqz open with defaults)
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

Three facts drive the verdict:
- The dialect layer is small and already table-driven.
- Resume already works on text today, without any typed stream.
- Only the GRBL family takes jobs (#685 links LinuxCNC, Smoothie and Duet for settings and Stop only), so for a streamed
  job "translation" would be the identity today.

## Verdict (Proposal)

> Customer, 2026-12-16 (Frage ete8 A): the target is wider than this verdict. The writers of **all** families move
> (lasers, mills, plotters, Ruida-class lasers and, if it fits, embroidery), family by family, G-code first; the generators
> stay in Curvyo. The sections "Families outside the canonical form" and "Slices" below were written before this answer
> and are to be revised after the spike, which still covers G-code only and judges embroidery in its write-up.

**Do part of it, in stages, and only if the spike passes.**
1. Keep the job **generators** (document to moves) in the app, as 1n95 decided.
2. Move the **writers** (moves to dialect text) into one pure, wasm32-buildable crate in the connector repository. The app
   links it for export, download and preview; the connector links it for streaming. One place, two callers.
3. Build all of it together with the first non-GRBL controller that takes jobs (LinuxCNC per Frage 8dpk; its link exists
   since #685). Until then, canonical text on the wire adds a parse step and buys nothing.
4. Plotters, embroidery, Ruida, Epilog, xTool and cameras stay outside the canonical form.

Don't do it if a kill criterion hits or no second G-code controller ever takes jobs: then it is two-repository churn for
2,500 lines that work today.

## What lives where (target)

| Part | Holds | Does not hold |
|---|---|---|
| App (family `-core` crates, editor) | generators: document, operations, toolpaths, raster rows, tool runs → a **canonical program**; the profile as the maker's intent; preview drawing | dialect words, tool-change style, which output drives the air pump |
| Translator crate (connector repo, `forbid(unsafe_code)`, wasm32; name and ADR at slice 1) | the canonical program type, its text form (writer and parser), the dialect tables (12 CNC tables, 2 laser formats), translation canonical → dialect text with a **line map**, the canonical subset's checks | I/O, the document, materials, tools as a library, anything of a family's generator |
| Connector (`-core`, `-io`, `-server`) | streaming, modal state and restart on the canonical program, tool-change strategy at run time, outputs and hooks, cameras (785t) | dialect tables of its own (it calls the crate) |
| Machine database | per machine: controller kind, dialect key, tool-change kind, outputs present (data with source) | code |

Translator inputs: the canonical program (header text as comments, styled by the dialect table); a **job tool table**
beside it (number, description, speed), as a controller's tool table sits outside the program; a **machine config**, data
and never a Curvyo document type (dialect key, tool-change strategy and numbers, logical output map, laser power scale).

## The canonical form (point 1)

**Level.** Use RS274/NGC **input blocks**, not the NIST canonical machining functions. Chapter 4 of NIST RS274NGC v3 is the
interpreter's *output*. Its outline (verified, section 4.3) lists `STRAIGHT_TRAVERSE`, `STRAIGHT_FEED`, `ARC_FEED`, `DWELL`,
`STRAIGHT_PROBE`, spindle, `SELECT_TOOL`, `CHANGE_TOOL`, `USE_TOOL_LENGTH_OFFSET`, `FLOOD_ON`, `MIST_ON`, `PROGRAM_STOP` and
`PROGRAM_END`. It has **no canned-cycle function**, while the input language has G81 to G89 (section 3.5.16). Six of the
12 dialects (grblHAL, LinuxCNC, Mach3, Mach4, Masso, UCCNC) are written today with `G98 G81/G83`, the other six with
expanded moves. A stream at the CMF level would lose the
cycle, so the translator could no longer write it. The input level keeps the cycle, and expanding it is easy; recovering it
is not.

**Form (Frage j9h1).** Two forms of one program:
- a typed program in the crate: blocks of typed words;
- an exact text form: an RS274/NGC subset in the LinuxCNC spelling, which round-trips byte for byte.

The app builds the typed program in process, so there is no parse step. A third-party program sends text.

**The subset.**
- `G0 G1 G2 G3`, `G4 P` (seconds), `G17`, `G21`, `G90 G91`, `G91.1`, `G94`, `G54` to `G59`, `G40`, `G43`, `G49`, `G64 P`,
  `G80`, `G81`, `G83`, `G98`, `G38.2`, `G10 L20`.
- The canonical preamble is `G21 G90 G17 G94` only. Today's `G40 G49 G80` and `G64 P0.01` (LinuxCNC, Masso) come from
  those dialect tables. A `G64` sent to a dialect without it is dropped with a warning.
- `M0 M1 M2 M30`, `M3 M4 M5` with `S`, `T<n> M6`, `M7 M8 M9`, `M62` to `M68`, comments in parentheses.
- Everything else is refused with its line, never dropped silently: O-words, variables, expressions, subroutines, `M100`
  to `M199`.

**Declared Curvyo extensions.** At most four; more is kill criterion K3.
- **E1** A header line `(curvyo canonical 1)`.
- **E2** Laser: `M3` means constant power and `M4` dynamic power, as in GRBL laser mode. `S` is per mille of the
  machine's maximum, and the translator scales it to the controller's `S` range. NIST has no laser concept.
- **E3** `M62` to `M68` take **logical** output numbers, which the machine config maps (point 4).
- **E4** `T<n> M6` means "this tool next". The translator or the connector picks the strategy: a native `M6`, a
  host-managed hold with the guide of #685, or a file split. This replaces today's per-dialect `ChangeStyle` choice made at
  export.

**Resume (what it needs).**
- Ids per instruction: the **block index** of the canonical program is the instruction id. The translator returns a map
  from dialect line to block (today's `move_lines` does this for CNC).
- Modal state at instruction N: a canonical interpreter of the subset, which is today's `modal::before` generalised from
  GRBL's defaults to the subset.
- Restart: as today (`restart_line`, back over the controller's planner blocks), counted in blocks. A block that expands to
  several dialect lines (`G83` for GRBL) restarts at its first line.
- Source object ids: optional, as a list beside the text in the job message (`ops: [{id, first_block}]`), never inside
  the G-code. A third party may leave it out.
- Today's restart already works on dialect text. A typed wire is therefore **not required** for resume. What canonical
  adds is one interpreter for every controller instead of one per dialect.

## Download and SD card (point 2)

| Option | Download without a connector | One place | Cost |
|---|---|---|---|
| **A. Pure translator crate in the connector repo, linked by the app and the connector (Proposal)** | yes, in wasm as today | yes | cross-repo release per dialect fix; the moved code is relicensed (sole human author plus AI co-authors on `cnc-core/src/gcode` and `laser-core/src/job_write*`, checked 2026-12-15, as ADR 72h7 decision 3) |
| B. Translator only in the running connector; download through it or `curvyoctl translate` | no: a maker with an SD-card machine needs a connector to export | yes | breaks today's Export job file offline (R-SYS-002) |
| C. Writers stay in Curvyo (1n95 as is) | yes | no: a third party writes its own dialects, and every new controller is written in the app | none now |

Recommendation **A** (Frage w2m7). B contradicts the customer's own SD-card case.

## Families outside the canonical form (point 3)

HPGL and GPGL plotters, embroidery files and Ruida, Epilog and xTool stay **family job formats**: their generator lives in
the app, and the connector takes the format by name (1n95 slice E). None of them is RS274. Bending them into a G-code
superset would be the universal machine abstraction that CLAUDE.md §6 forbids. RayForge's "template per command" for new
G-code laser controllers (1n95, RayForge section) becomes dialect tables in the translator crate: the same idea, in one
place.

## Outputs, devices, camera (point 4)

- **Inside a job (Frage 2sqz):** `M62`/`M63` (digital, synchronised with motion), `M64`/`M65` (immediate), `M66` (wait on
  input) and `M67`/`M68` (analog), with logical numbers. This is LinuxCNC's meaning, verified in the LinuxCNC M-code docs.
  The machine config maps each logical output to one of:
  - a controller pin: grblHAL lists `M62` to `M68` "if driver or plugins support them" (verified in the grblHAL wiki; per
    board **unverified**);
  - a coolant word (`M7`/`M8`, NIST v3 section 3.6.4);
  - a **connector hook** (ADR gy9m, qg91). The translator writes today's `(curvyo addon <id> <value>)` marker, or the
    connector switches the hook when it reaches that block.

  Today's `AirOut::{Analog, Marker}` is exactly this mapping for one device. An exported file for a controller without the
  pin carries the marker and a header warning, as today.
- **Outside a job:** lights or a relay switched by hand go as one protocol message (owner only, motion rules of #685).
  They are never G-code.
- **Camera:** not part of the canonical form; 785t (PR #697) owns it. They meet in the connector repository (785t's
  capture and stored calibration), in the capability list, and at a hold (`M0`) where 785t's messages take a snapshot.
  The customer's "the connector can pre-process cameras" reads like an answer to 785t's open **Frage bh7y** (where fusion
  runs; default: in the app). The lead should confirm bh7y with him there, not here.

## What gets simpler, what gets more complex (point 5)

| Simpler | More complex |
|---|---|
| The app loses the two `OutputFormat` enums, the 12 CNC dialect tables, the laser format `match` and the export-time tool-change and air choices (about 2,500 lines **move**; they do not vanish) | A second language with a spec, parser, checks and conformance cases, and a governed extension list |
| A new G-code controller is added once, for export and streaming | Every dialect fix is a PR in the connector repo, a tag and a bump here (ADR 72h7 decision 8) |
| Third parties send one format; the connector decides the strategy where the machine is known | The tool-change plan of #685 is keyed to lines of the sent text; with canonical on the wire it must be keyed to blocks |
| One modal interpreter and restart for every controller | A translator config schema (output map, change data) that app and connector must agree on |

**Not worth it while:**
- only the GRBL family takes jobs: laser translation is the identity, and CNC export already works;
- no third party sends jobs;
- the spike shows that parity needs Curvyo-shaped data in the config.

## Spike (point 6)

Branch `spike/canonical-gcode` from main **after #685 merges**. It is never merged. About two implementer days (estimate).
1. A 13th CNC "dialect", `canonical`: the subset's spelling (`G21 G90 G17 G94` preamble, `T<n> M6`, canned cycles, helical
   arcs), E1 and E4, and the job tool table beside it. A canonical writer for the laser job: E1 to E3; this also shows how
   much of the ramp and tick writers is generator code.
2. A throwaway translator: parse the canonical text, then write it with the existing dialect tables and a machine config.
3. **Parity from the same input, never fixture against fixture.** The goldens of different dialects come from different
   jobs (names, tools). For the `CncJob` of each of the 60 CNC fixtures and each of the 12 dialects, today's `write_gcode`
   must equal `translate(canonical(job))`. For each of the 85 laser `.gcode` fixtures, `write_grbl`/`write_grbl_air` must
   equal the translation to `grbl` and `grblhal`. GRBL and LinuxCNC first.
4. **Resume.** On the virtual GRBL, interrupt three fixtures (`two_parts`, `tool_change`, a laser raster) at every block N.
   Restart via the block map and compare with today's `restart_line` and `modal::before` on the dialect text.
5. **Cost.** Thread CPU time (CLAUDE.md §5) of canonical write, parse and translate, against today's write, on the largest
   laser raster fixture and on `cnc_grbl_adaptive`.

**Kill criteria.**

| # | Criterion | What happens if it hits |
|---|---|---|
| K1 | A motion, power or tool word differs, and the dialect table plus the config cannot fix it | the idea dies; 1n95 stays as is |
| K2 | Parity needs Curvyo-shaped data beyond the job tool table and `ops` (operation settings, role, material, tool library) | the writers stay in the app |
| K3 | More than the four extensions E1 to E4 are needed | the text form is not canonical: drop j9h1 A, keep the typed crate API only |
| K4 | Restart by block is worse than today's (an earlier safe line, or a different modal state) for any N | resume stays on dialect text |
| K5 | The canonical path costs more than 2x today's write | the app passes the typed program in process; text is only for foreign programs |

## Slices (after the spike and the Fragen; each one PR the customer can try)

Order and prerequisites:
- #685 merged → spike → customer decides v003, j9h1, w2m7.
- 1n95 slice D: edges cut, the move to the repository (name per ph7q).
- 1n95 slice B: version negotiation, so a new job format is an additive minor.

The slices:
1. **A CNC job runs on LinuxCNC** (per 8dpk; the `linuxcncrsh` link of #685 gains jobs). The demo is a CNC job sent from
   Curvyo to LinuxCNC, held at a tool change and restarted after a Stop. Moving the writers alone is invisible, so it is
   not its own PR (CLAUDE.md §4). It comes as milestones on this one branch:
   - the translator crate in the connector repository, with the 12 CNC and 2 laser writers moved; export, preview line
     map and send go through it byte for byte (all goldens);
   - the job format `rs274ngc` (1n95 slice E's format names): from now on the app sends canonical to every controller;
     `SubmitChangePlan` names blocks;
   - modal state and restart on blocks;
   - also `curvyoctl send part.ngc` (a hand-written LinuxCNC-style file) on the virtual GRBL.
2. **Outputs.** `M62` to `M68` with logical outputs; the air pump re-expressed through them (old markers still accepted);
   one relay or light on a hook, switchable by hand in the Machine pane.
3. **Smoothie and Duet jobs**, each as one more dialect and link, in 8dpk's order.
4. **Further G-code laser dialects** (Smoothie, FluidNC, Marlin-like) as dialect tables, when a laser of that kind is
   scheduled (1n95's RayForge idea, in the crate).

## Relation to other specs

**1n95** (`specs/1n95-open-machine-connector`):
- What stands: the target split; generators stay in the app; slices A to J; ADRs 5wxg and e7py; the RayForge rules.
- What this concept would supersede, as edits to make once Frage v003 is A (not made here):
  - map row 10 ("dialect tables stay in the app") → the tables move into the translator crate;
  - the Out-of-scope bullet "moving the job generators" gets "(the dialect writers excepted, bkdk)";
  - RayForge's "template per command" → dialect tables in the translator crate;
  - slice E's format list gains `rs274ngc`; its planner may later read canonical text;
  - ADR 72h7 decision 1: repository name (Frage ph7q) and one more crate; decision 7: "the job generators" stay, the
    writers do not;
  - ADR g7d3: a reader's note on the new location;
  - ADR 0064: a note on where the writers now live.
- Slices that shift: none move earlier. D and B are prerequisites. H to J are unaffected (not RS274). Slice 1 here is
  the live LinuxCNC that 1n95 leaves to 3q0n slice 10.

**3q0n / PR #685:**
- Nothing in `connector-core`, `laser-core/src/job_write*` or `cnc-core/src/gcode` is touched before the merge. #685
  rewrites `modal`, `restart`, the change guide and the laser writers.
- With canonical on the wire, `SubmitChangePlan` names blocks, not lines: a minor addition in slice 1.
- The grblHAL native `T<n> M6` stays unverified, as #685 says; E4 lets the connector choose host-managed until it is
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

**Frage w2m7 (SDCARD): Where does the dialect translation live, so that download for SD-card machines keeps working? Answered A (customer, 2026-12-16).**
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

## Out of scope

- Generators, materials, tools, test grids and anything of the document in the connector (1n95 stands).
- HPGL, GPGL, embroidery, Ruida, Epilog, xTool in the canonical form; a machine trait or universal abstraction (§6).
- G-code import into the editor; macros, O-words, variables, subroutines; camera functions in G-code (785t).
- Any change before #685 merges, beyond the spike branch after it.

## Not verified

- LinuxCNC `canon.hh` (404 at the given path, not read). NIST v3 lists and section numbers are from the PDF outline only.
- Inferred, not read: NIST expands canned cycles into feeds (chapter 4 has no cycle function); v3 has no `M62` to `M68`
  (section 3.6 lists none; Table 7's body not seen).
- Per board: grblHAL `M62` to `M68` and native `M6`; controller words beyond today's dialect files; laser `S` scale on
  LinuxCNC; the background notes' firmware claims (Redline `T31 M6`, MASSO laser mapping).

## Links

- Specs: `1n95`, `3q0n` (PR #685), `785t` (PR #697), `0161`, `t049`, `qg91`. ADRs: 0035, 0064, 0071, 0097, g7d3, gy9m,
  72h7, 5wxg, e7py; per-feature notes in [adrs.md](adrs.md).
- External: https://linuxcnc.org/files/RS274NGCv3.pdf (NIST IR 6556), https://linuxcnc.org/docs/html/gcode/m-code.html,
  https://github.com/grblHAL/core/wiki/Additional-G--and-M-codes, https://github.com/curvyo/machine-connector,
  https://github.com/curvyo/machine-database.
