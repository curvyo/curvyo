# UX notes: Canonical machine interface (`bkdk`), slices 1 and 1b

ux-engineer, 2026-12-23, fifth pass (the customer's answers of 2026-12-23 applied: Frage fssz C, hcqq B, 0wpc B,
7c26 A, 0faj, js0z A, 2xpa B, vg4t B; Frage 9xh5 C, 2026-12-24). Sixth pass 2026-12-25: review of the step 6 build;
section 1 gained the words the build needs (Unlock, the Jog toggle and the Machine pane on LinuxCNC, the refused Send
job..., the `NAK` lines, the wait line's number, a stop at a tool change), each marked where it is new. Seventh pass 2026-12-26: section 2 follows the slice 1b build where it differs by
decision (each such place says "built 2026-12-26"), and section 5's rows are in `docs/design-system.md`. These notes cover slice 1 (S1-C1 to S1-C42) and slice 1b (S1b-C1 to S1b-C31) of
[specification.md](specification.md) in the product owner's restated revision of 2026-12-23 (Status Ready). Slices 2
to 5 get notes when they are scheduled. Everything marked **(Proposal)** is vetoable at the demo. Light theme only.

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
customer's questions are the spec's (Frage fssz, 9xh5, hcqq, 0wpc, 7c26, 0faj, js0z, 2xpa, vg4t), referred to here as
`Frage <id>` (CLAUDE.md §1). Section 4 lists the answers and the texts they select; all are answered.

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
