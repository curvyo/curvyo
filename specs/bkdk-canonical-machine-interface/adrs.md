# ADRs for bkdk (canonical machine interface)

Concept decisions, 2026-12-15, architect. Every one is **needs-customer** and **(Proposal)**. None becomes a file under
`docs/adr/` before slice 1 starts; then the formats crate and its repository get an ADR (CLAUDE.md §5). The spec is
[specification.md](specification.md).

Revised 2026-12-16 by the lead after the customer's answers (v003, j9h1, w2m7, ph7q, 2sqz, ete8) and two reviews, and
2026-12-17 by the architect after the spike and Frage mhd0 B, and again on 2026-12-17 after Frage 3drq C (C7 new; C3
and C5 amended). Each decision below is the current one; what each revision changed is in git history.

Builds on or touches:
- [0035](../../docs/adr/0035-machine-connector-protocol.md): the protocol; a job is text.
- [0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md): the laser writers; they move (note needed).
- [0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md): families share no machine trait; this stays.
- [g7d3](../../docs/adr/g7d3-machine-type-extension-points-are-descriptor-tables.md): the dialect descriptor tables; the
  pattern stays and the location changes (note needed).
- [gy9m](../../docs/adr/gy9m-connector-hooks.md): hooks, the target of logical outputs.
- [72h7](../../docs/adr/72h7-connector-in-its-own-repository.md): repository name and "what stays here" need an
  amendment; the formats crate is not one of the connector repository's crates.
- [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md): unchanged; the database gains
  the dialect key and the outputs as data.
- [e7py](../../docs/adr/e7py-open-connector-protocol.md): the format `rs274ngc`, the block-keyed change plan and the
  machine config messages are minor additions.
- [0038](../../docs/adr/0038-machine-profile-records.md) and
  [0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md): the profile record and its page copy; for a
  connected machine they hold a copy of the connector's config (C7).
- [hg07](../../docs/adr/hg07-program-lines-in-the-machine-profile.md),
  [5r7c](../../docs/adr/5r7c-tool-change-description-sequence-and-tool-length.md),
  [qyhc](../../docs/adr/qyhc-atc-sequence-and-tool-change-pane.md): program lines, tool-change and changer descriptions
  in the profile record; their home moves to the connector for a connected machine (C7, notes needed in slice 1b).
- [rgmg](../../docs/adr/rgmg-linuxcnc-live-controller-and-file-settings-sources.md): decision 5's `file_base` rule,
  reused for the config's `base`.

## C1: Split at the writer, not at the generator (needs-customer, Fragen v003, ete8)

**Context.**
- 1n95 kept "job generators" in the app and named the dialect tables part of them (map row 10).
- Measured: the CNC side already splits generator and writer. The generator makes the typed `CncJob`; one 304-line loop
  and twelve 16 to 33 line tables write it.
