# ADRs for laser positioning (frame loop, frame power, stored points, start with anchor)

Architect, 2026-12-30. Everything here is a **(Proposal)** unless it quotes an ADR, a criterion or
a customer answer. One branch `story/laser-positioning`, one PR (customer, 2026-12-30).

## New ADR

| ADR | Decides for this feature (one line) | Slice |
|---|---|---|
| [zc4t](../../docs/adr/zc4t-looping-frame-and-frame-power-in-the-connector.md) | The loop runs in the connector's frame slot on a held connection with `FrameKeep` (1 s lease); `SubmitJob.looped`, `.replaces`, `FrameLoopEnd`, `Welcome.frame`, `RejectReason::FramePower`; seamless laps: the GRBL driver appends the next lap once the last line is written (`LapWritten` → `FrameLap`); Pause, a late keep-alive or a closed connection is the frame stop; frame power capped at `floor($30 × 50 ‰)`, `M4` after the approach move only, `$32=1` and `$30` known, checked by the job machine and again by the driver; amends `0118` F3, F4, F6 and e7py | 3a, 3b |

## ADRs this feature builds on (unchanged)

| ADR | What it decides here |
|---|---|
| [dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md) | The page points and the new Start shape are one feature with a level (P4); `format_version` stays |
| [0065](../../docs/adr/0065-laser-output-settings-and-air-assist.md) | The page's output registers `x.curvyo.laser.*`; a value this build cannot read is damage, and a damaged Start blocks |
| [sznq](../../docs/adr/sznq-jog-points-work-zeros-and-machine-moves.md) | Profile points are machine millimetres and Go to is `$J=G53`; Store position on the profile list is the built "Set from here" |
| [e7py](../../docs/adr/e7py-open-connector-protocol.md) | Additions stay optional; zc4t adds a dated note |
| [p4a3](../../docs/adr/p4a3-axis-calibration-and-laser-power-tests.md) | The model for power outside a job: laser mode and `$30` checked twice |
| [zy8h](../../docs/adr/zy8h-laser-dialects-are-table-rows.md) | Frame power exists only for rows whose `S` scale is `Controller` (`$30`) |

## Decisions

**P1. Frame power (criterion 2; zc4t decision 4; Frage pj7n default A).**
- The rule is in zc4t. The default must stay "cannot fire": 0 % writes today's bytes (golden
  unchanged), and the connector refuses every `S` above 0 unless laser mode is on and `$30` is
  known.
- The profile field is `FramePermille` (`bounded_integer!` in `curvyo-laser-core/src/machine_profile.rs`,
  0 to 50, default 0, as `PulsePermille`).
- It is **record-only**. Record format 18 in `machine_profile_file.rs`, key
  `frame_power_permille`. A record is written as 18 only when frame power is above 0 (otherwise
  as 17 or below, as the writer already picks the lowest format that holds the content), and the
  key in an older record is damaged. So a synced profile (`0116`) without frame power stays
  readable on an older device. It is not in the page's profile copy
  (`machine_profile_copy.rs`), just as the profile points are not. That leaves no project-file
  feature, and criterion 15 already says "in the profile record". The session passes it to
  `write_frame(format, job, shape, power)` from the record it holds.
- `S = floor(permille × s_max / 1000)` with the profile's `S` max. If that is above the
  controller's cap, the frame is refused `FramePower`, and the Frame row names it (wording: UX).
- A test in `curvyo-app` (it depends on both crates) keeps `FramePermille::MAX` equal to
  `FRAME_POWER_CAP_PERMILLE`.
- Files: `curvyo-connector-core/src/frame_text.rs`, `machine/frame.rs`, `message/{mod,reason}.rs`,
  `curvyo-connector-io/src/grbl/frame.rs`, `curvyo-laser-core/src/{machine_profile,machine_profile_file}.rs`,
  `job_write_frame.rs`, `curvyo-editor-wasm/src/session/output/frame.rs`.
