# UX notes: Canonical machine interface (`bkdk`), slices 1, 1b, 2, 2b, 3, 4 and 5

ux-engineer, 2026-12-23, fifth pass (the customer's answers of 2026-12-23 applied: Frage fssz C, hcqq B, 0wpc B,
7c26 A, 0faj, js0z A, 2xpa B, vg4t B; Frage 9xh5 C, 2026-12-24). Sixth pass 2026-12-25: review of the step 6 build;
section 1 gained the words the build needs (Unlock, the Jog toggle and the Machine pane on LinuxCNC, the refused Send
job..., the `NAK` lines, the wait line's number, a stop at a tool change), each marked where it is new. Seventh pass 2026-12-26: section 2 follows the slice 1b build where it differs by
decision (each such place says "built 2026-12-26"), and section 5's rows are in `docs/design-system.md`. These notes cover slice 1 (S1-C1 to S1-C42) and slice 1b (S1b-C1 to S1b-C31) of
[specification.md](specification.md) in the product owner's restated revision of 2026-12-23 (Status Ready). Eighth
pass 2026-12-27: section 7 covers slice 2, Outputs (S2-C1 to S2-C17), before its build; sections 1 to 6 are unchanged.
Ninth pass 2026-12-27: section 8 covers slice 3, Smoothie and Duet jobs (S3j-C1 to S3j-C16), before its build; sections 1
to 7 are unchanged. Tenth pass 2026-12-27: section 9 covers slice 4, further G-code laser dialects (S4-C1 to S4-C15),
before its build; sections 1 to 8 are unchanged. Eleventh pass 2026-12-27: section 10 covers slice 5, the other families'
writers (S5-C1 to S5-C11), before its build: no change in the editor, one condition for the Licences view; sections 1 to 9 are unchanged. Twelfth pass 2026-12-27: section 11 covers slice 2b, outputs from operations and the wider hand switch (S2b-C1 to S2b-C16), before its build; it amends 7.4 and 7.6 where it says so (each amended place points to section 11). Everything marked **(Proposal)** is vetoable at the demo. Light theme only.

Checked against:
- the built code: `MachineBody.tsx` (`hasSettings`), `curvyo-editor-wasm/src/session/machines/mod.rs`
  (`cnc_connection`), `machines/fields.rs` (the tool-change line), `session/cnc/export.rs` (`cnc_connector`),
  `session/output/send_shape.rs`, `curvyo-app/src/connector_start.rs` (the "Controller state: " cause),
  `curvyo-cnc-core/src/gcode/dialects/linuxcnc.rs` and `curvyo-connector-core/src/setup_form.rs`;
- the UX notes of `3q0n` (sections 0, 1, 4, 11, 13, 19), `x0k2` (sections 1, 2, 3, 9, 10), `cac8`, `0128`
  (sections 1 to 6) and `docs/design-drafts/2026-11-machine-families/ux-unify.md` (4.3 to 4.5);
- ADR drafts 3vpj (decision 9), bw87 and x7wr, and C16, C18 (the refusal words) and C22 (page copies) of `adrs.md`;
- the `docs/design-system.md` rows named in each section.

Rules applied throughout:
- operations are tools;
- nothing pops open in the panel;
- no hint labels and no notice after a success;
- deletes are inline;
- a full bar gets a second row;
- a control that cannot act is greyed in place with its cause, never removed (rights are drawn, not greyed).

These notes add no new colour token and no new component kind. They hold no question block of their own: the
customer's questions are the spec's (Frage fssz, 9xh5, hcqq, 0wpc, 7c26, 0faj, js0z, 2xpa, vg4t; for slice 2 Frage
4bxh and 0rf4, built in section 7 with their defaults and answered 2026-12-27, 4bxh B + C and 0rf4 B, in section 11), referred to here as `Frage <id>` (CLAUDE.md §1). Section 4
lists the answers of slices 1 and 1b and the texts they select; all of those are answered.

Examples use the connector `workshop-pi`, the CNC machine `Bed mill`, the owner app `Laptop` and the member app `Phone`.

## 1. Slice 1: what the operator sees

### 1.1 What changes, in one look

| Who | Change |
|---|---|
| GRBL family (laser and mill) | **Nothing visible.** Curvyo's own jobs stay dialect text until slice 1b; Export job file gives the same file as before (S1-C3), apart from the one reworded comment of S1-C4. |
| A CNC machine whose Output is LinuxCNC | It gets what a GRBL mill has today: the Connection group, the Machine pane toggle, Send to machine and the Machine controls footer with jobs. Jog, Home and Frame stay greyed. |
| `curvyoctl` | No new command in slice 1 (Frage fssz C, section 1.8). |

**Why LinuxCNC needs an unlock.** LinuxCNC is `can_send: false` today
(`curvyo-cnc-core/src/gcode/dialects/linuxcnc.rs:14`). That one fact hides three things on a LinuxCNC machine:
- the Connection group of the Machines tab body (`cnc_connection`, `machines/mod.rs:275`);
- Send to machine in the Output group (`cnc_connector`, `cnc/export.rs:109`, `0161` criterion 92);
- the Machine pane toggle (`hasSettings` in `MachineBody.tsx`, which needs a connection).

S1-C29 makes `mill-linuxcnc` sendable; the spec lists it as changed accepted behaviour (`3q0n` S10a-C1).

**LinuxCNC is mandatory for slice 1 (Frage 0faj, answered 2026-12-23).** Step 0 ran on 2026-12-23 and found the file run
(`linuxcncrsh` runs a file; spec "Probe result", `adrs.md` C14), so slice 1 does not wait and Frage 0faj is moot;
nothing is left to confirm. Slice 1 never ships without the LinuxCNC parts of this section.

### 1.2 Where a LinuxCNC machine is picked

No new picker. These are the existing places, in the order the operator uses them:

1. **Machines tab**, CNC section, **+ Machine** (row "Machines tab (machine families, 2026-11-28)").
2. In the new machine's body, the row "**Output format pick**": the row **LinuxCNC** (`.ngc`). It keeps its second line
   "Untested on hardware" until the hardware proof exists. The pick is one step "Edit machine".
3. After that pick, the body shows the **Connection group**, as on a GRBL mill: Connector address, then the Connector
   group with pairing (row "Connector group (`0064`)").
4. The connector is set up outside the app. `setup_form.rs` already treats `linuxcnc-rsh` as `OtherKind`. Paired as an
   owner, the "Connector program group (`0169`)" shows text rows ("Controller LinuxCNC", "Host 127.0.0.1:5007") and its
   line "Set with curvyoctl on this connector". Slice 1 adds no LinuxCNC item to the Controller pick **(Proposal)**. The
   customer sets the simulator up with `curvyoctl apply-config -f connector.toml`.
5. The **Machine pane toggle** (`3q0n` 0.1) is in the tree for this machine. The pane shows **Settings only**, from the
   INI, with no tab strip (`3q0n` 19.1, accepted): the Set up assistant and the Jog tab are the GRBL family's. The rule
   reads the connector's controller, not the profile **(Proposal)**: while the connector reports `dialect_keys` naming
   `mill-linuxcnc` (or, from an older connector that names no keys, the controller name `LinuxCNC`), the Set up and Jog
   views are absent, and a remembered tab "Set up" or "Jog" opens Settings. Before the first status of the connector the
   pane shows what it shows today.

**Body line that changes** (in the spec's table of accepted behaviour, `3q0n` S10a-C1 row). Today a LinuxCNC body
shows the plain line "Tool change scenarios · Manual only, no live link" (`fields.rs:490`, `3q0n` 11.13). With a live
link that is no longer true. On a LinuxCNC machine it becomes **"Tool change · Controller does this"**, the guide's chip
words (`3q0n` D26, S9-C16). The other export-only dialects keep the old line.

### 1.3 Making, saving and sending the job

**Export job file** (Output group, the one Primary button): unchanged. One press, then the OS save dialog with
"LinuxCNC G-code, untested on hardware" and `.ngc`. The bytes equal today's (S1-C1, S1-C3), except the reworded
comment "Set Z again: no tool length offset" (S1-C4), listed in the PR.

**Send to machine** (row "Send to machine button (`0125`)"): the `CirclePlay` symbol button right of Export, on a
LinuxCNC page with a connector address. Names, the armed send-and-start, the 400 ms guard and the busy states are as
built. It sends the `mill-linuxcnc` dialect text that Export writes (S1-C29).

New causes for a greyed Send. Each is greyed in place, with tooltip line 2 and an sr-only description; the first cause
that applies wins, after the built ones:

| Case | Cause text |
|---|---|
| The page's Output is GRBL, GRBL M3, grblHAL or GRBL-STM, and the connector drives LinuxCNC | **"This connector drives a LinuxCNC machine"** (new, in the pattern of `send_shape.rs`; read from `ControllerInfo.dialect_keys`, S1-C38) |
| The page's Output is LinuxCNC, and the connector drives a GRBL-family controller | "This connector drives a GRBL machine" (exists) |
| A laser page, and the connector drives LinuxCNC (Decision z3bf) | **"LinuxCNC takes spindle jobs only for now"** (the connector's `ModeMismatch` words of S1-C28, checked in the app before the send) |
| The connector has no INI, so it is not on the LinuxCNC host (ADR 3vpj decision 9) | **"Jobs need the Curvyo adapter on the LinuxCNC host"** (the connector's words; the same noun as the accepted `3q0n` 19.5 line "Settings need the Curvyo adapter on the LinuxCNC host", so both change together if the architect renames it) |

**How the app knows (review 2026-12-25).**
- **(Proposal)** The page's key and the connector's keys are compared **by family**, not key by key: a GRBL-family page (`mill-grbl`,
  `mill-grblm3`, `mill-grblstm`, `mill-grblhal`) on a connector whose keys name any GRBL-family key has no cause, so
  the GRBL family sees nothing new (1.1) however many keys a connector lists (S1-C38). Keys unknown (an older connector,
  or before the first answer): no cause, as today (reachability is never guessed, `0125` S3).
- **Built (closing round 1).** The no-INI cause travels as `ControllerInfo.dialect_keys` present and empty ("none" in the
  app): Send is greyed with the connector's words "Jobs need the Curvyo adapter on the LinuxCNC host" (the cause row
  `format_not_spoken`).

**A refusal that carries the connector's words (review 2026-12-25).** Wherever a job is refused (`JobRejected`) or a
command is refused (`Error`), the line shows the connector's words, never the code's name (no "ModeMismatch", no
"NotForController" on screen):
- a refused job, from Send to machine or Send job...: "Not received: <words>" (built in closing round 2: the words
  travel in `JobRejected.detail` through `SendError::RejectedSaying` and `Resolution::RejectedSaying`; a refusal with no
  words keeps the table's words as before) (the failure line of the Output group or
  of the job block, `role="alert"`), for example "Not received: LinuxCNC takes spindle jobs only for now";
- a refused Start (footer Start, or the start of Send and start): "Not started: <words>", for example "Not started:
  LinuxCNC is off";
- an older connector that sends a code without words: the built table's words, and for the codes it lacks
  **(Proposal)** `ModeMismatch` "Not received: Not for this machine's mode", `DialectMismatch` "Not received: Not for
  this controller", `NotForController` "Not received: Not for this controller yet", `NotCanonical` "Not received: Not a
  canonical job".

**Machine off or in E-stop (S1-C42).** Send is not greyed for it: as for any state other than Idle, Send holds the job
and does not start (press table). **Start** in the footer is greyed "Controller state: Machine off" or "Controller
state: E-stop" (the built `connector_start.rs` pattern). If a Start races the state change, the connector's answer
"LinuxCNC is off" shows in the footer's built failure line as "Not started: LinuxCNC is off" (`role="alert"`, until the
next press or state change); the start of Send and start shows the same words in the page's "Not started" line, never
"Connector busy". No line says how to turn the machine on (no tips). Curvyo never switches it on (S1-C27). When the machine is on and the connector has lost
control to another session (a `NAK`), the line reads "Not started: No control of LinuxCNC" **(Proposal, the default
of S1-C42)**.

**Press counts**, all with a paired owner app and Idle:

| What | Presses |
|---|---|
| Save the job as a file | 1 (Export job file), then the OS dialog |
| Send and start from the page | 2: Send arms ("Press again to send to machine and start"), Send confirms |
| The same with the safety notice due (`bjx3`, CNC Send) | 2: Send opens the checklist in place of the Export and Send row, then "Confirm and start" (the tick is optional) |
| Send while the machine is not Idle | 1. It holds the job and does not start ("Ready: <name>"); then Start in the footer, 1 |
| Stop | 1, never asks |
| Continue after a Stop (common case, x0k2) | 2: Continue job, Continue from line |

### 1.4 Machine controls footer on LinuxCNC

Row "Machine controls (Operations tab) (`0118`)" and "CNC machine controls", unchanged in shape: the toolbar keeps
Home, Jog | Send job..., Start / Resume, Pause, Stop, and the Frame row stays above it (W2: nothing moves).

| Control | Slice 1 on LinuxCNC |
|---|---|
| Start / Resume, Pause, Stop | enabled by the built rules (were greyed "Not for LinuxCNC yet"); Start greyed "Controller state: Machine off" or "... E-stop" (1.3) |
| Send job... | enabled. In slice 1 every file goes as dialect text with the page's mode, as built. **From slice 1b (S1b-C30)** a file whose first line that is not blank and not `%` begins with `(curvyo canonical` (the E1 line) goes as a canonical job (format `rs274ngc`, the E1 line's mode); any other file as dialect text (Frage 0wpc B) |
| Home, Jog, the Frame button | greyed **"Not for LinuxCNC yet"** (`3q0n` 19.1; S1-C27 keeps them refused). They are greyed, not removed, so the toolbar keeps its shape. **Jog** is the pane toggle: on LinuxCNC the pane has no Jog tab (1.2 item 5), so the toggle is greyed with the same words and keeps its Tab stop **(Proposal)**. This changes no accepted behaviour: `0118` criteria 15 and 20 ("never greyed while paired") were written for the GRBL family, and a LinuxCNC page had no footer before this slice |
| **Unlock** (in the job block while the state is Alarm, and in the Continue bar's Machine step) | greyed **"Not for LinuxCNC yet"** (review 2026-12-25, Proposal): the E-stop and Machine off alarms are cleared at the LinuxCNC screen, and the line clears by itself when LinuxCNC reports the state back (`AlarmCleared`). The alarm line keeps its words, "Alarm: E-stop" or "Alarm: Machine off" |
| The Frame pick (Rectangle \| Rubber band) | stays enabled, as the Frame row rule says |

**How the app knows the controller is LinuxCNC (review 2026-12-25).** From the connector's `ControllerInfo.dialect_keys`
naming `mill-linuxcnc`; only a connector that names no keys (older than slice 1, which refuses every job command on
LinuxCNC) is recognised by its controller name. The display name is never the first test.

**Job block states** (the `0064` form: state words, elapsed time, bar, counts line with the name), with no new words
except one:

| State | State line | Announced |
|---|---|---|
| Held | "Ready: box.ngc" | as built |
| Running | "Running 120 / 412" + elapsed time, bar | as built (start once) |
| Waiting at an `M6` (S1-C31) | **"Paused at line 1,482: Waiting for the tool change at the controller"**, the built "Paused at line n: ..." form. **n is the line of the `M6`** (Proposal, 2026-12-25): the operator finds that line in his file and on the LinuxCNC screen. `linuxcncrsh` reports the line before it (the probe), so the connector, which holds the run file, names the first line at or after the reported one that holds the `M6`, mapped back through the entry offset; the counts and the bar follow the same line | polite, once |
| Pause or Resume refused by LinuxCNC (`NAK`, another session holds control) | **"No control of LinuxCNC"** as the failure look of the state line (`--destructive`, `CircleAlert`), the bar kept under it, until the next state change or press; the job stays Running or Paused as LinuxCNC reports it | alert, once |
| Stop refused by LinuxCNC (`NAK` to `set abort`) | the built "Could not confirm the machine stopped" (the connector's `StopUnconfirmed`), not "No control of LinuxCNC": a Stop that may not have stopped is a safety state, and the built words say exactly that | alert, as built |
| Paused, Resumed | as built | as built |
| Done | the built Done line with the line count | as built |
| Stopped | "Stopped at line 1,482"; the job comes back as the interrupted row of the Job list | alert, as built |

The counts are lines the connector streams or runs, never canonical blocks (S1b-C29 states it for 1b; it holds here
too). A file sent with Send job... as a canonical job shows the same block as any job: the held line with its file
name, and the counts line "212 lines, 4.7 KiB, Laptop" (the built form).

**Send job... refused in slice 1 (review 2026-12-25).** The job block's failure line, `role="alert"`, by the refusal
rule of 1.3: "Not received: LinuxCNC takes spindle jobs only for now" (a laser file, 1.6), "Not received: Jobs need
the Curvyo adapter on the LinuxCNC host" (no INI). Nothing is held; the counts line names the chosen file, as built.

**The connector's other new words (step 6, adopted 2026-12-25).** They read as the connector sends them, in the
built places; none is a tip:
- "Tool 2 is in the spindle, the job is at tool 3": Continue job's cause on the interrupted row (`x0k2` section 9,
  after the job-text causes);
- "Retract height unknown": the same place, as on a GRBL machine without limit switches (built words);
- "T2 is in no pocket of the magazine" (after "Line n: ") and "a plate on the workpiece needs its touch point in the
  machine config": Send job...'s "Not received: ..." line, from a changer or a described change the job cannot use
  (review 2026-12-25; "magazine" is the word of the changer step);
- the config refusals at Send ("Not received: spindle.dialect: mill-linuxcnc is not for a GRBL controller", a position
  outside the travel, "spindle.changer.path: ...", "The air add-on air-pump is not configured on this connector"):
  the field's path leads, as in a `Set`'s refusal (2.4), because it names the field exactly **(Proposal)**; a row with the field's label as words is a later polish, not built;
- "LinuxCNC did not report how the program ended" and "LinuxCNC did not answer after the program was started": the
  interrupted row's line and the job block's Stopped line (alert, as built for an interrupted job).

**Send job... with an E1 file that is refused (from slice 1b, S1b-C30; Frage 0wpc B, Proposal).** The answer shows in
the job block's built failure line, as 1.6 does for a laser file: "Not received: " and then the words of `adrs.md`
C18, unchanged:
- "Not received: Line 14: G20 is not taken in a canonical job" (`NotCanonical`);
- "Not received: Line 1: canonical 2 needs a newer connector" (E1 version too new). **Checked in the app** against
  `Welcome.formats.canonical`: nothing is sent, never as `gcode` (S1b-C30, `adrs.md` C17);
- "Not received: Jobs need the Curvyo adapter on the LinuxCNC host" (`NotForController`);
- a connector whose `Welcome` names no canonical capability (checked in the app, nothing sent): "Not received: This
  connector takes no canonical jobs; it needs a newer connector".

The line stays until the next press or state change. Nothing is held, and the machine does not move.

The `M6` wait:
- No tool-change guide shows. The change is the controller's, as for grblHAL's native change.
- Resume in the toolbar is greyed "Confirm the tool change at the controller" during the wait: `set resume` does not
  end it (step 0, 2026-12-23), only the changer's answer at the LinuxCNC host does (Proposal). Pause and Stop stay.
- When the change is confirmed at the controller, the wait ends in Curvyo too, by the HAL pin, and the job reads
  Running again.
- A `NAK` to Pause or Resume during a run (another session took control): "No control of LinuxCNC" in the state line
  (table above; Proposal). A `NAK` to Stop: "Could not confirm the machine stopped" (table above).
- The connector reads the wait from HAL (`halcmd getp`, S1-C31). If `halcmd` is not found or fails, the job shows
  Running throughout, and the PR reports S1-C31 as not met on that host (spec).

### 1.5 Continue job on LinuxCNC (Decision 8g5t, Proposal)

**Built (step 0 found the file run).** The interrupted row of the "Job list (`0132`)" offers **Continue job** as on GRBL
(`x0k2` section 1). The Continue bar has the same steps. The controls that need motion from Curvyo are greyed in place
with "Not for LinuxCNC yet":
- the Machine step's **Home**;
- **New tool**, which starts a measurement;
- **Workpiece moved**, which uses the reference points of the Jog tab.

The operator homes, changes the tool and touches off at LinuxCNC. The steps then follow the status (x0k2 section 8).
**Workpiece is set up**, **Earlier**, **Later**, **Cancel** and the Start action work. Press count in the common case:
2 (Continue job, Continue from line). The Machine step's **Unlock** is greyed "Not for LinuxCNC yet" too (1.4).

**A stop at a tool change (review 2026-12-25, Proposal).** The Tool step never asks for a measurement on LinuxCNC: New
tool is greyed, so a step that waits for one ("Stopped at a tool change", Start reading "Tool not measured") would be a
dead end. On LinuxCNC the step reads **"Stopped at a tool change"** as a plain status with no button, Start is
enabled, and the entry begins with the change's `T<n> M6` line, so LinuxCNC changes the tool itself and the `M6` wait
of 1.4 shows. If the connector cannot enter there, Continue job is greyed "Not for LinuxCNC yet" on that row instead
(the cause of the fallback below). Either way, no state is reached that no press can leave.

**If the Simulator run of S1-C34 fails.** Continue job is greyed in place with **"Not for LinuxCNC yet"** (S1-C34). In `x0k2` section
9's ordered list this cause goes **between cause 2 (the NoController text) and cause 3 (from the job text)**. A machine
that cannot continue at all says so before any cause about this job. Remove stays.

### 1.6 Laser on LinuxCNC (Decision z3bf, Proposal)

- A laser page never reaches LinuxCNC: Send is greyed "LinuxCNC takes spindle jobs only for now" (section 1.3).
- Send job... with a laser file is answered in the state line as a failure: "Not received: LinuxCNC takes spindle jobs
  only for now".

### 1.7 Focus, keyboard and names (slice 1)

- Slice 1 adds no new control, so no Tab order changes. A control greyed "Not for LinuxCNC yet" (Home, Jog, Frame,
  Unlock, New tool, Workpiece moved) keeps its Tab stop, its two-line tooltip and its sr-only description; a press on
  it does nothing (no line, no sound).
- A cause appearing or clearing never moves the focus. The Machine pane opening on Settings in place of a remembered
  Set up or Jog tab (1.2 item 5) does not move the focus either.
- The Send button's names, "Send to machine" and "Send to machine and start", are as built.

### 1.8 `curvyoctl send` (Frage fssz)

Not built (Frage fssz C, answered 2026-12-23): there is no `curvyoctl send`, so S1-C35 to S1-C37, the CLI's refusal
rule for line texts and the CLI's no-capability string are not built; hand-written files go with Send job... (1.4).

## 2. Slice 1b: what the operator sees

### 2.1 Which rows become the connector's

This applies only to a **moved** machine while it is connected: its connector holds the section of the profile's job
mode, `spindle` for a mill and `laser` for a laser (S1b-C13, S1b-C18; x7wr decision 7). "Holds a config" and "holds no
config" are meant per mode throughout these notes: a connector that holds only the `laser` section holds none for a
mill. Rows not listed stay the profile's, exactly as today. That includes Safe height (`3q0n` D25), Width,
Height, Z travel, Spindle max, Max power (rule below), Laser mode, heads, materials, fixtures, own points, the assistant's answers (Set up steps
1 to 5) and every `$` or INI row of the Settings table (those are the controller's).

| Place | Row | For a moved machine |
|---|---|---|
| Machine pane, Settings tab | **Program** group: Header lines, Footer lines (laser and CNC, `3q0n` section 4) | the connector's |
| Machine pane, Set up tab (mill) | steps **Tool change**, **Change position**, **Plate position** / **Sensor position** / **Plate on the workpiece**, **Tool changer**, **Magazine** (`3q0n` 11.10, 13.9) | the connector's; stored with one `SetMachineConfig` at Next of the last step, where today the profile is written |
| Machines tab, CNC body | the plain line "Tool change · <scenario>" (`3q0n` 11.13) | reads the connector's |
| Machine pane, Set up tab (mill), step **Tool change** | **Change height** (0.5 to 1 000 mm, default 30) **(Proposal, Frage r4q1, 2026-12-26)** | the connector's (S1b-C33); a value outside the range shows the connector's refusal under the row ("spindle.change_height_mm: 0.2 is outside 0.5 to 1000"), the row stays pickable; it joins the rows of the copy comparison (S1b-C19) and a write is no History step (0wpc B) |
| Machine pane, Set up tab (mill), step **Tool change** | **Spin-up** (0 to 30 s, default 3) **(Proposal, Frage r4q1, 2026-12-26)** | the connector's, as Change height ("spindle.spin_up_s: 40 is outside 0 to 30") |
| Machines tab, CNC body | Probe, Plate, Distance, Probe feed (the manual pause's probe, `0161` 21.4) | the connector's (S1b-C1: part of the tool-change description) |
| Machines tab, CNC and laser body | "**Output format pick**" (the dialect key) | the connector's (section 2.6) |
| Machines tab, laser body | Air pump **Drive** and **Output** / **Hook** (row "Machine add-ons (`qg91` slice 4)") | the connector's, as far as they are today's air choice (S1b-C1, format 1: `none`, `analog M67 E Q` or the add-on marker, x7wr decision 1) |
| Machines tab, laser body | Output (plain line) | reads the connector's key (`laser-grbl`, `laser-grblhal`) |

**The one marker of "where it lives".** The Program group heading count reads "Curvyo · 2" today (`3q0n` 4.1). The word
means "these live in Curvyo". For a moved machine while connected it reads **"workshop-pi · 2"**, the connector's name
**(Proposal)**. Not connected, it reads "Curvyo · 2" as today, because "moved" is never stored (S1b-C18). The fields
themselves look as before. Where the setup lives is said once, in the Setup row (2.2). No row gets a badge.

**Max power (Frage 7c26 A, answered 2026-12-23).** The config holds no maximum; the connector scales a laser's `S`
with the controller's `$30`. The Max power row stays the profile's, editable as today (and `cac8`'s Take from machine
fills it as built). Export scales with the page's Max power, Send with `$30`. Where the two differ, `cac8`'s "Differs
from machine" block shows the Max power row, as built; that row is also the difference between what Export and Send
write. No other line, mark or block says it.

A controller that reports no maximum gets no laser job of a moved machine (S1b-C21) **(Proposal)**: Send is greyed in
place with **"The controller reports no S maximum"** (tooltip line 2, sr-only description, after the causes of 1.3),
and Send job... with a laser E1 file shows "Not received: The controller reports no S maximum". Export is not greyed
for it (it scales with the page).

**Send waits on the setup (built 2026-12-26, default A of the architect's pending question "Send while this page's
copy differs from the connector's setup"; Frage ndek).** Send is greyed in place, after the causes of 1.3:
- **"Reading the connector's setup"** while a connector that announced dialect keys has not answered `GetMachineConfig`;
- **"Saving the connector's setup"** while a config write is on its way or queued (2.4);
- **"Keep the connector's setup first"** while the block of 2.3 stands (the step the owner can take is Keep, not Update
  pages; closing round 4, **Proposal**);
- **"Update this page to the connector's setup"** while the page's copy differs from the connector's section of its mode
  and the block does not stand: after Keep or a push until Update pages (2.10).

**One order of Send's causes, CNC and laser alike (closing round 4):** the waiting causes first (Reading, Saving, because
what follows is read from a config that is not final), then "The controller reports no S maximum" (laser), then the key
causes of 2.6, then the copy's causes (Keep first, Update this page). The words name no connector (static,
**Proposal**). Export is never greyed for them.

### 2.2 The Setup row (migration, S1b-C18)

**Place.** The row stands in the machine's Connection group, directly under the Connector group (after its Controller
block) and above Add-ons, on the trust block's grid: 80 px label column, 12 px. One place, never both.

| State | Label | Value | Control at the right |
|---|---|---|---|
| Connected owner, the connector holds no config for this machine's mode | Setup | "In this Curvyo" | **Move** (outline text button, 28 px, 36 coarse) |
| The same, an older connector (`UnknownType`, S1b-C7) | Setup | "In this Curvyo" | Move greyed "Needs a newer connector" |
| Member, the connector holds none for this mode | Setup | "In this Curvyo" | none (rights drawn) |
| Moving | Setup | "In this Curvyo" | Move busy (`LoaderCircle`, `aria-busy`) |
| Connected, the connector holds a config for this mode | Setup | "On workshop-pi" | none |
| Connected, the config is newer than this app (S1b-C23) | Setup | "On workshop-pi · needs a newer Curvyo to edit" | none |
| Connector out of reach, no connector address, browser build, never paired | (the row is absent; nothing is stored, S1b-C18) | | |

- **Move** (its one-line meaning is in Frage 9xh5, answered C 2026-12-24; Move as agreed in Frage 3drq C):
  - Outline text button with `ArrowRightLeft` 16 px (built 2026-12-26). Accessible name and tooltip: "Move this
    machine's setup to workshop-pi".
  - One press, not armed. Nothing is lost: the profile's values become the copy.
  - It sends `SetMachineConfig` on the current `base` (`null` when the connector holds no config at all), with this
    machine's mode section added to the sections the connector already holds; the other mode's section stays as it
    is (x7wr decision 7). After the answer the value reads "On workshop-pi" and the button leaves.
  - The row keeps its 28 px place, so nothing slides under the pointer.
  - The focus goes to **Test connection** (the group's first control, as after pairing).
  - No notice.
  - It is offered whether or not the profile holds only defaults (S1b-C18).
- **Failure:** one failure line under the row (`--destructive`, `CircleAlert`, `role="alert"`), "Not moved: <cause>":
  - "Not moved: spindle.change.safe_z_mm: 40 is above the Z travel (Z -80 to 0)" (`InvalidConfig`: the connector's words,
    path first **(Proposal)**);
  - "Not moved: Connection lost";
  - "Not moved: this app is a member" (rights changed between the draw and the press);
  - "Not moved: Changed by another owner" (`ConfigChanged`: another client wrote between the draw and the press; the
    words of 2.4) **(Proposal)**. The row then reads what the connector now holds for this mode;
  - "Not moved: Needs a newer connector" (an older connector answers `UnknownType` at the press, S1b-C7; built
    2026-12-26).

  The line stays until the next press; it outlives a dropped connection (built 2026-12-26).
- **No dismiss, no nag.** The row is a state readout with one action. It stays while the condition holds and says
  nothing more.
- **Before the press,** jobs go as dialect text with today's bytes (S1b-C18).
- **After a Reset of the connector** (Frage 2xpa B): the config is kept, so the row still reads "On workshop-pi"
  after re-pairing.

### 2.3 When the connector already holds another setup (S1b-C19)

This happens at connect, for an owner's app whose copy differs from the connector's section of this mode: another install moved
first, a foreign program set one, or this app's copy was edited while the connector was out of reach (Frage hcqq
B). The Setup row's value reads "On workshop-pi". Under it, in place, stands the non-destructive form of the
"**Inline confirm**" (inline form frame, no red ground, `role="group"` named by its sentence):

```text
workshop-pi holds another setup for Bed mill.
Header lines            this Curvyo 2 lines · workshop-pi 1 line
Safe Z                  this Curvyo −2 · workshop-pi −5 mm
[ Keep workshop-pi's setup ]
```

- **Rows:** the look of the "Machine differences (`cac8`)" rows. Each row has a 20 px name and a value text, and wraps
  to 36 px. A row is a `dl` entry, not a Tab stop, with an sr-only text: "Safe Z, this Curvyo −2 mm, workshop-pi −5 mm".
  Lines are given as counts; when both counts are equal, the row shows the first line that differs ("line 2: ...").
  Each row names one field (a leaf row, built 2026-12-26, **Proposal**). At most 6 rows show; the rest read "and 3 more".
  Order: as in section 2.1, top down. The "this Curvyo" values are read from the untouched copy; nothing is held aside
  (S1b-C19).
- **Keep workshop-pi's setup:** the Apply look with `Check`, the default. One press, not armed: the copy takes the
  connector's values. The label names the connector (built 2026-12-26; was "Keep the connector's").
- **While the block stands:**
  - the rows of 2.1 show the record's untouched copy (S1b-C13, S1b-C19); Export job file writes from the page copies,
    which follow nothing while the block stands (S1b-C19; 2.10); Send is greyed "Keep the connector's
    setup first" (2.1; was "Update this page to the connector's setup" until closing round 4);
  - the rows of 2.1 are read-only in the member look, with **"workshop-pi holds another setup"** as their
    `aria-description` (S1b-C13; built 2026-12-26, **Proposal**: the sentence without the machine's name): an edit now
    would have to be written over a config this app has not taken, so the pick comes first.
    After the pick the screen, Export and Send agree (Export once the pages are updated, Frage vg4t B, 2.10).
- **Disconnect or restart before a pick:** the block hides, the rows show the copy again (editable, hcqq B), and
  the next connect shows the block again. Nothing is lost, because the copy was never touched.
- **Member:** never sees the block and takes the connector's config silently (S1b-C19).
- **Focus:** the block appears by a status, so the focus never moves to it. Keep is the only control (Frage 9xh5 C; there is no Use mine).
  After the press the focus goes to Test connection.
- **Announcement:** polite, once when the block appears: "workshop-pi holds another setup for Bed mill". It is
  something to act on.

### 2.4 Editing a moved machine's setup (S1b-C14)

An owner's app, connected.

- **Commit** (the field's own commit: blur for the Program fields, a pick for the Output format pick, Next of the last
  Set up step): it sends `SetMachineConfig`. Until the answer, the field keeps the typed text, is `aria-readonly` and
  `aria-busy`, and nothing else changes. This is the Settings tab's "Writing" rule, `3q0n` 1.4. The field takes the
  value on the answer.
- **`InvalidConfig`:** the field's refusal look (`--field-invalid`, `aria-invalid`, the message under the field: the
  connector's words, path first). The focus stays.
- **`ConfigChanged`** (S1b-C14): the field or step keeps the owner's typed text, because one `base` covers the whole
  config, and an unrelated footer change by another owner must not wipe several typed header lines. Every other row
  takes the current values from the answer.
  - A field shows, under it, the write alert of `ux-unify` 4.4 (`role="alert"`, 3 s): **"Changed by another owner"**.
  - A Set up step stays current, and the Settings failure line under its actions reads "Changed by another owner.
    Nothing was stored."
  - A second commit (blur again, or Next again) writes on the new `base`: a deliberate second press.
- **Undo (S1b-C27, Frage 0wpc B, answered 2026-12-23; changes accepted behaviour on his word):** a connector write is
  no History step. For a moved machine, connected, a commit of a 2.1 row adds no "Edit machine" row to History, and
  Ctrl+Z and Ctrl+Shift+Z pass over these rows to the previous or next document step. No line or notice says that a
  row was skipped (no hints); to go back, the owner types the old value and commits it.
  - **(Proposal)** An edit of a 2.1 row made while not connected writes the copy and is an "Edit machine" step, as
    today (hcqq B). Once connected, Ctrl+Z and Ctrl+Shift+Z pass over such steps too, so an undo never writes to the
    connector.
  - The page copies' own step "Update <n> pages" (2.10) stays an undo step, as built.
- **Connection lost before the answer:** the field returns to the copy's value. The alert reads **"Not saved:
  Connection lost"**.
- **A push while the owner is typing** (another client stored a change): a focused field keeps its uncommitted text.
  Every other field takes the pushed value without a notice. The focused field's commit then meets the stale `base`
  and ends in `ConfigChanged` as above. So a push never overwrites the owner's typing unseen.
- **Header and footer flags** (`3q0n` 4.3) stay the app's. A doubtful line is stored as typed (S1b-C4).

### 2.5 Not connected: offline, browser, member (Frage hcqq B)

**As today (Frage hcqq B, answered 2026-12-23).** A machine whose connector is out of reach looks and works exactly as before slice 1b: the
rows of 2.1 are editable and write the copy, the Program heading reads "Curvyo · 2", the Setup row is absent, and no
line says that the edit waits for the connector. "Moved" is never stored (S1b-C18), so there is no state to show, and
a line saying what will happen later would be a hint. The edit stays in the copy (S1b-C16). At the next connect, if
the connector's section of this mode differs, the block of 2.3 appears once; that block is where the owner sees the offline edit
again.

| Case | Rows of 2.1 | Line |
|---|---|---|
| Connector out of reach | editable, written to the copy, as today | none |
| Browser build | editable, as today (`3q0n` 4.1; Frage 0wpc B: the browser build's editing follows hcqq B); the browser build has no connection, so nothing more applies | none |
| Member | read-only, as `3q0n` 1.7 and 4.4 (S1b-C15); while the connector holds the mode's section the rows carry "This app is a member" as `aria-description` (built 2026-12-26, **Proposal**) | the member's line, as built |
| A machine without a connector (S1b-C17) | everything as accepted | none |

- **Export job file** writes from the page's copy in every row of this table (R-SYS-002). It is never greyed for being
  offline.
- **Frage 9xh5 C:** the block of 2.3 has Keep alone. The owner reads the offline values in the block, presses Keep,
  and types again what should reach the connector (the consequence he accepted with hcqq B).

Not chosen: read-only rows while the connector is out of reach (hcqq A).

### 2.6 Dialect key, versions, newer formats (S1b-C23, S1b-C24)

- **Output format pick of a moved machine:**
  - Every row stays pickable; the connector's refusal shows under the pick in 2.4's look, e.g. "spindle.dialect:
    mill-linuxcnc is not for a GRBL controller" **(Proposal; marked rows are a later polish)**.
  - When both causes of Send apply, the S-maximum cause ("The controller reports no S maximum") shows before the
    key cause; the order of all causes is the one of 2.1.
  - A pick sends `SetMachineConfig` (2.4).
  - A new config started from a machine-database entry starts from the controller kind's default dialect key; the
    vendored database holds no dialect key today (S1b-C24).
- **The app's crate does not know the key:**
  - Export job file is greyed "This machine needs a newer Curvyo".
  - The Output check line reads the same, with `TriangleAlert`.
  - Send stays enabled, because the connector translates.
- **The connector does not know the key:** Send is greyed "This machine needs a newer connector".
- **A downgraded connector holds a newer config (S1b-C6):** Send stays enabled and the connector's "Not received: ..."
  answers it. The Setup row value is unchanged.
- **The config is newer than the app:**
  - the rows of 2.1 are read-only in the member look of `3q0n` 1.7 and 4.4 (plain text, no frame, not a Tab stop; the Output
    format pick shows its plain line);
  - a state line under the Setup row (12 px, `--panel-muted-fg`, not live) reads `Info` 12 px + **"Needs a newer Curvyo
    to edit"**, 12 px `--panel-muted-fg`, not live. It names a state (the `cac8` 11 precedent), not a tip; the body
    rows carry it as `aria-description`;
  - Export job file is greyed "This machine needs a newer Curvyo".

### 2.7 Two clients on one config (S1b-C12)

- No visible event. A push replaces the copy, and the fields show the new values without a notice, a dot or a sound.
- Each app's own "Differs from machine" block (`cac8`) is not involved: it compares the profile with the controller,
  not with the connector's config. It shows a Max power that differs from `$30`, which is also where Export and Send
  differ for a laser (Frage 7c26 A, S1b-C21; 2.1).
- **Try it** (two Curvyo installs):
  1. Pair Laptop and a second install with workshop-pi as owners.
  2. Edit a header line in one install.
  3. The Program field in the other install shows the new line. Its next job carries it.

### 2.8 Not built (S1b-C8; Frage 9xh5 C, 2026-12-24)

There is no `curvyoctl machine-config`. The number stays so references resolve.

### 2.9 What slice 1b shows in a job

Nothing new (S1b-C29). Curvyo sends canonical text, and the bytes reaching the controller are today's (S1b-C20).
A held job keeps the translation made when it was assembled, and its row shows nothing new after a later config
change. The counts line, "Interrupted at line <n>" and "Running 120 / 412" count the **lines the connector streams**,
never canonical blocks.

### 2.10 Page copies of a moved machine (Frage vg4t B)

A page's machine is its own copy (ADR 0098 R1), and Export writes from it. "The config was taken" below means any
change of the record's copy from the connector: a push (another client's write or this owner's own), and Keep in 2.3.
The keys are the rows of 2.1 only; Max power is not one of them (2.1). Not connected, R3 and R4 act as today.

**The pages keep their copy (Frage vg4t B, answered 2026-12-23; his answer Frage 434 C stands).**
- After the config was taken, the machine's unfolded body in the Machines tab shows R4's inline confirm, in its built
  words (2026-12-26): **"2 pages use Bed mill. Update them too?"** ("1 page uses Bed mill. Update it too?") with
  **Keep pages** and **Update pages**. For a push it stands there the same way **(Proposal)**. It counts the pages of
  the open project whose copy equalled the record before; it ends as R4's offer ends (the next edit, a tab or page
  switch, an undo). Keep pages is R4's and is not 2.3's "Keep workshop-pi's setup".
- Update is its own undo step "Update <n> pages", as built.
- A page not updated shows **"Differs from profile"** with Reset from profile (R3), and Export writes its old lines;
  Send is greyed "Update this page to the connector's setup" (2.1, built 2026-12-26; was "Send uses the connector's
  config"). That row and Send's cause are what the operator sees of the difference; no other line says it.
- The focus never moves to the offer, and it is not announced beyond what R4 does today.

Not chosen: pages that follow the connector by themselves (vg4t A, `adrs.md` C22 option A, not built).

## 3. Accessibility and announcements, both slices

- **New live announcements:**
  - "Paused at line n: Waiting for the tool change at the controller" (polite, once, in `ControlsBody`'s region);
  - "workshop-pi holds another setup for Bed mill" (polite, once).
- **Never announced:** Move done, a pushed change, a commit done, a skipped undo.
- **Failure lines are `role="alert"`:** "Not moved: ...", "Not saved: ...", "Changed by another owner", "Not started:
  LinuxCNC is off", "Not started: No control of LinuxCNC", "No control of LinuxCNC" (a refused Pause or Resume,
  once), "Not received: <the connector's words>".
- **Greyed controls:** `aria-disabled`, 40 %, they keep their Tab stop, two-line tooltip, sr-only description. Plain
  read-only text is no Tab stop. The scroll regions still scroll by keyboard (`3q0n` 1.8).
- **No new shortcut.** Enter and Space press, Ctrl+Z passes over a moved machine's connector
  rows (2.4).

## 4. The customer's answers and the texts they select

Every Frage is answered (9xh5 C on 2026-12-24). Settled on 2026-12-23: the `M6`
wait is read from HAL with `halcmd getp` on the host, never inferred from the job text (the lead's decision, Proposal;
S1-C31, `adrs.md` C14; the words of 1.4 stay); Frage 0faj is moot, because step 0 found the file run; the words for a
`NAK` while the machine is on are "No control of LinuxCNC" (1.3, S1-C42, Proposal). The earlier ones are settled: a held
job shows nothing new (x7wr decision 5, `adrs.md` C16, S1b-C29); "LinuxCNC is off" is the text everywhere (C18, 3vpj
decision 9, S1-C42); "Curvyo adapter" is rgmg's name for the connector on that host (C18); format 1 has no merge per
field (C16); the 2.1 rows are read-only while the block of 2.3 stands (S1b-C13); S1b-C14 lists the probe fields and
the air choice; Frage 9xh5 C carries its consequence (types again after Keep, 2.5).

**Answers of 2026-12-23** (in chat):

| Frage or Decision | Answer | Texts in these notes |
|---|---|---|
| fssz | C: no `curvyoctl send` | 1.8 is a stub; no press-table row, no `curvyoctl` counts example; hand-written files go with Send job... (1.4) |
| 9xh5 | C (2026-12-24): Move and Keep only | 2.3 has Keep alone; 2.8 is a stub; no `curvyoctl machine-config`; 2.5 states the retype consequence |
| hcqq | B: offline editing as today | 2.5 "as today", no line; the offline edit shows once in the block of 2.3 |
| 0wpc | B (changes accepted behaviour on his word) | 2.4: a connector write is no History step, Ctrl+Z passes over these rows; 1.4: Send job... sends an E1 file as a canonical job, the counts line reads as for any job; the browser build follows hcqq B (2.5) |
| 7c26 | A: the controller's `$30` scales `S` | 2.1: Max power stays the profile's row; Send follows `$30`, Export the page; `cac8` shows the difference (2.7); "The controller reports no S maximum" (2.1) |
| vg4t | B: pages keep their copy (Frage 434 C stands) | 2.10: "Update <n> pages" or "Keep" after the config was taken; "Differs from profile" until then |
| 0faj | "LinuxCNC is mandatory. But the connector must be able to do it." | 1.1: slice 1 never ships without LinuxCNC jobs; step 0 found the file run, so it does not wait and 0faj is moot |
| 2xpa | B: Reset keeps the config | 2.2: the Setup row is unchanged after a Reset |
| js0z | A: MIT OR Apache-2.0 with history | nothing visible |
| Decision 8g5t | | 1.5; greyed only if the Simulator run of S1-C34 fails |
| Decision z3bf | | "LinuxCNC takes spindle jobs only for now" in 1.3, 1.6 |

## 5. Design-system rows (land with the build)

Slice 1's rows were written into `docs/design-system.md` on 2026-12-25 (rows "Send to machine button (`0125`)",
"Job list (`0132`)", "LinuxCNC controls (`bkdk` slice 1)", "Output format pick", "CNC machine controls"); they describe
the target of these notes, so a row and the build differ until the review's changes are built. Slice 1b's rows were
written on 2026-12-26 as built: the new rows "Connector setup row (`bkdk` slice 1b)" (the Setup row, Move, its failure
line, the setup block with Keep, the live region) and "Rows the connector holds (`bkdk` slice 1b)" (heading, locked
rows, the refusal look, undo, the page offer, Send job...), and additions to "Send to machine button (`0125`)",
"Output format pick", "Command-line output (`curvyoctl`, `0128`)", "Machines tab (machine families, 2026-11-28)" (the
page offer) and the keyboard row "Undo". The Setup row stands after the Connector group, not in its trust block, and the
setup block is not an "Inline confirm" (no frame, no Cancel), so those two rows are unchanged; "Machine differences
(`cac8`)" is unchanged too. The list below is what was asked:

- **"Output format pick":** the LinuxCNC row unlocks the Connection group. Rows a moved machine's connector does not
  take stay pickable; the connector's refusal shows under the pick.
- **"Send to machine button (`0125`)":** the causes "This connector drives a LinuxCNC machine", "LinuxCNC takes
  spindle jobs only for now", "Jobs need the Curvyo adapter on the LinuxCNC host", "This machine needs a newer
  connector", "The controller reports no S maximum", "Reading the connector's setup", "Saving the connector's setup",
  "Keep the connector's setup first", "Update this page to the connector's setup" (the architect's question on a differing copy, default A).
- **"Machine controls (Operations tab) (`0118`)"** and **"CNC machine controls":** LinuxCNC enables Start, Resume,
  Pause, Stop and Send job... (an E1 file goes as a canonical job, its refusals in the "Not received: " line, 1.4);
  Start's causes "Controller state: Machine off" and "... E-stop"; Home, Jog and Frame are
  greyed "Not for LinuxCNC yet"; the `M6` wait line.
- **"Job list (`0132`)":** Continue job's cause "Not for LinuxCNC yet" as cause 2b (only if S1-C34's Simulator run fails).
- **"Connector group (`0064`)":** the trust block's last row **Setup** with Move, its failure line and the block of 2.3.
- **"Command-line output (`curvyoctl`, `0128`)":** no `machine-config` (Frage 9xh5 C, 2.8); no `send` (Frage fssz
  C).
- **"Machine differences (`cac8`)":** its row look is reused by 2.3. The block itself is unchanged.
- **The R4 offer "Update <n> pages" (ADR 0098):** it also follows a taken config (Frage vg4t B, 2.10).
- **History / undo:** a moved machine's connector rows are no History step; Ctrl+Z passes over them (Frage 0wpc B,
  2.4).
- **"Inline confirm":** a used-by entry for the setup choice (2.3), non-destructive form; no armed button (no Use mine).

## 6. Tester checklist

- **Slice 1, in the browser pane, LinuxCNC simulator:**
  1. Add a CNC machine and pick Output LinuxCNC: the Connection group and the body line "Tool change · Controller does
     this" appear.
  2. Pair: Send shows.
  3. A two-part page: Send, Send. Running, then Done.
  4. A tool-change page, with the simulator's tool-change loop broken first (S1-C31's precondition): the line "Paused
     at line n: Waiting for the tool change at the controller" shows; `halcmd setp iocontrol.0.tool-changed 1`
     answers the change and the job runs on.
  5. Stop: the interrupted row shows, and Continue job is enabled or greyed per 1.5.
  6. Home, Jog and Frame are greyed with "Not for LinuxCNC yet".
  7. A laser page on this connector: Send is greyed "LinuxCNC takes spindle jobs only for now".
  8. Machine off at the simulator: Start is greyed "Controller state: Machine off"; Send holds the job.
  9. The Machine pane of this machine shows Settings only; the toolbar's Jog and, in an E-stop alarm, Unlock are greyed
     "Not for LinuxCNC yet".
  10. A GRBL page on this connector: Send is greyed "This connector drives a LinuxCNC machine"; a LinuxCNC page on the
      virtual GRBL: "This connector drives a GRBL machine"; every GRBL-family page on the virtual GRBL: Send enabled.
  11. Send job... with a laser file: "Not received: LinuxCNC takes spindle jobs only for now", no code name.
  12. Another `linuxcncrsh` session takes control during a run, then Pause: "No control of LinuxCNC", announced once.
  13. A tool-change page stopped inside the change: Continue job leads to a run (1.5), never to a step no press leaves.
