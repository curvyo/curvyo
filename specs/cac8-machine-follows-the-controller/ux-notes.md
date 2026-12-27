# UX notes: Machine follows the controller (`cac8`)

ux-engineer, 2026-12-20. Covers slices 1 and 2, which are built together as one PR (ADR notes MS6). **2026-12-22:** slice 3 in full (section 10, against criteria 17 to 20 and 29 to 34 and the architect's MS9 to MS17; amended the same day to the spec's final criteria and to MS14 and MS15, so sections 10, 12 and 14 now agree with both). **2026-12-27:** slice 4 in full (section 11, against criteria 21 to 28 and 35 to 41 of the same day; open points in section 12, items 17 to 25). Where `specification.md` and [adrs.md](adrs.md) disagree, these notes follow `adrs.md`, which was checked against the code at `77dcfad06`. Everything marked **(Proposal)** is vetoable at the demo.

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

## 10. Slice 3: pick a machine from the database

ux-engineer, 2026-12-22. Checked against the built `MachinesTab.tsx` (`AddMachine`, the `0171` top row), `InlinePickList.tsx` (`PickRow` with `heading`, `group`, `status`, `disabled`; the `replacement` box), `panel/AddPageGroup.tsx` and `PagesBlock.tsx` (the `0098` Add page group, still rendered), `AddPagePlus.tsx` and `lib/addPagePlus.ts` (the `7v46` box), `MotionGroup.tsx` and `session/machines/fields.rs` (`motion_view`), and `docs/design-system.md` rows "Fonts tab", "Search field" (Fonts), "Document formats library", "Machines tab", "Add page group (`0098`)", "Add page list (`7v46`)" and "Hidden, not disabled". The criteria's "+ Machine" is the `0171` top row's **Add machine** today (section 12, item 9).

Rules applied: one component in every place (criterion 33); no popup, no dialog, no toast; no notice after a pick; no hint text; the row and field looks that exist. No new colour token.

### 10.1 Where the pick lives

| Place | Opens from | A pick does |
|---|---|---|
| **Machines tab** | the top row's **Add machine** (`0171` UX 1.2), which today opens the predefined pick | adds an own machine, one step "Add machine"; **no page changes** and the active page stays (the `0171` Add machine rule) |
| **Add page group** (panel, `0098`), for a Laser or CNC page | a full-width **Add machine** button under its Machine list | chooses a new machine for the page to be added; the group's **Add** then makes the machine and the page in **one History step**, the family's Add page step ("Add laser page" or "Add CNC page", MS15), and the page has the entry's work area (criterion 18) |

- **One component (criterion 33):** `components/workbench/MachinePick.tsx`, the search field, the grouped list, the release line and the variant box. Both places render it. In the Add page group it shows only the chosen kind's family.
- **Machines tab, no page change (Proposal).** `0171` Add machine adds a machine and leaves every page alone. A database row behaving otherwise beside a built-in row would be two rules in one list. A Machines-tab pick does not switch the active page either (**Proposal**, 2026-12-22). The new row's own **Add page** (`FilePlus2`, built) makes a page of it in one step; the page's Machine group list offers it as any own machine. Criterion 18, the slice 3 demo and Frage s0vx say exactly this since 2026-12-22.
- **The canvas Add page box (`7v46`) is unchanged (Proposal).** The customer approved it as "own machines only, no predefined ones" (Frage cgkx B). It has no machine pick, and criterion 33 excludes it by name, as it excludes the Set up tab. A machine picked anywhere is an own machine afterwards and so gets its row there.
- **Add page group for Laser and CNC only** (criterion 33). Plotter and Embroidery pages keep the group as built: the database has no entries of those families. Offering their built-ins there as well would be a later option (section 12, item 14).
- **Not the Set up tab.** `1n95` A-4 and A-8 say "Set up, step 1". Slice 3 does not put the pick there. It stays with `1n95` slice F, which will render this same component.
- **Not the page's Machine group list** (the profile button's inline list). It keeps listing own machines.

### 10.2 The open pick

```
[+ Add machine                 ] [⇈]   top row, button aria-expanded
[⌕ Search machines          (×)]       28 px, 4 px under the top row
┌──────────────────────────────┐       rows scroll inside, at most 320 px
│ ⚡ Laser                   41 │       family heading, 24 px, sticky
│   Machine database           │       caption
│   Acme Diode 20              │       row: name
│   400 × 400 mm · GRBL        │            line 2
│   Acme Mega X  …             │
│   Not supported yet (ruida)  │       unavailable row, muted
│   Built in                   │       caption
│   Generic GRBL laser         │
│   600 × 400 mm · GRBL        │
│   Blank laser machine        │
│   Default numbers            │
│ ⛏ CNC                  …     │
└──────────────────────────────┘
Machine database v1 · 71ac7d9          release line, 24 px
```

- **Search field:** the Fonts tab's "Search field" look: full width, 28 px, white ground, `Search` 16 px inside left, placeholder "Search machines", the 24 px clear button "Clear search" while it holds text. It is the first element of the open pick, and the focus goes to it when the pick opens. It filters as typed: a case-insensitive substring of the name or the vendor.
- **Rows** scroll inside a box of at most 320 px (`overflow-y: auto`, `overscroll-behavior: contain`, `scrollbar-width: thin`, as the `7v46` list). With about 80 rows in the flow of the Machines tab, the search field and the release line would otherwise leave the screen.
- **Family heading:** the built heading row of `0171` MP9 (24 px, kind glyph 16 px, the word 12 px semibold `--panel-muted-fg`), now **sticky** at the top of the scroll box, as the Fonts headers are. At the right, 12 px muted tabular: the number of rows of the family ("41"), and "13 of 41" while the search holds text **(Proposal)**. Family order is `0171`'s: the page's family first, then Laser, Plotter, Embroidery, CNC. A family with no matching row has no heading.
- **Captions,** only in a family that has database rows: "Machine database" over the database run, then "Built in" over the built-ins and Blank. These are the `group` captions `InlinePickList` already draws. Plotter and Embroidery have no captions, as today.
- **Order within a family (Proposal):**
  1. the database run: pickable entries A to Z, then "not supported yet" A to Z, then "known, not yet described" A to Z, then any "cannot be read";
  2. the built-in run, as today;
  3. **Blank <kind> machine** last, as `0171` UX 1.3 says.

  The database comes first because the customer's complaint was that he could not find its machines. Built-ins and entries that look alike (a built-in and an entry of the same machine) both stay (**Proposal**, 2026-12-22; MS15). The caption says which is which.
- **Release line:** under the scroll box, 24 px, 12 px `--panel-muted-fg`, not a Tab stop. It reads "Machine database <PIN_TAG> · <first 7 of PIN_COMMIT>": "Machine database v1 · 71ac7d9" (Frage sd6m A, answered 2026-12-22; MS10; the tag `v1` exists at the pinned commit since 2026-12-23). It is a state label: it names the copy in this app.

### 10.3 Rows

