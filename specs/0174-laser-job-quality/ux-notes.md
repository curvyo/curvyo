# UX notes: laser job quality (controller settings, Optimise, overscan, estimate, Passes)

ux-engineer, 2026-12-05; sections 1, 2, 9 and 10 amended for Frage 549 C (customer answer 2026-12-07, built in 775efadc3); section 4 and LQ7 amended for Frage 556 B (customer answer 2026-12-07, built in aeef2760c: Overscanning greyed only in constant laser mode). Written for criteria 9 to 11, 15 to 22 and 25, with Frage 547 and Frage 548 at their default A. ADR notes J1 to J19 (`adrs.md`) give the semantics.

There is no new token or colour, and no popup, hint label, success notice or toast. The only new glyphs are Lucide `Waypoints` (Optimise) and `Cpu` (Read from machine). **(Proposal)** items carry the ids LQ1 to LQ12 and can be vetoed at the demo (section 9).

What is built, read on 2026-12-05:
- **Machines tab.**
  - `frontend/src/components/workbench/MachineBody.tsx` lays out a maker's laser body as follows:
    - the fields of `curvyo-editor-wasm/src/session/machines/fields.rs`, from Width to Output;
    - then the groups with a heading, where the Work areas group puts its action at the heading's right;
    - then the follow block ("2 pages use <name>. Update them too?");
    - then Connection.
  - Built-in rows show plain lines.
- **Connector.** It already reads `$$` when it identifies the controller (`curvyo-connector-io/src/grbl/identify.rs`, `0127`). Only Laser mode, Max power and Travel reach the app (`controllerRows`, `MachineSizeOffer`).
- **Engrave row, lower part.** `frontend/src/lib/operationOptionRows.ts` and `OperationOptionsPart.tsx` draw row 1 as Crosshatch, Bidirectional fill, then Air assist when the machine has it, then Scan angle (164 px), all in a flex row that does not wrap. Row 2 is Overscanning; Z offset follows when the machine has a motorised Z axis.
  - The column is 228 px, so row 1 is full without Air assist. With it, the row is 260 px today.
- **Read path (commit 775efadc3).** `MotionGroup.tsx` shows the Rapid and Acceleration pairs with state lines and the Read from machine button. `MachineBody.tsx` shows Width, Height, Max power and Laser mode with a "From machine" line when marked. `read_machine_of` takes all seven values in one step, and the follow block shows after it (tested in `connection.rs`). The gaps are M7 to M10 in section 10.
- **Settings block.** Warning state lines (`TriangleAlert`, 12 px) already exist. The over-feed line "Speed 25000 is above this machine's 22000 mm/min." comes from `settings_view.rs` `over_feed_text`.

## 1. Machines tab: the Motion group (slice 2, criteria 9, 19, 25)

### 1.0 The seven values and where they show (Frage 549 C, LQ13, LQ15)

Read from machine fills seven values. Each is shown once, in one place; no value gets a second field.

| # | Values | Record | Where it shows | State line, 12 px, under the field |
|---|---|---|---|---|
| 1 | Rapid X, Rapid Y | `$110`, `$111` (mm/min) | Motion group, Rapid pair | From machine / Entered by hand / Max feed |
| 2 | Acceleration X, Acceleration Y | `$120`, `$121` (mm/s²) | Motion group, Acceleration pair | From machine / Entered by hand / Default |
| 3 | Laser mode | `$32` | Laser mode switch in the body, after Default speed | From machine |
| 4 | Max power | `$30` (S) | Max power field in the body, after Max feed | From machine |
| 5 | Work area | `$130`, `$131` (mm) | Width and Height, the first two fields of the body | From machine, under each |

- **Button.** Read from machine stays in the Motion heading, below the body's fields. It fills all seven. The Motion group shows four of them, so the body keeps the fields of the other three (LQ13). The sr-only sentence of 2.2 names all seven, so a screen reader user hears where each one goes.
- **Work area.** Width and Height are one value, the pair `$130` and `$131`. Both are taken or neither, and they share one "From machine" mark. A hand edit of either clears the mark for both (LQ15).
- **Bed.** The work area reaches the page's bed through the page's copy, as every profile value does. After a read the bed follows with Update pages (1.3, J3). This pass did not check the bed code.
- **Use machine size.** The existing offer under Height stays. A value it writes is a hand edit and clears the mark like any other.
- **Built-in machines** show the plain lines of 1.2 and no button, as today.

### 1.1 Place and layout (LQ1)