- **Slice 1b:**
  0. Send job... with the hand-written `hello_mill.ngc` (E1 line), on the simulator and on the virtual GRBL: it is
     held as a canonical job, the counts line reads as for any job, Start runs it. Send job... with a file holding
     `G20` after the E1 line: "Not received: Line <n>: G20 is not taken in a canonical job".
  1. Move: one press, the row reads "On workshop-pi", focus on Test connection.
  2. A second install with other header lines connects: the block of 2.3 shows, the rows show this install's copy
     read-only, and Send is greyed "Update this page to the connector's setup". Keep: one press; there is no Use mine.
  3. Edit in one app: the other app shows the value without a notice.
  4. Commit with a stale `base`: "Changed by another owner", the typed text stays.
  5. Edit a header line of a moved machine, then Ctrl+Z: the line stays on workshop-pi and in the other app, History
     has no "Edit machine" row for it, and Ctrl+Z undoes the document step before it.
  6. Stop the connector: the rows stay editable, the heading reads "Curvyo · 2", the Setup row is absent, Export job
     file writes. Edit a header line, start the connector: the block of 2.3 shows that line.
  7. A member: no Move, no block, every row read-only.
  8. With a page of the moved machine open: edit a header line in the other app. The page shows
     "Differs from profile", Export writes the old line and Send is greyed "Update this page to the connector's
     setup"; the machine's body offers "1 page uses Bed mill. Update it too?", and after Update pages, Export writes the
     new line and Send is enabled.

