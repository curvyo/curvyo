# ADRs for bkdk (canonical machine interface)

Concept decisions, 2026-12-15, architect. Every one is **needs-customer** and **(Proposal)**. None becomes a file under
`docs/adr/` before the spike has passed and the Fragen are answered. The spec is [specification.md](specification.md).

Revised 2026-12-16 by the lead after the customer's answers (v003, j9h1, w2m7, ph7q, 2sqz, ete8) and a review he passed
on; each decision carries its revision as a dated paragraph. The architect reads these again before any becomes an ADR.

Builds on or touches:
- [0035](../../docs/adr/0035-machine-connector-protocol.md): the protocol; a job is text.
- [0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md): the laser writers; they would move (note needed).
- [0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md): families share no machine trait; this stays.
- [g7d3](../../docs/adr/g7d3-machine-type-extension-points-are-descriptor-tables.md): the dialect descriptor tables; the
  pattern stays and the location changes (note needed).
- [gy9m](../../docs/adr/gy9m-connector-hooks.md): hooks, the target of logical outputs.
- [72h7](../../docs/adr/72h7-connector-in-its-own-repository.md): repository name, crate list and "what stays here" need
  an amendment (decision 3).
- [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md): unchanged; the database gains
  the dialect key and the outputs as data.
- [e7py](../../docs/adr/e7py-open-connector-protocol.md): the format `rs274ngc` and the block-keyed change plan are minor
  additions.

## C1: Split at the writer, not at the generator (needs-customer, Frage v003)

**Context.**
- 1n95 kept "job generators" in the app and named the dialect tables part of them (map row 10).
- Measured: the CNC side already splits generator and writer. The generator makes the typed `CncJob`; one 304-line loop
  and twelve 16 to 33 line tables write it.
