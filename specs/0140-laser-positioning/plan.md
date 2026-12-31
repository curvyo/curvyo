# Plan for "Laser positioning" (0140)

One branch `story/laser-positioning`, one PR, slices built in the order 1, 2, 3a, 4, 3b, 5
(`adrs.md` "Slices: order and cut"). "C<n>" is a criterion of `specification.md`, "P<n>" a decision of
`adrs.md`, "LP<n>" a UX note, "zc4t" the connector ADR. Tick a task when it is built and its tests are green.

## Affected crates

`curvyo-laser-core` (page points, Start with anchor, frame power), `curvyo-document-core` (feature,
labels, `BoxPoint`), `curvyo-editor-wasm` (session: page points, start, crosses, nudge key),
`curvyo-connector-core` and `curvyo-connector-io` (loop, power cap), `curvyo-library-core` (none beyond
profile points built by `3q0n`), `curvyo-app` (frame loop commands), `frontend/` (Output group, crosses,
Frame row). No new crate, no new trait.

## Slice 1: stored points (C9, C10, C13, C15 for points, C16, C17 for them)

- [x] 1.1 `curvyo-laser-core/src/page_points.rs`: `PagePoint { name, at: PointUm }`, the register
      `reference_points`, a reader (names 1 to 64 chars, 100 at most, an unreadable entry is dropped),
      the JSON writer. Unit tests first. (C9, C15, P3, P4)
- [x] 1.2 `curvyo-document-core`: feature `laser.stored_points` v1 `Optional` (registry, `used`), the
      key constant, golden `tests/fixtures/laser_stored_points_v1.curvyo`, a test that the key removed
      opens as before, the commit labels in the three label lists. (C15, P4)
- [x] 1.3 `curvyo-editor-wasm/src/session/output/page_points.rs`: add typed, Store position, rename,
      set here, delete, one undo step each; the view in the output group; the eye as session state;
      the crosses in canvas px (page points; profile points through the work offset, taken as 0 until
      slice 2 holds it). Tests. (C9, C10, C13, C16)
- [x] 1.4 Frontend: Page points block in the Output group (heading row, two-line rows with eye, Set
      here, trash, inline rename, add line), Store position greyed with the Set origin here causes,
      absent in the browser build; the profile list gets Store position and the eye in the Jog tab;
      `PagePointMarks` on the canvas. (C9, C10, C13, LP11 to LP17)
- [x] 1.5 Save and reopen test through the session; checks, docs (`docs/guides/format-features.md` is
      not changed, `specs/README.md` format table row "none: features"). (C15, C17)

Slice 1 notes: the Start picker is slice 2 (it needs `Start::StoredPoint`, P4); the profile points' crosses use
work offset 0 until slice 2 holds the controller's (P3), and slice 2 must revisit "Rename and Set here update the
link in the same undo step". An unreadable entry of the register is dropped on read (no damage count).

## Slice 2: Start from with anchor, offset output and preview (C11, C12, C15 for Start and anchor)

