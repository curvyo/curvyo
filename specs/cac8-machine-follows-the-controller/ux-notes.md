# UX notes: Machine follows the controller (`cac8`)

ux-engineer, 2026-12-20. Covers slices 1 and 2, which are built together as one PR (ADR notes MS6). Slices 3 and 4 have an outline only (sections 10 and 11). Where `specification.md` and [adrs.md](adrs.md) disagree, these notes follow `adrs.md`, which was checked against the code at `77dcfad06`. Everything marked **(Proposal)** is vetoable at the demo.

Checked against the built `frontend/src/components/workbench/MachinesTab.tsx` (`MachineGroup`, the page's Machine group and its state row), `MachineBody.tsx` and `MachineSizeOffer.tsx` (the `0131` offer row in the Machines tab), `MotionGroup.tsx` (Read from machine), `components/machinePane/SettingsTab.tsx`, `specs/3q0n-machine-setup-and-jog/ux-notes.md` sections 0 and 1, `specs/0131-controller-bed-size/ux-notes.md`, `specs/0174-laser-job-quality/ux-notes.md` section 2, `specs/0118-machine-control/ux-notes.md` sections 2 and 7, `docs/design-drafts/2026-11-machine-families/ux-unify.md` sections 4.1 to 4.5, and `docs/design-system.md` ("Interaction conventions", "Hidden, not disabled", rows "Machine block", "Machine size offer (`0131`)", "Controller block (`0127`)", "Read from machine (`0174`)").

Rules applied: nothing changes by itself (Frage 0bj4 B); no toast and no dialog; no notice after a success; no hint text; nothing moves under the pointer (`0029` P31); no popping panel section (the block is a state, present only while a difference exists, like the "Differs from profile" state row). Light theme only. No new colour token, no new component kind.

## 1. Where the differences show

The customer's case: he connects, his page is a 400 x 400 mm mill, and the controller's travel is 300 mm. He looks at his **page**. He changes `$130` in the **Settings tab** and presses Write. He looks at the **pane**. The differences show in those two places, and only there. Both places render one component.

| Place | When the operator is there | What Take from machine writes |
|---|---|---|
| **Page's Machine group** (Document tab of an output page, `MachineGroup`), in its state-row slot under the profile row | at connect, while designing or preparing the page | the page's copy **and** the machine's record, in one undo step "Take from machine" (ADR notes MS4, the path of `use_machine_size`) |
| **Machine pane, Settings tab**, between the bar and the state line slot, outside the table's scroll | after Read, Write or Load and Write (slice 2) | the same as on the page when the **active page** uses the pane's machine (the page-bound rule of `3q0n` UX 6.4); otherwise the machine's record in one step "Take from machine", and the pages follow through the Machines tab's existing offer (`ux-unify` 4.5, Frage 434 C) |

**Not shown (Proposal):**
- **The Machines tab's machine body.** `MachineSizeOffer` goes (section 9) and nothing replaces it there. The body is folded by default, so it is not seen at once. A third list of the same values would be the "lot of small stuff" the customer dislikes. After a Take, the body's fields show the new numbers. A laser's Motion group state lines read "From machine" there, because Take sets the read marks (MS5).
- **The Operations tab's machine footer.** No list there. Its two accepted warning lines ("Laser mode differs …", "Max power differs …", `0118` W9) **stay unchanged**: they speak at Start, about the job about to burn, which is a different moment. Both clear after a Take, because the profile then equals the controller.
- **A drawing or sketch page.** It has no Machine group. The differences wait on the output page and in the pane.

Both places show the differences of **one machine**: the page's machine, or the pane's machine. Each paired app shows its own differences against its own record (criterion 9).

## 2. The block

The component is new: `components/workbench/MachineDifferences.tsx`. It has `role="group"`, named by its title line.

```
Differs from machine                         [Take]   line 1, 28 px
Work area           400 × 400 → 300 × 400 mm          rows, 20 px each
Z travel                         100 → 80 mm
Spindle max          24,000 → 10,000 rpm
```

- **Line 1** (28 px, the look of the "Differs from profile" state row):
  - **Title:** "Differs from machine", 12 px `--panel-muted-fg`, left.
  - **Take from machine**, at the right edge: the state row's symbol button (`ICON`, 28 x 28, 36 coarse), Lucide `Import` 16 px at 1.5 px stroke. The glyph is "into Curvyo" and is not the `Download` of the Settings tab's Read **(Proposal)**. Its tooltip is "Take from machine", `side="left"`, and its accessible name is "Take from machine".
  - One press acts. It is not armed, because it is one undo step and writes nothing to the controller.
  - It is not greyed during a job. The work area is editable during a job too, as in `0131`.
- **Rows** (20 px each; a row whose text does not fit wraps its value under the name to 36 px):
  - The field name at the left, 12 px `--panel-muted-fg`.
  - At the right edge, 12 px `--toolbar-icon` tabular: Curvyo's value, " → ", the machine's value, then the unit once. The arrow is what Take does.
  - The rows are a `dl`. Each `dt` holds the name. Each `dd` holds the visible text, `aria-hidden`, plus a screen-reader-only text: "Curvyo 400 mm, machine 300 mm". The arrow is never read.
- **Rows are not controls:** no Tab stop, no hover, no single-row take (section 5).
- **Order:** Work area, X travel, Y travel, Z travel, then the rates X Y Z, then the accelerations X Y Z, then Max power or Spindle max, then Laser mode. The size of the machine comes first because that is what the customer ran into.
- **Width:** the Document tab's 228 px column and the pane at 360 px both hold one line per row. "Work area 400 × 400 → 300 × 400 mm" is about 220 px. Longer numbers wrap as above.

### 2.1 What one row reads

Names are those of the field the maker can find. A visible profile field keeps its name. A value with no profile field on screen uses the Settings tab's name without "max" or the `$` number (**Proposal**).

| Field (MS2, MS3) | Laser row | CNC row | Value text |
|---|---|---|---|
| work area (following area, or area larger than the travel) | Work area | Work area | "400 × 400 → 300 × 400 mm" |
| remembered travel X, Y (only with a marker, MS3) | X travel, Y travel | X travel, Y travel | "400 → 300 mm" |
| `$132` | none (a laser has no Z travel) | Z travel | "100 → 80 mm" |
| `$110` to `$112` | Rapid X, Rapid Y (Motion group names) | X max rate, Y max rate, Z max rate | "6,000 → 5,000 mm/min" |
| `$120` to `$122` | Acceleration X, Acceleration Y | X acceleration, Y acceleration, Z acceleration | "1,000 → 2,000 mm/s²" |
| `$30` | Max power | Spindle max | "1,000 → 255" (no unit); "24,000 → 10,000 rpm" |
| `$32` | Laser mode | none | "Off → On" |

- **Numbers:** lengths in **millimetres** with up to 3 decimals and no trailing zeros ("400", "412.5"), whatever the page's display unit, because this compares with the controller and the Settings tab, which speak mm **(Proposal**; `0131` V2 used the display unit when the Work area line stood above it, and that line has left the page). Rates, accelerations, power and rpm are whole numbers with locale grouping, as the profile rounds them (MS2). The minus sign is U+2212. The `×` is used as in `0131`.
- **CNC rates and accelerations** have no field in the CNC machine body (`ux-unify` 4.3), but they are in the record and are used by the estimate. The row names them, and after Take they live in the record without a visible field. This is acceptable for slice 1 **(Proposal)**. Showing them in the CNC body is a separate request.

## 3. States

The machine has a connector, is paired, and the last `Welcome`, `SettingsRead` or `SettingsWritten` carried `ControllerSettings` (GRBL and grblHAL, MS1). Call that state "reported".

| State | Line 1 | Rows |
|---|---|---|
| Browser build; no connector; not paired; connection lost; `NoController`; a controller that sends no settings (Smoothieware, Duet, LinuxCNC, plotters) | absent, no place | absent |
| Reported, nothing differs | **its 28 px place is kept, empty, `aria-hidden`** | absent |
| Reported, something differs | "Differs from machine" + Take from machine | one per field |
| After Take | the empty kept place | gone |
| After Undo of that Take | back | back |
| A value outside its range, not finite, or not answered | | no row for it (criterion 6) |
| A job is running or paused | as reported (the values are the connector's last read, MS1) | as reported |

- **Controller without settings:** nothing shows. There is no row, no place, no notice and no error. That is not a fault of the machine.
- **The kept place.** As `0131` V3 did, the 28 px place stays while the machine is reported. It stays whether or not anything differs, and through the press. So the place under the pointer is empty after Take, and nothing slides into it. The rows under line 1 leave, and what follows the block moves up by their height, below the pointer. The place appears and leaves only when a controller with settings arrives or leaves, never because of a press **(Proposal**, the accepted `0131` precedent).
- **Page and the other differences state.** The Machine group's state slot can hold "Differs from profile" or "Not in your machines" (`ux-unify` 4.1) and this block together. The block comes first, then the existing state row. **Amended 2026-12-21 (UX review):** the block stands above the state row, so a Take, which makes the block leave, slides nothing under the pointer: the state row keeps its place.

## 4. Take from machine

- **Press, page's Machine group:** the page's copy takes every differing value and the page resizes about its origin corner (`0131` criterion 2). A user record takes the same values in the same step. A built-in machine has no connector and so never shows the block. History: one step **"Take from machine"** (**Proposal**). The rows leave because Take would change nothing more (MS2).
- **Press, Settings tab:**
  - When the active page uses the pane's machine, the press is the same as on the page.
  - Otherwise it writes the record in one step "Take from machine", and the Machines tab's offer "2 pages use Bed mill. Update them too?" handles the pages (`ux-unify` 4.5). Until then, a page of that machine shows "Differs from profile" with Reset, as after any record edit.
  - Nothing is written to the controller and no Settings row changes. The Settings table is the controller's.
- **Focus after the press:**
  - On the page, the focus goes to the profile button, as after Reset from profile (`0131` section 5).
  - In the Settings tab, it goes to Read.
  - The same applies when the block leaves while its button has focus (connection lost, an undo elsewhere).
- **No notice.** Nothing visible confirms the press. The page frame, the History step and the empty place are the feedback. There is no screen-reader line either: the focus move reads the profile button's name, and the History entry is the record.
- **Undo** (Ctrl+Z, History) restores the page and the record. The rows come back.
- **Write failure** of the record while the page copy did change: the alert "Could not save the machine." (`role="alert"`, `--field-invalid`, 3 s). It is the Machine group's write alert with `ux-unify` 4.4's word, and it is not "Nothing was changed", which would be false **(Proposal)**.
- **A second press** at the same point hits the empty place.

## 5. One button, no single-row take

There is **one Take for all rows**. A row cannot be taken on its own **(Proposal)**. The customer asked for "one button", and 13 small buttons are what he dislikes. To keep one value of his own, the maker presses Take, then types that field again in the Machines tab. For the work area, that makes it "own" from then on (section 6), so it is not offered again. A refusal memory is out of scope (spec).

## 6. Work area: following, own, larger (MS3)

| Profile | Controller | Rows |
|---|---|---|
| No marker yet (first connect after this ships), area 400 × 400, travel 300 × 400 | | **Work area 400 × 400 → 300 × 400 mm**. There is no X travel row, because there is no marker yet (MS3). |
| Marker 400 × 400, area 400 × 400 (following), travel now 300 × 400 | | Work area "400 × 400 → 300 × 400 mm", X travel "400 → 300 mm" |
| Marker 400 × 400, area 350 × 250 (own), travel now 300 × 400 | | X travel "400 → 300 mm" and Work area "350 × 250 → 300 × 250 mm", because the area is now larger than the travel and Take caps it |
| Marker 400 × 400, area 350 × 250 (own), travel unchanged | | none: an own area smaller than the travel is never offered |

- **First connect with a deliberately smaller area and no marker.** MS3 counts that area as following, so a row offers to grow it ("300 × 300 → 400 × 400 mm"). The maker either leaves it, or presses Take and types the smaller area once in the Machines tab; from then on the area is own and the row does not return. This is a one-time cost of the "no marker" rule, named here so the demo does not surprise (section 12, item 3).
- **Objects outside a smaller area** (criterion 5): Take moves, deletes and blocks nothing. The page frame shrinks on the canvas, the objects stick out of it, and the existing line in the Operations tab's Output group names them ("2 items lie outside the work area", `family_group.rs`). On a mill the existing Export check blocks the job file until they are moved (`curvyo-cnc-core/src/checks.rs`). The block adds no text about it.

## 7. Member and owner

- **A member** sees the same block in both places, and Take works (criterion 8). It changes the member's own record and page and writes nothing to the machine. In the member's read-only Settings tab, the block sits under the bar as for an owner. The member's state line "Only an owner changes machine settings." follows it.
- **An owner** sees the same. Locks (`3q0n` slice 2) do not apply: Take writes no controller setting.

## 8. Keyboard, focus and `aria`

- **Tab order:**
  - On the page: profile button, "…", the existing state row's buttons, **Take from machine**, then what follows the Machine group.
  - In the Settings tab: Read, Write, Load…, Save…, **Take from machine**, the table body (`3q0n` 1.8).
  - The rows are no Tab stops. Enter or Space presses Take. There is no shortcut.
- **Names:** the block is `role="group"` with `aria-labelledby` on its title, and the button has `aria-describedby` on the title. A row reads "Work area, Curvyo 400 × 400 mm, machine 300 × 400 mm".
- **Live region:** **one** polite sr-only `role="status"` at app level, keyed by machine (as `3q0n` D36 does for the tool change), not one per place: the Document tab and the Settings tab can be on screen together and must not read the same thing twice. It reads "Differs from machine: Work area, Z travel" **only** when the set of differing fields changes from empty to not empty, or gains a field. It does not read when values within the set change, and it does not read on every `Welcome` push, which arrives after each controller turn whose info changed. It never reads after Take or when the block leaves.
- Escape does nothing to the block. In the Settings tab, Escape closes the pane as before (`3q0n` 0.6).

## 9. What is removed (slice 1, same PR as the code, MS5)

- **Machines tab, laser body:** the `MachineSizeOffer` row under Width and Height, with its 28 px place and its "Work area W × H" announcement. The file goes.
- **Machines tab, laser Motion group:** the **Read from machine** button at the heading's right, its greyed causes and its busy state. The state lines "From machine", "Entered by hand", "Default" and "Max feed" stay. After this change, Take sets "From machine".
- **Settings tab:** Read and Write no longer fill the profile. `3q0n` UX 1.9 ("Rows that are also profile fields … update the Machines tab fields after a read or write") is void.
- **Not removed:** the Operations footer's warning lines (`curvyo-ui-core::controller_warnings`, `0118` W9) and the job check "Laser mode is off ($32=0)" on Send. They are accepted behaviour at Start (section 1).
- **History names:** "Use machine size" and "Read from machine" are no longer produced. The only new one is "Take from machine".

## 10. Slice 3 outline: pick a machine from the database

- The picker is `1n95` slice A's, and these notes add no second one. It is reachable from the Machines tab's per-family **+ Machine**, and from the machine pick of **Add page** for a laser or CNC page. The list holds every entry of the release.
- A pickable entry is an ordinary row: name, and line 2 "400 × 400 mm · GRBL". An entry of an unknown controller kind, or a placeholder, is listed `aria-disabled` at 40 %, with line 2 reading "Not supported yet" or "Known, not yet described". No entry is left out without words (criterion 17).
- A pick is one step. The page has the entry's work area. The entry's vendor settings arrive as changed rows of the Settings tab (dot, revert), which only Write sends (`1n95` criterion 4).
- After connecting, the block of section 2 names only what the controller reports otherwise (criterion 19). Full notes come with `1n95` slice A.

## 11. Slice 4 outline: the machine's tool table

- **Place (Proposal):** a fourth tab **Tools** in the Machine pane, after Settings, for a CNC machine with a connector, for owner and member. The strip's `itemWidth` drops to 64 so that four cells fit at 360 px. There is no new pane.
- **Rows:** T number, pocket (from the changer, MS7; "—" without a changer), length (mm), feed, plunge, spindle speed and step-down, each an `EntryField` in a grid row. Delete is the inline delete confirm (`useDeleteArm`: the row turns `--destructive-soft`, a second press removes, no dialog). **+ Tool** is at the end of the list.
- **A member,** or a lost connection: read-only plain text. The state line under the bar reads "Edit while connected to <connector>" when offline, and "Only an owner changes the tool table." for a member.
- A changed `base` refuses the write with the connector's words in the failure line and shows the current table.
- A doubtful value is flagged in the row (invalid look with the reason as description), never refused (criterion 25).
- Full notes come when `bkdk` slice 1b is scheduled.

## 12. For the product owner and the architect

1. **Places.** The spec names "the machine's own block (where `0131` shows it today)". After `ux-unify` 4.1, that block is the Machines tab body. These notes use the page's Machine group and the Settings tab instead (section 1). Criterion 4's "one undo step on the page" holds on the page and, for the active page, in the Settings tab.
2. **Criterion 12 and the slice 2 demo.** On the first Take after this ships there is no marker. The customer's case therefore reads **"Work area 400 × 400 → 300 × 400 mm"**, not "X travel: Curvyo 400, machine 300". An X travel row exists only after a first Take has stored the marker (MS3). The demo text and criterion 12 need this.
3. **MS3 and a smaller area without a marker** (section 6) offer to grow it once. The alternative rule is "no marker and the area smaller than the travel counts as own". It would never offer to grow, so a too-small profile would never learn its real size. These notes keep MS3. The architect may weigh it.
4. **Other open pages of the machine** after a Take on one page: MS4 writes the active page and the record. These notes have the other pages show "Differs from profile" with Reset, as after any record change (`ux-unify` 4.5, "not asked"). If they should follow in the same step, that is the architect's.
5. **`controller_warnings` stays** (section 1). Its two lines overlap the Laser mode and Max power rows in meaning, at another moment (Start). Removing them would change accepted behaviour (`0118` W9, `0127` G19, G34) and is the customer's call; a possible follow-up, not part of this story.
6. **Settings tab Take with the active page on another machine:** the `ux-unify` 4.5 offer appears in a Machines tab body the operator may not be looking at. The pages then show "Differs from profile" with Reset, which covers it.
7. **Criteria 1 and 7** (read at connect, not during a job): moot by MS1. The rows also show during a job, from the last values.
8. **Criterion 2 tolerance:** MS2's "Take would change it" replaces the fixed 0.01 for rates, power and rpm.

## 13. Design-system rows (land with the build)

- **New row "Machine differences (`cac8`)":** sections 2 to 8 in short.
- **"Machine size offer (`0131`)":** removed. Point to the new row.
- **"Machine block (profile picker)":** the "Since `0131`" sentence is replaced by "Since `cac8`: the differences block in the state slot".
- **"Controller block (`0127`)":** "a differing Travel is offered in the Machine block" now points to the new row; the warning-line sentence stays.
- **"Read from machine (`0174`)" section:** removed. In "Hidden, not disabled", drop the `0174` Read from machine exception.

## 14. Implementer and tester checklist

- The comparison is MS2's `differences` per family, in Rust. The view gives TS rows of name, Curvyo text, machine text and spoken text. TS only lays out.
- The live-region rule of section 8 is decided from the set of fields, in the view.
- **Browser check**, on the virtual GRBL with `$130=300` and a 400 x 400 mm mill page:
  1. Connect. The Machine group shows "Differs from machine" and "Work area 400 × 400 → 300 × 400 mm".
  2. Press Take twice at one screen point. The page is 300 x 400, there is one History step "Take from machine", and the second press hits the empty place.
  3. Press Ctrl+Z. The row returns.
  4. In the Settings tab, set `$132` to 80 and Write. The Z travel row shows under the bar without any further press.
- **The removals:** no "Use machine size", and no "Read from machine" anywhere in the DOM; the footer's warning lines unchanged.
