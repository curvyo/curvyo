# UX notes: Machine setup and jog (`3q0n`)

Status: Draft (screen spikes, round 2, ux-engineer, 2026-12-13). Everything marked **(Proposal)** is vetoable at the demo.

The spikes in `spikes/` are throwaway static mock screens: one self-contained HTML file and one 1440 x 900 PNG each. They are not product code. They use the real tokens, sizes and Lucide glyphs, and the layout of the running dev build.

**Light only.** The app has no dark theme (`docs/design-system.md` line 11).

Rules applied throughout: no hint labels, no success notices, nothing opens by itself, operations are tools, deletes are inline, a full bar gets a second row, permit over refuse. No new token or colour. The assistant's questions are content (one line each), not hints.

## 0. The machine pane: three tabs (customer, 2026-12-13)

- **Where it opens:** the machine body's 28 px toggle (`SlidersHorizontal`) opens the canvas area's side pane for this machine. It is a new pane kind with split, divider, Full view and Close. Default width is 488 px **(Proposal)**.
- **Tabs:** the header holds a segmented tab strip **Set up | Jog | Settings**, styled like the font preview's Fonts | Glyphs | Info, followed by the machine and controller name.
- **What a tab shows:** switching tabs replaces the body. The settings, which are rarely changed, are out of sight on Set up and Jog.
- **Tab memory (Proposal):** the pane remembers the last tab on this computer. The first open shows Set up while the profile has never been set up, and Jog after that.
- **Decided, Frage p712:** the assistant's entry is a tab of this pane. There is no separate button in the machine body; the round 1 `ListChecks` button is gone.

## 1. Settings tab (`01-settings`, `01b-settings-scrolled`)

- **Bar:** Read, Write n, Load, Save (an owner's bar; a member sees Read and Save only, section 2).
- **Footer:** "Read at 14:05 · 74 settings · 2 changed".
- **Failure line:** one `role="alert"` line with the controller's words. There is no success line.
- **Groups:** all open, never collapsed, no chevrons, one scroll. Each group heading is a plain 12 px section heading with its count and a divider above.
- **Sticky heading (Proposal):** the heading of the group under the top edge stays pinned with a soft shadow (`01b`, "Motors and steps"), so a row is never shown without its group name.
- **Group order:**
  1. Motion
  2. Limits and homing
  3. Travel
  4. Spindle and laser
  5. Motors and steps
  6. Directions and inputs
  7. Status report
  8. Program (Curvyo's own lines, slice 3)
  9. Other $ settings (raw rows named "Unknown $n")
- **Rows:** name in words, then `$n` as secondary text, then the value with its unit.
  - Booleans are On/Off toggle buttons; masks are an X/Y/Z pressed strip.
  - A changed row shows a dot and a one-press revert.
  - A failed row keeps the invalid border.
- Open: should a focused field show its range, or only its validation message?

## 2. Locks and roles on the Settings tab (`02a-locks-owner`, `02c-locks-everything`, `02b-member`)

Customer, 2026-12-13: only an owner changes anything about the machine, and a member never changes anything. Locks protect what was set up at the connector against accidental change from Curvyo. They are not aimed at members.

- **Where locks are set:** only at the connector with `curvyoctl settings lock` / `unlock`. The app can neither lock nor unlock; lifting is only at the connector's host (`curvyoctl settings unlock` on it, or `connector.toml`). There are no lock toggles in rows or headings, and no lock actions in the bar or in a second bar row. **(Decided by the customer 2026-12-13, Frage 4v2s B; `cdqt` moot.)**
- **Owner, some rows locked (`02a`):**
  - A locked row shows its value as plain text (no field frame) with a muted lock glyph at the row's end, so it stays readable and is clearly not editable.
  - Unlocked rows stay editable.
  - Section headings count the locked rows, e.g. "6 · 6 locked".
  - One state line under the bar names the place to lift the locks: "12 locked at the connector workshop-pi · curvyoctl settings unlock".
  - Write counts only unlocked changed rows ("Write 1"). Load marks locked rows "locked, not changed".
- **Owner, everything locked (`02c`):**
  - Every row is plain text with the lock glyph, and Write is greyed.
  - The state line reads "Everything locked at the connector workshop-pi · curvyoctl settings unlock".
- **Member (`02b`):**
  - Every value is readable and none is editable. Locked rows still show their glyph, so the member sees what is protected.
  - The bar shows only Read and Save (a file of the values). There is no Write and no Load.
  - One state line: "Only an owner changes machine settings."
- **Frage 4v2s (answered by the customer 2026-12-13: B, in `specification.md`):** a lock is set at the connector (`curvyoctl` as an owner, remote allowed, or `connector.toml`), lifting needs local access to the host; `cdqt` is closed (a member changes nothing).

## 3. Jog tab (`03a-jog-cnc`, `03b-jog-laser`, `03c-jog-points-edit`)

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

## 4. Gamepad and keyboard on the Jog tab (`04a-jog-device-disarmed`, `04b-jog-device-armed`)

- **Frage a9kf (decided by the customer, 2026-12-13: B): one Arm toggle per device**, at the end of that device's 40 px row.
  - The row shows an icon, the name and a state line: "connected", "not found", "pad focused".
  - Pressed, the toggle reads "Armed".
  - A device that is not found keeps its row muted, with its Arm greyed.
- **Armed outline:** whenever **any** device is armed, the Move section gets a 2 px `--armed-accent` outline, and the pane footer says "Armed".
- **Idle disarm, per device:** each device counts its own 10 idle minutes. In the last minute its state line reads "Armed · disarms in 0:48".
- **Device lost:** a failure line names the device: "Xbox Wireless Controller lost at 14:21. Jog stopped and disarmed." Only that device disarms.
- **Mapping:** a closed disclosure row under each device (deadzone, sticks, buttons), kept on this computer.

## 5. Tool-change guide (`05-tool-change-guide`, unchanged)

- **Where:** the guide lives in the Operations tab, not in the machine pane, so the new tabs do not touch it.
- **Rows:** each step is marked Automatic or You.
  - Automatic rows quote the controller's report.
  - You rows say "confirmed", never "Done". Spindle stopped and motors hold are always You rows; motors hold quotes `$1`.
- **Continue:** greyed until the last You row is confirmed.
- **Implementer check:** grblHAL's `A:` field must be verified before any row relies on it.

## 6. ATC sequence (`06-atc-sequence`, unchanged)

- **Where:** a "Tool change" pane with a top-view plan, opened from the guide's `Route` toggle.
- **Legs:**
  - Solid legs are moves Curvyo writes. Dashed legs are "Controller does this (as configured)".
  - The route bends around the clamps' keep-outs at safe Z.
- **Leg check:** a warning, never a block. The spike shows "Leg 8 passes Fixture 5 at safe Z 40, below its height 45."
- **Frage 5ap8 (answered by the customer 2026-12-13: A):** the plan view is its own "Tool change" pane.
  - A: its own pane kind (as drawn).
  - B: a Plan mode of the 3D preview.
  - Recommendation and default: A.

## 7. Set up tab: the assistant (`07a` to `07f`)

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

## 8. Calibrate axes (`08-calibrate-axis`): on the Set up tab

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