- [x] 2.1 `BoxPoint` (built as `BoxAnchor`, `BoxPoint` is the gradient model's) moves from `curvyo-ui-core` to `curvyo-document-core`, re-exported (own commit). (P4)
- [x] 2.2 `Start::StoredPoint`, the object register shape, the fingerprint link, "Point missing" block
      in `output_settings.rs`; tests and goldens. (C11, C15, P4)
- [x] 2.3 Offset per Start value and origin corner in `job_anchor.rs` / `job_build.rs`; goldens
      `start_stored_point_<corner>.gcode`, `start_anchor_<box point>.gcode`, frame files. (C12, P4)
- [x] 2.4 Session: the work offset from the last status (`work_offset_um`), the point pick, the anchor
      row, the work-area block on the shifted job, crosses and dashed box. (C11, C12, C13, P3)
- [x] 2.5 Frontend: Stored point value, point pick, 3 x 3 anchor row, "Point missing". (LP18 to LP24)

Slice 2 notes: the type is `BoxAnchor` in `curvyo-document-core/src/box_anchor.rs` (`BoxPoint` already names the
gradient model's type), `ReferencePoint` in ui-core is the re-export. `laser-core/src/start_place.rs` holds
`StartRegister` (plain string for the four old values, object otherwise), `PointLink` (fingerprint), `resolve` and
`work_point_of`; the session resolves the link (`output/start_point.rs`) and hands `JobInput.start_point` /
`anchor` to the core. The work offset is session state per profile record (`OutputState.work_offsets`), set by
`set_work_offset` from the paired machine's `status.work_offset` in `OutputGroup.tsx`. The eye state is keyed by
(list, name, position in whole um), so an undone delete, a reorder or a rename never moves an eye (Rename and Set
here carry the eye). The Start register is written whole through `set_process_register`; Rename and Set here of a
page point write the points and the Start link in one step (`set_process_registers`). Open for later slices:
the check "Start point is missing" opens the Start pick, not the point pick; the history names are "Start point"
and "Anchor: <name>" (no point name in the step: the label table is static).

## Slice 3a: the loop at 0 % (C1, C3, C4, C7, C8, C17)

- [x] 3a.1 `curvyo-connector-core`: `SubmitJob.looped`, `.replaces`, `FrameLoopEnd`, `Welcome.frame`,
      `FrameKeep` lease, `machine/frame_loop.rs`; simulator tests (laps, replace at lap end, `M5` last,
      stop paths). Golden messages. (zc4t 1 to 3, 5; C1, C3, C4)
- [x] 3a.2 `curvyo-connector-io` GRBL driver (`LapWritten`, `FrameLap`), fake controller. (zc4t)
- [x] 3a.3 `curvyo-app/src/connector_frame_loop.rs` loop commands. (P2)
- [x] 3a.4 Frontend: Loop toggle, keep-alive, replacement on a changed `frame_bytes`, greyed without
      `Welcome.frame`, absent in the browser. (C1, C7, C8, LP1 to LP7)
- [x] 3a.5 CPU-time test `tests/frame_loop_0140_cpu_time.rs` (C4, P5).

Notes on 3a (Proposal, vetoable at the demo):
- `Welcome.frame.power_cap_permille` was 0 in 3a; 3b raises it to 50 for GRBL and the fake.
- Pause stops every frame (one-shot too) with the laser off, as Stop does (zc4t 3); `frame_0118`'s
  "refused while framing" test lost its Pause row.
- After `FrameLoopEnd` the lease ends: the last lap finishes even when the app closes its connection.
- A replacement refreshes the lease, as a keep does. `FrameKeep`, `FrameLoopEnd` and `replaces`
  take the loop's first id or the id of the lap that runs.
- The holder of a loop is the connection (hub `frame_holder`), not only the client name: a second
  connection of the same app is "Another client holds the frame."
- Only GRBL raises `LapWritten`; Smoothie, LinuxCNC and Duet trace one lap and finish (safe).
- A lap the travel check refuses traces the last good lap again, its status detail names the miss.
- The GRBL loop test runs the simulator at 30 steps per motion: it parses one line per step, a real
  GRBL plans ahead, so 3 steps idle between laps.

## Slice 4: nudging while the frame runs (C5, C6)

- [x] 4.1 `NudgeEvent.fine`, `KeyAction::FrameNudge`, `Session::set_frame_running`, ignored otherwise. (P6)
- [x] 4.2 Frontend wiring of `set_frame_running`, no `preventDefault` when ignored. Tests. (C5, C6)

Notes on 4 (Proposal, vetoable at the demo): the canvas key handler is unchanged (it already forwards Alt and
Ctrl+Alt and prevents the default only for an outcome other than "ignored"); `FrameRow` pushes
`pageFrameRunning(status, sentFrame)` (this app's frame, `Framing`) and clears it on unmount or a page change.
The session also requires a laser page (`active_laser`) and the Select tool with a selection; Shift+Alt+Arrow is
not matched. The nudge announcement now names tenths ("Moved 0.1 mm right."). A text on a path moves along its
carrier by 1 mm or 0.1 mm as with the plain arrow. No hint in the UI (Frage rcy7 A); the design-system row exists.

## Slice 3b: frame power (C2, C15 for the profile field)

- [x] 3b.1 `FramePermille`, profile record format 18 `frame_power_permille`, goldens. (P1)
- [x] 3b.2 Connector: `frame_power.rs`, `M4` after the approach, cap, `RejectReason::FramePower`, both
      guards, tests that no line sets `S` above the cap. (zc4t 4; C2, C3)
- [x] 3b.3 Profile field in the Machines tab after Pulse length, greyed without laser mode; `write_frame_at`
      gets the power; golden frame files at 0 % and at a power. (C2, LP8 to LP10)
- [x] 3b.4 A powered frame runs under the lease of the connection that sent it, once or looped (review of 3a,
      must-fix 3): hub `frame_sender`, core `FrameLoop::once`, app `FrameLoops::start(.., looped)`, frontend
      phase `once` with keep-alives until Framing ends. (zc4t 3; C2, C3)

Notes on 3b (Proposal, vetoable at the demo):
- The cap is `FRAME_POWER_CAP_PERMILLE = 50` in `curvyo-connector-core`; `S` at most `floor($30 × 50 / 1000)`,
  only with `$32=1` read and `$30` known, else a frame with `S` above 0 is `FramePower`. GRBL and the fake
  announce 50 in `Welcome.frame`, every other controller 0.
- The app writes `S = floor(permille × profile max power / 1000)`; a profile max power above the machine's
  `$30` can exceed the connector's cap, which refuses it with the row's alert (no silent clamp).
- With a cap of 0 or no `Welcome.frame` a page whose record has frame power greys Frame: "Frame power needs a
  newer connector" / "No frame power for <controller> yet" (new causes). At 0 % nothing changes anywhere.
- Laser mode off on the page's copy runs the frame at 0 % (LP9); the field greys on the record's Laser mode.
- The field's accessible name is its label "Frame power", as every Machines tab number field; LP8's longer
  name needs a generic accessible-name column in the field view (not built).
- The pty simulator now keeps the parser's spindle and `S` ahead of the planner (GRBL's modal state); before,
  a `G1 S50` behind a queued `M4` read the spindle as off.
- Tests that used record format 18 as "newer" now use 19.

## Slice 5: fixture adoption (C14)

- [x] 5.1 "Use as reference point" on a pin and a grid row, copy into the page or the profile list. Core
      `curvyo-laser-core/src/fixture_point.rs` (page mm to work µm, work plus offset to machine mm) and
      `Lattice::origin`; session `fixtures/reference_point.rs` (offers, the command); frontend
      `UseAsPointButton.tsx`. (C14, P3, LP25, LP26)
- [x] 5.2 Golden job output for Start = a profile point under a known and under an unknown work offset, and
      the notice's text and rule moved into laser-core so a golden can pin them
      (`tests/profile_point_0140.rs`). (C12, C17, P3)

Notes on slice 5 (Proposal, vetoable at the demo):
- The offers are their own call (`fixture_point_offers_json`, a map by fixture id), not a field of the
  Fixtures view, so the shared view fixtures and a view before and after a reopen on another computer stay
  the same.
- Only a **pin** (its first centre, column 1 and row 1) and a **grid** (its Origin through the page grid's
  corner and the Padding) offer the button; a screw does not (LP25 names pin and grid).
- A **profile** point is `work + the last reported work offset` in machine mm (0 without one, no notice,
  LP26); its Z is empty. The profile list is a library write as the Jog tab's own points are, so it has no
  undo step; only the page list takes the step "Use as reference point".
- A job fixture adds to the page list; a fixture of a machine set adds to the profile list only while the
  set is editable here. On a CNC page nothing is offered (0140 is the laser's).
- The page's frame (origin corner and size) is the one Start uses, so a copy lands where Set origin here
  would store the same head position.

## Validation

Core first: unit tests beside the code, goldens in `tests/fixtures/`, CPU-time tests for budgets. After
each slice: `cargo fmt`, clippy, nextest of the touched crates, the frontend gate, `scripts/check_docs.py`.