Every row of the pick, built-ins and Blank included, has two lines **(Proposal)**: the name, then line 2. Database names are long ("<vendor> <model> <size>"), and a right-aligned detail would leave them about 100 px. The `PickRow` fields used are name, and `status` for line 2. `detail` stays empty.

| Entry | Name | Line 2 | Pickable |
|---|---|---|---|
| Pickable (`pick_state` pickable, MS15) | the entry's name, one line, ellipsis, the full name as tooltip only when cut | "<W> × <H> mm · <format>", the Machines tab's line 2 words ("400 × 400 mm · GRBL", "792 × 345 mm · grblHAL"); for an entry with variants, the first combination's values | yes |
| Controller kind the app does not know (MS14) | the name | "Not supported yet (<controller key>)", the key as the entry writes it ("Not supported yet (redline)") | no |
| Placeholder | the name | "Known, not yet described" | no |
| Entry that does not parse (MS13 and MS15; cannot happen past the gate, so a fixture test pins it) | the file name without `.toml` | "Cannot be read: <field>" ("Cannot be read: machine.work_area") | no |
| Built-in (`0171`) | as today | its built detail, now on line 2 ("600 × 400 mm · GRBL") | yes |
| Blank | "Blank <kind> machine" | "Default numbers" | yes |

- **Row size:** two lines, 40 px (44 coarse). The name is 12 px `--toolbar-icon`. Line 2 is the built `status` line, 11 px `--panel-muted-fg`, tabular. Hover is the built `--editor-accent-hover`.
- **Unavailable rows (component change):** the built `disabled` draws its reason in `--field-invalid`. That is right for a refusal, but a placeholder is no fault. `PickRow` gains `unavailable`: `aria-disabled`, `aria-description` with line 2, name and line 2 both `--panel-muted-fg` (5.0:1, no opacity), no hover ground, cursor default, a press does nothing. The arrows still reach it, so a screen reader hears why (criterion 17: no entry left out without words). "Cannot be read" keeps the red `disabled` look, because that one is a fault. Listing a row that cannot be picked is a recorded exception to "Hidden, not disabled" (section 13).
- **Accessible name:** "<name>, <line 2>" ("Acme Diode 20, 400 × 400 mm · GRBL").
- **No delete in the pick.** Entries and built-ins cannot be removed here. A machine made from an entry is an own machine. Its row in the Machines tab carries the built trash with the Inline delete confirm (`useDeleteArm`: row `--destructive-soft`, second press deletes, "Press again to delete <name>. Pages keep their copy.").

### 10.4 Variant choice (criterion 32)

A press on an entry with variants does not add at once. The list gives way to the variant box: the built `replacement` of `InlinePickList`, a box under the trigger in place of the list, the button still expanded.

```
Acme Mega X                              12 px semibold, the entry's name
Laser module                             axis label, 12 px muted
 ● 10 W diode                            28 px option rows
 ○ 20 W diode
 ○ 40 W diode
Extension
 ● None
 ○ Extension kit 800
400 × 400 mm · GRBL                      result line, 12 px muted tabular
[× Cancel]           [+ Add]             the inline form pair
```

- **Look:** the inline form box (`docs/ui-elements.md` §17: 1 px `--toolbar-icon` at 25 % border, 8 px radius, 8 px padding). In the Add page group (10.5) the axes stand in the group itself, without a box of their own.
- **One axis** is a `role="radiogroup"` named by its label: the entry's `axis`, first letter upper case, `_` and `-` as spaces **(Proposal)**. Its options are the variants' `name`s, one 28 px row each, in the entry's order. The chosen one has the List row selected look (`--value-fill`, 3 px `--editor-accent` inset bar, `aria-checked`). The first variant of every axis is preselected (criterion 32).
- **Result line:** the chosen combination's "<W> × <H> mm · <format>". It changes as an option changes. Add has `aria-describedby` on it.
- **Combination without a work area:** the result line reads "No work area for this choice." in `--field-invalid`. **Add** leaves the tree (Hidden, not disabled), and Cancel stays where it was. The axes do not move, so nothing moves under the pointer.
- **A value the chosen variants disagree on** stays unset and takes the family's default for a new machine (MS14). Nothing names it. The new machine's body shows the default.
- **Add** makes the machine from the chosen combination, one step "Add machine". The name is the combination's name (MS14). Then 10.6 applies. **Cancel** or Escape brings the list back with its search text, and the focus goes to the entry's row **(Proposal**; the built `reopen` focuses the trigger, so this is a small component change).

### 10.5 In the Add page group