The Motion group sits in a maker's laser body after the fields (after Output) and before the follow block and Connection. It is part of the open body, not a fold of its own: a second fold level is what `0171` MP1 removed.

- **Heading row, 28 px.**
  - On the left is "Motion", the `SECTION_HEADING` h3 (Work areas look).
  - At the right edge is **Read from machine**, a bar text button (`Button size="bar"`, `Cpu`, label "Read from machine"). Its conditions are in 2.1.
- **Rapid.**
  - A 12 px `--panel-muted-fg` label line "Rapid", the Burns row label look of `0166`.
  - Under it, a pair of 112 px `EntryField`s, 4 px apart. The left field has the inside label "X" and the right "Y", each with the unit "mm/min".
  - Accessible names: "Rapid X, mm/min" and "Rapid Y, mm/min".
- **Acceleration.**
  - The same layout: the label line "Acceleration", then fields "X" and "Y" with the unit "mm/s²".
  - Accessible names: "Acceleration X, mm/s²" and "Acceleration Y, mm/s²".
- **Why short inside labels:** "Rapid X 20040 mm/min" does not fit a 112 px field. The Default speed pair was rejected for the same reason (`machineFieldLines.ts`). The label line names the quantity once, and each field names only its axis.
- **No Z fields** (LQ2). The job makes no Z or focus move (Out of scope), and ADR note J3 has X and Y only (mismatch M1).
- **Keys and ranges.** The fields behave like Max feed: Enter commits, Escape reverts, a value out of range shows the field's chip text, and `commitOnBlur` applies.
  - Acceleration takes 10 to 50,000 (J3).
  - Rapid takes the record's range (architect).
  - An empty commit gets "Enter a number.", as every laser number does.

### 1.2 The state of each value (LQ3)

Each of the four fields carries one 12 px `--panel-muted-fg` state line directly under it, left-aligned to its own 112 px column, so a pair has its two words side by side. This follows the material line of the operation fields ("Material 60"). It is a label that names a state, not a tip.
The body's Laser mode, Max power, Width and Height carry the same 12 px line under the field, with the words "From machine" (and, per LQ14, "Entered by hand"); section 1.0.

| State | Line | When |
|---|---|---|
| Read | "From machine" | The last Read from machine reported this value |
| Entered | "Entered by hand" | The maker committed a number after any read, or without one |
| Default | "Default" | Nothing was read or entered. Acceleration shows 2000 (criterion 19) |
| Default (Rapid) | "Max feed" | Nothing was read or entered. The field shows the profile's Max feed and follows it, because the estimate then uses Max feed (criterion 10) |

- Any commit, including one that types the number the machine reported, makes the value "Entered by hand". It stays so until the next Read from machine, which replaces it whenever the controller reports that axis (criterion 9).
- Body values (LQ14, option A, default): after a hand edit that overrides a read value, the line reads "Entered by hand". A value never read shows no line, as Width does today.
- A value the controller does not report keeps its number and its state (criterion 6: absent, not zero). This covers a GRBL 1.1 answer without the grblHAL extras (criterion 25).
- The state line is also the field's `aria-description`, for example "Acceleration Y, mm/s², 1800, From machine".
- **Built-in rows** show plain lines "Rapid X", "Rapid Y", "Acceleration X" and "Acceleration Y" with their values (the Max feed value and 2000), no state words and no Read button. A built-in has no connection.

### 1.3 Steps and pages

- Each commit is one undo step "Edit machine", with the library journal, as every Machines-tab field.
- A Read from machine that changed at least one value is one step "Read from machine". It covers the seven values of 1.0. An undo restores all seven values and their marks from before the read. A read that reports only some values takes those; the others keep their number and mark (criterion 6, J17).
- Pages that use the machine and now differ get the built follow block "2 pages use <name>. Update them too?" (Frage 434 C), unchanged. The job reads the page copy (J3), so a read reaches a page only through Update pages or a new page.

## 2. Read from machine (criteria 6 to 9)

### 2.1 Shown, enabled, greyed (LQ4)

