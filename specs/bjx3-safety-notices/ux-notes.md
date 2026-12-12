# bjx3 Safety notices: UX notes

ux-engineer, 2026-12-09. Written from `specification.md` (Fragen hrfc B and 0mzd A answered; 6aa3, gnxz and cqw4 at their defaults A), `specs/0134-send-and-start` (the armed Send press), `specs/0118-machine-control/ux-notes.md` (Machine controls, the Frame row W28 to W38, member and owner starts), `docs/design-system.md` ("Interaction conventions": Inline confirm and its Start variant, Armed action, No notice after a success, No operating tips), and the built `OutputGroup.tsx`, `SendToMachine.tsx`, `sendArm.ts`, `MachineControls.tsx`, `FrameRow.tsx`, `MachinesTab.tsx` and `MachineBody.tsx` (`SwitchField`).

Customer rules applied:
- concise, readable as a checklist, the most important at a glance, English only;
- in the side panel, confirmed there: no dialog, no toast, no tooltip;
- no success notice after Confirm or the tick;
- permit over refuse: the notice never changes the job or what is sent, and a maker who ticked it away starts exactly as today.

**Numbering.** The spec's criteria use `SN`. The decisions here are **SU1 to SU17** (section 9) and the mismatches **SUX1 to SUX9** (section 10). Items marked (Proposal) are vetoable at the demo.

**No new token and no new glyph** (`TriangleAlert` is the warning glyph of the checks). One new block, the **safety checklist**, is the Inline confirm's Start variant with a list and a tick in it.

## 0. What is reused

