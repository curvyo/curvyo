# Laser positioning: a looping frame with fine nudging, and stored zero and reference points as the job's start

Status: Ready (2026-12-30; open customer questions wfxe, mkjm, pj7n, rcy7 run on their defaults)
Priority: Should
Origin: Customer (2026-11-19, translated): (12) the laser boundary run (frame) gets a loop mode with a toggle button so the laser keeps tracing the outline continuously to position the work, and the object can be nudged finely meanwhile; (13) store a zero point or several reference points and use them as the start origin of a job. Customer, 2026-12-30: "Do 0140, everything one after another together in one PR": all slices below are built consecutively on one branch (`story/laser-positioning`) and shipped as ONE PR. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker placing a part on a sheet I want the laser to keep drawing the job's outline with its red dot while I nudge the part on screen in small steps, and to store the points of my jig or my sheet corner on the machine, so that I place by eye in a few seconds and a repeat job starts exactly where the last one did.

**What other tools do.** LightBurn: Frame (one run) and a "Continuous" frame option in its Frame control that repeats until stopped (name not re-checked); Start From: Absolute Coords, User Origin, Current Position, with a nine-point Job Origin and "Set Origin" (not re-checked). LaserGRBL: a frame button. We do better: the loop re-sends the box when the part is nudged, so what the laser draws always matches the screen, and the stored points are named and kept per machine.

## What exists today (checked 2026-12-30; 0140 builds on it and adds no second mechanism)