- As built (2026-12-31): `write_frame` keeps its three arguments (0 %) and `write_frame_at` takes the
  power; the shared check is `curvyo-connector-core/src/frame_power.rs` (`check_frame_power`,
  `frame_s_cap`), used by the job machine and the GRBL driver; the field sits in the Machines tab
  (`session/machines/fields.rs`, LP8). A frame with power runs under the lease of the connection that
  sent it, once or looped (`FrameLoop::once`, the hub's `frame_holder` keyed by the frame's id and
  claimed in `Hub::handle_message_on`, app `FrameLoops::start(.., looped)`). Every frame with an
  `M4` counts as powered, at `S0` too, and at a cap of `None` or 0 an `M4` is refused `FramePower`.
- The powered list takes `M4` only after the laser-off approach move (`check_with` refuses an `M4`
  before the first `G1`): that is intended, "M4 only after the approach move", so the head never
  travels lit to the frame's start.

**P2. The loop (criteria 1, 3, 4, 7, 8; zc4t decisions 1 to 3, 5).**
- `curvyo-app/src/connector_frame.rs` keeps the one-shot path at 0 %. For a loop (and from slice
  3b for every frame with power above 0) `curvyo-app/src/connector_frame_loop.rs` holds one
  connection per profile, as `connector_jog.rs` does. Its commands are `frame_loop_start`,
  `frame_loop_replace` (a latest-wins slot), `frame_loop_keep`, `frame_loop_end` (the release;
  the connection stays open and kept alive through the last lap) and `frame_loop_close` (once
  the state leaves Framing, or as the stop when the footer leaves).
- The frontend (`frameControls.ts`) sends the keep-alive every 250 ms while the loop runs. After
  every document version change it calls `frame_bytes`, and sends a replacement only when the
  bytes differ. A page cause ("Outside the work area") sends nothing, so the connector keeps the
  last good frame (LP5).
- Old and new connector: see zc4t decision 2. The Loop toggle stays present and is greyed with a
  cause when `Welcome.frame` is absent. This amends LP3 "never greyed", and the wording is UX's.
- Files: `curvyo-connector-core/src/machine/{frame,frame_loop,mod}.rs` (`frame_loop.rs` new),
  `message/mod.rs`, `access.rs`, `curvyo-connector-io/src/grbl/{frame,controller/job}.rs`,
  `grbl/frame_lap.rs`, `grbl/stream.rs`, `hub/frame_loop.rs`, `hub/setup.rs`, `fake_controller.rs`,
  `curvyo-app/src/connector_frame_loop.rs`, `frontend/src/lib/frameControls.ts`,
  `frontend/src/hooks/useFrameLoop.ts`, `FrameRow.tsx`. `virtual_grbl` is unchanged (zc4t
  decision 5 as amended).

**P3. Coordinate spaces (criteria 9 to 13).** Three spaces and one rule each.
- **Profile points: machine millimetres** (`MachineMm`, as built). Go to uses `G53`.
- **The user origin: job-file (work) coordinates**, as `0118` O6 and Frage 341 A decided.
- **Page points: also job-file coordinates, not machine millimetres.** Store position on the
  page list stores exactly what Set origin here stores (`Status.position`, `WPos`, rounded by
  `head_position_um`). Reasons:
  - The page list holds the user origin as its first row (Frage wfxe A, LP16). One list should
    have one space.
  - The page has no Go to, so nothing needs machine coordinates.
  - A start from a page point is then exactly the built User origin path, with the point in
    place of `user_origin_um`.

  The data type is a new `PagePoint { name, at: PointUm }` in `curvyo-laser-core`, not
  `ReferencePoint`, because units are newtypes (§5). The row component is the shared one. This
  departs from the spec's Words line and from UX LP13 ("machine position"). While the controller
  has no work offset, both give the same numbers.
