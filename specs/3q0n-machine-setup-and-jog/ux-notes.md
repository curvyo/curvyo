# UX notes: Machine setup and jog (`3q0n`)

Status: **Final for slices 1, 1b, 2 and 3** (built; ux-engineer, 2026-12-13) **and for slices 4, 4c, 4b, 5 and 6** (sections 6 to 10; ux-engineer, 2026-12-14, from the accepted spikes `03a` to `04b` and `07d` and the binding criteria S4-C, S4c-C, S4b-C, S5-C, S6-C) **and for slices 7 and 9** (sections 11 and 13; slice 8, section 12, moved to `1n95` on 2026-12-14; ux-engineer, 2026-12-14, from the accepted spikes `05`, `06`, `07a`, `07e`, `07f`, the binding criteria S7-C, S8-C, S9-C and the lead's decisions of 2026-12-14) **and for slices 14, 11, 12, 15, 16, 10a, 10b and 10c** (sections 14 to 19; ux-engineer, 2026-12-14, from the accepted spike `08` and the binding criteria S14-C, S11-C, S12-C, S15-C, S16-C, S10a-C, S10b-C, S10c-C). Slice 13 (camera) is blocked and has no notes. There is no appendix any more. Everything marked **(Proposal)** is vetoable at the demo.

The spikes in `spikes/` are throwaway static mock screens (HTML plus a 1440 x 900 PNG each), not product code. These notes replace them for every slice: an implementer builds from this file, not from the spikes.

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
| D24 | Where the scenario is set up | **Slice 7 ships the Set up steps Tool change, Change position and Plate or Sensor position** (typed values and Set from here, section 11.10), because a slice is tried end to end and the guide needs a description. Slice 8 (moved to `1n95`) adds the database, the route with its fixture check, the trial and Save as machine (section 12). | S8-C9 lists all of these in slice 8 |
| D25 | Safe Z and Change height | Two values (ADR 5r7c decision 1): the description's **Safe Z** (machine Z, set in Set up, written as `G53 G0 Z`) and the profile's existing **Change height** (work Z, Machines tab; jobs without a description and Points' Go to, S4c-C7). The spec's strings stay ("Z at safe height", "Safe Z is above the machine's Z travel.", "Raise safe Z"). To keep Safe Z apart from the Machines tab's **Safe height** (work Z between cuts), every machine-coordinate field group in Set up ends with the 11 px `--panel-muted-fg` word "machine" (spike `07f`'s readout), and the Set up field is never called "height" (Proposal). | S7-C4, S7-C11 (agree) |
| D26 | The kind chips | Visible **You**, **Automatic**, **Controller** (the accepted spikes and the lead); the accessible names are **"You confirm"**, "Automatic", **"Controller does this"**, so a screen reader hears the spec's words and the chip fits a 272 px panel. The tooltip says the same words. | S7-C15 "labelled You confirm", S9-C16 "labelled Controller does this" |
| D27 | The motors row | Label **"Motors are held"**; the setting is the row's detail line: "Your machine: $1 = 255, motors stay on", "Your machine: $1 = 25 ms, motors turn off after a move", "Your machine: $1 not read" (Proposal). | S7-C11 puts "(your machine: `$1` = 255)" in the label |
| D28 | Rows beyond S7-C11's list | The rows are ADR bnmk's closed `Row` set, which adds three to S7-C11: **"Measure the tool"** (You, `Measure`), **"Work Z set"** (Automatic, `ZSet`, B and D) and **"Probe clip is off"** (You, `ClipOff`, B and D, so the spindle never starts with the clip on). One more is a **Proposal that needs a `Row` variant in bnmk**: **"Plate is in place"** (You, B and D), because nothing else asks for the plate before the probe moves down onto it. | S7-C11 |
| D29 | Measure and Release | **Measure** is the Resume of the change hold and **Release** the Resume of the last hold (ADR bnmk decision 2): both are presses in the guide. The toolbar's **Resume** is the same command: greyed "Confirm the tool change first" until a Measure or Release row is current, then it does what that row's button does. There are never two release paths. | S7-C2, S7-C11 |
| D30 | Where the database is picked | Moved to 1n95. | |
| D31 | Scenario D without a stock | The description is the machine's, the stock is the page's: Set up always offers D, and a page without a stock gets the Output check "Plate on the workpiece needs a stock on this page." and no job file (section 11.13). The touch point is the stock's centre or a typed work position (ADR 5r7c `OnStock`). | S7-C7 "the scenario is not offered and the row says why" |
| D32 | Play bar | The Play bar's one tool line lists the change's step names (section 11.12); the full list with marks is the guide and the Tool change pane. | S7-C18 "shows the same steps" |
| D33 | Spike `07e`'s "The new tool is measured: After each change \| First tool too" | Not built: the description of S7-C1 has no such field. | spike `07e` |
| D34 | Probe failure and the rows | A probe that does not touch (S7-C9) keeps the confirmed rows and offers Retry probe; every other end (Stop, lost connection, another alarm, door) clears them (S7-C17). | S7-C9 and S7-C17 overlap on `ALARM:4` / `ALARM:5` |
| D35 | Tool change pane's Play | No own Play: the Toolpath view's Play bar drives the pane (S9-C17). The spike's play glyph in the pane footer is not built. | spike `06` |
| D36 | Announcements | One pair of live regions for the tool change at app level (section 11.8), so the guide and the pane never announce the same step twice. | none |
| D37 | Where a measured correction lives | **Only in the correction step** (section 14), with its own press per row; it never becomes a changed row of the Settings tab, so Settings' **Write n** never batches it and switching tabs does not count as a change of it. Replaces A8's "an ordinary changed `$100` row that both tabs show". The request is unchanged (`WriteSettings` for that key with `base` and `reason: Calibration`); ADR p4a3 decision 4 still says "one changed row of the Settings tab" and is to be aligned by the architect. | S11-C7 "as an ordinary changed row of slice 1" (the step shows it in that row look); S11-C9, S14-C4 and safety rule b agree |
| D38 | Calibrate button in Settings | **Not built, Frage 41gw default** (the customer's answer "Rest Empfehlung" of 2026-12-13): the `$100` to `$102` rows carry no Calibrate button; calibration has one entry, the Set up tab's step (section 15.1). The earlier reversal of the default is void. | S11-C3 (reworded to match) |
| D39 | Commanded length on Z | Default **10 mm** on Z (a dial indicator reads about 10 to 25 mm), 100 mm on X and Y; Z moves up, without the raise of leg 1 (Proposal). | S11-C3 "default 100 mm" |
| D40 | Starting a laser Mark | The S11-C5 checklist is the confirmation; A8's Inline-confirm start is not built. | spike `08`, A8 |
| D41 | Default fixture heights | Mapped onto the kinds the code has (`FixtureKind`), as ADR eaet decision 2: clamp 20, stop 10, screw 8, pin 0 mm, holder and grid none (Proposal); a default counts as unknown until the maker presses Use or types a value. | S15-C2 names toe clamp 20, strap clamp 15, screw head 8, pin 0 (no toe or strap kind exists) |
| D42 | Probe group | A **section of the Jog tab** between Move and Points (section 18), not a group of the Operations tab. | S16-C1 "a Probe group next to Jog (slice 4's component)" (agrees in substance) |
| D43 | Z touch and Top surface | One cycle **Z** with "Touch on" Plate \| Stock top (Proposal): the same leg, only the thickness differs; Plate maps to ADR 658s `ZTouch`, Stock top to `Top`. | S16-C7 (16a Z touch) and S16-C9 (16b Top surface) |
| D44 | Database entries and Load on `$100` to `$102` | A database entry's steps per mm is never proposed (12.3). A loaded file's values are the maker's own and stay changed rows as in 1.5 (ADR p4a3 decision 5's reading of S11-C10). | S11-C10 lists Load among the writers to test |
| D45 | The diff before a file Write | In place of the table body, on the Write press (section 19.4); no dialog. Load… is not offered for a file source (Proposal). | S10a-C4 "the panel first shows a unified diff" (agrees) |
| D46 | Where power tests live | The ramp is a Rows **None** choice of the Test grid tool (section 16.1); picks, fire steps, curve and scale are the laser's Set up step **Power**; a member reads the stored results in the Machines tab's Heads group (Proposal). | S12-C1, S12-C12 (place not specified) |

## 0. The Machine pane (all slices)

### 0.1 Opening it: the toggle in the machine body

- **Where:** `components/workbench/MachineBody.tsx`, the first row of the body: **Add page** at the left, the toggle at the row's right end (spike `01`, the blue 28 px button).
- **Component:** new `components/workbench/MachinePaneToggle.tsx`, a copy of `components/cnc3d/PreviewToggle.tsx`: 28 x 28, `rounded-[5px]`, 1 px `--toolbar-icon` at 60 % border, glyph `SlidersHorizontal` 16 px at 1.5 px, pressed look (`--toolbar-icon-active-bg` ground, `--toolbar-icon-active-fg` glyph) while the pane is open **for this profile**.
- **Names:** tooltip "Machine settings"; `aria-label="Machine settings of Generic GRBL router copy"` (the pattern of "Add page of …"); `aria-pressed`; `aria-controls` the pane's id.
- **In the tree** for every profile that is not built-in and whose output dialect is in the GRBL family (GRBL, GRBL M3, grblHAL, GRBL-STM), laser or CNC, with or without a connector; from slices 10a to 10c also for the controller kinds LinuxCNC, Smoothieware and Duet with a live connection (section 19.1). **Absent** on a built-in profile, a plotter, an embroidery machine and an export-only dialect.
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

Answered, kept from round 2: Frage 8kv9 (one I don't know per step, A), 41gw (default kept: no Calibrate button in Settings, D38), 4v2s (B), p712, hcyd (the pad lives only in the pane, section 6), a9kf (B: armed per device, section 9), 5ap8 (A: the Tool change pane is its own pane kind, section 13).

**Decided 2026-12-14 (Frage 5y7j, A, the customer's answer on the lead's brief):** a test level is written on the maker's press, and Stop, a Hold or Alarm, or the pane losing the focus restores the previous values unless the maker pressed Keep (section 8.8, S4b-C9). The earlier default B is void.

Slices 4 to 6 leave no question open; the own choices are marked **(Proposal)** in sections 6 to 10 and D12 to D23. Slices 7 to 9 leave none open either; their own choices are marked **(Proposal)** in sections 11 to 13 and D24 to D36.

Slices 14, 11, 12, 15, 16 and 10a to 10c leave no question open; the own choices are marked **(Proposal)** in sections 14 to 19 and D37 to D46. **Frage 41gw** (Calibrate also from the Settings rows) keeps its default by the customer's answer "Rest Empfehlung" of 2026-12-13: the button is not built (D38).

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
   │  ├─ ProbeSection              slice 16 (section 18), mill only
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

- **Layout, pane 440 px and wider:** the cross (3 x 40 px cells with 20 px glyphs, 4 px gaps, 128 x 128 px; enlarged from 28 px on the customer's word), then the Z column 4 px right of it, then 16 px, then the step block. Under all of it, 8 px down, the readout. **Under 440 px:** the step block wraps under the cross and Z column, 12 px below. **Coarse pointer:** the same 40 px cells.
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

- **Tab order in the Jog tab:** the body region, Home, Unlock, the pad (in its built order), the step strip (one stop), Step, Speed, then Probe (18.8, slice 16), then Points (7.12), then Devices (9.9), then the footer's Stop.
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
| Job reference (`x0k2` slice 6; group "Job references" before "Work zeros", owner apps, the job Start would start next that has not started) | `Crosshair` | "Reference 1", "Reference 2"; the stored machine XY or "not set" muted | none | Set reference N for <name> (`SetJobReference`; the connector takes the head's position; replaces on a second press) | none |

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

- **Keys jog only when** the Keyboard is armed **and** the focus is on a cell of the pad's cross (arrows, centre, Focus point corner) or the Z column. Then: the **arrow keys** jog by screen direction (the arrows' corner mapping), **Page Up** jogs Z+ and **Page Down** Z− (only with a Z column). A key released within 300 ms is one step; held, it is a hold until key-up, which sends exactly one `0x85`. Key repeat is ignored. An arrow or Page key with Ctrl alone is a rapid jog (S5-C17: one step of ten times the step at the axis's rapid rate, held = a rapid hold; decided at key-down, the key-up ends it whatever modifiers are held); with Alt, Meta or Shift, alone or with Ctrl, it does nothing.
- While the Keyboard is armed, the arrow keys no longer move the focus inside the pad; any focused cell of the set jogs in every direction, so the roving focus needs no arrow moves (Tab leaves the cross as built). Disarmed, the keys are as built (6.4).
- **Two separate focus signals** (to be reflected in ADR w7dv, whose decision 2 lets "the pad losing focus" disarm every device): focus **on the cross or Z column** only gates whether keyboard keys emit (`PadFocus`, the "pad focused" state line); focus **leaving the pane** disarms every device (9.8, S5-C7). Focus on Arm, the strip or the points list is inside the pane and disarms nothing; otherwise pressing Arm could never arm.
- **Typing in a field never jogs:** Step, Speed, Size, every `EntryField`, the rename and add fields, the axis line; nor do the step strip, the tab strip, any radiogroup, the points list or the Devices controls. Their keys keep their own meaning.
- The keyboard's state line says "pad focused" exactly while the focus is in that set of cells.
- These keys join `docs/design-system.md` "Keyboard shortcuts established so far" as rows of the Jog tab (D21).
- **Ctrl on the pad (S5-C15, S5-C16; `Frage w9ng` A, customer 2026-12-15):** a pointer press on an arrow cell with Ctrl held is a rapid jog: a click is one step of ten times the chosen step at the axis's max rate (unknown rate: the Speed field's), a hold is the usual hold at that rate. The armed keyboard does the same with Ctrl on an arrow or Page key (S5-C17); hook devices and gamepads are unchanged. No label, hint or tooltip.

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

## 12. Slice 8: moved to `specs/1n95-open-machine-connector`

Moved to `specs/1n95-open-machine-connector` (customer, 2026-12-14; ADR 5wxg): the database pick in Set up step 1, the Similar line, entry values in step 4, the route and fixture check, the Trial run, Save as machine and the member rule are designed there (slices A and F). Nothing in this section is built in this feature; Set up keeps slice 1b's step 1 (the build questions) and slice 7's steps (11.10), which do not depend on the database. A database entry's steps per mm is never proposed (D44). Sections 11 and 13 to 19 still name 12.x for the route, the Trial run and the step numbers; read those as 1n95's, and the step list as slice 1b's plus slice 7's until slice F lands.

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

## 14. Slice 14: The correction step (shared by slices 11, 12 and 16)

Section numbers and slice numbers differ from here on: section 14 is slice 14, section 15 slice 11, section 16 slice 12, section 17 slice 15, section 18 slice 16, section 19 slices 10a to 10c.

Every measured correction (slice 11's steps per mm, slice 12's power scale, slice 16's work offset) ends in **one** block, the correction step. It is the only place a correction is offered. Slices 11, 12 and 16 build the block with its proposal rows and its one press per correction; slice 14 adds its guards (14.4 to 14.7). The rows come from the one core function of S14-C1; the block never computes or words a proposal in TypeScript.

### 14.1 Component tree

```
CorrectionStep                     components/machinePane/CorrectionStep.tsx (new)
├─ measured line                   "Measured 98.600 mm of 100.000 mm · typed · accuracy ±0.050 mm"
├─ second measurement slot         EntryField "Measured again" (14.5, slice 14)
├─ result slot                     "Within tolerance, no change proposed" (14.4) or the proposal list
│  └─ CorrectionRow × n            name · key · Was · New · change · the row's press
├─ flag lines                      "far from what was commanded" (section 15.5) and the like
├─ failure line slot               AlertLine, role="alert"
└─ Check again                     after a write (14.6, slice 14)
```

Reused: the proposal row look of Safe values (`SetupTab.tsx` `ProposalRow`, 2.4), the changed-row dot (1.6), `AlertLine`, `Button size="bar"`, the lock glyph of 3.1. New: `CorrectionStep.tsx` and `lib/correctionView.ts` (decodes the core's proposal list, nothing else).

### 14.2 The proposal row

One 44 px row per correction (S14-C4: X and Y are two rows, there is no "apply all"):

- **Line 1**, left to right: the 12 px gutter with the 6 px `--editor-accent` dot (the proposal is a change not yet written, 1.6); the name 14 px `--toolbar-icon` ("X steps per mm", "Work zero 1 X", "Diode 40 W at 100 %"); 6 px; the key 11 px `--panel-muted-fg` (`$100`, `G54 X`, "head"); flex; **Was** 12 px `--panel-muted-fg` tabular right-aligned ("800.000"); 12 px; **New** 14 px semibold `--toolbar-icon` tabular ("811.359 steps/mm"); 8 px; the change 12 px `--toolbar-icon` tabular ("+1.42 %", "+7.412 mm", "−4.5 %"); 8 px; the row's press.
- **Line 2**, 12 px `--panel-muted-fg`, indented to the name: the source and its accuracy ("From your measurement, accuracy ±0.050 mm", "From the probe, repeatability ±0.050 mm", "From the power meter readings"). It is content the core returns, not a hint.
- **Column heads** above the first row, 11 px `--panel-muted-fg`, right-aligned over their columns: "Was", "New", "Change" (the spike's look; not focusable, `aria-hidden`, the row's name carries them).
- **New is plain text, never a field** (Proposal): the value written is exactly the value computed and shown. A maker who wants another value types it in Settings, which S11-C10 allows.
- **Under 440 px of pane width:** Was, New and Change move to line 2 and the source to line 3 (64 px row).
- **Name** of the row (`role="group"`, `aria-label`): "X steps per mm, was 800.000, new 811.359 steps per mm, plus 1.42 percent, from your measurement, accuracy 0.05 millimetres".

### 14.3 The press

One press per row, `Button size="bar"`, primary, at the row's right end. It acts on that row only and ignores presses for `CONFIRM_GUARD_MS` (400 ms) after it appears.

| Correction | Label | Glyph | Name | Sends |
|---|---|---|---|---|
| Steps per mm (section 15) | **Write** | `Upload` | "Write X steps per mm 811.359" | slice 1's `WriteSettings` for that key only, tagged calibration (S11-C8) |
| Power scale (section 16) | **Use** | `Check` | "Use 38.2 W at 100 % for Diode 40 W" | nothing to the controller; the head's value in the profile (S12-C10) |
| Work offset (section 18) | **Apply** | `LocateFixed` | "Apply X −249.988 to Work zero 1 G54" | `G10 L20 P1 X…` through slice 4c's Set work zero path (S16-C8) |
| Sensor or plate position (section 18.9) | **Store** | `Save` | "Store −44.862 as the sensor's top" | nothing to the controller; the tool-change description (S16-C8) |

- **Greyed** (bar rule: `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and description), first cause that applies: the connection causes, "Not available in the browser", "Writing", "Measure a second time" (14.5); for a locked key the press is replaced, not greyed (14.8). A state other than Idle does not grey the press: it discards the proposal (14.9, ADR je51 decision 4, S14-C5).
- **Busy:** `LoaderCircle` (`motion-safe:animate-spin`), `aria-busy`, label and width unchanged.
- **After the press:** the row leaves the list; nothing is announced and no line says it was written (no success notice). The Was of the next measurement shows the new value. When the list is empty, the result slot is empty and **Check again** shows (14.6).
- **Failure** (failure line, the controller's or connector's words first): "Not written: $100 is now 805.000 on the controller; this proposal was computed from 800.000. Measure again." (stale proposal, S11-C8; the row is discarded); "$100 locked, not changed." (S2-C12); "Not applied: <words>." (work offset).

### 14.4 Within tolerance (slice 14, S14-C2)

When the core reports a correction smaller than the source's accuracy, the result slot holds one 14 px `--toolbar-icon` line **"Within tolerance, no change proposed"**, and no row, dot or press exists. It is the result of the measurement (content), not a success notice: it is shown in place of the rows, it is not live, and it is linked as the description of the measurement field that produced it, so a screen reader hears it on that field.

### 14.5 A second measurement (slice 14, S14-C3)

- When the core marks a proposal as large (over 5 % for steps or power, over 2 mm for an offset; Proposal of the spec), the row is shown with its press greyed "Measure a second time", and under the measured line an `EntryField` 152 px **Measured again** (unit as the first, named "Measured again, millimetres") appears. It appears only as the result of the maker's own entry, never by itself later.
- When the two agree within the accuracy, the press is enabled. When they do not, the row and the second field leave, and the result slot says "The two measurements differ by 0.300 mm, more than ±0.050 mm. No change proposed." (12 px `--toolbar-icon`, the first field's description). The maker measures again from the first field.
- For a probe (section 18) the second measurement is a second run of the cycle, not a typed value: the press is greyed "Probe a second time" and the cycle's Run press reads **Run again** (Proposal).

### 14.6 Check again (slice 14, S14-C6)

After a write or apply, the step's own start press (Mark in section 15, Run leg 1 in section 18) reads **Check again** (`RotateCcw`), named "Check again: mark X 100.000 mm" or "Check again: probe toward X+". It runs exactly once per press, never by itself. Its result is a new measured line and either "Within tolerance, no change proposed" or a new proposal.

### 14.7 Position lost (slice 14, S14-C8)

When the core reports drift between two measurements of the same reference with no setting changed, the result slot holds `TriangleAlert` 12 px + **"Position lost? Home and measure again"** 12 px `--destructive`, and under it **Home** (secondary bar button, `House`, the 6.3 Home command, named "Home the machine"). No proposal exists; no cause is guessed. The line stays until the next measurement.

### 14.8 Locked keys

A key locked at the connector (slice 2) still gets its row, so the maker sees the measurement: its press slot holds the 14 px `Lock` glyph with the lock sentence of 3.1 as name and tooltip, and line 2 ends with " · locked, not changed". Nothing is written.

### 14.9 Discarding (safety rule b, S11-C9, S14-C4)

A proposal is session state of the step only. It is discarded, with nothing written and nothing announced, by: Back (another step's summary button), Next, another tab or closing the pane, another profile in the pane, Stop, a lost connection, a job start, **a state other than Idle** (Alarm, Hold, Jog, Home, Run; ADR je51 decision 4), and 10 minutes without input in the step (injected clock). While the state is not Idle, no proposal is made (S14-C5): a measurement typed then waits, and the result slot is empty until Idle returns. After a discard the measured field keeps its value and the result slot is empty; a new entry in the field computes again. **The proposal never becomes a changed row of the Settings tab**, so Settings' **Write n** never carries it (D37).

### 14.10 Keyboard, names, announcements

- **Tab order:** the measurement field(s), each row's press in order, Check again. Rows, column heads and lines are not Tab stops.
- After a press by key the focus goes to the next row's press, else to Check again, else to the step's first field. The focus never moves by itself.
- **Announcements** through the tab's pair of sr-only regions (Set up: 15.10; Jog: 6.5): polite, once, when a proposal list appears: "Proposal: X steps per mm 811.359, plus 1.42 percent"; nothing on a write (no success notice). Alert: the failure line's text.
- **Member:** never sees the block (no Set up tab, no Probe section, S14-C9).

## 15. Slice 11: Calibrate (Set up tab)

Owner only (a member has no Set up tab and so no Calibrate step, S11-C3). GRBL family, laser and mill. From the accepted spike `08`; replaces the former appendix A8.

### 15.1 Where

- **A Set up step "Calibrate"** right after Test runs (Proposal, kept from A8): a guided procedure that moves the machine belongs in Set up; the Settings tab stays a plain table. It is the only place steps per mm are ever proposed (rule S4).
- **The step list with every later slice landed** (the footer counts the steps present, 2.2; the step numbers in 11.10, 12.1 and 13.9 shift by one once Calibrate lands, and by two on a laser once Power lands):

| # | Mill (scenario C) | Laser |
|---|---|---|
| 1 to 5 | What it looks like, Drives and frame, Limit switches, Safe values, Test runs | the same |
| 6 | Calibrate | Calibrate |
| 7 | Tool change | Power (section 16) |
| 8 | Change position | Save as machine |
| 9 | Sensor position | |
| 10 | Trial run | |
| 11 | Save as machine | |

- **No Calibrate button in Settings** (S11-C3; Frage 41gw keeps its default "no", D38): the `$100`, `$101`, `$102` rows (and a grblHAL axis beyond Z) are plain rows of the table like any other; calibration has one entry, this Set up step.

### 15.2 Component tree

```
SetupStep "Calibrate"              components/machinePane/CalibrateStep.tsx (new), inside SetupTab
├─ Axis                            ToggleGroup "Axis": X | Y | Z (Z on a mill only)
├─ Commanded                       EntryField + travel line
├─ laser: Mark settings            Power · Speed
├─ checklist                       the 8.5 look (laser: S11-C5 rows; both: position unknown)
├─ legs (mill)                     ToolChangeRows look, one row per leg, the current one's press
├─ Mark (laser)                    primary button
├─ Measured                        EntryField
├─ CorrectionStep                  section 14
├─ failure line slot               AlertLine, role="alert"
└─ actions                         Next
SetupTab footer                    "Step 6 of 8" · Stop (while this step is current, the 8.8 rule)
```

Reused: `ToggleGroup`, `EntryField`, the checklist line look of `SafetyChecklist` (`bjx3`), `ToolChangeRows` (`components/panel/ToolChangeRows.tsx`, 11.2) for the mill's legs, `CorrectionStep` (section 14), the footer Stop of 6.5.

### 15.3 Fields

| Control | Look | Name | Default and limits |
|---|---|---|---|
| **Axis** | `ToggleGroup` "Axis", 36 px items **X** \| **Y** \| **Z**; laser **X** \| **Y** (S11-C3; a rotary is not offered, S11-C13) | radios "X axis" | X |
| **Commanded** | `EntryField` 152 px, label "Commanded" inside, unit "mm", 3 decimals | "Commanded length" | 100 mm for X and Y; **10 mm for Z** (Proposal, D39: a dial indicator reads about 10 to 25 mm); refused above the axis's travel when known: "At most the X travel, 300 mm" |
| **Power** (laser) | `EntryField` 112 px, label "Power", unit "%" | "Mark power" | 10 % of the profile's maximum (S11-C5 Proposal); refused above 100 |
| **Speed** (laser) | `EntryField` 152 px, label "Speed", unit "mm/min" | "Mark speed" | 1,500 mm/min (S11-C5 Proposal) |
| **Measured** | `EntryField` 152 px, label "Measured" inside, unit "mm", 3 decimals | "Measured length" | empty; refused when zero, negative or text: "A positive number" (S11-C2) |

- **Travel line** under Commanded, 12 px `--panel-muted-fg`, only after a Settings read: "X travel 300 mm (`$130`)". Not live; the field's description.
- Changing Axis or Commanded empties Measured and discards a proposal (14.9).

### 15.4 Mark

**Mill (S11-C4): an air move, one press per leg.** The legs are rows in the `ToolChangeRows` look with the **Automatic** chip; the current leg's row carries its press, as the Trial run does (12.5):

| Leg | Label | Detail line | Press | Sends |
|---|---|---|---|---|
| 1 | "Spindle off, Z to the top" | "Controller: Z −2.000 machine" after the report | **Raise Z** (`ArrowUpToLine`) | `M5`, then `$J=G53` Z to the top of the travel; only when the position is known, else the leg is not listed |
| 2 | "X +100.000 mm" | "From X 80.000 to X 180.000 machine" | **Move X 100 mm** (`MoveRight`; Y `MoveUp`, Z `ArrowUpToLine`) | one `$J=G53` move along the axis, positive direction |

- **X and Y** move toward plus from where the head stands; the maker marks the start and the end with a pencil. **Z** moves up by the commanded length without leg 1 (raising first would leave no room), read with a dial indicator (Proposal: up is away from the work).
- After leg 2 the legs return to leg 1 for the next Mark; the leg press reads **Check again** after a write (14.6).

**Laser (S11-C5): one job of two ticks, one press.** **Mark** (primary bar button, `Pencil` + "Mark", named "Mark X 100.000 mm at 10 % and 1,500 mm/min"): two ticks 5 mm long (Proposal), across the axis, the commanded length apart, from the head's place toward plus, laser off at the end (`M5`, `S0`). It is sent as an ordinary job (ADR p4a3 decision 3), so the job rules and Stop of `0118` apply and the Operations job block shows it as any job.

- **Checklist first** (8.5 look, statements the maker confirms; they clear when a Mark ends): laser "The lid is closed." (a You row; when the controller reports the door it is not a box: the facts line "Controller: door closed" stands instead, and an open door greys Mark), "I wear eye protection.", "Scrap material is under the head.", "My hand is on the emergency stop."; both families, only while the position is unknown: "The 100 mm move fits from where the head stands." (S11-C6, as S4b).
- **The A8 Inline-confirm start is not built** (D40): the checklist is the confirmation.

**Greyed** (Raise Z, Move, Mark; bar rule), first cause: the 8.9 causes (connection, "Not available in the browser", "A job is running", "The machine is in Alarm", "The machine is on hold", "Homing", "Jogging"), "Home first" (`$22=1` and not homed, only for leg 1's absolute raise), "Not everything confirmed", and **outside the travel** (S11-C6): the cause "X 420.000 is outside the travel (0 to 300 mm)." is also shown as a 12 px `--panel-muted-fg` line with `TriangleAlert` 12 px under the press, because it carries the number.

**Running:** the press is busy (`LoaderCircle`, `aria-busy`), the row spins (11.4), the footer reads "Step 6 of 8 · Marking X". **Stop** (footer) ends it at once (S11-C6): no motion pending, laser off.

### 15.5 Measured and the proposal

- Typing Measured (committed on Enter, Tab or blur) computes the proposal by the core (S11-C1, from the controller's last read of the key only). Without a read of the key: Measured is greyed "Read the settings first" and a **Read** button (the Settings Read, secondary, `Download`) stands beside it (Proposal).
- The result is the correction step (section 14): measured line "Measured 98.600 mm of 100.000 mm · typed · accuracy ±0.050 mm"; one row "X steps per mm `$100`, Was 800.000, New 811.359 steps/mm, +1.42 %"; its press **Write** (14.3).
- **Far off** (S11-C2): a measured length outside 50 % to 200 % of the commanded one keeps the row and adds a flag line under it, 12 px `--panel-muted-fg`, `TriangleAlert` 12 px: "30.000 mm is far from what was commanded (100.000 mm)." Not refused; it is the field's description.

### 15.6 Canvas (spike `08`)

While the step is current, on the active page when its profile is the pane's and the position is known: the commanded length from the head ring along the axis, a 1 px `--editor-accent` dimension line with end ticks and "Commanded 100 mm" 11 px; on a laser the two ticks as 1.5 px `--cut` lines (the laser's cut colour, so they read as burns). Screen-constant, never exported (the 7.13 rules). No position, no drawing.

### 15.7 States

| State | Axis, fields | Presses | Lines |
|---|---|---|---|
| Not connected, browser build | enabled (answers are kept) | greyed with the cause | footer: the cause |
| Never read | enabled | Mark presses enabled; Measured greyed "Read the settings first" with Read | travel line absent |
| Alarm, Hold | enabled | greyed with the cause | Stop as 8.8 |
| Job running | enabled | greyed "A job is running" | |
| Marking | greyed | busy; Stop enabled | footer "Marking X" |
| Locked `$100` | enabled | Mark enabled | the row of 14.8 |
| Member | no Set up tab | | |

### 15.8 Done summary

"X 811.359 · Y checked · Z not calibrated" (per axis: the written value, "checked" after a Within tolerance, "not calibrated" when untouched); "Not calibrated" when nothing was done. The step is done on **Next**; there is no I don't know (a guess changes nothing) and no Skip (Next with nothing done is the skip).

### 15.9 Keyboard and names

- **Tab order:** Axis (one stop), Commanded, Power and Speed (laser), the checklist boxes, the current leg's press or Mark, Measured, Measured again, the correction rows' presses, Check again, Next; then the footer's Stop.
- After Mark or a leg press by key, the focus stays on the busy press; when it ends, it stays there (the next leg's press takes its place in the same row position) and, after the last leg or the laser Mark, moves to Measured.
- Mouse presses keep the focus (0.6), so no press inside the step ends a move.

### 15.10 Announcements (the Set up tab's live regions)

The Set up tab gets the 6.5 pair (sr-only `role="status"` and `role="alert"` in `SetupTab.tsx`; slices 4b, 11, 12 and 16's Set up parts use it). Polite, once: "Marking X", then the state after it ("Idle"); the proposal (14.10). Alert: the failure line's text, "Stopped" after Stop.

## 16. Slice 12: Laser power tests

GRBL family laser. Two parts: the **power ramp** is a resolver of the existing Test grid tool (canvas, options bar), and the **power curve** is a Set up step. Owner only for everything that fires; a member sees the stored results read-only (16.8).

### 16.1 The power ramp in the Test grid tool (S12-C1 to S12-C3)

No second test system: `components/TestGridBar.tsx` and the grid's resolver of `0112`, laser kinds Cut, Score and Engrave.

- **Row 2, the Rows unit:** its parameter strip (`Segments` "Rows parameter") gains a first item **None** (48 px). With None the grid has one row: the Rows unit shows no Min, Max or Count, and the Columns unit is the ramp. This is the one-axis resolver (Proposal: a choice on the existing strip, not a new kind).
- **A ramp** is Columns **Power** with Rows **None**: Columns Min is the first power, Max the last, Count 3 to 20 (refused outside, the bar's refusal "Between 3 and 20"); the speed is row 1's shared **Speed** (fixed). The bar's name becomes "Test grid options, power ramp" (`barName`).
- **Clamp** (S12-C2, which departs from the grid's "nothing is clamped" for these two fields only): a Min or Max above the profile's maximum power or the head's limit (`qg91`) is clamped, and the bar's notice line (the existing `role="alert"` line) says "Last power clamped to 80 %, the head's limit." A Min above Max is refused: "The first power is above the last."
- Squares, labels, test id, material and the Materials tab's judging are the grid's own (0112). The job is sent and started in the Operations tab as any job; the ramp's Start obeys S12-C7 (16.6).

### 16.2 Where the rest lives: Set up step "Power" (laser)

Step 7 on a laser (15.1), after Calibrate. Title **Power**. It holds the ramp's two answers (16.3), the curve (16.4 to 16.6) and the scale proposal (16.7).

```
SetupStep "Power"                  components/machinePane/PowerStep.tsx (new), inside SetupTab
├─ Ramp block                      ramp line · Place a ramp · two square picks
├─ Curve block
│  ├─ checklist                    the 8.5 look, S12-C5 rows
│  ├─ Duration                     EntryField
│  ├─ PowerStepsTable              10 rows: step · S · reading · Fire on the current row
│  ├─ laser state line             "Laser state not confirmed"
│  └─ PowerCurveChart              components/machinePane/PowerCurveChart.tsx (new), SVG
├─ CorrectionStep                  section 14, the power-scale row
├─ failure line slot               AlertLine, role="alert"
└─ actions                         Next
SetupTab footer                    "Step 7 of 8" · Stop
```

### 16.3 Ramp block

- **Ramp line**, 12 px `--panel-muted-fg`: the newest power-ramp test on a page of this profile, "Ramp T7K2 · 10 squares, 5 to 50 % at 3,000 mm/min"; none: "No ramp placed yet.".
- **Place a ramp** (secondary bar button, `Grid3x3` + "Place a ramp"): makes the Test grid tool the current tool on the active page with Rows None and Columns Power (16.1), defaults Min 5 %, Max 50 %, Count 10 (Proposal). The tool's options bar and canvas take over as any tool; nothing opens in the panel. Greyed "The page uses another machine" or "Not a laser page" (the 6.4 page rule).
- **Two picks** (only while a ramp exists), each a radiogroup of cells, 40 px wide, 28 px high, the square's power as text ("5", "10" … with "%" 12 px muted after the strip), wrapping to a second line when they do not fit:
  - "Lowest square that marks" with a last cell **None** (64 px).
  - "First square that gets no darker" with a last cell **All darker** (88 px).
  - Under them, 12 px `--panel-muted-fg`, not live: "Marks from 12 % · no darker from 70 %" and, with head watts, " · 4.8 W to 28.0 W".
  - A pick is stored on the press (S12-C4: fields of the laser profile, record only). Changing it later is a new press. Arrows move the focus, Enter or Space picks (manual activation, 7.12's rule), because a pick is stored.

### 16.4 Curve block: checklist and duration (S12-C5, S12-C7)

- "Power curve" 12 px semibold. **Checklist** (8.5 look; they clear when the sequence ends or the step is left): "No material is under the head.", "The power meter is under the head.", "The lid is closed." (a You row; when the controller reports the door it is replaced by the facts line "Controller: door closed", S12-C7: never said as a fact otherwise), "I wear eye protection.", "My hand is on the emergency stop.".
- **Duration**: `EntryField` 88 px, label "Duration" inside, unit "s", 1 decimal; default 2 s, refused above 3 s: "At most 3 s" (S12-C5 Proposal).

### 16.5 The steps table (S12-C5, S12-C9)

`<table aria-label="Power steps">`, one 32 px row per step, 10 rows:

| Column | Look |
|---|---|
| Step | "1" … "10", 11 px `--panel-muted-fg` |
| S | "S 100 · 10 %" 12 px `--toolbar-icon` tabular (S from the profile's maximum, never above it) |
| Reading | `EntryField` 88 px, unit "W", 2 decimals, named "Reading at 10 %, watts"; refused when negative or text: "A number, 0 or more"; empty is a gap |
| Fire | the current row only: **Fire** (primary bar button, `Zap` + "Fire", named "Fire 10 % for 2.0 s") |

- **Current row** (ascending from the lowest): the lowest step not yet fired in this sequence; `--value-fill` ground, 2 px inset left bar `--editor-accent`. A fired row shows `Check` 12 px after its number. **Start over** (secondary, `RotateCcw`, under the table, only after the first fire) makes step 1 current again; readings stay.
- **Readings** may be typed at any time, also without firing (a meter read later). The chart and the linearity error follow each committed reading.
- **Fire** sends exactly one step (`M3 S<n>`, `G4 P<s>`, `M5`). While it fires: Fire busy, the row reads "Firing 2.0 s" in place of the S text (counting down in whole tenths, not live), the footer "Step 7 of 8 · Firing step 3".
- **Greyed** (Fire), first cause: the 8.9 causes; "Laser mode is off" (`$32=0`); "The door is open" (`Door`, `Pn:D`); "No recent status" (the last status is older than 2 s or never carried the state fields, S12-C7); "Laser state not confirmed" (16.6); "Not everything confirmed". The connector refuses the same cases with `fire_refusal` (ADR p4a3 decision 10); its words go to the failure line.
- **Older connector** (`FireTest` answered `UnknownType`): the checklist, Duration and the Fire column are not in the tree; readings can still be typed and the chart and proposal work (Proposal).

### 16.6 Laser state and Stop (S12-C6, S12-C8)

- From any end of a fire (done, Stop, error, alarm, Hold, lost connection, door) until a status reports Idle with the spindle off (where the controller sends `A:`), the line `TriangleAlert` 12 px + **"Laser state not confirmed"** 12 px `--destructive` stands under the table, and the footer adds " · Laser state not confirmed". Polite once when it appears and once "Laser off" when it goes (state changes, not success notices).
- **Stop** in the footer (8.8 rule) while the step is current: ends a fire at once; nothing continues by itself. The ramp's job is stopped with the Operations Stop as any job.
- **Ramp start refusal** (S12-C7) in the Operations job block's failure line (the `notStartedLine` pattern): "Not started: the door is open." or "Not started: no recent status from the controller." for a job that holds a power ramp.
- **Failure line:** "Fire stopped at step 3: <the controller's words>."

### 16.7 Chart, linearity and the scale proposal (S12-C9, S12-C10)

- **PowerCurveChart:** `<svg role="img">`, full width, 160 px high, 12 px padding; x is S in % (0 to 100), y is watts (0 to the highest reading, rounded up to 5 W); readings as 6 px `--toolbar-icon` discs joined by a 1.5 px `--toolbar-icon` line, broken at a gap; the straight line through the first and last reading 1 px dashed `--panel-muted-fg` (4 on 3); the point of the largest deviation ringed 2 px `--editor-accent`; axis labels 11 px `--panel-muted-fg`. Name: "Power curve, 9 readings, linearity error 7.4 percent at 40 percent". Not focusable; the table is its text equivalent. Under it, 12 px `--toolbar-icon`: "Linearity error 7.4 % (at 40 %)". Fewer than two readings: no chart, no line.
- **Scale proposal:** with at least two readings, the correction step (section 14) shows the core's power-scale row, for example "Diode 40 W at 100 % · head · Was 40.0 W · New 38.2 W · −4.5 %", line 2 "From the power meter readings". Its press **Use** sets the head's value in the profile; nothing is sent to the controller (S12-C10).
- Curve and readings are saved with the machine profile on each committed reading (S12-C11); never sent anywhere.

### 16.8 Member and the stored results (S12-C12)

A member has no Set up tab (D6), so no ramp picks, Fire or Use. The stored results show read-only to everyone in the **Machines tab's Heads group** (`components/workbench/HeadsGroup.tsx`), under the head's "Power, watts" field: one 12 px `--panel-muted-fg` line "Marks from 12 % · no darker from 70 % · measured curve, linearity 7.4 %" (Proposal; a readout of stored values, absent when none are stored). A fire request from a member gets `OwnerRequired` from the connector, with nothing waiting.

### 16.9 Keyboard and names

- **Tab order in step 7:** Place a ramp, the two pick radiogroups (one stop each), the checklist boxes, Duration, then per row the Reading field and, on the current row, Fire; Start over; the correction row's Use; Next; then the footer's Stop.
- After Fire by key, the focus stays on the busy button; when it ends, it moves to that row's Reading field (the meter reading is what comes next). Mouse presses keep the focus (0.6).
- Done summary: "Marks from 12 % · curve of 10 readings" or "Not tested"; there is no I don't know (nothing to guess).

## 17. Slice 15: Workholding (fixture heights, keep-outs, Raise over fixtures)

CNC pages only; a laser page shows nothing new (S15-C3). Fixtures are the laser page's fixtures that the CNC page uses (R-MFG-CNC-004), edited in the **Fixtures tab** (`components/workbench/FixturesTab.tsx`) of the CNC page. Nothing here moves the machine.

### 17.1 The Height field (S15-C1, S15-C2)

- **Where:** the unfolded fixture row's body (`components/workbench/FixtureBody.tsx`, which dispatches per kind; `PinScrewBody.tsx` for pins and screws), as the body's **first** line, on a CNC page only. Clamp and Stop, which have no body today, get one with this line only.
- **Control:** `NumberField` (`components/workbench/FixtureFields.tsx`), label **"Height"** inside, unit "mm", 1 decimal, 0 to 500 (refused outside: "Between 0 and 500 mm"), width filling the row; after it the 11 px `--panel-muted-fg` word **"above stock"** (the D25 pattern), so it is never read as a holder slot's footprint Height. Named "Height above the stock's top, millimetres".
- **Default** (S15-C2; mapped onto the kinds the code has, D41, ADR eaet decision 2, Proposal): clamp 20 mm, stop 10 mm, screw 8 mm (its head), pin 0 mm; holder, grid and unknown none. A default is shown in the field in `--field-derived-fg` (the derived-value look) and the word after the field reads **"default"** instead of "above stock". **A default counts as unknown** for every check (S15-C2, S15-C11): only a height the maker set is known.
- **Keep the default:** while the value is a default, a 24 px plain `Check` button sits after the word, named "Use 20 mm as the height", tooltip "Use" (eaet's `origin` becomes `typed`). A press, or typing any value, makes it the maker's own: normal text colour, the word "above stock", the button leaves. No dialog.
- **No height** (grid, unknown kind, or a fixture placed before this slice): the field is empty with the placeholder "Not set" (`--field-placeholder`).
- **Locked** fixture: the value as text (the existing locked rule), with its word.
- **Member of a shared workspace:** as every other fixture field (its existing rule).

### 17.2 Canvas and Toolpath view (S15-C5)

- **Keep-out:** on a CNC page with the Toolpath view on, each fixture with a height (known or default) is drawn with its keep-out: its outline grown by the tool radius plus 2 mm, 1 px dashed in the fixture's own colour (3 on 2), label "Clamp 1 · 20" 11 px (name · height in mm; a default adds " default"; no height: "Clamp 1 · height not set"). The 13.4 plan and the 3D preview use the same label.
- **A move that enters a keep-out** below its top plus 5 mm: the segment is drawn 1.5 px dashed `--destructive` (2 on 2) with a 12 px `TriangleAlert` in a 16 px white disc at its first entry, so colour is never the only mark (the 12.4 look). The move itself is unchanged.
- **Count:** the Play bar's line (`lib/playSecondLine.ts`) adds " · 3 moves enter a keep-out" while the Toolpath view shows and the count is above 0; the Output group's checks (`components/panel/OutputChecks.tsx`) add the warn line "3 moves enter a keep-out: Clamp 1, Clamp 3." (`TriangleAlert`, the existing look). The job is still written (permit over refuse).
- **No work offset known** (S15-C10): no red segments; the Play bar adds " · Fixtures not checked" and the Output check line reads "Fixtures not checked: no work offset known." Nothing is shown as clear.
- **3D preview** (`components/cnc3d/`): each fixture with a height as a box of its outline and height in the fixture's colour at 40 %; default heights in the same look with the label's " default".

### 17.3 Raise over fixtures (S15-C7)

- **Where:** the CNC page's **Output** group (`components/panel/OutputGroup.tsx`), one switch row "Raise over fixtures" (the panel's switch, `aria-pressed`, the row look of the group's other options), right after the retract fields when the group has them.
- **In the tree** only while the page has at least one fixture; **on** by default for such a page (Proposal of the spec). Absent without fixtures, so a page without fixtures writes byte-identical output (S15-C9).
- It only ever raises rapids (the spec's cautious reading); its effect is visible in the Toolpath view as the rapids' hops. No line explains it.

### 17.4 Start (S15-C6, S15-C10)

The Operations Start checklist (`bjx3`, `components/panel/SafetyChecklist.tsx` in the `MachineControls` footer) gains You rows, one per fact, before the machine's own rows:

- "The toolpath enters Clamp 3" (one row per fixture whose keep-out a cutting move enters; the cuts themselves are never moved).
- "Fixtures not checked" (no work offset known).

They are confirmed like every checklist row; nothing else blocks Start.

### 17.5 Route legs (S15-C11)

The leg checks of 12.4 (Set up route) and 13.3 (Tool change view) use the fixture's height: a known height gives "Leg 2 passes Clamp 3 below the safe Z." with **Raise safe Z** (13.3) or **Add a waypoint** (12.4) as built; a default or missing height keeps "Leg 2 passes Clamp 3; its height is not known." (so a default is never trusted).

### 17.6 Keyboard and names

The Height field and its Check button follow the fixture body's tab order (Height first). The switch is one Tab stop in the Output group's order. The red segments are not focusable; the Output check line is their text equivalent.

## 18. Slice 16: Probing the workpiece (Jog tab, section Probe)

Mill, GRBL family, owner. S16-C1's "Probe group next to Jog" is a **section of the Jog tab between Move and Points** (D42): Move, Probe, Points, Devices. Every cycle shows what will move before its press and offers Stop (the Jog tab's footer Stop, 6.5).

### 18.1 When the section is in the tree

Only for an owner (a member has no Jog tab, S16-C12) on a mill profile whose Probe switch is on (`0161` 21.4, or a tool-change description that probes) and whose connector knows `Probe` (an older connector answers `UnknownType`: no section, S16-C3). **Absent** on a laser, in the browser build (S16-C1) and on a profile outside the GRBL family. Not connected: present, every press greyed with the cause.

### 18.2 Component tree

```
ProbeSection                       components/machinePane/ProbeSection.tsx (new)
├─ heading row                     h3 "Probe" · facts "Controller: probe open"
├─ state line slot                 "Homing is off: …" (7.11 words)
├─ Cycle strip                     ToggleGroup "Cycle": Edge | Corner | Centre | Z
├─ options row                     the cycle's options (18.3) · Tip Ø
├─ second row                      disclosure "Limits" · Max travel · Tolerance · feed readout
├─ checklist                       the 8.5 look (18.4)
├─ <ol> ProbeLegs                  ToolChangeRows look, one row per leg, the current one's press (18.5)
├─ contacts                        lines of the contacts read (18.6)
├─ CorrectionStep                  section 14, Apply per axis
└─ failure block                   the 11.7 look under the failed leg (18.7)
```

Reused: `ToggleGroup`, `EntryField`, `ToolChangeRows` (11.2), the checklist line look of `SafetyChecklist`, `CorrectionStep` (section 14), the 7.6 Set work zero path for Apply, the Move heading's Home and Unlock. New: `ProbeSection.tsx`, `lib/probeView.ts` (decodes the core's cycle view; legs, texts and results come from core, none is built in TypeScript).

### 18.3 Heading, cycle and options

- **Heading row**, 32 px: `h3` **Probe**; 6 px; the facts 12 px `--panel-muted-fg`, not live, only from the last report: "Controller: probe open" or "Controller: probe closed" (`Pn:P`); nothing when the controller has not reported it (contact is never inferred, S16-C1).
- **Cycle**: `ToggleGroup` "Cycle", 64 px items **Edge** \| **Corner** \| **Centre** \| **Z** (the spec's 16a Edge, 16b Corner, 16b Centre of a hole or boss, and 16a Z touch with 16b Top surface as one cycle, D43). Choosing a cycle moves nothing and changes the options row in place (a segmented switch, as the tab strip; nothing opens). Default Edge; remembered per computer and profile (`curvyo.probe.<profileId>`, Proposal).
- **Options row**, per cycle (all stored like the cycle):

| Cycle | Options | Names |
|---|---|---|
| Edge | **Toward** `ToggleGroup`, 36 px cells with the pad's arrow glyphs, by the origin corner (`lib/jog.ts` `ARROWS`): X+ \| X− \| Y+ \| Y− | "Toward X+" |
| Corner | **Corner** `ToggleGroup`, 36 px glyph cells (a corner glyph per quadrant) | "Front left corner", "Front right corner", "Back left corner", "Back right corner" |
| Centre | **Shape** `ToggleGroup` **Hole** \| **Boss**; **Approx. Ø** `EntryField` 112 px, unit "mm" | "Approximate diameter"; refused when larger than twice the max travel: "Ø 60.000 mm is more than the max travel allows (40.000 mm)." (S16-C9) |
| Z | **Touch on** `ToggleGroup` **Plate** \| **Stock top**; with Plate the readout "Plate 15.000 mm" 12 px `--panel-muted-fg` (the profile's plate thickness, 0161) | |

- **Tip Ø** (Edge, Corner, Centre): `EntryField` 112 px, label "Tip Ø", unit "mm", the probe's or edge finder's diameter (the radius is half). Empty by default; Run is greyed "Type the tip diameter" (no guess: a wrong radius moves the zero).
- **Second row** (the full-bar rule): a 28 px disclosure button `ChevronRight` / `ChevronDown` + "Limits" (`aria-expanded`), then the summary 12 px `--panel-muted-fg` "at most 20.000 mm · ±0.050 mm · 100 mm/min"; closed by default, opened only by a press. Open: **Max travel** `EntryField` 112 px, unit "mm" (default 20 mm for XY; Z: the core's distance to the plate or stock top plus 5 mm; never above the distance to the soft limit minus 1 mm, refused below 1 mm: "Less than 1 mm to the travel limit"); **Tolerance** `EntryField` 112 px, unit "mm", label "±" (default 0.05 mm, the repeatability of S16-C6); the feed as a readout "Feed 100 mm/min, slow 20 mm/min" (S16-C2: from the tool-change description when the profile has one, else from the Machines tab's Probe fields; the plate thickness of 18.3 likewise).

### 18.4 Before the press: checklist and what will move

- **Checklist** (8.5 look, the cycle is confirmed once, S16-C9): "The spindle is off."; Edge, Corner, Centre, Stock top: "The touch probe is in the spindle and connected."; Plate: "The plate is in place and the clip is on the tool."; without a known work offset: "Fixtures not checked" (S16-C10). The boxes clear when the cycle ends (done, Stop, a failure other than no contact).
- **Legs list** (18.5) is always shown for the chosen cycle, every leg Waiting, so the maker reads each move before any press.
- **Canvas** (while the Jog tab shows, on the active page when its profile is the pane's, position known): from the head ring, each leg as a 1.5 px dashed `--editor-accent` arrow (4 on 4) of its maximum length with an end tick at the limit, its 16 px leg disc (the 13.4 look); the current leg solid. Contacts read so far as 6 px `--toolbar-icon` dots with their number; the result (zero or centre) as the user-origin cross of `0118` W46. Screen-constant, never exported (7.13 rules).

### 18.5 Legs and the press (S16-C3, S16-C6, S16-C9)

Rows in the `ToolChangeRows` look with the **Automatic** chip; the detail line says the bound before the press and the contact after it. The legs are the core's list; examples:

| Cycle | Legs (label · detail before the press) |
|---|---|
| Edge | 1 "Probe toward X+, twice" · "At most 20.000 mm at 100 mm/min, back 1 mm, again at 20 mm/min" |
| Corner (front left) | 1 "Probe toward X+, twice" · 2 "Back to the start" · 3 "Probe toward Y+, twice" (each "At most 20.000 mm …") |
| Centre, hole | 1 "Probe toward X+" · 2 "Probe toward X−" · 3 "Back to the middle of X" · 4 "Probe toward Y+" · 5 "Probe toward Y−" · 6 "To the centre" |
| Z | 1 "Probe down, twice" · "At most 22.000 mm at 100 mm/min, back 1 mm, again at 20 mm/min" · 2 "Back up 2 mm" |

- **The press** sits on the current leg only (primary bar button, `Play`): a one-leg cycle reads **Probe** (named "Probe toward X+, at most 20 mm"); a cycle of several legs reads **Run leg 3** (named "Run leg 3: probe toward Y+"), as the Trial run (12.5). A leg runs only after the previous leg's contact was read (S16-C9). It ignores presses for 400 ms after it appears.
- **Greyed** (bar rule), first cause: the connection causes, "A job is running", "The machine is in Alarm", "The machine is on hold", "Homing", "Jogging", "Going to <name>", "Home first" (`$22=1` and not homed, S16-C2), "Type the tip diameter", "Less than 1 mm to the travel limit", "Not everything confirmed". With `$22=0` the cycle runs and the state line under the heading shows the 7.11 homing-off line.
- **Running:** the row spins (11.4), the press is busy, the footer reads "Probing · leg 1", polite once "Probing leg 1". Every other motion control of the tab (pad, Home, Go to, Set) is greyed "Probing"; **Stop** is enabled (6.5) and ends the cycle with nothing pending and nothing applied (S16-C11).
- **After the last leg:** the press of leg 1 reads **Check again** after an Apply (14.6), else **Run again** (Proposal: a new run from leg 1 replaces the results).

### 18.6 Contacts and the result (S16-C6 to S16-C9)

- **Contacts**, 12 px `--toolbar-icon` tabular, one line per contact pair: "X+ contact 12.512, again 12.508 · agree within ±0.050 mm". The centre adds "Centre X 150.012 Y 85.004 · Ø 24.982 mm"; Z "Top Z −42.150 machine".
- **Disagreement** (S16-C6): "The two contacts differ by 0.120 mm (12.512 and 12.392), more than ±0.050 mm. Nothing offered." in the result slot; the results are discarded.
- **Result** through the correction step (section 14): one row per axis, named by the **active** work zero, "Work zero 1 X · `G54 X` · Was −257.400 · New −249.988 · +7.412 mm", line 2 "From the probe, repeatability ±0.050 mm". Its press **Apply** (14.3); Corner and Centre give X and Y as two rows and two presses (S14-C4). Z gives one row (the contact minus the plate thickness with Plate, S16-C7). A locked work zero shows the 14.8 lock.

### 18.7 Failures (safety rule 2, S16-C4, S16-C5, S16-C10)

The failed leg takes the 11.7 failed look; the failure block under it: line 1 (12 px `--destructive`), line 2 the controller's words (12 px `--panel-muted-fg`), line 3 where it stopped (12 px `--toolbar-icon`). Results are discarded; nothing further is sent.

| Failure | Line 1 (exact) | Line 3 | Ways forward |
|---|---|---|---|
| No contact (`ALARM:4`, `ALARM:5`, `error:`) | "Probe did not touch." | "Stopped at leg 1, X 120.000 Y 85.000 Z −2.000." | **Retry** (secondary, `RotateCcw`, from leg 1; the checklist stays confirmed, D34's rule), Unlock and Home in the Move heading, the pad, Stop |
| Pin closed before the leg | "Probe is already closed." | "Open the probe, then Retry." | Retry |
| Keep-out (slice 15) | "Leg 2 would cross Clamp 3 below its top." | "Move the probe, then Retry." | Retry (nothing was sent) |
| Stop, alarm, lost connection, door | "Stopped", "Alarm: <words>", "Connection lost", "Door open" | as the first row | the cycle is over; the checklist clears; Run starts anew |

Alert once with line 1 and line 2.

### 18.8 Keyboard, names, announcements

- **Tab order in the Jog tab:** the body region, Home, Unlock, the pad, the step block, **then Probe**: the Cycle strip (one stop), the cycle's options (one stop per radiogroup, then fields), Tip Ø, the Limits disclosure and its fields while open, the checklist boxes, the current leg's press, Retry, the correction rows' Apply, Check again; then Points, Devices, Stop.
- Arrow keys in the section never jog (D17). After a press by key the focus stays on the busy press; when a leg ends, it stays on the press now in the next leg's row; after the last leg, it moves to the first Apply.
- `<section aria-labelledby>` its heading; the legs `<ol aria-label="Probe legs">` with `aria-current="step"` on the current leg; rows read as 11.9 ("Probe toward X+, twice, Automatic, waiting, at most 20 millimetres at 100 millimetres per minute").
- Polite: "Probing leg 1", the state after it, the proposal (14.10). Alert: failures.

### 18.9 The sensor's top, probed once (S16-C8)

In Set up step "Sensor position" (scenario C, 11.10), beside the **Top** field's Set from here: **Probe** (secondary bar button, `ArrowDownToLine` + "Probe", named "Probe the sensor's top"). It shows the Z cycle's legs (18.5) under the field, runs them on its presses with the same checklist, failures and Stop, and offers the result through the correction step as "Sensor top · Was −45.000 · New −44.862 mm" with **Store** (14.3), which writes the tool-change description (nothing to the controller). Plate scenarios store no probed position (their thickness is typed, Proposal).

## 19. Slices 10a, 10b, 10c: the Settings tab with a file as the source

LinuxCNC (10a), then Smoothieware (10b), then Duet / RepRapFirmware (10c). The same table as section 1 (groups, rows, changed dots, revert, locks, member look); what differs is the source: a file on the host or the controller, so a Write is **a diff first, then Confirm**, with a backup. No jog, job, home or MDI in these slices.

### 19.1 The pane for these controllers

- **Toggle (0.1):** also in the tree for a profile whose controller kind is `linuxcnc`, `smoothieware` or `duet` with a live connection (not for the export-only dialects, S10a-C1).
- **Tabs (0.4):** **Settings** only, no strip (the Set up assistant and the Jog tab are GRBL family; nothing to do there yet). A member sees the same, read-only.
- **Subject line (0.3):** "Mill · LinuxCNC 2.9 · mill.ini", "Laser · Smoothieware · config", "Router · RepRapFirmware 3.5 · config.g" (profile · the controller's version from the last read · the file's name).
- **Stop** stays in the Operations toolbar (S10a-C9); other motion controls there answer "Not for LinuxCNC yet" as their greyed cause ("Not for Smoothieware yet", "Not for Duet yet").

### 19.2 Rows

- **Name** in words as in 1.3, the **key** as the secondary text in place of `$n`, 11 px `--panel-muted-fg` monospace: `[AXIS_X] MAX_VELOCITY` (LinuxCNC; `[JOINT_0]` where the INI uses joints), `alpha_steps_per_mm` (Smoothie), `M92 X` (Duet: code and parameter). Under 440 px the key ellipsises before the name does.
- **Groups** of slice 1 (Motion, Limits and homing, Travel, Spindle and laser, Motors and steps, Directions and inputs); a mapped key goes to its group.
- **Other keys** (last group, "Other keys" in place of "Other $ settings"): every unmapped key or line, **read only** (S10a-C2, S10b-C1, S10c-C1): value as plain text, not a Tab stop. A Duet line with no recognised parameter shows as one row with the whole line as its value (12 px monospace).
- **Units** from the file where it states them (LinuxCNC `[DISPLAY]` / `LINEAR_UNITS`); LinuxCNC velocities are per second in the INI and are shown as the file has them ("25.000 mm/s"), never converted (Proposal: the diff then matches the field).
- **Takes effect later:** a row written since the controller last started gets after its key the 11 px muted words "after restart" (LinuxCNC, Duet) or "after reset" (Smoothie), and the state line under the bar says, not live: `RotateCcw` 12 px + **"Takes effect after LinuxCNC restarts"** ("Takes effect after a reset", "Takes effect after a restart"). Curvyo never restarts or resets (S10a-C6, S10b-C3, S10c-C4). These are required state lines, not hints.
- **Duet override** (S10c-C2): when another file sets the same parameter, the row shows the **effective** value; its detail line, 12 px `--panel-muted-fg` with `TriangleAlert` 12 px: "config-override.g sets this again (100.000). A change in config.g may not be the one that runs." The row stays editable; the write goes to `config.g` only and the diff shows that.
- **Locks** (slice 2) on keys work as 3.1; the lock sentence names the key.

### 19.3 Bar

As 1.2, with these differences: **Write n** opens the review (19.4) instead of writing; **Load…** is not in the tree for a file source (Proposal: a whole-file replace is not the table's job; `curvyoctl settings import` has it); **Save…** saves a copy of the file as last read ("mill.ini", "config.txt", "config.g"), unchanged bytes.

### 19.4 Review: the diff before the write (S10a-C4, S10b-C2, S10c-C3)

A press on **Write n** replaces the table body by the review in place (nothing opens by itself, nothing floats; the bar stays, Write greyed "Review open"). Escape or **Back to the table** returns with every change kept.

```
SettingsReview                     components/machinePane/SettingsReview.tsx (new)
├─ file line                       "/home/cnc/linuxcnc/configs/mill/mill.ini" (path, 12 px monospace, selectable)
├─ backup line                     "Backup first: backups/Mill/mill.ini.20261214T130500Z.bak on the connector host"
├─ diff                            role="table" aria-label="Changes to mill.ini"
│  └─ hunk × n                     line number · sign · line text
├─ failure line slot               AlertLine, role="alert"
└─ actions                         Confirm write · Back to the table
```

- **File line**, then the **backup line** (12 px `--panel-muted-fg`): the backup's name and place as the connector will make it (ADR rgmg decision 5: `<state>/backups/<machine>/<name>.<UTC time>.bak` on the connector host, the time from its clock at Confirm), shown **before** the press with the current minute (S10a-C5). Smoothie: "Backup first: the whole config, read back, kept on the connector host"; Duet: "Backup first: config.g, kept on the connector host" (ADR xc9v).
- **Diff**, 12 px monospace, unified, one row per line, 2 lines of context per hunk: line number 11 px `--panel-muted-fg` right-aligned in 40 px; a sign column; the text. A removed line: sign "−", ground `--destructive-soft`; an added line: sign "+", ground `--value-fill`. The sign is always there, so colour is never the only mark. Between hunks "…" 11 px muted. Each line is a `row` read as "Removed, line 42, MAX_VELOCITY = 25" / "Added, line 42, MAX_VELOCITY = 30".
- **Smoothie** (ADR xc9v decision 2: the file is not uploaded) shows a key table instead of file lines, same place and look: one row per key, the key 12 px monospace, "80 → 80.5" with the old value on the removed ground and the new on the added ground, read as "alpha_steps_per_mm, from 80 to 80.5".
- **Confirm write** (primary, `Upload`, named "Confirm write of 2 settings to mill.ini"): the backup, the verify, the write, the read-back. Busy while it runs. Greyed (bar rule) with the Settings causes and: "A program is running", "Switch LinuxCNC off first" (S10a-C6, Proposal, cautious), "Everything locked".
- **After Confirm** the table returns, re-read; written rows lose their dots and gain "after restart" (19.2). Nothing is announced and nothing names the backup after a success (no success notice): its name was shown before the press, and the connector's `admin.log` line keeps it (rgmg decision 5). Only a failure line names it.
- **Failures** (failure line under the bar, the connector's words first, the table returns with every change kept): "mill.ini changed on the host since the read. Nothing was written; the table shows the new file." (the connector's `Changed`, rgmg decision 5; the rows re-read, the maker's changes kept where the key still exists); "Backup failed: <words>. Nothing was written."; "Backup could not be verified. Nothing was written."; "Not written: <words>. The file is unchanged. Backup: mill.ini.20261214T130500Z.bak" (LinuxCNC's atomic write); "alpha_steps_per_mm reads back 80, sent 80.5. Write stopped. Backup: config.20261214T130500Z.bak" (Smoothie's `config-get` check; the remaining keys are not sent); "config.g reads back different from what was sent. Backup: config.g.20261214T130500Z.bak" (Duet).

### 19.5 States

| State | Table | Bar | State line |
|---|---|---|---|
| File not reachable (S10a-C7; no `ini` at the connector, rgmg decision 6) | no rows | Write absent, Read and Save… greyed "Nothing to save" | `Info` 12 px + "Settings need the Curvyo adapter on the LinuxCNC host" |
| Empty or unreadable file (S10a-C2) | no rows | Read enabled | failure line "mill.ini could not be read: <words>." |
| A program runs, machine on (LinuxCNC) | editable | Write greyed with the cause | |
| Written, not restarted | as 19.2 | | "Takes effect after LinuxCNC restarts" |
| Member | read-only (1.7) | Read, Save… | the member line (1.7) |
| Browser build | as 1.2 | Read and Write greyed "Not available in the browser" | |

### 19.6 Keyboard and names

- **Tab order in the review:** the diff table (one Tab stop, `tabIndex 0`; Up and Down move by line, Page Up and Page Down scroll), Confirm write, Back to the table. On open by key the focus goes to the diff; on Back, to Write.
- Everything else as 1.8. The Points of slice 4c on Duet (S10c-C6: no Second position) wait for a Jog tab on these controllers; nothing to draw in these slices.