- **Connector, position, frame protocol** (`0064`, `0127`): Done. `curvyo-connector-core/src/machine/frame.rs` runs a frame in its own slot beside the held job (`JobKind::Frame`, state `Framing`); `curvyo-connector-core/src/frame_text.rs` accepts only a closed word list (`G21 G90 G91 G17 M5 M9`, `G1` with `X Y F` and **`S0`**): a frame can never fire. `Status` carries machine position and work offset (`0118` criterion 14).
- **Frame once** (`0118` slice 2b, Done): button **Frame** with the pick Rectangle / Rubber band, `curvyo-editor-wasm/src/session/output/frame.rs` (`frame_bytes`, head ring), `curvyo-laser-core` `build_frame_job` / `write_frame` (follows the page's Start pick), `curvyo-app/src/connector_frame.rs`, `frontend/src/components/panel/FrameRow.tsx`, `frontend/src/lib/frameControls.ts`. Laser always off (`M5`, `S0`, feed 3,000 mm/min capped at `$110`/`$111`); a member's frame waits for an owner under configured mode (`0118` criterion 12). **No loop, no frame power, no nudge.**
- **Jog, Home, Set origin here, Focus point** (`0118` 2a, 2c, 2d, `3q0n`): Done. Jog tab, `curvyo-app/src/connector_jog.rs`. So "a jog panel in the app" is no longer out of scope; it exists.
- **Start pick** (`0029` criterion 38, `0118` 29 to 33): four values Machine origin, Head position, Home then machine origin, **User origin**, in the page's laser registers (`curvyo-laser-core/src/output_settings.rs`: `start`, `user_origin_um`); the job, the Toolpath view, the frame and the work-area block (`0029` 4 b, "3 items lie outside the 400 x 300 mm bed by 12 mm.") follow it; canvas cross `frontend/src/components/UserOriginMarks.tsx`. The user origin is the job box's corner at the profile's origin corner; **no nine-position anchor yet** (`0118` 31 names it as 0140's).
- **Profile reference points** (`3q0n` slice 4c, Done, PR #685): `curvyo-library-core/src/reference_points.rs` (`ReferencePoint` name, X, Y, optional Z in machine mm, 100 at most), kept in the machine profile record and synced with it; list, Add (typed or Set from here), Rename, Delete (armed trash), **Go to** in the Jog tab (`curvyo-editor-wasm/src/session/machine_pane/points.rs`, `frontend/src/components/machinePane/PointsSection.tsx`, `PointRow.tsx`; `3q0n` S4c-C13 says "one list, one implementation"). 0140 criterion 9 is therefore **built for the profile** and only the page list, the pickers and the canvas marks are new.
- **Not there:** frame power and a frame loop (nothing in `curvyo-library-core` or `curvyo-laser-core`), page reference points, Store position as a page button, Alt+Arrow. "Require a local start" exists as a **connector** option (`--require-local-start`, `curvyo-connector-core/src/access.rs`, state `AwaitingLocalStart`), not as a profile field.
- **Other "reference" things, not 0140's:** the job's **Reference marks** (`x0k2-continue-job`, register `reference_marks`, two crosses burnt on the workpiece to re-find it after an interruption) and **registration marks** (`0121` print and cut). They locate the workpiece; stored points locate the job on the bed. Names: the UI says "Reference points" for 0140 and "Marks" for those (Proposal).

## Words

- **Frame:** the machine runs the outline of the job (`0118` 2b); today once and laser off.
- **Loop:** the frame repeats until stopped (a toggle button).
- **Frame power:** the laser power during a frame, a percent of the profile's max power, default 0 % (laser off, as today).
- **Reference point:** a named point on the bed. Profile points are in **machine millimetres** as the Jog tab keeps them (`3q0n`); **page points are in job-file (work) coordinates, like the user origin** (`adrs.md` P3, **Proposal**; the same numbers while the controller has no work offset). A point called "Zero" is a normal point by name (no special kind).
- **Start from:** the page's Start pick (`0029` 38, `0118` 30) plus an anchor. the pick's values today are Machine origin, Head position, "Home, then machine origin" and User origin (the UI never says "Absolute" or "Current position"); Frage 283 A's "Absolute" is Machine origin, "current head position" is Head position, and "From a stored point" is the new value **Stored point**. User origin (`0118`) stays; see Frage wfxe.
- **Anchor:** the corner, edge middle or centre of the job's box that is placed on the point.

## Acceptance criteria

Frame loop (idea 12; needs a paired connector and a laser page with a job; the browser build has none).

1. Given a laser page with a job and a paired connector, then the Frame row (`0118` 2b) has a toggle **Loop** beside **Frame** (symbol only, pressed state, name "Loop"). Off: Frame runs the outline once as in `0118`. On: Frame traces the pick's shape (Rectangle or Rubber band) again and again without a pause between laps until Stop, until the toggle is released (the run ends at the current corner after finishing the lap **(Proposal)**) or until the connection is lost. Loop is greyed with a cause on a connector that does not announce the frame capability (an older connector) **(Proposal; `adrs.md` P2, ADR zc4t)**. The loop lives in the connector (an additive frame message or flag; the app does not re-send per lap, because a lap of a few seconds leaves no time for a round trip) **(Proposal; the architect decides)**.
2. Given a frame at any time, then the laser is on only at the profile's **Frame power** (new machine profile field, a percent of max power in 0.1 % steps, default 0 %, GRBL profiles with laser mode on only, greyed with the cause "Laser mode is off" otherwise, as the Focus pulse fields of `0118` 35 a) **(Proposal: at most 5 % of max, enforced by the connector, whatever the app sends; Frage pj7n)**. At 0 % the frame is exactly today's (`M5`, `S0`). Above 0 % the frame uses `M4` (dynamic power: zero at standstill, so a stop never leaves a burning spot) at the frame feed, and the connector's word list (`frame_text.rs`) allows `M4` and `S` up to the cap only, for frames only; every other motion command keeps `0118` criterion 9 (laser off). A job's own power and speed are never used. Tests: golden frame files at 0 % and at a power, and a fake-connector test that no frame line sets `S` above the cap and that a frame with `S` above it is refused.
3. Given Stop, Pause, a lost connection, a closed window or a quit, then the laser is off and the loop stops: the frame stop of `0118` criterion 10 (hold, reset, banner, `M5`, `M9`; works from a fresh connection, `0064` criterion 6); no `M4` stays on after any end of a frame, a test with the simulator asserts `M5` is the last spindle word.
4. Given the loop running, when the maker changes the job (moves, nudges, scales or rotates items, changes the Start pick, the anchor or the frame shape), then the page plans the new frame and the connector switches to it at the end of the current lap without leaving the loop; the head is never stopped or reset to switch. The planning from the change to the bytes takes at most 100 ms of thread CPU time on a page with 1,000 items **(Proposal; measured by the CPU-time test rule of CLAUDE.md section 5)**; no frame older than the last change is sent after a newer one is ready. Given a replacement that leaves the work area or the travel, then the loop keeps tracing the last good frame and the Frame row shows "Outside the work area" (`0118` 25, 334).
5. Given a frame running (state `Framing`, once or looped) on a laser page, then **Alt+Arrow nudges the selection by 1 mm and Ctrl+Alt+Arrow by 0.1 mm** (Frage 284 A: not general object nudging), in the page's document millimetres, as the typed move (`0047`) does. A nudge is one undo step per key press, coalesced into one step when keys repeat within the existing 600 ms window of the built nudge **(Proposal; was 400 ms)**. In a loop the frame follows (criterion 4); a one-shot frame that already runs is not changed, press Frame again **(Proposal)**. The plain arrows keep the steps of `0044` (1 mm, Shift 10 mm).
6. Given no frame is running, or the canvas is not focused (a text field, the Layers list and the Jog pad keep their own Alt+Arrow and arrow keys: `0050` reorder, `0022`, `3q0n` slice 5 keyboard jog), then Alt+Arrow and Ctrl+Alt+Arrow do nothing and are not consumed (no `preventDefault`).
   **Key conflict check (rechecked 2026-12-30):** `docs/design-system.md` row "Nudge" (Arrow 1 mm, Shift+Arrow 10 mm, "Ctrl, Cmd, Alt: ignored") and "Nudge nodes" have no Alt or Ctrl+Alt entry. Alt+Arrow exists only as list-focus reorder (Layers, Job list, Palette grid, Adjustment steps, tool and pass lists: rows 2425 to 2428 and the Materials lists), never with the canvas focused, and keyboard jog needs the armed Jog pad with focus on it. `0060` uses Ctrl+Alt as a snapping bypass during a pointer gesture only. This slice adds one row to the nudge table, active only while a frame runs, canvas focused, with `preventDefault` only then. Alt+Left and Alt+Right are browser history in a plain browser; the desktop webviews (WebKitGTK, WebView2, WKWebView) the loop needs are checked at build as `0050` does (else `Shift+Alt+` on that platform).
7. Given a browser build (no connector), then the Loop toggle is absent (hidden, not disabled), as Frame is ("Needs the desktop app").
8. Given the loop, then it is safe by default: Frame power 0 %; a connector with `--require-local-start` or a member's frame under configured mode (`0118` criterion 12) asks for the confirmation once for the loop's start, and the replaced frames of criterion 4 keep it (they are inside the work area and the travel, and at most the power cap) **(Proposal)**; a Loop press never skips a confirmation Frame would need.

Stored points (idea 13; the page parts need no connector).

9. Given a machine profile, then it has the list **Reference points** (name, X and Y in mm, optional Z; Add typed, Rename, Delete with the armed trash, 100 at most; no reorder in either list, the customer asked for none **(Proposal)**) **already built in the Jog tab by `3q0n` slice 4c; this story adds no second list** and only links it: the Start picker (criterion 11) and the fixture button (criterion 14) use it. **Page points (Frage 282 C):** a laser page has a list of its own points of the same kind, kept in the page's laser data and not synced, with the same rows and the same component, shown **in the Output group** under the Start pick (not beside the profile points in the Jog tab) **(Proposal)**, in work coordinates; the picker offers both lists, profile points first, each marked "Profile" or "Page". **Each list has its own Store position** (criterion 10): the Jog tab's adds to the profile list (as built), the Output group's to the page list.
10. Given a paired connector that reports its position (`0118` 14), then **Store position** adds the head's current position as a point named "Point <n>" to the list it sits in; the maker jogs the head with the Jog tab (`0118`, `3q0n`) or the machine's own panel and presses it. Without a connector, and under the greyed causes of "Set origin here" (`0118` W40: moving, alarm, no position), the button is absent or greyed with the cause.
11. Given the page's Start pick (`0029` 38, `0118` 30), then it gains the value **Stored point** with a picker (criterion 9) and a **nine-position anchor** row (3 x 3, symbol buttons, the pressed one is the corner, edge middle or centre of the job's box that is placed on the point). With no anchor pressed every Start value keeps today's behaviour (Machine origin: none; Head position: the job's first point under the head; User origin: the corner at the profile's origin corner). The anchor row applies to Stored point, User origin and Head position; it is **hidden** for Machine origin and "Home, then machine origin" **(Proposal)**. A stored point that was deleted leaves the Start pick on "Point missing" and blocks the output like a damaged Start (`0029` 4 e) instead of guessing.
12. Given Start = Stored point (or an anchor), then the output's coordinates are shifted so that the anchor of the job's box sits on the point, exactly as `0118` criterion 31 does for the user origin (no `G10`, `G92` or `G54` written); the Toolpath view and the dashed burn box show the job at that place; the frame follows (`0118` 24); the work-area check measures the shifted job and **blocks** when any part leaves the bed ("3 items lie outside the 400 x 300 mm bed by 12 mm.", `0029` 4 b), **replacing the earlier "permit over refuse" text of this criterion** (Frage mkjm). A **profile** point is in machine millimetres and the job file in work coordinates: used as a start it becomes machine minus the last work offset the profile's connector reported (`job = machine - WCO`, exact because the controller applies the same offset); with no reported offset (for example Export without a connector) 0 is assumed and a notice beside the pick says so; a changed offset re-plans the job; the existing settings warning (`0118` W9) stays. **A page point is used as it is.** The owner confirmation earlier proposed here is dropped **(Proposal; `adrs.md` P3)**.
13. Given the page's work area on the canvas (`0093`, `0102`), then each stored point shows as a small cross with its name at its position on the bed, hidden by default and shown by an eye in the list (the look of `UserOriginMarks.tsx`); the origin marker of `0102` stays the profile's origin.
14. Given a fixture pin or the grid origin of a fixture (`0102`, `0113`), then **(Proposal; Frage 282, delete this criterion if the customer says no)** a button on the fixture row **Use as reference point** adds a plain copy of the fixture's origin to the page list (for a job fixture) or the profile list (for a machine set's fixture); it is a copy, not a link.
15. Given save and reopen, then the page's points, the Start choice, the chosen point and the anchor are in the page's laser data, and the profile's Frame power with the profile's points in the profile record; a file without them opens as before (Machine origin, no points, Frame power 0 %). **The project file changes by a format feature with a level, never by `format_version`** (ADR dqvc, `docs/guides/format-features.md`): the page points and the anchor are `Optional` data (an older build ignores them; a Start value it does not know already blocks the output as "Start is damaged", `0029` 4 e) **(Proposal; the architect sets the level)**, `used` is true only when the document holds them, with a golden `tests/fixtures/..._v1.curvyo` and a test that the key removed opens it.
16. Given `R-SYS-007`, then no point data leaves the machine except through the sync of the maker's own profile (`0116`; page points are not synced) and the paired connector; the connector sees a frame and a start position, never the names.
17. Given the tests, then each criterion above is covered: core (frame word list, power cap, loop and replacement in `curvyo-connector-core` with the simulator), `curvyo-laser-core` (anchor and offset per Start value and origin corner, golden G-code and frame files), the session (page points, picker, Store position, the blocked start), the frontend (Loop, the anchor row, the keys, the browser build) and the migration golden of criterion 15.