## 7. Slice 2: Outputs (S2-C1 to S2-C17)

ux-engineer, 2026-12-27, before the build. Checked against the spec's section "Slice 2: Outputs", `3q0n` ux-notes 0.4,
1.2 to 1.8, 4.1, 7.7, 7.8 (the Settings tab, the Program group, the inline add line, the inline delete), `qg91` ux-notes
14.2 to 14.6 (the Air pump block, the Hook line, the add-on lines, the hook pause) and sections 1.3, 2.1, 2.4 here.
Frage 4bxh (meaning of the hand switch) and Frage 0rf4 (an operation that switches an output) are the spec's; these
notes build their defaults (4bxh A: hook outputs only, never while a job runs or is held; 0rf4 A: no operation field).
No new colour token, no new component kind. Examples: output 1 **Air pump** on the hook `air`, output 2 **Relay** on the
hook `relay`, output 3 **Light** on grblHAL pin 3.

### 7.1 What changes, in one look

| Where | Change |
|---|---|
| Machine pane, Settings tab | a new group **Outputs** after Program (7.2 to 7.6) |
| Machines tab, laser body, Air pump block | nothing visible; on a moved machine its Drive pick writes the air as an output (7.7) |
| Connection group, add-on lines | the kind `switch` reads "Switch, on/off" (7.8) |
| Send to machine, Export job file, Send job... | new causes and refusal words (7.9) |
| Job list, Continue bar | one new cause for a pin's state (7.9) |
| A job with an air flow | nothing visible: the same bytes reach the controller (S2-C8, S2-C17) |

