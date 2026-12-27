# ADRs for bkdk (canonical machine interface)

Concept decisions C1 to C7, 2026-12-15, architect: each is **needs-customer** and **(Proposal)** where no customer
answer is named. The spec is [specification.md](specification.md).

Revised 2026-12-16 by the lead after the customer's answers (v003, j9h1, w2m7, ph7q, 2sqz, ete8) and two reviews, and
2026-12-17 by the architect after the spike and Frage mhd0 B, and again on 2026-12-17 after Frage 3drq C (C7 new; C3
and C5 amended). Each decision below is the current one; what each revision changed is in git history.

**2026-12-23 (architect):** slices 1 and 1b get their decisions as C8 to C22 at the end of this file. Four ADR files now
exist and are Proposed:
- [g155](../../docs/adr/g155-machine-formats-core-in-its-own-repository.md): the crate and its repository;
- [bw87](../../docs/adr/bw87-canonical-rs274ngc-text.md): the grammar;
- [3vpj](../../docs/adr/3vpj-canonical-jobs-in-the-connector.md): the connector side of slice 1;
- [x7wr](../../docs/adr/x7wr-machine-config-held-by-the-connector.md): the machine config of slice 1b.

C1 to C7 stay as the concept record. Where C8 to C22 say more, the later one decides.

**2026-12-23, second pass (architect):** C8 to C22 and the four ADRs follow the product owner's restated spec (slices 1
and 1b Ready) and the three reviews. The Fragen (fssz, 9xh5, hcqq, 0wpc, 7c26, 0faj, js0z, 2xpa, vg4t) are
stated once, in the spec's "Customer questions"; this file and the ADRs only point to them.

**2026-12-23, third pass (architect):** the customer answered the batch on 2026-12-23: fssz C, hcqq B, 0wpc B, 7c26 A,
js0z A, 2xpa B, vg4t B, and on 0faj "LinuxCNC is mandatory. But the connector must be able to do it." (moot since
step 0 on 2026-12-23 found the file run: C14). On 2026-12-24 he answered the last one, 9xh5 C (only Move and Keep; no Use mine, no
`curvyoctl machine-config`). The decisions
below state the answers; branches not built are deleted.

Builds on or touches:
- [0035](../../docs/adr/0035-machine-connector-protocol.md): the protocol; a job is text.
- [0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md): the laser writers; they move (note needed).
- [0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md): families share no machine trait; this stays.
- [g7d3](../../docs/adr/g7d3-machine-type-extension-points-are-descriptor-tables.md): the dialect descriptor tables; the
  pattern stays and the location changes (note needed).
- [gy9m](../../docs/adr/gy9m-connector-hooks.md): hooks, the target of logical outputs.
- [72h7](../../docs/adr/72h7-connector-in-its-own-repository.md): repository name and "what stays here" need an
  amendment; the formats crate is not one of the connector repository's crates.
- [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md): unchanged; the vendored
  database holds no dialect key today, so a new config starts from the controller kind's default key (a `controller` →
  key table in `connector-core`, S1b-C24); the outputs as data come with slice 2.
- [e7py](../../docs/adr/e7py-open-connector-protocol.md): the format `rs274ngc`, the block-keyed job map, `UnexpectedMessage`
  for a canonical job's change plan and the machine config messages are minor additions.
- [0038](../../docs/adr/0038-machine-profile-records.md) and
  [0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md): the profile record and its page copy; for a
  connected machine they hold a copy of the connector's config (C7).
- [0098](../../docs/adr/0098-one-output-page-for-every-machine-family.md) decision 5 (R1, R4, R5, Frage 434 C): how a
  page copy follows a record; unchanged (Frage vg4t B, 2026-12-23): R4's offer "Update <n> pages" also follows a
  config taken from the connector (C22).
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
- Every job is parsed and translated in the connector; requirement R3 measures size and time (S1-C19, reported, never a
  block).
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
- The licence of the moved code is MIT OR Apache-2.0, published with the full history of the moved files (Frage js0z
  A, customer 2026-12-23; C10). The authorship check of 2026-12-15 over `cnc-core/src/gcode` and
  `laser-core/src/job_write*` gives one human author plus AI co-authors.
- Four ages, four numbers: the canonical version in the E1 line, the crate's release tag (pinned by the app, reported
  by the connector), the database `schema` (ADR 5wxg) and the machine config's `format` (C7). The fourth was added on
  2026-12-17 with Frage 3drq C: a config the connector stores outlives a build, so it must say what it holds.
- Dialect keys name one writer each: `mill-<dialect>`, `laser-grbl`, `laser-grblhal`. A key the app's linked crate does not
  know greys Export with "This machine needs a newer Curvyo", and Send stays enabled because the connector translates;
  a key the connector does not know refuses the canonical job with "This machine needs a newer connector" (C18). No
  fallback to another dialect.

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
  move, the format `rs274ngc` is added and the job map is keyed by blocks (C12); the app sends canonical text to every
  migrated machine from slice 1b on (amendment below).
- B. Move the writers and add the format now, before any second controller. Lost: an invisible PR (CLAUDE.md §4).
- C. Curvyo keeps dialect text for GRBL and sends canonical only to the others. Lost: Frage mhd0 B chose one format for
  Curvyo's jobs.
- D. Canonical text only; dialect text refused. Lost: files people have could not be sent, and the open protocol of
  e7py would lose the input RayForge already writes.

**Decision.**
- `SubmitChangePlan` gains block keys as a minor addition. (Note 2026-12-23: replaced by C12. For a canonical job the
  connector plans the change itself, and only `SubmitJobMap` names blocks.)
- Dialect text stays accepted as the format `gcode`: per controller kind, in that controller's own dialect, never
  translated, checked by the existing line rules and restarted like translated text.
- Amended 2026-12-17 (Frage 3drq C, **Proposal**): Curvyo sends canonical text only to a machine whose connector holds
  a machine config (C7), and dialect text written by the crate from its profile to every other. No connector holds one
  before slice 1b, so in slice 1 Curvyo's own jobs stay dialect text and keep their header lines and change
  descriptions; from slice 1b on Curvyo sends canonical text to every migrated machine. A connector holding no config
  translates canonical text from other senders with its controller kind's defaults. The end state is still Frage
  mhd0 B; only the order changes. (Note 2026-12-23: "holds a machine config" means the section of the job's mode,
  C17.)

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
- Note 2026-12-23: the zgx8 refusal no longer applies. Continue job (x0k2 slice 1, on main) retracts first. R2 is
  measured as S1-C24 states it, and C13 below holds the rest.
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
  one value stands **(Proposal)**. (Note 2026-12-23: Frage 7c26 A; the config holds no maximum at all, C15.)
- Three messages on the `GetServiceTasks` pattern **(Proposal)**: `GetMachineConfig` (any paired client; push on every
  change), `MachineConfig { config, base }`, `SetMachineConfig { config, base }` (owner; `admin.log`; refused with
  `InvalidConfig` and the field for a position or number only, never for a header or footer line (3q0n S3-C2), or
  with a new code `ConfigChanged` when `base` is stale, the `file_base` rule of rgmg).
  Stored in the state directory, not in `connector.toml`. Keyed per machine when 0177 lands.
- The app keeps a copy in the profile record for download. When connected, the connector's config replaces the copy
  without asking; offline, a connected machine's copy is read-only, so no edit is lost; download from it never blocks.
  A machine without a connector keeps its config in the profile as today (Frage w2m7 A). (Note 2026-12-23: replaced
  by C17. Offline the copy stays editable (Frage hcqq B, 2026-12-23), and a difference at connect is picked by the
  owner.)
- Owners edit, members read (3q0n Frage qytx B). Not lockable.
- Migration is slice 1b, not slice 1: at the first connect an owner's app offers its profile once; when the connector
  already holds a different config the owner picks, the connector's being the default. Until a machine is migrated,
  Curvyo sends it dialect text from the profile (C5 amendment). (Note 2026-12-23: Move is offered whenever the
  connector holds no section for the profile's mode, S1b-C18; C17.)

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

## Decisions for slices 1 and 1b (architect, 2026-12-23)

Each one is **(Proposal)** unless it names a customer answer or says **needs-customer**. The facts behind them were read on main at 90e213a7a and on
`origin/story/continue-job-and-machine-database` (PR 752) on 2026-12-23.

**C8 (2026-12-23): the crate and repository edge (ADR g155; licence MIT OR Apache-2.0 with history, Frage js0z A,
2026-12-23).** The repository itself is the customer's choice (Fragen w2m7 A, ph7q A, 2026-12-17).
- The crate is `machine-formats-core` in `curvyo/machine-formats`. It is pure and wasm32, and has no `curvyo-*`
  dependency.
- Curvyo pins it by git tag like vectrace (ADR 0048):
  - `deny.toml` `allow-git`;
  - a Renovate group;
  - one version in `Cargo.lock`, checked in CI.
- From slice 1 until the cut (slice 1b too, if it is built first) it is a workspace member, `0.1.0`, under AGPL until the cut publishes it under MIT OR
  Apache-2.0 (C10). ADR g155 is the ADR that CLAUDE.md §5 asks for. Nothing else is a new crate.
- S1-C4's "no `curvyo-*` dependency" is checked by CI's `dependency-edges` job, not by a test in the gate.

**C9 (2026-12-23): what moves and what stays.**
- Moved by `git mv`:
  - the writer files of `curvyo-cnc-core/src/gcode/` (rules, writer, text, canned, chords, header, the four change
    writers, pass starts, the dialect spellings);
  - `curvyo-laser-core`'s `job_write.rs`, `job_write_grbl.rs`, `job_write_addon.rs`.
- Stays:
  - every generator, including the laser ramp and ticks;
  - `OutputFormat` as the stored profile pick, mapped to a dialect key in Curvyo, so no profile, project or
    `format_version` step;
  - the product facts `can_send`, `pick_detail`, file extension and `manual_change`;
  - the frame writers, until 1n95 slice D;
  - `checks.rs`, which imports `CHORD_TOLERANCE`.
- Note 2026-12-25 (architect): `units.rs` moved whole in step 2. At the cut the published crate keeps only the units
  its writers read; the rest go back to `curvyo-cnc-core` in the cut PR (C24).

**C10 (2026-12-23): the cut and the pin (Frage js0z A, customer 2026-12-23).**
- What: MIT OR Apache-2.0, with the full history of the moved files. His answer of 2026-12-23 is recorded as the
  written consent of the only human author that commit messages and author e-mail addresses become public (ADR g155
  decision 6). Not chosen: a squashed first commit (B), AGPL (C), Apache-2.0 only (D).
- When: its own `chore/` PR after slice 1, after the authorship check of 72h7 decision 3. It waits for the customer's
  word and never merges on green CI alone. Before the first push the lead shows him what will be published (the
  filtered log with authors, e-mail addresses and messages, and the file list), because a push cannot be taken back.
- How: a working clone under `target/`, filtered by `git filter-repo` with one `--path` per moved file and per earlier
  name of it; then CI in the new repository, then tag `v0.1.0`. The authorship check runs on this repository's history.
- Here: the git dependency replaces the member, `discover-core-crates` appends the crate by name, and the connector's
  end-to-end test gets its own copy of `hello_mill.ngc` (ADR g155 decision 6).

**C11 (2026-12-23): the grammar and its goldens (ADR bw87).**
- The grammar:
  - lexical rules;
  - E1 first;
  - a block is named by the canonical line its instruction starts on;
  - a closed word table;
  - once-per-program words only before the first move;
  - the drop list and the refuse list, each with its text.
- E3 outputs parse in slice 1. Translation refuses them until slice 2 maps them.
- Every parse refusal has one text in bw87 decision 9, and a `refuse/` golden each (S1-C41).
- Goldens live in the crate: `canonical/` (with `all_words`, `hello_mill`, the raster cases) and `refuse/`. The round
  trip of S1-C6 and the size and time test of S1-C19 need the generators, so they are tests of `curvyo-cnc-core` and
  `curvyo-laser-core` and stay there after the cut. Curvyo keeps its end-to-end fixtures, so a bump that changes a byte
  fails our gate.

**C12 (2026-12-23): intake, capability, wire (ADR 3vpj decisions 1 to 3, 6 and 10).**
- `Dialect::Rs274ngc` is a new variant, chosen so that an older connector answers `Malformed` and never streams canonical
  text.
- The E1 line is required and gives the mode. `SubmitJob.mode` stays optional; when given it must equal E1, else
  `ModeMismatch`.
- New optional fields:
  - `Welcome.formats { version, canonical }`;
  - `ControllerInfo.dialect_keys`;
  - `JobRejected.detail { line, word, text }`;
  - `JobAccepted.warnings`;
  - a `block` on released points;
  - beside the job state `Paused`, a field naming LinuxCNC's tool-change wait (C14; its name is the implementer's);
  - `SubmitJob.tools` (1b).
- New reason `NotCanonical`.
- `SubmitJobMap` names block lines for a canonical job. A line that starts no block gets today's refusal,
  `Error { Malformed }` "The map names a line that is no pass of a spindle job or no mark of a laser job." (`machine/job_map.rs`).
- `SubmitChangePlan` for a canonical job is `UnexpectedMessage`: the connector plans the change from its translation.

**C13 (2026-12-23): job store, line map, Continue and the turn (ADR 3vpj decisions 4, 5, 7 and 8).**
- Translate once, at assembly. `jobs/<id>.gcode` holds the translated text, and `jobs/<id>.blocks.json` beside it holds
  the map, the change and probe blocks, the crate version and the config `base`.
- The job is never translated again. An older connector ignores the file.
- Continue: today's candidates on the stored text, minus lines inside change or probe blocks.
- PR 752's shift and turn run on the translated lines and keep their count, so the map holds. Slice 1 starts after PR
  752 merges.
- LinuxCNC gets its own modal reader, chosen by a `match` on the kind.