- **Place:** under the Machine list (the `0098` listbox of the kind's machines) and above Cancel and Add. A full-width outline button **Add machine** (`Plus`), the `InlinePickList` trigger, opens `MachinePick` for the chosen kind's family under it. There is no family heading, because there is one family. The release line stays.
- **The database run only (amended 2026-12-23, Proposal; section 12, item 16).** Here the pick lists the family's database run under its caption "Machine database", and no "Built in" run and no Blank: the Machine list right above already holds the maker's own machines, and the group never offered built-ins before this story. A built-in becomes a page's machine as before, through the Machines tab. The Add machine button is absent for a kind whose family has no database entries.
- **A pick** closes the pick. It puts the entry as the **first row of the Machine list**, selected, and the focus goes to the Machine list (amended 2026-12-23), so Enter adds and Down reaches the own machines. Its line 2 reads "New · 400 × 400 mm · GRBL" **(Proposal**; "New" names the state: the machine does not exist yet). Nothing is created yet. An entry with variants shows its axes and the result line in the group, under the Machine list, while that row is selected.
- **Add** (or Enter, as `0098`) creates the own machine and adds the page with it in **one History step**, which History names as today's Add page of the family: "Add laser page" or "Add CNC page" (MS15, `add_page_with_database_machine`; the step criterion 18 calls "Add page"). One Ctrl+Z removes both. The page has the combination's work area and gets its copy and fixture sets as any added page. Then the `0098` rule follows: the group closes, the page is active, and its row has the focus. With a combination without a work area, the group's Add leaves the tree as in 10.4.
- **Cancel** (or Escape) closes the group and nothing is created. Choosing another row of the Machine list deselects the new row and hides its axes, but the row stays until the group closes. A second pick replaces it.
- **Kind change:** the new row and its axes go, because they belong to the old family.

### 10.6 After a pick in the Machines tab

- As `0171` UX 1.3: the pick closes, the new row is open and scrolled into view, its Name field is in rename with the text selected, and it gets "<name> 2" when the name is taken. No notice follows. The History step is "Add machine".
- **What the new machine holds** (MS14): kind, work area, controller as output format, max speed as Max feed (laser) or X and Y max rate (CNC), `S` maximum and air assist (laser), Z travel and spindle range (CNC). Everything else, and every value the entry lacks, is the family's default for a new machine. `travel_taken_mm` stays empty. The Connection group is empty, as for any new machine.
- **Laser Motion lines (decided 2026-12-22, MS14).** `profile_from` fills **Max feed only and leaves Rapid X and Y unset**, because `motion_view` reads a set Rapid as "Entered by hand", which a pick is not. Rapid X and Y then read "Max feed", with the same number. No new state word and no record field: "From the database" would need a record field, which criterion 34 rules out.
- **The vendor's settings** (`[settings]`, 6 entries today; MS16): nothing shows them in the Machines tab. They show once this machine is connected in the same session, because the pane shows no settings rows before a read (MS16): then the Settings tab shows them as changed rows, with the built dot and revert, and "Write" sends them. Locked rows are skipped, as on Load. They live only in this session; closing the app before Write drops them, and nothing says so (**Proposal**, 2026-12-22; criterion 18).

### 10.7 Then connected: what "Differs from machine" shows (criterion 19)

A picked machine has no read marks and no stored travel, so its work area counts as **following** (MS3). After the maker sets the connector and pairs, the block of section 2 compares the controller with the entry's values and the defaults:

| Profile after the pick | Controller reports | Rows |
|---|---|---|
| work area 400 × 400 (entry) | `$130=300`, `$131=400` | Work area "400 × 400 → 300 × 400 mm" |
| X and Y max rate 5,000 (entry) | `$110=5000`, `$111=5000` | none |
| Z max rate, the default | `$112=1000` | "Z max rate <default> → 1,000 mm/min" when they differ |
| accelerations, the default | `$120` to `$122` | one row each where they differ |

- The entry's values never overwrite what the controller reports. The block offers it, and Take from machine takes it (section 4).
- **Before or after Write of the vendor rows.** The block compares with what the controller reports **now**. When the vendor rows include `$130` and the maker writes them, the re-read reports the new value, and its row leaves on its own (slice 2). When the maker presses Take first, the profile takes the old controller value. Both are visible, and neither happens by itself. No text explains it.

### 10.8 Empty and failure states

| State | What shows |
|---|---|
| Search matches nothing | under the search field, in place of the rows: 'No machine matches "acme 50".' 12 px `--panel-muted-fg`, one line, no second line (the Fonts "Empty" rule) |
| A family with no database entries (Plotter, Embroidery) | its built-ins and Blank, without captions, as today |
| An entry that cannot be read | its row, red reason (10.3); never left out (MS13) |
| A combination without a work area | "No work area for this choice.", Add absent (10.4) |
| Writing the new machine fails (Machines tab) | the tab's built alert "Could not save the machine. Nothing was changed." (`role="alert"`, `--field-invalid`, 3 s); no row is added |
| Writing the record fails (Add page group) | the page is added with its copy; the alert "Could not save the machine." (section 4's text); the Machine group shows the built state "Not in your machines" with Save as machine |
| The page is refused (Add page group) | no step and no machine (the record goes back, MS15); the group stays open with the "New" row selected (**Proposal**) |
| No connector, no network, browser build | the same pick: the copy is in the app (criterion 33) |

### 10.9 Keyboard, focus and `aria`

- **Machines tab Tab order:** Add machine, search field, the list (one Tab stop, roving focus on the first row, or the last focused row), then Collapse all and the machine list. Tab out of the list closes the pick (built rule). Tab from the search field into the list does not close it.
- **Search field:**
  - Down goes to the first row of the list.
  - Enter picks the first pickable row that matches, as the Fonts search picks the first family. For an entry with variants it opens the variant box.
  - Escape clears the text; on an empty field it closes the pick, and the focus returns to Add machine.
- **List:**
  - Up and Down, Home and End move over the rows. Headings and captions are skipped; unavailable rows are reached.
  - Up on the first row goes back to the search field.
  - Enter or Space picks.
  - **A printable character goes to the search field** and is typed there, as in the Fonts tab. This replaces the built letter jump of `InlinePickList` while the list has a search (component change).
  - Escape closes the pick and returns the focus to Add machine.
- **Variant box:** the focus enters on the first axis's chosen option. Tab order: axis 1, axis 2, …, Cancel, Add. In an axis, Up and Down move and choose (radiogroup), with no wrap. Enter presses Add while Add is in the tree, and not on Cancel. Escape is Cancel.
- **Add page group Tab order:** Kind, Machine list, Add machine (and its open pick), the axes of a new row, Cancel, Add.
- **Names:**
  - the list is `role="listbox"` named "Machines to add";
  - the search field is named "Search machines";
  - the release line is plain text.
- **Live region (Proposal):** one polite sr-only `role="status"` in the pick reads "<n> machines" ("1 machine" for one, amended 2026-12-23) 500 ms after the search text last changed, and "No machine matches "<text>"." when nothing does. Nothing is read after a pick: the focus move to the Name field (Machines tab) or to the new page's row (Add page) reads the result.

### 10.10 Exact texts

"Add machine" · "Search machines" · "Clear search" · "Machines to add" · "Machine database" · "Built in" · "Blank <kind> machine" · "Default numbers" · "<W> × <H> mm · <format>" · "New · <W> × <H> mm · <format>" · "Not supported yet (<controller>)" · "Known, not yet described" · "Cannot be read: <field>" · "No work area for this choice." · 'No machine matches "<text>".' · "<n> machines" · "1 machine" · "This choice cannot be read." (the result line when the session's answer cannot be read; a fault, `--field-invalid`, Add absent) · "Machine database <tag> · <sha7>" · "<n> of <m>" · "Cancel" · "Add" · History "Add machine", "Add laser page", "Add CNC page" · alerts "Could not save the machine. Nothing was changed." and "Could not save the machine."

## 11. Slice 4: the machine's tool table

ux-engineer, 2026-12-27. Checked against the built `machinePane/MachinePane.tsx` (the strip, `MachineTab`, `openingTab`), `SettingsTab.tsx` (bar, member line, failure line), `ChangerSteps.tsx` (the Set up tab's Magazine step, which names pockets "Pocket 1" from index 0), `workbench/CncToolsTab.tsx` (the library's fold rows, "Not in your library", the Feeds fields), `EntryField.tsx` (`busy`, `keep`, `flagged`, `flaggedBy`), `InlinePickList.tsx`, the merged `machine-formats` v0.1.0 `gcode/config/changer.rs` (`Pocket { tool: u32, at_mm, pick_z_mm }`, no empty pocket), `specs/bkdk-canonical-machine-interface/ux-notes.md` 2.4 to 2.7 and 7.2 to 7.11 (the Outputs group, the closest built precedent: a connector-held record edited in the Machine pane), and `docs/design-system.md` ("Inline delete confirm", "Hidden, not disabled", rows "Outputs group (`bkdk` slice 2)", "Machine pick (`cac8`)").

Rules applied: no dialog, no toast, no notice after a success, no hint text; nothing moves under the pointer (`0029` P31); a list that grows on a press is not a popping section; the Outputs group's words wherever the same thing happens. No new colour token, no new component kind. All four families share the record, the messages and `curvyoctl`; the tab shows where a job has T numbers (Frage d8pk A).

### 11.1 Where the table lives

- **The Machine pane, a fourth tab "Tools"** after Settings: Set up, Jog, Settings, Tools for an owner; **Settings, Tools** for a member. Until now a member had one tab and no strip (the `h2` "Settings"). With two tabs the member now gets the strip too. `MachineTab` gains `"tools"`.
- **Strip width:** `itemWidth` 64 for every cell (was 76). Four cells are 256 px. At a pane width of 360 px the header's name span ("Bed mill · GRBL 1.1h") then has about 8 px and shows its ellipsis only. That is accepted (**Proposal**): the name is in the Machines tab row the pane was opened from, and the tab's own count line (11.3) names the connector.
- **Opening tab:** a remembered `tools` falls back to Settings where the tab is absent, as a remembered `jog` does today. An opener that asks for a tab is unchanged.
- **Region name:** the tab's body is `role="region"` named **"Tool table"**, so a screen reader hears what the list is. The visible word is "Tools" (criterion 38); see section 12, item 17 for the clash with the panel's Tools tab.
- **Not elsewhere:** the Machines tab's machine body, the page's Machine group and the panel's Tools tab (the library, `0161`) show nothing of the table. The panel's Tools tab stays the maker's library and does not mark which tools are in a table **(Proposal)**.

### 11.2 States of the tab

The first row that applies wins. "The connector" is the connector of the pane's machine, "the copy" is the table the machine's record holds (criterion 24), "connected" is a paired link that answered `Welcome`.

| State | Tab | Rows | Add tool | State line under the bar |
|---|---|---|---|---|
| Browser build (criterion 41) | absent | | | |
| Laser, plotter or embroidery machine (criterion 38, Frage d8pk A) | absent | | | |
| CNC machine without a connector address | absent | | | |
| Connected, the connector answered `UnknownType` (older connector, criterion 21) | present | the app's copy, read-only, when one exists (MS25, amended criterion 21); else none | greyed in place **"This machine needs a newer connector"** (the Outputs words, the tooltip carries the cause) | none (no state line) |
| Connected, the connector holds a table of a newer format than the app reads (criterion 36) | present | none | absent | `Info` 12 px + **"Needs a newer Curvyo to edit"** (bkdk 2.6's words) |
| Connected member (criterion 23) | present | read-only (11.7) | absent | **"Only an owner changes the tool table."** |
| Connected owner, the connector holds none (`null`) | present | none, and no empty text (the `qg91` 14.1 rule) | enabled | none |
| Connected owner, rows | present | 11.3 to 11.5 | enabled; greyed **"99 tools at most"** at 99 rows (criterion 35) | none |
| Not connected (out of reach, link lost, never connected), with a copy | present | the copy, read-only (11.7) | absent | **"Edit while connected to workshop-pi"** (criterion 24; the connector's name as the Connection group shows it) |
| Not connected, no copy | present | none | absent | the same line |

- **Connecting:** from the link's start until the `GetToolTable` answer, the tab shows the not-connected row (the copy, read-only, with its line). The answer then replaces it in one frame. Nothing flashes "empty" in between.
- **The role is known only from a live link** (`linkJson`: `owner` is `session.role !== "Member"`, and offline there is no session). So the member row applies while connected only. Offline, owner and member see the same row and the same line, "Edit while connected to workshop-pi". For a member that line is true as far as the app can know, and once connected the member line replaces it.
- **The state lines** are 12 px `--panel-muted-fg`, in the Settings tab's member-line place (under the bar, `px-3 pt-2`), not live. Each names a state, not a tip, as the Settings member line does.
- **Absent versus greyed:** Add tool is absent where the maker has no right or no link (member, offline: the line says why), and greyed where the maker has the right and the machine cannot take it (older connector, the limit), as in the Outputs group.

### 11.3 The bar and the list

```
[+ Tool]                        workshop-pi · 3     bar, 44 px (the Settings bar)
Not saved: Changed by another owner …               failure line, only after a failure
┌───────────────────────────────────────────┐
│ T1   Flat 6 mm                       [🗑] │       row, 40 px, folded
│      Pocket 1 · Length 42.5 mm            │
│ T7   Flat 3 mm                       [🗑] │       row, unfolded (11.4)
│      Pocket 3 · Length 38 mm              │
│ ▏ Library tool: Flat 3 mm                 │
│ ▏ [T 7      ] [Pocket 3            ▾]     │
│ ▏ [Name  Flat 3 mm                    ]   │
│ ▏ [Length      38 mm]                     │
│ ▏ Cutting values                          │
│ ▏ [Feed  1,200 mm/min] [Plunge  300 mm/min]│
│ ▏ [Spindle 18,000 rpm] [Step-down  1 mm]  │
│ T2   Tool 2                          [🗑] │
│      No pocket · No length                │
└───────────────────────────────────────────┘
```

- **Bar:** the Settings tab's 44 px bar. At the left the bar `Button` **"+ Tool"** (`Plus` 16 px, text "Tool", accessible name **"Add tool"**, criterion 22), owner only. At the right, 11 px `--panel-muted-fg`: **"workshop-pi · 3"** (connector name, number of rows), as the Outputs heading's count. It is plain text, no Tab stop.
- **Order (Proposal):** the stored order. A new row goes at the end. A number change does **not** re-sort, so a commit never moves a row under the pointer or the focus (P31). The job does not depend on the order (criterion 27). A push from another client shows that client's stored order.
- **Row** (40 px, 44 coarse; the library row of `CncToolsTab` and the Outputs row):
  - **Line 1:** the number "T7", 14 px `--toolbar-icon` tabular in a 32 px column, then the name, 14 px `--toolbar-icon`, one line, ellipsis.
  - **Line 2,** 11 px `--panel-muted-fg`, from the 32 px column, `·` separated:
    - the pocket, **only when the machine's config at the connector has a changer** (criterion 25): "Pocket 3", or **"No pocket"** when no pocket holds the row's number;
    - the length: "Length 38 mm", or **"No length"**;
    - **"Not in your library"** when the row's link names a tool the library no longer has (criterion 26; the library tab's word, section 12 item 21).
  - Under 440 px of pane width line 2 ellipsises at its end, and the full text is the row's description.
  - **The row is one button** (the fold, `aria-expanded`), as the library rows: a press or Enter or Space unfolds it, and a press on the unfolded row's line folds it. One row is unfolded at a time **(Proposal)**, as in the library tab.
  - **Delete,** owner only, at the right: the Inline delete confirm (`useDeleteArm`): a 24 px `Trash2`, not a Tab stop, named **"Delete T7 Flat 3 mm"**, armed **"Press again to delete T7 Flat 3 mm."**, the row `--destructive-soft`. `Delete` on the focused row button arms, `Delete` or `Enter` on the armed row removes. The second press sends one `SetToolTable` without the row (11.6). The row stays, the trash busy, until the answer.
- **Why the confirm, though nothing is lost for good:** a table write is **no History step** (Frage 0wpc B of `bkdk`, 2.4: a connector write is not undone by Ctrl+Z, which passes over it). So the delete is not reversible by Undo, and the Inline delete confirm applies.
- **Deleting a row whose number a pocket holds** leaves the pocket as it is (criterion 25). Nothing in the tab says so. The job check "T7 is in no pocket" names it at Send, as today.

### 11.4 The unfolded row

The fold body is the library's: a 2 px `--editor-accent` line at the left, 12 px inset, fields in a `flex-wrap`, 4 px apart. Fields are `EntryField`s with the label as prefix and the unit as suffix, the library's look. Widths: **160 px** each (two per line at 336 px of body), Name at the full width. Lines, top to bottom:

1. **The link line,** 12 px `--panel-muted-fg`, not a Tab stop. It reads **"Library tool: Flat 3 mm"** for a linked row, with the library tool's current name, which may differ from the row's copy. It reads **"Not in your library"** when the link is broken. A blank row has no line.
2. **Number** (prefix "T", whole 1 to 99, right-aligned, named "Tool number") and **Pocket** (11.5; only with a changer at the connector, as line 2).
3. **Name** (text, 1 to 40 characters, named "Tool name").
4. **Length** ("mm", 0 to 500, up to 3 decimals, may be empty, named "Length, mm").
5. The heading **"Cutting values"** (the library's 24 px `h4` look), then **Feed** ("mm/min"), **Plunge** ("mm/min"), **Spindle** ("rpm") and **Step-down** ("mm"). Each may be empty. The labels and units are the library Default row's (`CncToolsTab` `TOOL_FIELDS`). Every kind shows all four, because the table row has no kind **(Proposal)**.

- **One commit, one write** (criterion 38): Enter, Tab or blur commits a field. Escape reverts it (the `EntryField` rule). Each commit sends one `SetToolTable` with the whole table and the table's `base`.
- **Doubtful values (criterion 38, Proposal):** a value within criterion 35's range but beyond what this machine's record says it can do. It is stored as typed. The field is `flagged`, and its `flaggedBy` line under it (12 px `--field-invalid`) names the state:
  - Feed above the record's X or Y max rate: **"Above the machine's max rate 5,000 mm/min"**.
  - Plunge above the record's Z max rate: **"Above the machine's Z max rate 1,000 mm/min"**.
  - Spindle above or below the record's spindle range: **"Above the spindle's 24,000 rpm"**, **"Below the spindle's 8,000 rpm"**.

  Nothing else is doubtful. A number that no pocket holds is line 2's "No pocket", not a flag (criterion 35). The check is a Rust function of the view, with no I/O. Because no job reads the table's cutting values (Frage fr9x A), the mark only informs.
- **A member and every read-only state** show the same lines as plain label and value text ("Feed 1,200 mm/min"), with no frame and no Tab stop. A value left empty is not shown.

### 11.5 Pocket (criterion 25)

The merged changer has no empty pocket: every `Pocket` holds a `tool` number (`u32`, required). So "free" can only mean a pocket whose number **no other row of the table** uses.

- **Shown as "Pocket <i + 1>"**, the Set up tab's Magazine word (`ChangerSteps.tsx`: index 0 is "Pocket 1"). The dotted path `spindle.changer.pockets.<i>` appears only in a refusal's words (section 12, item 19).
- **The control:** an `InlinePickList` trigger, 160 px, label "Pocket 3" or "No pocket", named "Pocket". It opens under itself and pushes what follows down (the inline list rule). Rows, in pocket order, one line each:
  - a pocket that holds this row's number: "Pocket 3", selected (the List row selected look);
  - a pocket whose number no other row uses: "Pocket 4", line 2 "Holds T12" when that number is not this row's, pickable;
  - a pocket whose number another row uses: "Pocket 1", line 2 **"T1 Flat 6 mm"**, **unavailable** (the slice 3 `unavailable` row: listed with its reason, muted, reached by the arrows, a press does nothing). The built rule is that a pocket holding another row's number cannot be picked (criterion 25); it stays visible, so the positions do not skip (the slice 3 exception to "Hidden, not disabled", section 13).
  - There is no "None" row: no pocket can be emptied.
- **A pick** writes the **config**: one `SetMachineConfig` with the config's `base`, setting that pocket's `tool` to the row's number. Position and pick height stay as they are. The table's file is not touched. The trigger is busy until the answer, and then shows the stored pocket. When the row already sat in another pocket, the pick swaps: that pocket takes the picked pocket's old number, so no number is doubled (MS23, section 12, item 18 (a)).
- **Failure:** a stale config `base` is refused with `ConfigChanged`. The trigger shows the stored pocket, and the tab's failure line reads "Changed by another owner. Nothing was stored." Any other refusal reads "Not saved: <the connector's words>" there.
- **Every pocket holds another row's number:** the list shows them all unavailable. The row stays "No pocket".
- **A number change** of a row that sits in a pocket writes the table only (criterion 25: only the pocket pick writes the config). The pocket keeps the old number, so line 2 then reads "No pocket" (section 12, item 18).
- **Offline and for a member:** the pocket reads from the record's copy of the config (bkdk 2.5), as plain text.

### 11.6 Add a tool (criteria 22 and 26)

- **"+ Tool"** opens an `InlinePickList` under the bar, the button `aria-expanded`. It is the Machine pick's list look (10.2) without the search field and the release line, at most 320 px with its own scroll. Two captions:
  - **"From library"**: the maker's library tools in the library tab's order (built-ins, then own tools), each two lines: the name, and the library row's line 2 ("Ø 3 mm · 2 flutes"). The glyph of its kind is shown before the name, as in the library. A tool already in the table is listed **unavailable** with **"In the table as T7"** (criterion 26: at most once), reached by the arrows, a press does nothing.
  - **"Blank"**: one row "Blank tool", line 2 "No library link".
- **A pick** sends one `SetToolTable` with the new row at the end: the number is the lowest from 1 that no row uses (criterion 22), and it holds a copy of the library tool's name and Default row (criterion 26). A blank row is named **"Tool <n>"** with its number, and its other fields are empty **(Proposal**; a name may not be empty, criterion 35). The list closes at the press, "+ Tool" is busy, and the row appears on the answer, unfolded, with the focus in its **Number** field and the text selected **(Proposal)**: the number is what the maker sets to match the magazine.
- **Escape** or Tab out closes the list, and the focus returns to "+ Tool".
- **The library's empty case:** with no own tools, the four built-ins still fill "From library".

### 11.7 Read-only rows (member, offline, the copy)

- Rows as 11.3 without Delete. The fold works, and the unfolded body shows plain lines (11.4). The row button stays a Tab stop, because folding changes nothing.
- The pocket, length and cutting values are the copy's or the connector's. The copy is the last table seen (criterion 24).
- **Export job file** works from the copy in every state (criterion 24). Nothing in the tab says so: Export has never been greyed for being offline (R-SYS-002).

### 11.8 Writes, pushes, failures

All of `bkdk` 2.4, applied to the table:
- **Writing:** the committed field is `busy` and `keep` (`aria-readonly`, `aria-busy`, the typed text kept) until the answer, and then shows the stored value. Delete's trash and "+ Tool" are busy the same way. No History step (11.3).
- **`InvalidConfig`** (criterion 35): the field the path names takes the refusal look (`--field-invalid`, `aria-invalid`, the connector's words under it, path first: **"tools[1].number: 5 is used by tools[0]"**), and the focus stays. A path that names no field on screen (a hand-written table through `curvyoctl`) goes to the failure line, words as sent.
- **`ConfigChanged`** (criterion 22): the field keeps the typed text, shows the alert **"Changed by another owner"** under itself (`role="alert"`, 3 s), and every other row shows the current table from the pushed `ToolTable`. A second commit writes on the new `base`. For an add or a delete, the tab's failure line reads **"Changed by another owner. Nothing was stored."**, and the rows show the current table.
- **`OwnerRequired`** cannot come from this tab, because a member has no editable control. If it comes anyway (rights changed mid-session), the failure line reads "Not saved: Owner required", and the tab turns to the member row of 11.2.
- **Connection lost** before the answer: the field shows the copy's value. The failure line reads **"Not saved: Connection lost"** (an add or field) or **"Not deleted: Connection lost"**, and the tab turns to the offline row.
- **Failure line:** one `AlertLine` under the bar (`role="alert"`, 12 px `--destructive`, `CircleAlert` 14 px), the Settings tab's place. It stays until the next write from this tab or a tab switch.
- **A push** (another client, `curvyoctl tools apply`): rows take the new table silently, with no dot, sound or notice. A focused field keeps its uncommitted text, and its commit then meets `ConfigChanged` as above, so a push never overwrites typing unseen. The unfolded row stays unfolded while a row with its link or number exists. If it was deleted elsewhere, the body goes, and a focus inside it moves to the tab's region.

### 11.9 Keyboard, focus and screen reader

- **Tab order:** the strip, "+ Tool", the open add list (one Tab stop, roving), then per row the row button, then the unfolded row's fields (Number, Pocket, Name, Length, Feed, Plunge, Spindle, Step-down). The trash is not a Tab stop (Inline delete confirm). The count, line 2, the link line and plain read-only text are no Tab stops.
- **Row button:** Enter or Space folds or unfolds. Delete arms. Up and Down do nothing special (Tab moves), as in the library tab.
- **Pocket list and add list:** Up and Down, Home and End move; Enter or Space picks; unavailable rows are reached and do nothing; Escape closes the list and returns the focus to its trigger.
- **Escape order:** an open list, then a field's revert, then the pane closes (`3q0n` 0.6, unchanged).
- **Focus after:**
  - an add: the new row's Number field;
  - a delete: the next row's button, else the previous row's, else "+ Tool";
  - a pocket pick: the Pocket trigger;
  - a state change that removes the focused control (connection lost, member, a row deleted elsewhere): the tab's region.
- **Names:** the row button "T7, Flat 3 mm" with the description "Pocket 3, Length 38 mm". The list is `ul` named "Tool table". Fields are named by label and unit ("Feed, mm/min"). The add list is `role="listbox"` named "Tools to add", and the pocket list "Pockets".
- **Announced:** only failure lines and field refusals (`role="alert"`, `aria-invalid` with the words as description). **Never announced:** a write done, a push, a state change of the tab, a doubtful mark (it is the field's description, read on focus).
- **No new shortcut.**

### 11.10 Jobs (criteria 27, 39, 40)

Nothing new is drawn. A job tool linked to a table row shows the table's number wherever a number shows today: the Toolpath view, the Operations panel, the canonical job, the file and the tool-change comment. Any other tool takes the next number no row uses. There is no mark saying a number comes from the table: the number itself is the result, and a mark would be a hint. On a page whose machine is not the connected one, the numbers are per job, as today.

### 11.11 `curvyoctl tools` (criterion 37)

- `curvyoctl tools print`: the stored table as JSON on stdout, nothing when none, exit 0.
- `curvyoctl tools apply <file>`: on success, no output and exit 0 (no notice after a success). A refusal is printed on stderr in the connector's words, path first ("tools[1].number: 5 is used by tools[0]"), exit 1. A member gets **"Owner required"**. A `ConfigChanged` in the race between its own read and its set gets **"Changed by another owner. Nothing was stored."**

### 11.12 Texts of slice 4 (each at most 70 characters)

Built after the first review (round 1): "Saving" is no text of the tab. An edit made while the last write waits for its answer or push is kept in the session and goes out on the new base after the push, in the order made; the field stays busy. A row's second line is 11 px `--panel-muted-fg` like the library rows, a row is 44 px high on a coarse pointer, and the Blank tool in the add list has no glyph. A damaged copy of the table reads as the state line "The machine's tool table does not read: <why>" and refuses Export and Send like a newer one.

| Text | Where |
|---|---|
| "Tools"; region "Tool table" | strip cell, tab region |
| "+ Tool" / "Add tool"; "workshop-pi · 3" | bar button (text / name), count |
| "This machine needs a newer connector"; "99 tools at most" | Add tool's causes |
| "Only an owner changes the tool table."; "Edit while connected to workshop-pi"; "Needs a newer Curvyo to edit" | state lines |
| "T7"; "Pocket 3"; "No pocket"; "Length 38 mm"; "No length"; "Not in your library" | row lines |
| "Library tool: Flat 3 mm"; "Cutting values"; "Tool number", "Pocket", "Tool name", "Length", "Feed", "Plunge", "Spindle", "Step-down" | unfolded row |
| "Holds T12"; "T1 Flat 6 mm" | pocket list line 2 |
| "From library"; "Blank"; "Blank tool"; "No library link"; "In the table as T7"; "Tool <n>"; "Tools to add" | add list, new blank row |
| "Delete T7 Flat 3 mm"; "Press again to delete T7 Flat 3 mm." | trash |
| "Above the machine's max rate 5,000 mm/min"; "Above the machine's Z max rate 1,000 mm/min"; "Above the spindle's 24,000 rpm"; "Below the spindle's 8,000 rpm" | doubtful marks |
| "Changed by another owner"; "Changed by another owner. Nothing was stored."; "Not saved: <words>"; "Not deleted: <words>"; "Not saved: Connection lost"; "Not saved: Owner required" | failures |
| "Owner required" | `curvyoctl` stderr |

## 12. For the product owner and the architect

1. **Places.** The spec names "the machine's own block (where `0131` shows it today)". After `ux-unify` 4.1, that block is the Machines tab body. These notes use the page's Machine group and the Settings tab instead (section 1). Criterion 4's "one undo step on the page" holds on the page and, for the active page, in the Settings tab.
2. **Criterion 12 and the slice 2 demo.** On the first Take after this ships there is no marker. The customer's case therefore reads **"Work area 400 × 400 → 300 × 400 mm"**, not "X travel: Curvyo 400, machine 300". An X travel row exists only after a first Take has stored the marker (MS3). The demo text and criterion 12 need this.
3. **MS3 and a smaller area without a marker** (section 6) offer to grow it once. The alternative rule is "no marker and the area smaller than the travel counts as own". It would never offer to grow, so a too-small profile would never learn its real size. These notes keep MS3. The architect may weigh it.
4. **Other open pages of the machine** after a Take on one page: MS4 writes the active page and the record. These notes have the other pages show "Differs from profile" with Reset, as after any record change (`ux-unify` 4.5, "not asked"). If they should follow in the same step, that is the architect's.
5. **`controller_warnings` stays** (section 1). Its two lines overlap the Laser mode and Max power rows in meaning, at another moment (Start). Removing them would change accepted behaviour (`0118` W9, `0127` G19, G34) and is the customer's call; a possible follow-up, not part of this story.
6. **Settings tab Take with the active page on another machine:** the `ux-unify` 4.5 offer appears in a Machines tab body the operator may not be looking at. The pages then show "Differs from profile" with Reset, which covers it.
7. **Criteria 1 and 7** (read at connect, not during a job): moot by MS1. The rows also show during a job, from the last values.
8. **Criterion 2 tolerance:** MS2's "Take would change it" replaces the fixed 0.01 for rates, power and rpm.
9. **Slice 3, "+ Machine".** Done 2026-12-22: criteria 17 and 33 name the `0171` top row's **Add machine** and the `0098` Add page group, and criterion 33 excludes the `7v46` box and Set up. `1n95`'s own wording is its owner's.
10. **Slice 3, where a pick changes a page.** Done 2026-12-22: criterion 18, the demo and Frage s0vx (A, answered 2026-12-22) say a Machines-tab pick changes no page and an Add page pick makes machine and page in one step (10.1, 10.5). Not switching the active page is a **Proposal**, vetoable at the demo. **Open for the PO:** criterion 18 and s0vx quote the step as "Add page"; History shows "Add laser page" or "Add CNC page" (MS15, `adrs.md` "Where a criterion cannot be met"). Wording such as "one undo step, the family's Add page" would make the three files read the same.
11. **Slice 3, Motion lines.** Done 2026-12-22: MS14 fills Max feed only, and Rapid X and Y stay unset (10.6).
12. **Slice 3, vendor rows are session-only** (MS16, criterion 18; **Proposal** 2026-12-22, no Frage): closing the app before Write drops them silently, and they show only after a connect in the same session. Keeping them would need a record-only field and a record format step (MS16's own consequence).
13. **Slice 3, `MachinePick` changes `InlinePickList`** in four small ways: a search field with a printable-character hand-off, the `unavailable` row kind, a 320 px inner scroll with sticky headings, and Cancel of the `replacement` returning the focus to its row. The architect may prefer a separate component that reuses the row and caption parts; the looks stay as written.
14. **Later option, not slice 3:** the Add page group's Add machine for Plotter and Embroidery pages (built-ins and Blank only). No criterion asks for it.
15. **Slice 3, one step for machine and new page.** Done 2026-12-22 (MS15): `add_page_with_database_machine` through `machine_step_adding_page`, with today's Add page body moved into `add_laser_page_in` and `add_cnc_page_in`; a profile becomes a machine through `new_own_machine`, split out of `add_machine`. There is no two-step fallback.

16. **Slice 3, criterion 33 "the same pick" (2026-12-23, for the PO).** Both places render the one component and list the same database run with the same rows, captions, release line, search and variant box. They differ by place only in what sits beside the run: the Machines tab adds "Built in" and Blank; the Add page group has none, because its Machine list holds the own machines (10.5, Proposal). Criterion 17 holds in both (every database entry listed). If "the same pick" is meant to include the built-ins, the Add page group needs a built-in path through `add_page_with_database_machine`'s one step.

**Slice 4 (2026-12-27):**

17. **The tab's word "Tools" (for the PO).** The CNC page's panel already has a **Tools** tab, the maker's library (`CncToolsTab`), and the Machines tab body has a "Tools" group for some families. A second "Tools" in the Machine pane holds a different list. These notes keep the word that criterion 38 fixes, and name the region "Tool table". **Recommendation:** the tab text **"Tool table"**. With per-cell widths (Set up 56, Jog 40, Settings 68, Tool table 80, 244 px in all) it fits at 360 px. If the PO agrees, criterion 38's "**Tools**" and 11.1 change together.
18. **The pocket has no empty state (for the architect and the PO, criterion 25).** `Pocket.tool` is a required `u32` (`machine-formats` v0.1.0 `changer.rs`), so no pocket can be emptied. Criterion 25's "a pocket ... that holds another tool is not offered (the owner clears it first from its own row)" has no operation behind "clears". These notes define "free" as a pocket whose number no other row uses (11.5). Two consequences needed a rule, both settled in the build:
    - **(a) Moving a row** from pocket 2 to free pocket 4 sets pocket 4 to the row's number, and pocket 2 keeps it. Two pockets would then hold one number. **Built (MS23):** the pick swaps: pocket 4 takes the row's number, and pocket 2 takes pocket 4's old number, in the same `SetMachineConfig`. No number is doubled or lost, and positions and pick heights stay. A pick of a free pocket for a row that has no pocket replaces that pocket's old number, which no row holds (a pocket another row's number sits in is refused by name, "Pocket 2 holds T2 Two"). Criterion 25 says so (2026-12-27).
    - **(b) A number change** of a row that sits in a pocket leaves the pocket on the old number, and the row then reads "No pocket" (11.5). **Recommendation:** keep that, since only the pocket pick writes the config, and the row shows the result at once. The alternative is a second write of the config on a number commit (two `base`s, two failure paths).
19. **Pocket numbering (for the PO).** The UI says "Pocket 1" for index 0, as the Set up tab's Magazine step does. Criterion 25's test "pick pocket 2 ..., `pockets[2].tool == 5`" reads 0-based. It should say which one is meant; these notes read "the second pocket" as "Pocket 2" = `pockets[1]`.
20. **Criteria 21 and 24 disagree on the older connector (for the PO).** 21: `UnknownType` means "no table, no row". 24: "the connection is lost (or the connector is an older one) ... shows its copy". Settled by MS25 (amended criterion 21, Proposal): with an older connector the tab shows the app's copy read-only, a greyed "+ Tool" whose tooltip says "This machine needs a newer connector", and no state line; jobs are numbered per job. "(or the connector is an older one)" and its "Edit while connected" cause are dropped from criterion 24.
21. **"Not in the library" (for the PO, criterion 26).** The library tab already says **"Not in your library"** for a copy the library lacks. These notes use that word for a broken link, so one state has one word. Criterion 26's quoted "not in the library" should read the same.
22. **Criterion 25's "—" (for the PO).** A machine without a changer at the connector shows **no** pocket part in line 2 and no Pocket field, rather than "—" on every row. Only a machine with a changer shows "Pocket 3" or "No pocket" (11.3). Criterion 25 could read "shows no pocket".
23. **Try-it step 3, a stale file (for the PO).** Criterion 37 has `tools apply` read the `base` itself just before the set, so a stale **file** cannot give `ConfigChanged`. Only a race between two writers can. The demo step "with `curvyoctl tools apply` and a stale file see the `ConfigChanged` refusal" should become "edit in the app between `print` and `apply`: `apply` stores over it with the base it read" or be dropped. The stale-base case is shown by two app windows (step 3's first half).
24. **The doubtful marks (11.4)** compare with the machine's record (max rates, spindle range), not with the controller's live values. They are a Rust function of the view. If the PO finds them more than criterion 38 asks for, the smallest form is spindle only.
25. **Criterion 38's "one row per tool ... each an entry field" (for the PO and the tester).** Eight fields do not fit one row at 360 px, so a row folds (11.3, 11.4): folded, it shows line 1 (number and name) and line 2 as the readout (pocket, length). Unfolded, one row at a time, it holds the eight entry fields. Criterion 38 could read: "one row per tool showing its T number, name, pocket and length; the unfolded row holds T number, name, pocket, length, feed, plunge, spindle speed and step-down, each an entry field that stores on commit". The tester unfolds a row before looking for its fields.

## 13. Design-system rows (land with the build)

- **New row "Machine differences (`cac8`)":** sections 2 to 8 in short.
- **"Machine size offer (`0131`)":** removed. Point to the new row.
- **"Machine block (profile picker)":** the "Since `0131`" sentence is replaced by "Since `cac8`: the differences block in the state slot".
- **"Controller block (`0127`)":** "a differing Travel is offered in the Machine block" now points to the new row; the warning-line sentence stays.
- **"Read from machine (`0174`)" section:** removed. In "Hidden, not disabled", drop the `0174` Read from machine exception.
- **Slice 3:** new row "Machine pick (`cac8`)" (written 2026-12-22, after "Machine differences (`cac8`)"). With the build: "Machines tab" (Add machine opens `MachinePick`; two-line rows; database run before the built-ins), "Add page group (`0098`)" (Add machine under the Machine list; the "New" row) and "Hidden, not disabled" (add the exception: unavailable database rows are listed with their reason, criterion 17).
- **Slice 4:** a new row **"Tool table (`cac8`)"** after "Outputs group (`bkdk` slice 2)", sections 11.1 to 11.9 in short (place, states, row, fold body, pocket pick, add list, writes). Amend:
  - **"Machine pane":** wherever the strip is described, the fourth cell, `itemWidth` 64, and a member's two-cell strip;
  - **"Hidden, not disabled":** extend the slice 3 exception to the add list's "In the table as T7" rows and the pocket list's taken pockets;
  - **"Inline delete confirm"**, "Used by": add the tool table's rows, because a connector write is no History step.

## 14. Implementer and tester checklist

- The comparison is MS2's `differences` per family, in Rust. The view gives TS rows of name, Curvyo text, machine text and spoken text. TS only lays out.
- The live-region rule of section 8 is decided from the set of fields, in the view.
- **Browser check**, on the virtual GRBL with `$130=300` and a 400 x 400 mm mill page:
  1. Connect. The Machine group shows "Differs from machine" and "Work area 400 × 400 → 300 × 400 mm".
  2. Press Take twice at one screen point. The page is 300 x 400, there is one History step "Take from machine", and the second press hits the empty place.
  3. Press Ctrl+Z. The row returns.
  4. In the Settings tab, set `$132` to 80 and Write. The Z travel row shows under the bar without any further press.
- **The removals:** no "Use machine size", and no "Read from machine" anywhere in the DOM; the footer's warning lines unchanged.

**Slice 3:**
- `pick_state` and the order of 10.2 come from Rust (the listing JSON of MS15, in order, with line 2 text). TS only lays out and filters.
- **Golden listing** (criterion 34, MS15): one line per entry of the vendored release with its state and line 2 text exactly as 10.3 words them; it shows three states. The fourth, "Cannot be read: <field>", has its own golden line in the fixture test `an_entry_that_cannot_be_read_is_listed_with_its_field`.
- **Browser check:**
  1. Machines tab, Add machine. The search field has the focus. Type "grbl". The heading counts read "<n> of <m>". Clear with Escape.
  2. Scroll to a placeholder and to a "Not supported yet (redline)" row. Each is reached by the arrows, and a press does nothing.
  3. Pick a pickable laser entry. The row is open in rename, with one History step "Add machine". Its Rapid lines read "Max feed".
  4. Pick the entry with variants and press Cancel. The list returns with the focus on that row. Pick it again and change one axis. The result line changes. Press Add.
  5. Pages, Add page, CNC, Add machine, pick a CNC entry. The "New" row is selected. Press Add. The new page has the entry's work area, with one History step "Add CNC page". Ctrl+Z removes both the page and the machine.
  6. On the virtual GRBL with `$130=300`, set the new machine's connector. The Machine group shows "Work area <entry> → 300 × <entry> mm". For an entry with `[settings]`, the Settings tab now shows its vendor rows as changed rows.

**Slice 4:**
- The tab's state (11.2), the row lines, the link line, the doubtful marks, the pocket list with its free and taken rows, and the add list with its unavailable rows come from Rust as view JSON. TS only lays out, folds and arms.
- One write per commit: a test counts one `SetToolTable` per field commit, add and delete, and one `SetMachineConfig` per pocket pick with the table's file unchanged.
- **Fields live in the unfolded row** (section 12, item 25): unfold a row before looking for its eight entry fields.
- **Browser check** (the spec's six try-it steps, virtual GRBL as a router, `--state-dir /tmp/curvyo-connector-sim`):
  1. Open a CNC page's Machine pane. The strip reads Set up, Jog, Settings, Tools. Tools shows the bar "+ Tool" and "<connector> · 0", with no rows and no text.
  2. "+ Tool", pick a library tool. The row appears unfolded as T1, with the focus in Number and its copy of the Default values. Pick the same tool again: it is listed "In the table as T1" and does nothing. Add "Blank tool": it becomes "T2 Tool 2". Edit T1's Length to 42.5: line 2 reads "Length 42.5 mm". Delete T2: the row turns soft red, and the second press removes it. Ctrl+Z does not bring it back.
  3. Type Spindle 30000 on a machine whose spindle maximum is 24,000: the field is flagged with "Above the spindle's 24,000 rpm", and the value is stored.
  4. Restart the connector with the same state dir: the same rows. With a second app window as owner, edit in one: the other shows it silently. Commit a field in the second window that the first changed: "Changed by another owner" under the field, and a second commit stores.
  5. Pair the second window as a member: strip Settings and Tools, the rows as plain text, "Only an owner changes the tool table.", no "+ Tool" and no trash.
  6. Stop the connector: the copy, read-only, with "Edit while connected to <connector>". Export the job with the T1 tool: its `T` is 1 (with T7 typed: `T7`, and the job's other tool `T1`).
  7. With a config that has a changer: line 2 shows "Pocket <n>" or "No pocket". Pick a free pocket: the Set up tab's Magazine shows the row's number in that pocket. A pocket of another row is listed with its row's number and name, and does nothing.
  8. An older connector (a build before this slice): no rows, "+ Tool" greyed "This machine needs a newer connector", jobs numbered as before.