### 7.2 Where the group lives (Proposal)

- **The Settings tab**, as its own group directly after **Program** and before "Other $ settings" (`3q0n` 1.3 order). Not
  the Jog tab: a member has no Jog tab (`3q0n` 0.4) and S2-C14 shows him the rows read-only. Like Program, the group
  is not the controller's `$` table: no changed dot, no revert slot, not counted in Write, not in Load or Save, never
  locked, and shown in every read state of the tab (also "Not read yet.").
- **Heading:** `h3` **Outputs**, 6 px, the count in 11 px `--panel-muted-fg` **"workshop-pi · 3"** (the connector's
  name, as the moved Program heading of 2.1, then the number of rows); at the right the secondary bar button **Add
  output** (`Plus` 16 px + "Add output", name "Add output to Ortur LM3"), owner only.
- **One write per commit:** every add, edit and delete is one `SetMachineConfig` on the current `base`, no History step
  (0wpc B); the commit, refusal, `ConfigChanged` and lost-connection rules are 2.4's, unchanged.

**States of the group** (first row that applies):

| State | Group | Add output | Hand controls |
|---|---|---|---|
| Connector out of reach, browser build, never paired | absent (as the Setup row, 2.2: "moved" is never stored, so nothing true can be shown) | | |
| Connected, the connector holds no config for this machine's mode (not moved) | heading, no rows | greyed **"The setup is in this Curvyo"** (the Setup row's value; Move is the step) | |
| Connected to LinuxCNC | heading and rows | greyed **"LinuxCNC takes no outputs yet"** (S2-C7) | greyed, same words |
| The connector reads config format 1 only (S2-C1) | heading, no rows | greyed **"This machine needs a newer connector"** (S2-C1's words) | |
| The connector predates `SetOutput` but reads format 2 (S2-C13) | rows | enabled | greyed **"Update the connector for outputs"** |
| Moved, no `outputs` | heading alone, no empty text (the `qg91` 14.1 rule) | enabled | |
| Moved, rows | 7.3 | greyed **"16 outputs at most"** at 16 rows, **"Adding an output"** while the add line is open | 7.4 |
| Member | rows read-only (7.6) | not in the tree (rights are drawn) | not in the tree |

Two words for "the connector is too old", each the spec's: "This machine needs a newer connector" where the config
cannot be written (S2-C1, as Send's cause of S1b-C36), "Update the connector for outputs" where the message is unknown
(S2-C13, the `qg91` "Update the connector for add-ons" pattern).

### 7.3 Rows

A list (`ul`, `aria-labelledby` the heading), one `li` per output, ordered by output number. Row 40 px (the Device row
of `3q0n` 9.2), left to right: the 12 px gutter (empty: the group has no changed dot), a two-line block, flex, the hand
control (7.4), 4 px, **Edit** and **Delete** as two 24 px action cells, 4 px apart, in fixed columns so they align
from row to row (the right edge as the Settings rows', 28 px from the body's edge).

- **Line 1:** the name 14 px `--toolbar-icon` ("Relay"; **"Output 2"** when it has none, **Proposal**), 6 px, the number
  11 px `--panel-muted-fg` ("2"), as the `$n` of a Settings row.
- **Line 2,** 12 px `--panel-muted-fg`, one readout, `·` separated: the target, the timing class, for a hook the safe
  value:
  - "Hook relay · Between moves · Safe off" (digital), "Hook air · Between moves · Safe 0 %" (analog);
  - "Pin 3 · With the motion" (a pin has no safe value, S2-C2).
  The timing class is derived from the target and never edited (S2-C1 decision); these are its only two words.
- **Under 440 px** of pane width the line 2 ellipsises at its end; the full text is the row's description.
- **Edit:** `Pencil` 16 px, `iconButtonClass("plain", 24)`, name and tooltip "Edit Relay"; opens the edit line (7.5).
- **Delete:** the inline delete confirm (`useDeleteArm`, `3q0n` 7.8): names "Delete Relay" and "Press again to delete
  Relay."; the second press sends the write. The air pump's row has no Delete cell, its cell stays empty (7.7).
- **A failed write** of a delete: the group's own failure line (design-system.md, Outputs group) reads "Not deleted: <the connector's words>"
  and the row stays.

### 7.4 The hand switch (S2-C12, Frage 4bxh A)

A hook row's value control. A pin row has none, the slot stays empty (out of scope: a pin by hand, S2-C12; the line
"With the motion" is the readout, no cause is drawn because nothing will make it act) **(Proposal)**. **Slice 2b
amends this paragraph and item 4 below (Frage 4bxh B + C):** a pin row has the control too, and a held job no longer
greys it (11.5).

**Which control (Proposal):**
- **On/Off,** for a digital entry, and for an analog entry on a `switch` add-on (it treats any level above 0 as 100):
  a two-cell strip in the Settings mask look (`3q0n` 1.3, `SEGMENT_STRIP` cells, 32 px each, 64 px in all, the width of
  the Settings switch), cells **Off** and **On**, each `aria-pressed`, in a `role="group"` named "Relay". A press on
  **Off** sends `SetOutput { output: 2, value: 0 }`, on **On** `value: 100`. Not the Settings 64 x 28 toggle: that one
  stages a changed row for Write, this one acts at once, and its value can be unknown (below), which a single toggle
  cannot show.
- **Level,** for an analog entry on an `air-pump` add-on that takes a flow (the air pump): an `EntryField` 88 px,
  right-aligned, unit "%", whole 0 to 100, named "Air pump level, percent". Enter or Tab commits and sends
  `SetOutput` with the typed value; Escape reverts (the `EntryField` rule); a value outside is refused in the field
  with "0 to 100".

**What it shows:** the `value` of the connector's last `Addons` push, never the press (not optimistic):
- known: the cell of that value is pressed ("On" for 100, "Off" for 0); the level field shows the number;
- unknown (`value` left out, e.g. after the connector's start): no cell pressed, the field empty; the group's or
  field's `aria-description` is **"Unknown"** (a state word, not a hint);
- a push from another app, a job end setting the safe value (S2-C10), a hand switch elsewhere: the control takes the
  new value silently. This needs the connector to push `Addons` after it sets a safe value (job end, abort, alarm, link
  loss), also where a 0 needs only `end` (S2-C10); without that push the relay would still read "On" after a stop.

**A press:** the pressed cell (or the field) is busy (`LoaderCircle` in the cell, `aria-busy`) until the push arrives;
then the pushed value shows. A press on the cell that is already pressed sends again (permit over refuse; it retries
a hook whose state the maker doubts). Nothing shows after a success.

**Failure** (the hook answers its cause, S2-C12): one `AlertLine` under the row (12 px `--destructive`, `CircleAlert`
14 px, `role="alert"`): **"Not switched: exit 1"**, "Not switched: timed out", "Not switched: Connection lost". The
value stays as it was. The line stays until the next press on this row or the next push that changes its value.

**Greyed** in place (`aria-disabled`, 40 %, Tab stop kept, two-line tooltip, sr-only description), first cause that
applies:
1. "LinuxCNC takes no outputs yet" (7.2);
2. "Update the connector for outputs" (S2-C13);
3. the add-on is not usable: **"Add-on relay is not available (Hook missing)"**, with the cause the `Addons` entry
   gives ("Not owned by root", "Timed out", or as sent); the add-on not announced at all: **"workshop-pi has no add-on
   relay"** (S2-C2: the config keeps it, the add-on may be installed later);
4. a job runs or is paused: **"A job is running"** (S2-C14's words); a job is held (Ready, not started): **"A job is
   ready to start"** (**Proposal**: the connector answers `Busy` for both, Frage 4bxh A, but "running" would be wrong for a
   held job). From slice 2b item 4 is 11.5's state causes: a paused job and a job Ready to start no longer grey the
   control, and "A job is ready to start" is gone.

### 7.5 Add and edit (S2-C1, S2-C2)

**Add output** and **Edit** open one inline line in place (pushes the rows below; nothing else opens, and only on a
press; the Add point rule of `3q0n` 7.7): at the end of the list for Add, in place of the row for Edit. It is the inline
form frame (1 px `--toolbar-icon` at 25 %, `rounded-[5px]`, 8 px padding), a `role="group"` named "Add output" or "Edit
Relay", lines of `PANEL_ROW` with a 96 px label (the Mapping rows of `3q0n` 9.6), 4 px apart:

| Label | Control | Default on Add |
|---|---|---|
| Name | text `EntryField`, 160 px, 1 to 24 printable ASCII characters, may stay empty | empty |
| Number | `EntryField` 88 px, whole 1 to 999 | the lowest unused number from 1 |
| Kind | `ToggleGroup` **Digital** \| **Analog** | Digital |
| Target | `ToggleGroup` **Hook** \| **Pin** | Hook |
| Hook (Target Hook) | the `qg91` 14.2 Hook line: a Choice strip, one cell per add-on the connector announced, the cell text the id; the stored id not announced kept as an extra pressed last cell; a cell whose add-on another row drives is **not shown** (as built, `docs/design-system.md` Outputs row; nothing is greyed, so no "Drives Air pump") | the first announced add-on no row drives |
| Pin (Target Pin) | `EntryField` 88 px, whole 0 to 15, named "Pin number" | 0 |
| Safe (Target Hook) | digital: `ToggleGroup` **Off** \| **On**; analog: `EntryField` 88 px, "%", whole 0 to 100 | Off, 0 % |
| Timing | plain line, the class the target gives: "Between moves" or "With the motion" (a readout, follows Target at once) | |

then a 24 px `Check` named "Add output" or "Save Relay" and a 24 px `X` "Cancel" (the axis line's pair, `3q0n` 7.6).

- **Hook strip with nothing to pick** (no add-on announced, or every one driven by another row): the 20 px plain line
  "Hook" muted, at the right **"None free on workshop-pi"** muted; the tick is greyed **"Needs a hook"**.
- **Pin on a controller without the words** (the connector's keys known and none of them grblHAL's): the **Pin** cell
  is greyed **"This controller has no M62 to M68"** (**Proposal**: the config would take it, S2-C2, but every job would
  refuse it, S2-C4; a stored pin row keeps its pressed cell and reads as stored).
- **Keys:** Enter in any field, or the tick, writes; Escape in a field reverts that field (the `EntryField` rule), a
  second Escape, or the cross, closes the line without writing (`3q0n` 0.6's order: the open line before the pane).
- **Writing:** the fields are `aria-readonly`, the tick busy (`LoaderCircle`, `aria-busy`), as 2.4. On the answer the
  line closes and the row shows the stored values. No notice.
- **`InvalidConfig`:** the field the path names takes the refusal look (`--field-invalid`, `aria-invalid`, the
  connector's words under it, path first, 2.4) and the focus goes to it; the line stays open with the typed values:
  - "outputs[1].output: 3 is also outputs[0]" (Number);
  - "outputs[2].target.hook: air is already driven by outputs[0]" (Hook; the greyed cell normally prevents it);
  - "outputs[2].target.pin: 16 is above 15" (Pin), "outputs[2].safe: 120 is above 100" (Safe);
  - "outputs[2].name: ..." for a character outside printable ASCII (Name);
  - any other path (more than 16 entries, an id outside `[a-z0-9-]{1,32}` from a hand-written config): the line's own
    failure line under the tick, the words as sent.
- **`ConfigChanged`:** the line stays open with the typed values, its failure line reads "Changed by another owner.
  Nothing was stored." (2.4), the rows behind it take the new values; a second tick writes on the new `base`.
- **Connection lost** before the answer: the group leaves (7.2), the line is dropped, and the failure line in the group's place (end of the Settings tab) reads
  **"<verb>: Connection lost"** ("Not saved" or "Not deleted", 2.4's words).
- **The air pump's row** opens an edit line with **Name** and **Safe** only; Number, Kind, Target and Hook or Pin show
  as plain lines (label and value, not Tab stops): they are the Drive pick's (7.7).

### 7.6 Member

Every row as 7.3 without Edit and Delete; a hook row's value as plain text at the control's place, right-aligned:
"On", "Off", "40 %", or "Unknown" in `--panel-muted-fg`. Plain text is no Tab stop. The Settings member line (`3q0n`
1.7) is the only line. From slice 2b a pin row's value reads the same way (11.5).

### 7.7 The air pump through outputs (S2-C8, S2-C14, S2-C15)

- **The Air pump block** of the Machines tab (`qg91` 14.2) keeps every control, word and step: Drive (Controller
  (analog) \| Connector hook), Default flow, Output or Hook, Delete air pump.
- **On a moved machine** a commit there (Drive, Output, Hook, Default flow, or the block's add) writes the air as an
  output: one `SetMachineConfig` with `air: output { n }` and the entry (S2-C15). The entry's name is **"Air pump"**
  (**Proposal**), its number the grblHAL output for a pin, else the lowest unused number from 1, kept once written. The
  Outputs group then shows its row. **Delete air pump** removes the entry with the air choice in the same write.
- **In the Outputs group** the air pump's row is the Drive pick's: no Delete cell (the config refuses an air choice no
  entry holds, S2-C2), and its edit line changes Name and Safe only (7.5). Its hand control is the level field (hook)
  or none (pin).
- **A connector that reads format 1 only** (Proposal, for the architect to confirm in `adrs.md`): the block's commit
  keeps writing the format-1 air choice, which carries the same bytes (S2-C8), so an older connector keeps working; the
  Outputs group reads as 7.2's row.
- **A machine not moved:** the block works as today (`qg91`, qg91 criterion 42 kept, S2-C6).

### 7.8 Add-ons in the Connection group (`qg91` 14.5)

- A usable add-on of kind `switch` reads muted **"Switch, on/off"** at the right (beside "Air pump, flow" and "Air pump,
  on/off"). Everything else in the list is as built: read-only, no Tab stop, no `value` shown here (the Outputs group
  shows it).
- A failed `end` of a switch add-on at job end shows the standing warn line **"relay hook failed at job end"** (the
  `qg91` 14.5 look, the id as the list shows it, no clause after it). A failed `set <safe>` after it is a connector log
  line only, nothing in the app (S2-C10).

### 7.9 Jobs: causes and refusal words (S2-C3 to S2-C9, S2-C11)

**Send to machine,** a moved machine whose job writes the air through an output, greyed in place (tooltip line 2,
sr-only description); in 2.1's one order these go after the key causes and before the copy's causes:
- **"Output 1: add-on air is not available (Hook missing)"** (S2-C6; the cause as the `Addons` entry gives it, or
  "workshop-pi has no add-on air");
- **"Output 1 is a pin and this controller has no M67"** (S2-C4);
- **"This machine needs a newer connector"** (S2-C1, a format-1 connector; S1b-C36's words).

For a moved machine these replace the two `qg91` 14.4 check lines ("Analog air flow needs grblHAL: no flow written.",
"Air pump hook is not available on the connector: no air flow set."), which no longer hold: nothing is dropped any
more (S2-C6). A machine not moved keeps both lines.

**Export job file** (S2-C9): never greyed for a missing connector (R-SYS-002). The Output checks gain one warn line per
hook output the job uses (ink, `TriangleAlert`, no button, the `qg91` 14.4 look): **"Output 1 runs on a connector hook:
a controller that is not a Curvyo connector ignores it"** (S2-C9's words; the check line wraps, the one text of this
slice over 70 characters). A pin-mapped output on a
dialect without the word, and a hook change where the machine cannot stop (S2-C7), grey Export job file with the
refusal's words, and the Output check line reads the same with `TriangleAlert` (the 2.6 pattern). Curvyo's own jobs
put the air only where the laser is off, so S2-C7 meets a Curvyo job only through such a config.

**Send job...** (hand-written files): the connector's refusal in the job block's failure line, as 1.3 ("Not received: "
and the words unchanged), nothing held, nothing sent:
- "Not received: Line 12: output 7 is not mapped on this machine" (S2-C5);
- "Not received: Line 12: output 2 is a pin and this controller has no M64" (S2-C4);
- "Not received: Line 12: output 2: add-on relay is not available (Hook missing)" (S2-C6);
- "Not received: Line 12: output 2 is on a hook and the machine cannot stop here" (S2-C7);
- "Not received: Line 12: Q 130 is outside 0 to 100" (S2-C3);
- "Not received: Line 12: LinuxCNC takes no outputs yet" (S2-C7).

**A running job** shows nothing new: a hook call between moves is a dwell the counts already hold (2.9). A hook that
fails inside a job pauses it with `qg91` 14.6's line, the add-on's id in place of "Air pump" for a switch ("Paused:
relay hook failed (exit 1)") and its **Resume without the add-on** (name "Resume without relay").

**Continue job and Restart from line** (S2-C11): the hook values are set before the entry, nothing to see. A restart
point after a pin-mapped change other than the air pump's `M67` is a cause from the job text (`x0k2` section 9, cause
3): **"Output 3: a pin's state cannot be rebuilt"**, on Continue job and on the Continue bar's Start for the picked
line; Earlier stays, so the operator picks a line before the change.

### 7.10 Keyboard, focus and screen reader

- **Tab order in the group:** Add output, then per row the hand control (On/Off: each cell its own Tab stop, Enter and
  Space press, as the mask cells, `3q0n` 1.8; the level field), Edit; Delete is no Tab stop: the Delete key on Edit arms the row's trash, Enter on Edit then confirms, as the Tools
  rows (`docs/design-system.md`, "Inline delete confirm"; **Proposal**, customer may veto). Read-only text and line 2 are no Tab stops.
- **Open line:** the focus goes to **Name** (Add and Edit); Tab runs Name, Number, Kind, Target, Hook or Pin, Safe, tick,
  cross; a `ToggleGroup` is one Tab stop with Left and Right. After a write or Cancel the focus goes to the row's Edit
  (after Add: the new row's Edit; after a cancelled Add: Add output).
- **After a delete** the focus goes to the next row's Edit, else the previous one's, else Add output (the polite status says "Press again to delete <name>." when armed).
- **A cause appearing or clearing**, a push, the group leaving: the focus never moves, except that a focus inside a
  group that leaves goes to the Settings tab's body (its scroll region).
- **Names:** the row `li` is named by line 1 and described by line 2 ("Relay, 2", "Hook relay, Between moves, Safe
  off"); the On/Off group "Relay" with cells "Off" and "On" (`aria-pressed`), so a reader hears "Relay, On, pressed";
  the level field "Air pump level, percent"; Edit "Edit Relay"; Delete "Delete Relay".
- **Announced:** only the failure lines (`role="alert"`): "Not switched: ...", "Not saved: ...", "Not deleted: ...",
  the field refusals (`aria-invalid` with the words as description). **Never announced:** a switch done, a write done,
  a push, the safe value after a job.
- **No new shortcut.**

### 7.11 Texts of slice 2 (each at most 70 characters)

| Text | Where |
|---|---|
| "Outputs"; "workshop-pi · 3"; "Add output", "Add output to <machine>" | group heading, count, add button |
| "Output 2"; "Hook relay · Between moves · Safe off"; "Pin 3 · With the motion"; "Safe 0 %" | row lines |
| "Off", "On", "Unknown"; "Air pump level, percent" | hand control, its state word, level field name |
| "Not switched: <cause>"; "Not saved: <cause>"; "Not deleted: <cause>" | failure lines |
| "The setup is in this Curvyo", "LinuxCNC takes no outputs yet", "This machine needs a newer connector", "16 outputs at most", "Adding an output" | Add output's causes |
| "Update the connector for outputs", "Add-on relay is not available (<cause>)", "workshop-pi has no add-on relay", "A job is running", "A job is ready to start" (removed by slice 2b, 11.5) | hand control's causes |
| "Name", "Number", "Kind", "Digital", "Analog", "Target", "Hook", "Pin", "Safe", "Timing", "Between moves", "With the motion" | add and edit line |
| "Add output", "Save Relay", "Cancel"; "Needs a hook"; "None free on workshop-pi"; "This controller has no M62 to M68" | its actions, causes and lines |
| "Edit Relay"; "Delete Relay", "Press again to delete Relay." | row actions |
| "Air pump" | the air entry's name |
| "Switch, on/off"; "relay hook failed at job end" | Connection group |
| "Output 1: add-on air is not available (<cause>)", "Output 1 is a pin and this controller has no M67" | Send's causes |
| "Output 1 runs on a connector hook: a controller that is not a Curvyo connector ignores it" (wraps) | Output check (warn) |
| "Output 3: a pin's state cannot be rebuilt" | Continue job, Continue bar Start |

### 7.12 Design-system rows (land with the build)

- **New row "Outputs group (`bkdk` slice 2)"** in the Machine pane's Settings tab: place, heading and count, the states
  of 7.2, the row of 7.3, the hand switch of 7.4 (the mask-cell On/Off strip that acts at once; the level field), the
  inline line of 7.5, the member look of 7.6, the keys and names of 7.10.
- **"Machine add-ons (`qg91` slice 4)":** on a moved machine the block writes the air as an output named "Air pump"; the
  two check lines hold only for a machine not moved; the kind text "Switch, on/off"; the switch add-on's end-failure
  line and pause line.
- **"Send to machine button (`0125`)":** the causes of 7.9 in 2.1's order.
- **"Rows the connector holds (`bkdk` slice 1b)":** the Outputs group is the connector's, 2.4's commit rules.
- **"Job list (`0132`)":** the cause "Output k: a pin's state cannot be rebuilt" (cause 3, from the job text).

### 7.13 Tester checklist (slice 2, virtual GRBL laser, no hardware; S2-C16)

Setup from the guide's section "Hooks without hardware": the connector with `--hooks-dir` on the fixture hooks `air`
(flow) and `relay` (switch), a moved laser machine, the fixture's file open.
1. Connection group: "air · Air pump, flow" and "relay · Switch, on/off".
2. Set the Air pump's Drive to Connector hook, Hook `air`. Machine pane, Settings: **Outputs** after Program, one row,
   line 1 "Air pump 1", line 2 "Hook air · Between moves · Safe 0 %", a level field and no Delete cell.
3. Add output: Name "Relay", Target Hook, Hook `relay`, Safe Off, tick. A second row, line 1 "Relay 2", line 2 "Hook
   relay · Between moves · Safe off"; no notice; the History has no new step.
4. Relay **On**: the cell is busy, then pressed; the fixture's file shows `start` then `set 100`. **Off**: `set 0`.
5. A laser job with an air flow, Send and start: the fixture's file shows `set <flow>` before each operation, then
   `end done`; while it runs, the relay's cells are greyed "A job is running"; the virtual GRBL's log shows `G4 P0` and
   no marker, no `M64`, no `M67`.
6. Send job... with the guide's two-line file (`M64 P2`, a rapid, `M65 P2`): `set 100` and `set 0` of the relay at
   those places. Relay On by hand, then a job stopped in the middle: the relay reads **Off** (its safe value) without a
   notice.
7. Rename the `relay` hook's file and restart the connector: the relay's cells are greyed "Add-on relay is not available (Hook
   missing)"; Send job... of the two-line file: "Not received: Line 1: output 2: add-on relay is not available (Hook
   missing)".
8. Add output with Number 2 typed: the connector's words ("outputs[2].output: 2 is also outputs[1]") under Number,
   the line stays open with the typed values.
9. A member app: the rows read-only, values as text, no Add output, no Edit, no Delete.
10. Keyboard only: Add output, Name, ..., Enter writes; Delete twice on a row removes it and the focus goes to the next
    row's Edit.

## 8. Slice 3: Smoothie and Duet jobs (S3j-C1 to S3j-C16)

ux-engineer, 2026-12-27, before the build. Checked against the spec's section "Slice 3: Smoothie and Duet jobs", sections
1.2 to 1.7 and 7.2, 7.9 here, `3q0n` ux-notes 19 (the Settings tab on a file source), `x0k2` ux-notes 1, 8, 9 and 11, the
goldens `cnc_smoothie_tool_change.gcode` and `cnc_duet_tool_change.g` (the comment `;Tool change: T2 Flat 3.175 mm` stands
on the line before `M600` and `M226`) and the built code: `send.rs` (`send_key_cause`, `send_shape_cause`), `fields.rs`
(the tool-change line), `machineControls.ts` (`drivesLinuxcnc`, `startResumeCause`, `toolChangeLine`, `cannotHome`),
`manual_change.rs` (the manual pause's probe). The connector already names the controllers **Smoothieware** and **Duet**
and refuses with "Not for {name} yet" (`hub/stop_only.rs`); these notes keep those two names everywhere. No new colour
token, no new component kind, no new control, no new shortcut. Examples: the connector `workshop-pi`, the machines
`Bed mill` (Smoothie) and `Router` (Duet), the file `box.gcode`.

### 8.1 What changes, in one look

| Who | Change |
|---|---|
| GRBL family, LinuxCNC | **Nothing visible.** |
| A CNC machine whose Output is Smoothie or Duet / RRF | It gets what a LinuxCNC mill got in slice 1: the Connection group, the Machine pane toggle (Settings only, as `3q0n` 19.1), Send to machine and the Machine controls footer with jobs. Home, Jog, Frame and Unlock stay greyed. |
| The CNC body's tool-change line on these two | "Tool change scenarios · Manual only, no live link" becomes **"Tool change · Manual"** (8.2) |
| A tool change in a running job | the job pauses at the dialect's pause, the state line names the change, **Resume** continues (8.5) |

### 8.2 Picking the machine, the body line

- **No new picker.** The rows **Smoothie** (`.gcode`) and **Duet / RRF** (`.g`) of the "Output format pick" keep their
  second line "Untested on hardware". With `can_send` true (S3j-C14) the pick shows the Connection group, as 1.2 item 3.
- **Connector program group** (`0169`): text rows as built ("Controller Smoothieware", "Port /dev/ttyACM0" or "Host
  192.168.1.20:23"; "Controller Duet", "Host 192.168.1.30"). No Smoothie or Duet item in the Controller pick
  **(Proposal**, as 1.2 item 4); the customer sets the connector up with `connector.toml` and `curvyoctl apply-config`.
- **Machine pane:** Settings only, no tab strip (`3q0n` 19.1, accepted). 1.2 item 5's rule is read by family **(Proposal)**:
  while the connector's `dialect_keys` name `mill-linuxcnc`, `mill-smoothie` or `mill-duet` (or, from a connector that
  names no keys, the controller name `LinuxCNC`, `Smoothieware` or `Duet`), the Set up and Jog views are absent and a
  remembered Set up or Jog tab opens Settings.
- **The body line (Proposal; changes the accepted `3q0n` 11.13 line for these two dialects, see "open" in the lead's
  report).** Today a Smoothie or Duet body shows "Tool change scenarios · Manual only, no live link", which is false
  once the link exists. It becomes **"Tool change · Manual"**: the label a GRBL machine's Set up gives the same act (the
  job pauses, the operator changes the tool by hand, Resume continues). Not "Controller does this": on Smoothie the
  connector holds the stream and the press of Resume in Curvyo continues; the controller changes nothing.
- **The probe fields stay** on a Smoothie body (Probe, Plate, Distance, Probe feed; Smoothie reads GRBL's probe words,
  `manual_change.rs`). With the probe on, the job carries the clip pauses, `G38.2` and `G10 L20 P0` as written lines; they
  are streamed like any line (**Proposal**, permit over refuse; Smoothieware documents both words). Each clip pause is a
  pause of 8.5 with its own comment. The Duet body has no probe fields, as today.

### 8.3 Send to machine: causes

**One rule for the controller's name (Proposal).** Wherever slice 1 says "LinuxCNC" in a greyed cause or a refusal, a
Smoothie or Duet connector says **"Smoothieware"** or **"Duet"**: the name the connector sends, read from the dialect
keys first (1.4's rule). The app holds one table, key to name: `mill-linuxcnc` LinuxCNC, `mill-smoothie` Smoothieware,
`mill-duet` Duet.

**The key cause names the connector's controller (Proposal; the spec's S3j-C14 names "This connector's controller does
not take this dialect").** That text stays for a page and a connector of the same family that still differ (the built
`KEY_NOT_TAKEN`). Across families the cause says what is at the other end, the pattern of 1.3; the built fallback "This
connector drives a GRBL machine" would otherwise call a Smoothie board GRBL:

| Page's Output \ connector's keys | GRBL family | LinuxCNC | Smoothieware | Duet | unknown |
|---|---|---|---|---|---|
| GRBL, GRBL M3, grblHAL, GRBL-STM | none (by family, 1.3) | "This connector drives a LinuxCNC machine" | **"This connector drives a Smoothieware machine"** | **"This connector drives a Duet machine"** | none |
| LinuxCNC | "This connector drives a GRBL machine" | none | **"... a Smoothieware machine"** | **"... a Duet machine"** | none |
| Smoothie | "This connector drives a GRBL machine" | "This connector drives a LinuxCNC machine" | none | **"... a Duet machine"** | none |
| Duet / RRF | "This connector drives a GRBL machine" | "This connector drives a LinuxCNC machine" | **"... a Smoothieware machine"** | none | none |

**Other causes**, each greyed in place (tooltip line 2, sr-only description), in 2.1's one order:
- a laser page on a Smoothie or Duet connector: **"Smoothieware takes spindle jobs only for now"**, **"Duet takes spindle
  jobs only for now"** (the connector's `ModeMismatch` words). As LinuxCNC's, they win over the key cause: they say more
  exactly what is wrong.
- a connector that names the controller Smoothieware or Duet and sends **no** dialect keys (one older than slice 3, which
  refuses every job): **"This machine needs a newer connector"** (S1b-C36's words) **(Proposal**; without it Send would be
  enabled and the press would end in "Not received: Not for Smoothieware yet").
- a moved machine whose job writes an output: **"Output 1: Smoothieware takes no outputs yet"** ("Output 1: Duet takes no
  outputs yet"), in 7.9's place.

**Refusals after the press** use 1.3's rule, the connector's words after "Not received: " or "Not started: ". Examples:
"Not received: Smoothieware takes spindle jobs only for now", "Not received: Line 41: the Touch plate change is not for
Smoothieware yet" (8.5), "Not started: Settings are being written" (a settings write runs, S3j-C1, the GRBL words).

**Export job file** is never greyed for the connector (R-SYS-002), except by 7.9's output rule: a job that uses an output on
these dialects greys Export with "Output 1: Smoothieware takes no outputs yet" and the Output check line reads the same with
`TriangleAlert` (S3j-C6, S2-C9).

### 8.4 Machine controls footer

Row "Machine controls (Operations tab) (`0118`)" and "CNC machine controls", unchanged in shape; the table of 1.4 with the
controller's name:

| Control | On Smoothieware and Duet |
|---|---|
| Start / Resume, Pause, Stop | enabled by the built rules. **Resume at a tool change is enabled** (8.5): the pause uses GRBL's hold form, never LinuxCNC's `wait`, so `startResumeCause` does not grey it |
| Start while the board runs something else (Duet: a file started at its own panel) | **not greyed in slice 3** (the Duet link reports no board state outside a Curvyo job); a press is refused with **"The Duet is busy: processing"** (the Duet's `state.status` word, ADR C29) **(Proposal)**; Send holds the job as for any state other than Idle |
| Send job... | enabled; an E1 file goes as a canonical job, any other file as dialect text (1.4) |
| Home, the Jog toggle, the Frame button, Unlock | greyed **"Not for Smoothieware yet"**, **"Not for Duet yet"**, Tab stop kept. Also during the change pause: GRBL enables Home and the pad there (`inToolChange`), these controllers do not |
| The Frame pick | stays enabled |

**Halted (Proposal).** A Smoothie `!!` (its kill button, or a halt after an error) and a Duet `halted` (an emergency stop)
end a running job. The job block shows one line at a time: first the job's end, "Failed at line 41: Smoothieware halted"
("... Duet halted", 8.5, alert once); when the connector then reports the state Alarm, **"Alarm: Halted"** replaces it,
as for any alarm after a job (built order: the state line follows the state). The interrupted row keeps "Interrupted at
line 41". A halt outside a job shows "Alarm: Halted" alone. Unlock is greyed "Not for … yet"; the line clears by itself
when the board reports Idle again (as 1.4's `AlarmCleared`). Stop stays. No line says how to reset the board (no tips).

### 8.5 The job block

The `0064` form, no new state word. The counts are the lines the connector streams (Smoothie) or the lines of the file
the Duet runs, mapped from its file position (Duet), never canonical blocks (2.9).

| State | State line | Announced |
|---|---|---|
| Held | "Ready: box.gcode" | as built |
| Duet, Start pressed, upload and read-back running | **"Running"** from the press (**Proposal**, fix round 2: the connector's state machine has one Running for every controller, and the upload is a few seconds); a refusal follows as "Not started: <cause>"; Pause is busy with no cause text, and Stop ends it Stopped with no interrupted row, nothing ran (S3j-C12) | nothing (the start is said once, at Running) |
| Running | "Running 120 / 412", elapsed time, bar | as built |
| Paused by Pause (Smoothie hold; Duet `pausing` and `paused`) | "Paused" | as built |
| **Paused at the tool change** (S3j-C5, S3j-C12) | **"Paused at line 41: Tool change: T2 Flat 3.175 mm"**: the built GRBL hold line (`toolChangeLine`), the comment before the pause word as the connector sends it in `Status.tool_change`. **n is the line of `M600` or `M226`** in the operator's file. A hand-written file with no comment there: **"Paused at line 41: Tool change"** (the spec's words). No guide, no chip, no measurement row | polite, once |
| A clip pause of the probe (Smoothie, 8.2) | "Paused at line n: <its comment>", same form | polite, once |
| Paused at the Duet's own panel | "Paused"; Resume in Curvyo sends `M24`; a resume at the panel shows Running | as built |
| Done | "Completed, 412 lines" | as built |
| Stopped | "Stopped at line 1,482" | alert, as built |
| Stopped before the Duet started the file (a Stop pressed during the gate, upload or read-back) | **"Stopped"**, or "Stopped by <client>", no line (line 0 is no line: nothing ran, no interrupted row) **(Proposal)** | alert |
| Smoothie `error:` | **"Failed at line 41: <the text after `error:`>"**, the built `failed_at` form; the row comes back as "Interrupted at line 41" | alert, as built |
| Smoothie `!!` | **"Failed at line 41: Smoothieware halted"** **(Proposal)** | alert |
| Duet: link lost, no answer, `cancelling`, an unknown status, the file ended early, a Stop that did not take | **"Failed at line 41: Lost the link to the Duet"**, **"... The Duet did not answer"**, **"... Cancelled at the Duet"**, **"... Duet reported <status>"**, **"... The Duet ended the job early"**, **"... The Duet did not stop"** **(Proposal**, the connector's words, as built in `duet/response.rs`, `duet/run.rs` and `duet/run/end.rs`); never Done (S3j-C12) | alert |
| Smoothie: no answer to a line | **"Failed at line 41: Smoothieware did not answer"** (`smoothie/job.rs`) **(Proposal)** | alert |
| Duet `halted` | **"Failed at line 41: Duet halted"** **(Proposal)** | alert |

**Not started (Duet, S3j-C11)**, the footer's built failure line (`role="alert"`, until the next press or state change),
nothing run, the job stays held:
- **"Not started: The upload was refused (err <n>)"**;
- **"Not started: The file read back differs from the job"** (the read-back);
- **"Not started: Duet is not homed"** (a Continue job's start, 8.6).
- **"Not started: Duet is halted"** (the gate found `state.status` `halted`, `duet/run.rs`) and **"Not started: The Duet is busy: <status>"** **(Proposal**, the connector's words);
- **"Not started: The Duet did not answer"** and the other `Fail` words of `duet/response.rs` ("The Duet asks for a password", "The Duet has no free session", "The Duet ended the session", "The Duet closed the connection", "The Duet answered in a form Curvyo does not read");
- **Smoothie words (Proposal**, the connector's, `smoothie/job.rs`, `smoothie/jobs.rs`): **"Not started: Smoothieware is halted (!!)"** (the gate found `!!`), **"Not started: Smoothieware did not answer"**, **"Not started: Controller state: <word>"** (the board is in a state that takes no job, e.g. `Run`), **"Lost the link to Smoothieware"** (after "Failed at line n: " or "Not started: "), **"Smoothieware is still stopping"** (a press while a Stop is draining) and **"Smoothieware is busy with its settings"** (a job press while a settings write runs).
- **"Smoothieware is busy with a job"** and **"Duet is busy with a job"**: the refusal of a settings step while a run is active (`BUSY_JOB`), the connector's words.

**The files on the Duet's card (ADR fmbs decision 6).** The connector writes two fixed files, `0:/gcodes/curvyo-job.g` for a job
and `0:/gcodes/curvyo-continue.g` for a Continue job, never a name taken from the job: an operator's file is never overwritten
and the card holds two of Curvyo's files at most. The job block shows the job's own name, not the card's.

**Tool-change scenarios Curvyo's guide would run** (S3j-C5): Send job... and Send to machine answer "Not received: Line
41: the Touch plate change is not for Smoothieware yet" ("... Tool length sensor ...", "... Plate on the workpiece ...";
"... Duet yet"): the scenario's label as the Set up tab shows it, never a letter (built in fix round 2; the spec and C29 say the same). It arises only from a moved machine whose config holds such a description (switched
from GRBL, or written by hand).

### 8.6 Continue job

The interrupted row offers **Continue job** as on GRBL and LinuxCNC (`x0k2` section 1, 1.5 here). Press count in the
common case: 2 (Continue job, Continue from line).
- **Greyed in the Continue bar** with "Not for Smoothieware yet" or "Not for Duet yet": the Machine step's Home and
  Unlock, **New tool**, **Workpiece moved** (1.5's list).
- **Smoothieware has no homed flag (Proposal).** The app treats it as a machine that cannot home (`cannotHome` true by its
  key): no Machine step for homing; a "Position unknown" from the connector goes to the Workpiece step, whose confirm makes
  the position the owner's word (`x0k2` criterion 21), never to a greyed Home. An "Alarm: Halted" is the Machine step's
  Alarm and clears when the board reports Idle.
- **Duet** reports `move.axes[].homed`. An unhomed Duet shows the Machine step "Not homed" with Home greyed "Not for
  Duet yet"; the step follows the status and clears once the Duet reports its axes homed (the connector pushes the
  change; homed at the board's own panel). A Start that races it reads "Not started: Duet is not homed". **Cancel**
  always leaves the bar, so no state is reached that no press can leave.
- **A stop at a tool change:** 1.5's rule. The Tool step reads **"Stopped at a tool change"** as a plain status with no
  button, Start is enabled, and the entry begins at the change's pause, so the job pauses there with 8.5's line and Resume
  continues. If the connector cannot enter there, Continue job is greyed "Not for Smoothieware yet" ("... Duet yet") on
  that row.
- **Causes from the job text** (`x0k2` section 9, cause 3), built words: "Retract height unknown" (Duet without an `M208`
  Z and without a safe Z, S3j-C13), "Cannot rebuild the state before line 41: G92" (S3j-C7).

### 8.7 Outputs group (7.2) and Send job... refusals (7.9)

- **7.2's state table gains one row** after "Connected to LinuxCNC": **Connected to Smoothieware or Duet**: heading and
  rows; Add output greyed **"Smoothieware takes no outputs yet"** ("Duet takes no outputs yet"); hand controls greyed, same
  words (S3j-C6, S3j-C13).
- **7.9's Send job... list gains:** "Not received: Line 12: Smoothieware takes no outputs yet", "Not received: Line 12: Duet
  takes no outputs yet". Nothing is held, nothing sent, nothing uploaded.
- **Settings tab:** unchanged (`3q0n` 19). Confirm write is greyed "A job is running" during a job (built). A Duet with no
  `config.g` path keeps its Settings state line and takes jobs (S3j-C10).

### 8.8 Keyboard, focus and screen reader

- No new control, no new Tab stop, no new shortcut. Every control greyed "Not for … yet" keeps its Tab stop, two-line
  tooltip and sr-only description; a press does nothing (1.7).
- A cause appearing or clearing, the change pause, a halt: the focus never moves.
- **Announced:** the change pause and a clip pause (polite, once, in `ControlsBody`'s region, as GRBL's hold); the failure
  lines of 8.5 and "Not received: ...", "Not started: ..." (`role="alert"`). **Never announced:** an upload, a read-back that
  matched, a resume.

### 8.9 Texts of slice 3 (each at most 70 characters)

| Text | Where |
|---|---|
| "Tool change · Manual" | CNC body line, Smoothie and Duet |
| "This connector drives a Smoothieware machine", "This connector drives a Duet machine" | Send's key cause |
| "Smoothieware takes spindle jobs only for now", "Duet takes spindle jobs only for now" | Send's cause, "Not received: " |
| "This machine needs a newer connector" | Send's cause, a connector older than slice 3 |
| "Output 1: Smoothieware takes no outputs yet", "Output 1: Duet takes no outputs yet" | Send's and Export's cause, Output check |
| "Smoothieware takes no outputs yet", "Duet takes no outputs yet" | Add output and hand controls |
| "Line 12: Smoothieware takes no outputs yet", "Line 12: Duet takes no outputs yet" | Send job... "Not received: " |
| "Not for Smoothieware yet", "Not for Duet yet" | Home, Jog, Frame, Unlock, New tool, Workpiece moved, Continue job |
| "The Duet is busy: processing" | A Start on a busy Duet, refused at the press (`WrongState`); not greyed beforehand (technical-debt.md) |
| "Paused at line 41: Tool change: T2 Flat 3.175 mm", "Paused at line 41: Tool change" | job block |
| "Failed at line 41: <text>", "Smoothieware halted", "Duet halted", "Lost the link to the Duet", "The Duet did not answer", "Cancelled at the Duet", "Duet reported <status>" | job block, interrupted row |
| "Alarm: Halted" | job block |
| "The upload was refused (err <n>)", "The file read back differs from the job", "Duet is not homed", "Duet is halted", "The Duet did not answer" | after "Not started: " |
| "Smoothieware is halted (!!)", "Smoothieware did not answer", "Controller state: <word>" | after "Not started: " |
| "Lost the link to Smoothieware", "Smoothieware is still stopping", "Smoothieware is busy with its settings" | after "Failed at line n: " or "Not started: ", or the refusal of a press |
| "The Duet ended the job early", "The Duet did not stop", "Smoothieware did not answer" | after "Failed at line n: " |
| "Smoothieware is busy with a job", "Duet is busy with a job" | a settings step refused while a run is active |
| "Line 41: the Touch plate change is not for Smoothieware yet" (with "Not received: " and the longest label, "Plate on the workpiece", over 70: the line wraps, as 7.9's one long text) | "Not received: " |

### 8.10 Design-system rows (land with the build)

- **"LinuxCNC controls (`bkdk` slice 1)"** becomes **"Controllers without Curvyo motion (`bkdk` slices 1 and 3)"**:
  LinuxCNC, Smoothieware, Duet, recognised by the key table of 8.3; "Not for <name> yet"; Settings only; the LinuxCNC `M6`
  wait stays LinuxCNC's; the Smoothie and Duet change pause is the GRBL hold line with Resume enabled; "Alarm: Halted".
- **"Send to machine button (`0125`)":** the key-cause matrix of 8.3, the spindle-only words, the older-connector cause.
- **"Output format pick":** the Smoothie and Duet / RRF rows unlock the Connection group; their body line "Tool change ·
  Manual".
- **"Job list (`0132`)":** Continue on Smoothieware as a machine that cannot home; the Duet's Machine step.
- **"Outputs group (`bkdk` slice 2)":** the state row of 8.7.

### 8.11 Tester checklist (slice 3, `smoothie_virtual` and `duet_virtual`, no hardware; S3j-C15)

Setup from the guide's section "Smoothie and Duet without hardware".
1. Add a CNC machine, Output Smoothie: the Connection group shows, the body line reads "Tool change · Manual".
2. Pair: Send shows; the Machine pane shows Settings only; Home, Jog, Frame are greyed "Not for Smoothieware yet".
3. A two-part page: Send, Send. Running, then "Completed, n lines"; the double's log of moves shows the page's moves.
4. A tool-change page: "Paused at line n: Tool change: T2 ..." with n the `M600` line, announced once; Resume is enabled
   and continues; Home and the Jog toggle stay greyed during the pause.
5. `--error-at-line 41`: "Failed at line 41: <text>", the row "Interrupted at line 41", Continue job, Continue from line
   runs on without a Home step.
6. A laser page on this connector: Send greyed "Smoothieware takes spindle jobs only for now". A GRBL page: "This connector
   drives a Smoothieware machine". A Smoothie page on the virtual GRBL: "This connector drives a GRBL machine".
7. Send job... with a file holding `M64 P1`: "Not received: Line n: Smoothieware takes no outputs yet", nothing held.
8. Repeat 1 to 7 with `duet_virtual` and Output Duet / RRF ("Duet" in every text; the pause line names the `M226` line).
   In addition: Start shows busy, then Running; an unhomed double gives the Continue bar's Machine step "Not homed" with
   Home greyed "Not for Duet yet", and Cancel leaves the bar; a read-back mismatch the double raises gives "Not started:
   The file read back differs from the job".
9. Keyboard only: Tab reaches every greyed control with its tooltip; a press on it does nothing.

## 9. Slice 4: Further G-code laser dialects (S4-C1 to S4-C15)

ux-engineer, 2026-12-27, before the build. Checked against the spec's section "Slice 4: Further G-code laser dialects",
sections 1.3, 2.1, 2.6, 7.9 and 8.2 to 8.11 here, `t049` ux-notes 3 and its line 23 (no "Export only" caption), `cac8`
ux-notes 10.3 (the machine pick's rows), `qg91` ux-notes 14.4 (the air check lines), `docs/guides/format-features.md`
(the view-only words) and the built code: `machines/fields.rs` (`laser_fields`, `laser_output`, `cnc_output`),
`machines/mod.rs` (`PickRowView`, `UNTESTED_ON_HARDWARE`), `InlinePickList.tsx` (row `status`, `statusFull`,
`disabled`), `output/send.rs` (`CONTROLLERS`, `drives_cause`, `spindle_only_cause`, `KEY_NOT_TAKEN`, `no_s_max`),
`output/addon_send.rs` (`ANALOG_NEEDS_GRBLHAL`), `machineControls.ts` (`WITHOUT_MOTION`), `job_write_program.rs`
(`constant_power = !laser_mode`: the **Laser mode** switch picks the power mode). No new colour token, no new component
kind, no new control, no new Tab stop, no new shortcut, no hint and no success text (S4-C10). Examples: the connector
`workshop-pi`, the laser `Diode 20`.

**Names (Proposal).** The firmware names are the controllers' names as slice 3 spells them: **Smoothieware**, **FluidNC**,
**Marlin**, in a cause, a refusal and a "Not for ... yet", and the same in the pick rows, the Machines tab's line 2, the
machine pick's line 2 and the save dialog's type line ("Smoothieware G-code, untested on hardware"), as S4-C8's list says.
The CNC pick's row of the same firmware is still named "Smoothieware" (slice 3); the lead may rename it later.

### 9.1 What changes, in one look

| Who | Change |
|---|---|
| GRBL and grblHAL lasers | **Nothing visible** (S4-C1, S4-C15), the save dialog's type line included ("grblHAL G-code" as before). The Output pick has three more rows. |
| A laser whose Output is FluidNC | What a GRBL laser has: Connection group, Send to machine, the full Machine pane and footer on a GRBL connector. |
| A laser whose Output is Smoothieware | What a Smoothieware mill got in slice 3: Connection group, Send, Settings-only Machine pane, footer with jobs; Home, Jog, Frame greyed. |
| A laser whose Output is Marlin | Export job file only: Send, the Connection group, the Maintenance section, the Machine pane toggle and the footer are **absent**, values kept (the Maintenance tasks stay on the connector). |
| Max power on Smoothieware and Marlin | greyed **"Set by the dialect"**, showing the dialect's maximum (9.3). |
| A laser page on a Smoothieware connector | no longer "Smoothieware takes spindle jobs only for now": it sends when its Output is Smoothieware (9.4). |
| What a dialect cannot write (outputs, air pump, air assist, a power mode) | refused by name: the pick's row line and the line under the pick, Export and Send greyed, the Output check line (9.2, 9.5). |

### 9.2 The Output format pick (laser)

- **Rows (Proposal for the order):** GRBL, grblHAL, **Smoothieware**, **FluidNC**, **Marlin**: the order of `Dialect::ALL` (and S4-C8), the
  export-only one last. `detail` stays empty, as today's two laser rows. Line 2 "Untested on hardware" on every row but
  GRBL (`hardware_tested`), the `t049` look.
- **Rows stay pickable** **(Proposal**, permit over refuse; the spec's "picks no one of them without the refusal showing in
  the pick"). A row whose dialect cannot write something this machine holds keeps `disabled` false; its line 2 names the
  first conflict after the status, in this order: outputs, air pump, air assist, power mode:
  - "Untested on hardware · no outputs yet" (a moved machine with outputs, slice 2);
  - "Untested on hardware · no air pump yet" (the machine has the Air pump add-on: on Smoothieware and Marlin any Drive, on FluidNC the analog Drive only, S4-C5; a FluidNC machine with the Hook Drive keeps GRBL's hook line, 9.5);
  - "Untested on hardware · no air assist yet" (Air assist is on and the dialect's table has no air words);
  - "Untested on hardware · no constant power" (Laser mode off, the dialect has no constant power mode; S4-C6; no row
    lacks the dynamic mode, so "no dynamic power" never appears).

  The row's `statusFull` (tooltip and accessible name) holds every conflict as the full sentences of 9.5. Line 2 is muted
  as today, never `--field-invalid` (the row can be picked). Build consequence: `PickRowView` gains `status_full`, and
  `status` becomes a built string per machine (today a `&'static str`).
- **After the pick,** under the pick button, one line per conflict in that order, 12px `--toolbar-icon` with
  `TriangleAlert` 12px (the Notice look of W9 and 7.9's check line), the button's `aria-describedby`; not live (the focus
  is back on the button and reads it). Example: **"Smoothieware takes no air pump yet"**. The line leaves when the
  conflict does (the add-on deleted, Laser mode switched, the Output picked back). The switches and the add-on stay
  editable: the operator fixes the machine where the setting is, never in the pick.
- **Marlin:** the pick hides the Connection group, Send to machine, the Maintenance section, the Machine pane toggle and the footer, as the CNC
  export-only rows do; **no "Export only" caption** (`t049` ux-notes line 23; the missing Send button says it). The
  connector address and every Connection value stay in the record and come back with another row (design-system row
  "Output format pick", "values kept"). S4-C10's "shows 'Export only'" is read as this (the specification says so since 2026-12-27).
- **A moved machine** (the connector holds the laser section, 2.1): a pick is a `SetMachineConfig` as 1b built; a key the
  connector does not take is refused under the pick with the connector's words, nothing changes: Marlin on any connector
  "laser.dialect: laser-marlin is not for a GRBL controller" (S4-C9, the connector's words as built). A locked pick is the plain line, as built.
- **Built-in machines:** plain line "Output <format>", as today.
- **An older Curvyo** reading a profile or project that names one of the three: the `format-features.md` words with the
  feature the architect names ("Made with a newer Curvyo (uses `<feature>`, ...)"); a moved machine's config: "This
  machine needs a newer Curvyo" on Export (2.6, S4-C15). Never shown as GRBL. No new text.

### 9.3 Machine body fields

- **Max power on Smoothieware and Marlin** (spec "S scale"): greyed in place, `aria-disabled`, Tab stop kept, tooltip line 2
  and sr-only description **"Set by the dialect"**. The field shows the **dialect's maximum** with its unit, "1 S"
  (Smoothieware) and "255 S" (Marlin), the table's stated value **(Proposal**: the stored number would read as the power in use,
  and it is not). The stored value is kept and shows again with GRBL, grblHAL or FluidNC; no History step for the
  switch of display. Default power (%) stays editable (it is a share of the maximum on every dialect).
- **FluidNC:** Max power as GRBL (the profile's value at Export, the controller's `$30` at Send, S1b-C21); "The controller
  reports no S maximum" as built when it reports none.
- **Laser mode, Air assist, Focus pulse, Motorised Z:** unchanged and editable on all three. The cause of a mode or air
  conflict is the pick's (9.2), not a line under each switch.
- **The Machines tab's line 2** of the machine row and the machine pick: "400 × 400 mm · FluidNC", "... · Smoothieware",
  "... · Marlin".
- **The machine pick (`cac8` 10.3):** laser entries whose controller is `fluidnc`, `smoothieware` or `marlin` leave
  "Not supported yet (<key>)" and join the pickable run (A to Z) with line 2 "<W> × <H> mm · <format>" (S4-C9). Every
  other unmapped key keeps "Not supported yet (<key>)".

### 9.4 Send to machine: the laser key causes

**One table, key to name (Proposal).** `laser-smoothie` joins `mill-smoothie` as Smoothieware in the one table
(`send.rs` `CONTROLLERS`, `machineControls.ts` `WITHOUT_MOTION`), so Settings only and "Not for Smoothieware yet" follow
either key. `laser-fluidnc` is not in it: a FluidNC page is on a GRBL connector, whose motion Curvyo drives.

| Page's Output \ connector | GRBL family | LinuxCNC | Smoothieware | Smoothieware older than slice 4 (no `laser-smoothie` key) | Duet | unknown |
|---|---|---|---|---|---|---|
| GRBL, grblHAL | as built | "LinuxCNC takes spindle jobs only for now" | **"This connector drives a Smoothieware machine"** (was the spindle-only words) | "Smoothieware takes spindle jobs only for now" (as built) | "Duet takes spindle jobs only for now" | none |
| FluidNC | none; **"This machine needs a newer connector"** when its keys lack `laser-fluidnc` | "LinuxCNC takes spindle jobs only for now" | **"This connector drives a Smoothieware machine"** | "Smoothieware takes spindle jobs only for now" | "Duet takes spindle jobs only for now" | none |
| Smoothieware | **"This connector drives a GRBL machine"** | "LinuxCNC takes spindle jobs only for now" | none | **"This machine needs a newer connector"** **(Proposal**: the fix is the connector, not the page) | "Duet takes spindle jobs only for now" | none |
| Marlin | Send absent (9.2) | | | | | |

The two "newer connector" cells rest on one fact: from slice 4 every **GRBL** connector lists `laser-fluidnc` and
every Smoothieware connector `laser-smoothie` (S4-C9, S4-C15); a missing key there means an older connector. **grblHAL does
not list `laser-fluidnc`** (`canonical/intake.rs`): a FluidNC page on a current grblHAL connector reads "This connector's
controller does not take this dialect" (`KEY_NOT_TAKEN`), not "newer connector". So the FluidNC row's GRBL cell reads as
the GRBL column only; the grblHAL column is the GRBL one except that cell (fix round 2, 2026-12-27).

**After the key causes,** in 2.1's order before the copy's causes: the refusals of 9.5 ("Smoothieware takes no air pump
yet", ...), then "The controller reports no S maximum" (FluidNC only: a Smoothieware connector reports no settings, so the
cause never shows there). GRBL's "Laser mode is off ($32=0)" stays GRBL's and FluidNC's; never on Smoothieware.

**Refusals after the press:** 1.3's rule, the connector's words after "Not received: " ("Not received: Line 12:
Smoothieware takes no outputs yet", "Not received: laser.dialect: laser-marlin is not for a GRBL controller").

### 9.5 Export job file, Output checks and Send job...

**The refusal sentences (app side, Proposal; the translator's own words, "Line n: ...", are the ADR's):**
- "<D> takes no outputs yet" (S4-C5; slice 3's words);
- "<D> takes no air pump yet" (the Air pump add-on, analog drive or hook marker, S4-C5);
- "<D> has no air assist word yet" (the spec's words);
- "<D> cannot home from a job yet" (a job that homes first; Export's tooltip and the Output check line only, the pick's
  short form "no homing yet" never shows because the machine alone does not home);
- "<D> has no constant power mode (Laser mode off)" (S4-C6; "has no dynamic power mode" is not reachable: no row lacks it, `Lack` has no such variant; the
  bracket names the switch that picks the mode, as the "($32=0)" of GRBL's cause does).

**Export job file** is greyed with the first of them that the page's job needs (a job with no air-using operation is not
greyed for the air pump; the power mode greys every job with a burn), tooltip line 2 and sr-only description; the Output
check line reads the same with `TriangleAlert` (S3j-C6, S2-C9, the 2.6 pattern). Send to machine is greyed with the same
words (9.4's order). Nothing is written, nothing is sent; no other dialect is offered.

**The `qg91` 14.4 check lines** ("Analog air flow needs grblHAL: no flow written.", "Air pump hook is not available on
the connector: no air flow set.") **do not show on Smoothieware and Marlin**: they drop the flow, and slice 4 drops nothing.
"<D> takes no air pump yet" stands in their place. **FluidNC** reaches the hook as GRBL does: with the Hook Drive (the
default) it keeps the hook line and shows no refusal; only the analog Drive is refused ("FluidNC takes no air pump yet").
They stay as built for GRBL on a machine not moved (S4-C15).

**Send job...** (hand-written files): a canonical file gets the connector's refusal after "Not received: " (1.3); any other
file is dialect text and goes as given (S4-C5). Nothing new.

### 9.6 Machine controls footer and the job block

- **FluidNC on a GRBL connector:** GRBL's footer and Machine pane, every control by the built GRBL rules; the Controller
  block shows the name and firmware the board reports (whether a FluidNC banner reads as GRBL is unverified, spec "Not
  verified"); the W9 lines and the `cac8` block show when the controller reports settings, else they have no place (`cac8`).
- **Smoothieware laser on a Smoothieware connector:** 8.4's table. The laser-only controls Focus point and Set origin live in the
  Jog view, which a Settings-only Machine pane has not (8.2): absent, as the Jog view. The Frame row: the Frame button
  greyed "Not for Smoothieware yet", the Frame pick enabled (8.4). No W9 line ("Laser mode differs", "Max power differs")
  and no "Differs from machine" block: the board reports no settings.
- **The job block:** 8.5's lines unchanged (Running n / m, Paused, Completed, Stopped at line n, "Failed at line n:
  <text>", "Smoothieware halted"). No tool change on a laser. A Stop writes the off word first: nothing to see.
- **Continue job on a Smoothieware laser row:** greyed **"Not for laser jobs yet"** (S4-C12's words), Tab stop kept. **On a
  FluidNC laser row** there is no own cause: it runs on a GRBL connector and reads as GRBL (resolved; "Not for FluidNC yet" is dropped).

### 9.7 Keyboard, focus and screen reader

- No new control, Tab stop or shortcut. The pick keeps its roving rows; a row's accessible name is "Smoothieware, Untested on
  hardware, Smoothieware takes no air pump yet" (name, detail, `statusFull`), as `InlinePickList` builds it.
- Greyed Max power and every "Not for … yet" control keep their Tab stop, two-line tooltip and sr-only description; a
  press does nothing (1.7).
- A conflict line appearing or leaving, a cause appearing or clearing: the focus never moves; nothing is announced (the
  pick's lines are its description). **Announced** as built: "Not received: ...", "Not started: ...", the failure lines of
  8.5 (`role="alert"`). **Never announced:** a pick, an export, a Done.

### 9.8 Texts of slice 4 (each at most 70 characters)

| Text | Where |
|---|---|
| "FluidNC", "Smoothieware", "Marlin"; "Smoothieware G-code, untested on hardware" (and FluidNC, Marlin) | pick rows, line 2s, save dialog |
| "Untested on hardware · no outputs yet", "... · no air pump yet", "... · no air assist yet", "... · no constant power" ("... · no dynamic power" is not reachable, see 9.5) | pick row line 2 |
| "Smoothieware takes no outputs yet" (FluidNC, Marlin) | under the pick, Export, Send, Output check |
| "Smoothieware takes no air pump yet" (FluidNC, Marlin) | the same places |
| "Marlin has no air assist word yet" (Smoothieware, FluidNC) | the same places |
| "Smoothieware cannot home from a job yet" | Export's tooltip, the Output check line |
| "Smoothieware has no constant power mode (Laser mode off)" ("... has no dynamic power mode" is not reachable, see 9.5) | the same places |
| "Set by the dialect" | Max power, Smoothieware and Marlin |
| "This connector drives a Smoothieware machine", "This connector drives a GRBL machine" | Send's key cause (9.4) |
| "This machine needs a newer connector" | Send's key cause, an older connector |
| "laser.dialect: laser-marlin is not for a GRBL controller" (the connector's S1b-C23 sentence, as built; S4-C9 reads as this since 2026-12-27) | under the pick, "Not received: " |
| "Not for laser jobs yet" (the row's `restart_cause`, so the button is greyed before the press; "Not for FluidNC yet" is dropped: FluidNC runs on a GRBL connector, where `laser_continue` is true, so the open point resolved to "as GRBL") | Continue job |
| "Not for Smoothieware yet" | Home, Jog, Frame, Unlock on a Smoothieware laser (slice 3's) |

### 9.9 Design-system rows (land with the build)

- **"Output format pick":** the laser rows (GRBL, grblHAL, Smoothieware, FluidNC, Marlin), line 2 with the conflict, the line
  under the pick, Marlin's absent groups (the Maintenance section too), FluidNC and Smoothieware unlocking the Connection group.
- **"Machine block (profile picker)":** Max power greyed "Set by the dialect" showing the dialect's maximum.
- **"Send to machine button (`0125`)":** the laser key-cause matrix of 9.4 and 9.5's refusals in 2.1's order.
- **"Controllers without Curvyo motion (`bkdk` slices 1 and 3)":** add slice 4: `laser-smoothie` in the key table;
  Continue job "Not for laser jobs yet".
- **"Machine add-ons (`qg91` slice 4)":** the two check lines do not show on Smoothieware and Marlin (the refusal
  "<D> takes no air pump yet" instead); FluidNC keeps GRBL's hook line and refuses only the analog Drive.
- **"Machine pick (`cac8`)":** laser entries of `fluidnc`, `smoothieware`, `marlin` are pickable.

### 9.10 Tester checklist (slice 4, no hardware; S4-C14)

Setup from the guide's section "Laser dialects without hardware (bkdk slice 4)": the built-in virtual GRBL,
`smoothie_virtual`, a laser page with a cut and a raster.
1. Machines tab, an own laser: the Output pick lists GRBL, grblHAL, Smoothieware, FluidNC, Marlin; all but GRBL read
   "Untested on hardware". Line 2 is 11 px and truncates at about 212 px: check that the conflict word ("no constant power",
   "no air assist yet") is not cut off; the tooltip and the accessible name carry the full text.
2. Each of the three: Export job file gives the file equal to its golden; the save dialog says "<name> G-code, untested
   on hardware".
3. Smoothieware and Marlin: Max power greyed "Set by the dialect", showing "1 S" and "255 S"; back to GRBL shows the stored
   value.
4. Add the Air pump add-on (Hook Drive): the Smoothieware and Marlin rows read "Untested on hardware · no air pump yet"
   (FluidNC does not; with the Controller Drive it does too); pick Smoothieware: the line
   "Smoothieware takes no air pump yet" under the pick; a page with air: Export greyed with those words, the Output check
   line the same; no "Analog air flow needs grblHAL" line. Line 2 of the pick is not cut before the conflict word (as step 1).
   Delete the add-on: the lines leave, Export is enabled.
5. Marlin: no Send button, no Connection group, no Maintenance section, no Machine pane toggle, no footer; the address comes back with GRBL.
6. FluidNC, GRBL connector on the virtual GRBL: Send, Start: Running, then "Completed, n lines"; a virtual GRBL without
   `$30`: Send greyed "The controller reports no S maximum".
7. Smoothieware, Smoothieware connector on `smoothie_virtual`: Send, Start, Pause, Resume, Stop; the double's log shows the burns
   with a fraction power; Home, Jog and the Frame button greyed "Not for Smoothieware yet"; `--error-at-line`: "Failed at
   line n: <text>" and Continue job greyed "Not for laser jobs yet".
8. A GRBL laser page on the Smoothieware connector: Send greyed "This connector drives a Smoothieware machine"; a Smoothieware
   laser page on the virtual GRBL: "This connector drives a GRBL machine"; a Smoothieware laser page on `duet_virtual`:
   "Duet takes spindle jobs only for now".
9. The machine pick: a database laser of controller `fluidnc` is pickable with "<W> × <H> mm · FluidNC".
10. Keyboard only: Tab reaches greyed Max power and every greyed control with its tooltip; the pick's rows read their
    conflict.

## 10. Slice 5: The other families' writers (S5-C1 to S5-C11)

ux-engineer, 2026-12-27, before the build and before the architect's section "Embroidery writers" (S5-C8); written to hold
either way. Checked against the spec's section "Slice 5: The other families' writers", the design-system rows "Output format
pick", "Send to machine button (`0125`)" and "Licences view", and the built code: `session/plotter/export.rs` (`file_type`,
the refusal while an item lies outside the cut area or nothing runs), `curvyo-cutter-core/src/write_svg.rs` (`label_of`),
`write_cutcutgo.rs` (the comments), `write_dxf.rs` (layer names), `session/embroidery/export.rs` (`write_job(...).ok()?`),
`curvyo-editor-wasm/src/licences.rs`, `LicencesPane.tsx` and `curvyo-embroidery-core/NOTICE.md`.

**Nothing changes in the editor.** The product owner's "no UX notes" holds for every panel, bar and pane but one condition
(10.2). Unchanged, by name: the plotter Output pick's five rows and the embroidery pick's seven; the save dialog's type lines
as built ("Design Space SVG", "HPGL", "Silhouette GPGL" or "Graphtec GPGL", "DXF R12", "CutcutGo G-code", the embroidery
labels) and every extension (S5-C5, S5-C7); Export job file greyed while an item lies outside the cut area or nothing runs, in
the builder's words (S5-C5); the plotter Send causes and "Not received: ..." words of HPGL, GP-GL and CutcutGo (S5-C6); an
embroidery write failure stays silent as built. The moved writers return text or bytes and bring no word of their own into
the UI. No new text, control, Tab stop, shortcut, announcement, hint or success notice; no design-system row changes.

### 10.1 Words the files carry (Proposal)

The operator reads some Curvyo words in another program: the Design Space group labels ("<operation> - <tool> -
<material setting> - Cut through", the tool words "Scoring wheel", "Debossing tip", "Engraving tip", "Wavy blade", "Foil
<size>" and the blade names are the panel's labels), the CutcutGo comments ("Curvyo CutcutGo job: <page>", the machine's
name, the operation names), the DXF layer names (ScanNCut) and the embroidery label and VP3 thread names. S5-C3 holds these
bytes today. **One spelling:** `PlotterJob` (and `StitchJob`) take these words as text from the one conversion, so the panel
and the file read the same source; the formats crate holds no second copy of a UI label, which a later rename in the panel
would leave behind in Design Space. The machine's name the CutcutGo writer comments is text the operator typed: it goes in
the job as text too (the spec's `PlotterMachine` lists numbers only). Where the words live is the architect's.

### 10.2 Licences view, if embroidery's writers move (S5-C8)

The pane's pyembroidery entry lists its "Ported files" from the bullets of `curvyo-embroidery-core/NOTICE.md`. If the
writers move, that notice would name files that are gone, or a new notice in the formats crate would go unread and the
writer rows would drop out of the pane while criterion 124's test still passes (it reads the one notice). **The outcome:**
still **one** pyembroidery entry, MIT, the same source, commit and copyright; its Ported files list every transliterated
writer and reader at its path after the move, and its Notice shows what each crate's notice says. No second pyembroidery
entry, no entry for the formats crate in this slice (it stays Curvyo's own code until the cut). How the notice is split is
the architect's. The pane's list, radiogroup row, focus and reading order are as built. If S5-C8 falls **stay**, nothing
changes.

### 10.3 Tester checklist (slice 5, no hardware; S5-C11)

1. Each built-in plotter (Generic HPGL cutter, Silhouette Cameo 4, Cricut Maker (CutcutGo), Brother ScanNCut SDX, Cricut
   Maker 3) and each of the seven embroidery formats: the Output pick, the save dialog's type line and the extension read as
   on the commit before the move.
2. A Design Space export with a Score, a Foil, a linked material and Cut through: the group labels equal the commit before
   the move, the tool words equal the panel's.
3. Licences, pyembroidery: one entry; every file its notice names is listed (after a move, the writers at their new paths).
4. Nothing else differs from slice 4: `git diff <commit before the move> -- frontend/src` is empty.

## 11. Slice 2b: Outputs from operations and the wider hand switch (S2b-C1 to S2b-C16)

ux-engineer, 2026-12-27, before the build and alongside the architect's slice 2b section in `adrs.md` (the readout
carrier of S2b-C13, where a held pin word is accepted). Checked against the spec's section "Slice 2b", sections 7.2 to 7.13
here, `qg91` ux-notes 14.3 (Air flow), the design-system rows "Machine heads (`qg91`)" (the Head pick), "Machine add-ons
(`qg91` slice 4)", "Outputs group (`bkdk` slice 2)" and "Send to machine button (`0125`)", and the built code:
`OperationSettingsBlock.tsx` (the number block, Air flow in the first set's `beside` slot, one operation at a time),
`AirFlowField.tsx`, `FamilyBody.tsx` (the CNC body: Tool, Side, depth, Direction, Safe range, Spindle, Feed, Plunge,
Step-down, Tabs, the Reset buttons; there is no coolant option), `config_link/outputs.rs` (`row_of`: `"none"` for every
pin; `job_cause`: Paused "A job is running", Ready "A job is ready to start"), `lib/machineControls.ts` (the state
words), `connector-core/src/addon/hand.rs` (`job_blocks_hand_switch`) and the crate's refusal words
(`machine-formats` v0.1.0, `gcode/canonical/outputs.rs`: "output k is a pin and <key> writes no <code>").
Customer answers of 2026-12-27: Frage 0rf4 B, Frage 4bxh B + C. No new colour token, no new component kind, no new
shortcut. Examples as section 7: output 1 **Air pump** (hook `air`, analog), output 2 **Relay** (hook `relay`, digital),
output 3 **Light** (grblHAL pin 3, digital); the laser operation **Cut 1**, the mill operation **Profile 1**.

### 11.1 What changes, in one look

| Where | Change |
|---|---|
| Laser operation settings (Operations tab, the operation's block) | a row **Output** after the number fields (11.2) |
| Mill operation body (the unfolded CNC row) | the same row after Step-down (11.2) |
| Send to machine, Export job file, Output checks | causes and refusals with the operation named (11.4) |
| Machine pane, Settings tab, Outputs group | a pin row gets the hand switch; a paused or ready job no longer greys it (11.5) |
| Machine controls footer and job block | Resume is busy while the hand-switched outputs are set back; a failed restore keeps the pause with its line (11.6) |
| Plotter and embroidery operations, a machine not moved, the Air flow field, the Air pump block | nothing |

### 11.2 The Output row (S2b-C1)

**Where (Proposal).**
- **Laser:** its own line under the number fields (after the last set when an operation has two, e.g. Engrave + Outline:
  the output is the operation's, not a set's), before the Reset to material line. Not in the `beside` slot of Air flow:
  that slot holds half-width numbers, and Air flow keeps its place unchanged (S2b-C16). "In the place of the Air flow row"
  of S2b-C1 is read as "in the same block, next to it".
- **Mill:** in the 228 px body directly after the Step-down box (where a Drill has none, after Plunge; a Pocket with two or
  more passes, after Spindle, which follows the last run number), before Tabs and the Reset buttons. The built body has no coolant option, so S2b-C1's
  "next to its coolant and spindle options" is read as "after the run numbers" **(Proposal)**.
- **One operation at a time,** as Air flow: the block of a multi-selection shows no settings, so there is no mixed state.

**When it shows:** while the page's machine copy holds at least one output (a moved machine on config format 2), **or**
while the operation stores an output (11.3), so a stored output can always be seen and taken back. Never on a plotter or
an embroidery page, never on a machine not moved (no copy outputs, no stored field).

**The line,** the block's width (228 px in the mill body, the number block's width on the laser), one row 28 px:
- **The pick,** an `InlinePickList` in the Head pick's `PICK` look, taking the width minus 92 px (136 px at 228). Closed
  label **"Output: None"**, **"Output: Relay"**, **"Output: Output 2"** for an output with no name (7.3's fallback, one
  spelling everywhere), end ellipsis with the full text as tooltip.
- **4 px, then the 88 px value slot,** fixed so nothing moves when the pick changes:
  - None: empty;
  - a digital output: the plain word **"On"** (12 px `--panel-muted-fg`, right-aligned, no Tab stop; an operation only
    switches a digital output on, S2b decision), so the line reads "Output: Relay · On" to the eye and to a reader;
  - an analog output: a `ValueField` 88 px, no label, unit "%", bar 0 to 100, whole numbers, as Air flow behaves (drag,
    arrow steps, typed value), never derived (100 is written at the pick, S2b decision), named "Air pump level, percent";
    a typed value outside takes the field refusal chip **"0 to 100"** and is not stored.
- **The open list** (inline, no popup, the Head pick's rows): **None** first, then one row per copy output by number,
  the name at the left and its target as the 12 px muted detail at the right: "Hook relay", "Pin 3" (7.3's line 2,
  first part). The picked row is `selected`; the list opens on it.
- **An output Send would refuse stays pickable** (permit over refuse); its detail names why after the target, cut at its
  end: "Pin 3 · mill-grbl writes no M62", "Hook relay · Hook missing". The refusal itself is 11.4's.
- **A pick** is one step **"Edit output"** in History (also None, which removes the key; also a level commit); the focus
  returns to the pick's button; no notice. Undo and Redo show the restored pick in place.

### 11.3 A stored output the machine lacks (S2b-C5)

The stored output stays and shows its number (nothing is dropped, nothing falls back, Frage r4q1):
- closed label **"Output: Output 2 · missing"** in `--field-invalid` (S2b-C5's "Output 2 · missing"), the value slot
  empty; the pick's accessible name "Output: Output 2, missing";
- the open list keeps an extra last row "Output 2" with the detail "Missing", `selected`, so the operator sees it and
  picks None or another output, after which that row leaves;
- **With no config held** (the connector out of reach) the same last row stays, `selected`, with the detail **"Not connected"**
  **(Proposal, the customer's word is the product owner's; "Missing" would be false there)**, and the closed label reads
  "Output: Output 2" without "· missing" (the config is not known to lack it). "Missing" is said only where a config is held
  and lacks the output. Export is greyed with S2b-C5's sentence in both cases;
- a copy that gains output 2 again (another owner adds it, S1b-C19) turns the line back to normal silently.

### 11.4 Jobs: causes and refusals (S2b-C3 to S2b-C7, S2b-C9)

One sentence each, from the job text, with the operation's name in front (the spec's words, the crate's form after the
colon). A line that carries an operation's name wraps where the name is long (the name is the operator's).

| Where it stands | Words | Send | Export |
|---|---|---|---|
| a pin on a dialect without pin words (S2b-C4) | "Operation Cut 1: output 3 is a pin and mill-grbl writes no M62" | greyed | greyed |
| an output on LinuxCNC, Smoothie or the Duet (S2b-C4) | "Operation Cut 1: LinuxCNC takes no outputs yet" (the dialect's own words of S2-C7, S3j-C6) | greyed | greyed |
| an output the copy, or the connector's config at Send, lacks (S2b-C5) | "Operation Cut 1 switches output 2, which this machine does not have" | greyed | greyed |
| a hook not announced or not usable (S2b-C6) | "Operation Cut 1: output 2: add-on relay is not available (Hook missing)"; not announced: "Operation Cut 1: output 2: workshop-pi has no add-on relay" | greyed | warn only |

- **Send to machine** greys in place with the first that applies (tooltip line 2, sr-only description), in 2.1's one order
  after 7.9's output causes; a refusal the connector gives at Send (its config differs from the copy) shows in the job
  block's failure line as "Not received: " and the same words (1.3), nothing held, nothing sent.
- **Export job file** greys with the words where the table says; the **Output checks** list has the same sentence as a
  line with `TriangleAlert` (the 2.6 pattern), one per operation and cause.
- **A hook an operation switches** adds 7.9's warn line once per output (never once per operation): "Output 2 runs on a
  connector hook: a controller that is not a Curvyo connector ignores it".
- **S2b-C7** has no text in the app: Curvyo puts an operation's hook word between a rapid and a feed, so the refusal meets
  only hand-written files (7.9's "Not received: Line 12: ... cannot stop here").
- **Continue job and the Continue bar** (S2b-C9): 7.9's cause "Output 3: a pin's state cannot be rebuilt" now also stands
  for a restart point after an operation's pin word; a point before the first switch has no cause; a hook is rebuilt,
  nothing to see.
- **A running job** shows nothing new: the operation's switch words are the dwells and markers slice 2 already counts.

### 11.5 The hand switch, wider (S2b-C10, S2b-C11, S2b-C13, S2b-C14)

**A pin row has the control** in 7.4's slot, as its kind: the On/Off strip (digital, `SetOutput` 0 or 100) or the 88 px
level field (analog, named "Light level, percent"). Its look, busy state, retry on a pressed cell, "Unknown" state word
and silent follow of pushes are 7.4's; the value shown is the connector's readout of S2b-C13 (the architect's carrier),
never the press. A member reads the value as text (7.6).

**Greyed in place,** first cause that applies (7.4's look; replaces 7.4 item 4):
1. "LinuxCNC takes no outputs yet";
2. "Update the connector for outputs" (a connector that predates `SetOutput`, 7.4). From 2b nothing more is greyed for
   a connector without the readout of S2b-C13 (restated by ADR 0hq1 decision 10): a pin row, and a row of a paused
   job, show the older connector's own `NotForController` or `Busy` cause as the failure line, and no ask flag is
   built (`Addons.pins` is left out when empty, so it could not be the sign);
3. a hook row: the add-on causes of 7.4 item 3; a pin row on a dialect without pin words: **"mill-grbl writes no M64"**
   (analog: "... writes no M68"), the crate's words with the connector's key;
4. the machine's state, in the Machine controls footer's words: Running **"A job is running"**, Homing **"Homing"**,
   Jogging **"Jogging"**, Framing **"Framing"**, Focusing **"Focus point"**, Pulsing **"Pulse"**, Alarm **"Alarm"**,
   waiting for a local start the footer's waiting text, **"Waiting for the start at the machine"** (`waitingText`); while this app's Resume sets outputs back (11.6) **"Resuming"**
   (another app's Resume is not known here: a press then gets "Not switched: the machine is busy").
   **Not greyed:** no job, Receiving, Ready, Done, and **Paused** (a feed hold and a tool-change hold alike).
   "A job is ready to start" is gone: the connector always took Ready (S2b-C10) **(Proposal)**. S2b-C14 says
   "A job is running" also for an alarm; these notes use "Alarm", the jog pad's word, because no job may be there
   **(Proposal)**.

**Failure lines** under the row (7.4's `AlertLine`, `role="alert"`, until the next press on the row or a push that changes
its value), the cause after "Not switched: ":
- a hook's cause as 7.4 ("Not switched: exit 1", "Not switched: timed out", "Not switched: Connection lost");
- a controller's refusal of a pin word: "Not switched: error:20" (the controller's text as the connector gives it);
- `Busy` with the connector's words (the usual answer in a feed hold of a job whose lines are not all answered): the
  words as sent, **"Not switched: The controller is still taking the job's lines"**; a `Busy` without words (a hook
  call in flight, a state that changed before the answer): **"Not switched: the machine is busy"**;
- `NotForController` from a connector that slipped past cause 2: "Not switched: mill-grbl writes no M64" (the
  connector's words as sent).
The value stays as it was. Nothing shows after a success.

**While paused** the row shows the hand value the readout gives; nothing marks it as "different from the job": Resume sets
the job's value back (11.6) and the control follows silently. No hint text (design-system.md).

### 11.6 Resume after a hand switch (S2b-C12)

- **Resume** (the Machine controls footer and the job block; for a tool-change hold, the button that ends the hold) is busy
  (`LoaderCircle`, `aria-busy`) from the press until the job runs again or the restore fails; the hand switches read
  "Resuming" meanwhile (11.5). On success nothing shows: the Outputs rows take the job's values silently and the pause
  line leaves as it does today.
- **A failed restore** keeps the job paused and replaces the pause line with **"Paused: Relay not set back (exit 1)"**
  (the output's name, 7.3's fallback "Output 2" without one; the cause as the connector gives it: a hook's exit or time
  out, a pin's "error:20"), `TriangleAlert`, the `qg91` 14.6 look. Resume stays enabled and tries again; **Stop** takes the
  safe values (S2b-C8). **No "Resume without relay" here (Proposal):** it would run the job with the hand value, which
  S2b-C12 forbids; it stays only for a hook that failed inside the job (7.9).
- **Stop while paused,** a job end, alarm or link loss: the rows take the safe values silently (7.4's push), pins too.

### 11.7 Keyboard, focus and screen reader

- **Output row:** one Tab stop for the pick (Enter, Space or Down opens; Up, Down, Home, End move; Enter picks; Escape
  closes; the `InlinePickList` rules), then the level field when analog; "On" is no Tab stop. Laser: after
  the last number field, before Reset to material. Mill: after Plunge (Step-down is no Tab stop), before Tabs.
- **Names:** the pick "Output: Relay, On", "Output: Air pump" (the level field follows, "Air pump level, percent"),
  "Output: None", "Output: Output 2, missing"; the rows "Relay, Hook relay", "Light, Pin 3, mill-grbl writes no M62".
- **Pin row hand switch:** 7.10's order and names ("Light, On, pressed"); a greyed cell keeps its Tab stop with the cause
  as `aria-description`.
- **Announced:** only the failure lines ("Not switched: ...", "Paused: Relay not set back (exit 1)" as `role="alert"`)
  and the field refusal "0 to 100". **Never announced:** a pick, a switch done, a push, the restore done, the safe value.
- **Focus never moves** on a push, a cause appearing or the restore; after a pick it returns to the pick's button.

### 11.8 Texts of slice 2b (each at most 70 characters; operation names may wrap)

| Text | Where |
|---|---|
| "Output: None", "Output: Relay", "Output: Output 2", "Output: Output 2 · missing"; "On"; "<name> level, percent"; "0 to 100" | Output row |
| "None"; "Hook relay", "Pin 3"; "Pin 3 · mill-grbl writes no M62"; "Hook relay · LinuxCNC takes no outputs yet"; "Missing"; "Not connected" | Output pick rows |
| "Edit output" | History step |
| "Operation Cut 1: output 3 is a pin and mill-grbl writes no M62" | Send, Export, Output checks |
| "Operation Cut 1 switches output 2, which this machine does not have" | Send, Export, Output checks |
| "Operation Cut 1: output 2: add-on relay is not available (Hook missing)" (wraps), "Operation Cut 1: output 2: workshop-pi has no add-on relay" | Send; Export's warn |
| "Operation Cut 1: LinuxCNC takes no outputs yet" | Send, Export |
| "mill-grbl writes no M64", "mill-grbl writes no M68"; "Homing", "Jogging", "Framing", "Focus point", "Pulse", "Alarm", "Resuming" | hand switch causes |
| "Not switched: the machine is busy", "Not switched: The controller is still taking the job's lines", "Not switched: error:20" | hand switch failure lines |
| "Waiting for the start at the machine" | hand switch cause (waiting for a local start) |
| "No add-on" | Output pick detail of a hook the connector did not announce |
| "Operation Cut 1: the dialect <key> takes no outputs from Curvyo" | Send, Export |
| "Paused: Relay not set back (exit 1)" | pause line after a failed restore |

### 11.9 Design-system rows (land with the build)

- **New row "Operation output (`bkdk` slice 2b)":** the Output line of 11.2 (place on laser and mill, pick plus 88 px value
  slot, "On", the level field, the list's detail, "Edit output"), the missing look of 11.3, the names of 11.7.
- **"Outputs group (`bkdk` slice 2)":** a pin row has the hand switch; the state causes of 11.5 (Paused and Ready not
  greyed; "A job is ready to start" removed); the failure words of 11.5.
- **"Send to machine button (`0125`)":** the operation causes of 11.4 after the output causes.
- **"Machine add-ons (`qg91` slice 4)":** unchanged except that the Air flow block may now be followed by the Output line.
- **Machine controls footer / job block:** Resume busy while outputs are set back; "Paused: <output> not set back
  (<cause>)" with Resume enabled and no "Resume without".

### 11.10 Tester checklist (slice 2b, no hardware; S2b-C15)

Setup from the guide's section "Outputs from operations": the connector with `--hooks-dir` on the fixture hooks, the
outputs Air pump (1), Relay (2, hook `relay`) and Light (3, pin 3); the fixture's file and the virtual GRBL's log open.
1. A laser page: the Output line under the number fields, "Output: None". Open it: None, "Air pump · Hook air", "Relay ·
   Hook relay", "Light · Pin 3 · laser-grbl writes no M62". Pick Relay: "Output: Relay", "On"; History "Edit output"; no
   notice. Pick Air pump: the level field shows 100; type 120: "0 to 100", nothing stored.
2. (a) Cut 1 with Relay, Cut 2 without, Send: `relay set 100` before Cut 1's moves, `relay set 0` after them, none around
   Cut 2; the log shows `G4 P0`, no marker.
3. Pick Light on Cut 1 on the GRBL key: Send and Export greyed "Operation Cut 1: output 3 is a pin and laser-grbl writes no
   M62", the same line in the Output checks.
4. (b) Key `laser-grblhal`: `M62 P3` before and `M63 P3` after Cut 1's moves.
5. (c) A mill page: the line after Step-down; the same as 2 and 4 on the CNC virtual GRBL and the grblHAL key.
6. Delete output 2 in the Outputs group: Cut 1 reads "Output: Output 2 · missing" in the invalid look; Send greyed
   "Operation Cut 1 switches output 2, which this machine does not have"; pick None: the line is normal.
7. (d) Pause inside Cut 1: the Relay and Light switches are enabled; Relay Off: `relay set 0`; Light On: the pin's word in
   the log. Resume: busy, then `relay set 100` and the pin's job value first, then the job goes on; the rows read the job's
   values, no notice.
8. Pause again, Relay Off, rename the `relay` hook's file, Resume: "Paused: Relay not set back (Hook missing)" or the
   fixture's cause, the job stays paused, no "Resume without relay"; Stop.
9. (e) Stop in the middle of Cut 1: Relay reads Off, Light Off, no notice.
10. While running: every switch greyed "A job is running"; during Home "Homing"; in an alarm "Alarm".
11. Keyboard only: Tab reaches the Output pick after the last number, Enter opens, Down, Enter picks, the focus is back on
    the pick; a reader hears "Output: Relay, On".