**C14 (2026-12-23): LinuxCNC takes jobs by a file run (ADR 3vpj decision 9).**
- Step 0, the probe of `linuxcncrsh` on the LinuxCNC 2.9.9 simulator, ran on 2026-12-23: the file run works
  (`set open` with an absolute path, `set run`), queued MDI works too, the facts are in decision 9. Slice 1 builds the
  file run from the connector's own stored file. Queued MDI is not chosen (about 10 lines per second, no per-line
  progress).
- Frage 0faj covered the case that neither works. It did not occur, so 0faj decides nothing for slice 1. The customer's
  words ("LinuxCNC is mandatory. But the connector must be able to do it.") hold as built: the connector itself runs
  the job, with no separate program.
- The connector must run on the LinuxCNC host, as for settings today (rgmg decision 6, the "Curvyo adapter"). This is
  no new platform constraint; the PR's demo list names it in one line.
- Verify before run **(Proposal)**: drain `get error` to `ERROR OK`, `set open`, then require `ERROR OK` and
  `get program` equal to the path before `set run`, because an ACK means only "received" and a failed open reruns the
  old program. IDLE alone is never Done; `get error`, `get estop` and `get machine` classify the end.
- Continue per Decision 8g5t now has its way: an entry file opened by the same sequence and run from its first line,
  never `set run <line>`.