- The laser writer (857 lines after #685) mixes in generator code (test ramps and ticks import test recipes).
- Spike 2026-12-17: all 92 CNC and 86 laser goldens come out byte for byte through a typed program in a crate that
  depends on no Curvyo crate (K1, K2 passed).

Options:
- **A. Move only the writers (moves to text) (chosen).**
- B. Move the generators too. Lost: the connector would need the document, operations and tools, which 1n95 forbids for
  good reason.
- C. Move nothing. Lost: every new controller is written in the app; a third party writes its own dialects.

**Decision.**
- Generators stay in the family crates and end in the family's job type; for G-code, the canonical program.
- Writers of **every** family move into one formats crate, one module per family **(Proposal)**, one family at a time.
  The existing CNC writer is extracted as it is (`rules.rs`, `writer.rs`), never rewritten.
- The canonical form covers the G-code families only. Each other family gets a job type of its own beside its writers;
  no type is shared between families (ADR 0097 stands). A split into several crates needs its own ADR and a reason.
- The crate holds no UI text: only text that is part of an output file, without a product name. The change guide's
  rows are built by the guide from the strategy's typed steps.

**Consequences.**
- About 2,500 lines leave the app's crates.
- The writer edges (about 12 CNC and 15 laser family types) are replaced by three inputs: the canonical program, a job
  tool table beside it (number, description, speed) and a machine config.
- The chord tolerance is the crate's constant; `cnc-core/src/checks.rs` imports it; the generator keeps its own.

## C2: The canonical form is RS274/NGC input blocks, typed in the crate, with an exact text form (needs-customer, Fragen j9h1, mhd0)

**Context.**
- NIST RS274NGC v3 chapter 4 (canonical machining functions, outline verified) is the interpreter's output. It has no
  canned cycle and no laser concept.
- Today 6 of 12 CNC dialects write `G98 G81/G83`; the other six write expanded moves.
- Resume works today on dialect text (`modal::before`, `restart_line`).
- Spike: the text round-trips for every golden job; a raster line needs a fifth extension; restart at whole blocks lands
  earlier than today's in 210 of 266 raster lines and 32 of 148 lines inside drill holes; the text was 340 KB against
  the dialect's 128 KB.

Options:
- **A. Input-level blocks, typed, with an exact text form (LinuxCNC spelling) and five declared extensions (chosen).**
- B. NIST CMF as a typed JSON stream. Lost: canned cycles are gone (LinuxCNC output would change); a third party must
  convert its G-code; it is a new wire language nobody else speaks.
- C. Typed crate API only, no text form (Frage mhd0 C). Lost: no open input for foreign programs.

**Decision.**
- The typed program is the model and names what happens; the RS274/NGC text is its spelling. One instruction is one
  source block (a raster line: its marker and its stretch blocks), so the block index is shared.
- Canonical text is the one job format on the wire for G-code machines, Curvyo's own jobs included (Frage mhd0 B). The
  connector parses and translates it; the app translates the typed program directly for download.
- Extensions E1 (version and job mode), E2 (mode decides `S`, `M3`, `M4`, `M7` to `M9`), E3 (logical outputs), E4
  (tool change by need), E5 (raster line: merge after `S` scaling, a dark stretch as the mode allows). A sixth goes to
  the customer first.
- Numbers on the micrometre grid, spelled as the CNC writer does; `F` and `S` only when they change (E5 stretches always
  carry `S`). A written program parses back equal without a tolerance.
- `G38.2` and `G10 L20` are the change strategy's and refused in a program; `G98` returns to the Z before the cycle, as
  RS274/NGC says; spindle mode has `M4` and coolant.
- The job mode is a required field and the word of E1; the parser never guesses it.
- Source object ids travel beside the text (`ops`), never in it. Unsupported words are refused with their line.

**Consequences.**
- The subset and E1 to E5 are a published interface, so changing them is a new major (ADR e7py rules).
- Every job is parsed and translated in the connector; requirement R3 bounds size and time.
- Restart is not computed on the canonical program (C6).

## C3: One formats crate in its own repository, linked by app and connector (needs-customer, Fragen w2m7, ph7q)

**Context.**
- Download for SD-card machines runs today in wasm (`editor-wasm` calls `write_gcode`).
- ADR 72h7 moves the connector crates to their own repository (MIT OR Apache-2.0), `curvyo/machine-connector` (Frage
  ph7q A).
- The customer created `curvyo/machine-formats` for the formats crate (2026-12-17).

Options:
- **A. A pure `-core` crate (`forbid(unsafe_code)`, wasm32) in `curvyo/machine-formats`, a pinned git dependency of the
  app and of the connector, as vectrace is (chosen).**
- B. Only inside the running connector. Lost: offline export breaks (R-SYS-002); an SD-card maker needs a connector.
- C. Stay in Curvyo. Lost: not one place; third parties get nothing.
- D. Inside the connector repository. Lost: a foreign program could not use the formats without the connector's code.

**Decision.**
- The crate is created at slice 1 with an ADR for its name and repository (CLAUDE.md §5); `machine-formats-core`
  **(Proposal)**.
- The moved code is relicensed as the connector's (MIT OR Apache-2.0, 72h7 decision 3) **(Proposal)**. The authorship
  check of 2026-12-15 over `cnc-core/src/gcode` and `laser-core/src/job_write*` gives one human author plus AI
  co-authors.
- Four ages, four numbers: the canonical version in the E1 line, the crate's release tag (pinned by the app, reported
  by the connector), the database `schema` (ADR 5wxg) and the machine config's `format` (C7). The fourth was added on
  2026-12-17 with Frage 3drq C: a config the connector stores outlives a build, so it must say what it holds.
- Dialect keys name one writer each: `mill-<dialect>`, `laser-grbl`, `laser-grblhal`. A key the linked crate does not
  know is refused with "needs a newer Curvyo" (or connector) at export and at send; no fallback to another dialect.

**Consequences.**
- A dialect fix costs a PR there, a tag and a bump in the app and in the connector; version negotiation (e7py) makes the
  order free.
- Curvyo's export depends on a crate it does not own. This is the same trade as vectrace.
- The machine config is a type of the crate that app and connector share. The connector holds it and translates with
  it (C7).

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
- The hook is a full target of the map, not a fallback: a program the connector calls (his USB-HID relay on a Raspberry
  Pi). The connector ships no relay or PWM driver.
