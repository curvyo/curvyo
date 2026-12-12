# zxzg Machine maintenance: UX notes

ux-engineer, 2026-12-09. Written from `specification.md` (Frage v1yq A; dn40, 78a8, ckqt and 12nj at their defaults A, A, B, B), `specs/0171-machine-list-and-pills/ux-notes.md` 1 and 2 (the machine list and its rows), `docs/design-system.md` ("Interaction conventions": Inline delete confirm, Armed action, No notice after a success; "Document formats library"), and the built `MachinesTab.tsx`, `MachineBody.tsx` (`WorkAreasGroup`, `ConnectionGroup`), `ConnectorGroup.tsx` and `PanelStrip.tsx`.

Customer rules applied:
- no hint labels and no tooltips used as help;
- no success notice: Mark done, Add and Delete say nothing;
- deletes in rows are the inline delete confirm, never a dialog;
- nothing pops up in the panel; the Add pick is an inline list, as Add machine;
- permit over refuse: maintenance never blocks or warns at Send, Start or Frame;
- the section looks and works like its siblings in the Machines tab: Work areas, Tools, Connection.

**Numbering.** The spec's acceptance criteria use the prefix `MM`. To keep the two apart, the decisions here are **MU1 to MU14** (section 9) and the mismatches for the product owner are **MUX1 to MUX6** (section 10). Items marked (Proposal) are vetoable at the demo.

**One new look: the count badge** (section 1). It uses no new token: the badge is `--destructive` with white digits. The "Due" pill uses the same colours. There is no new Lucide glyph.

## 0. What is reused