- The `M6` wait (S1-C31; the lead's decision, 2026-12-23, Proposal, vetoable at the demo). `linuxcncrsh` reports
  nothing during the wait; only HAL does (`iocontrol.0.tool-change` TRUE). The connector, which runs on the LinuxCNC
  host for jobs anyway, reads that pin with `halcmd getp`. The call is in `curvyo-connector-io`, read-only, and never
  `setp`.
  - Not chosen: inferring the wait from the job text. An `M6` for the loaded tool does not wait, so an inference would
    show a wait that is not there.
  - If `halcmd` is not found or fails, the job shows plain Running and S1-C31 is reported as not met on that host.
    Nothing is guessed.
  - The wait ends at the controller only. Curvyo's Resume does not end it (probe).
- The words for a `NAK` while the machine is on (another session took control) are the spec's default in S1-C42,
  "No control of LinuxCNC", confirmed (Proposal).
- Homing was not tested (the simulator has `NO_FORCE_HOMING = 1`). A not-homed refusal surfaces through the `get error`
  text like any other refusal; there is no extra criterion in slice 1 (Proposal; ADR 3vpj decision 9, "Homing").
- Always:
  - no `set machine on` and no `set estop off`;
  - spindle jobs only (Decision z3bf);
  - Continue per Decision 8g5t;
  - `mill-linuxcnc` becomes sendable in Curvyo (`3q0n` S10a-C1 changes, in the spec's table).

**C15 (2026-12-23): the config type, file and versions (ADR x7wr decisions 1 to 3 and 6; needs-customer, persistence;
Frage 2xpa B, 2026-12-23).**
- `MachineConfig` lives in the crate and has its own `format`, with `connector.toml`'s rules: read 1 to N, write the
  lowest, refuse unknown fields.
- One optional section per job mode, `spindle` and `laser`, each with its own dialect key and program lines. The
  change description and the changer are in `spindle`. The air choice is in `laser`. A job is translated with the
  section of its E1 mode; a missing section means the kind's defaults.
- The config holds no maximum (Frage 7c26 A, 2026-12-23): the controller's `$30` scales a laser's `S` for a moved
  machine, and the machine-differences block shows where the profile's Max power differs. Export from the app's copy
  scales with the profile's Max power, as today **(Proposal)** (ADR x7wr decision 1), so Export and Send differ where
  the two differ. C7's `S` maximum for a kind
  that reports none is not in format 1 either, because every kind that takes laser jobs in slices 1 and 1b reports
  `$30` (the GRBL family; LinuxCNC takes spindle jobs only, Decision z3bf). A later format adds it with such a kind.
- Format 1 holds today's profile fields with today's air choice, and no peck re-entry. The logical output map is format
  2, in slice 2. Since 2026-12-26 (C25) it also holds the change height and the spin-up; a laser job's "home first" is
  the page's Start and travels in the job's text.
- The file is `machine-config.json` in the state directory. It is written atomically, and `base` is its SHA-256. Reset
  keeps it (Frage 2xpa B).
- An older or downgraded side is tolerated as in ADR x7wr decision 6.

**C16 (2026-12-23): the config messages (ADR x7wr decision 4).**
- `GetMachineConfig` is any paired client's. It is answered `MachineConfig`, and a push follows on each change.
- `SetMachineConfig` is an owner's. Its refusals:
  - `InvalidConfig` with the field;
  - `ConfigChanged` (new code, `ErrorCode::ALL` 30), followed by the current `MachineConfig`.
- `InvalidConfig` names the field as a dotted path (`spindle.change.safe_z_mm`), its value and the rule (texts in C18).
  Where the connector knows no travel, it checks no position.
- Format 1 has **no merge per field or section**. `base` is one SHA-256 of the whole file, so a stale `base` is
  `ConfigChanged` even when another owner changed only an untouched field of the other section. Nothing is stored.
  What the owner sees is `ux-notes.md` 2.4:
  - the field or Set up step keeps the typed text, and every other row takes the current values from the answer;
  - a field shows "Changed by another owner" under it (the 3 s write alert);
  - a Set up step shows "Changed by another owner. Nothing was stored.";
  - the second commit, a deliberate second press, writes on the new `base`.

  A merge rule would be a second conflict model for a rare case (ADR x7wr decision 4).
- Header and footer lines are never refused.
- A held job keeps its translation, and its row shows nothing new (S1b-C29).
- There is no `curvyoctl machine-config get` or `set` (Frage 9xh5 C, 2026-12-24).

**C17 (2026-12-23): the app's copy and the migration (ADR x7wr decision 7).**
- The copy lives in the existing profile fields, through a lossless pair `config_from_profile` and
  `profile_with_config`, tested over the 3q0n profile goldens.
- The `cnc-core` pair reads and writes the `spindle` section, the `laser-core` pair the `laser` section.
- "Moved" is per job mode: Curvyo sends canonical text only for a job whose mode has a section at the connector, and
  dialect text from the profile otherwise.
- "Moved" and "connected" are derived while connected and never stored. While the connector is out of reach the Setup
  row is absent and the copy stays editable as today (Frage hcqq B, 2026-12-23), in the browser build too (Frage 0wpc
  B). No "moved" or "connected" state enters the page copy, and no dqvc feature is added; the page copies keep their
  copy (Frage vg4t B, C22).
- A difference at connect leaves the copy untouched until the owner picks (S1b-C19). Nothing is held aside.
- Move is offered when the connector holds no section for the profile's mode ("holds no config" is per mode). It sends
  `SetMachineConfig` on the current `base` (`null` when the connector holds no config file at all), with the profile's
  mode section added to the sections the connector already holds (ADR x7wr decision 7).
- Setup edits on the connector are not undoable (Frage 0wpc B, 2026-12-23; changes accepted behaviour on his word). A
  `SetMachineConfig` is no History step, Ctrl+Z skips these rows, and no undo write path is built.
- The app stores nothing for the config: no `base`, no "moved" mark (Frage hcqq B). Not chosen: hcqq A's stored mark
  for read-only offline rows.
- Send job... (a file from disk) sends a file whose first line that is not blank and not `%` begins with
  `(curvyo canonical` (the E1 line, whatever its version or mode) as a canonical job, `rs274ngc`, and any other file
  as `gcode`, as today (Frage 0wpc B; ADR 3vpj decision 1). When the
  connector's `formats.canonical` lacks the file's E1 version, the app refuses the file and never sends it as `gcode`
  **(Proposal)**.

**C18 (2026-12-23, aligned on the second pass with the spec and `ux-notes.md`): the words of every refusal.** One
text per case. "Connector text" is the connector's message, `detail.text` or the `Error` message. "Shown" is where the
app shows it, in the words of `ux-notes.md`. `curvyoctl send` and `ux-notes.md` 1.8 are not built (Frage fssz C,
2026-12-23), so no CLI row is here.

| Case | Code or reason | Connector text | Shown |
|---|---|---|---|
| a parse rule | `NotCanonical` | one text per case in ADR bw87 decision 9 (E1, E1 version, line length, comments, `/`, numbers, words, once-per-program words, `T` without `M6`, missing `R`/`Q`/`I J`, after the end, E5, unknown extensions) | app: the same words, except the E1 version, which the app's parser words "... needs a newer Curvyo" (bw87) |
| a word the dialect lacks | `NotCanonical` | "Line 1,234: M4 is not in the mill-mach3 dialect" | the same words |
| an output in slice 1 | `NotCanonical` | "Line 1,234: output 3 is not mapped on this machine" (S1-C10, until slice 2) | the same words |
| mode against the GRBL laser mode or the `mode` field | `ModeMismatch` | today's words | as built |
| a laser job on LinuxCNC | `ModeMismatch` | "LinuxCNC takes spindle jobs only for now" (S1-C28) | Send greyed with the same words; Send job...: "Not received: LinuxCNC takes spindle jobs only for now" |
| motion on LinuxCNC | `NotForController` | "Not for LinuxCNC yet" (S1-C27) | Home, Jog, Frame greyed with the same words |
| a LinuxCNC job without `ini` | `NotForController` | "Jobs need the Curvyo adapter on the LinuxCNC host" (rgmg's name for the connector on that host) | Send greyed with the same words |
| Start on LinuxCNC, off or in E-stop | `WrongState` | "LinuxCNC is off" (S1-C42) | Start greyed "Controller state: Machine off" or "Controller state: E-stop"; a Start that races the state: "Not started: LinuxCNC is off" |
| Start on LinuxCNC, machine on, a `NAK` (control lost to another session) | `WrongState` | "No control of LinuxCNC" (S1-C42) | "Not started: No control of LinuxCNC" |
| a laser job, the controller reports no `$30` (or 0, or above 65535) | `NotCanonical` | "The controller reports no S maximum" (line 1, word `S`; a laser's power is never scaled to a guessed maximum) | the same words |
| a map line that starts no block | `Malformed` | "The map names a line that is no pass of a spindle job or no mark of a laser job." (today's text) | as built |
| a change plan for a canonical job | `UnexpectedMessage` | "The connector plans the tool change of a canonical job" (S1-C23) | none (the app sends no plan for it) |
| config: a position outside the travel | `InvalidConfig` | "spindle.change.position.x: 900 is outside the travel (X 0 to 800)" | the field's refusal look with S7-C4's words (2.4); at Move: "Not moved: <the row's rule>" (2.2) |
| config: safe Z above the Z travel | `InvalidConfig` | "spindle.change.safe_z_mm: 5 is above the Z travel (Z -60 to 0)" | as the row above; at Move: "Not moved: Safe Z is above the machine's Z travel." (2.2) |
| config: safe Z below the Z travel | `InvalidConfig` | "spindle.change.safe_z_mm: -70 is below the Z travel (Z -60 to 0)" (2.8) | as the row above |
| config: a pocket near another | `InvalidConfig` | "spindle.changer.pockets.3: within 1 mm of pocket 2" | as the row above |
| config: a number outside its range | `InvalidConfig` | "<path>: <value> is outside <min> to <max>" | as the row above |
| config: a dialect key of another controller or mode | `InvalidConfig` | "spindle.dialect: mill-linuxcnc is not for a GRBL controller" | not reached from the app: such rows are `aria-disabled` "Not taken by <connector>" (2.6) |
| config: a changer the dialect cannot use (stored, and again when a job is taken) | `InvalidConfig`; `NotCanonical` at a job | "spindle.changer.path: the controller's changer macro needs grblHAL", "spindle.changer.path: the changer's written moves are for GRBL and grblHAL only" (the app's Output check says the same in its own sentence) | at Move: "Not moved: <the row's rule>"; at Send: "Not received: <the words>" |
| a job: a tool of the program in no pocket of the changer | `NotCanonical` | "Line 15: T2 is in no pocket of the magazine" (the line of the tool's first change) | the same words |
| a job: a plate on the workpiece with no touch point | `NotCanonical` | "Line n: a plate on the workpiece needs its touch point in the machine config or the job's stock centre" (C25, 2026-12-26: the stock's centre is job data, sent as E7; the app always sends it where it is needed, so only a foreign file meets this) | the same words |
| a laser job: the air marker's add-on is not configured on the connector or takes no flow steps | `NotCanonical` | "The air add-on air-pump is not configured on this connector", "The air add-on air-pump takes no flow steps (set flow = true)" (the translation writes percent steps, and a marker no add-on answers is only a comment, so the laser would run without air) | the same words |
| a canonical job whose translated text has a byte outside printable ASCII (a header line typed with one) | `NotAscii`, no line | none (the config's line is stored as typed, so there is no line of the job to name) | "Not received: <the reason's words>" |
| a job-time refusal of the stored section against the controller (a key, a position) | `NotCanonical`, line 0 | the words of a `Set` (the field path first), never a line of the job | "Not received: spindle.dialect: mill-linuxcnc is not for a GRBL controller": the path is the operator's name of the field (ux-notes.md 2.4) **(Proposal)** |
| config: an unknown field | `InvalidConfig` | "unknown field spindle.changer.drawbar_wrd" (S1b-C6) | not reached from the app |
| config: a newer format | `InvalidConfig` | "format: 3 was written by a newer version (this one reads 1 to 1)". N is 1 while format 1 is the only one, and it rises with format 2 | not reached from the app |
| config written by a member | `OwnerRequired` | today's text | no Move and no write for a member; a raced press: "Not moved: this app is a member" |
| config: a stale `base` | `ConfigChanged` | "Changed by another owner" | 2.4: under the field, or "Changed by another owner. Nothing was stored." under a Set up step |
| config: a stale `base` at Move | `ConfigChanged` | "Changed by another owner" | "Not moved: Changed by another owner" under the Setup row (2.2) |
| a canonical job, stored config newer (downgraded connector) | `NotCanonical` | "This machine's config needs a newer connector" (S1b-C6) | Send greyed with the same words |
| a word the writer cannot place or say yet | `NotCanonical` | "Line 1,234: G81 below the safe height cannot be translated yet"; likewise "a tool change below the safe height", "M4 right after a tool change", "M0 before the spindle start", "a drill cycle before the first Z move", "a program without a G0 Z lift", "a first G0 Z at or below Z0", "an arc whose end is not on its circle" (bw87 decision 9, 2026-12-24) | the same words |
| `write_dialect` called with a key it does not know or of the other mode | local, the caller's | "the dialect mill-foo is not known here", "laser-grbl is not a dialect for a spindle job" (no line; the connector checks key and mode first and answers with the rows above) | none |
| a canonical job, key unknown to the connector | `NotCanonical` | "This machine needs a newer connector" (S1b-C23) | Send greyed with the same words; never another dialect |
| key unknown to the app's crate | local, in the app | none | Export greyed "This machine needs a newer Curvyo"; Send stays enabled |
| config newer than the app's crate | local, in the app | none | rows read-only "Needs a newer Curvyo to edit"; Export greyed "This machine needs a newer Curvyo" |
| Send job..., an E1 file, the connector lacks its canonical version | local, in the app | none | `ux-notes.md` 1.4: "Not received: Line 1: canonical 2 needs a newer connector" for a too-new E1 version, and "Not received: This connector takes no canonical jobs; it needs a newer connector" for a connector with no canonical capability (Frage 0wpc B; nothing sent, never as `gcode`) |

**C19 (2026-12-23): wasm32.**
- `machine-formats-core` builds for `wasm32-unknown-unknown`. While it is a member, CI finds it by its suffix; after the
  cut, it is appended by name, and its own CI also builds it.
- `cnc-core`, `laser-core` and `connector-core` stay wasm32 with the new edge.
- `base` is hashed in core with `sha2`, which core already uses; no new crate enters core.

**C20 (2026-12-23, checked on the second pass): the order of slice 1.**

**Precondition: PR 752 is on main.** Nothing of slice 1 from step 1 on starts before it, and the branch is cut from
main after it. Step 0 ran early, on 2026-12-23, because it changed no code in either repository. PR 752 holds `turn/`, the split `message/` and the vendored machine database. Steps 2 and 5 and slice
1b build on them (C13, S1-C26, S1b-C24). On 2026-12-23 it is still open (`origin/story/continue-job-and-machine-database`
is not on main).

Each step leaves the full gate green.
0. **Done 2026-12-23.** Probe of `linuxcncrsh` on the LinuxCNC 2.9.9 simulator of `curvyo/machine-simulations` (its
   main branch unchanged, no spike branch). It found the file run and queued MDI; the result is ADR 3vpj decision 9,
   and slice 1 builds the file run (C14). Frage 0faj no longer matters.
1. Pay the debts in place, against today's goldens (no fixture changes):
   - make `CHORD_TOLERANCE` public (S1-C5);
   - build the guide's rows from typed change steps (S1-C4);
   - a test that the generator stands at its safe height before every drill cycle (S1-C1, S1-C14).
2. Add the empty member `machine-formats-core` with CI edges (S1-C4). Move the CNC writer behind `Program`: `git mv`,
   then `CncJob` → `Program` in `cnc-core`, with every CNC golden byte for byte (S1-C1). The one sentence of S1-C4 is
   reworded and its fixture lines re-blessed in this move's commit and in no other. Then the laser writer (S1-C2), then
   the API test (S1-C3).
3. The text form. First the size and time test of S1-C19 (R3) in `curvyo-cnc-core/tests/canonical_budget.rs` and
   `curvyo-laser-core/tests/canonical_budget.rs`, thread CPU time through a
   `tests/cpu_time/` module like `curvyo-document-core`'s; the numbers go into the PR, and a large value is a debt entry, never a
   block. Then writer, parser, E1 to E5, the number grid and the refuse goldens (S1-C6 to S1-C17, S1-C41). No wire yet.
4. The translator with its line map and the kinds' defaults: `all_words` and `hello_mill` goldens (S1-C10, S1-C18).
5. The connector:
   - intake, capability fields, store and map, the connector-built plan, block-keyed maps and goldens (S1-C20 to
     S1-C23, S1-C38);
   - Continue on canonical jobs and the turn (S1-C24 to S1-C26).
6. LinuxCNC by the file run (ADR 3vpj decision 9): the modal reader, the link with verify before run, the read-only
   `halcmd getp` of the `M6` wait, `stop_only` narrowed and `can_send` (S1-C27 to S1-C34, S1-C42). The simulator rerun also checks a `.gcode` file name (the probe
   opened `.ngc`); the probe's scripts are in `target/machine-simulations/probe/scripts/`. The *Simulator* criteria are the tester's checklist, listed in the PR, not gate tests.
7. Not built: `curvyoctl send` (Frage fssz C, 2026-12-23; S1-C35 to S1-C37).
8. The full gate, then the PR. It is opened when the customer can run a LinuxCNC job (step 6), the slice's only demo
   (CLAUDE.md §4; ADR 3vpj Consequences). The cut is not part of slice 1 (C10).

**C21 (2026-12-23): the order of slice 1b.**
1. The config type with serde, its two sections, its format and goldens, and the lossless profile pairs (S1b-C1).
2. The connector's store, Reset (S1b-C28) and messages (S1b-C2 to S1b-C7) (S1b-C8 is not built, Frage 9xh5 C).
3. Translation with the config and `SubmitJob.tools` (S1b-C9 to S1b-C12, S1b-C21), held jobs (S1b-C29) and Continue for
   a described change (S1b-C26).
4. The app's copy, R4's "Update <n> pages" after a taken config (Frage vg4t B, C22), editing with no History step for
   a connector write (Frage 0wpc B), offline editing as today (Frage hcqq B) and the Setup row, after `ux-notes.md`
   (S1b-C13 to S1b-C19, S1b-C22 to S1b-C24, S1b-C27); the block of a differing copy has Keep alone (Frage 9xh5 C).
5. The switch: Curvyo sends canonical text for every job whose mode has a section at the connector (S1b-C20), and
   Send job... sends a file that begins with the E1 line as `rs274ngc` (Frage 0wpc B, C17). It comes last, so every
   step before it is invisible.
6. The notes in 3q0n, hg07, 5r7c and qyhc (S1b-C25), and in ADRs 0039 and 0098 that R4's offer also follows a taken
   config (C22).

**C22 (2026-12-23): page copies of a moved machine (Frage vg4t B, customer 2026-12-23; ADR 0039, ADR 0098 decision 5;
ux-notes 2.10).**

Context:
- A page's copy (`mfg_profile` and the CNC copy, ADR 0039) holds the same keys as the record for the dialect pick,
  the program lines, the tool-change description, the changer and the air choice (ADRs hg07, 5r7c, qyhc).
- The writers write from the page's copy (hg07), so Export reads the page, not the record.
- Today a record change reaches a page only through ADR 0098 R4: after a local edit, the offer "Update <n> pages". A
  record that changed otherwise leaves the page showing "Differs from profile" (R3). The library never writes a page
  by itself (R1, R5). This is the customer's answer Frage 434 C.
- A push from the connector is no local edit. Without a rule for it, every open page would show "Differs from
  profile" for rows nobody here edited, and nothing would offer to update them.

Options (the letters of Frage vg4t):
- A. The page copies follow silently, in the config's fields only. Not chosen (customer, 2026-12-23).
- **B. The pages keep their copy, and R4's offer "Update <n> pages" also stands after the config was taken (chosen:
  the accepted answer Frage 434 C stands).** Cost: until the owner presses Update, a page shows "Differs from
  profile" and Export writes its old lines while Send uses the connector's config.
- C. Leave the page copy and exclude those keys from "Differs" while the machine is moved. Lost: Export writes from the
  stale page copy unseen, so the screen, Export and Send disagree (against S1b-C13).

Decision:
- **Which pages.** Every page of the open project whose copy id names the profile record of a machine that is moved for
  that page's mode (C17).
- **Which keys.** Only the keys of the rows of `ux-notes.md` 2.1: the dialect pick, the program lines, the
  tool-change description with its probe fields, the change height and the spin-up (C25, 2026-12-26), the changer and
  the air choice. Max power is not one of them: the
  config holds no maximum (Frage 7c26 A, C15), so it stays the profile's row, and a difference to the controller's
  `$30` shows in the machine-differences block. Size, origin, feed, power, capabilities, fixture sets and the `0150`
  fills keep R3 and R4 as today.
- **"The config was taken"** means any change of the record's copy from the connector: a push (another client's write
  or this owner's own) and Keep in S1b-C19.
- **The offer.** After the config was taken, the machine's body shows R4's inline confirm "Update <n> pages" or
  "Keep", as built, for a push too **(Proposal)**. It counts the pages whose copy equalled the record before, and it
  ends as R4's offer ends. Update is its own undo step "Update pages from <machine>", as built; it writes pages, not
  the connector, so Frage 0wpc B does not touch it.
- A page not updated shows "Differs from profile" with Reset from profile (R3). No page is written without the
  owner's press, so ADR 0098 decision 5 stands.
- **Offline.** Not connected (Frage hcqq B), R3 and R4 act on these keys as today.

Notes: ADRs 0039 and 0098 get a note in slice 1b's PR (C21 step 6) that R4's offer also follows a taken config.

### Criteria against the ADRs

The product owner restated S1-C3, C10, C20, C23, C38 and S1b-C1, C24 to these decisions on 2026-12-23, and the earlier
list of criteria not buildable as written is closed. What remains:
- **S1b-C24:** the database entries carry `controller` (`grbl` 30, `grblhal` 3, `redline` 3, `buildbotics` 3,
  `carbide-motion` 1, read on PR 752) and no dialect key. The key comes from a `controller` → key table in
  `connector-core`, as the criterion says.
- **S1-C30 to S1-C34, S1-C42** are buildable by the file run (step 0 done 2026-12-23, ADR 3vpj decision 9). S1-C31
  reads the `M6` wait from HAL with `halcmd getp`, because `linuxcncrsh` reports none (C14).

### Customer questions

None of the architect's own. The Fragen behind these decisions are stated once, in the spec's "Customer questions".
Answered 2026-12-23: js0z A (C8, C10, ADR g155), 2xpa B (C15, ADR x7wr), vg4t B (C22, ADR x7wr decision 7), fssz C,
hcqq B, 0wpc B and 7c26 A; 0faj in his words, and moot since step 0 found the file run (C14); 2026-12-24: 9xh5 C;
2026-12-26: r4q1 "no fallback, extensions" (C25) and ndek A.

**C23 (2026-12-24, architect's review of step 4): notes on the translator.**
- S1-C18 and the line map: the lines of a `T<n> M6` change, its hold pause included, name the `T<n> M6` block (the
  plan's Proposal, accepted); the spec's S1-C18 is restated by the product owner's wording of the same date.
- ADR g155 decision 1 as built: the translation's refusal is `Refusal` (the parse's own type, one text function for
  both), not `TranslateError`; `Translation` carries `text`, `line_map`, `holds` (the manual changes' hold steps, empty
  for a laser job) and `warnings`; the controller facts are `Facts` and the dialect key a `&str`; the entry lives at
  `gcode::canonical::write_dialect`. Step 5 reads `Translation.holds` for the connector-built plan.
- Dialect keys are `mill-grblm3` and `mill-grblstm` (the code's spelling, which the dialect files, goldens and tests
  already use); ADR 3vpj and the spec said `mill-grbl-m3` and `mill-grbl-stm` and are aligned.

**C24 (2026-12-25, architect's review of steps 1 to 6): what the slice PR needs.** Each is **(Proposal)** unless it
names a customer answer.
- **`dialect_keys` is per controller kind, not per family** (decides the lead's item d; ADR 3vpj decision 2, note of
  this date). A key is listed only when the controller takes every word that key writes: `mill-grblhal` writes `G81`,
  `G98` and `T<n> M6`, which GRBL 1.1 refuses (error 20) in the middle of a job. GRBL: `mill-grbl`, `mill-grblm3`,
  `mill-grblstm`, `laser-grbl`. grblHAL (banner `GrblHAL`): those four and `mill-grblhal`, `laser-grblhal`. LinuxCNC:
  `mill-linuxcnc`. The golden `welcome_formats.json` names a grblHAL controller so that it keeps its six keys; a
  second test checks GRBL 1.1's four. The app's Send reads the list (`send_key_cause`), so a grblHAL page on a GRBL
  1.1 connector is greyed: a change of accepted Send, which the customer chose in Frage vd22 (answer A).
- **The writer's start at 0, 0, 0 blocks the slice PR** (item i; S1-C43, the product owner's of this date). The
  connector now translates a foreign file, and `G0 X0 Y5` as a first move is written `G0 Y5`: X stays wherever it
  stood and the next plunge cuts there. The fix is on this branch, in its own commit, because the writer moved here
  and a `fix/` PR on main would conflict with the move. The writer's position starts unknown per axis, so the first
  move writes every axis it names. Only the goldens whose first move goes to 0 on an axis change; the PR lists each.
- **Tool names of a multi-tool canonical job and the header "Work zero: front left corner of the page"** (item i)
  wait for slice 1b (`SubmitJob.tools`, the config). In slice 1 no client sends canonical text (no `curvyoctl send`,
  Send job... switches in 1b, C21 step 5), and both are comments: no move changes.
- **`units.rs` is not trimmed in slice 1** (item j). Before the cut's tag `v0.1.0`, `machine-formats-core` exports
  only the units its writers read, and the generator-only units go back to `curvyo-cnc-core` (C9, note of this date).
  The bare `f64`, `&'static str` and integers of the public `Program`, `Step` and the laser program are a debt that is
  paid before that tag (`docs/technical-debt.md`, same date), because a published shape is no longer cheap to change.
- **C10's `--path` list** (item j). The moved and moved-from paths, with no earlier name on main (checked with
  `git log --follow` on 2026-12-25): `curvyo-cnc-core/src/gcode/{canned,chords,m6_change,manual_change,pass_starts,
  rules,text,writer,header,changer_write,setup_change}.rs`, `curvyo-cnc-core/src/gcode/dialects/*.rs` (the
  spellings moved), `curvyo-cnc-core/src/units.rs`, `curvyo-laser-core/src/job_write.rs`, `job_write_addon.rs` and
  `job_write_grbl.rs`, and `machine-formats-core/`. Not listed: `curvyo-cnc-core/src/gcode/mod.rs`, whose history is
  mostly the generators'; the writer loop's history before the move stays private (accepted).
- **The wait line names the `M6` line** (item h). `linuxcncrsh` reports the last motion line before the `M6` during
  the wait (probe), and the GRBL pause line names its `M0` (`paused_line`). The app shows "Paused at line <n>: Waiting
  for the tool change at the controller" with n the first line after the reported one that holds an `M6`, read over
  lines without motion only, from the job text the app sent; without that text, or with no such line, n is the
  reported line. Progress and Continue keep the reported line: only the words change.
- **LinuxCNC homing is a level** (item g). Its homed state is the three `get joint_homed` answers, not an edge: the
  controller tells the job machine "homed" whenever they all read YES after anything cleared the machine's flag (an
  alarm, a lost link) and "not homed" when one reads NO. Without the second, a Continue on a machine homed again at the
  screen would stay `HomeRequired`, and an unhomed one would get a `G53` retract with soft limits off.
- **A Done needs a drained `get error`** (item g). The end is Done only with `ERROR OK` read, E-stop off and the
  machine on (ADR 3vpj decision 9, "Progress and end"); an end whose error read timed out is interrupted with "LinuxCNC
  did not report how the program ended".
- **The Z top of a LinuxCNC continue is in millimetres** (item g). The INI's `MIN_LIMIT` and `MAX_LIMIT` are in
  `[TRAJ] LINEAR_UNITS`; `mm` or `metric` is taken, `inch`, `in` or `imperial` is scaled by 25.4, anything else or
  none gives no travel ("Retract height unknown").
- **C18, more rows** (the built words; LinuxCNC only):

| Case | Code or reason | Connector text | Shown |
|---|---|---|---|
| Resume during the controller's `M6` wait | `WrongState` | "Confirm the tool change at the controller" | Resume greyed with the same words |
| Pause or Resume `NAK`ed during a run | none (status detail) | "No control of LinuxCNC" | the status line |
| a continue whose tool is not in the spindle | Continue refused | "Tool n is in the spindle, the job is at tool m" | the Continue bar |
| a continue while LinuxCNC names no tool | Continue refused | "LinuxCNC did not report the tool in the spindle" (new) | the Continue bar |
| `set run` not answered, or the link lost after it | interrupted | "LinuxCNC did not answer after the program was started" / "Lost the link to LinuxCNC" | the job's failed line |
| an end that was not read | interrupted | "LinuxCNC did not report how the program ended" | as the row above |
| the open did not take | Start refused | the `get error` text, or "LinuxCNC did not open the job file" | "Not started: <text>" |
| errors that do not drain | Start refused | "LinuxCNC keeps reporting errors" | "Not started: <text>" |
| a change plan or a Restart from line on LinuxCNC | `NotForController` | "Not for LinuxCNC yet" | none (the app sends neither) |

**C16/C18, note (2026-12-25, architect review of slice 1b step 1): a line break inside a program line.** The config
reader refuses a header or footer line that holds CR or LF, with the dotted path (`spindle.header[1]`): a line break is
not a "doubtful line" that C16 keeps as typed, because the translator would stream it as extra commands. Step 1 owns the
read-side refusal; steps 2 and 3 own that `SetMachineConfig` words it as `InvalidConfig` (C18) and that the translator
writes each line as one line.

**Translator note for step 3 (2026-12-25).** `choice_of` in `curvyo-laser-core` maps a Controller drive to `analog` also
on plain GRBL, to keep the profile lossless. The translator must not write `M67` for `laser-grbl`.

## Decisions of slice 1b step 3 (review 2026-12-25) **(Proposal)**

- `SubmitJob.tools` carries `name` as well as `description` and `rpm`: the goldens print two texts (the header's
  description, the pause's name). `rpm` is on the wire for the app's table and is not read by the translation: the
  program's own `M3 S` words decide the speed. The crate's `ToolEntry` has no `rpm` and a `ToolNo`.
- Whenever a changer is stored, the section's description is not written (the app's Export does the same): a grblHAL
  macro changer writes `T<n> M6`.
- `{s_max}` stays as typed in a spindle job's lines (3q0n S3-C6's golden); S1b-C9 is read for a laser job, which has a
  maximum. The product owner restates S1b-C9.
- A stored file that names a dialect key this connector does not know (format 1, written by a newer connector) is held
  as it is, not moved aside; canonical jobs are refused with "This machine needs a newer connector" and dialect text is
  taken (S1b-C23). A file that is no JSON or breaks another rule of its own format is kept as `.damaged` as before.
- The air marker of a laser config is checked when the job is taken against the connector's own add-ons (id, `flow`).

## C25 (2026-12-26): no fallback, five extensions of the canonical interface (Frage r4q1; ADR x7wr decisions 9 to 12, ADR bw87 note of this date)

The customer answered Frage r4q1 on 2026-12-26 (his words, translated): "That should not exist. If it cannot be
expressed canonically we need a fitting extension." Frage ndek: A, as built. So the S1b-C20 fallback goes away: every
job whose mode has a section at the connector goes as canonical text and is translated there, and it reaches the
virtual GRBL as the same bytes as the dialect golden of the same job. Each choice is **(Proposal)** except the answer.

The rule: a value of the profile record goes into the config (the lossless pair carries it); a value of the page or the
session is job data and goes into the canonical text. Never a new `SubmitJob` field: an older connector ignores one
(a silent drop), but refuses an unknown E1 version or `(curvyo ...)` line by name.

| Case | Datum | Where | Shape | The connector checks |
|---|---|---|---|---|
| 1 | a change raised over a fixture (3q0n S9-C4, session state) | job: E6 | `(curvyo change_safe_z <z>)` before that `T<n> M6`, machine Z | a changer with written moves; z at or above the changer's `safe_z_mm`; z at or below the Z travel's top where known; no clamp; the probe's travel grows by the raise, as `with_safe_z` |
| 2 | change height, spin-up (profile fields) | config: spindle section | `change_height_mm: ChangeHeightMm` (0.5 to 1 000 mm, µm, default 30), `spin_up_s: SpinUpS` (0 to 30 s, ms, default 3); written only when not the default | the unit's range at `SetMachineConfig`; the change height is a work Z, not checked against the travel |
| 3 | the stock's centre for a plate on the workpiece with no stored touch point (scenario D, page geometry) | job: E7 | `(curvyo stock_centre <x> <y>)`, work X Y, once, before the first move | read only where the section's measure is `plate_on_stock` without `at_mm`; a stored touch point wins |
| 4 | a laser job that homes first (Start "Home, then machine origin", a page register) | job: E8 | `(curvyo home)`, laser only, once, before the first move | none beyond the grammar; the translator writes `$H` where the dialect writer does, and Require Home is unchanged |
| 5 | reference marks | nothing new | `SubmitJobMap { references, marks }` with `marks` named in canonical lines | `Blocks::to_output` maps them, as built in slice 1 |

Case 4 is not the config, against the lead's example: Start belongs to the page, and two pages of one laser with
different Starts would share one config value.

- **Versions.** E6 to E8 are canonical version 2. The writer writes the lowest version that holds the program, so every
  job without them stays `canonical 1` and every golden keeps its bytes. The connector reads `[1, 2]`. A connector that
  reads 1 only refuses "Line 1: canonical 2 needs a newer connector", and the app greys Send of a version-2 job with
  "This machine needs a newer connector" from `Welcome.formats.canonical`. The config stays format 1 (unreleased).
- **Lossless pairs.** The `curvyo-cnc-core` pair gains the two fields, and the round trip over the 3q0n goldens gains a
  profile with change height 45 mm and spin-up 7 s. The `curvyo-laser-core` pair does not change.
- **Gone with the fallback** (the implementer's, in slice 1b's PR): the `None` branches of `cnc/canonical_send.rs`
  `canonical_of` (raise, change values, scenario D) and of `curvyo-laser-core` `canonical_text` (homes) and the marks
  test in `output/send.rs`; S1b-C24's key check of a fallback job; the plan's fallback tests now assert the canonical
  path (same bytes through the connector) instead of the copy's dialect text.
- **For the product owner:** S1b-C20's fallback paragraph, the r4q1 question block, the "Send and Export differ" and
  "Scenario D (as built)" paragraphs of "Slice 1b, as built", and E6 to E8 in "The canonical form". **For UX:** the
  Setup rows of the change height and the spin-up (ux-notes 2.1); C22's key list gains both (above), so a differing
  value gets the S1b-C19 block and the ndek A grey-out, and a write is no History step (0wpc B) **(Proposal)**.

**C18, more rows (C25):**

| Case | Code or reason | Connector text | Shown |
|---|---|---|---|
| config: change height or spin-up out of range | `InvalidConfig` | "spindle.change_height_mm: 0.2 is outside 0.5 to 1000", "spindle.spin_up_s: 40 is outside 0 to 30" | as the range row above |
| E6 without a changer with written moves | `NotCanonical` | "Line n: a raised change needs a changer with written moves" | the same words |
| E6 below the changer's safe Z | `NotCanonical` | "Line n: change safe Z -20 is below the changer's safe Z (Z -10)" | the same words |
| E6 above the Z travel | `NotCanonical` | "Line n: change safe Z 5 is above the Z travel (Z -60 to 0)" | the same words |
| E6 to E8, parse rules | `NotCanonical` | the rows of ADR bw87's note of 2026-12-26 | the same words |
| a version-2 job, the connector reads 1 only | `NotCanonical` | "Line 1: canonical 2 needs a newer connector" | Send greyed "This machine needs a newer connector" |

**C26 (2026-12-26, architect's review of the no-fallback build, round 2).**
- The five cases go canonical. Crate edges, the wire (no `SubmitJob` field, `CANONICAL_VERSIONS` `[1, 2]`) and the
  unreleased config format 1 (two defaulted fields) keep C25.
- **One more dialect path (Proposal).** The Calibrate step's laser ticks (`machine_pane/calibrate.rs`, `{"do": "job",
  "dialect": "gcode"}`) stay dialect text on a moved laser. They are a measurement of the controller, written from its
  own `$30`, `$32`, `$110` and `$111`, and they carry no profile or config value. They are not a page's job, so r4q1
  does not cover them. ADR x7wr decision 12's list of the paths that stay dialect text gains them. The Frame stays a
  command (`connector_send_frame`), not a job.

**C27 (2026-12-26, architect's review of the no-fallback build, round 3: CHANGES REQUESTED, one small fix).**
- Kept: no dialect-text path is left for a page's job on a moved machine. `cnc_written(true)` gives `canonical: Some`
  whenever `config_sends_canonical` holds, and laser `send_job` branches on the same check only. The `None` branches,
  `canonical_context`, `canonical_text`, `LaserContext.homes` and S1b-C24's fallback key check are gone. The only
  dialect paths left are those of ADR x7wr decision 12: a machine that is not moved, Calibrate's ticks (C26), and
  Send job... with a plain file. Crate edges, the wire (`CANONICAL_VERSIONS` `[1, 2]`, no `SubmitJob` field, the version
  grey-out from `Welcome.formats.canonical`), config format 1 (two defaulted, skip-if-default fields) and the version
  rule (`Program::version`, every version-1 golden keeps its bytes) keep C25. The copy check takes both new fields
  through `profile_with_config`. Each of the five cases has a byte-equality test against the dialect text.
- **Must (§5 units are newtypes).** `machine-formats-core/src/gcode/canonical/setup.rs:29`: the new public
  `Setup.z_travel: Option<[f64; 2]>` becomes `Option<[Coord; 2]>`, converted once in `intake.rs` `canonize`. Do the
  same for `plan.rs` `JobFacts.raised` and `stock_centre` and the `um_mm`/`mm_um` pair in `spindle.rs`.
- Should: `curvyo-editor-wasm/src/session/output/send.rs` grew from 483 to 521 lines (§5 ~500): move the canonical
  version cause and the laser canonical branch into their own module, or justify the size in the PR.
- Should: `machine-formats-core/src/laser/canonical/from_laser.rs:59-72` records `first_move` only after the
  block-less `continue`. The dialect writer (`laser/grbl.rs` ~58) records index 0 unconditionally. Today only the
  final return travel has no block, and it is split off as `last`, so nothing is lost. Record the index before the
  `let ... else`, so that a later block-less move cannot drop the marks map silently.
- Nits: `cnc/canonical_send.rs:57` `unwrap_or(u32::MAX)` is a sentinel. Use `unwrap_or_else(|| unreachable!())`
  after its invariant comment, the crate's pattern. `pub use c::JobData as CanonicalData` (removed in the closing round, the type is `JobData`) gives one type two names
  (`curvyo-cnc-core/src/gcode/canonical.rs:8`); one name is enough. `plan.md` (the round-2 notes, "to know whether the
  job falls back") still describes the fallback as current.

## C28 (2026-12-27): slice 2, outputs (ADR 57jb)

Read on the branch at 65d5b85b6. ADR [57jb](../../docs/adr/57jb-logical-outputs-in-the-machine-config.md) holds the
decisions; it amends x7wr decisions 1 and 7, gy9m (Accepted, not edited) and e7py. C4 stands; where 57jb says more,
57jb decides. Each item is **(Proposal)** unless it names the customer.

**Placement.**

| Part | Where | What |
|---|---|---|
| Config types and rules | `machine-formats-core/src/gcode/config/outputs.rs` (new); `config/laser.rs` | `OutputEntry`, `OutputNo` (1 to 999), `OutputName`, `OutputKind`, `OutputTarget::{Pin { number: PinNo }, Hook { id, safe: AirFlow }}`; `AirChoice::Output`; `FORMAT_NEWEST` 2; the list rules with dotted paths in the type |
| Resolve and check | `machine-formats-core/src/gcode/canonical/outputs.rs` (new) | `Output` and marker to `Switch`; word/kind, `Q` range, cannot-stop rule; `Translation.hooks` |
| `Switch` | `machine-formats-core/src/gcode/switch.rs` (new) | `Pin` or `Hook`, and its lines |
| Dialect column | CNC dialect tables (`dialects/*.rs`), `laser::Dialect` | `pin_outputs`: `mill-grblhal` and `laser-grblhal` only |
| Typed programs | `gcode/program.rs`, `laser/program.rs`, `laser/grbl.rs`, `gcode/writer.rs` | `Extra::Switch`; `LaserBlock.switches`, `LaserProgram.end_switches` (both `BlockChange`: an output `Switch` or the air flow) |
| App writer | `laser/canonical/from_laser.rs` | `AirWord` in place of `air_pump: bool` |
| Lossless pair | `curvyo-laser-core/src/machine_config.rs` | the air's section field and its one `outputs` entry; other rows untouched |
| Connector intake | `curvyo-connector-core/src/canonical/intake.rs` | LinuxCNC refusal; `HookUse` against announced add-ons (`Held.unavailable`) |
| Add-on config, env, wire | `curvyo-connector-core/src/addon/{config,event,wire}.rs`, `config.rs` | kind `switch`; `CONFIG_FORMAT` 11; 0/100 for a non-flow `set`; `AddonEntry.value` |
| Message, access | `curvyo-connector-core/src/message/mod.rs`, `message/controller.rs`, `access.rs` | `SetOutput`; `Formats.config`; owner row |
| Safe value, hand switch | `curvyo-connector-io/src/hub/addons/outputs.rs` (new) | after `end`, `set <safe>`; `SetOutput`; the last value |
| Machine pane | `curvyo-editor-wasm/src/session/machines/config_link/outputs.rs` (new) | view and edits of the rows, `SetOutput`, the grey causes |
| Hand switch rules | `curvyo-connector-core/src/addon/hand.rs` (new) | `hand_switch`, `job_blocks_hand_switch`: which refusal a `SetOutput` gets |

**Decisions the code forced (each changes a criterion's text; restated in the specification, fix round 2).**
1. **S2-C7 contradicts S2-C8 and S2-C17 for a laser.** `curvyo-laser-core/tests/fixtures/output/addons/air_pump_hook.gcode`
   lines 16 and 17 write `G4 P0` and the marker straight after a burning `G1`: "the nearest motion before is a burn"
   would refuse the golden that S2-C8 keeps. At a laser's stop the beam is off (dark under `M4`, `M5` first under
   `M3`), so a laser job is never refused by S2-C7. A spindle job refuses a hook change only when the nearest motion
   before **and** after are both feed, arc or drill (a cut in progress); a rapid on one side allows it. The product
   owner restates S2-C7.
2. **S2-C15's number rule.** "The grblHAL output for a pin" gives the common `M67 E0` air no legal number (S2-C1:
   1 to 999). One rule: the lowest unused number from 1 for a pin and a hook alike, kept once written. Bytes are
   equal anyway, because the translator writes the pin's own number. The product owner restates S2-C15.
3. **S2-C11 has no air exception.** The GRBL modal reader (`connector-core/src/modal.rs`, `m`) refuses every `M6x`,
   `M67` of the air included: a restart after a pin word is refused today with its word ("Cannot rebuild the state
   before line n: M67"). Slice 2 keeps that, for every pin word, and builds no "Output k" words. Hook outputs are
   rebuilt by `values_before`, unchanged. The product owner restates S2-C11.
4. **S2-C13 "an older app never receives the new field".** `Addons` has no `deny_unknown_fields`; an older app
   ignores `value` (e7py) and shows a `switch` by its raw kind, outside its air pump pick
   (`frontend/src/lib/addonsView.ts`). No ask flag is built. Restated as "an older app ignores it".
5. **The grey "This machine needs a newer connector" (S2-C1, S2-C14)** needs a signal before a press: the new
   `Welcome.formats.config` (`[1, 2]`; absent is `[1]`). Without 2 the app writes format 1 on Move as slice 1b and greys
   the Outputs group; `SetOutput` is never sent. Text: `ux-notes.md`.
6. **S2-C4's words** name the dialect, not the controller: the translator sees the key (g7d3), and `mill-grbl` on a
   grblHAL controller has no `M64` either: "Line n: output 2 is a pin and mill-grbl writes no M64".
7. **S2-C6 refuses a missing or unsafe hook, not a failed last call.** A failed call sets `usable: false` until the next
   success; refusing on it would block every job until a hand switch succeeds. The job's `start` retries and
   criterion 51's pause applies.
8. **`outputs` is top-level.** Every app `SetMachineConfig` carries the connector's current `outputs` with only the
   air's entry changed; the profile pair holds only that entry; the S1b-C19 and C22 copy checks compare the air's
   entry and ignore the other rows, which have no profile field.
9. **Markers anywhere** (S2-C3, S2-C8): a hand-written marker becomes a hook switch in a spindle job too; the translator
   writes `G4 P0` before a marker that has none. `(curvyo addon air <v>)` stays the section's air pump in a laser job
   whose section has an air choice, so a slice-1b app's job still runs on a format-2 config.
10. **S2-C12 after a hand switch.** An add-on switched by hand with no job is owed `end` and its safe value at the
    link's loss and an alarm, as a job's is.
    `SetOutput` runs `start` when the add-on has had none since its last `end` (S2-C12 says "once since the
    connector's start"; a job's `end` closes the hook, so a later hand `set` needs a new `start`).
11. **A format-1 air choice beside `outputs`.** An owner may add a relay row while the air is still `Marker` or
    `Analog`; the config is then format 2 with the old variant. The type refuses an entry on that hook or analog pin,
    so one device never has two paths (S2-C2 gains the rule; S2-C15 is unchanged).

**Not touched.** The sync server; the project `format_version`; canonical version 1; the hook protocol 1; the limit of
2 add-ons.

**C18, more rows (C28):**

| Case | Code or reason | Connector text | Shown |
|---|---|---|---|
| a repeated output number | `InvalidConfig` | "outputs[1].output: 3 is also outputs[0]" | under the row |
| two entries on one hook | `InvalidConfig` | "outputs[2].target.hook: air is already driven by outputs[0]" | under the row |
| two entries of one kind on one pin | `InvalidConfig` | "outputs[2].target.pin: 3 is already driven by outputs[0]" | under the row |
| air output missing or digital | `InvalidConfig` | "laser.air.output: 4 is no output", "laser.air.output: 2 is digital" | under the Drive strip |
| more than 16 | `InvalidConfig` | "outputs[16]: at most 16 outputs" | under the group |
| an entry on the format-1 air's hook or pin | `InvalidConfig` | "outputs[1].target.hook: air is the laser's air pump" | under the row |
| pin on a dialect without pin words | `NotCanonical` | "Line n: output 2 is a pin and mill-grbl writes no M64" | the same words |
| `Q` out of range | `NotCanonical` | "Line n: Q 130 is outside 0 to 100" | the same words |
| word not of the entry's kind | `NotCanonical` | "Line n: output 2 is digital and M67 sets an analog output" | the same words |
| a cut in progress (spindle) | `NotCanonical` | "Line n: output 2 is on a hook and the machine cannot stop here" | the same words |
| any output on LinuxCNC | `NotCanonical` | "Line n: LinuxCNC takes no outputs yet" | the same words |
| hook add-on missing or unsafe | `NotCanonical` | "Line n: output 2: add-on relay is not available (missing)" | the same words |
| `switch` with `flow = true` | `connector.toml` | "addons[1].flow: a switch is on or off (flow = false)" | `curvyoctl` |

## C29 (2026-12-27): slice 3, Smoothie and Duet jobs (ADR fmbs)

Read on the branch at 0058282ed. ADR [fmbs](../../docs/adr/fmbs-smoothie-and-duet-take-jobs.md) holds the decisions and the
firmware sources (every firmware word unverified). It amends xc9v decision 6, 3vpj decision 8 and g155's public API (two
`Family` arms, two `Dialect` functions). The order is the customer's (Frage 8dpk); each item is **(Proposal)**.

**Placement.**

| Part | Where | What |
|---|---|---|
| Family | `machine-formats-core/src/gcode/canonical/translate.rs` | `Family::{Smoothie, Duet}`; `default_key` spindle only |
| Dialect facts | `machine-formats-core/src/gcode/dialects/mod.rs` | `Dialect::dwell_line(Dwell)`, `Dialect::mode_line()` |
| Family table | `curvyo-connector-core/src/canonical/family.rs` (new) | `row(Family) -> FamilyRow`; replaces the nine `== Family::LinuxCnc` checks and `intake.rs::family_name` |
| Keys, outputs | `curvyo-connector-core/src/canonical/intake.rs` | `dialect_keys` one key each; `check_no_outputs` by `FamilyRow.outputs` |
| Readers | `curvyo-connector-core/src/modal/plain.rs` (new), `modal.rs` | `Reader::{Smoothie, Duet}`: own words first, then GRBL's `Modal::line` |
| Entry | `curvyo-connector-core/src/restart/plain.rs` (new) | `plain_entry(modal, retract, dialect)` |
| Doubles | `curvyo-connector-core/src/virtual_smoothie/`, `virtual_duet/` (new) | pure, wasm32; the virtual GRBL's parse, arc and planner functions for motion |
| Smoothie link | `curvyo-connector-io/src/smoothie/stream.rs`, `job.rs` (new); `mod.rs` split if over ~500 lines | ping-pong, `?` poll, hold, Ctrl-X and `M999` |
| Duet link | `curvyo-connector-io/src/duet/http.rs`, `response.rs`, `run.rs` | keep-alive HTTP/1.1, session, upload and read-back, `M32`, poll |
| Held-job Stop | `curvyo-connector-io/src/controller.rs`, `hub/stop_only.rs` | `Controller::abort_held` (default: today's Stop) |
| Hub | `curvyo-connector-io/src/hub.rs` (~241), `controller_link.rs` | `.speaking(..).of_family(..)` for both; `FamilyRow.reports_homed` makes require-home inert for Smoothie; a 0-byte read with nothing in flight reopens silently (`Controller::board_closed`) |
| Examples | `curvyo-connector-io/examples/smoothie_virtual.rs`, `duet_virtual.rs` (new) | pty and TCP; TCP HTTP |
| App | `curvyo-cnc-core/src/gcode/dialects/{smoothie,duet}.rs`; `curvyo-editor-wasm/src/session/output/send.rs`; `frontend/src/lib/machineControls.ts` | `can_send` true; the `mill-linuxcnc` checks become one table key -> controller name |

**`FamilyRow`** (one `match`, g7d3's pattern):

| Column | Grbl | GrblHal | LinuxCnc | Smoothie | Duet |
|---|---|---|---|---|---|
| `name` | GRBL | grblHAL | LinuxCNC | Smoothieware | Duet |
| `outputs` (takes `M62` to `M68`, markers) | yes | yes | no | no | no |
| `laser` (takes laser jobs) | yes | yes | no | no | no |
| `homed_at_controller` ("<name> is not homed", `WrongState`) | no | no | yes | no | yes |
| `names_travel` (no travel and no plan: "Retract height unknown") | no | no | yes | no | yes |
| `tool_from_controller` (`tool_mismatch`) | no | no | yes | no | no |
| `reports_homed` (`require_home` can be met) | yes | yes | yes | no | yes |
| `refuses_measuring_change` (a plate or sensor change is refused, not ignored) | no | no | no | yes | yes |
| `entry` | mill or sensor | mill or sensor | `linuxcnc_entry` | `plain_entry` | `plain_entry` |

**Decisions the code forced (each changes a criterion's text; for the product owner).**
1. **S3j-C4, Pause and Stop on Smoothie.** Smoothieware V1 has no feed hold (`!` and `~` are V2 only), and `suspend` and
   `abort` belong to `play`, not to a streamed job. Pause holds the stream, and the job is Paused once the board reports
   `Idle` (after its queue of up to 32 moves). Stop of a Paused job sends `M5` and no halt, so the position is kept. Stop
   while the board moves sends Ctrl-X and then `M999`, which lose the position (vendor pages), so `ControllerReset`
   follows and Continue is refused with today's position words.
2. **S3j-C8 and S3j-C15's demo.** Continue after a Stop works when the job was Paused first, or when the job was
   interrupted by an `error` line. The demo reads: Pause, Stop, Continue job.
3. **S3j-C4, the held-job Stop.** On Smoothie it sends `abort` (it stops a `play`, keeps the position and does not halt an
   idle board), not `M112`. On Duet it sends nothing (S3j-C12 as written). LinuxCNC is unchanged. The seam is
   `Controller::abort_held`.
4. **S3j-C11, file names.** Curvyo uses two fixed files, `0:/gcodes/curvyo-job.g` and `0:/gcodes/curvyo-continue.g`,
   rather than a name taken from the job. An operator's file is never overwritten, and the card holds two of Curvyo's
   files at most. The name rule of 1 to 32 characters goes away.
5. **S3j-C12, Done on Duet.** Done is `idle` after `processing`, with `job.lastFileName` equal to the uploaded file, neither
   `lastFileAborted` nor `lastFileCancelled`, and no `Error:` reply since `M32`. This replaces "the job's last line is
   reported printed", because `job.filePosition` is the reader's byte and not an executed line.
6. **S3j-C12, Stop on Duet.** Stop is `M25`, then `M0` once the board is `paused`, the path the web control takes. An
   `Error:` reply while processing runs that Stop and ends the job *interrupted*.
7. **S3j-C13, the Duet retract.** The Z top comes from the object model (`move.axes[].max`), which is live and needs no
   `config.g` path (S3j-C10). `config.g`'s `M208` is not read for it.
8. **S3j-C16, the `connector.toml` format** is 11 (slice 2), not 9. It stays 11.
9. **S3j-C6, "at export".** A CNC page writes no output, and the app cannot export a hand-written canonical file, so the
   refusal is the connector's intake alone, as for LinuxCNC (C28's row).
10. **S3j-C3, the window.** One line in flight. No receive-buffer size is documented, so none is assumed.
    `Planner { blocks: 32 }` comes from `planner_queue_size`.
11. **S3j-C1, require home.** It is inert for Smoothie (`FamilyRow.reports_homed` is false), which never reports homed, so the hub prints one Warn line each time it builds the machine (config load and each applied config) naming the key (`Machine::require_home_is_inert`; test `require_home_notice_bkdk_s3j.rs`). The app does not offer the Require Home row for a
    Smoothie connector (`connectorLaunch.ts` has no Smoothie kind; it is set in `connector.toml`).
12. **S3j-C2, lines streamed.** The stored translation equals the golden. The lines streamed are the golden less its
    blank and comment-only lines and the held `M600` (no page says whether Smoothie answers `ok` to a comment line).
13. **S3j-C12, a lost Duet link.** The run survives a reopen (the board runs the file); it ends *interrupted* only after
    10 s without an `rr_model` answer. A close with no request in flight reopens at once and silently.
14. **`3q0n` S10c-C8, Duet Stop with no job.** Still `M112`, but as `rr_gcode?gcode=M112` on the session stream with
    `X-Session-Key` and without `Connection: close`; the request bytes and the test
    `s10c_c08_stop_is_one_request_and_names_the_host` change. Add it to "Accepted behaviour this slice changes".

**For UX (`ux-notes.md`):**
- the Pause state while a Smoothie drains its queue (the job shows Paused only when the board is `Idle`);
- the grey of Send on a newer app with an older connector ("This machine needs a newer connector", from
  `ControllerInfo.name` with `dialect_keys` absent);
- the Require Home row on Smoothie: not offered (a `connector.toml` key; no code greys it).

**Not touched.** The sync server; the project `format_version`; the machine config format 2; canonical versions `[1, 2]`;
`connector.toml` format 11; the wire (no message and no field; only new `dialect_keys` values and the additive `Status.wait: "draining"` value, `Wait::Draining`, which an older app reads as an unknown wait and shows "Pause after homing" while a board drains); the dependencies; the GRBL and LinuxCNC entries,
readers and goldens; Stop with no job on Smoothie (`M112`, S10b).

**C18, more rows (C29):**

| Case | Code or reason | Connector text | Shown |
|---|---|---|---|
| a laser job on Smoothie or Duet | `ModeMismatch` | "Smoothieware takes spindle jobs only for now", "Duet takes spindle jobs only for now" | the same words |
| any output on Smoothie or Duet | `NotCanonical` | "Line n: Smoothieware takes no outputs yet", "Line n: Duet takes no outputs yet" | the same words |
| a change scenario that needs the guide | `NotCanonical` | "Line n: the Touch plate change is not for Smoothieware yet" (the scenario's label as the Set up tab shows it; Duet the same) | the same words |
| job and settings at once on Smoothie | `Busy` | "Smoothieware is busy with its settings", "A job is running" | the same words |
| Smoothie halted before a job | job ends | "Not started: Smoothieware is halted (!!)" | the same words |
| Smoothie `error`, `!!`, `ALARM` in a job | interrupted | the board's line, with its line number | the same words |
| Duet not idle at Start | `WrongState` | "The Duet is busy: processing" | the same words |
| Duet password or sessions | job ends | "Not started: The Duet asks for a password, which Curvyo does not send yet", "Not started: The Duet has no free session" | the same words |
| Duet upload refused, read-back differs, not started | job ends | "Not started: The upload was refused", "Not started: The file read back differs from the job", "Not started: The Duet did not start the file" | the same words |
| Duet answer unreadable | interrupted | "The Duet answered in a form Curvyo does not read" | the same words |
| Duet silent for 10 s in a run | interrupted | "Lost the link to the Duet" | the same words |
| Continue on an unhomed Duet | `WrongState` | "Duet is not homed" | the same words |
| restart over a Smoothie `G4 P` | refused | "Cannot rebuild the state before line n: G4 P" | the same words |

## C30 (2026-12-27): slice 4, further G-code laser dialects (ADR zy8h)

Read on the branch at 8fb095fe9. ADR [zy8h](../../docs/adr/zy8h-laser-dialects-are-table-rows.md) holds the decisions, the
row table and the firmware sources (every word unverified; the FluidNC wiki refused the connection on 2026-12-27). It amends
0064, 0065 §3, g155, g7d3, fmbs decision 1, 5wxg/`cac8`'s `default_key` and e7py (values only). Each item is **(Proposal)**.

**Placement.**

| Part | Where | What |
|---|---|---|
| Rows | `machine-formats-core/src/laser/dialects/{mod,grbl,grblhal,smoothie,fluidnc,marlin}.rs` (new) | `LaserRules`, `PowerWords::{Spindle, Inline, Motion}`, `Scale::{Controller, Fraction, Fixed(u16)}`, `Modes`; `Dialect::row()` one `match`; `Dialect` and `ALL` move here from `laser/mod.rs` |
| Writer | `laser/grbl.rs` renamed `laser/writer.rs` | reads the row; `write_grbl` and `write_grbl_marked` (no caller outside the crate) become the private `write_marked`; `laser::write` stays the public entry; `s_value`, `coordinate` unchanged |
| Refusals | `gcode/canonical/translate.rs::laser`, `canonical/row_refusal.rs`, `refusal.rs` (`Reason` arms); the app's words `laser/lacks.rs` (facts) and `curvyo-laser-core/src/job_write_lacks.rs` (words), one predicate set on `LaserRules` | air, analog air, hooks, power mode, home (zy8h decision 3) |
| Guard | `machine-formats-core/tests/laser_dialect_guard.rs` (new) | no dialect word outside `laser/dialects/` (S4-C1) |
| Goldens | `machine-formats-core/tests/fixtures/canonical/`: `air_pump.laser-{fluidnc,marlin}.gcode`, `air_pump.laser-smoothie.txt` (refusal), `air_no_pump.laser-smoothie.gcode`; `raster_grey_m3.laser-{fluidnc,marlin}.s255.gcode`, `raster_grey_m3.laser-smoothie.txt` (constant power refused); `raster_grey_m4.laser-{fluidnc,smoothie,marlin}.s255.gcode`; `laser_home.laser-{fluidnc,marlin}.gcode`, `laser_home.laser-smoothie.txt` | bytes per row, refusals as `.txt` (the `all_words.mill-smoothie.txt` pattern); the rasters are where `Fraction` and `Inline` differ from GRBL, `laser_home` is S4-C4 |
| `S` maximum | `curvyo-connector-core/src/canonical/intake.rs::s_max_of`; `curvyo-editor-wasm/src/session/output/send/canonical.rs` | `$30` only for `Scale::Controller` |
| Family | `curvyo-connector-core/src/canonical/{family,intake}.rs`; `translate.rs::default_key` | Smoothie `laser` true; new columns `laser_continue` and `takes_either_mode`; `dialect_keys(Grbl)` + `laser-fluidnc`, `(Smoothie)` + `laser-smoothie` |
| Database | `curvyo-connector-core/src/machine_db/default_key.rs`; `curvyo-laser-core/src/machine_db_profile.rs` | three laser keys |
| Smoothie link | hub Continue gate (`smoothie/job.rs` unchanged: the laser job streams as slice 3's) | Continue "Not for laser jobs yet"; new `FamilyRow` column `takes_either_mode` (Smoothie: no `ModeMismatch` for dialect text of either mode) |
| Double | `curvyo-connector-core/src/virtual_smoothie/` | `S` fraction on `G1`, dark `G0`, log `burn to X Y at S` |
| App | `curvyo-laser-core/src/{machine_profile,job_write,machine_config,machine_profile_file}.rs`; `curvyo-document-core/src/{features,features_used}.rs`; `curvyo-editor-wasm/src/session/output/send.rs`; `frontend/src/lib/machineControls.ts` | three `OutputFormat` values, record 17, feature `laser.gcode_dialects` (Readonly), frame, GRBL-family key list |
| Guide | `docs/guides/connector-without-a-machine.md` | "Laser dialects without hardware (bkdk slice 4)" (S4-C14) |

**Decisions the sources or the code forced (each changes a criterion's text; for the product owner).**
1. **The dialect without air words and without constant power is Smoothieware, not Marlin.** Marlin documents `M8`/`M9`
   under `AIR_ASSIST` and both inline modes (`M3 I`, `M4 I`); Smoothie has no fixed air word (switch modules take configured
   commands) and its laser is proportional (dynamic) by default. S4-C5's example "Marlin has no air assist word yet" becomes
   "Smoothieware has no air assist word yet"; S4-C6's example stands.
2. **Marlin's maximum is `CUTTER_POWER_UNIT` PWM, 0 to 255**, not `SPEED_POWER_MAX` (no fetched page names it). The spec's
   Slice 4 bullet "`S` scale" is restated.
3. **S4-C2 and S4-C3: `laser-fluidnc` equals `laser-grbl` byte for byte.** No documented difference was found, and the bytes
   carry no dialect line (a line would change GRBL's bytes, S4-C1). "Each golden's comment header names the dialect" becomes
   "each golden's file name names the dialect".
4. **S4-C2 for Smoothie.** The program of the existing golden has air, so Smoothie's golden of it is a refusal fixture
   (`air_pump.laser-smoothie.txt`) and its bytes golden is `air_no_pump.laser-smoothie.gcode`.
5. **S4-C4 for Smoothie.** A homing job is refused "Line n: Smoothieware cannot home from a job yet": `G28` homes or parks by
   the board's `grbl_mode` (smoothieware.org *Endstops*). Marlin homes with `G28`, FluidNC with `$H`.
6. **S4-C5, markers on FluidNC.** The spec refuses markers and the air pump's marker on all three. FluidNC runs on the GRBL
   link, which takes markers (slice 2), so a marker on `laser-fluidnc` is written as on `laser-grbl` (the customer's "permit
   sensible results"); Smoothie and Marlin refuse it (no hook reachable: Smoothie's link takes no outputs, Marlin has none).
   Pin words and the analog air are refused on all three; on Smoothie and Marlin every output reads "<name> takes no outputs
   yet", so Export and the Smoothie intake (S3j-C6) give the same words.
7. **S4-C12, Stop of a burning Smoothie job.** The row has no off word (`G0` is dark, the beam fires only on `G1`); slice 3's
   Stop stands (Paused: `M5`; moving: Ctrl-X and `M999`). "writes `M5` (or the table's off word) before anything else" becomes
   "follows S3j-C4's Stop".
8. **S4-C9, `laser-fluidnc` on grblHAL.** Listed on the GRBL family only (`Grbl ` banner); a grblHAL connector refuses it at
   `Set` with "This controller does not take laser-fluidnc".
9. **The `$30` rule (S1b-C21) is per row.** `intake.rs::s_max_of` refused every laser job without `$30`, which would block every
   Smoothie laser job. It now asks `$30` only for GRBL, grblHAL and FluidNC.
10. **Marlin writes no `G17` and no `G21`** (`CNC_WORKSPACE_PLANES`, `INCH_MODE_SUPPORT`; millimetres are its default, unverified);
    the laser writer writes no arc, so nothing depends on `G17`.
11. **`laser-grbl`'s analog air is a column, not a special case:** `analog_air` `Drop` (GRBL, accepted 2026-12-25),
    `Write` (grblHAL), `Refuse` (the three new rows).

**For UX (`ux-notes.md`):** the Max power field on a Smoothieware or Marlin profile ("Set by the dialect"), the refusal
words of zy8h decision 3 on Export, and the Continue grey "Not for laser jobs yet" on a Smoothie laser.

**Not touched.** The sync server; the project `format_version`; the machine config format 2; `connector.toml` format 11;
canonical versions `[1, 2]`; the wire (no message and no field; only new `dialect_keys` values); the dependencies; every CNC
row and golden; the `laser-grbl` and `laser-grblhal` bytes; the feature `laser.grblhal`.

**C18, more rows (C30):**

| Case | Code or reason | Connector text | Shown |
|---|---|---|---|
| air assist on Smoothieware | `NotCanonical` | "Line n: Smoothieware has no air assist word yet" | the same words |
| analog air pump on a new row | `NotCanonical` | "Line n: FluidNC has no analog air output yet" (Smoothieware, Marlin the same) | the same words |
| any output, marker or hook output on Smoothieware or Marlin | `NotCanonical` | "Line n: Marlin takes no outputs yet" | the same words |
| constant power on Smoothieware | `NotCanonical` | "Line n: Smoothieware has no constant power mode" | the same words |
| homing job on Smoothieware | `NotCanonical` | "Line n: Smoothieware cannot home from a job yet" | the same words |
| `laser-marlin` or `laser-fluidnc` at a controller not listing it | `InvalidConfig` | "This controller does not take laser-marlin" | under the Output pick |
| Continue of a Smoothie laser job | `NotForController` | "Not for laser jobs yet" | the same words |

## C31 (2026-12-27): slice 5, the other families' writers (ADR myjw)

Read on the branch at dfe368107. ADR [myjw](../../docs/adr/myjw-plotter-and-embroidery-formats-in-machine-formats-core.md)
holds the decisions, including the section "Embroidery writers" that S5-C8 asks for (decision 4). It amends g155, 0097
decision 2, 0064 option B and g7d3. A reader's note is added to each of g155, 0097 and 0064. Each item is **(Proposal)**.

**Placement.**

| Part | Where | What |
|---|---|---|
| Job type | `machine-formats-core/src/plotter/{mod,job}.rs` (new) | `PlotterJob`, `PlotterOperation` (resolved speed, GP-GL level, force, passes, carriage, clamp, cut through, Design Space tool, material and depth words, worded by the caller), `PlotterPath`, `PointUm`, `Size`/`Mm`, `Kind`, `PlotterMachine` (name, origin, GP-GL step, CutcutGo Z and margin) |
| Writers | `plotter/{hpgl,gpgl,cutcutgo,dxf,design_space}.rs`, `git mv` of `curvyo-cutter-core/src/write_{hpgl,gpgl,cutcutgo,dxf,svg}.rs` | edges rewritten, bodies kept; `String` out, no refusal |
| Text rule | `gcode/text.rs` (`push_micrometres` becomes `pub(crate)`) | the CutcutGo writer's numbers and comments; `curvyo-cutter-core/src/gcode_text.rs` deleted |
| Conversion | `curvyo-cutter-core/src/plotter_job.rs` (new) | `plotter_job`, `plotter_machine`; force and level from the profile's `force_of` and `speed_level`, carriage from `carriage_of`, clamp from `Clamp::cutcutgo`, the label's tool, material and depth words |
| Sheet | `curvyo-cutter-core/src/sheet.rs` (new, from `write_svg.rs`) | `design_space_sheet`, `page_to_sheet`, `SHEET_MARGIN_MM` |
| Callers | `curvyo-editor-wasm/src/session/plotter/export.rs`; `tests/family_effect_budgets.rs` | convert, then call the crate's writer; `UNITS_PER_MM` from the crate |
| Plotter goldens | stay in `curvyo-cutter-core/tests/fixtures` with their tests; new `machine-formats-core/tests/{plotter_goldens.rs,fixtures/plotter/}` | end-to-end through the crate; the crate's own from a hand-written `PlotterJob` |
| Embroidery | `machine-formats-core/src/embroidery/`, `git mv` of `curvyo-embroidery-core/src/{formats/*,read/mod.rs,thread_charts.rs,thread_match.rs,stitch_steps.rs,stitch.rs}` and `ThreadColour` | `StitchJob<'a>`, `Format::{write, read}`; the stitch types re-exported by `curvyo-embroidery-core` |
| Embroidery table | `curvyo-embroidery-core/src/formats/mod.rs` (kept, slimmed) and `job_file.rs` | stored key and product columns; `write` and `read` become `format: embroidery::Format` |
| Guards | `curvyo-cutter-core/tests/writer_text_guard.rs`, `curvyo-embroidery-core/tests/format_guard.rs` (new, in `tests/all.rs`) | no writer text or format magic left in the family crates |
| Edges | `curvyo-cutter-core/Cargo.toml`, `curvyo-embroidery-core/Cargo.toml` | path dependency on `machine-formats-core` |
| Guide | `docs/guides/connector-without-a-machine.md` | "Plotters without hardware (bkdk slice 5)", written with the build (S5-C11) |

**Decisions the code forced (each changes a criterion's text; for the product owner).**
1. **S5-C1: the goldens do not move.** Every `cutter_*` golden test builds its job through the builder: knife path, dashes,
   test cut cells and weeding. The crate may not even dev-depend on a Curvyo crate (g155 decision 1), and g155 decisions 2
   and 8 keep the family crates' end-to-end fixtures where they are, written through the crate. So the 23 fixtures and
   their tests stay in `curvyo-cutter-core`, byte for byte, with only the writer call lines changed. The crate gets goldens
   of its own instead (myjw decision 3). "Each file is a pure rename" becomes "each file is unchanged".
2. **S5-C2: the machine part is smaller.** `PlotterMachine` does not hold the force range or the GP-GL speed levels.
   - The view reads `force_of` and `speed_level` too, so they keep one home in the profile.
   - Each operation instead carries its resolved `force` and `level`.
   - The guard "fails when the crate names a Curvyo type" is the existing `dependency-edges` CI step. Without the
     dependency such a name does not compile, so no new test.
3. **S5-C4.** No test reads a golden across crates: the CutcutGo line check and the virtual GRBL run stay unchanged in
   `curvyo-cutter-core`. The guard's word list gains `PD`.
4. **S5-C8: move, readers too.** The reasons are in ADR myjw decision 4.
   - DST's reader imports the writer's layout, bits, `Extents` and `DstError`.
   - JEF and PEC share their thread charts.
   - So the readers go with the writers. The guard has no "readers excepted".
   - The `FileFormat` table's `write` column becomes `format`, which also gives the reader.
   - The import goldens stay in `curvyo-embroidery-core` and read through the crate.
5. **S5-C7.** The embroidery goldens stay in `curvyo-embroidery-core` (stitch-plan end to end). The crate gets
   `tests/fixtures/embroidery/`: one hand-written stitch list in all seven formats, each read back.
6. **S5-C3.** The staying goldens cover it. The tester adds main's bytes for what no fixture reaches:
   - a CutcutGo Cut through;
   - a Design Space sheet whose size has more than three decimals in mm (the header's `{:.3}` and inch check);
   - a GP-GL page on the Graphtec with two operations.
7. **S5-C9.** g155 has no "Debts before the cut" list. The list is the row "Before the cut" in `docs/technical-debt.md`
   ("What bkdk slice 5 leaves"), and g155 decision 6 stays the recipe. ADR 0064 gets its note on option B (its laser text
   is unchanged).
8. **S5-C10 (fix round 2).** The crate names no product: `PlotterJob::title` holds the whole header line of the CutcutGo file and
   `StitchJob::producer` the VP3 producer text, both worded by the caller (`plotter_job.rs`, `job_file.rs`), as the G-code and laser
   writers take their title. The bytes stay equal; the S1-C4 guard's allow list is back to its slice 1 form. The µm to mm rule
   moved from `gcode/text.rs` and `laser` into `units.rs` for all three families.

**For UX:** nothing. No word, field or file type changes.

**Not touched.**
- the sync server;
- the project `format_version`, the cutter and embroidery profile records, the machine config format 2 and
  `connector.toml` format 11;
- the wire: `Dialect` keeps `gcode | hpgl | gpgl | rs274ngc`, and the connector does not read `PlotterJob` or
  `StitchJob`;
- the external dependencies, except one wasm32 dev-dependency of `machine-formats-core`: `wasm-bindgen-test 0.3` (MIT OR
  Apache-2.0, already in the lock file), which runs the embroidery goldens in the wasm build (ADR myjw);
- every CNC and laser byte;
- the builders' rules.

An older connector receives byte-equal text.

**Out of scope (restated).** Ruida, Epilog and xTool have no code. They are `1n95` slices H to J and are written in
`curvyo/machine-formats` from the start. The connector taking a job by format name is `1n95` slice E.

## C32 (2026-12-27): before the cut, the API debts closed in the workspace (g155 decision 6, myjw decision 7)

Read on the branch at 7301954b1. These are the code items of the "Before the cut" row in `docs/technical-debt.md`, plus the
slice 1 row it points to. They are closed on `story/bkdk-slices-2-to-5` before `machine-formats-core` leaves the
workspace, because the family crates' end-to-end goldens still guard every byte here. The licence, SPDX, LICENSE, README,
`filter-repo` and CI items stay with the lead's cut. Each item is **(Proposal)**.

**Rule: no byte moves.**
- Each new or lifted type is a plain wrapper. It has a `pub` field of the inner type the field has today (f64 stays f64,
  i64 stays i64, u16 stays u16), and no constructor that rounds or checks. So `x.0` is the old number.
  - One widening: CutcutGo's `z_feed` goes from u16 to u32. `F{}` spells the same digits.
- The ranged `mm_unit!` types (`ChangeHeightMm`, `SpinDownS`, `DrawbarDwellS`, ...) are not used in program fields. Their
  `new` rounds and refuses, and a foreign canonical `G4` or `G53` can fall outside their ranges.
- Integer inners keep the `Eq` derives of `LaserProgram`, `Cutcutgo` and `PlotterMachine`.
- Every golden, FNV pin and CPU-time test passes untouched. Stored formats, the wire and `format_version` do not change.
  No dependency is added.

**(a) The micrometre rule, one copy.**
- `gcode/canonical/from_cnc.rs` `um()` and `spindle.rs` `mm_um` become `units::micrometres`.
- So does `spindle.rs` `um_mm`, which becomes `Coord::new(units::mm_of_um(um))`.
- All three compute exactly what `units` computes (`(mm * 1000.0).round() as i64`, `um as f64 / 1000.0`), so no
  number changes.
- `gcode/text.rs` already re-exports `units::micrometres`; it is no third copy.

**(b1) `units.rs` holds what the crate reads, and nothing else.**
- Stays in `machine-formats-core/src/units.rs`:
  - `micrometres`, `mm_of_um`;
  - `Depth`, `Peck`, `FeedMmMin`, `PlateMm`, `ProbeFeedMmMin`, `SpinDownS`, `SpinUpS`, `ChangeHeightMm`,
    `ProbeDistance`, `DrawbarDwellS`, `Rpm`, with `mm_unit!` and `within`;
  - the new and lifted types below.
- Goes back to `curvyo-cnc-core/src/generator_units.rs` (new):
  - `ToolDiameter`, `StepDown`, `AccelMmS2`, `TabWidth`, `TabHeight`, `TipMm`, `LeaveMm`, `ChamferWidth`,
    `PocketOffset`, `CuttingLength`;
  - `AngleDeg`, `TabCount`, `StepOverPct`, `EngagementPct`, `SpacingPct`, `Flutes`, `CuttingSpeed`, `FeedPerTooth`,
    `Span`, `SafeRange`;
  - `pct_unit!`, and a private copy of `mm_unit!` and `within`;
  - their part of the units test.
- How the copy is kept:
  - The serde impls stay identical, so profile and material records read and write the same bytes.
  - The macro is copied, not `#[macro_export]`ed, because an exported macro would become public API of the published
    crate for a Curvyo-only need.
- Why a new file name: C24's `--path` list names `curvyo-cnc-core/src/units.rs`. A new AGPL file under that path would
  ride along into the MIT history. `generator_units.rs` is in no `--path`.
- `curvyo-cnc-core/src/lib.rs`'s inline `mod units` changes from `pub use machine_formats_core::units::*` to a list of
  the kept names, plus the moved units from `generator_units`.
  - The list is explicit so that the new `Mm`, `Length`, `Seconds`, `MmPerMin` and `PerMille` do not glob into cnc-core
    next to its own `probe_cycle::Mm`.
  - cnc-core's files import `crate::units::{..}` by name; none globs it, checked at 7301954b1.
  - The public names `curvyo_cnc_core::{ToolDiameter, ...}` do not change, so no other crate notices.

**(b2) The types, all in `units.rs`, none generic (CLAUDE.md §5).**

| Type | What | Replaces |
|---|---|---|
| `Mm(pub f64)` | a length or position in mm | the two identical `Mm` of `gcode/program.rs` and `plotter/job.rs` (re-exported at `gcode::Mm`, `plotter::Mm`, so their callers do not change) |
| `Seconds(pub f64)` | a dwell in seconds | bare dwell `f64` |
| `MmPerMin(pub u32)` | a feed in whole mm/min, written as an integer `F` | laser `feed: u32`, CutcutGo `z_feed: u16` |
| `Length(pub i64)` (lifted) | a length in whole micrometres | moved from `gcode/canonical/units.rs`, re-exported there unchanged; plotter and laser µm integers |
| `PerMille(pub u16)` (lifted) | laser power in per mille, which is the same number as tenths of a percent | moved from `gcode/canonical/units.rs`, re-exported there; laser `tenths: u16` |

Rejected alternatives:
- `FeedMmMin` for the laser feeds: it is a ranged, µm-rounded f64, and the laser writer prints a whole number.
- canonical `Feed`: it is thousandths, so every value would be scaled.
- A new `Micrometres`: it would duplicate canonical `Length`, as the two `Mm` duplicate each other today.

**(b3) Slice 1's program: what is newtyped.**
- `gcode` `Extra::Dwell(Seconds)`, `Step::Dwell(Seconds)`, `Step::DrawbarClose { dwell: Seconds }`.
- `Step::DrawbarOpen { word: DrawbarWord, dwell: Seconds }`:
  - `word` is the crate's `gcode::config::DrawbarWord` (`M7`, `M8`) instead of `&'static str`;
  - that enum gains `const fn word(self) -> &'static str`, the match that `canonical/plan.rs` has today, and the writer
    writes `word.word()`;
  - `curvyo-cnc-core` maps its own stored `DrawbarWord` onto it in `gcode/plan.rs` (`Mist` to `M7`, `Flood` to `M8`).
    Both enums have the same two words, so nothing is lost.
- `Step::MachineXy(Mm, Mm)`, `MachineZ(Mm)`, `WorkXy(Mm, Mm)`, `Probe { travel: Mm, .. }`.
- `laser` `MoveKind::{Burn, Sweep, Mark, RunOut, Z}.feed: MmPerMin`.
  - `Burn.tenths`, `Mark.tenths` and `SweepRun.tenths` become `power: PerMille`. The type now carries the unit, so the
    field is renamed.
  - `MoveKind::Z { z: Length, .. }`.
  - `run_power(level: u8, set: PerMille, lowest: PerMille) -> PerMille` and `s_value(power: PerMille, max_power: u16)`.
  - `from_laser`'s and `to_laser`'s tenths/`PerMille` conversions disappear.
- `laser::MarkSpan.centres: [[Mm; 2]; 2]`. This is the crate half of the slice 1b row "Bare millimetres in two public
  shapes".
  - `curvyo-laser-core`'s `CanonicalMarks` keeps bare mm. It is not published, so that row narrows to it and stays a
    Curvyo debt.

**(b4) What stays bare, with the reason.**
- T numbers, output numbers (`Instruction::Output.index`), operation, pass, move, block and sweep indexes, line numbers, `Origins`, `Written::{move_lines,
  line_origins, spans}`: identifiers and counts, not quantities with a unit.
- `WorkPoint`, `laser::Um`, `plotter::PointUm`: already point newtypes, in three frames (work mm, machine µm, page µm
  with Y down).
  - `WorkPoint`'s accessors and `arc_length`/`length_from` return f64 mm, as the point type's API.
  - `laser::coordinate(i64)` reads a `Um` field.
- `LaserProgram::max_power` and `CanonicalContext::max_power: u16`: the controller's `S` scale (`$30`), a count copied
  into `S` words.
- Laser `flow` and `BlockChange::Flow(u8)`: percent, typed like slice 2's `Switch` `level`/`value: u8`.
  - One `Percent` across them would reshape slice 2's `Switch` and the connector's hook values, which is beyond slice
    1's program.
  - Kept as a debt row worded for `curvyo/machine-formats`. It is cheap to pay in a 0.x minor, and no golden moves.
- Titles, names, descriptions, header and footer lines: caller-worded text.

**(b5) The plotter job.**
- `Cutcutgo { tool_up_um: Length, tool_down_um: Length, z_feed: MmPerMin, left_margin_um: Length, through_um: Length }`.
- `PlotterMachine::gpgl_step_um: Length`.
- The field names stay. At crate level `Length` does not say micrometres, and the `_um` suffix matches `PointUm` and
  `laser::Um`. The laser's `MoveKind::Z { z }` keeps its name too, with its µm doc.
- `curvyo-cutter-core`'s stored `Cutcutgo` profile type is unchanged. Only `plotter_job.rs` wraps the values.

**(c) The embroidery write error.**
- `machine_formats_core::embroidery::WriteError` with one variant, `StepTooLong`:
  - defined next to `Format` in `embroidery/mod.rs`;
  - `#[error("a step is longer than 12.1 mm")]`, the same text, because `JobError` is `transparent` and its words can
    reach the page;
  - returned by `Format::write`, `write_dst` and `encode_step`.
- `DstError` keeps its name and only `Damaged`:
  - it moves to `formats/dst/read.rs`, still re-exported at `embroidery::DstError`;
  - it is the strict `read_dst`'s error;
  - `read_dst(...).unwrap()` callers do not change.

**(d) The five moved writer bodies over 60 lines.** Each is split into private functions in its own file, calling them in
the same order with the same buffer, so the written order is unchanged:
- `write_dxf`: header and tables, then entities, one polyline per piece;
- `write_gpgl`: page set-up, the operation's tool commands, one piece's `M`/`D` commands;
- `write_vp3`: file header, then design block around the colour blocks;
- `colour_block`: thread header, then the stitch records;
- `write_xxx`: header, then records, then the colour table.

The other functions over 60 lines stay. The crate holds 16 more, measured at 7301954b1, among them `laser/writer.rs`
`write_marked` (73), `gcode/mod.rs` `write` (105), `canonical/parse.rs` `parse` (100) and `laser/canonical/to_laser.rs`
`instruction` (100); most are one match over the instruction kinds. Why they stay:
- A split is no API change, so it costs the same after 0.1.0.
- Curvyo's goldens check every bump of the pin.
- They become a debt row worded for `curvyo/machine-formats` (a `refactorer` pass when each is next touched).

**Callers.**

| Crate | Edge files | What follows |
|---|---|---|
| `curvyo-cnc-core` | `lib.rs` (`mod units`), `generator_units.rs` (new), `gcode/plan.rs` | the moved units; `Step` values wrapped in `Mm`/`Seconds`; the `DrawbarWord` map. `job.rs`, `tool_change.rs` and `gcode/mod.rs` keep `gcode::Mm` (same type) |
| `curvyo-laser-core` | `job_write_program.rs`, `job_write_canonical.rs`, `job_raster_rows.rs` tests, `lib.rs` re-exports | `MmPerMin`, `PerMille`, `Length` at the program edge; `run_power`'s test values wrapped; `MarkSpan` read through `.0` |
| `curvyo-cutter-core` | `plotter_job.rs` | `Length(..)`, `MmPerMin(u32::from(..))` |
| `curvyo-embroidery-core` | `job_file.rs`, `lib.rs` | `JobError::Write(#[from] WriteError)`; `lib.rs` re-exports `WriteError` and still `DstError` (the error of the `read_dst` it re-exports) |
| `curvyo-connector-core` | none in `src` | compiles unchanged: its tests import only kept units; `virtual_smoothie` `Burn` stays its own debt (slice 4 row (c)) |
| `curvyo-editor-wasm` | none expected | reads `curvyo-cnc-core`, `-cutter-core`, `-embroidery-core` names that keep their paths; `read_dst` tests unchanged |
| `machine-formats-core` tests | `plotter_goldens.rs`, `acceptance_bkdk_s5_r3_tester.rs`, `laser_dialects.rs`, `switch_bkdk.rs`, `config_bkdk.rs` | wrap the literals; no expected byte or pin changes |

**Commits** (Proposal), each `-s`:
1. `refactor(machine-formats-core)` for (a) and (d).
2. `refactor(machine-formats-core)` for (b) and (c), with the callers.

The debt rows that close here are removed in the same commit as the code that closes them.

## C33 (2026-12-27): the cut, where the moved criteria are checked now (ADR g155 decision 6)

`machine-formats-core` is a git dependency at `v0.1.0` of https://github.com/curvyo/machine-formats. Each item is **(Proposal)**.

- **S1-C4:** the git dependency at a tag and no workspace member is `s1_c4_machine_formats_core_is_a_git_dependency_at_a_tag_not_a_member`
  in `curvyo-cnc-core/tests/acceptance_bkdk_s1_step12_tester.rs`; "no `curvyo-*` dependency" and the wasm32 build are in the crate's CI
  (and `core-wasm32` here). The scan of the gcode and laser sources for product names outside the `(curvyo ...)` markers is pending: it is
  to be ported to the crate's `tests/` as a test-only PR (no tag needed). `forbid(unsafe_code)` is at the crate's `src/lib.rs` and
  checked by the compiler only.
- **S4-C14:** `curvyo-laser-core/tests/formats_edge_bkdk.rs` (the guide's section, the crate repository's golden names).
- **S5-C4:** the cross-crate half (no Curvyo crate defines `micrometres` or `mm_of_um`) is in `curvyo-cutter-core/tests/acceptance_bkdk_s5_tester.rs`;
  the crate half (plotter and embroidery bytes name no product) is in the crate's `tests/acceptance_bkdk_s5_r3_tester.rs`.
- **S5-C9:** ADR text only (`s5_c9_adr_names_the_families`, `s5_c9_the_blueprint_lists_the_families`); the README's family list and
  "H to J" are no longer checked by a test.

For the product owner: S5-C9's wording still names the crate's README and the "Debts before the cut" list; the README now lives in the
crate's repository and nothing here reads it. The wording needs a decision (name the ADR and blueprint only, or keep the README as a
reviewed item at each tag).

## C34 (2026-12-27): slice 2b, outputs from operations and the wider hand switch (ADR 0hq1)

Read on the branch at 66b2fdcd4, with the crate checkout `machine-formats` 94bd52f (v0.1.0). The decisions are in ADR
[0hq1](../../docs/adr/0hq1-outputs-from-operations-and-the-held-hand-switch.md), which amends 57jb, e7py, dqvc and hg07.
Each item is **(Proposal)**; the concept is the customer's (Fragen 0rf4 B, 4bxh B + C).

**Crate check: `machine-formats-core` v0.1.0 is enough; nothing is OPEN for the lead.**
- The resolver already turns `Instruction::Output` into the bytes S2b-C3 and S2b-C15 expect: `G4 P0` and the marker for
  a hook, `M62 P3` and `M63 P3` for a pin on `*-grblhal`.
- It already refuses a pin on other keys with S2b-C4's words ("Line n: output 2 is a pin and mill-grbl writes no
  M62"), and refuses a spindle hook inside a cut.
- `from_laser_program` and `from_spindle_job_mapped` write no operation output, so Curvyo inserts the words into the
  public `Program.body` itself (0hq1 decision 3).
- A `from_laser_program_mapped` with per-move starts would make the laser walk unnecessary. It is a debt row worded for
  `curvyo/machine-formats` and is not needed for this slice.

**Placement.**

| Part | Where | What |
|---|---|---|
| Stored type | `curvyo-library-core/src/operation_output.rs` (new) | `OperationOutput { output: OutputNo, pct: Option<LevelPct> }` (the newtypes of CLAUDE.md section 5; the JSON bytes are `{"n":2}` or `{"n":4,"pct":60}`), read and write of `output`, `words(&[OutputEntry]) -> Result<[Instruction; 2], Missing>`; new edge to `machine-formats-core` |
| Laser field | `curvyo-laser-core/src/operation_settings.rs` | `Stored.output` beside `air_flow_pct` |
| CNC field | `curvyo-cnc-core/src/operation_options.rs`, `operation_options_read.rs` and `operation_options_write.rs` | `OperationSettings.output`, key in `op_settings` |
| Feature | `curvyo-document-core/src/features.rs`, `features_used.rs` | `machine.operation_output` v1 Readonly; a helper over `any_operation` for laser and CNC pages |
| Laser body | `curvyo-laser-core/src/job_write_outputs.rs` (new), `job_write_canonical.rs` | `move_starts`, the inserts, the merge, the marks remap; one optional pair per block |
| CNC body | `curvyo-cnc-core/src/gcode/canonical_outputs.rs` (new), `gcode/canonical.rs` | the inserts on `starts`, stepped back over `ToolChange` and `SpindleOn`; the `starts` remap |
| Row, step | `curvyo-editor-wasm/src/session/operations/output.rs` (new) | the Output row from the held config, the step "Edit output" |
| Send, Export | `curvyo-editor-wasm/src/session/output/operation_outputs.rs` (new); `send.rs`, `export.rs` | the pairs, the S2b-C5 and S2b-C6 checks, the `write_dialect` translation, "Operation <name>:" mapping |
| Hand switch rules | `curvyo-connector-core/src/addon/hand.rs` | `HandSwitch::{Hook, Pin { output, line }}`, the held states, the pin key rule |
| Pin parse, readout | `curvyo-connector-core/src/gcode_words.rs`, `addon/wire.rs` | `pin_word`; `Addons.pins: Vec<PinValue>` |
| Command, event | `curvyo-connector-core/src/machine/event.rs` | `ControllerCommand::SetPin { line }`, `Event::PinAnswered { pin, error, busy }` (`busy` is internal, not on the wire) |
| GRBL pins | `curvyo-connector-io/src/grbl/pins.rs` (new) | `Owed::Pin`, nothing in flight or `Busy`, the values, the off words at the end |
| Hub | `curvyo-connector-io/src/hub/addons/outputs.rs` (or `held.rs` past 500 lines) | a hook `set` while held, the notes of the job's value, the Resume restore through `resume_by` |
| Proof double | `curvyo-connector-core/src/virtual_grbl/` (`parse.rs`, `mod.rs`), `curvyo-connector-io/examples/grbl_virtual.rs` | grblHAL identity: the `GrblHAL` banner and the aux words, behind `--grblhal` |

**OPEN for the product owner: criteria the code makes me restate.** No Frage is opened: each has a safe default, which
is what ADR 0hq1 builds.
1. **S2b-C1, S2b-C2 and S2b-C5 say "the page's copy".** *(Answered: the spec's S2b-C5 is restated to the held config.)*
   - The copy holds no output list (C28 decision 8; a CNC copy has none).
   - Read instead: "the config the session holds from the page machine's connector".
   - Not connected: a stored field shows by its number, and Export of such a job is refused by name until the machine
     is connected. The texts are the ux-engineer's.
2. **S2b-C11 for pins.** *(Answered: S2b-C11 and S2b-C15 (d), "tool-change hold or M0", are restated.)*
   - A pin word by hand is written only while the controller has taken every sent job line. That is always so at a
     tool-change hold, and in a feed hold only once the planner has room.
   - Otherwise the answer is `Busy`, "The controller is still taking the job's lines".
   - Reason: `on_answer` gives an `ok` to `owed` before the stream, and a word behind unanswered lines would act only
     after Resume.
   - S2b-C15 (d) then proves the pin at a CNC tool-change hold (a page with two tools), and the hook in a feed hold.
3. **S2b-C15 (b) and (c) need the virtual GRBL's grblHAL identity** (`--grblhal`).
   - Plain GRBL 1.1 answers `M62` with `error:20`.
   - A `*-grblhal` key is refused unless the banner says `GrblHAL`.
4. **S2b-C8: the air's analog pin also gets its off word after a Stop.** Every pin's safe value is off. A job that ends
   normally already writes `M67 E<n> Q0`, so only Stop and a failure change.
5. **S2b-C10, no controller:** a pin by hand answers `WrongState` (no new code). *(Answered: built so; S2b-C8 is restated to "since the last job's end or since the link opened".)*
6. **S2b-C12, "the acked line":** this holds as written, because a pin by hand needs nothing in flight (item 2). The
   job's value is the last value set at the place the controller took.

**Not touched.** The sync server; the project `format_version`; canonical version 1; machine config format 2;
`CONFIG_FORMAT` 11; hook protocol 1; the error codes; the `SetOutput` shape; the limit of 2 add-ons; Continue job's
rules (S2-C11).