## Out of scope

- Camera alignment, automatic edge or origin finding, rotary and multi-axis setups, auto-focus.
- A jog panel (exists: `0118`, `3q0n`), a "Go to point" button (exists in the Jog tab: `3q0n` slice 4c).
- Writing `G10`, `G92` or `G54` to the controller from a stored point (`0118` Frage 312 A stands; the controller's own work zeros are `3q0n`'s).
- Frame shapes other than Rectangle and Rubber band (`0118` 23), a rotated box.
- Frame power above the cap of Frage pj7n; a fire button; a pulse (`0118` 35 only).
- Remote machine safety beyond `0064` (CONN-SAFETY) and `0128` configured mode.
- The job's Reference marks (`x0k2`) and registration marks (`0121`): unchanged.

## Slices

One branch `story/laser-positioning`, one PR (customer, 2026-12-30), built in this order 1, 2, 3a, 4, 3b, 5 **(Proposal)**; each slice ends with the tester's acceptance tests, the commits of all slices stay in the one PR and each can be tried at the demo as listed.

1. **Stored points (criteria 9, 10, 13, 15 and 16 for points; 17 for them).** Try: on a laser page the Output group shows a Page points list (Add typed, Store position with a connected or fake connector, Rename, Delete), the Start pick's picker lists profile and page points, crosses with names on the canvas behind an eye, save and reopen. The profile list is the Jog tab's (built).
2. **Start from with anchor, offset output and preview (criteria 11, 12, 15 for the Start choice and anchor).** Try: pick Stored point and an anchor; the Toolpath view and the dashed box move, the G-code is shifted, the work-area block names the overflow, Frame (once) traces the shifted box. Needs slice 1.
3a. **The loop at 0 % (criteria 1, 3, 4, 7, 8, 17).** Try with `curvyo-connector-server --fake-controller` or the pty simulator: Loop toggle, the frame repeats, changing the job switches the frame at the end of the lap, Stop ends it; greyed on a connector without the frame capability. Changes no safety property.
4. **Nudging while the frame runs (criteria 5 and 6).** Try: with the loop running, Alt+Arrow and Ctrl+Alt+Arrow move the selection and the frame follows; with no frame nothing happens. Needs 3a.
3b. **Frame power (criterion 2, 15 for the profile field).** The profile field and the connector's cap; rests on Frage pj7n and can be dropped cleanly if the customer says no.
5. **Fixture adoption (criterion 14).** Try: "Use as reference point" on a fixture row adds a copy to the list. Drop it if Frage 282 is answered no.

