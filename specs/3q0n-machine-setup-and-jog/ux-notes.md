# UX notes: Machine setup and jog (`3q0n`)

Status: **Final for slices 1, 1b, 2 and 3** (ux-engineer, 2026-12-13, after the customer accepted the screen spikes). The appendix (Jog, points, devices, tool change, ATC, test runs, calibration) is **not final**: it keeps the spike decisions until those slices get their own notes. Everything marked **(Proposal)** is vetoable at the demo.

The spikes in `spikes/` are throwaway static mock screens (HTML plus a 1440 x 900 PNG each), not product code. These notes replace them for slices 1 to 3: an implementer builds from this file, not from the spikes.

**Light only.** The app has no dark theme (`docs/design-system.md` line 11).

Rules applied throughout: no hint labels, no success notices, nothing opens by itself in the panel, operations are tools, deletes are inline (`useDeleteArm`), a full bar gets an expandable second row, permit over refuse. No new colour token. The assistant's questions are content (one line each), not hints.

## Settled where the spec and the spikes differed

The lead reconciles `specification.md` with these (the spec is not edited here).

| # | Topic | Decision | Spec |
|---|---|---|---|
| D1 | Jog tab before slice 4 | **Absent until slice 4** (Proposal). Slice 1 leaves the Operations footer pad and its Jog toggle exactly as built; slice 4 moves the pad into the Jog tab, removes the footer pad and turns the toolbar's Jog into "open the pane on Jog" in one step. So the pad is never in two places and never moves twice, and slice 1 stays the settings slice. | Slice 1 "What changes in the demo": "slice 1 ships **Jog**"; Slice 4 "What changes in the demo": "slice 1 already moves the existing pad there" |
| D2 | Tabs not built or not allowed | **Absent from the strip, never greyed.** A strip with one tab is not drawn (section 0.4). | Slice 1 "What changes in the demo": "A tab appears when it has content" (agrees) |
| D3 | Tab memory | **Per computer**, like the font preview's mode (`curvyo.machine-pane`, field `tab`). | Slice 1 "What changes in the demo": "the last-used tab is remembered per session" |
| D4 | Group index | **None**. The sticky group heading names the group; the accepted spikes have no index. | Slice 1, first bullet: "a thin group index at the top jumps to a group (Proposal)" |
| D5 | Range of a value | Only in `EntryField`'s refusal message ("Between 0 and 65,535"), never shown on focus. Closes the old open item. | Slice 1, first bullet: "a one-word range in the editor's own validation" (agrees) |
| D6 | Member and the Set up tab | Absent for a member (as the spec says). A member's pane shows Settings only, read-only. | Slice 2 "What changes in the demo": "Set up and Jog tabs are absent for a member" (agrees) |
| D7 | Lock text | The spike's short state line; owner and date move to the lock glyph's accessible name and tooltip, and into the state line when one owner set every lock (section 3.1). | Slice 2 "What changes in the demo": "Locked at the connector by <owner name> on <date>. Lifted only at …" |
| D8 | Header and footer lines | One multi-line field each (the accepted spike), not a list of rows with Add and Delete. | Slice 3 "What changes in the demo": "a list of lines, one per row" |
| D9 | Program group and roles | Profile data, saved like a Machines tab field; locks do not apply. A member sees the Program group read-only like every other row (Frage qytx B, S3-C8); only an owner edits it. | Slice 3 "What changes in the demo" and S3-C8 (agree) |
| D10 | `$11`, `$12` | In Motion (motion planning), not in "Directions and inputs" as the spike drew them (Proposal). | Slice 1, second bullet: lists the settings, no groups for them |
| D11 | Switch rows read "On" / "Off" | The accepted spike's look: the visible word is the value. A deviation from `docs/ui-elements.md` §6 ("the label … does not change with the state"), accepted for table rows only, where the row already shows the name. Named by `aria-labelledby` = row name + value word, so the visible word is in the name. | none (`ui-elements.md` §6) |

## 0. The Machine pane (all slices)

### 0.1 Opening it: the toggle in the machine body

- **Where:** `components/workbench/MachineBody.tsx`, the first row of the body: **Add page** at the left, the toggle at the row's right end (spike `01`, the blue 28 px button).
- **Component:** new `components/workbench/MachinePaneToggle.tsx`, a copy of `components/cnc3d/PreviewToggle.tsx`: 28 x 28, `rounded-[5px]`, 1 px `--toolbar-icon` at 60 % border, glyph `SlidersHorizontal` 16 px at 1.5 px, pressed look (`--toolbar-icon-active-bg` ground, `--toolbar-icon-active-fg` glyph) while the pane is open **for this profile**.
- **Names:** tooltip "Machine settings"; `aria-label="Machine settings of Generic GRBL router copy"` (the pattern of "Add page of …"); `aria-pressed`; `aria-controls` the pane's id.
- **In the tree** for every profile that is not built-in and whose output dialect is in the GRBL family (GRBL, GRBL M3, grblHAL, GRBL-STM), laser or CNC, with or without a connector. **Absent** on a built-in profile, a plotter, an embroidery machine and an export-only dialect.
- **Pending dot (Proposal):** while the pane is closed and this profile has changed rows (1.6), a 6 px `--editor-accent` dot with a 1 px `--panel-bg` ring sits at the toggle's top right (the bar row 2 dot), and the description reads "Changed: 2 settings".
- **Press:** opens the pane for this profile; pressed again, closes it. With the pane open for another profile, a press switches the pane to this profile and keeps the tab. A mouse press returns the focus as the other toggles do; a key press moves the focus into the pane (0.6).