- Each mapped output has a timing class, **with the motion** (controller pin, coolant word) or **between moves** (hook).
  "Between moves" rests on one function of each controller link, "wait until motion is complete": GRBL's is `G4 P0` and
  its `ok` (ADR gy9m). A function per link, no trait, until a second controller kind has one (CLAUDE.md §5). A kind
  without a verified one takes no hook-mapped output inside a job.
- An output change on a hook where the machine may not stop (beam on, cut in progress) is refused with its block at
  send and at export.
- Each hook-mapped output has a safe value the connector sets at job end, abort, alarm, a lost link and its own start
  (qg91 criterion 54 today).
- `M66` is not in the subset. The old marker stays accepted, so older apps keep working. An exported file for a
  controller without the pin carries the marker and a header warning, as today.

**Consequences.**
- Today's `AirOut` becomes the first entry of the map.
- Relays and PWM need no new wire concept beyond one owner-only `SetOutput` message.
- Cameras are not outputs (785t).

## C5: Canonical G-code arrives with the first non-GRBL controller that takes jobs; dialect text stays a second input (needs-customer, Fragen v003, mhd0)

**Context.**
- Only the GRBL family takes jobs today. #685 links LinuxCNC, Smoothie and Duet for settings and Stop only. On GRBL the
  translator writes today's bytes, so the canonical wire alone changes nothing a maker sees.
- A job on the wire is dialect text today (ADR 0035), and ADR e7py (Proposed) opens the protocol to other programs;
  whether a foreign program sends jobs today is not verified (`curvyoctl` has no send). Files people already have
  (SD-card files, RayForge or LightBurn output) are dialect text.
- Restart works on the sent dialect text (C6), so a second input needs no second restart path.

Options:
- **A. Everything in one slice with live LinuxCNC jobs; dialect text stays accepted (chosen).** In that slice the writers
  move, the format `rs274ngc` is added and the change plan is keyed by blocks; the app sends canonical text to every
  migrated machine from slice 1b on (amendment below).
- B. Move the writers and add the format now, before any second controller. Lost: an invisible PR (CLAUDE.md §4).
- C. Curvyo keeps dialect text for GRBL and sends canonical only to the others. Lost: Frage mhd0 B chose one format for
  Curvyo's jobs.
- D. Canonical text only; dialect text refused. Lost: files people have could not be sent, and the open protocol of
  e7py would lose the input RayForge already writes.

**Decision.**
- `SubmitChangePlan` gains block keys as a minor addition.
- Dialect text stays accepted as the format `gcode`: per controller kind, in that controller's own dialect, never
  translated, checked by the existing line rules and restarted like translated text.
- Amended 2026-12-17 (Frage 3drq C, **Proposal**): Curvyo sends canonical text only to a machine whose connector holds
  a machine config (C7), and dialect text written by the crate from its profile to every other. No connector holds one
  before slice 1b, so in slice 1 Curvyo's own jobs stay dialect text and keep their header lines and change
  descriptions; from slice 1b on Curvyo sends canonical text to every migrated machine. A connector holding no config
  translates canonical text from other senders with its controller kind's defaults. The end state is still Frage
  mhd0 B; only the order changes.

**Consequences.**
- Two inputs in the connector (canonical and dialect text), one restart path.
- The pass-through input keeps today's guarantees.
- The concept's cost lands only when its benefit does.

## C6: Restart stays on the sent dialect text; the canonical program names the blocks (needs-customer, Frage mhd0)

**Context.**
- Spike, every output line interrupted: restart at whole canonical blocks lands earlier than today's in 210 of 266 lines
  of the grey raster and 34 of 148 of the tool-change job (32 inside drill holes, 2 inside the change), and is offered
  where today refuses on 2 lines. Where both restart at the same line, the state is the same every time.
- Merged raster stretches and expanded pecks exist only after translation.

Options:
- **A. Today's restart on the dialect text the controller was sent; the line → block map only attributes lines to
  blocks and removes candidates inside a tool change or probe (chosen).** Cost: a modal reader per controller kind that
  takes jobs (GRBL's exists; LinuxCNC's comes with slice 1).
- B. Candidates at (block, step) on the canonical program, a step being a stretch, a peck or an expanded move, with one
  canonical state model. Lost: a step is an output line anyway; the model must match today's rebuild line for line on
  GRBL; pass-through text still needs today's reader, so two interpreters instead of one.
- C. Restart at whole blocks, as the spike did. Lost: earlier restarts than today's (K4).

**Decision.**
- A restart candidate is an output line today's rules allow, less lines inside a tool-change or probe block (the line
  before the block is the candidate) and lines whose start position the program does not give (`G91`).