- **A profile point used as a start:** `job = machine − WCO`. The WCO is the one in the last
  `Status` of this profile's connector, held in the session (not saved) and passed into
  `MachineInput` as `work_offset_um`. With no status, for example on Export without a connector,
  it is taken as 0, and a Notice line beside the pick says so ("Work offset unknown, taken as
  0"; wording: UX). This is the weakest point of P3: it is right for the machines Curvyo leaves
  without an offset.
  - This is exact, because the controller applies the same offset to the file.
  - The spec's extra owner confirmation is **dropped**. The W9 Notice "Work offset on the
    controller: X, Y" stays beside the pick, as built.
  - A change of WCO re-plans the job, as a change of the Start pick does.
  - Not solved: a WCO changed by another program between Send and Start moves the job. Every job
    has this risk (O6).
- **The two spaces disagree** only while the reported WCO is not 0. The conversion above is the
  only place they meet. The canvas crosses (criterion 13) use the same conversion.

**P4. The Start choice, the anchor and the point link in the file (criteria 11, 12, 15).**
- `Start` gains `StoredPoint`. The anchor is a nine-value type. The type of the typed move
  (`curvyo-ui-core/src/reference_point.rs`) moves to `curvyo-document-core` as `BoxAnchor` (built
  under that name, the module doc says why; planned as `BoxPoint`), and
  `ui-core` re-exports it under its old name. This is one behaviour-preserving commit, so
  `laser-core` does not depend on `ui-core` and there is no second copy.
- **Register shape.**
  - The four old values without an anchor stay the plain string, so old files are byte-identical.
  - Stored point, or any start with an anchor, is written as an object:
    `{"start": "<spelling>", "anchor": "<box point>", "point": {"list": "profile"|"page", "name": "...", "at_um": [x, y]}}`.
    `point` is there only for `stored_point`, and `anchor` only when one is pressed.
  - An older build reads the object as a damaged Start, so it blocks the output ("Start is
    damaged", `0029` 4 e) and burns nothing in the wrong place. An anchor on User origin or Head
    position would otherwise make an older build burn at its default corner. The object shape is
    what keeps the level `Optional` (`format-features.md` step 1).
- **Page points:** the new register `x.curvyo.laser.reference_points`, a list of
  `{"name", "at_um": [x, y]}`, at most 100 entries, names as `reference_points.rs` checks them.
  An older build ignores it and keeps it (passthrough).
- **The point link is a fingerprint, not an index.** `ReferencePoint` has no id, names repeat,
  and an `id` would break older builds' `deny_unknown_fields`. The planner uses the first point
  in the named list whose name and position, rounded to whole µm (the explicit tolerance), equal
  the link. Otherwise the Start reads **"Point missing"** and blocks, as a damaged Start does.
  This covers a delete, a rename elsewhere and a re-stored point. The session's own Rename and
  Set here of a page point update the link in the same undo step. A re-stored profile point needs
  a new pick.
- **The feature:** `laser.stored_points`, `v: 1`, `Level::Optional`. `used` is true when a laser
  page holds a non-empty `reference_points` register or an object-form Start. Golden
  `curvyo-document-core/tests/fixtures/laser_stored_points_v1.curvyo`, with a test that the key
  removed opens it as before (Machine origin, no points).
- **The anchor offset** (`curvyo-laser-core/src/output_settings.rs`, the O5 shift
  `shift = U - A`) depends on the Start value:
  - User origin: `A` is the pressed box point, and the origin corner when none is pressed.
  - Stored point: `U` is the point (P3), and `A` is the pressed box point or the origin corner.
  - Head position: `home = A`, the pressed box point or the first point when none is pressed. The
    relative job and its frame start and end there.
  - Machine origin: no anchor (LP21's rule).

  Goldens: `start_stored_point_<corner>.gcode` and `start_anchor_<box point>.gcode`, plus the
  frame files of each.

**P5. Re-plan budget (criterion 4): 100 ms is confirmed, for a defined page.**
- `0029` 12 a already builds 1,000 Cut items of 20 nodes in 100 ms from a cold plan cache, and
  a move of 500 objects commits in about 12 ms (`move_placement_cpu_time.rs`).
- The budget covers one Alt+Arrow key event, through the nudge commit, to `frame_bytes`
  (Rectangle and Rubber band), on a page of 1,000 Cut items of 20 nodes with a warm plan cache.
  It is asserted in release, thread CPU, through `cpu_time_of`.
- Engrave and fill pages are not bound by it. Their replacement simply arrives a lap later.
- Test: `curvyo-editor-wasm/tests/frame_loop_0140_cpu_time.rs`. It moves to `--profile nightly`
  only if it runs 10 s or more (`docs/guides/test-suite.md`).

**P6. Nudging while a frame runs (criteria 5, 6).**
- The frontend owns the connector status and pushes the state into the session with one setter,
  `Session::set_frame_running(bool)`. It calls the setter where it calls `set_frame_head`, so the
  state is true only while this page's frame (`Status.frame_id`) is `Framing`.
- The key table in `curvyo-editor-wasm/src/session/keys.rs` gets `KeyAction::FrameNudge(arrow)`,
  matched only for Alt+Arrow with that state set.
  - Otherwise the result is `KeyOutcome::Ignored`, so there is no `preventDefault` (criterion 6).
  - Focus is the frontend's: the canvas handler only sees canvas keys.
- `curvyo_ui_core::NudgeEvent` gains `fine: bool` (Ctrl, which is Cmd on macOS). The step is
  0.1 mm with `fine` and 1 mm without, in document mm.
- Undo coalescing reuses the built `NudgeRun` and its `CONTINUATION_WINDOW_MS = 600`. One rule for
  every nudge, where criterion 5 and UX say 400 ms. A held key is one step.
- In a loop the change reaches the connector through P2. A one-shot frame is not changed.

**P7. `CLAUDE.md` §5 and §6 check.**
- No new crate, trait or generic. The loop is enum variants (`ControllerCommand::FrameLap`,
  `Event::LapWritten`, `Event::LapRefused`). `fake_controller.rs` is the existing second
  `Controller`.
- `curvyo-connector-core` stays pure. The lease uses the `now` that `on_clock` is given, with no
  clock or thread of its own. It still builds for wasm32.
- Units:
  - `FramePermille` (laser-core).
  - `S` as `u32` controller units, as `fire_test.rs` keeps them.
  - `PointUm` for page points and the WCO, and `MachineMm` for profile points.
  - One conversion function, `work_point_of(MachineMm, MachineMm, wco) -> PointUm`, rounds
    explicitly; the fixture origin goes through `work_point_of_page(&Frame, Point)` and back
    with `machine_mm_of_work(work, wco) -> (MachineMm, MachineMm)`.
- Sizes: `frame_text.rs` is at 444 lines, so the power rules go into `frame_power.rs`.
  `machine/frame.rs` (280) gets `frame_loop.rs` beside it. Each module's doc comment says its one
  job.
- Risk: the frame word list is a safety surface. Both guards (machine and driver) run the same
  `frame_power::check_frame_power` with the cap, so they cannot drift; `check_in` is unchanged.

## Slices: order and cut (one PR)

- **1 Stored points** (criteria 9, 10, 13, 15, 16): the page register, `PagePoint`, the feature
  and its golden, the crosses.
- **2 Start from with anchor** (criteria 11, 12): the `BoxPoint` move first, as its own commit.
  Then `Start::StoredPoint`, the object register, the link, the offset and the goldens.
- **3a The loop at 0 %** (criteria 1, 3, 4, 7, 8): zc4t decisions 1 to 3 and 5, without power.
  It changes no safety property.
- **4 Nudging** (criteria 5, 6). It needs only 3a.
- **3b Frame power** (criterion 2 and the profile field), last of the frame work, so that
  Frage pj7n has the longest time. If the customer says no, it is dropped cleanly.
- **5 Fixture adoption** (criterion 14). The fixture origin is in job-file coordinates: it is
  copied as it is into the page list, and as `job + WCO` (P3, the inverse) into the profile
  list. Drop it on Frage 282 no.

Order: 1, 2, 3a, 4, 3b, 5 **(Proposal)**; the spec's slice numbers are kept.

## For the product owner and the UX engineer (no criterion is impossible)

- Criterion 12 / Words: page points are in job-file coordinates (P3), and the owner confirmation
  is replaced by the exact conversion. LP13's "machine position" for the page list reads "the
  head's position".
- Criterion 5 and the UX keyboard row: 600 ms (the built window), not 400 ms.
- LP3: Loop is greyed with a cause on a connector without `Welcome.frame` (P2).
