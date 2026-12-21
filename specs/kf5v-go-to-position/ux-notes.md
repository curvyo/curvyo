# UX notes: Go to position (`kf5v`)

ux-engineer, 2026-12-20. Covers the one slice. Where `specification.md` and [adrs.md](adrs.md) disagree, these notes follow `adrs.md`, which was checked against the code at `77dcfad06`. Everything marked **(Proposal)** is vetoable at the demo.

Checked against the built `frontend/src/components/machinePane/JogTab.tsx` (the Move section, failure line, footer and Stop), `JogPad.tsx` (cross, Z column, readout), `StepBlock.tsx` (Step and Speed, clamp lines), `PointsSection.tsx`, and `specs/3q0n-machine-setup-and-jog/ux-notes.md` sections 0.6, 6 and 7, in particular 6.4 (pad), 6.5 (footer), 7.6 (axis line), 7.9 (Go to point) and 7.10 (greyed causes). Also checked: `docs/design-system.md` "Interaction conventions" and "Hidden, not disabled".

Rules applied: no hint text, no notice after a success, no dialog, nothing moves Stop or the pad, no popping section (the row is always there), English.

## 1. Place

The row is one **Go to row** inside the **Move** section, directly under the pad and step block. It sits above the Move section's failure line. It is always in the tree while the Jog tab is.

```
Move   Not homed                         [Home] [Unlock]
┌cross┐ ┌Z┐   Step strip · Step · Speed
└─────┘ └─┘   clamp lines
X 120.00 Y 85.50 Z −2.00                       readout (as built)
[X        mm] [Y        mm] [Z        mm]  [⇢ Go to]      the Go to row
failure line (only on a failure)
```

- **Nothing above it moves.** The pad, the step block and the readout keep their places. The Points section moves down once, permanently, by the row's 32 px plus the 8 px gap. That move happens when this ships, not on a press. Stop stays in the footer.
- **Why here.** The row sits right under the readout, so the typed numbers and the current numbers read in one glance, in the same work coordinates. It is not in the Points section, because typed positions are not stored (spec Out of scope).
- **No second row.** The row has three fields and one button. It fits (section 2), so it needs no expander.
- **Height at 900 px.** The Move section stays fully visible (`3q0n` 6.2): about 280 px tall from 440 px of pane width, about 390 px under it.

## 2. The row

One 32 px line, `role="group"`, with `aria-label="Go to position"`. Left to right:

| Control | Look | Name |
|---|---|---|
| **X** field | `EntryField`, label "X" inside at the left (`FIELD_FRAME_LABEL`), **no unit inside** (the name says millimetres, and the readout above carries none), right-aligned, 88 px | "X work position, millimetres" |
| **Y** field | the same, 4 px after X | "Y work position, millimetres" |
| **Z** field | the same, 4 px after Y; **only where the pad has a Z column** (a CNC, or a laser with `motorised_z`, `3q0n` S4-C9) | "Z work position, millimetres" |
| **Go to** | 8 px after the last field; secondary bar button, Lucide `Navigation` 16 px (the Points list's Go to glyph) + "Go to" | name "Go to position", tooltip "Go to position" |

- **Width.**
  - Measured from `StepBlock`'s Step field (112 px holds "Step", "1.000" and "mm"): an 88 px field with the inside "X" and no unit leaves about 60 px of text, which holds "−120.000". With an inside "mm" it would leave about 40 px, too little, so the unit is not inside.
  - From 440 px of pane width: 3 × 88 + 8 + 8 + 72 = 352 px.
  - Under 440 px: Go to shows its glyph only (28 x 28; name and tooltip unchanged), so 3 × 88 + 8 + 8 + 28 = 308 px. That fits the 320 px inside the Move section at 360 px. The fields never shrink.
  - A value longer than the field ("−1234.567890") scrolls inside it, as in every `EntryField`.
  - A laser without Z has two fields.
- **Not prefilled; empty by default** (Frage 4r3x A, an empty axis stays). There is no placeholder. A field prefilled with the current position would be a snapshot that goes stale with the next jog, and Go would then send the head back. A placeholder with the position would read like a value. The readout directly above shows where the head is.
- **The typed values stay** after a Go to, a Stop and a tab switch. They are kept per machine in the session and dropped on reload (criterion 17, session state). So the maker can change one axis and go again **(Proposal)**. To make an axis stay, empty its field. There is no Clear button.

## 3. Numbers

- Work coordinates in **millimetres**, as the readout and every Jog tab field (criterion 3). Neither the document unit nor inch is used.
- **Accepted:** any finite number, negative included ("-3", "−3", "12.5"; the decimal separator is `EntryField`'s). An empty field is valid and means "stay".
- **Shown after a commit** with 3 decimals and the minus as U+2212 ("−3.000"), as the Points list. The value sent is the typed one, not the rounded display.
- **These fields get their own messages.** `StepBlock`'s `MESSAGES` refuse everything but positive numbers, and these fields must not. Text that is not a finite number is refused in the field with **"Not a number"** (criterion 11); a comma ("1,5") and typed units ("5 mm") are refused the same way, as in Step and Speed. The field keeps its previous value, and nothing is sent.

## 4. Go to, Enter and the guard

- **One press starts it,** as Go to point does (`3q0n` 7.9). It is not armed. A typed target is deliberate, and Stop is always one press away in the footer.
- **Enter** in any field commits that field and presses Go to (criterion 2; the `3q0n` 7.6 axis line and 7.7 Add point do the same). **Tab** moves between fields and never sends. **Escape** in a field reverts its uncommitted edit (`EntryField`); with nothing to revert, it follows `3q0n` 0.6.
- **What moves:** only the typed axes. An axis equal to the current one within 0.01 mm is dropped (ADR notes GP3). The leg order is GP3's: Z up first, Z down last. The feed is the Speed field of the step block (GP6). The clamp lines already under Speed ("Speed clamped to $110 = 5,000 mm/min", "Z speed clamped to $112 = 1,000 mm/min") are the ones that apply. The row adds no clamp line of its own.
- **No queue:** a press while a Go to runs does nothing (criterion 12), and neither does Enter.

## 5. Greyed causes and refusals

The Go to button is greyed by the bar rule: `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and as description. The first cause that applies wins. The words are those of `3q0n` 7.10 and the connector (GP4):

1. The connection causes (`jogCause`): "Not paired", "Connection lost", "No controller found". In the browser build: "Not available in the browser".
2. A controller kind without paths: "Not for <name> yet" (Smoothieware, Duet, LinuxCNC). A plotter has no Machine pane.
3. "A job is running": Running, Paused, Receiving, AwaitingLocalStart. This also covers **the tool-change hold** (GP4 `ChangeHold`, as `3q0n` 7.10).
4. "Homing", "Framing", "Focus point", "Pulse", "Jogging", "Going to <name>" (a Points Go to), "Going to position" (this row's own motion, see section 6).
5. "Alarm" (the Jog tab's own word, `jogCause`); "Sending" (Receiving) and "Testing" (no status read yet) and "Not connected" are the Jog tab's words too, in that order after the connection causes. "The machine is in Alarm" is not used. "Controller state: Door." (and Check, Sleep) in the connector's words.
6. "No position from the machine": no status, or a status without both positions (GP2).
7. **"Nothing typed"**: every field is empty (criterion 2) **(Proposal** wording).
8. **"Home first"**: `$22=1` and not homed since connect (`3q0n` S4c-C12). The Move heading's "Not homed" already says the state.
9. **"Already there"**: every typed axis is within 0.01 mm of the current position, so there is no leg (GP3) **(Proposal)**.
10. **Outside the travel** (only when homed and the travel is known, GP4 step 6): see the line below.

- **Typed-value refusals are shown next to the fields**, as the spec asks. A refusal that comes from what was typed ("Not a number", outside the travel) shows in the row. A refusal that comes from the machine's state greys the button, as every motion control of the tab does. The footer's state line already says the state.
- **Outside the travel.**
  - The field of the first axis outside (in the order X, Y, Z) gets the invalid look (`--field-invalid` frame, `aria-invalid`).
  - One 12 px line under the row, `--field-invalid`, `TriangleAlert` 12 px, not live: **"X 520.000 is outside the travel, −120.000 to 280.000 mm"** **(Proposal)**. The field and the Go to button are described by it, and the button is greyed with the same words.
  - **The range is in work coordinates of the active system.** It is the machine travel box converted with the same offset as the target (GP2: `machine − (machine_position − position)`), so it compares with the typed number. On GRBL the machine range is usually −400 to 0, which next to a typed work X would mislead.
  - The line leaves when the field changes, or when the offset or travel changes so that the target fits.
- **Connector refusal at the press** (when the client had no read of the travel, or the state changed in between): the Move section's failure line (`role="alert"`, the built slot): **"Go to position stopped: <the connector's or controller's words>."**, the pattern of `3q0n` 7.9. It stays until the next motion press.

## 6. While it moves, and Stop

- **The row:** the Go to button is held (`HELD` look, `aria-busy`, glyph `LoaderCircle` `motion-safe:animate-spin`, label unchanged). The fields are `aria-readonly` and keep the target, so the target stays visible next to the readout, which counts towards it.
- **The footer state line** gets the segment of `3q0n` 7.9 in this row's words:
  - "Going to position · Z up" while a Z leg rises;
  - "Going to position" while X and Y move;
  - "Going to position · Z down" while the last leg lowers Z (**Proposal**, the word pair of "Z up").
  - A laser shows "Going to position" only, unless it has a motorised Z.
- **Others greyed:** the pad, Home, Unlock, every Points Go to, Set, Make active and Clear are greyed with "Going to position" (`3q0n` 7.10's "Going to <name>").
- **The polite region** (6.5) says "Going to position" once at the start and the state after it, never per leg.
- **Canvas: not built.** The head ring and the dashed `--editor-accent` line to the target, as Go to point draws them (`3q0n` 7.13), are not part of the story; no criterion names them. Listed under Later in the specification.
- **Stop:** the footer's Stop (or the Operations Stop) ends it with `0x85`. No further leg is sent (GP5) and nothing is queued. The row returns to its plain look, the head stays where it stopped, and the readout shows where. A Stop by the maker shows no failure line.
- **Lost connection, missing keep-alive, an alarm or a controller error during the move:** the failure line "Go to position stopped: <words>." (`role="alert"`).
- **Arrival:** nothing is shown (criterion 13). The button returns, and the readout shows the typed numbers.

## 7. Laser and mill

| Machine | Fields | Leg order |
|---|---|---|
| CNC | X, Y, Z | Z up first, Z down last (GP3) |
| Laser with `motorised_z` | X, Y, Z | the same (GP3) |
| Laser without Z | X, Y | one XY leg |

The laser or spindle is off for the whole motion (criterion 7). The row says nothing about it.

## 8. Keyboard, focus and `aria`

- **Tab order in the Jog tab** (`3q0n` 6.8, extended): body region, Home, Unlock, the pad, the step strip, Step, Speed, **X, Y, Z, Go to**, then Probe, Points, Devices, and the footer's Stop.
- **Focus:** a mouse press on Go to keeps the focus on it. The Jog tab's mouse presses keep the focus in the pane (`3q0n` 0.6). After Enter in a field, the focus stays in the field. Nothing moves the focus when the move ends.
- **Armed keyboard** (`3q0n` slice 5): the arrow keys in these fields edit text and never jog (D17). A gamepad or a key never presses Go to.
- **Names:** the row group is "Go to position". The fields are "X work position, millimetres" and so on. The button is "Go to position", with `aria-describedby` on the refusal line while one shows. Greyed causes are the button's description. During the move, `aria-busy` is set on the button.
- **No shortcut.**

## 9. Every text

- **Labels:** "X", "Y", "Z", "Go to".
- **Names and tooltips:** "Go to position", "X work position, millimetres", "Y work position, millimetres", "Z work position, millimetres".
- **Field refusal:** "Not a number".
- **Refusal line:** "<Axis> <typed> is outside the travel, <min> to <max> mm".
- **Greyed causes:** the list of section 5. New among them are "Nothing typed", "Already there" and "Going to position".
- **Footer segments:** "Going to position · Z up", "Going to position", "Going to position · Z down".
- **Live region:** "Going to position".
- **Failure line:** "Go to position stopped: <words>."

## 10. For the product owner and the architect

1. **Criterion 9's wording.** Settled 2026-12-20: the range is shown in work coordinates, converted with the GP2 offset (section 5), not as `$130` machine travel "0 to 400 mm". The client computes it from the travel box and the work offset it already has (`adrs.md` GP4); the connector's answer is unchanged.
2. **The spec's "Needs" line** ("the fields show the work position and are empty by default") reads as both. These notes take empty, not prefilled, with no placeholder; the readout above shows the position.
3. **"Already there" and "Nothing typed"** are new greyed causes, from GP3's "nothing to move gives no leg".
4. **Criterion 8** follows GP4's state list. "Framing", "Focus point" and "Pulse" use the Jog tab's existing words.

## 11. Design-system rows (land with the build)

- **"Keyboard shortcuts established so far":** no new key. Enter in a Go to field presses Go to, like the axis line.
- **A new row, "Go to position (`kf5v`)",** with sections 1 to 6 in short.

## 12. Implementer and tester checklist

- `position_legs` (GP3) and the travel conversion for the refusal line live in Rust. The wasm view gives the row's enabling, the cause, the refusal line and the invalid axis. TS only lays out.
- `EntryField` needs to accept an empty commit for these fields ("stay"), and they need their own messages (section 3).
- **Browser check on the virtual GRBL:**
  1. Type X 50, Tab, Y 30, Enter. The readout ends at X 50.00 Y 30.00. The footer reads "Going to position" during the move.
  2. With Z at −2, type Z 5 and Go to. The footer reads "· Z up" first.
  3. Type Z −3 with X and Y far away. Z moves last, and "· Z down" shows.
  4. Type X 99999 while homed. The refusal line shows, and Go to is greyed with the same words.
  5. Press Stop during a two-leg move. No second leg is sent.
  6. Use a pane 360 px wide. The row is on one line, Go to shows its glyph only, and "−120.000" is shown unclipped in each field.