- **Absent** when the machine is a built-in, has no Connector address, or runs in the browser build (the `MachineSizeOffer` rule). Without a connector nothing changes (criterion 9).
- **Enabled** when the connector is paired and reachable, its controller is GRBL-family (GRBL, grblHAL), and no job is Receiving, Ready, Waiting for the start, Running or Paused.
- **Greyed in place** in every other case where it is shown: `aria-disabled`, 40 %, Tab stop kept, and a two-line tooltip with the name and the cause. The cause is also an sr-only description. This is the Connector group exception of `docs/design-system.md` "Hidden, not disabled", amended in this PR. The causes are:
  - "Not paired"
  - "Connection lost"
  - "No controller found"
  - "Not available for this controller" (HPGL, GP-GL, fake; criterion 7)
  - "A job is running" (criterion 7)
- Criterion 7's "not available without an error dialog" is the greyed button with its cause. A press cannot reach the connector in that state.

### 2.2 Press, busy, result

- **Press:** the button takes the Busy look (`LoaderCircle` in place of `Cpu`, `aria-busy`) and keeps its width. There is no time limit of its own; the connector's answer or its refusal ends it.
- **Success:**
  - The reported values replace the field numbers, and their lines read "From machine". This holds for the body's Laser mode, Max power, Width and Height as well (1.0).
  - Focus stays on the button.
  - An sr-only polite status names every value the read set, in the order of 1.0: "Read from machine: Rapid 20040, 20040 mm/min; Acceleration 2000, 1800 mm/s²; laser mode on; max power 1000 S; work area 410 x 400 mm." A value the controller did not report is left out of the sentence, not written as zero (criterion 6). There is no visible notice and no toast.
  - The read never writes a `$` setting (criterion 8), and no field has a control for a `$` number.
- **Refused or failed:** one alert line (`AlertLine`, `--field-invalid`, `CircleAlert`) under the Motion heading row, said once. It shows one of:
  - "Not read: a job is running." when the job started between the press and the send;
  - "Not read: no answer from the controller." on a timeout or a lost connection;
  - "Not read: the controller reported no values this app uses." when `$$` answered without any of the seven (`$110`, `$111`, `$120`, `$121`, `$32`, `$30`, `$130`, `$131`), LQ16. A reply with some of them is a success.

  The line goes at the next press, an edit in the group, or a tab change. Nothing in the profile changes.

## 3. The Optimise toggle (slice 3, criterion 11)

### 3.1 Place (LQ5, LQ6)

Optimise is a toggle on **Engrave and Engrave + Outline** only (J4). It is absent on Image, whose lower part shares the hatch branch of `lowerPart()`, and on every other kind.

The lower part of the two Engrave kinds becomes:
- Row 1: the toggles alone. Crosshatch (`Hash`), Bidirectional fill (`ArrowRightLeft`), **Optimise** (`Waypoints`), then Air assist (`Wind`) when the machine has it. Each is 28 x 28 and they sit 4 px apart.
- Row 2: Scan angle, 164 px.
- Row 3: Overscanning, 128 px (section 4).
- Row 4: Z offset, 128 px, when the machine has a motorised Z axis.

Why Scan angle leaves row 1: three toggles and Scan angle make 260 px in the 228 px column, and four make 292. Today's row 1 already overflows with Air assist (mismatch M5). Image keeps today's rows: Bidirectional fill and Scan angle make 196 px.

`Waypoints` is unused in the app. `Route` is the Toolpath view's glyph and `Gauge` the pencil's, so neither fits.

### 3.2 Behaviour

- **Name and tooltip:** "Optimise", with `aria-pressed` and the pressed look of the other toggles.
- **State:** pressed (ON) by default. A new Engrave operation and an older document both read ON (criterion 11).
- **Steps:** a press is one step "Edit settings". It re-plans the operation, and the canvas preview, the Toolpath view and the estimate follow (criterion 15).
- **Keys:** Tab reaches it, Space or Enter toggles it. There is no shortcut.
- **No text:** there is no caption, state line or notice about what Optimise chose (sweep or object by object). The Toolpath view's play shows the order (criterion 15).
- **The item part:** has no override for Optimise. Optimise belongs to the operation, so items have no "Own" pill for it.

## 4. Overscanning with Optimise ON (Frage 547 A, criterion 20) (LQ7)

- **Optimise OFF:** Overscanning (%) works as today.
- **Optimise ON, constant laser mode (M3):** the field stays in its place, greyed at 40 % with its value kept, `aria-disabled`, Tab stop kept, and the two-line tooltip "Overscanning" / "Optimise is on". The cause is also its sr-only description. Here the run-up min(v²/(2a), 10 mm) replaces the percent.
  - This is the greyed-pulse precedent ("Laser mode is off" under the Laser mode switch, `0118` W62).
  - It is not hidden: a field that leaves right under the toggle just pressed would move Z offset and the next row under the pointer.
  - It is recorded as a "Hidden, not disabled" exception in `docs/design-system.md`.