- The connector releases a candidate at run time with today's rules: acknowledged line less planner, homed, same work
  offset, not Alarm, a way there (mill jobs refused until Frage zgx8's fix is tried), the expected tool and length, a
  rebuildable state.
- Requirement R2: never earlier than today's `restart_line`, except inside a change or probe; never offered where today
  refuses.

**Consequences.**
- No promise of one interpreter for every controller.
- The candidate/released distinction and the rules are the connector's, per controller kind and job mode, outside the
  canonical form.

## C7: The connector owns the machine config it translates with (needs-customer, Frage 3drq C)

**Context.**
- With Frage mhd0 B the connector translates every G-code job, Curvyo's too, so it needs the values the translator
  reads: dialect key, tool-change strategy and its numbers, output map, header and footer lines, "home first", peck
  re-entry, and an `S` maximum where the controller reports none.
- Today these values are the app's: the profile record and its page copy hold the program lines (ADR hg07), the
  tool-change description (5r7c) and the changer (qyhc), as dqvc features in the project. 3q0n S3-C8 says editing them
  involves no connector write.
- The protocol already serves shared connector data to every client: `GetAddons` and `GetServiceTasks` are any paired
  client's, push on change, and are written by owners. `GetConfig` and `ApplyConfig` are an owner's and replace all of
  `connector.toml` (`access.rs`, `message.rs`). A connector serves one controller today; 0177 (Draft) adds several.

Options:
- A. The app pushes a config built from its profile, per machine. Lost: two clients on one machine push two configs
  and the last one wins unseen; a foreign program works only where Curvyo set the machine up.
- B. Every job carries its config. Lost: a foreign program must know heights and the `S` maximum; every job repeats
  them.
- **C. The connector holds the config, every client reads it there, owners edit it there (chosen, customer
  2026-12-17).**

**Decision.**
- For a machine connected through a connector, the connector is the home of its machine config. Two clients on one
  machine see one config; that is the reason for C.
- The config is a type of the formats crate with its own `format` number, read 1 to N, written at the lowest format
  that holds it, an unknown field refused, never dropped; a connector keeps a newer stored config untouched and
  translates nothing with it (spec, "Versions") **(Proposal)**.
- Values the controller reports (travel, `$30`, laser mode, rapid, acceleration) stay out of the config and keep coming
  through `Welcome` and `SettingsRead`; the config has an `S` maximum only for a kind that reports none, so 3q0n S1-C12's
  one value stands **(Proposal)**.
- Three messages on the `GetServiceTasks` pattern **(Proposal)**: `GetMachineConfig` (any paired client; push on every
  change), `MachineConfig { config, base }`, `SetMachineConfig { config, base }` (owner; `admin.log`; refused with
  `InvalidConfig` and the field for a position or number only, never for a header or footer line (3q0n S3-C2), or
  with a new code `ConfigChanged` when `base` is stale, the `file_base` rule of rgmg).
  Stored in the state directory, not in `connector.toml`. Keyed per machine when 0177 lands.
- The app keeps a copy in the profile record for download. When connected, the connector's config replaces the copy
  without asking; offline, a connected machine's copy is read-only, so no edit is lost; download from it never blocks.
  A machine without a connector keeps its config in the profile as today (Frage w2m7 A).
- Owners edit, members read (3q0n Frage qytx B). Not lockable.
- Migration is slice 1b, not slice 1: at the first connect an owner's app offers its profile once; when the connector
  already holds a different config the owner picks, the connector's being the default. Until a machine is migrated,
  Curvyo sends it dialect text from the profile (C5 amendment).

**Consequences.**
- Revises accepted behaviour of 3q0n in slice 1b: S3-C1, S3-C2, S3-C3, S3-C6, S3-C7, S3-C8, S7-C1, S7-C2, S7-C4,
  S7-C24, S7-C25, S9-C1, S9-C3, S9-C4, S9-C22 (spec, "Machine config"). 3q0n is amended in slice 1b's PR.
- ADRs hg07, 5r7c and qyhc get a note in slice 1b: for a connected machine the record holds a copy. ADRs 0038 and 0039
  keep their mechanism; the dqvc features `laser.program_lines`, `cnc.program_lines`, `cnc.tool_change` and
  `cnc.tool_changer` stay, so project files and `format_version` do not change.
- 1n95's "the profile is the maker's intent" is narrowed to the generators; its row 5 (the connection) points the same
  way and stays its own decision.
- C3 gains a fourth version number; e7py gains three messages and one error code as minors.
- The app's checks that need the page (a change route against the fixtures, 3q0n S9-C3, S9-C4) run on the copy before
  send; the connector checks only what it knows (positions against its travel).