- The laser writer (669 lines, 857 on #685) mixes in generator code (test ramps and ticks import test recipes).

Options:
- **A. Move only the writers (moves to text) (chosen).**
- B. Move the generators too. Lost: the connector would need the document, operations and tools, which 1n95 forbids for
  good reason.
- C. Move nothing. Lost: every new G-code controller is written in the app; a third party writes its own dialects.

**Decision.**
- Generators stay in the family crates and end in a canonical program.
- Writers become translator code.
- Laser ramps and ticks first move their move-making back into the generator (spike step 1 shows how much).

**Consequences.**
- About 2,500 lines leave the app's crates.
- The writer edges (about 12 CNC and 15 laser family types) are replaced by three inputs: one canonical program type, a
  job tool table beside it (number, description, speed) and a machine config.
- If the spike's K2 hits (Curvyo-shaped data needed), A collapses into C.

**Revision 2026-12-16 (Frage ete8 A).** The split at the writer holds for **every** family, not only G-code. Two
decisions are kept apart: where writers live (all in the connector repository, one family at a time) and what the
canonical form covers (the G-code families only). Each other family gets a job type of its own beside its writers; no
type is shared between families (ADR 0097 stands). One formats crate with a module per family **(Proposal)**; a split
into several crates needs its own ADR and a reason. The existing CNC writer is extracted as it is (`rules.rs`,
`writer.rs`), never rewritten.

## C2: The canonical form is RS274/NGC input blocks, typed in the crate, with an exact text form (needs-customer, Frage j9h1)

**Context.**
- NIST RS274NGC v3 chapter 4 (canonical machining functions, outline verified) is the interpreter's output. It has no
  canned cycle and no laser concept. No `M62` to `M68` is listed either (from the section list; the body of Table 7 was
  not seen).
- Today 6 of 12 CNC dialects write `G98 G81/G83` (grblHAL, LinuxCNC, Mach3, Mach4, Masso, UCCNC); the other six write
  expanded moves.
- Resume works today on dialect text (`modal::before`, `restart_line`, 1,867 lines of connector interpretation).

Options:
- **A. Input-level blocks, typed, with an exact text form (LinuxCNC spelling) and at most four declared extensions (chosen).**
- B. NIST CMF as a typed JSON stream. Lost: canned cycles are gone (LinuxCNC output would change); a third party must
  convert its G-code; it is a new wire language nobody else speaks.
- C. Text only, no typed API. Lost: the app would print and the translator would parse what is typed today, for every job.

**Decision.**
- The crate owns the type, a writer and a parser that round-trip.
- The app builds the type in process; foreign programs send text.
- Instruction id = block index. The translator returns a dialect-line → block map.
- Modal state and restart are computed on blocks, with a block that expands restarting at its first line.
- Source object ids travel beside the text (`ops`), never in it.
- Unsupported words are refused with their line.

**Consequences.**
- One interpreter of the subset replaces the per-dialect assumptions of `modal` (GRBL defaults today).
- The subset and E1 to E4 are a published interface, so changing them is a new major (ADR e7py rules).
- Kill criterion K3 guards the extension list.

**Revision 2026-12-16.**
- The typed program is the model and names what happens (move, dwell, drill cycle, tool change, laser power, output
  change, probe ...); the RS274/NGC text is its spelling. One instruction is one block, so the block index is shared. A
  written program parses back equal; foreign text is normalised, so "round-trip" no longer means byte for byte for it.
- A line → block map does not make a restart safe. The translator also marks **restart points**: none inside a tool
  change or a probe; an expanded drill cycle begins again at its first line. Which point is used follows from what the
  controller acknowledged and may still hold in its planner. That rule is per controller kind, lives in the connector
  (today GRBL's, `machine/restart.rs`) and is not part of the canonical form.
- K3 is a report to the customer, no automatic kill.

**Revision 2026-12-16, second review.**
- The translator marks restart **candidates** only. A candidate becomes a restart point when the connector releases it
  at run time from position, homing, work offset, tool and length, a known way out of the material and a rebuildable
  state, with today's restart logic reused. No candidate where the start position is not given by the program (`G91`).
- The job mode (`laser` or `spindle`, today's `JobMode`) is a required part of the canonical job: a field of the typed
  program and a word of the header line E1. It decides what `S`, `M3` and `M4` mean; the parser never guesses it.

## C3: One translator crate in the connector repository, linked by app and connector (needs-customer, Fragen w2m7, ph7q)

**Context.**
- Download for SD-card machines runs today in wasm (`editor-wasm` calls `write_gcode`).
- ADR 72h7 moves the connector crates to their own repository (MIT OR Apache-2.0).
- The customer has since created `curvyo/machine-connector`; `curvyo/connector` also exists. Both are empty.

Options:
- **A. A pure `-core` crate in the connector repository (`forbid(unsafe_code)`, wasm32), a pinned git dependency here as
  for vectrace (chosen).**
- B. Only inside the running connector. Lost: offline export breaks (R-SYS-002); an SD-card maker needs a connector.
- C. Stay in Curvyo. Lost: not one place; third parties get nothing.

**Decision.**
- The crate is created after the move of 72h7, never before #685 merges.
- Its name gets an ADR at slice 1: CLAUDE.md §5 requires one for a new crate.
- The moved code is relicensed under 72h7 decision 3. The authorship check of 2026-12-15 over `cnc-core/src/gcode` and
  `laser-core/src/job_write*` gives one human author plus AI co-authors.
- The repository is `curvyo/machine-connector` if Frage ph7q is A. 72h7 decision 1 is then amended and `curvyo/connector`
  is archived.

**Consequences.**
- A dialect fix costs a PR there, a tag and a bump here; version negotiation (e7py) makes the order free.
- Curvyo's export depends on a crate it does not own. This is the same trade as vectrace.
- The connector's wasm32 check now covers the translator too.

**Revision 2026-12-16.** Frage ph7q is A: the repository is `curvyo/machine-connector`. Linking one crate into two
programs gives three ages (app, connector, machine database), so three numbers, two of which exist: the canonical
version in the header line, the crate's release tag (pinned by the app, reported by the connector) and the database
`schema` (ADR 5wxg). A dialect key the linked crate does not know is refused with "needs a newer Curvyo" (or
connector) at export and at send; no fallback to another dialect. No fourth number.

**Revision 2026-12-17 (customer).** The crate lives in a repository of its own, `curvyo/machine-formats`, not in the
connector repository. Curvyo and the connector both pin it by tag, so a dialect fix costs one PR there and a bump in
each; in return a foreign program can use the formats without the connector. Licence as the connector's (MIT OR
Apache-2.0, 72h7 decision 3) **(Proposal)**.

## C4: Outputs are logical `M62` to `M68` in a job and a message outside one (needs-customer, Frage 2sqz)

**Context.**
- Today the air pump is `M67 E Q` on grblHAL or a `(curvyo addon <id> <value>)` marker for a hook (`AirOut`, qg91 H15,
  gy9m).
- LinuxCNC defines `M62` to `M68` (docs verified).
- grblHAL lists them "if driver or plugins support them" (wiki verified, per board unverified).
- GRBL 1.1 has only `M7`/`M8`/`M9`.

Options:
- **A. Logical outputs in the job, mapped per machine to a pin, a coolant word or a hook; a message for hand switching
  (chosen).**
- B. Messages only. Lost: no switching synchronised with motion, and a downloaded file loses the outputs.
- C. Job only. Lost: no way to switch a light when no job runs.

**Decision.**
- The machine config holds the map; the database holds which outputs a machine has, as data.
- The old marker stays accepted, so older apps keep working.
- An exported file for a controller without the pin carries the marker and a header warning, as today.

**Consequences.**
- Today's `AirOut` becomes the first entry of the map.
- Relays and PWM need no new wire concept beyond one owner-only `SetOutput` message.
- Cameras are not outputs (785t).

**Revision 2026-12-16 (Frage 2sqz, the customer's correction, and the review).**
- The hook is a full target of the map, not a fallback: a program the connector calls (his USB-HID relay on a Raspberry
  Pi). The connector ships no relay or PWM driver.
- `M66` leaves the subset: it waits on an input and is no output.
- Each mapped output has a timing class, **with the motion** (controller pin, coolant word) or **between moves** (hook:
  after the `ok` of a `G4 P0`, as qg91 criterion 49 does today, so the machine stands still). Two classes; a finer list
  (immediate, before the next move, after the move, best effort) was offered by the review and not taken: nothing needs
  the other two yet.
- Each hook-mapped output has a safe value the connector sets at job end, abort, alarm, a lost link and its own start
  (qg91 criterion 54 today). A controller pin's behaviour on alarm or reset is the controller's and unverified.

**Revision 2026-12-16, second review.**
- "Between moves" rests on one function of each controller link, "wait until motion is complete", never on `G4 P0`
  for all. GRBL's is the dwell and its `ok` (ADR gy9m). It is a function per link, no trait, until a second controller
  kind has one (CLAUDE.md §5). A controller kind without a verified one takes no hook-mapped output inside a job.
- An output change on a hook where the machine may not stop (beam on, cut in progress) is refused with its block at
  send and at export; a warning is not enough.

## C5: Canonical G-code arrives with the first non-GRBL controller that takes jobs (needs-customer, with Frage v003)

**Context.**
- Only the GRBL family takes jobs today. #685 links LinuxCNC, Smoothie and Duet for settings and Stop only.
  Translation of a streamed job is therefore the identity.
- The tool-change plan of #685 is keyed to the lines of the sent text.
- CLAUDE.md §5: nothing is built for a consumer that does not exist. RayForge writes GRBL dialect, so it is no consumer of
  canonical text.

Options:
- **A. Everything in one slice with live LinuxCNC jobs (chosen).** In that slice:
  - the writers move;
  - the format `rs274ngc` is added;
  - the app sends canonical to every controller;
  - the change plan is keyed by blocks.
- B. Move the writers and add the format now, before any second controller. Lost: an invisible PR and a parser with no
  user.
- C. The app keeps dialect text for GRBL and sends canonical only to the others. Lost: two paths and two restart
  interpreters for ever.

**Decision.**
- `SubmitChangePlan` gains block keys as a minor addition.
- Dialect text stays accepted for ever as a pass-through format (RayForge already writes GRBL).

**Consequences.**
- Two input paths in the connector, canonical and pass-through. Both are checked by the existing line rules.
- The pass-through path keeps today's guarantees.
- The concept's cost lands only when its benefit does.