- **Optimise ON, dynamic laser mode (M4), Frage 556 B:** the field is not greyed and stays editable. The percent applies as the short lead, as with Optimise OFF, so no tooltip and no sr-only description are added there. The field shows the same state in both modes, the lead depends only on the mode.
  - Built in `aeef2760c`: `overscan_greyed` in `curvyo-editor-wasm/src/session/operations/settings_view.rs` is `hatches(kind) && options.optimise && !laser_mode`.
- **No length readout** for the automatic overscan (v²/(2a), at most 10 mm). The Toolpath view draws it in the lead look, and the joined gaps of J6 draw the same way.
- **Under Frage 547 B or C:** under B the field is never greyed. Under C the notes stay as written.

## 5. The estimate and the preview (Frage 548 A, criteria 10, 21, 25)

- **No UI change.**
  - The Output group's total keeps "About 52 min 40 s" (criterion 10: labelled an estimate).
  - The Play bar keeps its time scale.
  - Both read the new model.
- **Every estimate gets longer.** No line or notice explains the change.
- **Machine values:** the estimate uses the page copy's Rapid and Acceleration (sections 1.2, 1.3), whether read or entered.

## 6. Effective feed (criterion 22) (LQ8, LQ9)

- **Look:** a warning state line in the operation's Settings block, the over-feed look: `TriangleAlert` 16 px, 12 px `--toolbar-icon`, "Effective feed about 12200 mm/min."
  - The number has no thousands separator, as the Speed field and the over-feed line write it.
  - It rounds to 100 mm/min.
  - The same text goes into the block's accessible summary ("..., effective feed about 12200 mm/min").
- **When:** on Engrave and Engrave + Outline only, in either Optimise state, while the criterion's condition holds.
  - On Engrave + Outline it speaks of the Hatch set, which the line's place under the block head makes clear. No "Hatch:" prefix (Proposal).
  - It is not shown when N, rounded, equals or exceeds the hatch Speed (LQ9; see mismatch M6).
- **Not in the Output group's checks.** It is no fault to fix before export, and a list that repeats every Engrave at high feed would hide the real checks.
- **Order and limit.** It comes after the over-feed line. If the block's limit of two state lines (`0111` 8.1) is reached, it is the line that is dropped.
- **No advice.** The line states a number and never suggests a speed or an acceleration (customer rule, no tips).

## 7. Passes (criteria 16 to 18)

- **No new control.** The Passes field stays where it is, and the number it shows is the number the job uses (criterion 18).
- **Pass order:** the one Optimise toggle also decides it.
  - OFF: each object N times in a row.
  - ON: the optimiser's order.
  - Cut, Score, Cut-out and Image keep today's order.
- The Toolpath view and the estimate count all N passes, because they read the moves. Nothing says which order was chosen.

## 8. The job analysis (slice 1, criteria 1 to 5) (LQ10)

- The report is `curvyoctl analyse <file>` only, with no panel in the app (J1).
- It is a diagnosis tool for this story, and the numbers that matter to the maker reach him as the estimate and the effective-feed line.
- A panel can come later over the same pure function if the customer asks.

## 9. Decisions for veto (Proposal)

- **LQ1** The Motion group follows the laser fields, with Read from machine at the heading's right, as Work areas has "+ Work area".
- **LQ2** X and Y only. No Z fields.
- **LQ3** There are three state words under each field: "From machine", "Entered by hand", and "Default" (Rapid: "Max feed").
- **LQ4** Read from machine is greyed in place with its cause, and its success is only announced to screen readers.
- **LQ5** Optimise is an icon toggle `Waypoints` in the Engrave lower part, ON by default.
- **LQ6** On the two Engrave kinds the toggles get their own row, and Scan angle moves to row 2.
- **LQ7** Overscanning is greyed "Optimise is on" rather than hidden, with Optimise ON in constant laser mode (M3) only. In dynamic mode (M4) it stays editable (Frage 556 B).
- **LQ8** "Effective feed about N mm/min." is a state line on the operation, not an Output check.
- **LQ9** The effective-feed line is not shown when N rounds to the Speed or above.
- **LQ10** No analysis panel.
- **LQ11** The read value and the entered value are not shown together. A hand value hides the read one until the next read.
- **LQ12** No new rows in the Connector group's Controller block. The Motion group shows the values.
- **LQ13** (Frage 549 C) The seven values show where they already are: Rapid and Acceleration in the Motion group, Laser mode, Max power, Width and Height in the body. Read from machine stays in the Motion heading and fills all seven (1.0).
- **LQ14** Body values get "From machine" under the field, and "Entered by hand" after a hand edit that overrode a read value (option A, default). A value never read shows no line. Option B: every hand edit shows "Entered by hand", as on Rapid. A needs one more fact per field in the record (architect, J17). Recommendation A: B would put a line under every width a maker types, on every machine.
- **LQ15** (Frage 549 C) Width and Height are one value, the work area, with one mark. A hand edit of either clears it for both.
- **LQ16** (Frage 549 C) The 2.2 sentence names every value a read set. A partial read is a success. The failure line appears only when none of the seven comes back.

