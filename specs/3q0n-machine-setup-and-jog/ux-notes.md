# UX notes: Machine setup and jog (`3q0n`)

Status: **Final for slices 1, 1b, 2 and 3** (built; ux-engineer, 2026-12-13) **and for slices 4, 4c, 4b, 5 and 6** (sections 6 to 10; ux-engineer, 2026-12-14, from the accepted spikes `03a` to `04b` and `07d` and the binding criteria S4-C, S4c-C, S4b-C, S5-C, S6-C) **and for slices 7, 8 and 9** (sections 11 to 13; ux-engineer, 2026-12-14, from the accepted spikes `05`, `06`, `07a`, `07e`, `07f`, the binding criteria S7-C, S8-C, S9-C and the lead's decisions of 2026-12-14). The appendix keeps only calibration (A8, slice 11), which is **not final**. Everything marked **(Proposal)** is vetoable at the demo.

The spikes in `spikes/` are throwaway static mock screens (HTML plus a 1440 x 900 PNG each), not product code. These notes replace them for slices 1 to 9: an implementer builds from this file, not from the spikes.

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
| D12 | Names of `G28` and `G30` | **Park position** `G28` and **Second position** `G30`, fixed words, not renamable (Proposal). "Home position" would sit in the same tab as **Home** (the homing cycle) and read as the same thing. No storage for maker-given names exists, so the spike's "Park" / "Change position" as maker names are not built. | Slice 4c item 1: "`G28` ("Home position") and `G30` ("Second position")" |
| D13 | Points groups | **Work zeros**, **Controller positions**, **Own points** (the lead's words, 2026-12-14). The spike's "Machine positions" and "My points" are not used. | spikes `03a` to `04b` |
| D14 | Work zero names on a laser | "Work zero 1" to "Work zero 6" on every machine. The spike's "User origin `G54`" is not used: "User origin" is the page's point of `0118` criteria 29 to 33, which writes nothing to the controller, and a `G54` row does write. | spike `03b` |
| D15 | Homing time | "Not homed" in the Move heading only while not homed (`0118` W18); no "Homed 14:02" (the status carries `homed` as a flag, no time). | spikes `03a` to `04b` |
| D16 | Unlock in the Move heading | Always there, greyed outside Alarm with "Not in Alarm", because the heading is a bar and keeps its shape (Proposal). The Operations footer's Unlock keeps its own rule (it leaves the tree when the alarm clears). | spike agrees; `0118` footer differs |
| D17 | Which focus makes keys jog | Only focus on the jog cross, its centre and corner cells or the Z column (section 9.7), never anywhere in the Jog tab: the step strip, fields, the points list and the tab strip use the arrow keys themselves. | S5-C5: "while the pad (the Jog tab) has focus" |
| D18 | Arm toggle reads "Arm" / "Armed" | The accepted spike's look. A deviation from `ui-elements.md` §6 like D11: named by `aria-labelledby` = state word + device name ("Armed Keyboard"), with `aria-pressed`. | `ui-elements.md` §6 |
| D19 | Footer "Disarmed" | Not shown. The footer says **Armed** only while a device is armed; a disarm shows in the device's own state line with its cause (section 9.8). | spike `04a` ("Disarmed · Idle") |
| D20 | Test run pattern and labels | The spec's pattern (back and forth, diagonal, square, three rounds, 50 x 50 mm), with rate and acceleration stepping together. On a mill an **Axes** pick "X Y" \| "Z" replaces the spike's X / Y / Z pick; a laser has no pick. The press is **Run level n**, not "Run test", and the spike's "Back and forth 300 mm × 3" is not built. | S4b-C2, S4b-C3; spike `07d` |
| D21 | Keyboard mapping row | None. The keys are fixed (section 9.7) and listed in `docs/design-system.md` "Keyboard shortcuts established so far"; the spike's read-only "Mapping arrows, Page Up/Down" row would be a hint label. | spike `04a` |
| D22 | Connector jog device in the app | One row, shown only while the connector reports it armed, with no Arm toggle (arming is local at the host, S6-C7). It draws no outline on Move, because the outline marks the app's own devices. | S6-C8 (agrees, look not specified) |
| D23 | Cause in the browser build | "Not available in the browser" throughout the pane, the Jog tab included (as Settings 1.2). The Operations footer keeps its own "Needs the desktop app". | `0118` footer notice |
| D24 | Where the scenario is set up | **Slice 7 ships the Set up steps Tool change, Change position and Plate or Sensor position** (typed values and Set from here, section 11.10), because a slice is tried end to end and the guide needs a description. Slice 8 adds the database, the route with its fixture check, the trial and Save as machine (section 12). | S8-C9 lists all of these in slice 8 |
| D25 | Safe Z and Change height | Two values (ADR 5r7c decision 1): the description's **Safe Z** (machine Z, set in Set up, written as `G53 G0 Z`) and the profile's existing **Change height** (work Z, Machines tab; jobs without a description and Points' Go to, S4c-C7). The spec's strings stay ("Z at safe height", "Safe Z is above the machine's Z travel.", "Raise safe Z"). To keep Safe Z apart from the Machines tab's **Safe height** (work Z between cuts), every machine-coordinate field group in Set up ends with the 11 px `--panel-muted-fg` word "machine" (spike `07f`'s readout), and the Set up field is never called "height" (Proposal). | S7-C4, S7-C11 (agree) |
| D26 | The kind chips | Visible **You**, **Automatic**, **Controller** (the accepted spikes and the lead); the accessible names are **"You confirm"**, "Automatic", **"Controller does this"**, so a screen reader hears the spec's words and the chip fits a 272 px panel. The tooltip says the same words. | S7-C15 "labelled You confirm", S9-C16 "labelled Controller does this" |
| D27 | The motors row | Label **"Motors are held"**; the setting is the row's detail line: "Your machine: $1 = 255, motors stay on", "Your machine: $1 = 25 ms, motors turn off after a move", "Your machine: $1 not read" (Proposal). | S7-C11 puts "(your machine: `$1` = 255)" in the label |
| D28 | Rows beyond S7-C11's list | The rows are ADR bnmk's closed `Row` set, which adds three to S7-C11: **"Measure the tool"** (You, `Measure`), **"Work Z set"** (Automatic, `ZSet`, B and D) and **"Probe clip is off"** (You, `ClipOff`, B and D, so the spindle never starts with the clip on). One more is a **Proposal that needs a `Row` variant in bnmk**: **"Plate is in place"** (You, B and D), because nothing else asks for the plate before the probe moves down onto it. | S7-C11 |
| D29 | Measure and Release | **Measure** is the Resume of the change hold and **Release** the Resume of the last hold (ADR bnmk decision 2): both are presses in the guide. The toolbar's **Resume** is the same command: greyed "Confirm the tool change first" until a Measure or Release row is current, then it does what that row's button does. There are never two release paths. | S7-C2, S7-C11 |
| D30 | Where the database is picked | In **Set up, step 1 "What it looks like"**; the pick fills the pane's profile (it is always an existing own profile) and its vendor settings become changed rows. Add machine in the Machines tab is unchanged. | S8-C7 "the pick of an entry in the Machines tab … a profile is created" |
| D31 | Scenario D without a stock | The description is the machine's, the stock is the page's: Set up always offers D, and a page without a stock gets the Output check "Plate on the workpiece needs a stock on this page." and no job file (section 11.13). The touch point is the stock's centre or a typed work position (ADR 5r7c `OnStock`). | S7-C7 "the scenario is not offered and the row says why" |
| D32 | Play bar | The Play bar's one tool line lists the change's step names (section 11.12); the full list with marks is the guide and the Tool change pane. | S7-C18 "shows the same steps" |
| D33 | Spike `07e`'s "The new tool is measured: After each change \| First tool too" | Not built: the description of S7-C1 has no such field. | spike `07e` |
| D34 | Probe failure and the rows | A probe that does not touch (S7-C9) keeps the confirmed rows and offers Retry probe; every other end (Stop, lost connection, another alarm, door) clears them (S7-C17). | S7-C9 and S7-C17 overlap on `ALARM:4` / `ALARM:5` |
| D35 | Tool change pane's Play | No own Play: the Toolpath view's Play bar drives the pane (S9-C17). The spike's play glyph in the pane footer is not built. | spike `06` |
| D36 | Announcements | One pair of live regions for the tool change at app level (section 11.8), so the guide and the pane never announce the same step twice. | none |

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
- **Jog** is in the strip exactly when **Set up** is (the same owner test, `decodeSetupView` not null): absent for a member (S4-C3), present for an owner also while not connected. `MachineTab` (`lib/machinePaneStore.ts`) gains `"jog"`, and `rememberedTab` accepts it. `ToggleGroup` `itemWidth` stays 76 (three cells, 230 px).

### 0.5 Which tab opens

- The pane remembers the last tab on this computer (`curvyo.machine-pane`, field `tab`), one value for every profile.
- **First open** (nothing stored): **Set up** while the profile has no assistant answers (slice 1b), else **Settings**; from slice 4, **Jog** instead of Settings.
- A remembered tab the viewer cannot use (a member, a tab not built) opens **Settings**.
- **Opened by the Operations Jog button** (section 6.1): always **Jog**, remembered like a strip choice.

### 0.6 Focus and Escape

- **Opened by a key** on the toggle: the focus goes to the strip's pressed cell (or, with no strip, to the tab's first control: Read on Settings).
- **Opened by a mouse press:** the focus stays where the toggle returns it.
- **Tab order:** divider, strip, Full view, Close, then the tab's body (Settings: section 1.8).
- **Opened on Jog by a key:** on the toggle, the strip's Jog cell (as above); on the Operations Jog button, the jog cross's current arrow (Proposal: that button is pressed to jog).
- **Escape:** in a field, reverts the field's edit (`EntryField`'s rule) and keeps the focus there. Anywhere else in the pane, closes the pane (the font preview's rule); changed rows are kept (1.6). In the Jog tab and the Test runs step the first of these applies, one per press: end a held jog (the pad's rule), end the Focus point mode (`0118` W64), disarm an armed trash, cancel a rename or an open inline line (7.6, 7.7); only then close the pane. Escape never sends Stop (`0118`).
- **Mouse presses keep the focus in the Jog tab and the Test runs step (slices 4 to 6).** Their controls do not hand the focus back to the canvas (no `onReturnFocus`), because the pane losing the focus disarms every device (S5-C7) and ends a test run (S4b-C9). The Jog tab's body is a focusable scroll region (`tabIndex 0`, as Settings 1.8), so a press on empty space focuses the body and not the page. The strip keeps its handback: a mouse press on another tab gives the focus to the canvas, which disarms and ends a run, as intended.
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