| Part | Reused from | Change |
|---|---|---|
| Section heading with its add control in the heading line | `WorkAreasGroup` ("Work areas", "+ Work area") | the add control is an inline pick, as Add machine |
| Inline pick with grouped rows | `AddMachine` (`InlinePickList`, `0171` 1.3) | prepared tasks plus Custom |
| Name field 196 px plus a 28 px armed trash; number fields 112 or 228 px | `WorkAreasGroup`, `AreaField`, `EntryField` | Interval in h |
| Inline delete confirm (`useDeleteArm`, the tab's one armed trash) | `0081`; Machines tab `arm` | task rows join the same arm |
| Plain lines (label left, value right, 12 px) | `PlainLines`, `PLAIN_LINE` | a member's and an offline view |
| "Needs the desktop app" line | `ConnectorGroup` | the same words in the browser build |
| Strip marks inside the 28 px box | `PanelStrip` file dot, Share mark | a count badge |

## 1. The Machines tab's badge (criteria 7, 8)

- **Where:** on the Machines tab button of the panel strip (`PanelStrip.tsx`). The tab is on every page (`panel_tabs.rs`), and the strip stays while the panel body is hidden. The badge is therefore seen from every page and with the panel collapsed.
- **Look (MU1):**
  - a red count badge inside the 28 px box, at its top right (`top: 1px; right: 1px`), so the strip's scroll area never clips it;
  - height 12 px, minimum width 12 px, `rounded-full`, horizontal padding 3 px;
  - ground `--destructive`, digits white, 9 px semibold, tabular;
  - a 1.5 px ring in the strip's ground: `--panel-bg`, or `--toolbar-icon-active-bg` while the tab is pressed, as the file dot does;
  - the count is the number of due tasks over all machines this app knows; above 9 it shows "9+".
- **Absent** when no task is due: nothing red at all.
- **Name:** the tab's accessible name is "Machines, 1 maintenance task due" or "Machines, 2 maintenance tasks due". The tooltip is "Machines (…shortcut…)" with a second line "2 maintenance tasks due" (a state, not a hint).
- **Not colour alone:** the number is the shape and the text; red is only the colour (criterion 8).
- **Live:** the count changes when the connector's state arrives. It is not announced. The tab name carries it.
- **A press on the tab** opens the Machines tab as today (MU2):
  - no row opens by itself and nothing scrolls, because the open rows are the maker's memory (`machinesTabMemory.ts`);
  - the due machine is found by its row pill (section 2).
- **Last known state:** a due task seen before the connector became unreachable still counts (criterion 14; section 5).

## 2. The machine row's header (criteria 7, 8)

- **Pill (MU3):** while a machine has due tasks, its 28 px header row shows a pill between the name and the page-use dot:
  - **"Due"** for one task, **"2 due"** for more;
  - height 16 px, `rounded-full`, horizontal padding 6 px;
  - ground `--destructive`, text white, 11 px semibold;
  - `shrink-0`, so the name gives way and keeps its ellipsis and tooltip.
  - The row is closed or open, the pill shows either way: a collapsed row still says it.
- **Name:** the name button's and the chevron's accessible names add ", 1 maintenance task due" after line 2, before ", used by this page".
- **Order in the header:** chevron, kind glyph, name, **pill**, page-use dot, Duplicate, sync, Delete.
- **The pill is a state, not a button.** The row's chevron opens the row, as built.

## 3. The Maintenance section (criteria 1, 2, 3, 11, 12, 15)

### 3.1 Place (MU4)

- **Where:** the last section of a maker's machine body (`MachineBody.tsx`), after the Connection group. The tasks are counted by that connector, and they read naturally under it.
- **Which machines:**
  - In slice 1, only rows of the laser family that are not built in. That is every machine added through Add machine, predefined or blank.
  - Other families show no section until slice 3: hidden, not disabled.
  - Built-in rows (`row.builtin`, read-only plain lines) have no Connection group and no Maintenance section.
- **Heading line,** 28 px, the `WorkAreasGroup` look: `SECTION_HEADING` **"Maintenance"** at the left and the add control at the right (3.2).

### 3.2 Add task (criterion 15; MU5)

- **Control:** an `InlinePickList` in the heading line, closed look the bar `Button` with `Plus` and the label **"Task"**, as "+ Work area". The accessible name is "Add task to Ortur LM3".
- **Open:** the inline list opens under the heading line, pushing the content below (no popup). It is 228 px wide, the body column, if `InlinePickList` can open wider than its trigger. Otherwise the trigger is the full 228 px under the heading, as Add machine (measured at build). Its rows:
  - the family's prepared tasks, the name left and the interval right in 12 px muted tabular;
  - for laser: **"Clean lens" "10 h"**, **"Clean mirrors" "50 h"**, **"Check belts and rails" "100 h"**, **"Clean the fan and exhaust" "50 h"**;
  - then **"Custom"** with no detail.
- **Order:** the spec's order. There is no heading row and no search.
- **Repeats:** a prepared task already on the machine is offered again, because a maker may want two lens tasks.
- **Pick:** the new task block appears at the end of the list (3.3):
  - with a prepared task, the name and interval are filled and the **Interval** field has the focus, because the name is right and the number is what a maker adjusts;
  - with "Custom", both are empty and the **Name** field has the focus (criterion 2).
- **Draft (MU6):** a new block is a draft until both fields are valid. A draft is not written to the connector, shows no counter line and is not in the badge.
  - Escape in a draft's empty Name field, or a press on its trash, removes the draft at once with no arming, because nothing is lost.
  - A draft left with invalid fields stays with its chip until the row closes or the tab changes. Then it goes.
- **Absent** for a member, while the connector is unreachable, and in the browser build (section 5).

### 3.3 A task block (owner)

The `WorkAreasGroup` block: one `ARM_ZONE` per task, 4 px between its lines, 8 px between blocks.

| Line | Control | Look |
|---|---|---|
| 1 | **Name** `EntryField`, 196 px, left aligned, text input; then the 28 px **trash** | the area's Name and trash, the same widths |
| 2 | **Interval** `EntryField`, 112 px, label "Interval", unit "h", decimal input; then **Mark done**, 112 px | the field as a work area's Width; Mark done is a bar `Button` with `Check` 16 px and the label "Mark done", full 112 px |
| 3 | the counter line, 12 px | "3.2 of 10 h" in `--toolbar-icon`, tabular; then " · since 9 Dec" in `--panel-muted-fg` (MU7) |

- **Counter line (MU7):**
  - The counter is rounded to 0.1 h. The interval is shown as typed, with thousands separators, as `plainValue`.
  - "since <date>" is the day the task was added or last marked done, short date in the app's locale. It is the spec's "Counted by the connector from <date>" in four words, and it states when the count began.
  - At 0 the line reads "0.0 of 10 h · since 9 Dec" (criterion 3).
- **Due (criterion 7; MU8):** at counter ≥ interval, line 3 starts with the **"Due"** pill (as section 2, 16 px), then "12.4 of 10 h" in `--field-invalid`, then " · since 9 Dec" muted.
  - Overdue is the same look with the larger number (Frage 12nj B: no amber, no third state).
  - The block's ground does not change. Soft red is reserved for an armed delete.
- **Mark done (criterion 9; MU9):** a single press, no arming, no notice.
  - The counter line shows "0.0 of 10 h · since <today>", and the pill and the badge go in the same frame once the connector answers.
  - It is offered on every task, due or not, because cleaning early is legitimate.
  - The focus stays on the button.
  - While the connector's answer is outstanding, the button shows the busy `LoaderCircle` (the `SymbolButton` rule, after 150 ms).
  - A refusal is a `role="alert"` line under the block: "Could not reach the connector. Nothing was changed."
- **Edits:** Name and Interval commit on Enter or blur (`commitOnBlur`), as every Machines tab field.
  - They go to the connector, not to the library, so they are **not undo steps**, as the Connection group's address is not.
  - A refused value keeps the field open with its chip (criterion 2):
    - "Enter a name of 1 to 60 characters."
    - "Interval is 0.1 to 100,000 h."
- **Interval change:** the counter is kept and the due state is re-evaluated at once. Lowering 50 h to 10 h on a task at 12 h makes it due.
- **Delete (criterion 12):** the inline delete confirm of `WorkAreasGroup`:
  - the first press arms: the block takes `--destructive-soft` and the trash turns filled `--destructive`;
  - the names are "Delete Clean lens" and "Press again to delete Clean lens.";
  - the second press removes, with no dialog and no notice;
  - `Delete` on a focused field of the block does not arm; the trash is the only way.
  - The Machines tab keeps its one armed trash: arming a task disarms a machine row and the reverse.
- **Order:** the tasks in the order they were added. There is no sort and no reorder in slice 1.
- **Empty:** with a connector and no task, the section is the heading line alone. There is no "No tasks." line (MU10), as Work areas and Tools show no empty text.

### 3.4 A member's view (criterion 11; MU11)

A member's app shows each task as two lines:
- the `PLAIN_LINE`, with the name left in `--panel-muted-fg` and the counter right ("3.2 of 10 h"), the "Due" pill before the counter while due;
- under it, **Mark done** at 112 px, left.

There is no Add, no field and no trash: hidden, not disabled (`0128` rights are drawn, not greyed, as the member's missing jog pad in `0118` W25). The member presses Mark done like the owner.

## 4. Keyboard and screen reader

- **Tab order in the section:** Add task, then per task Name, Interval, Mark done. The trash is not a Tab stop, as the work area's.
- **Fields:** accessible names "Name", "Interval, hours"; Mark done "Mark Clean lens done".
- **The counter line** is the `aria-describedby` of Mark done, so the state is heard on focus ("Due, 12.4 of 10 h, since 9 December").
  - It is not a live region: counters change while a job runs and would be read every time.
- **The pill and the badge** are `aria-hidden`. Their words live in the names (sections 1 and 2).
- **No new shortcut.**

## 5. States (criteria 1, 10, 14)

| State | Section shows | Badge and pill |
|---|---|---|
| **Desktop, paired, reachable, owner** | heading with Add task; task blocks (3.3) | from the connector |
| **Paired, reachable, member** | heading without Add task; member lines (3.4) | from the connector |
| **Paired, unreachable, seen before** | heading without Add task; under it a 12 px muted line **"Last seen 9 Dec, 14:05"**; every task as a member's plain line **without Mark done** (hidden: the connector holds the state) | the last known due state (criterion 14) |
| **Paired, never reached on this device** | heading and one 12 px muted line **"Not reachable"** | none |
| **Connector not set up yet on this machine (no address or not paired)** | the same as "Paired, never reached": **"Not reachable"**. Every machine has a connector (Frage ph9z, customer 2026-12-10), so "Needs a connector" is gone | none |
| **Browser build** | heading and **"Needs the desktop app"**, the `ConnectorGroup` words | none |

- **Last known state** lives in this app's local settings, next to `machinesTabMemory.ts`. It is never in the `.curvyo` file or the library.
- **Reconnect:** the section turns back into its reachable form in the frame the state arrives. No notice.
- **Second client:** a second client shows the same counters (criterion 10). An edit from one client appears in the other on its next state read. There is no notice there either.
- **A job running:** the counter is read when a job ends (spec "Who counts"), so the line does not tick while a job runs.

## 6. Never at the start (criterion 13)

- No maintenance text, check, badge or pill appears in the Output group, the Send press, the Machine controls or the Frame row.
- The badge on the strip stays as it is. It is the only reminder.

## 7. Narrow width and large lists

- The body column is 228 px at every panel width (`MachineBody` `w-[246px]` with its border and padding).
  - "Clean the fan and exhaust" fits a 196 px Name field at 14 px; longer names scroll inside the field.
  - The counter line fits "100,000.0 of 100,000 h · since 30 Dec" at 12 px; " · since …" is cut with an ellipsis first.
- **Many tasks:** blocks stack in the tab's one scroll area. There is no inner scroll and no cap in slice 1.

## 8. Texts (each at most 70 characters)

| Text | Where |
|---|---|
| "Maintenance" | section heading |
| "Task" (button), "Add task to <machine>" (name) | Add task |
| "Clean lens", "Clean mirrors", "Check belts and rails", "Clean the fan and exhaust", "Custom" | the pick's rows (laser) |
| "Interval", "h"; "Name" | field labels |
| "Mark done", "Mark <task> done" | button and its name |
| "3.2 of 10 h · since 9 Dec" | counter line |
| "Due", "2 due" | pills |
| "Machines, 2 maintenance tasks due"; "2 maintenance tasks due" | tab name; tooltip line 2 |
| "Last seen 9 Dec, 14:05", "Not reachable", "Needs the desktop app" | state lines |
| "Enter a name of 1 to 60 characters.", "Interval is 0.1 to 100,000 h." | validation chips |
| "Delete <task>", "Press again to delete <task>." | trash names |
| "Could not reach the connector. Nothing was changed." | Mark done or edit failure |

## 9. Decisions for veto (Proposal)

- **MU1** A red count badge (white digits, "9+") on the Machines strip tab, visible on every page and while the panel is hidden.
- **MU2** A press on the tab opens nothing by itself; the row pill points to the machine.
- **MU3** A "Due" / "2 due" pill in the machine's header row, shown open or closed.
- **MU4** Maintenance is the last section of a maker's laser machine body, after Connection; no section on built-ins or other families in slice 1.
- **MU5** Add task is an inline pick ("+ Task") with the family's prepared tasks and "Custom"; a prepared pick focuses Interval, Custom focuses Name.
- **MU6** A new task is a draft until valid; a draft leaves without arming.
- **MU7** The counter line reads "3.2 of 10 h · since 9 Dec"; "since" replaces "Counted by the connector from <date>".
- **MU8** Due shows the pill and the counter in `--field-invalid`; the block's ground stays.
- **MU9** Mark done is one press on every task, with no arming and no notice.
- **MU10** No empty-list text.
- **MU11** A member sees plain lines with Mark done; Add, the fields and the trash are hidden.
- **MU12** Task edits are not undo steps (connector state, like the Connection address).
- **MU13** Offline shows "Last seen <date, time>" with the last known tasks and no Mark done.
- **MU14** Nothing about maintenance appears at Send, Start or Frame.

## 10. Mismatches for the product owner

- **MUX1 (criterion 2, "a new row appears with a name field (empty, focused)"):** with criterion 15's pick, a prepared task arrives with its name filled. Default MU5: criterion 2 applies to "Custom"; a prepared pick focuses Interval.
- **MUX2 (criterion 2, "a task is saved when both are valid"):** what happens to an invalid new task is not stated. Default MU6: it is a draft that is never written and leaves when the row closes.
- **MUX3 (Design, "the row says 'Counted by the connector from <date>'"):** the row says "since <date>" per task (MU7). Default: the spec's wording becomes "the counter line names the date the count began".
- **MUX4 (criterion 14 and the states):** the spec names "unreachable" only. Default section 5: "Not reachable" when the device has never read the connector (this also covers a connector not set up yet, Frage ph9z), and "Needs the desktop app" in the browser build. Mark done is hidden while unreachable, because the connector holds the counter.
- **MUX5 (criterion 1, "a laser machine"):** built-in rows are read-only and have no Connection group. Default: criterion 1 reads "a maker's laser machine (not built in)".
- **MUX6 (spec "UX notes"):** point the spec to this file.

## 11. Follow-ups outside this file (for the lead)

- **`docs/design-system.md` at acceptance:**
  - a row "Strip count badge" next to the file dot and the Share mark, for any later count on a tab;
  - a row "Machine maintenance (`zxzg`)" for the pill, the section and the states.
- **The architect's ADR 0128 addendum:** it carries the state the app needs:
  - per task the name, the interval, the counter in seconds, the date the count began and the due flag;
  - the connector's answer to Mark done;
  - a change push or a read on reconnect.

## 12. Implementer checklist

- `PanelStrip`: a `machinesDue` count prop; badge, name and tooltip line 2.
- `MachineRowView` header: the pill and the name suffix.
- `MachineBody`: a `MaintenanceGroup` after `ConnectionGroup` for a maker's laser row, with:
  - the Add pick, task blocks, the member's view and the six states of section 5;
  - the tab's `arm` for the trash;
  - fields with `commitOnBlur` and chips;
  - Mark done busy and failure.
- Last known state in local settings (never the project or the library); a test reads both.

---

Sections 13 to 19: slices 2 and 3 (criteria 18 to 38), ux-engineer, 2026-12-12. Checked against the built `MaintenanceGroup.tsx` (a prepared pick is **written at once**, "Custom" makes a draft; `PlainTask`, `DoneButton`, `TaskBlock`, `DraftBlock`), `MachineBody.tsx` (Maintenance after Connection, only where `row.connection` exists), `curvyo-editor-wasm/src/session/machines/mod.rs` (`connection` is `None` for embroidery rows; `maintenance` is laser only) and `docs/design-system.md` ("Choice strip"). Decisions continue as **MU15 to MU31**, mismatches as **MUX7 to MUX13**.

## 13. Slice 2: the unit and Days (criteria 18 to 21, 26, 27)

### 13.1 Where the unit is chosen (criterion 18; MU15)

- **Only in the "Custom" draft** (3.2, MU6). A prepared pick is written at once, as built, in its own unit (13.4); it has no strip.
- **Draft block, top to bottom:**

| Line | Control | Look |
|---|---|---|
| 1 | **Name** `EntryField` 196 px, then the 28 px trash (removes the draft at once, no arming, as built) | as 3.3 |
| 2 | **Unit** Choice strip (`PresetStrip`), 228 px, the family's units (13.2), **Job hours** pressed at first | strip look of the design system |
| 3 | **Interval** `EntryField` 112 px, its unit inside follows the strip ("h", "d", "m") | as 3.3 |

- **Tab order:** Name, Unit (one Tab stop; Left and Right move and select, no wrap), Interval.
- **A unit selection** changes the Interval's unit, accessible name and range at once; the typed text stays and is checked on its next commit. A selection never saves the draft by itself; the draft is saved, as built, when Name and Interval are both valid on a commit.
- **After saving** there is no strip: the unit cannot change (criterion 18). The saved task shows its unit by the Interval's unit and prefix (13.3).

### 13.2 Units per family and the strip's rows (criterion 29; MU16)

Measured at 14 px: "Job hours" about 78 px, "Spindle hours" about 104 px, "Cut metres" about 86 px, "Days" about 48 px (cell padding included). Rows are fixed, so no platform font moves a cell:

| Family | Row 1 | Row 2 |
|---|---|---|
| Laser | **Job hours**, **Days** | none |
| CNC | **Job hours**, **Spindle hours** | **Days** |
| Plotter | **Job hours**, **Cut metres** | **Days** |
| Embroidery (Frage 1dyh B) | no strip: Days is the only unit (15.3) | |

The cells' accessible names are the full words. The strip's name is "Unit".

### 13.3 A saved task per unit (criteria 19, 20, 35; MU17)

| Unit | Interval field | Counter line | Chip |
|---|---|---|---|
| Job hours | prefix "Interval", unit "h", one decimal; name "Interval, hours" | "3.2 of 10 h · since 9 Dec" | "Interval is 0.1 to 100,000 h." (built) |
| Spindle hours | prefix **"Spindle"**, unit "h", one decimal; name "Interval, spindle hours" | "3.2 of 10 h · since 9 Dec" | "Interval is 0.1 to 100,000 h." |
| Days | prefix "Interval", unit "d", whole; name "Interval, days" | "3 of 30 d · since 9 Dec" | "Interval is 1 to 3,650 days." |
| Cut metres | prefix "Interval", unit "m", whole; name "Interval, metres" | "12.4 of 100 m · since 9 Dec" (counter to 0.1 m) | "Interval is 1 to 1,000,000 m." |

- **Spindle hours and Job hours both write "h"** (criterion 29). A saved Spindle hours task is told apart by its field prefix "Spindle" (same length as "Interval", fits 112 px) and its accessible names; the counter text stays as the criterion gives it (MUX8).
- **Due** as built: the "Due" pill, the counter in `--field-invalid` ("31 of 30 d", "101.2 of 100 m"), the badge and the row pill count every unit alike.
- **Cut metres above 99,999** scroll inside the 112 px field, as long names do.
- **Days and the connector's clock:** the app shows what the connector sends; it never counts days itself. Offline (`Last seen`), a Days task shows its last known counter, not a projected one (MU18).
- **Interval change** keeps the counter and judges due at once (criterion 21), as built for hours.
- **Mark done** on a Days task: "0 of 30 d · since <today>"; on a counter already 0 nothing changes and no entry is written (criterion 22). The button stays pressable (permit over refuse); the call goes to the connector as any Mark done (the app does not judge the counter), busy after 150 ms as built.

### 13.6 Damaged data (criterion 24; MU31)

- **Connector of the build before reading the new `service.json`:** it keeps `service.json.damaged` and starts without tasks. The app shows what it is sent: the section with no tasks (owner: heading with "+ Task"), no extra line. If the architect's protocol carries a "damaged" flag, the section shows one 12 px muted line "Update the connector to keep maintenance tasks" instead (`adrs.md`); without it, nothing.
- **Unreadable or damaged last-known state on this device:** read as never reached: "Not reachable" while offline; the live state replaces it on the next read.

### 13.4 Prepared tasks and their units (criteria 18, 30; MU19)

- A prepared pick is written at once in **its own unit**: Job hours for every prepared task except **"Check collet and spindle"**, which is **Spindle hours**.
- To use another unit the maker picks "Custom" (MUX7).
- **Pick rows** keep the built look: name left, interval right ("100 h"). The Spindle row's accessible name says "Check collet and spindle, 100 spindle hours"; the visible detail stays "100 h" (a longer detail would cut the 24-character name).

### 13.5 A task of an unknown unit (criterion 37; MU20)

From a newer connector:

- **Owner:** line 1 the name as plain 14 px text (196 px, not a field) and the trash; line 2 **Mark done** (112 px); line 3 12 px muted **"Update the app"**. No Interval field and no counter (the app cannot read it). History as 14.
- **Member and offline:** the plain line with the name left and "Update the app" right (muted); a member keeps Mark done.

## 14. Slice 2: History (criteria 22 to 25; MU21 to MU23)

- **Where:** the last line of a task's block, under the counter line (owner), under Mark done (member), under the plain line (offline). Only when the task has at least one entry (a task of slice 1 with a last done shows that one entry, criterion 24).
- **Folded row (criterion 23):** a 20 px button over the 228 px column (36 px under a coarse pointer): `ChevronRight` 12 px muted, 4 px, **"History"** 12 px `--panel-muted-fg`. `aria-expanded`, `aria-controls` the list; accessible name "History of Clean lens".
- **Unfolded:** `ChevronDown`, and under it a `<ul>` of up to 10 read-only lines, newest first, 12 px / 16 px, `--panel-muted-fg`, tabular, 2 px apart, indented 16 px (under the word):
  - "9 Dec · 12.4 of 10 h", "9 Dec · 31 of 30 d", "9 Dec · 0.4 of 1 m": the counter at the reset, the interval of that time, the unit word of the task;
  - a date in another year adds it: "9 Dec 2025 · 12.4 of 10 h";
  - a line too long for 212 px is cut with an ellipsis; the full text is its accessible text.
- **Fold state:** starts folded; kept with the tab's open rows (`machinesTabMemory.ts`, key per machine and task), as the Safety notices chevron (MU22).
- **Mark done while unfolded:** the new entry appears at the top in the same frame; the eleventh drops the oldest (criterion 22). Nothing is announced.
- **Delete:** the armed soft red covers the whole block, History included; deleting removes it (criterion 25).
- **Keyboard:** the chevron row is the only Tab stop (after Mark done); Enter or Space folds; the lines are plain text read in order.
- **No notice and no field** (criterion 23).

## 15. Slice 3: other families (criteria 28 to 38)

### 15.1 The section on CNC and plotter rows (criteria 28, 32; MU24)

- **Where:** after the Connection group of a maker's CNC or plotter body, exactly as the laser's (3.1): `row.connection` exists for both (`mod.rs` `plotter_connection`, `cnc_connection`); `maintenance` becomes true for them.
- **Everything of sections 1 to 8 and 13, 14 holds:** heading, "+ Task" pick, blocks, member view, the six states of section 5, inline delete, badge and row pill.

### 15.2 Prepared tasks per family (criterion 30)

| Family | Pick rows (name, detail) then "Custom" |
|---|---|
| CNC | "Lubricate rails" "50 h"; "Check collet and spindle" "100 h" (Spindle hours); "Vacuum the machine" "10 h" |
| Plotter | "Clean the blade holder" "20 h"; "Replace the blade" "50 h" |
| Embroidery | "Custom" only |

The one-row list for embroidery stays a pick (one control for every family; criterion 30 "offers Custom only").

### 15.3 Embroidery (Frage 1dyh default B; MU25, blocked, see MUX9)

- **Precondition:** an embroidery row has no connection today (`mod.rs`: `connection: None`, no `connection` in `curvyo-embroidery-core`), and `MaintenanceGroup` needs the connector address. Nothing here is built until the architect gives the embroidery record a connector address (MUX9).
- **With a connector address:** the embroidery body gets the plotter's Connection group, then Maintenance:
  - directly under the heading line, for owner and member, live and offline: one 12 px `--panel-muted-fg` line **"Counts days only: embroidery jobs do not pass the connector."** (spec text, Frage 1dyh B; two lines at 228 px); not in the browser build, older-connector or "Not reachable" states;
  - no Unit strip: a draft is Name and Interval in days ("d", "Interval, days");
  - the "+ Task" pick offers "Custom" only.

### 15.4 "This job type is not measured" (criterion 34; MU26)

- **Where:** a Cut metres task's block, a 12 px `--panel-muted-fg` line under the counter line (owner), under the plain line (member, offline).
- **When:** while the connector's task state says the last job on this connector could not be measured; it leaves with the next measured job or Mark done. The counter is unchanged either way.
- **Source:** a flag per task (or per connector) in `ServiceTasks` (architect, `adrs.md`; MUX10). Without that flag the line is not built; the app never guesses from the dialect.

### 15.5 Badge and pill (criterion 36)

The badge counts due tasks of every family and connector ("Machines, 2 maintenance tasks due"); the row pill as built.

## 16. Texts of slices 2 and 3 (each at most 70 characters)

| Text | Where |
|---|---|
| "Unit"; "Job hours", "Spindle hours", "Cut metres", "Days" | strip name; cells |
| "Interval", "Spindle"; "h", "d", "m" | Interval prefix; units |
| "Interval, hours", "Interval, spindle hours", "Interval, days", "Interval, metres" | field names |
| "3 of 30 d · since 9 Dec", "12.4 of 100 m · since 9 Dec" | counter lines |
| "Interval is 1 to 3,650 days.", "Interval is 1 to 1,000,000 m." | chips |
| "History"; "History of <task>"; "9 Dec · 12.4 of 10 h" | fold row; its name; entries |
| "Update the app" | unknown unit |
| "Lubricate rails", "Check collet and spindle", "Vacuum the machine", "Clean the blade holder", "Replace the blade" | pick rows |
| "Counts days only: embroidery jobs do not pass the connector." | embroidery section |
| "This job type is not measured" | Cut metres task |

## 17. Decisions for veto (Proposal), slices 2 and 3

- **MU15** The Unit strip is only in the Custom draft, between Name and Interval; a prepared pick has its own fixed unit.
- **MU16** Strip rows: laser one row; CNC and plotter break before Days; embroidery no strip.
- **MU17** A saved Spindle hours task shows the prefix "Spindle" in its Interval field.
- **MU18** Offline, a Days counter shows its last known value, never a projected one.
- **MU19** "Check collet and spindle" is written in Spindle hours; another unit means Custom.
- **MU20** A task of an unknown unit shows its name, Mark done, trash (owner) and "Update the app".
- **MU21** History is a 20 px fold row at the end of the block, only with an entry.
- **MU22** The fold state is kept with the tab's open rows.
- **MU23** Entries read "9 Dec · 12.4 of 10 h", newest first, the year only when it differs.
- **MU24** CNC and plotter take the section after Connection, as the laser.
- **MU25** Embroidery: the 1dyh B line under the heading, Days only, "Custom" only.
- **MU26** "This job type is not measured" is a muted line on a Cut metres task while the connector flags the last job.
- **MU27** Mark done on a zero counter is pressable and changes nothing.
- **MU28** The embroidery pick keeps the pick look with one row.
- **MU29** No notice anywhere in slices 2 and 3.
- **MU30** Task edits stay non-undoable (connector state, MU12), units and history included.
- **MU31** Damaged data: an older connector's empty start shows as an empty list; an unreadable local state reads as "Not reachable".

## 18. Mismatches, slices 2 and 3

- **MUX7 (criteria 18 and 30):** criterion 18 says "a prepared task is always in Job hours", and criterion 30 gives "Check collet and spindle" Spindle hours. Criterion 30 also says "the unit being editable before the task is added", but the built prepared pick is written at once (slice 1, accepted). Default MU19: the spec drops "a prepared task is always in Job hours" (or says "in its listed unit") and strikes "the unit being editable before the task is added".
- **MUX8 (criterion 29):** "3.2 of 10 h" is the text for both Job hours and Spindle hours, so a saved task does not show which. Default MU17.
- **MUX9 (criterion 28, embroidery), blocking for embroidery only:** embroidery profiles have no connection (no connector address in the record or the row). The section cannot be built from these notes. The architect decides whether the embroidery record gains a connector address (a record format change not named in criterion 37). Until then criterion 28 holds for CNC and plotter, and embroidery shows no section.
- **MUX10 (criterion 34):** the trigger of "This job type is not measured" needs connector state. Default MU26; the architect names the flag in `adrs.md`.
- **MUX11 (slice 3 "Try", "a 100 mm square against a 0.4 m task"):** criterion 35's range starts at 1 m. Default: the Try uses a 1 m task and three runs of the square (1.2 m, due); the range stays.
- **MUX12 (criterion 23, "a chevron and the word 'History', 12 px muted"):** the row's height and hit target are not given. Default section 14: 20 px over 228 px, 36 px coarse.
- **MUX13 (criterion 37, "shows its name and 'Update the app'"):** whether a counter shows is not stated. Default MU20: no counter.

## 19. Implementer checklist, slices 2 and 3

- `DraftBlock`: the Unit strip per family (13.2) and the Interval's unit, name and chip per unit.
- `TaskBlock`, `PlainTask`: unit-aware Interval prefix, unit and counter text; the unknown-unit form; the History fold with its memory key; the not-measured line.
- `service_picks_json` per family with each pick's unit.
- `MachineBody` / `mod.rs`: `maintenance` for CNC and plotter; embroidery only after MUX9 is decided.
- Embroidery: the 1dyh B line; no strip.
- Local last-known state keeps units and history (offline view).