| Part | Reused from | Change |
|---|---|---|
| Block replacing the pressed control; Cancel 76 px plus the action 160 px in the accent look; Cancel focused; 400 ms guard; repeated keydown ignored | design system "Inline confirm", Start variant (`0118` 2e, Restart from line) | holds the checklist and a tick; no timeout |
| Disarm triggers: job changed, Send no longer pressable, a start no longer possible | `sendArm.ts` `armEnds`, the Start variant's status rule | close the checklist |
| Inline form frame (1 px `--toolbar-icon` at 25 %, `rounded-[5px]`, 8 px padding) | "Document formats library", Add form | the block's frame |
| 14 px checkbox with a 12 px label | `checkbox.tsx` ("Keep the content", the Move chip's "Copy") | "Don't show this again" |
| Machines tab switch (`ToggleButton`, icon and label, pressed) | `SwitchField` in `MachineBody.tsx` | "Show before starting" |
| Disclosure chevron | machine row chevron (`ChevronRight` / `ChevronDown` 12 px, `aria-expanded`) | the read-only text |

## 1. The checklist block (criteria 1, 2, 9, 10, 12)

### 1.1 Look (SU1)

The block uses the inline form frame: 1 px `--toolbar-icon` at 25 % border, `rounded-[5px]`, 8 px padding, ground `--panel-bg`. It is full width (the Output group's width). There is no red and no tinted ground: it is not an error and nothing is armed destructively.

Top to bottom:

| Part | Look |
|---|---|
| **Heading** | `TriangleAlert` 16 px in ink, 4 px, **"Laser safety"** (or "CNC safety"), 14 px semibold `--toolbar-icon`; `<h3>`, the group's name |
| 8 px | |
| **Hazard lines** | a `<ul>`, 4 px between items; each item 12 px / 16 px in `--toolbar-icon`: the **hazard word** semibold with its period, a space, then the imperative text; no bullets, no icons |
| 8 px, a 1 px divider (`--toolbar-icon` at 25 %), 8 px | |
| **Emergency stop line** | 12 px / 16 px `--toolbar-icon`: "The Stop in the app does not replace the emergency stop on the machine." |
| 4 px | |
| **Responsibility line** | 12 px / 16 px `--panel-muted-fg`: the customer's sentence (section 6), verbatim |
| 8 px | |
| **Tick** | 14 px checkbox and its 12 px label **"Don't show this again"**, unchecked on every open |
| 8 px | |
| **Buttons** | **Cancel** 76 px (outline button, no glyph) at the left, 8 px, **"Confirm and start"** **142 px** in the Start variant's accent look (1 px `--armed-accent` border and label on white; hover, focus or press fill it with a white label), 28 px high. **Amended 2026-12-12:** the block's inner width is 226 px (244 minus the 2 px border and 16 px padding), so 76 + 8 + 160 did not fit; the built Cancel with its `X` glyph is about 90 px and leaves the action about 127 px. Cancel loses the glyph and is fixed at 76 px; the action fills the rest, 142 px. Every action label in this block has at most 17 characters at 12 px ("Confirm and start", "Confirm and pulse", about 124 px with padding) |

- **Hazard word on every line (SU2):** the semibold first word is what the eye scans down. Each line is one or two short imperatives.
- **No consequence lines:** the hazard word names the danger, and the imperative says what to do. This is the customer's "checklist" (SUX2).

### 1.2 Fit (criterion 9)

- **Superseded by section 16 (2026-12-12):** the inner width is 226 px, not 244; build from section 16's numbers.
- **Measured from the texts of section 6** at the 244 px Output group width, about 36 characters per 12 px line:
  - laser: 8 hazard lines of 2 visual lines each (the eighth, Plastics, added by Frage zbq9 B); the fixed lines 2 + 6; the frame, heading, tick and buttons about 150 px; in all about **560 px**;
  - CNC: about **560 px**.
- **At 1080 px screen height** the panel body is about 950 px, so the whole block shows without scrolling once it is scrolled into view (SU4). At 800 × 600 it scrolls, which the spec accepts (criterion 9 names 1080 px).
- **A text test fails** above 8 hazard lines or above 70 characters per hazard line (section 6). The two fixed lines are exempt: they stay verbatim.
- **Measured per family at the 226 px inner width (2026-12-12; section 16):** laser and CNC are the tallest, about 555 px; plotter about 485 px.

## 2. Where it shows: the Send press in the Output group (slice 1; criteria 1 to 6)

### 2.1 Placement (SU3)

- **The press:** on a laser page with a paired connector, while the family's notice is not ticked away, the press of **Send to machine** that today *arms* (the next press would send and start, `0134`) instead **replaces the Output group's last row**, the Export job file and Send to machine row, with the checklist block, in the same frame.
  - This is the Inline confirm's rule, "the control that was pressed is replaced in place by a block".
  - The Total and the checks above stay.
  - There is no arming of the Send button in between: the block is the armed state.
- **Scroll (SU4):** the Output group is the end of a long Operations tab. In the frame it opens, the block is scrolled into view with its **top** at the top of the visible body, when the whole block fits there; otherwise its heading goes to the top.
  - Scrolling is instant, with no smooth scroll under `prefers-reduced-motion`.
- **Focus:** goes to **Cancel**, the Start variant's rule, also after a mouse press, because the button that had it is gone.
  - The block is `role="group"` with `aria-labelledby` the heading. A screen reader entering it reads "Laser safety, group", and the list reads in order as plain text (criterion 10).
  - Tab order inside: tick, Cancel, Confirm and start. Shift+Tab from Cancel reaches the tick.

### 2.2 Confirm (criterion 2)

- **"Confirm and start"** sends and starts the job in one action, as the second `0134` press does.
  - The block closes, and the Export and Send row comes back in the same frame with Send busy (`LoaderCircle`).
  - Keyboard focus goes to Send. A mouse press returns the focus to the canvas, as the built press does.
- **Guard:** a press within 400 ms of the block opening is ignored, so a double press on Send never confirms unread. A held key never confirms (`ignoredKey`).
- **The tick** is stored only on Confirm: ticked means hidden from now on for this family on this device (section 4). Cancel with the tick set stores nothing.
- **No notice, no toast, no status line** after Confirm (criterion 12). The job's start is the feedback.

### 2.3 Close without sending (criterion 3; SU5)

The block closes, the row comes back and **nothing is sent**, on:
- **Cancel;**
- **Escape** anywhere in the block;
- **a pointer press outside the block** (the block is the `ARM_ZONE`, so the tick, the text and the buttons do not close it);
- **focus leaving the block:** the group is `tabIndex={-1}`, so a press on its text or heading keeps the focus inside it. Only a blur whose `relatedTarget` is outside the block closes it;
- **the job changing** (`armEnds`: another page, an edit that changes the job);
- **Send no longer being pressable:** the connection drops, another app starts a job, the status says a start is impossible.

After a close, the focus goes to Send for a keyboard close and stays where the pointer went for a press outside.

**No timeout.** The 4 s disarm of `0134` does not run while the block shows: eight lines are not read in 4 s (SUX1).

### 2.4 States

| State | What the Send press does |
|---|---|
| Notice not ticked, the press would start | opens the block (2.1) |
| Ticked for this family and this text version | arms and starts exactly as `0134` (criterion 5) |
| Confirmed without the tick last time | opens the block again (criterion 6) |
| The press only sends (a job is held, nothing starts) | sends as today, no block (criterion 4) |
| Send disabled (no connector, busy, browser build) | as today; no block |
| Export job file | never shows the block (nothing moves) |

## 3. Slice 2: Machine controls Start, Frame and the focus pulse (criteria 16 to 20)

### 3.1 Start in the Machine controls footer (SU6)

- **The press:** the footer's **Start** (and "Start <job name>", which takes the first waiting job) opens the same block, with its confirm labelled **"Confirm and start"**.
- **Placement:** in the footer the block **grows upward directly above the toolbar** and does not replace it. The Inline confirm's footer rule says a block in a bottom-anchored footer grows upward, and replacing the toolbar would hide **Stop**.
  - Start shows the accent armed look and `aria-expanded="true"` while the block is open.
- **Behaviour:** focus, Tab order, guard and closing as in 2.1 to 2.3.
  - A second press on Start while the block is open is ignored within 400 ms and closes the block after it (a disclosure press).
- **Covered starts:** this is the Start that follows a held send (criterion 16) and a Resume after a **Stop**.
  - A **Resume after a Pause** shows nothing, because the job was already confirmed (criterion 17).

### 3.2 Frame (criterion 18; SU7; SUX3)

- **No Frame shows the checklist:** today Frame runs with the laser off (`FrameRow.tsx`, `0118` Frage 310), and a **CNC Frame** (`controls="cnc"`) moves with the spindle off.
- A laser-on Frame waits for `0140`.

### 3.3 Which app shows it (criterion 19; SU8; SUX7)

The checklist shows in the app whose press is the **last press in an app before the machine moves**:
- the maker's own start press (Send and start, Start, a Focus point press with the pulse on, 3.4);
- an owner's **"Confirm start"** of a member's request (`0128` V14, `0118` W36);
- **not** a member's request press, because it moves nothing until the owner confirms;
- with `--require-local-start` the app's press still shows it, because Enter at the machine is outside the app.

### 3.4 The focus pulse (criterion 20; SU17)

- **When:** a canvas press in Focus point mode (`0118` W58) on a laser page whose profile has **Focus pulse** on, while the laser notice is not ticked away. With Focus pulse off the press only moves the head with the laser off and shows nothing, as a Frame.
- **Placement:** the press opens the same block, tick included, in the Machine controls footer, growing upward directly above the toolbar as the Start's (3.1), so Stop stays visible. Nothing moves yet; the target ring (`0118` W59) shows at the pressed point while the block is open.
- **Confirm:** the button reads **"Confirm and pulse"**, 160 px in the Start variant's accent look, right of Cancel. Confirming sends that press's Go to point and its pulse as `0118` criterion 35 does; the block closes and the state line reads "Focus point", then "Pulse".
- **Once per mode (Proposal):** further presses in the same Focus point mode run without the block until the mode ends (`0118` W56); the next mode shows it again unless the notice is ticked away.
- **Close without moving:** Cancel, Escape, a pointer press outside the block (a canvas press then only closes it and sends no Go to point), focus leaving, and every end of the mode; the target ring goes. After Cancel, Escape or a press outside the mode stays on.
- **Focus and guard:** focus goes to Cancel; the 400 ms guard and the held-key rule of 2.2 apply. After Confirm or a close the focus returns to the canvas, where the next press is.
- **Member:** has no Focus point (`0118` W63), so the pulse never shows the block in a member's app.

## 4. The tick and its storage (criteria 5 to 8, 11)

- **Scope:** per machine family and per app install, in this device's local settings (next to `machinesTabMemory.ts`). It is never in the `.curvyo` file and never in the library (criterion 8). The tick holds for every laser machine and leaves CNC untouched (criterion 7).
- **Stored with the text version** of the family's checklist. A newer text version shows the block once more with the tick unchecked (criterion 11).
- **No notice** on storing (criterion 12).

## 5. Bring them back: the Machines tab (slice 1; criteria 13, 14; Frage cqw4 A; SU9, SU10)

- **Where:** the end of the Machines tab, after the machine list (`MachinesTab.tsx`, after the `<ul>`): 16 px, then a section `aria-label="Safety notices"` with the `SECTION_HEADING` **"Safety notices"**.
  - It is part of the tab's one scroll area, with no fold of its own.
- **One block per family with a text:** Laser in slice 1, CNC from slice 3, Plotter from slice 4, in the fixed order of section 15.3 (Laser, CNC, Plotter). Each has two lines:
  1. a 28 px row: the disclosure chevron (`ChevronRight` / `ChevronDown` 12 px, `aria-expanded`, name "Laser safety notice"), the family's kind glyph 12 px muted, the family word **"Laser"** 14 px;
  2. the **`ToggleButton`** `TriangleAlert` **"Show before starting"**, 228 px, pressed while the notice shows (`SwitchField`'s look). Its name is "Show laser safety notice before starting".
- **Switch:**
  - On removes the stored tick, so the next start shows the block (criterion 14).
  - Off stores the tick for the current text version: the same act as the block's tick, permitted here too.
  - It is a local setting, not an undo step, with no notice.
  - A tick for an older text version shows the switch **on**.
- **Unfolded:** the chevron shows the family's checklist read-only under the row, the same block of section 1 **without** the tick and the buttons. The open state is kept with the tab's open rows (`machinesTabMemory.ts`) and starts folded.
- **No connector needed:** the section shows on every build and with no machine. With no machine of a family, its block is still listed, because the notice is per family.

## 6. The texts (English; proposal for the product owner and the customer; SU11)

Each hazard line is at most 70 characters, hazard word included. The two fixed lines (6.3) are exempt, because they are kept verbatim. Lines are ordered by severity: the first two lines of each list are the ones a glance must catch. Each list has at most 8 hazard lines, and the two fixed lines below the divider are not counted.

### 6.1 Laser: heading "Laser safety" (8 hazard lines)

1. **Beam.** Never look into the beam or its reflections.
2. **Glasses.** Wear glasses rated for your laser, also when framing.
3. **Lid.** Keep covers and the lid closed while it runs.
4. **Fire.** Never leave it running. Stop at the first flame.
5. **Extinguisher.** Keep an extinguisher or fire blanket within reach.
6. **Fumes.** Run extraction for the whole job. Do not breathe the fumes.
7. **Materials.** Never cut PVC, vinyl or PTFE. If unsure, do not cut.
8. **Plastics.** ABS, PC, foam, CFRP only if approved for your machine.

### 6.2 CNC milling: heading "CNC safety" (8 hazard lines)

1. **Spindle.** Never reach in while it turns.
2. **Tools.** Change tools only at standstill, with the drive secured.
3. **Clothing.** No gloves, loose sleeves or jewellery. Tie back long hair.
4. **Clamping.** Clamp work and tool firmly. Check zero, travel and feeds.
5. **Protection.** Safety glasses, hearing protection, cover closed.
6. **Dust.** Run extraction. Do not breathe the dust.
7. **Fire.** Never leave it running. Keep dust cleaned away.
8. **Materials.** Mill only what machine and tool are approved for.

### 6.3 Fixed lines, both lists, below the divider (verbatim)

- "The Stop in the app does not replace the emergency stop on the machine."
- "You operate the machine at your own responsibility. These notices are a reminder, not a complete safety instruction; follow the manufacturer's manual and the rules that apply to you." (Frage 0mzd A. It is the customer's legal wording, so it is not shortened here.)

### 6.4 What the condensation leaves out of the spec's examples (for the product owner; SUX8)

- **Laser:**
  - all consequence lines ("Causes permanent eye and skin damage…");
  - (ABS, polycarbonate, foam and CFRP approval is now line 8, Plastics; only GFRP is not named);
  - "unknown materials or coatings, or flammable or explosive ones" and "This list is not complete" (both folded into "If unsure, do not cut").
- **CNC:**
  - the consequence lines;
  - "Keep an emergency stop within reach" (the fixed emergency-stop line stands for it);
  - Noise as its own hazard (folded into Protection);
  - "Apply extra measures for the material (MDF, composites)".
- **Answered (Frage zbq9 B, customer 2026-12-10):** the condensed lists stand and the laser list takes line 8, Plastics. The laser list has no free slot left; a further line needs another dropped (8 at most).

## 7. Keyboard and screen reader (criterion 10)

- **Group:** `role="group"`, named by the heading. The hazard list is a `<ul>` read in order.
- **Accessible names:**
  - the tick: "Don't show this again";
  - Confirm: "Confirm and start" (slice 2 also "Confirm and pulse");
  - Cancel: "Cancel".
- **Keys:** Escape closes the block and stops its propagation, so `panelHandlesEscape` does not also send the focus to the canvas. Enter or Space on Confirm confirms after the guard. Space toggles the tick.
- **Not announced:** opening is not a live-region announcement. The focus moving into the group reads its name.
- **No new shortcut.**

## 8. Texts of the controls (each at most 70 characters; the fixed lines of 6.3 are exempt)

| Text | Where |
|---|---|
| "Laser safety", "CNC safety" | block headings |
| section 6 | hazard lines and the verbatim fixed lines |
| "Don't show this again" | tick |
| "Cancel", "Confirm and start", "Confirm and pulse" | buttons |
| "Safety notices"; "Laser", "CNC"; "Laser safety notice" | Machines tab section, family rows, chevron name |
| "Show before starting"; "Show laser safety notice before starting" | switch label; its name |

## 9. Decisions for veto (Proposal)

- **SU1** The checklist block uses the inline form frame with no red, a heading with `TriangleAlert`, the hazard lines, a divider, the two fixed lines, the tick and Cancel / "Confirm and start".
- **SU2** One line per hazard: a semibold hazard word plus one or two imperatives, with no consequence lines.
- **SU3** In the Output group the block replaces the Export and Send row at the press that would arm; there is no armed Send in between.
- **SU4** The block scrolls into view with its top at the top of the panel body; focus goes to Cancel.
- **SU5** No timeout while the block shows; it closes on Cancel, Escape, a press outside, focus leaving, a job change or Send no longer pressable.
- **SU6** In the Machine controls footer the block grows upward above the toolbar, so Stop stays visible.
- **SU7** No Frame shows the checklist; a laser-on Frame waits for `0140`.
- **SU8** It shows in the app whose press is the last before motion: own starts and an owner's Confirm start, never a member's request.
- **SU9** The Machines tab's Safety notices section sits after the machine list, with one block per family: a disclosure with the read-only text and a "Show before starting" `ToggleButton`.
- **SU10** The switch also turns a notice off (the same as the tick).
- **SU11** The texts of section 6.
- **SU12** The tick is unchecked on every open and stored only on Confirm.
- **SU13** After Confirm, keyboard focus goes to Send; a mouse confirm returns the focus to the canvas.
- **SU14** (withdrawn: the laser-on Frame waits for `0140`)
- **SU15** The responsibility line is muted and the emergency-stop line is in ink.
- **SU16** No colour or tinted ground on the block.
- **SU17** A Focus point press with the pulse on opens the block above the Machine controls toolbar with "Confirm and pulse"; one confirmation covers the rest of that Focus point mode.

## 10. Mismatches for the product owner

- **SUX1 (criterion 3, "or the arming time passes"):** a checklist cannot be read in the 4 s arming time. Default SU5: no timeout while the checklist shows; strike "or the arming time passes" and add "a pointer press outside, the job changing or Send no longer being possible".
- **SUX2 (criterion 1, criterion 9, the Design "Style" bullet, the Tests bullet "every hazard has a consequence line and 2 to 4 lines"):** the customer asked for a checklist read at a glance. Default SU2 and section 6:
  - criterion 1 names "the laser checklist (section 6.1)" instead of "four hazards with the lines above";
  - criterion 9 and the test read "each line starts with a hazard word, at most 70 characters; at most 8 hazard lines per family; the two fixed lines below";
  - the spec's "Proposed texts" become section 6's.
- **SUX3 (spec slice 2, "Frame with the laser on"; Frage hrfc B):** no laser-on Frame exists (`0118` Frage 310: laser off; frame power is `0140`, Draft). Default SU7: the laser-on Frame and "Frame covers the Start" wait for `0140`; slice 2 builds the Machine controls Start and the focus pulse, and the Machines tab switch is slice 1. A CNC Frame shows nothing (criterion 18).
- **SUX4 (criterion 4, "it is shown at the start that follows"):** that start is the Machine controls Start, which is slice 2. Default: criterion 4 in slice 1 tests only that a send-only press shows nothing; the following start moves to slice 2 (criterion 16).
- **SUX5 (Design "Where", "replacing the Start row's armed state … the armed press shows the checklist"):** default SU3: the press that would arm opens the block in place of the Export and Send row, and Send is not armed in between. In the footer the block sits above the toolbar (SU6).
- **SUX6 (Design "Confirm" and criterion 14, "the switch"):** the spec names a switch that only turns notices back on. Default SU10: the same switch also turns them off.
- **SUX7 (not in the spec):** which app shows the checklist when a member requests and an owner confirms, and with `--require-local-start`. Default SU8.
- **SUX8 (spec "Proposed texts"):** section 6 condenses the examples. Answered by the customer 2026-12-10 (Frage zbq9 B): accepted, plus the Plastics line; the remaining dropped points are in 6.4.
- **SUX9 (spec "UX notes"):** point the spec to this file.

## 11. Follow-ups outside this file (for the lead)

- **`docs/design-system.md` at acceptance:** the "Inline confirm" row gains a **Checklist variant**: the frame, the list, the tick, the Start variant's buttons, no timeout and the close triggers of 2.3; the Machines tab gains a row "Safety notices (`bjx3`)".
- **Customer:** section 6 is the product owner's and UX's condensation of his examples. The lead puts the final wording to him at the demo; the responsibility line stays his.

## 12. Implementer checklist

- `SafetyChecklist` component: the block of 1.1, data-driven texts with a version per family, read-only mode for the Machines tab.
- `OutputGroup`: on the arming press with the notice due, render the block in place of the Export and Send row:
  - scroll into view, focus Cancel;
  - the 400 ms guard, the close triggers, no timeout;
  - Confirm runs the built armed path (`sendPress` with `armed: true` over a fresh status, `0134` P4), so a job that became held while the checklist was read is only sent, not started.
- The `sendPress` / `armEnds` logic gains the "notice due" input; a ticked family keeps today's path.
- Local settings for the tick with its version; a test reads the project file and the library for its absence.
- The Machines tab section with the disclosure and the switch (slice 1).
- Slice 2: footer variant above the toolbar for Start and the focus pulse ("Confirm and pulse", once per Focus point mode); Frame waits for `0140`.

---

Sections 13 to 19: slices 2 to 4 (criteria 16 to 38), ux-engineer, 2026-12-12. Checked against the built `SafetyChecklist.tsx` (`SafetyBlock`, `X`-glyph Cancel, `flex-1` action), `SafetyNoticesView.tsx`, `MachinesTab.tsx` (notices taken from the sections, which sort the active page's family first), `MachineControls.tsx` (`shrink-0` footer: heading, warnings, `JobBlock`, `JobList`, `JogPad`, `FrameRow`, `Toolbar`; `controls` "full", "cnc", "job"), `curvyo-editor-wasm/src/session/machines/mod.rs` (`Family::ALL` = Laser, Plotter, Embroidery, CNC) and the design system's Start variant. Section 3 stays valid; these sections add what it left open. Decisions continue as **SU18 to SU30**, mismatches as **SUX10 to SUX15**.

## 13. Slice 2: the footer variant (criteria 16 to 24)

### 13.1 Presses that open it (criteria 16, 19, 22)

| Press (Machine controls footer, an app of the owner or a maker without members) | Block | Action label |
|---|---|---|
| **Start**, also "Start <job name>" (first waiting job) and the Start after a held send | above the toolbar (3.1) | "Confirm and start" |
| An owner's **Confirm start** of a member's request | above the toolbar | "Confirm and start" |
| Start after a **Stop** | above the toolbar | "Confirm and start" |
| **Restart from line** (Job list) | one block in the Job list row's place (13.3) | "Confirm and start" |
| A Focus point press with the profile's pulse on | above the toolbar (3.4) | "Confirm and pulse" |

No block: Resume after a Pause, a tool-change hold's Resume, Frame, Jog, Home, Go to point without the pulse, Confirm home, a member's request press, Send job... (it only sends).

### 13.2 Room in the footer at 1080 px (criteria 16, 21; SU18, SU19)

- **Order bottom to top** while the block shows: toolbar (unchanged, Stop always in view), **the block**, the Job list, the job block, warnings, heading.
- **What gives way while the block shows (SU18):**
  - the **jog pad** is not rendered; its toggle keeps its pressed state and the pad returns when the block closes;
  - the **Frame row** is not rendered (framing during a start confirmation would be a press outside; it returns on close);
  - the **Job list** shows at most two waiting rows, as while the Restart confirm is open.
- **Budget at 1080 px** (panel body about 950 px): heading and divider about 30, job block about 60, Job list header and two rows about 116, block about 555 (laser, CNC) plus 8, toolbar 28, padding 12, gaps about 40: about **850 px**, so the block shows whole with Stop in view.
- **Smaller windows (SU19):** the footer never grows past the panel. The block's hazard list takes `max-height` = what is left with the toolbar in view and scrolls inside (the only scroll); the heading, the two fixed lines, the tick and the buttons stay in view. At 1080 px and more it never scrolls.
- **Focus pulse while another tab shows:** the press brings the panel body and the Operations tab into view first (as an Inline check raised by a chord shows its tab), then opens the block.

### 13.3 Restart from line with the notice due (criterion 22; SU20)

- **One block, one press:** the built Restart confirm (Start variant, in the Job list row's place under the header) becomes the checklist block. There is no second confirm.
- **Top to bottom:** the Restart sentence **"Restart <name> from line <n> of <total>?"** 12 px ink (the built text, middle-cut name), 8 px, then the checklist of 1.1 from its heading down.
- **Action:** **"Confirm and start"** (142 px). "Restart from line 12,345" does not fit 142 px at 12 px, and the sentence above names the line. Accessible name "Confirm and start from line 1,234" (the visible label first).
- **Group name:** `aria-labelledby` the sentence and the heading ("Restart Box.gcode from line 1,234 of 9,876? Laser safety").
- **Accepted:** as built, the focus goes to Stop; the state line reads "Moving to line <n>".
- **Ticked away:** the built Restart confirm, unchanged.

### 13.4 Focus pulse details (criteria 20, 23, 24)

Section 3.4 holds. Added:
- **Once per mode:** a confirmed mode is remembered in memory only, per mode instance; leaving the mode (Escape, another tool, a page change, a connection change, Stop) forgets it.
- **Cancel, Escape or a press outside:** no Go to point and no pulse; the mode stays on; the next canvas press opens the block again.
- **Pulse off in the profile:** no block (criterion 23).

### 13.5 Keyboard (criterion 24; SU21)

- The built Tab order of slice 1 holds for every variant: **tick, Cancel, Confirm**. Focus starts on Cancel; Tab reaches Confirm; Shift+Tab from Cancel reaches the tick. Tab past Confirm leaves the block and closes it (focus leaving, 2.3).
- Accessible names: "Confirm and start", "Confirm and pulse", "Confirm and start from line <n>".

## 14. Slice 3: CNC (criteria 25 to 31)

- **Text:** heading **"CNC safety"**, the 8 lines of 6.2 and the two fixed lines, verbatim; the same block (1.1).
- **Presses:** the CNC page's Output group Send press that would start (the slice 1 placement, 2.1) and the Start of the CNC controls (`controls="cnc"`: Start / Resume, Pause, Stop), with the footer rules of 13.2.
- **No block:** CNC Frame, a probe, a tool-change hold's Resume, Jog, Home, Go to point (criterion 28).
- **Tick:** its own family key; the laser's tick does not hide it and the reverse (criterion 27).

## 15. Slice 4: plotter, embroidery and the Machines tab order (criteria 32 to 38)

### 15.1 Plotter (criteria 32, 33, 36, 38)

- **Text:** heading **"Plotter safety"**, the six lines of the spec's Plotter text and the two fixed lines, verbatim; the same block.
- **Presses:** the plotter page's Output group Send press that would start, and the Start of the job controls (`controls="job"`: Start / Resume, Pause, Stop), with 13.2.
- **No block:** Frame, Jog, Home, a tool-change Resume.
- **Browser build:** the same presses (criterion 38).

### 15.2 Embroidery (criterion 35; Frage 9qv9 default A)

Nothing is built: no text, no block, no Machines tab row.

### 15.3 Order of the Machines tab's Safety notices (criteria 29, 34; SU22)

- **Fixed order Laser, CNC, Plotter** (the slice order; criterion 34 "Plotter after CNC", criterion 29 Laser before CNC). It does **not** follow the machine list's "active page's family first" sort: rows that move with the page read as restless.
- **Listed:** each family that has a text and whose process is enabled (a disabled family has no machines and no pages, so its notice could not show).
- Each row as section 5: chevron, kind glyph, family word ("Laser", "Plotter", "CNC"), the "Show before starting" switch named "Show plotter safety notice before starting", the read-only text.

## 16. Fit per family (criterion 9, 29; measured estimate)

At the 226 px inner width, 12 px / 16 px text, about 35 characters per line; frame 18, heading 20 + 8, list, divider 17, emergency-stop line 48 (3 lines), 4, responsibility line 96 (6 lines), tick 8 + 16, buttons 8 + 28:

| Family | Hazard lines | Visual lines | List | Block |
|---|---|---|---|---|
| Laser | 8 | 16 | 284 px | **about 555 px** |
| CNC | 8 | 16 | 284 px | **about 555 px** |
| Plotter | 6 | 12 to 14 ("Carriage" and "Supervision" may take 3) | 212 to 244 px | about 485 to 515 px |

- **The tallest is laser and CNC, not plotter.** Every family fits the Output group at 1080 px without scrolling, and the footer by 13.2.
- The Restart variant adds its sentence, about 40 px.
- The UX review measures the built blocks and states the numbers (criterion 29).

## 17. Texts of slices 2 to 4

| Text | Where |
|---|---|
| "CNC safety", "Plotter safety" | headings |
| the spec's CNC and Plotter texts, the fixed lines | verbatim |
| "Confirm and start", "Confirm and pulse"; "Confirm and start from line <n>" | action; restart name |
| "Restart <name> from line <n> of <total>?" | Restart variant sentence (built) |
| "Plotter", "CNC"; "Plotter safety notice", "CNC safety notice"; "Show plotter safety notice before starting", "Show CNC safety notice before starting" | Machines tab rows |

## 18. Decisions for veto (Proposal), slices 2 to 4

- **SU18** While the block shows in the footer, the jog pad and the Frame row are not rendered and the Job list shows two waiting rows.
- **SU19** Below 1080 px the hazard list scrolls inside the block; the toolbar never leaves view.
- **SU20** Restart from line with the notice due is one block: the Restart sentence above the checklist, action "Confirm and start".
- **SU21** Tab order tick, Cancel, Confirm in every variant, focus starting on Cancel.
- **SU22** The Machines tab lists notices in the fixed order Laser, CNC, Plotter, enabled families only.
- **SU23** Cancel is 76 px without a glyph; the action fills 142 px; action labels at most 17 characters.
- **SU24** A Focus point press on another tab first shows the Operations tab.
- **SU25** The "once per mode" memory is never stored.
- **SU26** No Embroidery text, block or row (Frage 9qv9 A).
- **SU27** CNC and plotter use the laser's block, rules and footer variant unchanged.
- **SU28** An owner's Confirm start opens the block with "Confirm and start".
- **SU29** No notice, toast or status line after any confirm, in every family.
- **SU30** Every family's tick is its own key in `curvyo.safety-notices`; a damaged value shows every family's notice.

## 19. Mismatches, slices 2 to 4

- **SUX10 (1.1 and the design system, "Cancel 76 px, action 160 px"):** 76 + 8 + 160 = 244 px does not fit the 226 px inner width. Amended in 1.1 and in the design system's Checklist variant: Cancel 76, action 142 (SU23).
- **SUX11 (criterion 24, "Tab order Cancel, tick, Confirm"):** the built slice 1 order is tick, Cancel, Confirm (focus starting on Cancel), which also follows the visual order. Wording fixed in the spec (SU21).
- **SUX12 (criteria 29 and 34):** the machine list sorts the active page's family first (`Family::ALL` is Laser, Plotter, Embroidery, CNC), so "the machines list's family order" of 29 would move the rows with the page; 34 says "Plotter after CNC". Default SU22, Laser, CNC, Plotter, which satisfies both; criterion 29 gained "(fixed, not active-first)" in the spec.
- **SUX13 (criterion 22):** Restart from line already has its own confirm; two confirms in a row is not stated. Default SU20.
- **SUX14 (lead's brief, "longest text Plotter 6 lines"):** by measurement laser and CNC (8 lines, about 555 px) are taller than plotter (about 485 to 515 px). The fit check runs against laser and CNC.
- **SUX15 (spec Plotter text, line 3 "Fixing. Fix it flat."):** "it" is the material here but the machine in "while it runs" on the same line. For the customer at the demo (Frage 9qv9): "Fixing. Fix the material flat. Never pull or hold it while it runs." (67 characters). Not changed here: the texts are the customer's.

## 20. Implementer checklist, slices 2 to 4

- `SafetyChecklist`: Cancel 76 px without the glyph, action `flex-1` (142 px); an `action` label prop ("Confirm and start", "Confirm and pulse") and an optional sentence above the heading (Restart).
- `MachineControls`: the footer variant above the toolbar for Start, Confirm start, Start after Stop and the focus pulse; jog pad and Frame row not rendered and the Job list at two rows while open; the hazard list's `max-height` below 1080 px.
- `JobList` Restart: the checklist block in place of the Restart confirm while the notice is due.
- Focus point: once-per-mode memory; showing the Operations tab first.
- Texts as data for CNC and plotter with versions and hashes; the family enumeration test (criterion 37).
- `MachinesTab` / `SafetyNoticesView`: fixed order Laser, CNC, Plotter, enabled families only.
- Damaged or unreadable tick storage: every family's notice shows (criteria 15, 31; SU30).