Answered, kept from round 2: Frage 8kv9 (one I don't know per step, A), 41gw (Calibrate has one entry, default no), 4v2s (B), p712, hcyd (the pad lives only in the pane, section 6), a9kf (B: armed per device, section 9), 5ap8 (A: the Tool change pane is its own pane kind, section 13).

**Decided 2026-12-14 (Frage 5y7j, A, the customer's answer on the lead's brief):** a test level is written on the maker's press, and Stop, a Hold or Alarm, or the pane losing the focus restores the previous values unless the maker pressed Keep (section 8.8, S4b-C9). The earlier default B is void.

Slices 4 to 6 leave no question open; the own choices are marked **(Proposal)** in sections 6 to 10 and D12 to D23. Slices 7 to 9 leave none open either; their own choices are marked **(Proposal)** in sections 11 to 13 and D24 to D36.

## 6. Slice 4: Jog tab, Move and Stop

Owner only (a member has no Jog tab, S4-C3). The pad is the built `JogPad` of `0118` (W16 to W27, W39 to W64) and `0161` (UX 23.2): it is moved, not rebuilt, and every rule not named here stays as built (S4-C10).

### 6.1 What leaves the Operations tab

- **`components/panel/MachineControls.tsx`, `ControlsBody`:** the `JogPad` block, `padOpen`, `padId` and the pad's `pulseGate` go. The job block, Warnings, the job list, the Start checklist, the **Frame row** (laser and CNC) and the toolbar stay. The footer gets shorter by the pad; the toolbar never moves (`0118` W2).
- **`components/panel/MachineToolbar.tsx`:** `JogToggle` becomes the pane button. It keeps its place (after Home, 4 px), the glyph `Move` and the name and tooltip **Jog**. It drops `aria-expanded` and gets `aria-pressed` (true while the Machine pane is open for this page's profile and shows Jog) and `aria-controls={MACHINE_PANE_ID}`. Pressed look `--toolbar-icon-active-bg` / `--toolbar-icon-active-fg`. It is never greyed (opening moves nothing, `0118` criterion 20). As today it is absent for a member and on `job` controls.
- **Press:** if the pane is closed, open for another profile or on another tab, it opens the pane for the page's profile on **Jog** (`openMachinePane(profileId, byKey)`, then the tab, remembered, 0.5). Pressed again, it closes the pane (the 0.1 toggle's rule). A key press puts the focus on the cross's current arrow (0.6); a mouse press returns the focus as the toolbar does.
- **Files:** `components/panel/JogPad.tsx` moves (git move, ADR 3yy1 decision 1) into `components/machinePane/`. ADR 3yy1 names the target `JogTab.tsx`; these notes keep the pad as its own module `JogPad.tsx` beside the new `JogTab.tsx` (Proposal), because the pad alone is 544 lines and Points and Devices join the tab (`CLAUDE.md` §5). `hooks/useJogView.ts` keeps the step and gains the typed step and speed (6.4). Its `open` field is dropped and ignored when read, and the dead code goes in the same PR. `lib/jog.ts`, `lib/machineControls.ts` (`jogCause`, `homeButton`, `positionReadout`) and `hooks/useMachineControls.ts` (`useMachineControls(profileId, address, enabled)`, now called by the Jog tab with the pane's profile) are reused.
- **No profile loses its jog:** the pane exists for every profile that is not built-in and has a connection (`MachineBody.tsx`, line 61), and a built-in profile never has a connection (`session/machines/mod.rs`: `connection` is `None` for a built-in), so it never had the Operations pad either.

### 6.2 Component tree

```
MachinePane (0.2)
└─ JogTab                          components/machinePane/JogTab.tsx (new)
   ├─ body (scroll)                role="region", aria-labelledby the strip's Jog cell, tabIndex 0
   │  ├─ MoveSection               <section aria-labelledby="jog-move-heading">, 2 px outline slot (9.4)
   │  │  ├─ heading row            h3 "Move" · "Not homed" · Home · Unlock
   │  │  ├─ JogPad                 role="group" aria-label="Jog pad" (was "Jog")
   │  │  │  ├─ cross 3 x 3         arrows; centre Zero X Y or Set origin here; corner Focus point (laser)
   │  │  │  ├─ Z column            CNC always; laser only with motorised_z
   │  │  │  ├─ step block          ToggleGroup "Step" · Step field · Speed field · clamp lines
   │  │  │  └─ readout
   │  │  ├─ SafetyChecklist slot   focus pulse (laser), in the pad's place
   │  │  └─ failure line slot      AlertLine, role="alert"
   │  ├─ PointsSection             slice 4c (section 7)
   │  └─ DevicesSection            slices 5, 6 (sections 9, 10)
   ├─ live regions                 sr-only role="status" and role="alert" (6.5)
   └─ footer                       state line · Stop
```

Sections are separated as Settings groups are (1.3): 12 px body padding, a 1 px `--toolbar-icon` at 25 % rule above every section but the first, 8 px above each heading. Nothing collapses, and the Move section is always fully visible at 900 px (the body scrolls under it only when Points is long).

### 6.3 Move heading

One 32 px row, left to right:

| Control | Look | Name |
|---|---|---|
| **Move** | `h3` `SECTION_HEADING`, id `jog-move-heading` | none |
| **Not homed** | 12 px `--panel-muted-fg`, 8 px after the heading, only while connected and not homed since connect (D15; was the step pick's label, W18), not live | none |
| flex space | | |
| **Home** | secondary bar button, `House` 16 px + "Home" | from `homeButton(entry)`, as the toolbar's ("Home", or "Confirm home" while a member's Home waits) |
| **Unlock** | secondary bar button, `LockOpen` 16 px + "Unlock", 4 px after Home | "Unlock" |

- Home sends `model.command("home")`, Unlock `model.command("unlock")`: the same commands as the Operations toolbar and job block, one implementation each.
- **Greyed** (bar rule: `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and description): Home with `homeButton`'s cause; Unlock with "Not in Alarm" outside Alarm (D16), and with the connection causes. **Busy:** the glyph becomes `LoaderCircle` (`motion-safe:animate-spin`), `aria-busy`.
- The row fits at 360 px. It needs no second row.

### 6.4 Pad

- **Layout, pane 440 px and wider:** the cross (3 x 28 px cells, 4 px gaps, 92 x 92 px), then the Z column 4 px right of it, then 16 px, then the step block. Under all of it, 8 px down, the readout. **Under 440 px:** the step block wraps under the cross and Z column, 12 px below. **Coarse pointer:** 36 px cells as built.
- **Cross and cells:** as built. CNC: arrows, **Zero X Y** in the centre (`LocateFixed`); Z column **Z up** (`ArrowUpToLine`), **Zero Z** (the tool-on-surface glyph), **Z down** (`ArrowDownToLine`). Laser: arrows, **Set origin here** in the centre (`LocateFixed`), **Focus point** in the top-left corner (`Target`); Z column only with `motorised_z` (S4-C9): Z up, an empty middle cell, Z down. Arrow names by origin corner ("X+", "Y−", `lib/jog.ts` `ARROWS`). Bytes unchanged (S4-C10).
- **Page-bound cells (laser):** Set origin here and Focus point edit or use a **page**, while the pane belongs to a **profile**. They act on the active page (`useFramePage` of the active page) when it is a laser page whose machine profile is the pane's profile. Otherwise they are greyed with "The page uses another machine" (another profile) or "Not a laser page". Zero X Y, Zero Z and the arrows depend on no page.
- **Focus pulse checklist (`bjx3`):** when a Focus point pulse asks, `SafetyChecklist` (`components/panel/SafetyChecklist.tsx`, without `footer`) shows in the pad's place inside the Move section. The pad is hidden while it shows (its mode lives on, as in the footer today). Cancel and **Confirm and pulse** put the focus back on Focus point.
- **Step block:**

| Control | Look | Name |
|---|---|---|
| Step strip | `ToggleGroup` "Step" as built, items 36 px: CNC 0.01 · 0.1 · 1 · 10, laser 0.1 · 1 · 10 · 50, then "mm" 12 px muted `aria-hidden` | radios "1 mm" |
| **Step** field | `EntryField` 112 px, label "Step" inside at the left (`FIELD_FRAME_LABEL`), unit "mm", 3 decimals | "Jog step" |
| **Speed** field | `EntryField` 152 px, 4 px right of Step, label "Speed", unit "mm/min" | "Jog speed" |
| clamp lines | 12 px `--panel-muted-fg`, one line per clamp, under the fields, only while a clamp applies; not live; the fields' description | none |

- **Strip and fields** (S4-C5, Proposal for the pairing): a strip press sets Step to that value and Speed to that step's feed as sent today (connector `JogStep::feed`: 0.01 → 100, 0.1 → 300, 1 → 1,000, 10 and 50 → 3,000 mm/min). A typed Step keeps Speed; a typed Speed keeps Step. A typed Step equal to a strip value presses that cell; any other value leaves no cell pressed (`ToggleGroup` `value={null}`; it already supports it). Both are stored on this computer per profile (`curvyo.jog.<profileId>`, ADR 3yy1 decision 6, S4-C12); default 1 mm and 1,000 mm/min.
- **Older connector** (ADR 3yy1: `JogBy` answered `UnknownType`): Step and Speed are greyed with "Needs a newer connector", the strip and its closed steps work as before (`Jog`), and no clamp line shows.
- **Refused input:** zero, a negative number or text is refused in the field (`EntryField`'s refusal, "A positive number"), the previous value stays, nothing is sent.
- **Clamp lines** (S4-C5 words; values from the last Settings read, none before a read; the connector still clamps): "Speed clamped to $110 = 5,000 mm/min" (the X and Y rate that clamps: `$110` or `$111`, the lower one); "Z speed clamped to $112 = 1,000 mm/min" (Z column present); "Step clamped to $130 = 300 mm" (the travel of the axis that clamps). The value sent is the clamped one.
- **Readout:** `positionReadout` as built, now for both families: "X 120.00 Y 85.50 Z −2.00", 12 px `--toolbar-icon` tabular; a laser without motorised Z drops Z. Absent while there is no status (S4-C11).
- **Keys inside the pad:** as built (`0118` W24): one roving Tab stop over the arrows (and the Z column on a CNC), arrow keys move the focus and never the head, Enter is one step, Space held is a hold, the centre and corner cells are their own Tab stops. Slice 5 changes the arrow keys only while the keyboard is armed (9.7).

### 6.5 Footer and Stop

The footer of Settings and Set up (32 px, `border-t` `--toolbar-icon` at 25 %, 12 px side padding).

- **Left, the state line:** 12 px `--toolbar-icon`, not live. The state in words ("Idle", "Jogging", "Homing", "Alarm" with `TriangleAlert` 12 px, "Hold", "Running", "Paused", "Ready", "Done", or the connection cause "Connection lost", "Not paired"), then the segments that apply, each after " · ": "Going to Sensor · Z up" (7.9), "Armed" (9.4), "Armed (hook)" (10).
- **Right, Stop:** `Button` `variant="destructive"` `size="bar"`, glyph `Square`, label and name **Stop**. It is the Operations Stop (`model.command("stop")`), so a held jog gets its `0x85` and nothing stays queued (S4-C8); it also ends the Focus point mode, a Go to and Lower Z (7.9). It never asks and is never armed. **Enabled** whenever the Operations Stop is, and also in Jogging, Homing, Focusing, Pulsing and during a Go to. **Greyed** otherwise with "Nothing to stop".
- **Live regions** (the `ControlsBody` pattern): one sr-only polite region says a state change once (Homing and the state after it, W7; "Going to Sensor" and the state after it, W32; never "Jogging", W23), and one sr-only alert says failures in the controller's words.

### 6.6 States

| State | Pad (arrows, Zero, Set origin, Focus point) | Home | Unlock | Stop | Footer |
|---|---|---|---|---|---|
| Not paired, connection lost, no controller | greyed with the cause (`jogCause`); readout absent | greyed, same cause | greyed, same cause | greyed "Nothing to stop" | the cause |
| Browser build | greyed "Not available in the browser" (D23) | greyed | greyed | greyed | "Not available in the browser" |
| Idle, Ready, Done | enabled | enabled | greyed "Not in Alarm" | greyed | "Idle" |
| Alarm (also GRBL with `$22=1` before homing) | greyed "The machine is in Alarm" | enabled | enabled | greyed | "Alarm" + glyph; the controller's words in the failure line |
| Homing | greyed "Homing" | busy | greyed | enabled | "Homing" |
| Jogging (this pad) | the held arrow pressed; other presses ignored | greyed "Jogging" | greyed | enabled | "Jogging" |
| A job runs (Running, Paused, Hold of a job) | greyed "A job is running" (S4-C4) | greyed | greyed | enabled | the state |
| Tool-change hold (`0161` criterion 99) | arrows, Zero and Home enabled, as built | enabled | greyed | enabled | "Paused" |
| Older connector without `JogBy` | strip and arrows as built; Step and Speed greyed "Needs a newer connector" | | | | |
| `error:15` or an alarm after a jog (S4-C6) | as the state that follows | | | | failure line with the controller's words, e.g. "error:15, jog target exceeds machine travel." |
| Member | no Jog tab | | | | |

### 6.7 Canvas

While the Jog tab shows and the last status carries a position, the head ring of `0029` section 5 (as Frame draws it, `0118` W33) is drawn on the active page when its profile is the pane's profile, mapped by the origin corner, jumping to each status push. Nothing is drawn without a status. Opening the tab, switching tabs or reconnecting sends nothing but status requests (S4-C11).

### 6.8 Keyboard, focus and names

- **Tab order in the Jog tab:** the body region, Home, Unlock, the pad (in its built order), the step strip (one stop), Step, Speed, then Points (7.12), then Devices (9.9), then the footer's Stop.
- Mouse presses keep the focus (0.6). No new shortcut; no global chord; Escape as 0.6.
- **Names:** body region named by the strip's Jog cell ("Jog"); Move section by its heading; the pad group "Jog pad" (renamed from "Jog", so it does not repeat the region's name; tests that query it follow).

## 7. Slice 4c: Points

The second section of the Jog tab, below Move. Controller rows are GRBL family only.

### 7.1 Component tree

```
PointsSection                      components/machinePane/PointsSection.tsx (new)
├─ heading row                     h3 "Points" · "Read at 14:05" · Read · Add point
├─ state line slot                 "Homing is off: …"
├─ failure line slot               AlertLine, role="alert"
└─ list                            role="grid" aria-label="Points"
   ├─ rowgroup "Work zeros"        caption · G54 … G59 rows (unset folded) · G92 row while non-zero · axis line (7.6)
   ├─ rowgroup "Controller positions"  caption · G28 · G30
   └─ rowgroup "Own points"        caption · own rows · add line (7.7)
```

Reused: `EntryField`, `RenameField` (`components/ui/rename-field.tsx`), `useDeleteArm` (inline delete), `AlertLine`, `iconButtonClass("plain", 24)`, `SECTION_HEADING`, `Tooltip`. New: the grid rows and the axis line.

### 7.2 Heading row

32 px: `h3` **Points**; 6 px; "Read at 14:05" 11 px `--panel-muted-fg` ("Not read" before a read); flex; **Read**, a 28 px icon button `Download` named "Read points from the machine" (greyed with the Settings causes, 1.2; busy `LoaderCircle`); 4 px; **Add point**, a secondary bar button `Plus` + "Add point" (greyed "Adding a point" while the add line is open). There is no success notice: the timestamp is the table's.

**Read triggers (S4c-C2):** opening the Jog tab while connected and no job runs, the end of a Set, Make active or Clear, and the Read press. Never polled, never while a job runs. While reading, the rows stay as they are.

### 7.3 Groups and captions

- Caption row per group, 24 px, 11 px `--panel-muted-fg`, not focusable (`role="row"` with one `columnheader`, skipped by the arrow keys): "Work zeros · offsets in machine coordinates", "Controller positions · machine coordinates", "Own points · machine coordinates".
- **Never read** (this session) or disconnected before a read: the Work zeros and Controller positions groups show their caption and one line "Not read yet." 12 px muted. Own points are app data and always show.
- A row the controller did not answer shows "—" for its coordinates, and its Go to is greyed "Not read" (S4c-C1).

### 7.4 Rows

32 px (under 440 px of pane width: 44 px, the coordinates on a second line under the name). Left to right: a 20 px lead cell (16 px glyph or radio); the name 14 px `--toolbar-icon`, 6 px, the code 11 px `--panel-muted-fg`; flex; the coordinates 12 px `--panel-muted-fg` tabular, 3 decimals, minus as U+2212, Z only on a mill or with `motorised_z` ("X 40.000 Y 60.000 Z −42.150"); 8 px; three 24 px action cells, 4 px apart, in fixed columns so actions align from row to row: **Go to**, **Set**, **third** (trash, Clear, lock or empty).

| Kind | Lead | Name and code | Go to | Set | Third |
|---|---|---|---|---|---|
| Work zero | radio (16 px ring; active: filled `--editor-accent` dot) | "Work zero 1" … "Work zero 6", `G54` … `G59` (D14); the active row's name semibold and "active" 11 px `--toolbar-icon` after the coordinates | yes | Set work zero here (opens 7.6) | lock while locked |
| Fold of unset systems | `ChevronRight` / `ChevronDown` 16 px | "G56 to G59" + " · not set" muted; non-adjacent: "G55, G57 to G59 · not set" | | | |
| Temporary offset (only while non-zero, S4c-C4) | `CircleDashed` | "Temporary offset", `G92` | none | Set here (opens 7.6) | **Clear** `Eraser` |
| Controller position | `Anchor` | "Park position" `G28`, "Second position" `G30` (D12) | yes | Set from here (sends at once) | lock while locked |
| Own point | `MapPin` | the maker's name | yes | Set from here (sends nothing, stores the head's position) | trash |

- **Fold:** the work zeros that are zero on every axis and not active fold into one row, collapsed by default per session; a press expands them in place as ordinary rows (their Go to goes to machine zero, S4c-C10).
- **Moving look** (7.9): the row's ground is `--value-fill`, the Go to cell is held (`HELD`), `aria-busy` on the row.

### 7.5 Actions, glyphs and names

| Action | Glyph | Name and tooltip | Sends |
|---|---|---|---|
| Make active | the radio | "Make Work zero 2 G55 active" | `G55` (S4c-C4) |
| Go to | `Navigation` | "Go to Work zero 2" | Curvyo's moves as one `MovePath` (ADR sznq), 7.9 |
| Lower Z | `ArrowDownToLine` | "Lower Z to −5.000 mm" | one Z move (`MovePath`, S4c-C8) |
| Set work zero here | `LocateFixed` (the pad's Zero glyph) | "Set Work zero 2 here" | opens the axis line |
| Set from here, `G28` / `G30` | `LocateFixed` | "Set Park position here" | `G28.1` / `G30.1` only (S4c-C3) |
| Set from here, own point | `LocateFixed` | "Set Sensor here" | nothing; stores the head's machine position |
| Set here, `G92` | `LocateFixed` | "Set the temporary offset here" | opens the axis line |
| Clear, `G92` | `Eraser` | "Clear the temporary offset" | `G92.1`, at once, no confirm (Proposal: a controller reset clears it too) |
| Delete own point | `Trash2` | "Delete Sensor"; armed: "Press again to delete Sensor" | nothing to the controller (S4c-C13) |

### 7.6 The axis line (Set work zero here, Set here on `G92`)

A press opens one 32 px line in place under its row (it pushes the rows below; nothing else opens, and only on a press). `role="group"` named "Set Work zero 2 here". Left to right, indented 20 px: per axis (X, Y, and Z on a mill or with motorised Z) a 32 px axis cell (`aria-pressed`, the Settings mask cell look, 1.3) and 4 px later an `EntryField` 88 px, unit "mm", default "0.000", named "X work coordinate"; then a 24 px `Check` button "Set Work zero 2" and a 24 px `X` button "Cancel".

- **Opens with every axis pressed** ("All"); pressing a cell drops or adds that axis (S4c-C4: X, Y, Z or All). With no axis pressed, the tick is greyed "No axis picked".
- The typed value is the work coordinate the head's place becomes (`G10 L20 P2 X0 Y0 Z0` with the pressed axes only; `G92 X… Y…` for the temporary offset). Enter in a field or the tick sends; Escape or the cross closes without sending.
- **Focus:** on open, the first axis cell; after sending or cancelling, the row's Set cell. Under 440 px the line wraps after the axes (two lines).
- The pad's Zero X Y and Zero Z are this action on the active system with X Y or Z and 0 (S4c-C5): one implementation.

### 7.7 Add point

**Add point** opens an inline line at the end of Own points (32 px; under 440 px two lines): `MapPin`; a name field (the `RenameField` look, 24 px, 1 px `--editor-accent` border, 140 px, prefilled "Point 4" and selected); X and Y (and Z on a mill) `EntryField`s of 88 px, prefilled with the head's machine position from the last status (empty without a status), Z empty means a point without Z (S4c-C8); a 24 px `Check` "Add point" and a 24 px `X` "Cancel".

- Enter in any field or the tick keeps it; the tick is greyed with "Needs a name" or "Needs X and Y". Escape or the cross drops it. Duplicate names are allowed (Proposal). Names take 1 to 64 characters (the field stops at 64); with 100 own points (ADR sznq decision 6) Add point is greyed with "100 points at most".
- On keep, the row joins the list in place and the focus goes to its name cell. Nothing is sent to the controller.

### 7.8 Rename and delete (own points)

- **Rename:** F2 on the row, or a double-click on the name, puts `RenameField` in place of the name (Enter writes, Escape cancels, blur commits a valid name; an empty name gets the invalid look and the refusal "Needs a name").
- **Delete:** the inline delete confirm (`useDeleteArm`): the first press arms (row `--destructive-soft`, trash a filled `--destructive` square with a white glyph), the second press removes; 400 ms guard, 4 s, Escape, a press elsewhere, focus leaving the row disarm. After removal the focus goes to the next row, else the previous one.
- Own points are the machine profile's reference points of `0140`, synced with the profile; locks and roles do not apply (S4c-C13).

### 7.9 Go to and Lower Z

- **Press Go to:** the row takes the moving look; its coordinates are replaced by "Going to · Z up" while Z rises (mill; ADR sznq skips the raise when the head is already higher) and "Going to" while X and Y move (laser: "Going to" only), 12 px `--toolbar-icon`; the footer reads "Going to Sensor · Z up", then "Going to Sensor". The polite region says "Going to Sensor" once. Every other Go to, Set, Make active, Clear, the pad and Home are greyed with "Going to Sensor"; Stop is enabled. A second press on the moving Go to does nothing (S4c-C11).
- **Arrival on a mill at a point with Z:** the coordinates return, and the row's Go to cell becomes **Lower Z** in the same place. It ignores presses for 400 ms after it appears (the delete-arm guard, so a double press never plunges). It stays until any other motion, Stop, a state change or the next Read; then it is Go to again. Its press reads "Lowering Z" in the row and "Lowering Z at Sensor" in the footer. A point without Z, and every point on a laser, never offers Lower Z (S4c-C8, S4c-C9).
- **Stop, Hold, a lost connection:** the motion ends (S4c-C11), the row returns to its plain look, and nothing is queued.
- **Failure** at the press or during the move: the failure line under the heading, "Go to Sensor stopped: <the connector's or controller's words>."

### 7.10 Greyed causes

Go to, Set, Make active, Clear and Read are greyed (bar rule) with the first cause that applies: the connection causes and "Not available in the browser"; "A job is running" (also during the tool-change hold, Proposal); "The machine is in Alarm"; "Homing"; "Jogging"; "Going to <name>"; then per action:

- **Go to:** "Home first" (`$22=1` and not homed, S4c-C12); "Set a Change height first" (a mill whose profile has no Change height, S4c-C7); "Outside the travel" (the target from the read offsets lies outside the travel of the last Settings read, S4c-C10; without a read the connector decides and its refusal goes to the failure line); "Not read".
- **Set from here** (`G28`, `G30`, own points): "Home first" as above. **Set work zero here, Make active, Clear and a typed own point need no homing** (S4c-C12).
- A lock does not grey: it replaces the cell (7.11).

### 7.11 Locks (owner), homing off

- **Locked rows** (keys `G28`, `G30`, `G54` to `G59`, `G92`, "active system", slice 2): the Set cell (and Clear on `G92`) holds `Lock` 14 px `--panel-muted-fg`, `role="img"`, with the lock sentence of 3.1 as name and tooltip; it is not a cell the arrows stop on. **Go to stays** (S4c-C6).
- **Active system locked:** the radios are static glyphs, not cells and not Tab stops, and the Work zeros caption ends with a 12 px `Lock` named "Active work zero locked at the connector by Marc on 13 Dec 2026".
- A lock that arrives between the read and the press: nothing is sent, and the failure line reads "G55 locked, not written." (S4c-C6).
- **Homing off** (`$22=0` in the last Settings read): the state line under the heading, `Info` 12 px + "Homing is off: points are measured from where the machine was switched on" (S4c-C12 words), 12 px muted, not live. Without a read, no line.

### 7.12 Keyboard and names

The list is **one Tab stop** with the row and cell keys of the shared workspace tree (`docs/design-system.md` "Properties panel: shared workspace", row Keys):

- Up and Down move between rows (captions and "Not read yet." skipped); Home and End go to the first and last row. Left and Right move across the row's cells: lead (radio or fold), name, Go to, Set, third. The focus lands on the name cell when entering a row.
- Enter or Space presses the focused cell. On the radio cell, Enter or Space makes that system active (**manual activation**: moving the focus never sends `G54` to `G59`). On the fold row, Enter, Space or Right expands and Left collapses.
- On an own point: F2 renames; Delete arms the trash, and Delete or Enter on the armed row removes (inline delete keys).
- The arrow keys in this list never jog, even with the keyboard armed (D17).
- `role="grid"` named "Points"; `rowgroup`s named by the group; rows `role="row"`, cells `gridcell`; the radio cell `role="radio"` with `aria-checked`; the fold `aria-expanded`; the moving row `aria-busy`. The coordinates are read as shown.

### 7.13 Canvas markers (Proposal, from the accepted spike)

While the Jog tab shows, on the active page when its profile is the pane's: every point with coordinates is drawn with its name, in the WebGL draw list (screen-constant, never exported). Work zeros as the user-origin cross of `0118` W46 without the square; controller positions as an 8 px diamond; own points as a 6 px dot; 1 px `--toolbar-icon` over the `--selection-casing` casing, names 11 px. The marker of the focused or hovered row, or the moving one, turns `--editor-accent`. During a Go to, a 1 px dashed `--editor-accent` line (4 on 4) runs from the head ring (6.7) to the target.

## 8. Slice 4b: Test runs (Set up tab, step 5)

Owner only (no Set up tab for a member, S4b-C5). Laser and mill.

### 8.1 Where

- The step list of 2.2 grows to five: step 5 **Test runs**, after Safe values; the footer reads "Step 5 of 5".
- **Safe values gets Next** (secondary, after Show in Settings; Proposal): it moves to Test runs without writing. Level 1 is written by Run level 1 itself (S4b-C6).
- Done summary (2.3): "Kept level 3 · 4,700 mm/min", "Kept level 2 after a lost step", or "Not tested" (after I don't know).

### 8.2 Component tree

```
SetupStep "Test runs"              components/machinePane/TestRunStep.tsx (new), inside SetupTab
├─ Directions block                Check X · question · Check Y · question · $3 proposal row
├─ Pattern block                   Axes (mill) · Size
├─ Checklist block                 four confirm lines (five while the position is unknown)
├─ Level block                     level line · speed and acceleration · measure · Run level n · ladder
├─ Answer block                    Return check · Faster / Keep / Slower, or Run again / Keep
├─ failure line slot               AlertLine, role="alert"
└─ actions                         Restore previous values · I don't know
SetupTab footer                    "Step 5 of 5" · Stop (only while step 5 is current)
```

Reused: `ToggleGroup`, `EntryField`, `MaskRow` and its changed-row dot and revert (1.3, 1.6), the checklist line look of `SafetyChecklist` (`bjx3`), `buttonClass`, `AlertLine`, the footer Stop of 6.5.

### 8.3 Directions (S4b-C11)

- Line "Directions" 12 px semibold. **Check X**, a secondary bar button with the `Move` glyph: a press jogs +X by 5 mm (inside the travel, with the 6.4 clamps). Then "Did the tool move to the right?" ("head" on a laser) as a `ToggleGroup` **Yes** \| **No** (choosing moves nothing).
- **Check Y** then appears, jogging +Y by 5 mm, with "Did the tool move away from you?" Yes \| No.
- **A No:** under the questions, the `$3` row of Settings ("Direction invert `$3`", the mask cells) with that axis's bit flipped as a changed row (dot, revert), and **Show in Settings**. It is never written here (S4b-C11). The Check buttons are greyed with the motion causes (8.9).
- Checking directions does not gate Run level 1 (Proposal; the criteria do not ask for it).

### 8.4 Pattern

- **Axes** (mill only, D20; maps to ADR k08s `PatternAxes`, whose variants the architect fixes to these two): `ToggleGroup` "Axes" with **X Y** \| **Z**, 64 px items, default X Y. X Y runs the spec pattern in the plane (back and forth per axis, the diagonal, a square with sharp corners, three rounds); its level steps `$110`, `$111`, `$120` and `$121` together. Z runs back and forth along Z, stepping `$112` and `$122`. A laser has no Axes pick (X Y).
- **Size:** `EntryField` 112 px, label "Size", unit "mm", the square's side for X Y (default 50) and the length for Z (default 20, Proposal), clamped to the travel when it is known, with the clamp line "Size clamped to the travel: 120 mm".
- **Canvas:** while the step is current and the position is known, on the active page when its profile is the pane's, the pattern's square is drawn at the head's place: 1 px dashed `--editor-accent` (4 on 4) with "50 × 50 mm" 11 px. During a run the head ring moves (6.7).

### 8.5 Checklist (S4b-C4)

Line "Before the run" 12 px semibold, then one checkbox line each (`checkboxClass`, text 14 px, the `bjx3` checklist line look). These are statements the maker confirms (content, not hints):

1. "Nothing is in the pattern's area: no workpiece, no clamp."
2. Mill only: "The spindle is off and Z is at the top."
3. "My hand is on the emergency stop."
4. "The start point is marked on the machine."
5. Only while the position is unknown: "The 50 × 50 mm pattern fits from where the head stands."

The boxes clear when a run ends, so each run is confirmed anew.

### 8.6 Level block

- Line 1: "Level 2 of 5" 12 px `--panel-muted-fg` (the levels up to the cap, S4b-C1).
- Line 2: the rate 20 px semibold tabular "3,750 mm/min", then 14 px " · 400 mm/s²". When X and Y differ (each capped on its own, S4b-C2): "X 3,750 · Y 3,000 mm/min".
- Line 3, 12 px muted: the human measure, one side of the pattern at this level, "50 mm in 0.8 s".
- **Run level 1:** a primary bar button with `Play`, named "Run level 1", described "Writes $110, $111, $120, $121 and runs the pattern". A press writes the level's rows (the Write of S1-C6) and runs. Later levels run from the answer block (Faster, Run again); the spec's "Run level n" is this button for the level the run starts at, which is always level 1. While it runs, the glyph is `LoaderCircle`, `aria-busy`, and the footer reads "Step 5 of 5 · Running level 2".
- **Ladder:** `<table aria-label="Levels tried">`, 24 px rows, 12 px; columns Level, Speed, Acceleration, Returned. A done level has a `Check` 12 px and its answer ("Yes", "No: lost step", "Not sure", "Stopped"); the current level has a 6 px `--editor-accent` dot. Not focusable.

### 8.7 Answer block (after each level, once the machine is Idle)

1. "Did the head come back to your mark?" (the tool on a mill), three secondary bar buttons **Yes**, **No**, **Not sure**. They are buttons, not radios, because No acts on its press (S4b-C8).
2. After **Yes:** "Do you feel safe going faster?" **Faster** (secondary, `ArrowUp`; writes and runs the next level), **Keep** (primary, `Check`, label "Keep 3,750"; ends the run, nothing restored, the rows stay as changed rows, S4b-C7), **Slower** (secondary, `ArrowDown`; writes the previous level, or the values from before the run at level 1, and ends).
3. **No:** acts as Slower for this level at once; the ladder says "No: lost step".
4. **Not sure:** **Run again** (secondary, `RotateCcw`; reruns this level with no write) and **Keep**. Never Faster (S4b-C8).

- **At the cap:** Faster is greyed with "That is the highest the assistant goes", that sentence shows as a 12 px line under the buttons, and **Show in Settings** joins them (S4b-C1). A value the maker already holds above the cap: Faster greyed with "Already above the assistant's highest value".
- **Locked row** (S4b-C6): the line "$110 locked, not changed." and Faster greyed with "Locked at the connector".
- **Keep, Slower and No** end the run, and the step becomes done with its summary (8.1). With the focus in the block, it goes to the summary button.

### 8.8 Stop and restore (Frage 5y7j A, S4b-C9, S4b-C10)

- **Stop** sits in the Set up footer (the 6.5 button) while step 5 is current. It follows the 6.5 rule: enabled whenever anything moves (a Check X or Check Y jog, Jogging, Homing, a level's pattern, a restore write in flight) and, beyond that, from the first Run press until the run ends (between levels too); otherwise greyed with "Nothing to stop".
- Stop, a state change to Hold or Alarm, or the pane losing the focus (Escape closes the pane, 0.6, so it counts) ends the run at once with a jog cancel. Unless Keep was pressed, it restores the values from before the run with one write of the rows the run changed. The ladder marks the level "Stopped"; the step stays current with Run level 1 offered for a new run. No notice is shown.
- **Restore previous values** (secondary, `Undo2`) shows while the controller holds a level written by this run that Stop or Keep has not settled: during the run, after a failed restore and after a lost connection. Its press is the restore write. It stays after a reconnect; nothing is written by itself (S4b-C10).
- **Failure lines** (one `AlertLine`, the controller's words first): "Connection lost at level 3. The controller keeps level 3."; "Restore failed: <words>. The controller keeps level 3."; a refusal of a write: "Level 3 not written: <words>."
- **I don't know** (secondary) shows only before the first level runs: the step is done as "Not tested", and nothing is written.

### 8.9 States and causes

Run level n, Faster, Slower, Run again, Check X and Check Y are greyed with the first cause that applies: the Settings causes (1.2: connection, "Not available in the browser", "A job is running", "The machine is in Alarm", "The machine is on hold"), "Homing", "Jogging", then "Not everything confirmed" (Run only, until the checklist is complete). A member has no Set up tab.

### 8.10 Keyboard and names

- **Tab order in step 5:** Check X, its answer (one radiogroup stop), Check Y, its answer, the `$3` row's cells and revert, Show in Settings, Axes (one stop), Size, the checklist boxes, Run level n, the answer buttons, Restore previous values, I don't know; then the footer's Stop.
- After a key press on Run, the focus stays on the busy button. When the answers appear, a key-started run moves the focus to **Yes**. After Faster by key, the focus stays on Faster.
- Mouse presses keep the focus (0.6), so no press inside the step ends the run. Enter and Space press; no shortcut.

## 9. Slice 5: Devices (keyboard and gamepad)

The third section of the Jog tab. Owner only (a member has no Jog tab, so nothing to arm, S5-C12).

### 9.1 Component tree

```
DevicesSection                     components/machinePane/DevicesSection.tsx (new)
├─ heading row                     h3 "Devices"
├─ failure line slot               AlertLine, role="alert" (a lost device)
├─ "No gamepad support in this window"   12 px muted, only without the Gamepad API
├─ DeviceRow "Keyboard"            always first
├─ DeviceRow × n                   each gamepad or dial seen in this window, in order seen
│  └─ MappingRow                   gamepads only: disclosure + MappingBody
└─ HookRow                         slice 6 (section 10)
```

New: `hooks/useJogDevices.ts` (arm state per device, the idle clocks, the disarm causes; the clock injected for tests, S5-C14), `lib/gamepadMap.ts` (pure mapping from Gamepad state to jog requests).

### 9.2 Device row

40 px. Left to right: glyph 16 px (`Keyboard`, `Gamepad2`); a two-line block, the name 14 px `--toolbar-icon` and the state line 12 px `--panel-muted-fg`; flex; the **Arm** toggle.

- **Arm:** 76 x 28, `toggleClass("panel")`, glyph (the device's) + word. Unpressed it reads "Arm"; pressed it reads "Armed" on `--armed-accent` with white text and glyph (the "Armed action" fill). `aria-pressed`; named by `aria-labelledby` = word + device name, "Armed Xbox Wireless Controller" (D18). Greyed (bar rule) with the first cause that applies: the connection causes, "Not available in the browser", "A job is running" (S5-C11; it is enabled during the tool-change hold), "The machine is in Alarm", "Not found".
- **Device name:** the Gamepad's `id` up to its first " (" (Proposal: "Xbox Wireless Controller"). A second device of the same name gets " 2".
- **A device not found** (seen in this window, now gone): the name and glyph in `--panel-muted-fg`, state "not found", Arm greyed "Not found". Rows exist only for devices seen in this window, so nothing needs deleting.

**State line words:**

| Device state | Keyboard | Gamepad |
|---|---|---|
| Not armed, nothing happened yet | (empty; the name centres in the row) | "connected" |
| Armed, waiting for neutral (S5-C3) | "Armed · release the keys first" | "Armed · release the stick first" |
| Armed | "Armed · pad focused" or "Armed · pad not focused" | "Armed" |
| Last idle minute (S5-C10) | "Armed · disarms in 0:48" | "Armed · disarms in 0:48" |
| Disarmed by a cause (9.8) | the cause, until the next arm | the cause, until the next arm |
| Gone | | "not found" |

### 9.3 Arming (S5-C2, S5-C3)

- A press arms that device only. Arming moves nothing. Every input that is already deflected or held at the moment of arming is ignored until all of that device's axes and buttons have been at neutral once (the "release … first" state line).
- A second press disarms that device only. **Stop** (footer) disarms every device (9.8).
- The armed state is per device, per window and per session, never stored (S5-C13).

### 9.4 Armed look (S5-C14)

- **Move section outline:** the section always carries a 2 px transparent border with 6 px radius and 6 px padding, so nothing moves. While any app device is armed, the border takes `--armed-accent`.
- **Footer:** the segment **Armed**, 12 px semibold `--toolbar-icon` after an 8 px `--armed-accent` disc. It is not accent text, because `--editor-accent` on `--panel-bg` is under 4.5:1 for 12 px.

### 9.5 Gamepad jog (S5-C4, S5-C6)

- **X and Y:** the left stick or the D-pad (mapping); **Z:** the triggers or the right stick (mapping), absent on a laser without `motorised_z`. Arrows follow the pad's corner mapping (screen direction, `ARROWS`).
- **Stick:** a deflection past the deadzone is a hold along the **dominant axis** (Proposal; one axis at a time, as the pad), at the typed Speed with the 6.4 clamps. Back inside the deadzone counts as a release: exactly one `0x85`.
- **D-pad and triggers:** the pad's reducer. A press released within 300 ms is one step of the typed Step; a longer press holds until release.
- **Step button** (mapping): each press moves to the next strip step, wrapping. The strip and fields update, and the clamp lines follow.
- **No device button stops** (ADR w7dv decision 2: no Stop mapping). The on-screen Stop and the machine's emergency stop are the guaranteed stops. Start and Back never start, pause or stop a job (S5-C4).
- **One held jog at a time** over all devices; a second device's input waits until the first releases (ADR w7dv).
- While a device holds a jog, the pad's matching arrow shows the held look, so the screen shows what moves (Proposal).

### 9.6 Mapping row (gamepads only)

- A 28 px disclosure row under the device, indented 28 px: a `ChevronRight` / `ChevronDown` button "Mapping" (`aria-expanded`, `aria-controls`), then the summary 12 px muted, "deadzone 12 % · left stick X Y · triggers Z" (a readout of the values, not a hint). Closed by default; open or closed per window session. It opens only on a press.
- **Open**, rows of `PANEL_ROW` with a 96 px label:

| Label | Control | Default |
|---|---|---|
| X Y from | `ToggleGroup` **Left stick** \| **D-pad** | Left stick |
| Z from | `ToggleGroup` **Triggers** \| **Right stick** (not on a laser without motorised Z) | Triggers |
| Deadzone | `EntryField` 88 px, unit "%", 5 to 50 (ADR w7dv: 0.05 to 0.5) | 12 |
| Step button | `ToggleGroup` **A** \| **B** \| **X** \| **Y** (standard layout) | A |

- Stored on this computer per device name (`curvyo.jog-devices`, S5-C13), not in the project.

### 9.7 Keyboard jog (S5-C5, D17)

- **Keys jog only when** the Keyboard is armed **and** the focus is on a cell of the pad's cross (arrows, centre, Focus point corner) or the Z column. Then: the **arrow keys** jog by screen direction (the arrows' corner mapping), **Page Up** jogs Z+ and **Page Down** Z− (only with a Z column). A key released within 300 ms is one step; held, it is a hold until key-up, which sends exactly one `0x85`. Key repeat is ignored. An arrow with Ctrl, Alt, Meta or Shift does nothing.
- While the Keyboard is armed, the arrow keys no longer move the focus inside the pad; any focused cell of the set jogs in every direction, so the roving focus needs no arrow moves (Tab leaves the cross as built). Disarmed, the keys are as built (6.4).
- **Two separate focus signals** (to be reflected in ADR w7dv, whose decision 2 lets "the pad losing focus" disarm every device): focus **on the cross or Z column** only gates whether keyboard keys emit (`PadFocus`, the "pad focused" state line); focus **leaving the pane** disarms every device (9.8, S5-C7). Focus on Arm, the strip or the points list is inside the pane and disarms nothing; otherwise pressing Arm could never arm.
- **Typing in a field never jogs:** Step, Speed, Size, every `EntryField`, the rename and add fields, the axis line; nor do the step strip, the tab strip, any radiogroup, the points list or the Devices controls. Their keys keep their own meaning.
- The keyboard's state line says "pad focused" exactly while the focus is in that set of cells.
- These keys join `docs/design-system.md` "Keyboard shortcuts established so far" as rows of the Jog tab (D21).

### 9.8 Disarm causes (S5-C7 to S5-C10)

| Event | Disarms | State line of each disarmed device |
|---|---|---|
| The window loses focus or is hidden | every device | "Disarmed: the window lost focus" |
| The focus leaves the pane (incl. closing it or switching tab) | every device | "Disarmed: the pane lost focus" |
| Stop (footer or Operations) | every device | "Disarmed: Stop" |
| A job starts | every device | "Disarmed: a job started" |
| Hold or Alarm | every device | "Disarmed: Hold" / "Disarmed: Alarm" |
| Connection lost | every device | "Disarmed: connection lost" |
| The pane switches to another profile | every device | "Disarmed: other machine" |
| 10 minutes without jog input of that device | that device | "Disarmed after 10 minutes without jog" |
| The device disappears | that device | "not found", plus the failure line "Xbox Wireless Controller lost at 14:21. Jog stopped and disarmed." (S5-C8) |

- A running jog is cancelled at once (`0x85`). Nothing re-arms by itself.
- **Announcements (polite, once per event):** "Keyboard and Xbox Wireless Controller disarmed: Stop". When the last minute starts: "Xbox Wireless Controller disarms in 1 minute". The countdown text itself is not live.
- The failure line stays until that device is armed again or the tab is left.

### 9.9 Keyboard order and names

Per device in order: Arm; for a gamepad, the Mapping disclosure, then its controls while open. The Devices heading and the state lines are not Tab stops. The section is `<section aria-labelledby>` its heading.

## 10. Slice 6: The connector's jog device in the Jog tab

The input hook is configured and armed only with `curvyoctl` (S6-C1, S6-C7). The app shows it and changes nothing.

- **Hook row** (D22): the last row of Devices, shown only while the connector's status reports "Armed (hook)" (S6-C8). 40 px: glyph `Server` 16 px; name "Jog device at the connector" 14 px; state line 12 px muted "Armed (hook) at workshop-pi" (the connector's name from identify); no Arm toggle and no button.
- **Footer:** the segment **Armed (hook)** with the 8 px `--armed-accent` disc (9.4 look). The Move section's outline is not drawn for it (D22).
- **Announcements (polite, once):** "The connector's jog device is armed" when the row appears, "… is disarmed" when it goes.
- Nothing in the pane changes otherwise: the pad, the points and the app's own devices work as before, under the connector's rules (S6-C2). A member has no Jog tab, so a member's app shows nothing.

## 11. Slice 7: The tool-change guide and the manual scenarios

Mill pages on GRBL and grblHAL. The guide lives in the **Operations tab** (the Machine controls footer); the scenario is set up in the **Set up tab** (11.10, D24). Rule of the whole slice ("What Curvyo can know"): a row shows a fact only from the controller's last report; everything else is a **You** row the operator confirms.

**Examples in sections 11 to 13** use one machine: homed to X 0 Y 0 at the front left and Z 0 at the top, so machine X and Y are positive (0 to 300 mm) and machine Z is negative (0 to −60 mm). Real values are what `MPos` reports; tests take their numbers from their fixtures, not from these examples.

### 11.1 What is where

| Part | Where | Who |
|---|---|---|
| The guide (rows of the next change, Confirm, Measure, Retry probe, Release) | Operations tab, `MachineControls` footer, between the job block and the job list | owner works it; member sees it read-only (S7-C20) |
| The scenario, Safe Z, change position, plate or sensor position, plate thickness, probe feed and distance | Set up tab, steps Tool change, Change position, Plate position or Sensor position (11.10) | owner (a member has no Set up tab) |
| Jog, Home, Zero during the hold | the Jog tab (section 6), opened by the toolbar's Jog; Home in the toolbar | as `0161` criterion 99 |
| The step names while Play stands at a change | the Play bar's tool line and the 3D preview pane's tool line (11.12) | everyone |

### 11.2 Component tree (guide)

```
MachineControls                      components/panel/MachineControls.tsx (ControlsBody)
├─ JobBlock                          state line "Paused at line 1,482: Tool change: T2 3 mm ball" (as built, toolChangeLine)
├─ ToolChangeGuide                   components/panel/ToolChangeGuide.tsx (new), only while a change is in play (11.3)
│  ├─ heading row                    h4 "Tool change 1 of 2" · "T1 → T2" · Tool change view toggle (slice 9, 13.1)
│  ├─ facts line                     "Controller: Hold · Z −2.000 · probe open · door closed"
│  ├─ <ol> ToolChangeRows            components/panel/ToolChangeRows.tsx (new; also used by the Tool change pane, 13.5, and the trial, 12.5)
│  │  └─ ToolChangeRow × n           glyph · label · chip · detail · the current row's button or failure block
│  └─ (no live region: 11.8)
├─ JobList                           compact while the guide shows (the `asking` rule)
└─ Toolbar                           Home | Jog | Send job…, Resume (= Release, 11.6), Pause, Stop
```

- `ControlsBody` already holds the hold detection (`inToolChange`, `toolChangeLine` in `lib/machineControls.ts`, `status.tool_change` in `lib/connectorText.ts`). The guide draws `Status.change` (`GuideView`, ADR bnmk decision 2) through the same model (`useMachineControls`), with the row texts from the editor's one string table (bnmk decision 7); it never derives a row or a text in TypeScript. Confirm sends `ConfirmChangeRow`; Measure and Release send the existing Resume. `MachineControls.tsx` is at 411 lines: the guide is its own module.
- Reused: `Button` (`size="bar"`), `GLYPH`/`SMALL`, `SECTION_HEADING`, `Tooltip`, `CONFIRM_GUARD_MS` (`lib/jobList.ts`), the failure line look of `JobBlock` (`data-line-failure`).

### 11.3 When it shows, heading and facts line

- **In the tree for the whole run** of a job that has a change still ahead (states Running, Paused, Hold of that job), so nothing appears mid-job: until the stream reaches the next change's `M5` it shows that change's rows from bnmk's `offline()` view, every row Waiting and no button, and the heading adds "at line 1,482" 12 px `--panel-muted-fg`; from `M5` on it shows `Status.change` live. After the last change is released it leaves with nothing ahead. It grows above the toolbar, so the toolbar never moves (`0118` W2). It shows **only the next change** (S7-C19).
- **Heading row**, 28 px: `h4` "Tool change 1 of 2" 12 px semibold `--toolbar-icon` (`SECTION_HEADING`), 6 px, "T1 → T2" 12 px `--panel-muted-fg`; for scenario C's reference run before the first cut (ADR 5r7c decision 6) "Reference tool" and "T1"; at the right end the Tool change view toggle (slice 9; in slice 7 only when the description has a route, 13.1).
- **Facts line**, 12 px `--panel-muted-fg`, not live: "Controller: " then only what the last status reported: the state word, "Z −2.000" (machine), "probe closed" while `Pn:P`, else "probe open", "door open" while `Door` or `Pn:D`, else "door closed". It never names the spindle or the motors (S7-C15).

### 11.4 Row look

One `<li>` per step; 28 px with one line, 44 px with a detail line; 4 px between rows; full width of the footer.

- **Left to right:** a 20 px lead cell (state glyph, 16 px); the label 14 px `--toolbar-icon` (wraps to two lines in a narrow panel, never ellipsis); flex; after a confirm the word **confirmed** 11 px `--panel-muted-fg`; the **chip** (D26). Under the label, 12 px `--panel-muted-fg`, the detail line (a report or a setting, never prose).
- **Chips**, 18 px high, 11 px, 6 px side padding, 4 px radius, ground transparent:

| Chip | Border | Text | Name and tooltip |
|---|---|---|---|
| **Automatic** | 1 px `--toolbar-icon` at 60 % | `--panel-muted-fg` | "Automatic" |
| **You** | 1 px `--toolbar-icon` | `--toolbar-icon`, semibold | "You confirm" |
| **Controller** (slice 9) | 1 px dashed `--toolbar-icon` at 60 % | `--panel-muted-fg` | "Controller does this" |

- **State glyphs** (lead cell):

| State | Glyph | Row ground |
|---|---|---|
| Waiting (not yet current) | `Circle` 12 px, 1.5 px `--panel-muted-fg` | none |
| Current, Automatic (the machine works on it) | `LoaderCircle` 16 px `--toolbar-icon`, `motion-safe:animate-spin` | `--value-fill`, 2 px inset left bar `--editor-accent` |
| Current, You (waiting for you) | 8 px disc `--editor-accent` | as above |
| Done (Automatic, from the report) / confirmed (You) | `Check` 16 px `--toolbar-icon` | none |
| Failed | `TriangleAlert` 16 px `--destructive`; label in `--destructive` | none (`--destructive-soft` stays the armed-delete ground) |

- **Words:** a confirmed You row says "confirmed", never "Done"; an Automatic row is done only on the report (S7-C12) and then shows the report in its detail line ("Controller: Z −2.000 machine"). Nothing in a row says "motors locked", "spindle off" or "drives held" (S7-C15).

### 11.5 Rows per scenario

The rows are ADR bnmk's `Row` set as the editor maps them from 5r7c's `ChangeSequence`, in this order; a step the description skips is not listed (S7-C19). Texts are exact (the editor's string table).

| # | Label | Kind (`Row`) | Detail line | A | B | C | D |
|---|---|---|---|---|---|---|---|
| | *change hold* | | | | | | |
| 1 | Stopped | Automatic (`Stopped`) | "Controller: Hold, queue empty" | yes | yes | yes | yes |
| 2 | Z at safe height | Automatic (`ZSafe`) | "Controller: Z −2.000 machine" | yes | yes | yes | yes |
| 3 | At change position | Automatic (`AtChangePosition`) | "Controller: X 150.000 Y 20.000 machine"; absent with "Where it stops" | if set | if set | if set | if set |
| 4 | Spindle is off | You (`SpindleOff`) | none | yes | yes | yes | yes |
| 5 | Motors are held | You (`MotorsHeld`) | "Your machine: $1 = 255, motors stay on" (D27) | yes | yes | yes | yes |
| 6 | Tool is in | You (`ToolIn`) | "T2 · 3 mm ball" | yes | yes | yes | yes |
| 7 | Probe clip is on the tool | You (`ClipOn`) | none | | yes | | yes |
| 8 | Plate is in place | You (D28, Proposal) | B: "Plate at X 20.000 Y 20.000 machine"; D: "On the stock, at its centre" | | yes | | yes |
| 9 | Z is set | You (`ZIsSet`) | none (the operator zeroes Z in the Jog tab) | yes | | | |
| 10 | Measure the tool | You (`Measure`), carries **Measure** | B: "Plate at X 20.000 Y 20.000"; C: "Sensor at X 288.000 Y 15.000"; D: "Above the stock's centre" | | yes | yes | yes |
| | *measure hold* | | | | | | |
| 11 | Probe touched | Automatic (`ProbeTouched`) | "Controller: Z −42.150 machine" | | yes | yes | yes |
| 12 | Work Z set | Automatic (`ZSet`) | "Controller: work Z offset −57.150" | | yes | | yes |
| 13 | Length stored | Automatic (`LengthStored`) | "T1 is the reference tool" (the reference run) or "Controller: TLO −1.250" | | | yes | |
| 14 | Probe clip is off | You (`ClipOff`) | none | | yes | | yes |
| 15 | Release | You (`Release`), carries **Release** | "Resumes with T2 · 3 mm ball" | yes | yes | yes | yes |

- **When You rows are offered** (S7-C13, bnmk decision 3): rows 4 to 10 stay Waiting until `Stopped` is done and, when the controller sends `A:`, the report shows no spindle; then they become current one at a time, top down. Until then the hold shows only its Automatic rows as Waiting or current.
- **A jog or Home during the wait** resets row 3 to Waiting (S7-C14) and changes no confirmed row. Row 3 is done again on the next report at the change position; the guide never moves the head back by itself.
- Rows 11 to 15 are listed from the start (Waiting) so the whole change is visible; they become live after the Measure press. Scenario A's change hold is its last hold: after row 9 comes row 15.

### 11.6 Buttons in rows, Release and Resume

Only the **current** row carries a button, 4 px under its label, left-aligned with it (`Button size="bar"`).

| Row | Button | Look and glyph | Name | Sends |
|---|---|---|---|---|
| You rows 4 to 9 and 14 | **Confirm** | primary, `Check` | "Confirm: Spindle is off" | `ConfirmChangeRow` (nothing to the controller; logged in `admin.log`, S7-C20) |
| 10 | **Measure** | primary, `ArrowDownToLine` | "Measure: to the sensor at safe Z, then probe" (plate: "to the plate …"; D: "above the stock …") | Resume of the change hold: the measuring lines (D29) |
| 11 failed | **Retry probe** | secondary, `RotateCcw` | "Retry probe" | bnmk Retry: `$X`, Z to the safe Z, the probe lines again (S7-C9) |
| 15 | **Release** | primary, `Play` | "Release: resume the job with T2 · 3 mm ball" | Resume of the last hold (S7-C16) |

- **Guard:** each button ignores presses for `CONFIRM_GUARD_MS` (400 ms) after it appears, so a double press never confirms two rows.
- **Greyed** (bar rule: `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and description): Measure and Retry probe with "Homing", "Jogging" and the connection causes; Retry probe is not greyed in Alarm, because it sends its own `$X` (bnmk decision 6). Confirm and Release are never greyed while current.
- **Resume in the toolbar** (`components/panel/MachineToolbar.tsx`) is the same command (D29): greyed "Confirm the tool change first" until row 10 or row 15 is current, then it does what that row's button does. If the connector still refuses with `ChangeNotConfirmed` (its rows and the app's view differ for a moment), the job block's failure line names the first open row: "Not resumed: Spindle is off is not confirmed."
- No un-confirm (Proposal): a wrong confirm is undone by Stop, which ends the change (S7-C17).

### 11.7 States of the guide

| State | Rows | Buttons | Failure block (under the failed or current row) |
|---|---|---|---|
| Machine on its way (rows 1 to 3) | current Automatic row spins | none | none |
| Waiting for you | the current You row has the disc and the `--value-fill` ground | Confirm | none |
| Measuring | rows 11 to 13 tick by the report | none; Stop in the toolbar | none |
| Probe is already closed (S7-C10, `Failure::ProbeClosed`; read here as checked at the Measure press, before the probe line, for the architect to confirm against bnmk decision 6) | row 10 current again, nothing moved | Measure (a new press; nothing moves by itself when `Pn:P` clears) | `TriangleAlert` 12 px + "Probe is already closed." 12 px `--destructive`; line 2 "Open the probe, then Measure again." 12 px `--toolbar-icon` |
| Probe did not touch (S7-C9) | row 11 failed, label "Probe did not touch"; confirmed rows stay (D34) | Retry probe; Jog (toolbar), Home (toolbar), Stop | line 1 "Probe did not touch." `--destructive`; line 2 the controller's words 12 px `--panel-muted-fg` ("ALARM:5, probe fail: no contact"); line 3 "Check the clip and the plate, then Retry probe or Stop." 12 px `--toolbar-icon` |
| Ready to release | row 15 current | Release; toolbar Resume enabled | none |
| Ended: Stop, connection lost, another alarm, door (S7-C17) | the guide leaves the tree with the change; every You row is cleared | | the job block's line says the state as built ("Stopped", "Alarm", "Door open"); a later start of this change begins at row 1 |
| Not connected, browser build | no guide (the footer shows its connection notice as built) | | |
| Older connector (`SubmitChangePlan` answered `UnknownType`, bnmk decision 2) | no guide: A, B and D run as plain holds as today (the job block's Paused line, Resume) | | scenario C is not started: the job block's failure line (the `notStartedLine` pattern) "Not started: Tool length sensor needs a newer connector." |
| Member (S7-C20) | rows as the owner's, read-only | none: the current You row shows "Waiting for an owner" 11 px `--panel-muted-fg` in the button's place; Release is absent; toolbar Resume greyed "An owner releases the tool change" | failures as above without the Retry button |

### 11.8 Live regions and focus

- **One pair of regions** for every tool-change announcement, at app level: new `components/ToolChangeAnnouncer.tsx` in `App.tsx` (sr-only `role="status"` and `role="alert"`), fed by the state machine. The guide, the Tool change pane and the trial have none of their own (D36). `ControlsBody`'s regions keep saying the job states as built, **except** that its polite region stays quiet while `Status.change` is present (one more case in its `quiet` condition), so "Paused at line 1,482: Tool change: …" is not said on top of "Tool change 1 of 2, T1 to T2".
- **Polite, once each:** the start ("Tool change 1 of 2, T1 to T2"); every time a You row becomes the current one ("Waiting for you: Spindle is off"); row 10 current ("Waiting for you: Measure the tool"); row 15 current ("Waiting for you: Release"). Automatic rows ticking are **not** announced, one by one or at all.
- **Alert, once:** "Probe did not touch. ALARM:5, probe fail: no contact", "Probe is already closed", and the ending ("Tool change ended: Stopped").
- **Focus never moves by itself** (the operator may be jogging or typing): a report, a row becoming current or the guide appearing leaves the focus where it is. Exception: a **key** press on Confirm moves the focus to the next row's button when that row is a You row; otherwise to the `<ol>` (`tabIndex -1`), never to the page. When the guide leaves with the focus inside, the focus goes to the toolbar's current button (`focusToolbar`).

### 11.9 Keyboard and names

- **Tab order:** the job block, the Tool change view toggle, the current row's button, the job list, the toolbar. Rows themselves are not Tab stops. Enter and Space press. No shortcut.
- `<section aria-labelledby>` the heading; `<ol aria-label="Tool change 1 of 2 steps">`; the current `<li>` has `aria-current="step"`; each row is read as label, chip name, state, detail: "Spindle is off, You confirm, waiting for you", "Z at safe height, Automatic, done, Controller: Z −2.000 machine", "Probe did not touch, Automatic, failed".

### 11.10 Set up steps of slice 7 (mill only)

After Test runs (section 8), for a mill profile; a laser profile gets none of them. Step behaviour as section 2.3 (one current step, done steps as summary buttons, answers stored on Next). The footer counts the steps present (2.2): with scenario A "Step 6 of 7", with B, C or D "Step 6 of 8".

**Step 6 "Tool change".**

- Only while the controller was not read this session: a first line "Not read yet." 12 px `--panel-muted-fg` and **Read** (the Settings Read, secondary, `Download`), so positions are checked against the read travel; without a read they are checked against the profile's work area and Z travel.
- "How do you change tools?" a radiogroup of five rows, one column: SetupTab's `Cards` gains a one-column list layout (36 px rows: glyph 16 px, label 14 px, note 11 px `--panel-muted-fg` on the same line; chosen: `--value-fill` ground, 2 px inset left bar `--editor-accent`, `aria-checked`), not a new component:

| Label | Note | Glyph |
|---|---|---|
| Manual | no measuring | `Hand` |
| Touch plate | at a position | `CircleDot` |
| Tool length sensor | fixed on the bed | `Target` |
| Plate on the workpiece | top of the stock | `ArrowDownToLine` |
| Tool changer | ATC (slice 9; absent before) | `Cylinder` |

- For Touch plate, Tool length sensor and Plate on the workpiece, under the list: **Probe feed** `EntryField` 152 px (label inside, unit "mm/min") and 4 px later **Max distance** `EntryField` 152 px (unit "mm"); refused outside 1 to 1,000 mm/min and 1 mm to the Z travel.
- **I don't know** (safe guesses only): no scenario picked: **Manual** (the operator zeroes by hand, today's behaviour); probe feed empty: **50 mm/min** (Proposal; slow is the safe side); max distance empty: the S7-C8 bound of ADR 5r7c decision 5, safe Z minus (Z minimum plus the plate thickness) (the writer's own bound, so the guess never reaches further than the writer would). They reach the profile only when the description is stored (below).
- Summary: "Manual", "Tool length sensor · 50 mm/min, at most 30 mm".

**Step 7 "Change position"** (every scenario).

- **Safe Z**: `EntryField` 152 px, label "Safe Z" inside, unit "mm", 3 decimals, then the 11 px word "machine" (D25); empty until typed or set (the description's `safe_z`, ADR 5r7c; it is not the work-Z Change height of the Machines tab). 4 px later **Set from here** (secondary bar button, `LocateFixed` + "Set from here", named "Set the safe Z from here": the reported machine Z).
- "Where does the head go for a change?" `ToggleGroup` **Where it stops** \| **At a position** (default Where it stops: no XY move). At a position adds **X** and **Y** `EntryField`s 112 px (unit "mm"), the word "machine", and **Set from here** "Set the change position from here".
- The **jog pad** under the fields: the `JogPad` of section 6 (`components/machinePane/JogPad.tsx`, one component, the pane's `useMachineControls` model), with its step block and readout, without Points and Devices. The footer carries **Stop** (8.8 rule) while this step is current; mouse presses keep the focus (0.6).
- **No I don't know** (a guessed safe Z or position is not safe). **Next** is greyed "Not everything answered" until Safe Z has a value. **Skip** (secondary): see "When the description is stored" below. Summary after Skip "As today".
- Refusals in the field (`EntryField`'s refusal, S7-C4 words): "Safe Z is above the machine's Z travel.", "X 420.000 is outside the travel (0 to 300 mm)."; Set from here for the safe Z is refused under S8-C12 (slice 8, section 12.4).
- Summary: "Safe Z −2.000 · where it stops", "Safe Z −2.000 · X 150.000 Y 20.000".

**Step 8 "Plate position" (B), "Sensor position" (C) or "Plate on the workpiece" (D).**

- B: "Where is the plate?" **Plate X**, **Y** `EntryField`s 112 px + **Set from here** ("Set the plate position from here"); **Plate thickness** `EntryField` 112 px (unit "mm").
- C: "Where is the sensor?" **Sensor X**, **Y** + **Set from here** ("Set the sensor position from here"); **Top** `EntryField` 112 px + **Set from here** ("Set the sensor's top from here", the tool tip resting on the sensor; 5r7c `Sensor.top`). Each group ends with "machine".
- D: **Plate thickness**; "Where does the tool touch the plate?" `ToggleGroup` **Stock centre** \| **At a position** (default Stock centre, 5r7c `OnStock { at: None }`); At a position adds **X**, **Y** `EntryField`s 112 px in work coordinates (the word "work" after them), checked inside the stock at write time (D31).
- The jog pad and Stop as step 7 for B and C (D has no machine position to take).
- **Skip** (secondary) instead of I don't know: a guessed position or thickness is never safe. **Next** is greyed "Not everything answered" until every field has a value.
- **Set from here** shows the numbers it stored in the fields (S8-C11); greyed (bar rule) with the 7.10 causes: the connection causes, "Not available in the browser", "A job is running", "The machine is in Alarm", "The machine is on hold", "Homing", "Jogging", "Home first" (`$22=1` and not homed). It takes the position only while Idle (qhxy decision 6). Owner only by construction (Set up).
- Summary: "X 288.000 Y 15.000 · top −45.000", "X 20.000 Y 20.000 · plate 15.000 mm", "Plate 15.000 mm · at the stock's centre".

**When the description is stored.** The answers of steps 6 to 8 are kept in the assistant as they are given (2.3), but the profile's description (`change_setup`, ADR 5r7c decision 1, whose parts are all required) is written **once**, at Next of the last tool-change step of the scenario: step 7 for A, step 8 for B, C and D. **Skip** on any of these steps writes no description, and an existing one is left as it was; with none, tool changes stay exactly as today (the Machines tab's Change height and `M0`, 5r7c decision 2). The skipped step's summary reads "As today". So a half description never exists.

**Keyboard and names (all three steps):** as 2.5; Tab order inside step 7: Safe Z, its Set from here, the Where strip (one stop), X, Y, their Set from here, the pad (its built order), Next; the scenario list is one radiogroup stop named "How do you change tools?"; rows named label and note ("Tool length sensor, fixed on the bed").

### 11.11 Canvas markers

While a Set up step of 11.10 or 12 is current, or the guide shows, on the active page when its profile is the pane's: the change position as the user-origin cross of `0118` W46 with "Change position · safe Z −2.000" 11 px (spike `05`); the plate or sensor as a 12 px ring with a centre dot and "Plate" / "Sensor" 11 px; D's touch point as a 6 px dot on the stock with "Plate". Screen-constant, 1 px `--toolbar-icon` over `--selection-casing`, never exported (the 7.13 rules). The marker of the guide's current row's target turns `--editor-accent`.

### 11.12 Play bar and 3D preview tool line (S7-C18)

While Play stands at a change, the tool line (`lib/playSecondLine.ts`, read by `components/PlayBar.tsx` and `components/cnc3d/PanelFooter.tsx`) reads "Tool change 1 of 2 · T1 → T2: " and the step labels of 11.5 joined by " · " in the same order and words (from the same core table); it is cut with an ellipsis, whole in the tooltip and in the line's existing polite region (D32). Outside a change the line is as built.

### 11.13 Machines tab, other dialects, Output checks

- **GRBL family profiles** (the pane exists): the Machines body's Probe switch and its fields (`0161` 21.4, `MachineBody.tsx` `SWITCH_GLYPHS.probe`) are replaced, **while the profile has a description**, by one plain line "Tool change: Touch plate" (the scenario's label; Proposal), because the description is set up in one place; without a description they stay as built (the old `probe` key keeps its meaning, 5r7c decision 2). **Change height** stays a Machines field in every case (work Z: jobs without a description, Points' Go to).
- **Other CNC dialects** (export only, no pane): the Probe fields stay as built, and one plain 12 px `--panel-muted-fg` line under them reads "Tool change scenarios: Manual only, no live link" (S7-C21, Proposal).
- **Output checks** (the Output group's warn lines, `components/panel/OutputChecks.tsx`), each with `TriangleAlert` and no job file written (S7-C4): "Plate on the workpiece needs a stock on this page." (D31, 5r7c `SetupError::NoStock`), "The touch point lies outside the stock.".
- **Export report** of a scenario C job (5r7c decision 7), a state row of the export's report: "Scenario C: tool length is applied only through the Curvyo connector".

## 12. Slice 8: Machine database and the assistant's further steps

Owner only (a member has no Set up tab, S8-C16). Nothing in these steps moves the machine without a press on a named button (S8-C13), and nothing is written to the controller without Write.

### 12.1 Step list after slice 8

| # | Mill (scenario C) | Laser |
|---|---|---|
| 1 | What it looks like (with the database, 12.2) | What it looks like (with the database) |
| 2 | Drives and frame | Drives and frame |
| 3 | Limit switches | Limit switches |
| 4 | Safe values (entry values, 12.3) | Safe values |
| 5 | Test runs | Test runs |
| 6 | Tool change | Save as machine (12.6) |
| 7 | Change position | |
| 8 | Sensor position (with the route, 12.4) | |
| 9 | Trial run (12.5) | |
| 10 | Save as machine | |

Scenario A has no step 8; B has "Plate position" with a route, D "Plate on the workpiece" without one. Calibrate (slice 11) joins after Test runs when it lands; the footer always counts the steps present.

### 12.2 Step 1: the database

```
SetupStep "What it looks like"     components/machinePane/SetupTab.tsx
├─ SearchField                     components/ui/search-field.tsx, "Search machines", full width
├─ entry list                      role="radiogroup" aria-label="Machines in the database", max 216 px, own scroll
│  └─ entry row × n                name · controller · area · source
├─ picked block                    "Sets: …" · source line (only after a pick)
├─ "Or by its build"               12 px semibold, then the slice 1b questions (2.2)
├─ Similar line                    "Similar to: Generic 3018" · source · X
└─ actions                         Next · I don't know
```

New: `lib/machineDatabaseView.ts` (decodes the entries the core embeds, S8-C2). The list, picked block and Similar line are part of `SetupTab.tsx`'s step 1 body; split it into `components/machinePane/DatabasePick.tsx` (Proposal) because `SetupTab.tsx` is at 436 lines.

- **List:** the entries of the profile's kind (laser or mill) whose controller is in the GRBL family (the pane exists only for those, 0.1; entries for other controllers are not listed, Proposal), sorted by name, filtered as one types by name, vendor and controller (case and accent blind). Empty search shows all of the kind. No match: "No machine matches “volks”." 12 px `--panel-muted-fg` in the list's place.
- **Entry row**, 52 px: line 1 the name 14 px `--toolbar-icon`, the controller 11 px `--panel-muted-fg` right-aligned ("grblHAL"); line 2 12 px `--panel-muted-fg` "792 × 845 mm · Z 100 mm"; line 3 11 px `--panel-muted-fg` "Source: Sienci LongMill MK2 Assembly Manual, section 4" (the entry's first source; "and 2 more" when it has more), ellipsis, whole in the tooltip. Chosen: `--value-fill` ground, `Check` 16 px at the right, `aria-checked`. Named "Sienci LongMill MK2 30 × 30, grblHAL, 792 by 845 mm, source Sienci LongMill MK2 Assembly Manual".
- **Picked block** (after a pick), 12 px `--panel-muted-fg`: "Sets: output grblHAL · work area 792 × 845 mm · Z travel 100 mm · spindle 10,000 to 30,000 rpm · tool change: Manual" (what Next will store in the profile, the Output dialect included when the entry's controller differs from the profile's; content, not a hint), then every source of the entry, one line each: title, section, and the URL as plain selectable text, never a link (nothing is opened or fetched; Proposal).
- **A pick** fills the build questions from the entry (cards checked), steps 2 and 3 and the tool-change steps with the entry's values (all still changeable), and its vendor settings become changed rows (12.3). It sends nothing (S8-C7, D30). Changing a build card after a pick turns the pick into "Similar to" (Proposal).
- **Similar line** (no pick, S8-C8), under the build questions, 28 px: "Similar to: Generic 3018" 14 px `--toolbar-icon`, its source 11 px `--panel-muted-fg` under it, and a 24 px plain `X` button "Use no similar machine" (the classes of slice 1b apply). Picking a list entry replaces it; it is recomputed when a build answer changes. No similar entry: no line.
- **I don't know** keeps answers already given, picks no entry and no Similar machine (Proposal: the class guess is the conservative one).
- **Empty database** (a build without entries): search, list and Similar line are absent; the step is slice 1b's.
- Summary: "Sienci LongMill MK2 30 × 30", "Moving gantry · light desktop · similar to Generic 3018".
- **Tab order:** search field, the list (one radiogroup stop; Up and Down move and choose, Home and End; typing in the search field never moves the choice), the Similar line's X, the build questions, Next, I don't know.

### 12.3 Step 4: entry values

Safe values (2.4) as built; a row whose proposal comes from the entry shows **"from manual"** 11 px `--panel-muted-fg` after `$n` (the `RowNote` slot of `SettingRows.tsx`), with the full source (title, section, URL) as its tooltip and description. Caps of rule S2 apply as before; a capped entry value reads as any capped proposal.

### 12.4 Step 8: the route and the fixture check (B and C)

Under the position fields of step 8 (11.10), before the jog pad. The fixture check and the safe Z refusal (S8-C12) need a page: they use the **active page when its profile is the pane's**, its stock and fixtures, and the work offset the controller reported (qyhc decision 4). With no such page, one 12 px `--panel-muted-fg` line says "Legs not checked: the active page uses another machine." and Set from here for the safe Z takes the value unchecked.

- **"Route at safe Z"** 12 px semibold, then one 28 px row per waypoint (`role="list"`): the number 11 px `--panel-muted-fg`, "X 150.000 Y 292.000" 12 px `--toolbar-icon` tabular, flex, a 24 px `Trash2` "Delete waypoint 2" with the **inline delete confirm** (`useDeleteArm`: the first press arms, the row turns `--destructive-soft`, the trash a filled `--destructive` square; the second removes; 400 ms guard, 4 s, Escape and focus leaving disarm). After removal the focus goes to the next row, else the previous one, else Add waypoint here.
- **Add waypoint here** (secondary bar button, `Plus`): appends the head's reported machine X Y; greyed with the Set from here causes (11.10) and "100 waypoints at most" (Proposal). No reorder (Proposal): delete and add again.
- **Leg check** (S8-C10, ADR qyhc decision 4), one line per flagged leg under the list: `TriangleAlert` 12 px `--destructive` + "Leg 2 passes Clamp 3 below the safe Z." or, for a fixture whose height is not known (every fixture until slice 15), "Leg 2 passes Clamp 3; its height is not known." 12 px `--destructive`, then **Add a waypoint** (secondary bar button) that inserts the head's reported position between that leg's ends. Never a refusal: Next stays enabled. With no work offset known the legs are not checked, and one 12 px `--panel-muted-fg` line says "Legs not checked: no work offset known."
- **Safe Z from here refused** (S8-C12) in the field's refusal look: "Z −38.000 is lower than the stock (its top plus 5 mm is −33.000)." (the first conflict, by name).
- **Canvas:** the route as a 1 px dashed `--editor-accent` line (4 on 4) from the change position through the numbered waypoints (16 px white discs, 1 px `--editor-accent`, 11 px numbers) to the sensor (spike `07f`); a flagged leg 1.5 px dashed `--destructive` (2 on 2) with a `TriangleAlert` 12 px in a 16 px white disc at the crossing, so colour is never the only mark.

### 12.5 Step 9: Trial run (S8-C13, S8-C14)

```
SetupStep "Trial run"              components/machinePane/TrialRunStep.tsx (new)
├─ speed line                      "At 1,250 mm/min, a quarter of the rapid"
├─ checklist                       the 8.5 look
├─ <ol> ToolChangeRows             one row per leg (11.4 look)
├─ failure block                   11.7 look
└─ actions                         Skip
SetupTab footer                    "Step 9 of 10" · Stop
```

- **Speed line**, 12 px `--panel-muted-fg`: the lower of the profile's rapid and 25 % of it (Proposal of S8-C13).
- **Checklist** (8.5 look, statements the maker confirms): "The spindle is off."; B and D: "The probe clip is on the tool and the plate is in place."; "Nothing on the bed stands above the safe Z."; "My hand is on the emergency stop.". The boxes clear when the trial ends.
- **Legs** (one row each, Automatic chip, detail the target): "Up to safe Z −2.000", "To the change position", "To waypoint 1", "To waypoint 2", "To the sensor", "Probe down, at most 30 mm" (qhxy's `ProbeZ`), "Back up to safe Z". The current leg's row carries **Run leg 3** (primary, `Play`, named "Run leg 3: to waypoint 1"); a press runs that one leg and stops at its end; each leg first raises Z to the safe Z. Greyed with the 8.9 causes and "Not everything confirmed".
- **Probe did not touch** (S8-C14): the probe row fails as 11.7 (controller's words, "Check the clip and the plate, then Start again or Skip."); the trial ends and never continues; the button becomes **Start again** (secondary, `RotateCcw`, runs leg 1).
- **Stop** in the footer (8.8 rule) while the step is current; Stop or a Hold, Alarm or the pane losing the focus ends the trial; it starts again at leg 1.
- **Skip** (no I don't know). Summary: "Tried · probe touched at Z −42.150", "Not tried".
- Announcements through 11.8 ("Leg 3 done" is not said; a failure is).

### 12.6 Save as machine (S8-C15)

- **Name**: `EntryField` as text, 228 px, label "Name" inside, prefilled with the profile's name; commits on blur as the Machines tab's rename (one step "Rename machine").
- **Save as machine** (primary, `Save`): marks the assistant finished; the profile is the machine-list entry (every answer is already stored, 2.3); nothing is written to the controller. Summary "Saved as Volksfräse 1000".
- **Share as a file…** (secondary, `Share`): the system save dialog, default "<name>.toml", the database's entry shape with `source` "own measurements". No notice after saving; a failure shows the Settings failure line "Volksfräse 1000.toml could not be written."
- No I don't know, no Skip (it is the last step).

### 12.7 Member

No Set up tab (D6), so no pick, steps, Set from here or Save (S8-C16). A member's Settings tab shows entry-proposed changed rows only if an owner left them (they are the profile's), read-only as 1.7.

## 13. Slice 9: ATC and the Tool change pane

grblHAL first (Frage vpxk A). Path (1) "written moves" and path (2) "controller macro". The pane is the answer to Frage 5ap8 (A: its own pane kind).

### 13.1 Opening the pane

- **Pane kind** `"tool-change"` in `lib/sidePaneStore.ts` (`PaneKind`; ADR qyhc decision 5's `toolChange { profileId }`), claimed and released as `cncPanelStore` does: it is the one side pane, so **opening it closes the Machine pane** (which disarms every device, 9.8) or the 3D preview. New store `lib/toolChangePaneStore.ts` (open, view state); mounted in `App.tsx` beside `CncPreviewPane`, `minimums = { pane: 360, drawing: 360 }`, default split 488 px, divider "Tool change view width", Full view and Close as the 3D preview.
- **It never opens by itself.** Two toggles open it, both new `components/toolChange/ToolChangeToggle.tsx` (a copy of `components/cnc3d/PreviewToggle.tsx`: 28 x 28, glyph `Route` 16 px, tooltip and name "Tool change view", `aria-pressed`, `aria-controls` the pane's id, the pressed look):
  - in the Operations tab, 4 px left of the 3D preview toggle, while the page is a CNC page whose profile's description has a changer or a route and the job has at least one change;
  - at the right end of the guide's heading row (11.3), while the change has a changer or a route.
- A mouse press returns the focus as the toggles do; a key press moves it to the pane's step list.

### 13.2 Component tree

```
ToolChangePane                     components/toolChange/ToolChangePane.tsx (new, ADR qyhc), <section role="region" aria-label="Tool change view">
├─ header                          "Tool change" · subject · Full view · Close (CncPreviewPane's header)
├─ check lines                     one per flagged leg · Raise safe Z
├─ body                            plan and steps, side by side from 640 px
│  ├─ ToolChangePlan               components/toolChange/ToolChangePlan.tsx (new), SVG top view of ToolChangeView
│  │  └─ legend
│  └─ ToolChangeRows               components/panel/ToolChangeRows.tsx (11.2), <ol aria-label="Tool change steps">
└─ footer                          "Leg 6 of 8 · To the sensor" · source word · Stop
```

### 13.3 Header and check lines

- **Header** 44 px as `CncPreviewPane`: "Tool change" 14 px semibold `--toolbar-icon`, 8 px, the subject 12 px `--panel-muted-fg` with ellipsis: during a job "T1 → T2 · grblHAL ATC · 8 legs", without a job "Generic GRBL router copy · ATC · 8 legs" (manual with a route: "· Tool length sensor · 4 legs"); Full view / Split view; Close "Close tool change view".
- **Check lines** (S9-C4, ADR qyhc decision 4), under the header, 8 px padding, one per flagged leg, 12 px `--destructive` with `TriangleAlert` 12 px, not live: "Leg 8 passes Fixture 5 less than 5 mm above its top." (known top), then (owner only) **Raise safe Z** (secondary bar button, `ArrowUpToLine`, named "Raise safe Z of this change to −10.000"), which raises the safe Z of that change in the written job to the top plus 5 mm; nothing changes until the press. An unknown top (every fixture until slice 15): "Leg 8 passes Fixture 5; its height is not known." and no Raise safe Z. With no work offset known: one 12 px `--panel-muted-fg` line "Legs not checked: no work offset known." The job is written either way (permit over refuse).

### 13.4 Plan (top view)

`<svg role="img">` named "Top view, work area 300 by 330 millimetres, 6 pockets, sensor at X 288 Y 15, 8 legs"; it is not focusable and holds no control. Aspect of the work area, fit to its column with 12 px padding; origin by the profile's corner.

| Element | Look |
|---|---|
| Work area | white ground, 1 px `--toolbar-icon`, "Top view · work area 300 × 330 mm" 11 px `--panel-muted-fg` above |
| Stock | the `5mrn` board look of the canvas, "Stock" 11 px |
| Fixtures and keep-outs | the `0102` fixture look; keep-out 1 px dashed `--panel-muted-fg` (3 on 2) round it, "Clamp 1 · 20" (name · height in mm) 11 px |
| Pockets | 20 px circles, 1 px `--toolbar-icon`, the number 11 px; the two pockets of this change ringed 2 px `--editor-accent`; occupancy is never drawn (no report) |
| Sensor | 16 px ring with a centre dot, "Sensor X 288 Y 15" 11 px |
| Legs Curvyo writes | 1.5 px solid `--editor-accent`, arrowhead at the leg's end |
| Legs the controller runs (path 2) | 1.5 px dashed `--toolbar-icon` (4 on 3), arrowhead |
| Leg numbers | 16 px white disc, 1 px border in the leg's colour, 11 px number; current leg: `--editor-accent` fill, white number; done legs at 50 % |
| Flagged leg | 1.5 px dashed `--destructive` (2 on 2) and a `TriangleAlert` 12 px in a 16 px white disc at the crossing |
| Head | the `0029` section 5 head ring at the reported position (live) or the played position (Play) |
| Labels | 11 px with a 2 px `--selection-casing` halo |
| Legend (under the plan) | three 11 px items: solid line "Curvyo writes", dashed line "Controller does this (as configured)", dashed box "Keep-out, height in mm" (names of marks, from spike `06`) |

Hovering or focusing a row in the step list draws its leg 2.5 px and its disc filled (Proposal). No zoom, no pan.

### 13.5 Step list

The rows of 11.4 (same component, same core table, same words in the guide and the pane, S7-C18). Path (1), written moves (S9-C2, ADR qyhc decision 2), with its three holds:

| Label | Kind | Detail line |
|---|---|---|
| Stopped | Automatic | "Controller: Hold, queue empty" |
| Z at safe height | Automatic | "Controller: Z −2.000 machine" |
| T1 to pocket 1 | Automatic, leg disc | "Controller: X 20.000 Y 310.000 machine" |
| Tool is out of the holder | You (always: no tool detection, qyhc decision 2), carries **Confirm and continue** | "Setting: ATC: no tool detection" |
| Pick T2 from pocket 2 | Automatic, leg disc | report |
| Tool is in the holder | You, carries **Confirm and continue** | "Setting: ATC: no tool detection" |
| To waypoint 1 … / To the sensor | Automatic, leg disc each | report |
| Probe touched | Automatic | report |
| Length stored | Automatic | "Controller: TLO −1.250" |
| Release | You, carries **Release** | "Back along the route, then T2 · 3 mm ball" |

- **Confirm and continue** (primary, `Play`, named "Confirm: Tool is out of the holder, and continue"): the last You row of an intermediate changer hold confirms the row and resumes that hold in one press (ConfirmChangeRow, then Resume; Proposal), so a hold never needs a second, unnamed button. The 400 ms guard applies.
- The route back and the spin-up run after Release; they are not rows (nothing waits on them).

Path (2), controller macro (S9-C16): the configured sequence "T1 back to pocket 1", "Pick T2 from pocket 2", "To the sensor", "Probe touched", "Length stored", each with the **Controller** chip and the glyph `CircleDashed` 16 px `--panel-muted-fg`, never Done by Curvyo; the facts line (11.3) carries the reported state, tool number, position and offset ("Controller: Run · T2 · X 288.000 Y 160.000 · TLO −1.250"). With SIM-T4 (#55) the marks follow the reported moves (S9-C9) and a row may then turn done.

- A leg row has its 16 px leg disc (13.4) between the state glyph and the label, so list and plan match.
- In the pane the **Confirm**, **Retry** and **Release** buttons are the guide's (one command each, 11.6); while a "You" row waits, no other row moves the machine (S9-C18).

### 13.6 Failures (S9-C20)

Each failure code has one string; the failed row takes the 11.7 failed look and the failure block under it: line 1 the string (`--destructive`), line 2 the controller's words (`--panel-muted-fg`), line 3 the button where the table offers one. The job does not resume in any of them.

| Failure | Line 1 (exact) | Retry | Ways forward |
|---|---|---|---|
| Sensor not triggered (S9-C6, S9-C12) | "Sensor not triggered at X 288.000 Y 15.000. Jog to check the sensor, then Retry or Stop." (path 2 drops the position when not reported) | **Retry** (secondary, `RotateCcw`) | Jog, Retry, Stop |
| Pocket empty (S9-C10) | "Pocket T2 is empty. Put the tool in the pocket, then Retry or Stop" | **Retry** | Retry, Stop; no motion is sent by Curvyo |
| Tool not released (S9-C11) | "The old tool did not leave the spindle. Do not resume. Check the drawbar, then Stop" | none | Stop |
| Probe did not touch (manual, 11.7) | "Probe did not touch." | **Retry probe** | Jog, Home, Retry probe, Stop |
| Any other changer failure (qyhc `ChangerStopped`) | "The tool changer stopped. Check the changer, then Stop." | none | Stop |
| Stopped, connection lost, alarm, door, e-stop (S9-C19) | "Stopped at leg 6 · To the sensor, X 288.000 Y 160.000 Z −2.000." ("Connection lost at …", "Alarm at …: <words>", "Door open at …") | none | the rows' You confirmations are cleared; nothing resumes |

The tool number and offset the pane shows are always the reported ones after a failure (S9-C13), never an assumed value.

### 13.7 Footer and Stop

32 px, `border-t` `--toolbar-icon` at 25 %, 12 px side padding. Left, 12 px `--toolbar-icon`, not live: "Leg 6 of 8 · To the sensor" (or the current row's label, or "8 legs" with nothing in play); after it, 12 px `--panel-muted-fg`, the source: "Live from the controller", "Toolpath Play" (S9-C17, the Play bar drives the pane, D35) or "Configured". Right: **Stop**, the 6.5 button (the Operations Stop, `model.command("stop")`), enabled while the Operations Stop is, greyed "Nothing to stop" otherwise; shown to the roles the Operations toolbar shows it to.

### 13.8 States of the pane

| State | Plan | Steps | Footer |
|---|---|---|---|
| No job, not connected, browser build | the configured route, no head | every row Waiting | "8 legs · Configured" |
| Toolpath Play at a change (no controller) | the played head moves along the route | the played row current | "Leg 3 of 8 · … · Toolpath Play" |
| Job running, before the change | the configured route, head live | Waiting | "Live from the controller" |
| In the change, Automatic | current leg filled, head live | as 11.7 | "Leg 6 of 8 · To the sensor · Live from the controller" |
| Waiting for you | | current You row with Confirm | |
| Failed | the head where it stopped | failure block (13.6) | the failure's short form "Stopped at leg 6" |
| Member (S9-C18) | as the owner's | read-only: "Waiting for an owner", no Confirm, Retry, Release or Raise safe Z | as the owner's |

### 13.9 Set up steps for a changer (owner, mill)

Picking **Tool changer** in step 6 shows Probe feed and Max distance as the probing scenarios do (11.10), and replaces steps 7 and 8 by:

- **Step 7 "Tool changer":** "Who runs the change?" `ToggleGroup` **Curvyo writes the moves** \| **The controller's macro** (the macro greyed "Needs grblHAL" on another dialect); **Safe Z** with Set from here (as 11.10); for written moves the drawbar (qyhc decision 1): "Drawbar opens with" `ToggleGroup` **M7** \| **M8** (it closes with `M9`, the only outputs GRBL has) and **Dwell** `EntryField` 112 px, unit "s". No I don't know (nothing here is safely guessed); **Skip** stores no changer. Summary "Curvyo writes the moves · drawbar M8, 1.5 s".
- **Step 8 "Magazine":** one 28 px row per pocket (`role="list"`): "Pocket 1" 14 px; a **Tool** `EntryField` 64 px ("T", whole numbers, named "Tool in pocket 1"); "X 20.000 Y 310.000 · pick Z −60.000" 12 px `--panel-muted-fg` tabular; a 24 px `LocateFixed` "Set pocket 1 from here" (X Y and the pick Z from the reported position; pockets are approached vertically, qyhc); a 24 px trash with the inline delete confirm (12.4 rules). **Add pocket here** (secondary, `Plus`, the head's reported position, the next tool number). The jog pad and Stop as 11.10. Refusal lines (S9-C1), 12 px `--destructive` with `TriangleAlert`, Next greyed "Fix the pockets first": "Pocket 3 is within 1 mm of pocket 2.", "Pocket 4 is outside the travel.". **Skip** only. Summary "6 pockets".
- **Step 9 "Sensor position"** with the route (11.10, 12.4); **step 10 "Trial run"** (12.5) with the path (1) legs of 13.5; for the controller's macro the trial step is not in the list until SIM-T4 (#55) lands (S9-C21, Proposal); **step 11 "Save as machine"**.

### 13.10 Keyboard, focus and names

- **Tab order in the pane:** divider, Full view, Close, each check line's Raise safe Z, the step list's current button, Stop. The plan is not a Tab stop; the step list is the plan's text equivalent.
- Escape closes the pane (the font preview's rule) when the focus is not in a field; it never sends Stop.
- Names: region "Tool change view"; list "Tool change steps"; rows as 11.9 with the leg number ("Leg 6, To the sensor, Automatic, current"). Announcements only through 11.8.
- Closing with the focus inside: the focus goes to the toggle that opened it when it is in the tree, else to the canvas.

---

# Appendix: later slices (not final)

Kept from round 2 (spike `08`) so the decision is not lost; it gets final notes like sections 1 to 13 before slice 11 is Ready. Where this appendix and sections 0 to 13 disagree, sections 0 to 13 win. The former A3 to A7 (jog, points, test runs, tool-change guide, ATC sequence and the assistant's later steps) are final in sections 6 to 13 and were removed here.

## A8. Calibrate axes (`08-calibrate-axis`): on the Set up tab

- **Decision (Proposal):** a step of Set up after Test runs, not a Settings group.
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