## Decisions

Customer, 2026-11-19:

- **Frage 282 (REF-STORE): C.** Both: reference points in the machine profile (all pages of that laser, synced with `0116`) and per page (criterion 9).
- **Frage 283 (REF-START): A.** Absolute, From a stored point and From the current head position, with the nine-position anchor (criterion 11).
- **Frage 284 (FRAME-NUDGE): A, narrowed.** Alt+Arrow, but only while the preview framing or rubber-band frame is running, not general object nudging. Default step 1 mm; 0.1 mm with Ctrl+Alt+Arrow (criteria 5 and 6).

Customer, 2026-12-30: all of `0140` in one PR, slices one after another.

Open, running on their defaults (none blocks; answers are in "Open customer questions"): **Frage wfxe** (USER-ORIGIN-LIST, default A), **Frage mkjm** (START-OUTSIDE, default A), **Frage pj7n** (FRAME-POWER-CAP, default A), **Frage rcy7** (FRAME-NUDGE-HINT, default A: no hint).

## Still open before Ready

Nothing blocks Ready: `adrs.md` (with ADR zc4t) and `ux-notes.md` exist (2026-12-30) and the customer questions below run on their defaults. The two lines below are what those documents settle, kept for the record.

- `adrs.md` (architect): where the loop and the replacement of a frame live in the connector and the message they need (additive, golden messages, protocol version rule), the frame word list with `M4` and the power cap, the profile record field for Frame power, the conversion of a machine-coordinate point to job coordinates with a work offset (criterion 12), the format feature name and level (criterion 15), the 100 ms planning budget (criterion 4).
- `ux-notes.md` (ux-engineer): the Loop toggle in the Frame row, the page points list and Store position in the Output group, the picker and the 3 x 3 anchor row, the point crosses and the eye, the Frame power field in the profile, the fixture button.
- Customer questions below (each has a default already written into the criteria as **(Proposal)**; none blocks).

