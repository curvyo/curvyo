# ADR 3vpj: Canonical jobs in the connector: intake, translation, job store, Continue, LinuxCNC

**Status:** Proposed (architect, 2026-12-23). The wire additions are additive minors under ADR
[e7py](e7py-open-connector-protocol.md). Decision 9 (LinuxCNC) was conditional on slice 1's step 0;
the probe ran on 2026-12-23 and found the file run, so decision 9 builds that. Spec
[`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) slice 1, feature notes C5,
C6 and C12 to C14 in its `adrs.md`. This ADR touches:
- [0035](0035-machine-connector-protocol.md): the protocol;
- [rgmg](rgmg-linuxcnc-live-controller-and-file-settings-sources.md) decisions 2 and 9 (LinuxCNC is
  Stop-only);
- `specs/x0k2-continue-job` (Continue job, and PR 752's shift and turn).

## Context

Facts read in the code on 2026-12-23:
- `SubmitJob` carries `dialect` (`gcode | hpgl | gpgl`) and an optional `mode`.
- `JobRejected` has `reason` only; `Error` has `code` and `message`.
- `Welcome` has no capability field. `PROTOCOL_VERSION = 1`, and e7py's negotiation is not built.
- An unknown enum variant in a known message is `Error { Malformed }` (`codec.rs`). An unknown
  optional field is ignored, because messages do not deny unknown fields.
- The job store is `jobs/<id>.gcode` plus `list.json`.
- `SubmitJobMap` and `SubmitChangePlan` name lines of the sent text.
- PR 752 does three things relevant here:
  - it splits `message.rs` into `message/`;
  - it adds `turn/`, which rewrites lines from the entry on, keeps their count and order, and
    keeps `G53` lines;
  - it vendors the machine database.
- `linuxcnc/rsh.rs` is marked UNVERIFIED and sends no motion. `can_send` is false for the LinuxCNC
  dialect.

Options for how an older connector meets canonical text:
- **A. A new `Dialect` variant `rs274ngc` (chosen).** An older connector answers `Malformed`, so it
  can never stream canonical text to a controller.
- B. A new optional field `format` beside `dialect: gcode`. Lost: an older connector ignores the
  field and would stream `T2 M6` and `G98 G83` to a GRBL as if they were dialect text.

## Decision

1. **Intake.**
   - `SubmitJob { dialect: "rs274ngc", mode? }`. The E1 line is required and gives the mode (ADR
     bw87 decision 2). `mode` stays optional, as for `gcode`; when it is given and differs from
     E1, the job is refused `ModeMismatch`. An E1 mode that differs from the controller's laser
     mode state is also `ModeMismatch`.
   - An `rs274ngc` job is taken only by a controller whose dialect is `gcode`. HPGL and GP-GL
     controllers answer `DialectMismatch`, as today.
   - Every existing check of size, hash, ASCII, laser mode and the list stays, with today's
     reasons.
   - A `gcode` job is never translated (C5).
   - From slice 1b the app's Send job... (a file from disk) sends a file whose first line that is not
     blank and not `%` begins with `(curvyo canonical` (the E1 line, whatever its version or mode
     word, so a malformed or too-new E1 line is refused, never streamed) as `rs274ngc`, and any
     other file as `gcode` (Frage 0wpc B,
     customer 2026-12-23; feature `adrs.md` C17). When the connector's `formats.canonical` lacks
     that file's E1 version, the app refuses the file and never sends it as `gcode`, so `T2 M6`
     or `G98 G83` never stream to a GRBL as dialect text **(Proposal)**.
2. **Capability.**
   - `Welcome` gains an optional `formats { version, canonical: [1] }`: the crate's `VERSION` and
     the E1 versions the connector reads.
   - `ControllerInfo` gains an optional `dialect_keys`: the keys the attached controller kind takes.
     - GRBL family: `mill-grbl`, `mill-grblm3`, `mill-grblstm`, `mill-grblhal`, `laser-grbl` and
       `laser-grblhal`.
     - LinuxCNC: `mill-linuxcnc`.
     - Note 2026-12-25 (architect, feature `adrs.md` C24): the list is per controller kind, not per
       family. A key is listed only when the controller takes every word it writes. GRBL 1.1 takes
       `mill-grbl`, `mill-grblm3`, `mill-grblstm` and `laser-grbl`. grblHAL takes those four and
       `mill-grblhal` and `laser-grblhal`. `mill-grblhal`'s `G81`, `G98` and `T<n> M6` are error 20
       on GRBL 1.1.
   - A client sends `rs274ngc` only when `formats.canonical` holds its E1 version. When e7py
     lands, the spec names the minor these fields came with.
3. **Translate once, at assembly.**
   - When the hash checks, `connector-core` (which is pure) parses and translates with
     `write_dialect`. It passes:
     - the program;
     - the job tool table (`SubmitJob.tools`, slice 1b; empty in slice 1);
     - the machine config (slice 1b; in slice 1 the kind's defaults: `mill-grbl` or `mill-grblhal`
       by firmware name for spindle, `laser-grbl` or `laser-grblhal` for laser, `mill-linuxcnc`,
       the dialect's own change, no header lines, no output map);
     - the controller facts: kind, firmware name, the `S` maximum from `$30`, and laser mode. In
       slice 1b too, `$30` scales a laser's `S`; the config holds no maximum (Frage 7c26 A,
       customer 2026-12-23; ADR x7wr decision 1).
   - A failure is `JobRejected { reason: NotCanonical, detail: { line, word, text } }`. `detail` is
     a new optional field, and nothing is held. The texts are ADR bw87 decision 9 for the parse
     and adrs.md C18 for the translation.
   - Warnings for dropped words travel in a new optional `JobAccepted.warnings: [{ line, word }]`.
4. **The job store.**
   - `jobs/<id>.gcode` holds the **translated** text: what streams, and what Continue and the turn
     read.
   - A new file beside it, `jobs/<id>.blocks.json`, holds:
     - `format: 1`;
     - the canonical text's SHA-256;
     - the crate `VERSION`;
     - the config `base` it was translated with (ADR x7wr; `null` in slice 1);
     - the line map: one block line per output line, or 0;
     - the block lines that are tool-change or probe instructions.
   - A job is never translated again: not on restore, not after a config change, not after a crate
     bump.
   - An older connector ignores the file and treats the job as dialect text, so its restart is
     today's.
5. **The line map.** Every output line names the line its instruction starts on, or none. Lines
   that name none are those the translator adds: preamble, header and footer, guard and hold
   pauses. The lines of one canned cycle or one merged raster line all name one block.
6. **Positions on the wire.**
   - Positions **the client** writes about an `rs274ngc` job are block lines. That is `SubmitJobMap`'s
     pass starts. The connector maps each one to the first output line of its block. A number that
     starts no block is refused as today's map is when it does not `fit`: `Error { Malformed }`
     with "The map names a line that is no pass of a spindle job or no mark of a laser job."
     (`curvyo-connector-core/src/machine/job_map.rs`).
   - Positions **the connector** writes stay output lines: progress, released points, `ContinueJob.line`,
     the job list. Released points gain an optional `block`.
   - For an `rs274ngc` job the connector builds the change plan from the translation's hold steps.
     A `SubmitChangePlan` for such a job is answered `Error { UnexpectedMessage }`: "The connector
     plans the tool change of a canonical job".
7. **Continue job.**
   - The candidates are today's, on the stored text (x0k2), minus one more group for a canonical
     job: a line whose block is a tool-change or probe instruction is never a candidate. The line
     before that block's first output line is the candidate instead. In slice 1 a canonical job has
     only the dialect's own change; the described change (`G53` and probe lines from a config) is
     checked in slice 1b (S1b-C26).
   - PR 752's shift and turn run after translation on the stored lines. Their count and order stay,
     so the map stays valid.
   - The subset refuses every word the turn refuses (`G55` to `G59`, `G92`, `G90.1`, `G28`, `G30`).
     The `G53` lines of a change strategy are kept by the turn as they are.
   - Slice 1 therefore starts after PR 752 merges.
8. **A modal reader per kind.** `modal::before` stays GRBL's. LinuxCNC gets a second function in
   `modal/`, chosen by a `match` on the controller kind, without a trait (the enum pattern of
   rgmg). It reads the words `mill-linuxcnc` writes, including the canned cycle state with R and Q
   between `G83` and `G80`.
9. **LinuxCNC takes jobs by a file run.**
   - **The probe (slice 1 step 0, run 2026-12-23).** LinuxCNC 2.9.9 simulator of
     `curvyo/machine-simulations`, its main branch unchanged (no spike branch was needed;
     `machsim-ctl run --controller linuxcnc`). No code changed in either repository. Log:
     `target/machine-simulations/probe-linuxcncrsh.log`, scripts in
     `target/machine-simulations/probe/scripts/` (under `target/`, so not durable; the facts below
     are the record). Marks as the probe gives them:
     - *File run, verified.* `hello EMC <name> 1.0`, `set enable EMCTOO`, `set verbose on` (without
       it a successful `set` answers only its echo), `set mode auto`, `set open <absolute path>`
       (outside the config directory too), `get program` names it, `set run`; `PROGRAM_STATUS`
       goes RUNNING to IDLE.
     - *ACK means received, verified.* `set open` of a missing file is ACKed, `get error` gives
       `ERROR Unable to open file`, `get program` keeps the old file, and the next `set run` runs
       the **old** program. A G-code error (`G1 Q7 X10`) is ACKed at `set run` and shows only in
       `get error` after IDLE. Each `get error` pops one error from a queue.
     - *Executing line, verified.* `get program_line` gives the 1-based physical line of the opened
       file (the motion line while it lags the read-ahead). During a non-motion block it stays on
       the last motion line; after abort or E-stop it jumps to the read-ahead line or 0.
     - *Pause, resume, abort, verified.* `set pause` decelerates (about 2 mm on), PAUSED, position
       held; `set resume` continues the same line; `set abort`, running or paused, stops at once,
       IDLE, mode stays AUTO, the file stays open; `set resume` after abort does nothing; `set run`
       after abort starts again at line 1. IDLE does not tell finished from aborted, E-stopped or
       failed.
     - *M6 wait, verified.* `linuxcncrsh` shows nothing: RUNNING, `PROGRAM_LINE` of the line before
       the `M6`, the old tool, no operator text, no error. Only HAL shows it:
       `iocontrol.0.tool-change` is TRUE and `iocontrol.0.tool-prep-number` names the tool, read with
       `halcmd getp` on the host. Pause, resume and abort work during the wait. A `set resume` after
       a `set pause` during the wait leaves the wait standing; it ends only when the changer answers
       (`iocontrol.0.tool-changed`). An `M6` for the loaded tool does not wait. The stock
       simulator never waits: its HAL loops `tool-change` straight back to `tool-changed` (`net
       tool-change-loop`). The probe broke that loop by hand to act as a changer that has not
       answered (`halcmd unlinkp iocontrol.0.tool-changed`, `setp iocontrol.0.tool-changed 0`), and
       ended the wait with `setp iocontrol.0.tool-changed 1` (script `s3.py`). Those `setp` calls
       are the tester's; the connector's "never `setp`" is unchanged.
     - *Machine on, verified.* Until someone else sets E-stop off and the machine on, every `set`
       from `mode` on is `NAK` with no reason, `set abort` too, and `get error` is `ERROR OK`;
       `get estop` and `get machine` answer without enable. E-stop during a run: ESTOP ON, MACHINE
       OFF, IDLE.
     - *One enabled session, verified.* Another client's `set enable` silently takes control, and
       the connector's next `set` is `NAK`. Not verified (read in `emcrsh.cc`): the error text is
       one global shared by all sessions, so another reader can take an error away.
     - *Queued MDI, verified.* `set mode mdi` and `set mdi G1 ...` lines queue and blend (collinear
       only; corners not tested). Ceiling about 10 lines per second; lines sent one per ACK starve
       the motion; every line needs its own `F`; `set mode auto` during MDI motion drops the queue;
       `get program_line` gives no MDI progress. Not verified (read in `emctaskmain.cc`):
       `MAX_MDI_QUEUE` is never enforced in 2.9.9.
     - *Not verified:* homing (the simulator's ini sets `NO_FORCE_HOMING = 1`; real configs need it
       before AUTO, documentation; see "Homing" below); `set run <n>` rebuilding modal state; a file whose name ends
       `.gcode` (the probe opened `.ngc`); `get program_line` after a normal end; corners in MDI;
       any version but 2.9.9 or real hardware.
   - **What slice 1 builds: the file run** from the connector's own `jobs/<id>.gcode`. Frage 0faj
     asked what happens if `linuxcncrsh` takes neither a file nor queued lines; that case did not
     occur, so 0faj decides nothing for slice 1. The customer's words ("LinuxCNC is mandatory. But
     the connector must be able to do it.") hold as built: the connector itself runs the job, with
     no separate program.
     - LinuxCNC must open that file, so the connector runs on the LinuxCNC host. That is today's
       rule for settings (rgmg decision 6), not a new platform constraint. The "Curvyo adapter" is
       rgmg's name for the ordinary connector on that host with `ini` set. Without `ini`, jobs
       answer `NotForController` with "Jobs need the Curvyo adapter on the LinuxCNC host", in the
       form of today's `NEEDS_ADAPTER` text (`curvyo-connector-core/src/settings_source.rs`).
       The PR's demo list names the rule in one line.
     - **Verify before run (Proposal).** The session sends `set verbose on` once after enable.
       Before every `set run` the connector reads `get error` until `ERROR OK`, sends `set open`
       with the file's absolute path, then requires `ERROR OK` **and** `get program` equal to that
       path; anything else refuses Start and nothing runs. Both checks are needed, because an ACK
       means only "received" and another session can take the error. Step 6 either checks a
       `.gcode` name on the simulator or opens the file as `jobs/<id>.ngc`.
     - **Start (Proposal).** Before `set mode auto`, the connector reads `get estop` and `get machine`;
       E-stop on or machine off answers `WrongState` "LinuxCNC is off" with no `set` sent (S1-C42).
     - **Progress and end (Proposal).** Progress is `get program_line`, which is an output line of
       the stored text (the line map's numbering). The connector keeps the last sample taken before
       IDLE; that is the executing line of Stopped and of an interrupted job (S1-C32), never a
       later sample. At Done no executing line is claimed (`get program_line` after a normal end is
       not verified). At IDLE the end is classified by `get error`, `get estop` and `get machine`:
       Done only with no error, E-stop off, machine on and no Stop of its own; otherwise the job is
       interrupted at that line, with the error text where there is one. During the run the
       connector polls `get error`, since errors reach it nowhere else. Note 2026-12-25
       (architect, `adrs.md` C24): "no error" means `ERROR OK` was read. An error read that timed
       out is not that, and the end is interrupted.
     - **Homed (note 2026-12-25, `adrs.md` C24).** The homed state is the level the three
       `get joint_homed` answers give, told to the job machine both ways. A Continue's `G53` retract
       needs it. The Z top is the INI's `MAX_LIMIT` in millimetres, scaled from
       `[TRAJ] LINEAR_UNITS`, or unknown.
     - **A `NAK` (Proposal).** With E-stop on or the machine off it is "LinuxCNC is off". With both
       fine, the connector has lost control to another session; it sends `set enable` again only
       at the owner's next Start, never during a run. Confirmed (architect, 2026-12-23): the words
       for a `NAK` with the machine on are the spec's default in S1-C42, `WrongState` with "No
       control of LinuxCNC", and nothing runs. The probe found one cause of such a `NAK`, another
       session's `set enable`, and the words name that cause without an instruction.
     - **Homing (Proposal).** Not tested by the probe: the simulator's ini sets
       `NO_FORCE_HOMING = 1`. A not-homed refusal is expected to surface through the `get error`
       text, like any other refusal LinuxCNC gives after an ACK. The job then ends interrupted with
       that text ("Progress and end"). Slice 1 has no extra criterion for it, and the PR names homing
       as not tested.
     - Pause is `set pause`, Resume `set resume`, Stop `set abort`.
     - **The `M6` wait (lead's decision, 2026-12-23, Proposal, vetoable at the demo).** The
       connector already runs on the LinuxCNC host for jobs, so during a run it reads
       `iocontrol.0.tool-change` with `halcmd getp`.
       - The call lives in `curvyo-connector-io` beside the `linuxcncrsh` link. It is read-only and
         never `setp`. `halcmd` runs as a separate process, so no GPL code is linked.
       - It is sampled with `get program_line`. TRUE while RUNNING shows the job as waiting at the
         change (S1-C31, the words of `ux-notes.md` 1.4), at the executing line the connector
         reports. FALSE again shows Running.
       - On the wire the wait is the job state `Paused` with a new optional field that names the
         wait as a tool change at the controller. The field's name is the implementer's. It is
         an additive minor, because a new `JobState` variant would be `Malformed` to an older app.
         An older app shows a plain Paused. Today the app derives a GRBL pause's words from the
         `M0` line of the job text (`paused_line`, `editor-wasm/src/session/cnc/export.rs`); no
         built state carries this wait.
       - The words name no tool, so `tool-prep-number` is not read.
       - The wait ends at the controller only: Curvyo's Resume (`set resume`) does not end it
         (probe), and the connector never sets `tool-changed`.
       - Not chosen: inferring the wait from the job text (an `M6` after `PROGRAM_LINE`, position
         still). An `M6` for the loaded tool does not wait, so an inference would show a wait that
         is not there.
       - If `halcmd` is not found or a call fails, the job shows plain Running and the PR reports
         S1-C31 as not met on that host. Nothing is guessed.
     - A held job in the list reads "Ready: <file>", as built.
     - Continue (Decision 8g5t) writes an entry file (the x0k2 criterion 7 sequence in LinuxCNC
       words, then the text from the entry on), opens it by the same verify-before-run sequence and
       runs it from its first line; progress maps the entry file's lines back to the stored text by
       the entry's offset. It never uses `set run <line>` (modal rebuild not verified).
   - **Not chosen.** Queued MDI: about 10 lines per second, starved when sent one per ACK, `F` on
     every line, the queue dropped by a mode switch, and no per-line progress. HAL pins, the
     Python `linuxcnc` module (not a pure Rust process) or libnml directly (links GPL-2.0 code and
     needs unsafe FFI, so an ADR and a licence decision) as the way to run jobs: not needed,
     because the file run works. HAL is read only for the `M6` wait, through `halcmd getp`.
   - In every case:
     - the connector never sends `set machine on` or `set estop off`;
     - Start on a machine that is off or in E-stop answers `WrongState` with "LinuxCNC is off",
       and no `set` command is sent, only `get estop` and `get machine` are read (S1-C42). The text states the cause and gives no instruction. The
       app greys Start with "Controller state: Machine off" or "Controller state: E-stop", and
       a Start that races the state shows "Not started: LinuxCNC is off" (`ux-notes.md` 1.3);
     - a laser job answers `ModeMismatch` with "LinuxCNC takes spindle jobs only for now"
       (Decision z3bf);
     - jog, home, probe, points, fire test, unlock and the guide's confirms stay `NotForController`.
   - On the app's side, `can_send`, and `connector_speaks` in `ui-core/send_button.rs`, are Curvyo
     product facts (ADR g155, decision 3). `mill-linuxcnc` becomes sendable in slice 1.
10. **Goldens** in `curvyo-connector-core/tests/fixtures/messages/`:
    - `submit_job_rs274ngc.json`;
    - `job_rejected_not_canonical.json`;
    - `job_accepted_warnings.json`;
    - `welcome_formats.json`, which holds `dialect_keys`;
    - `submit_job_map_blocks.json`;
    - the released point with `block`;
    - the `Paused` state with the tool-change wait (decision 9, "The `M6` wait").

    Today's goldens stay unchanged. The proof that an older client is unaffected is that they still
    parse.

## Consequences

- The connector parses and translates every canonical job once. R3 measures the cost and the PR
  reports it; a large value is an entry in `docs/technical-debt.md`, never a block (S1-C19).
- Two clients that send one job get one translation, because the connector holds it.
- An older app that sends dialect text keeps today's behaviour on a connector that holds a config.
  It never uses that config, and the connector does not warn about it (a known limit, noted in ADR
  x7wr).
- LinuxCNC jobs are slice 1's only demo, because there is no `curvyoctl send` (Frage fssz C,
  customer 2026-12-23). The risk that `linuxcncrsh` takes no job is gone: the probe of 2026-12-23
  ran a file (decision 9). Step 6 checks the `.gcode` name on the simulator; homing stays
  unverified, because the simulator does not force it, and a not-homed refusal is expected
  through `get error` (decision 9, "Homing").
- The `M6` wait needs a working `halcmd` on the LinuxCNC host. `halcmd` is part of LinuxCNC, but
  only 2.9.9 in the simulator was checked. Where it is missing or cannot reach HAL (for example
  under another user), the job shows Running throughout and S1-C31 is reported as not met there.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): the formats a connector takes differ from machine to machine, so they
move from `Welcome.formats` into each machine's entry of the new message `Machines`, which follows the login. The job files,
`blocks.json` included, are in `machines/<id>/jobs/`.