### 0.2 The pane

- **Pane kind:** `"machine"` in `frontend/src/lib/sidePaneStore.ts` (`PaneKind`), claimed and released as `cncPanelStore` does, so it is the one side pane (opening it closes the font preview, the 3D preview and the others). New store `lib/machinePaneStore.ts`: open profile id, current tab, the remembered tab.
- **Mount:** `App.tsx` beside `CncPreviewPane`, inside `CanvasArea` with `minimums = { pane: 360, drawing: 360 }`. Split, divider (`SplitDivider`), Full view and Close behave exactly as the font preview and the 3D preview (`docs/design-system.md`, "Font preview", row "Pane"). Default split width **488 px** at a 1440 px window (Proposal), kept as a share with the view state.
- **Region:** new `components/machinePane/MachinePane.tsx`, `<section role="region" aria-label="Machine settings">`, columns: header, the tab's body (flex 1, its own scroll), the tab's footer.
- **Profile deleted** while shown: the pane closes.

### 0.3 Header

A copy of `CncPreviewPane`'s header: 44 px (`h-11`), `--panel-bg`, 8 px padding, 1 px bottom line `--toolbar-icon` at 25 %.

- Order: tab strip (0.4), 12 px, subject line (flex 1, 12 px `--panel-muted-fg`, ellipsis), Full view, 4, Close.
- **Subject line:** "Generic GRBL router copy · GRBL 1.1h" (profile name · the controller's firmware from the last read; before any read, the dialect's name: "Generic GRBL router copy · GRBL").
- **Buttons:** 28 x 28 `iconButtonClass()`, `Maximize2` "Full view" / `Minimize2` "Split view" (glyph and name follow the state; not in the tree when a split would leave the drawing under 360 px), `X` "Close machine settings"; tooltips below.
- **Under 400 px pane width:** row 1 strip, Full view, Close; row 2 the subject line (the font preview's two-row rule).

### 0.4 Tab strip

- **Component:** `ToggleGroup` (`components/ui/toggle-group.tsx`) with text items (`text`, accessible name `label`) and its `onReturnFocus`, the one segmented control (`docs/ui-elements.md` §7, §14: a sub-view switch is a segmented control, no second tab component). If an item cannot be text-only today, extend `ToggleGroup` with that; do not add a component. Look as the font preview's mode switch: `SEGMENT_STRIP` / `SEGMENT_ITEM`, 28 px, 14 px labels, 6 px side padding.
- **ARIA and keys:** `role="radiogroup"` `aria-label="Machine view"`, cells `role="radio"` `aria-checked`, one Tab stop on the pressed cell, Left and Right move and choose (no wrap), Home and End; a mouse press hands the focus back (to the canvas or the toggle), a key keeps it on the strip. The body below is `aria-labelledby` the pressed cell.
- **Labels, in this order:** **Set up** | **Jog** | **Settings**.
- **Which cells exist:** a tab is in the strip only when it is built and the viewer may use it. Never greyed.

| Slice landed | Owner sees | Member sees |
|---|---|---|
| 1 | Settings (no strip) | Settings (no strip) |
| 1b, 2, 3 | Set up \| Settings | Settings (no strip) |
| 4 and later | Set up \| Jog \| Settings | Settings (no strip) |

- **No strip:** with a single tab the strip is not drawn; its place holds the tab's name as plain text, 14 px semibold `--toolbar-icon` ("Settings"), so the subject line keeps its place.

### 0.5 Which tab opens

- The pane remembers the last tab on this computer (`curvyo.machine-pane`, field `tab`), one value for every profile.
- **First open** (nothing stored): **Set up** while the profile has no assistant answers (slice 1b), else **Settings**; from slice 4, **Jog** instead of Settings.
- A remembered tab the viewer cannot use (a member, a tab not built) opens **Settings**.

### 0.6 Focus and Escape

- **Opened by a key** on the toggle: the focus goes to the strip's pressed cell (or, with no strip, to the tab's first control: Read on Settings).
- **Opened by a mouse press:** the focus stays where the toggle returns it.
- **Tab order:** divider, strip, Full view, Close, then the tab's body (Settings: section 1.8).
- **Escape:** in a field, reverts the field's edit (`EntryField`'s rule) and keeps the focus there. Anywhere else in the pane, closes the pane (the font preview's rule); changed rows are kept (1.6).
- **Closed with the focus inside:** the focus goes to the toggle when the Machines tab shows it, else to the canvas (`CncPreviewPane`'s `close`).

### 0.7 Full view and narrow

- **Full view:** the tab's body is capped at 640 px wide, at the pane's left with 16 px padding (the font preview's Info mode). The header and footer span the pane.
- **At 800 x 600:** the canvas area is too narrow for a split, so the pane opens full and Full view is not in the tree. The narrow rules below apply.
- **Rows under 440 px of pane width:** the value field is 120 px instead of 152 px, and the name ellipsises before `$n` does.

## 1. Slice 1: Settings tab (read and write, GRBL family)

### 1.1 Component tree

```
MachinePane (0.2)
├─ header (0.3)                    ToggleGroup strip or the tab's name, subject, Full view, Close
└─ SettingsTab                     components/machinePane/SettingsTab.tsx
   ├─ SettingsBar                  Read · Write n | Load… · Save…
   ├─ state line slot              (member line; slice 2 lock line)
   ├─ failure line slot            AlertLine (components/ui/notice.tsx), role="alert"
   ├─ body (scroll)                role="region" aria-label="Machine settings table", tabIndex 0
   │  └─ SettingsGroup × n         <section aria-labelledby>, sticky h3
   │     └─ SettingRow             NumberRow (EntryField) · SwitchRow · MaskRow · RawRow · ReadOnlyRow
   └─ footer                       "Read at 14:05 · 74 settings · 2 changed"
```

Reused: `EntryField` (`components/panel/EntryField.tsx`) for numbers, `AlertLine`, `SECTION_HEADING`, `buttonClass`, `iconButtonClass`, `GLYPH`, `SEGMENT_STRIP`, `Tooltip`. New: `MaskRow`, three `aria-pressed` buttons in the `SEGMENT_STRIP` look (`ToggleGroup` is radio-only).

### 1.2 Bar

44 px, 8 px padding, 1 px bottom line, `--panel-bg`. Left to right:

| Control | Look | Name |
|---|---|---|
| **Read** | secondary button, `Download` 16 px + "Read" | "Read settings from the machine" |
| **Write n** | primary (accent fill) while n > 0, `Upload` 16 px + "Write 2"; with n = 0 the secondary look reading "Write" and greyed | "Write 2 changed settings" |
| separator | 1 px `--toolbar-icon` at 25 %, 16 px high, 8 px each side | none |
| **Load…** | 28 x 28 icon button, `FolderOpen` | "Load settings from a file…" |
| **Save…** | 28 x 28 icon button, `Save` | "Save settings to a file…" |

- **Greyed** (bar rule): `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and as description. Causes, reusing `0174`'s words: "Not paired", "Connection lost", "No controller found", "Not available for this controller", "A job is running", plus "The machine is in Alarm", "The machine is on hold", "Reading" (Write while a read runs), "Writing" (Read while a write runs), "Nothing changed" (Write), "Nothing to save" (Save with nothing read or loaded).
- **Busy:** the running button's glyph becomes `LoaderCircle` (`motion-safe:animate-spin`), `aria-busy`, label and width unchanged.
- **Member:** Read and Save… only; Write, the separator's right half and Load… are not in the tree (role, not state). The separator stays between Read and Save….
- **Browser build:** the bar is the same; Read and Write are greyed with the cause "Not available in the browser" (greyed, not absent, so the bar does not change shape; Load…, Save… and the Program group work).
- The bar has four controls and fits from 360 px: no second row.

### 1.3 Groups and rows

- **One scroll, every group open, no chevrons.** Body padding 12 px; 8 px above each group; a 1 px `--toolbar-icon` at 25 % rule above every group but the first.
- **Group heading:** 28 px, `h3` `SECTION_HEADING` (12 px semibold), then 6 px and the count in 11 px `--panel-muted-fg`: "6", "6 · 2 changed". **Sticky** at the top of the body on opaque `--panel-bg` with a 1 px bottom rule, pushed up by the next heading (the Glyphs grid's block header rule). No shadow.
- **Row:** 32 px (28 px control, 4 px gap); left to right: a 12 px gutter (holds the changed dot), name 14 px `--toolbar-icon`, 6 px, `$n` 11 px `--panel-muted-fg`, flex space, the value control (right edge 28 px from the body's right edge), 4 px, a 24 px slot (revert, or from slice 2 the lock).
- **Value controls:**

| Kind | Control | Shows |
|---|---|---|
| Number | `EntryField`, 152 px, right-aligned, unit inside the field | "9,000 mm/min", "2.000 mm" (the controller's decimals, locale grouping) |
| Switch (`$4`, `$5`, `$6`, `$13`, `$20`, `$21`, `$22`, `$32`) | 64 x 28 toggle button; pressed reads "On", unpressed "Off" (the word is the value readout; the name is the row's label; D11) | `aria-labelledby` = row name span + value word ("Soft limits On"), `aria-pressed` |
| Mask (`$2`, `$3`, `$23`) | strip of one 32 px cell per axis the controller reports (X, Y, Z, then A, B, C on grblHAL), each `aria-pressed` | `role="group"` named by the setting; cells "X", "Y", "Z" |
| Raw ("Other $ settings") | `EntryField` as text, 152 px, right-aligned, no unit; written as typed | "0" |

- **Group order and rows** (name, number, unit):

| Group | Rows |
|---|---|
| Motion | X max rate `$110`, Y max rate `$111`, Z max rate `$112` (mm/min); X acceleration `$120`, Y acceleration `$121`, Z acceleration `$122` (mm/s²); Junction deviation `$11` (mm); Arc tolerance `$12` (mm) |
| Limits and homing | Soft limits `$20`; Hard limits `$21`; Homing cycle `$22`; Homing direction invert `$23` (mask); Homing feed `$24` (mm/min); Homing seek `$25` (mm/min); Homing debounce `$26` (ms); Homing pull-off `$27` (mm) |
| Travel | X max travel `$130`, Y max travel `$131`, Z max travel `$132` (mm) |
| Spindle and laser | Spindle max `$30` (rpm); Spindle min `$31` (rpm); Laser mode `$32` |
| Motors and steps | X steps per mm `$100`, Y `$101`, Z `$102` (steps/mm); Step pulse `$0` (µs); Step idle delay `$1` (ms); Step enable invert `$4`; Step pulse invert `$2` (mask) |
| Directions and inputs | Direction invert `$3` (mask); Limit pins invert `$5`; Probe pin invert `$6` |
| Status report | Status report `$10` (number, no unit); Report in inches `$13` |
| Program | slice 3 (section 4) |
| Other $ settings | every other number the controller answered, by number: name "Unknown", `$n` |

- A number the controller did not answer is not listed in its group (criterion 1: never a guessed default). A group with no answered row is not drawn. The footer counts answered rows.
- grblHAL axes beyond Z add rows in the same pattern (A max rate `$113`…) in their group, after Z.

### 1.4 States of the tab

| State | Body | Bar | Footer |
|---|---|---|---|
| Never read (this session) | controller groups replaced by "Not read yet." 14 px `--panel-muted-fg`, 24 px from the top, centred; the Program group (slice 3) below it | Read enabled when connected | "Not read" |
| Disconnected, never read | as above | Read and Write greyed with the cause | "Not read · Connection lost" (or the cause) |
| Disconnected after a read | last read values stay, fields stay editable (changes are kept) | Read and Write greyed with the cause | "Read at 14:05 · Connection lost" |
| Reading | rows stay as they are; a focused field keeps its uncommitted edit | Read busy; Write greyed "Reading" | unchanged until the answer |
| Read failed | last values stay | as before | unchanged; failure line "Read failed: <connector's or controller's words>." |
| Read done | rows updated; nothing announced (no success notice) | | "Read at 14:05 · 74 settings" |
| Changed | dot, revert (1.6) | Write n | "… · 2 changed" |
| Writing | fields `aria-readonly` until the answer | Write busy; Read greyed "Writing" | unchanged |
| Write failed | the failed row's field gets the invalid look (`--field-invalid`, `aria-invalid`, described by the failure line); unwritten rows keep their dots | Write n with the remaining count | |
| Job running, Hold, Alarm | rows stay editable | Read and Write greyed with the cause | |
| Member | every value read-only (1.7) | Read, Save… | as the owner's |

- **Failure line:** one `AlertLine` under the bar (12 px `--field-invalid`, `TriangleAlert` 12 px, `role="alert"`), the controller's words first: "$110: error:3, invalid statement. Write stopped; $120 not written." It stays until the next Read, Write or Load. There is never a success line.
- **After a Write** the tab re-reads (criterion 2); dots vanish as the read values match. Nothing else happens.

### 1.5 Load and Save

- **Save…** opens the system save dialog (default name "<profile name> settings.txt") and writes `$n=v` lines sorted by number (the values shown, changed ones included). No notice after saving.
- **Load…** opens the open dialog; every row whose file value differs becomes a changed row (dot, revert). Nothing is written. Blank lines and `;` comments are ignored.
- A file number the controller has not answered is added to "Other $ settings" as a changed row with "Was" empty (written on Write, permit over refuse).
- **Load failed:** failure line "settings.txt could not be read." or "settings.txt: line 12 is not a $n=v line. Nothing was loaded."

### 1.6 Changed rows

- A row is **changed** while its value differs from the last read (numbers compared at the controller's decimals).
- **Mark:** a 6 px `--editor-accent` dot in the row's gutter, vertically centred; text equivalent in the field's description: "Changed, was 8,000 mm/min".
- **Revert:** in the row's 24 px slot, a plain icon button `Undo2` 16 px; name and tooltip "Revert X max rate to 8,000 mm/min". A press sets the read value; by keyboard the focus moves to the field.
- Changed rows live in the session per profile: they survive a tab switch, closing the pane and switching profile, and are dropped on app reload. Closing never asks (no dialogs).
- There is no "Revert all" (Proposal; Read keeps changes, so a maker reverts row by row or reloads the file).

### 1.7 Member (slice 1 already)

- **State line** under the bar: `User` 12 px + "Only an owner changes machine settings." 12 px `--panel-muted-fg`, not live.
- **Every row is read-only:** values as plain text at the field's text position (right-aligned, right edge where the field's text would end), no frame; switches read "On" / "Off"; masks read "Inverted: X" or "Inverted: none". Plain text is not a Tab stop.
- Bar: Read and Save… (1.2). No Set up tab (0.4).

### 1.8 Keyboard

- Tab order inside the tab: Read, Write, Load…, Save…, the body (a focusable scroll region, `tabIndex 0`, as the font preview's Info mode, so the table scrolls by keyboard with arrows, Page Up and Page Down also when no row has a control: member, everything locked), then each row's control in reading order, a changed row's revert right after its field. Read-only and locked values are not Tab stops.
- Number and raw fields: `EntryField` keys (Enter or Tab commits, Escape reverts the edit, invalid input refused with the range in the refusal). Switch: Enter and Space toggle. Mask: each cell its own Tab stop, Enter and Space toggle.
- No new shortcut.

### 1.9 Profile fields

Rows that are also profile fields (rapid, acceleration, laser mode, max power, bed size: criterion 6) update the Machines tab fields after a read or write through the "Read from machine" fill; the fields' state line says "From machine". Nothing else in the pane shows it.

## 2. Slice 1b: Set up tab (assistant, first version)

Owner only (a member has no Set up tab). No motion in this slice. Nothing is written without the Write press.

### 2.1 Component tree

```
SetupTab                       components/machinePane/SetupTab.tsx
├─ <ol aria-label="Setup steps">
│  └─ SetupStep × 4            done: summary button · current: open body · pending: plain row
│     └─ body                  questions (ToggleGroup radiogroups and picture cards), actions
└─ footer                      "Step 2 of 4"
```

Reused: `ToggleGroup` (`components/ui/toggle-group.tsx`) for word choices, `PresetStrip`'s card look for picture cards (radiogroup of `role="radio"` cards), `EntryField`, `buttonClass`, the Settings rows of section 1 (Safe values reuses `NumberRow` with Was).

### 2.2 Step list

| # | Title | Questions (exact text) | Laser | Mill |
|---|---|---|---|---|
| 1 | What it looks like | "Which source?" **Diode** \| **CO2** (laser) · "Which is closest?" cards **Light desktop** ("3018, Volksfräse class"), **Medium** ("aluminium profile or steel frame"), **Heavy** ("cast or welded, ball screws") (mill) · "How does it move?" cards **Moving gantry**, **Bed moves Y**, **Bed moves X**, **CoreXY** | source, movement | class, movement |
| 2 | Drives and frame | "How is each axis driven?" grid, rows X, Y (laser) or X, Y, Z (mill), columns **Belt**, **Lead screw**, **Ball screw**, **Rack** · "How stiff is the frame?" cards **Light** ("aluminium profiles"), **Medium** ("aluminium plate"), **Heavy** ("steel or cast"), mill only, prefilled from step 1's class | drives | drives, frame |
| 3 | Limit switches | "Does it have limit switches?" **Yes** \| **No** · only when nothing was read: "Travel" X, Y (and Z on a mill) `EntryField` 112 px in mm; mill: "Spindle" min and max in rpm | yes | yes |
| 4 | Safe values | the proposals (2.4) | yes | yes |

- **Kind** (laser or mill) comes from the profile's machine family; it is not asked.
- The database search of spike `07a` is slice 8 and is not built. Steps 4 to 7 of the spike (Calibrate axes, Test runs, Tool change, Sensor position) and "Save as machine" are not in the list until their slices land; the footer counts the steps present ("Step 2 of 4").
- **CoreXY** on a controller without a CoreXY mode: the card's second line reads "needs CoreXY firmware" (always, not on pick; GRBL 1.1 has no CoreXY mode, grblHAL has it as a build option; to verify per family).
- Picture cards: 1 px `--toolbar-icon` at 25 % border, 5 px radius, line drawing 48 px high in `--toolbar-icon` with `--editor-accent` motion arrows, label 12 px under it; chosen: `--value-fill` ground and 2 px `--editor-accent` border, `aria-checked`. Cards share the row width (4 across at 488 px, 2 x 2 under 440 px). Drive cells: 76 x 28 with the drive drawing, each axis row one radiogroup named "X drive".

### 2.3 Step behaviour

- **Current step:** number disc 20 px (`--editor-accent` fill, white 11 px number), title 14 px semibold, `aria-current="step"`; its body indented 28 px; actions at the end: **Next** (primary) and **I don't know** (secondary), 8 px apart.
- **Next** is greyed until every question of the step has an answer (cause "Not everything answered").
- **I don't know** keeps the answers already picked in this step, gives every unanswered one the conservative guess (the lowest class that fits; for limit switches: homing stays as read) and moves on. One per step (Frage 8kv9, default A).
- **Done step:** `CircleCheck` 20 px `--toolbar-icon`, title 14 px regular, summary 12 px `--panel-muted-fg` ("Moving gantry · light desktop", "Belt X Y · lead screw Z · light frame", "Limit switches: yes", "Not known" for an I don't know). The whole row is a button named "What it looks like: Moving gantry, light desktop. Change"; a press reopens it and collapses the current one, keeping its answers. This is Back.
- **Pending step:** outlined disc with the number (`--panel-muted-fg`), title 14 px `--panel-muted-fg`, not a button.
- Changing an earlier answer recomputes the proposals; a row the maker edited by hand keeps the maker's value.
- Answers are stored in the machine profile when Next or I don't know is pressed (no Save step).

### 2.4 Safe values (step 4)

- Line 1: "Safe values for a light belt-driven gantry" 14 px (the class in words).
- Table: columns **Was** (right-aligned 12 px muted, read value) and **Proposed** (the `NumberRow` field with dot and revert, section 1.6). Only rows whose proposal differs from the read value are listed (max rates, accelerations, junction deviation, homing rows only after "Yes").
- A proposal **higher** than the read value: `ArrowUp` 12 px `--panel-muted-fg` before the field, description "Higher than the controller's value".
- A read value above the class cap is listed with Proposed "your value" (12 px `--panel-muted-fg`, no field, no dot, not counted in Write): the assistant leaves it (rule S2).
- **No read yet:** Was shows "—"; travel and spindle rows come from step 3's numbers.
- Nothing to change: "Nothing to change." 14 px muted in place of the table.
- These rows are the Settings tab's changed rows: the same dot shows there.
- **Actions:** **Write n** (primary; writes this step's changed rows only, the same request as Settings' Write; name "Write 6 proposed settings"; greyed with the Settings causes) and **Show in Settings** (secondary; switches to the Settings tab and scrolls the first changed row under the sticky heading; by keyboard the focus goes to its field). There is no I don't know here: the proposals are already the guess.
- After a write the tab re-reads; written rows leave the table; a failure shows the Settings failure line under the actions. Nothing is announced on success.

### 2.5 Keyboard and names

- Tab order: done-step buttons above, then the current step's questions (each radiogroup one Tab stop, arrows move and choose, Home and End), Next, I don't know.
- After Next or I don't know by keyboard the focus goes to the next step's first radiogroup; after the last step, to Write.
- Radiogroup names are the question texts ("Which is closest?"); cards are named by label and second line ("Light desktop, 3018, Volksfräse class").

## 3. Slice 2: Locks in the Settings tab

The app shows locks only; it never sets or lifts one (Frage 4v2s B). There is no lock control in rows, headings, the bar or a second bar row.

### 3.1 Owner, some rows locked (spike `02a`)

- **Locked row:** the value as plain text (the member look of 1.7, right edge where the field's text would end), and in the row's 24 px slot `Lock` 14 px `--panel-muted-fg`.
- **Lock glyph:** `role="img"` with the full sentence as `aria-label` (so a screen reader reads it with the row; the glyph is not a Tab stop) and the same sentence as tooltip: "Locked at the connector by Marc on 13 Dec 2026", or "Locked in connector.toml" when the connector has no who and when.
- **Heading count:** "6 · 6 locked", "8 · 3 locked · 1 changed".
- **State line** under the bar: `Lock` 12 px + "12 locked at the connector workshop-pi · curvyoctl settings unlock" (connector name from identify), 12 px `--panel-muted-fg`, not live. When one owner set every lock, the who and when join it: "12 locked at the connector workshop-pi by Marc on 13 Dec · curvyoctl settings unlock".
- **Footer:** "Read at 14:05 · 74 settings · 12 locked · 1 changed".
- **Write n** counts unlocked changed rows only.

### 3.2 Everything locked (spike `02c`)

Every row is locked; Write greyed with cause "Everything locked"; state line "Everything locked at the connector workshop-pi · curvyoctl settings unlock". Load… and Save… stay.

### 3.3 A changed row that is locked

A locked row cannot be edited, so it becomes changed-and-locked in one way only: a change was pending (typed, loaded or proposed) and a later Read or the Write answer reports the lock.

- **Look:** plain text of the controller's value, the dot stays, the slot holds the lock, and after `$n` the 11 px muted words "not written".
- **Revert:** a 24 px `Undo2` button sits left of the lock (the value moves 28 px left). Its name and tooltip are "Drop the change of X max rate". It is the row's only Tab stop, so the owner can clear the pending change.
- **Write** skips it; the failure line reads "2 rows locked, not written: $110, $111." (spec words).

### 3.4 Load and the assistant on locked rows

- **Load:** a locked row keeps the controller's value; when the file's value differs, the row shows "locked, not changed" after `$n` (11 px muted) until the next Read or Load. No dot.
- **Assistant (step 4):** a proposal for a locked row is listed with Proposed "locked, not changed" (12 px muted) and the lock glyph; it is not counted in Write.

### 3.5 Member with locks (spike `02b`)

As 1.7, and locked rows show the lock glyph with its name and tooltip (3.1), so the member sees what is protected. Only the member state line is shown (not the lock line).

## 4. Slice 3: Program group

### 4.1 Where and what

- Group 8 of the Settings tab, heading **Program** with the count "Curvyo · 2" (the word marks that these live in Curvyo, not in the controller).
- Shown for every profile the pane opens for, also never read, disconnected and in the browser build: in the never-read state it is the only group, under "Not read yet.".
- **Profile data (owner):** each field commits on blur (Enter adds a line, 4.2), saved to the machine profile like a Machines tab field. No dot, no revert slot, not counted in Write, not in the `$n=v` file of Load and Save, never locked (locks are the connector's).
- **Member:** the group is read-only like every other row (1.7, Frage qytx B, S3-C8): see 4.4.

### 4.2 Rows

| Row | Control | Default |
|---|---|---|
| Header lines | multi-line text field, 12 px monospace, full row width under the label (label on its own 28 px line), 2 lines high, grows to 8 lines, then scrolls | empty |
| Footer lines | as Header lines | empty |

- Header lines are written after the dialect's own start-up lines (a start-up line of the maker's is simply the first header line) and before the first spindle or laser word and the first move; footer lines after the last move and the spindle or laser off, before the program end word (ADR hg07 decision 4).
- **Variables (closed list, ADR hg07, S3-C6):** laser `{s_max}`; CNC `{tool}` and `{rpm}` of the first run. No template language; any other text is written as typed.
- **Limits (ADR hg07):** at most 50 lines of 255 characters each. Typing beyond that is limited and a 12 px `--panel-muted-fg` line under the field says "At most 50 lines." or "At most 255 characters per line." (Proposal); a longer paste keeps what fits.
- Multi-line keys: Enter adds a line, Tab leaves, Escape reverts the field's edit, blur commits.
- Cutter and embroidery profiles get no Program group (ADR hg07 decision 7); the pane is not offered for them (0.1).

### 4.3 Flags (permit over refuse)

A line that is too long for the dialect, holds a character outside printable ASCII, holds a modal change (`G20`, `G91`, `G18`, `G19`, `G93`) or names an unknown `{...}` is written as typed (S3-C2). Under the field, one 12 px `--panel-muted-fg` line per flag with `TriangleAlert` 12 px, linked as the field's description; the field keeps its normal border (it is not refused):

- "Line 2 is longer than 79 characters." (the dialect's line length)
- "Line 3 has a character outside printable ASCII. The connector refuses such a job."
- "Line 4 holds G91, which changes how the moves after it are read."
- "Line 1: {feed} is not a value Curvyo fills."

A member sees the same flag lines under the read-only text (they describe what the job will contain); they are not interactive.

### 4.4 Roles (Frage qytx B, decided)

- **Owner:** edits the group as 4.1 and 4.2 say.
- **Member:** the Program group is read-only, exactly as the settings rows are (1.7): Header lines and Footer lines show as plain text, 12 px monospace, no frame, at the field's text position (the label on its own line, the text under it, line breaks as typed, every line shown, never a scroll box); an empty list reads "None" in `--panel-muted-fg`. Plain text is not a Tab stop (the table's scroll region still scrolls by keyboard, 1.8); each text is exposed as a read-only value named by its label ("Header lines"), the flag lines stay its description. No Write, Load or revert exists for the group anyway. The member state line (1.7) is the only line; it is not live and says nothing more for this group. The group is still shown when the profile was never read, disconnected and in the browser build, as in 4.1.

## 5. Questions

**Decided (Frage qytx, answered B by the customer 2026-12-13, in his own word "a member can never change anything on the machine"):** the whole pane is read-only for a member, the **Program group included**. A member sees the Program fields as plain text exactly as 1.7 shows the settings (no frame, not a Tab stop, header and footer lines as read-only text); sections 4.1 and 4.4 read accordingly. For an owner the Program group stays profile data: not part of Write or of the Load/Save file, never locked (D9). This replaces the open question and its default A.

Answered, kept from round 2: Frage 8kv9 (one I don't know per step, default A), 41gw (Calibrate has one entry, default no), 4v2s (B), p712, hcyd, a9kf, 5ap8, 5y7j (appendix).

---

# Appendix: later slices (not final)

Kept from round 2 (spikes `03` to `08`) so the decisions are not lost. Each slice gets final notes like sections 1 to 4 before it is Ready. Where this appendix and sections 0 to 4 disagree, sections 0 to 4 win (for example: the Jog tab is absent until slice 4; tab memory is per computer).

## A3. Jog tab (`03a-jog-cnc`, `03b-jog-laser`, `03c-jog-points-edit`)

- **Sections:** Move, Points, Devices, all open.
  - The pad stays fully visible at 900 px.
  - The Points list scrolls inside the tab when it is long.
- **Move:** the full pad.
  - Home, Unlock and "Homed 14:02" sit at the right of the section heading **(Proposal; this saves a row)**.
  - Cross and Z column. On a CNC, Zero XY and Zero Z; on a laser, Set origin here and Focus point.
  - Step strip with typed Step and Speed. A typed step clears the strip's selection.
  - Clamp state line: "Speed clamped to $110 = 5,000 mm/min".
  - Position readout.
- **Laser Z column:** only with `motorised_z`.
- **Stop:** always in the Jog tab's footer **(Proposal, as on Set up)**.
- **Points (customer, 2026-12-13):** one list with three kinds of rows. Each group has a small caption that names the coordinate frame once **(Proposal)**:
  - **Work zeros** `G54` to `G59`: a radio at the row start shows and switches the active one, whose row is semibold and says "active". Unset ones fold into one row, "G56 to G59 · not set", which opens only on a press.
  - **Machine positions** `G28`, `G30`: the controller's stored positions, named by the maker ("Park", "Change position").
  - **My points:** own named find-again points, stored with the machine profile.
- **Row:** glyph (radio, anchor or pin), name with the G code as secondary text, coordinates in 11 px, **Go to** (`Navigation`), **Set from here** (`Crosshair`, the pad's own Zero glyph) and, on own points only, the inline-delete trash.
  - The trash follows the usual pattern: the row turns soft red and a second press removes it.
  - Rename is the rename field on a double-click on the name **(Proposal)**.
- **Locked row:** a point locked at the connector (screen 2's model) shows the lock glyph in place of Set from here. Go to stays.
- **Add point:** at the section heading. It adds a row at the end of My points with the current position and an inline name field. Enter or the tick keeps it; Escape or the cross drops it. Add point is greyed while a row is being added.
- **Going to a point:**
  - On a mill, Go to raises Z to safe height first. The row shows this as a state that replaces its coordinates: "Going to · Z up", then "Going to".
  - The row has the moving look, Go to is held, and the pane footer repeats the state.
  - On a laser, Go to moves X and Y only.
  - Stop cancels it.
- **Canvas:**
  - Every point is drawn with its name: work zeros as a crosshair, machine positions as a diamond, own points as a dot.
  - The hovered or moving row's marker turns accent.
  - The head is the accent crosshair. A move shows a dashed line from the head to the target.
- **Frage hcyd (decided by the customer, 2026-12-13): the pad lives only in the pane.**
  - The Operations tab's Machine controls draw no pad. Their toolbar keeps the **Jog** button (`Move`), which opens the machine pane on the Jog tab and has the pressed look while the pane shows that tab.
  - The laser keeps its Frame row.
- **Open:** should own points be per machine profile (as drawn), or per project (fixture positions)?

## A4. Gamepad and keyboard on the Jog tab (`04a-jog-device-disarmed`, `04b-jog-device-armed`)

- **Frage a9kf (decided by the customer, 2026-12-13: B): one Arm toggle per device**, at the end of that device's 40 px row.
  - The row shows an icon, the name and a state line: "connected", "not found", "pad focused".
  - Pressed, the toggle reads "Armed".
  - A device that is not found keeps its row muted, with its Arm greyed.
- **Armed outline:** whenever **any** device is armed, the Move section gets a 2 px `--armed-accent` outline, and the pane footer says "Armed".
- **Idle disarm, per device:** each device counts its own 10 idle minutes. In the last minute its state line reads "Armed · disarms in 0:48".
- **Device lost:** a failure line names the device: "Xbox Wireless Controller lost at 14:21. Jog stopped and disarmed." Only that device disarms.
- **Mapping:** a closed disclosure row under each device (deadzone, sticks, buttons), kept on this computer.

## A5. Tool-change guide (`05-tool-change-guide`, unchanged)

- **Where:** the guide lives in the Operations tab, not in the machine pane, so the new tabs do not touch it.
- **Rows:** each step is marked Automatic or You.
  - Automatic rows quote the controller's report.
  - You rows say "confirmed", never "Done". Spindle stopped and motors hold are always You rows; motors hold quotes `$1`.
- **Continue:** greyed until the last You row is confirmed.
- **Implementer check:** grblHAL's `A:` field must be verified before any row relies on it.

## A6. ATC sequence (`06-atc-sequence`, unchanged)

- **Where:** a "Tool change" pane with a top-view plan, opened from the guide's `Route` toggle.
- **Legs:**
  - Solid legs are moves Curvyo writes. Dashed legs are "Controller does this (as configured)".
  - The route bends around the clamps' keep-outs at safe Z.
- **Leg check:** a warning, never a block. The spike shows "Leg 8 passes Fixture 5 at safe Z 40, below its height 45."
- **Frage 5ap8 (answered by the customer 2026-12-13: A):** the plan view is its own "Tool change" pane.
  - A: its own pane kind (as drawn).
  - B: a Plan mode of the 3D preview.
  - Recommendation and default: A.

## A7. Set up tab: the assistant (`07a` to `07f`)

Slice 1b's steps (What it looks like, Drives and frame, Limit switches, Safe values) are final in section 2; what follows applies to the later steps (database, calibrate, test runs, tool change, sensor position) only.

The assistant is for people who rarely add a CNC and do not know the values. Curvyo guesses safe values from the build, and the maker fine-tunes them by feel.

- **Step list:**
  1. What it looks like
  2. Drives and frame
  3. Safe values
  4. Calibrate axes
  5. Test runs
  6. Tool change
  7. Sensor position
  8. Save as machine
- **Step behaviour:**
  - Only the current step is open. A done step collapses to a one-line summary and reopens on a press.
  - Every step has **I don't know** next to its primary action. It moves on and keeps the conservative guess.
- **Footer:** "Step n of 8". While the step can move the machine (calibrate, test runs, sensor position), the footer also carries a **Stop** button **(Proposal)**, so Stop is always in reach without leaving the tab.
- **`07a` What it looks like:**
  - "What does your machine look like?" with a search over the machine database. The spike shows the customer's example as "Volksfräse-style DIY mill"; the names are placeholders until the database exists.
  - "Or by its build": three picture cards, Moving gantry, Moving bed and CoreXY, each a small line drawing with motion arrows.
- **`07b` Drives and frame:**
  - "How is each axis driven?" is a grid of X, Y and Z against Belt, Lead screw, Ball screw and Rack, each cell a small drawing of the drive.
  - "How stiff is the frame?" offers Light (aluminium profiles), Medium (aluminium plate) and Heavy (steel or cast), each with a cross-section picture.
- **`07c` Safe values:**
  - A short list with Was and Proposed: max rates and accelerations. Each proposed value is an editable field with a dot and a revert.
  - The step's primary action is **Write 6**. The values are ordinary changed rows; the Settings tab shows the same state.
- **`07d` Test runs:**
  - Axis X/Y/Z, then "Back and forth 300 mm × 3".
  - The current speed is shown large in mm/min **and** as a human measure: "300 mm in 3.8 s".
  - **Run test** starts the run (accent look). The path is drawn on the canvas.
  - A ladder lists the speeds already tried with their times.
  - "Do you feel safe going faster?" offers **Faster**, **Keep 4,700** and **Slower**. Faster steps up 25 % **(Proposal)**. Keep makes the value a changed row to write.
  - Acceleration gets the same treatment after speed **(Proposal, not drawn)**.
- **`07e` Tool change:** five scenarios, when the tool is measured, probe feed and max distance.
- **`07f` Sensor position:**
  - Sensor X, Y and Safe Z, each with Set from here.
  - Route waypoints with an inline-delete trash: the armed row turns soft red.
  - Add waypoint here, the jog pad, and the route drawn on the canvas.
- **Frage 5y7j (follows from r89n A, 2026-12-13; Proposal, not a question):** the test writes the trial value on the maker's press; Stop restores the previous value unless the maker presses Keep. A test faster than the written max rate needs a higher `$110` first (GRBL clamps the feed).
  - A: the test writes the trial value, and Stop or leaving the step restores the old one unless the maker presses Keep.
  - B: the maker first writes a higher max rate on purpose, and the test never writes.
  - Recommendation: A, logged and owner-only like any write. Default: B, which is the safe one.
- **Frage 8kv9 (Proposal with its default, not asked):** "I don't know".
  - A: one per step (as drawn).
  - B: one per question, so a maker can answer drives but not the frame.
  - Recommendation and default: A.

## A8. Calibrate axes (`08-calibrate-axis`): on the Set up tab

- **Decision (Proposal):** step 4 of Set up, not a Settings group.
  - It is a guided procedure (mark, measure, type) that needs the machine to move, which is exactly what the Set up tab is for.
  - The Settings tab stays a plain table.
  - Its result is an ordinary changed `$100` row that both tabs show, so nothing is hidden.
  - To recalibrate later, the maker opens Set up and presses the step.
- **Contents:**
  - Axis, then Commanded with **Mark**. The Mark job is previewed on the canvas and starts through the Start variant of the Inline confirm (not drawn).
  - Measured, then Was / Proposed with "+1.42 %", then **Write 1**.
  - A measured length outside 50 to 200 % is flagged, never refused.
- **Frage 41gw (Proposal with its default, not asked):** should Calibrate also be reachable from the Settings tab, as a small button on the steps-per-mm rows that jumps to the step?
  - Recommendation and default: no, keep one entry.