## Open customer questions

Frage wfxe (USER-ORIGIN-LIST): What happens to the page's one "User origin" of `0118` now that pages get a list of points?
- **A** It stays as it is (the Start value User origin, set by Set origin here) and shows as the first, fixed row of the page list; "Stored point" is a second Start value. No migration, no file change for old pages.
- **B** It becomes an ordinary page point named "User origin" and the Start value User origin goes away; old files are converted when opened and saved.
- **C** Both stay separate forever.
Recommendation **A** (nothing the customer accepted changes). Default if unanswered: **A**.

Frage mkjm (START-OUTSIDE): A start from a stored point that puts part of the job outside the work area:
- **A** Blocks the output with the existing message "3 items lie outside the 400 x 300 mm bed by 12 mm." (as `0029` 4 b and `0118` 31 built).
- **B** Warns only; the job still runs or exports, the machine's own limits stop it (the 2026-11-19 draft wording).
- **C** Blocks Start and Frame but still allows Export.
Recommendation **A** (one rule everywhere). Default if unanswered: **A**.

Frage rcy7 (FRAME-NUDGE-HINT): Should the app show that Alt+Arrow nudges while a frame runs?
- **A** No hint; the keyboard map lists the keys.
- **B** A muted line "Alt+Arrow nudges" under the Frame row while a frame runs.
- **C** The keys in the Loop tooltip.
Recommendation **A**. Default if unanswered: **A**.

Frage pj7n (FRAME-POWER-CAP): How strong may the laser be during a frame (the red dot)? You set the value per machine; the cap is a hard limit in the connector.
- **A** At most 5 % of max power (like the focus pulse), default 0 % (off).
- **B** At most 10 %.
- **C** No cap above what you type (up to 100 %).
Recommendation **A**. Default if unanswered: **A**.

## UX notes

`ux-notes.md` (done 2026-12-30).

## Links

Requirements: R-MFG-LASER-006 (frame loop and nudging), R-MFG-LASER-007 (stored points); R-MFG-LASER-003, R-MFG-011
Depends on (all Done): `0064` (protocol, position, frame), `0029` (output, Start pick), `0118` (Frame, Jog, user origin; slices 2b to 2d), `3q0n` (Jog tab, profile reference points), `0093`, `0039`
Related: `0102`, `0113`, `0015` (rulers and origin: the document origin, not the machine's), `0044`, `0116`, `0050`, `x0k2` (Reference marks), `0121`
PR: none yet (one PR for all slices, branch `story/laser-positioning`)