## 10. Mismatches for the product owner and the architect

- **M1** (criterion 9): the criterion lists Rapid and Acceleration X, Y **and Z**. Z moves are Out of scope and J3 has X and Y only. Proposal LQ2: drop Z from criterion 9.
- **M2** (criterion 9 against J3): J3 adds `acceleration_x` and `acceleration_y` only.
  - Criterion 9 also needs Rapid X and Y, and a stored state per value (read or entered) that survives a restart and syncs. That means more record keys in format 9 and in the page copy.
  - J3's "the job still uses the profile's values; showing the read values next to the fields is the UX notes' business" reads as if a read is not written into the profile. These notes follow criterion 9: a read writes the library record.
- **M3** (criteria 6 and 7): the connector already sends `$$` at identify (`0127`) and parses `max_rate`. "When the maker asks, it sends `$$`" may instead be served from the identify read, plus a fresh `$$` only when idle. Either way the UI is section 2. The architect decides, and `ControllerSettings::to_wire` must carry `$110` to `$122`.
- **M4** (criterion 22): the line needs the planned job's median burn run in the Settings block view, but `settings_view.rs` has no plan today. That is an architect's wiring decision.
- **M5** (built, `0111` 6.3): with Air assist, row 1 of the Engrave lower part is 260 px in a 228 px column and does not wrap today. LQ6 fixes it for the Engrave kinds.
- **M6** (criterion 22): with the run shorter than v²/a, N is below F, but after rounding to 100 it can read as the Speed itself. LQ9 hides it then. Without LQ9 almost every high-feed Engrave carries the line; the criterion's test case (12200 at F20000) is unaffected.
- **M7** (criterion 9, LQ14): the body's Laser mode, Max power, Width and Height show "From machine" only. After a hand edit they show no line (`MachineBody.tsx` `field.read`; `values.rs` `hand_field` only removes the mark). Criterion 9 asks for the entered state. Fix: LQ14 option A, with the architect adding the fact to the record (J17).
- **M8** (criterion 9, 2.2): `readStatusText` in `frontend/src/lib/readFromMachine.ts` names only Rapid and Acceleration, and writes a stray comma before each unit ("Rapid 20040, 20040, mm/min"). Fix: the 2.2 sentence (LQ16).
- **M9** (criteria 6, 25): `refusalText` in the same file fails a read only when `rapid` and `acceleration` are both missing. A reply with only `$32`, `$30` or `$130` counts as read, and M8's text then reads "Rapid , mm/min". Fix: LQ16.
- **M10** (criterion 9, 1.2): the Motion state lines are plain `<p>` elements in `MotionGroup.tsx`, not the field's `aria-description`. Fix: pass the line as the description.

## 11. Implementer checklist

- Machines tab: the Motion group (heading, Read from machine, two pairs, state lines), plain lines on built-ins, steps "Edit machine" and "Read from machine", the follow block after a read.
- Frage 549 C: the seven values of 1.0 with their state lines (body Laser mode, Max power, Width and Height included, LQ14 A), the sr-only sentence and the failure condition of 2.2 (LQ16), one mark for the work area (LQ15); fixes for M7 to M10.
- Read from machine: absent, enabled or greyed with the causes of 2.1, Busy look, sr-only success, failure alert lines.
- Engrave lower part: toggles row with Optimise (`Waypoints`, default on, absent on Image), Scan angle on row 2, Overscanning greyed "Optimise is on" with Optimise ON in constant laser mode only (M3; editable in M4, Frage 556 B).
- Settings block: the effective-feed state line after over-feed, in the summary, limited to two lines.
- No change to the Output total, the Passes field, the Output checks or the Controller block.
