# ADR zc4t: A looping frame and frame power in the connector

**Status:** Proposed 2026-12-30 (architect). Not `needs-customer` by the playbook's list, but
decision 4 changes accepted behaviour (`0118` criterion 9, adrs F3: "a frame can never fire"), so
under `CLAUDE.md` §3 it rests on the customer's answer to Frage pj7n (default A: at most 5 % of
max). If the customer says no to frame power, decision 4 is dropped and nothing else changes.
Asked by [`specs/0140-laser-positioning`](../../specs/0140-laser-positioning/specification.md)
criteria 1 to 4, 7 and 8. Amends `specs/0118-machine-control/adrs.md` F3, F4 and F6 and
[ADR e7py](e7py-open-connector-protocol.md) (an additive `Welcome` field before minors exist).
Amended 2026-12-31 after the architect review of slice 3a: decisions 1, 3 and 5 and the
Consequences follow the built code (the lease through the last lap and over every powered frame,
the connection as holder, `looped` per controller); the decisions themselves stand. Amended
again 2026-12-31 after the final review of the branch: decisions 1, 3 and 4 and the Consequences
name the built constant, check, holder and stop.
**Protocol 2 ([ADR r7rs](r7rs-several-machines-on-one-connector.md), 2026-12-31):** the capability this ADR calls
`Welcome.frame` is `frame` of the machine's entry in `Machines`, because the controller belongs to one machine;
`FrameKeep` and `FrameLoopEnd` name their machine, and slot, lease and holder are each machine's own.
Follows the held jog of `0118` adrs J8 and the keep-alive of
[ADR sznq](sznq-jog-points-work-zeros-and-machine-moves.md) decision 4 (`MovePath`).

## Context

- A frame is one `SubmitJob { kind: Frame }` in its own slot (`machine/frame.rs`, `FrameRun`,
  state `Framing`). `curvyo-app/src/connector_frame.rs` sends it over a **fresh connection that
  closes after `JobAccepted`**, so the connector cannot tell whether the app is still there.
- `frame_text::check` allows `G21 G90 G91 G17 M5 M9` and `G1 X Y F S0`. The GRBL driver checks
  again (`grbl/frame.rs`) and checks the travel before the first byte.
- A GRBL stream is finished when the buffer is drained **and** a later report says `Idle`
  (`finished_at_report`). If the job machine started the next lap on `JobFinished`, the head
  would stop at every lap end.
- Stop while framing is a feed hold and a soft reset (`stop_frame`). `Pause` while framing is
  answered `WrongState` (`frame_refuses`).
- `fire_test.rs` (ADR p4a3) is the model for power outside a job. The job machine refuses when
  laser mode is off or unknown (`StateFacts`). The driver refuses when `$32` is not 1 or `S` is
  above `$30` (`WireFacts`).
- The minors of e7py are not built: `Hello` and `Welcome` have no `minor`. Additions so far are
  optional `Welcome` fields (`formats`, `cloud`, `log_heads`) and `UnknownType`.

Options for the loop:
- **A. The connector loops; the GRBL driver adds the next lap when the current lap's last line
  is written; the loop lives on keep-alives over a held connection (chosen).** The planner never
  runs dry, so there is no pause between laps. A frozen or closed app stops the loop.
- **B. The app sends a new frame per lap.** Lost: a lap takes a few seconds, and a round trip
  plus a GRBL `Idle` per lap stops the head at every lap. A lost app is noticed only at a lap end.
- **C. The connector repeats on `JobFinished`.** Lost: the head stops at each lap end (it waits
  for `Idle`), which criterion 1 forbids.

Options for the power cap:
- **A. A constant in `curvyo-connector-core`, as a share of the controller's `$30`, checked by
  the job machine and again by the driver (chosen).** The app's value can never raise it.
- **B. A connector option in `connector.toml`.** Lost: it is a speculative option (`CLAUDE.md`
  §5). Another answer to Frage pj7n changes the constant.
- **C. The app's profile field only.** Lost: criterion 2 says "whatever the app sends".

## Decision

1. **Wire additions (all optional, all golden in `tests/golden_messages.rs`).**
   - `SubmitJob.looped: bool`: default false, left out when false, kind `Frame` only. A job of
     kind `Job` with `looped` or `replaces` is answered `Error { Malformed }` (not a
     `JobRejected`).
   - `SubmitJob.replaces: Option<Uuid>`: a frame for the running looped frame. It is taken only
     from the same peer, on the same connection, while that frame runs. Otherwise it is refused
     `Busy`. A second replacement before the lap end overwrites the first, so the last one wins.
   - New client messages `FrameKeep { job_id }` (the keep-alive) and `FrameLoopEnd { job_id }`
     (the toggle is released: finish the lap, then end).
   - `replaces`, `FrameKeep` and `FrameLoopEnd` name the loop by its first id; the id of the lap
     that runs (a replacement's) is taken too. Sender and connection are checked either way.
   - `Welcome.frame: Option<FrameTakes { looped: bool, power_cap_permille: u16 }>`: absent from
     an older connector. `looped` is true only for a controller that loops (GRBL and the fake
     controller, decision 5); Smoothie, LinuxCNC and Duet send false. `power_cap_permille` is 50
     for a controller that loops (GRBL and the fake) and 0 for any other (`FrameTakes::of`); a cap
     of 0 means laser-off frames only, and the app greys Frame power. The announced cap does not
     depend on `$32` or `$30`: those decide at submit, with `FramePower`.
   - `RejectReason::FramePower`: the frame's `S` is above the cap, laser mode is off or unknown,
     or `$30` is unknown. Only a client that read `Welcome.frame` sends a powered frame, so only
     such a client sees this reason.
   - When the e7py minors are built, these fields become one minor. A dated note is added to e7py.
2. **Old and new together.**
   - A new app with an old connector (no `Welcome.frame`): the app never sends `looped`,
     `replaces` or `FrameKeep`. An old connector would ignore an unknown field and frame once
     without saying so. The Loop toggle is greyed with the cause "Update the connector to loop"
     (wording: UX). Frames go out at 0 % and are byte-identical to today. If a powered frame did
     reach an old connector, it would be refused `NotAFrame`, so the system fails closed.
   - An old app with a new connector: it sends only `S0` frames without the new fields, which
     behave exactly as today.
3. **The loop lives in the job machine and on keep-alives.**
   - `FrameRun` gains `looped: Option<FrameLoop>`, which holds the deadline, `next` (the newest
     replacement), `prior` (the lap before a replacement) and `ending`. A powered frame that runs
     once is a `FrameLoop::once`, ending from the start. A new module `machine/frame_loop.rs`
     holds the lap end, the lease and the replacement.
   - The lease is `FRAME_LOOP_LEASE = 1 s`, and the app's webview keeps it alive every 250 ms
     **(Proposal)**. As with J8, Rust sends no keep-alive of its own.
   - `on_clock` checks the deadline. A late keep-alive, or the close of the loop's connection,
     is the **frame stop** (`stop_frame`: hold, reset, `M5`, `M9`). It never waits for the lap.
   - The lease holds until the stream ends: through the last lap after `FrameLoopEnd` too (the
     app keeps sending keep-alives until the state leaves `Framing`, then closes). From slice 3b
     every frame with `S` above 0, looped or not, runs over a held connection under the lease;
     0 % frames that run once keep today's fresh connection and have none.
   - A replacement renews the lease, at its `SubmitJob`, at each of its chunks and when it is
     whole, so a long transfer that holds the app's keep-alives back does not stop the loop.
   - The holder of a loop is the **connection** that started it (the hub's frame holder), not
     the client name: a second connection of the same app is answered "Another client holds the
     frame." The hub keeps the holder as the connection with the leased frame's id and drops it
     once that id is no longer the slot's leased frame. A loop's `SubmitJob` claims it; a
     powered frame that runs once is claimed by its own `SubmitJob` or chunk, under the same
     lock, in the message that made it the leased frame. Another connection's refused frame
     never claims it.
   - `Pause` while `Framing` becomes the frame stop instead of `WrongState` (criterion 3), for
     every frame, once or looped. `Stop`, quit and a closed window reach the same path, because
     the connection closes.
   - Access (`access.rs`, its role-by-mode table and test): `FrameKeep`, `FrameLoopEnd` and a
     `SubmitJob` with `replaces` are taken only from the loop's own peer on its connection; from
     anyone else they are answered `WrongState` and change nothing. A looped `SubmitJob` has the
     access of a frame today (a member's waits for the owner, `0118` F5).
   - The confirmation (`--require-local-start`, a member under configured mode, `0118`
     criterion 12) is asked once, at the loop's start. A replacement from the same peer skips it.
     It has passed the word list, the cap and the travel check (criterion 8, Proposal).
4. **Frame power: the exact rule (Frage pj7n, default A).**
   - `frame_power::FRAME_POWER_CAP_PERMILLE = 50`. The highest frame `S` is
     `floor($30 × 50 / 1000)` (`frame_power::frame_s_cap`). Both guards run
     `frame_power::check_frame_power`, which uses `frame_text::check_with`; `check_in` is
     unchanged. At a cap of `None` or 0, a frame passes exactly when today's list passes it, and
     any `M4`, even at `S0`, is refused `FramePower`. Every frame with an `M4` runs under the
     lease.
   - With a cap above 0, a frame may hold one `M4`, after its first `G1`. That first move, the
     approach, keeps `S0`. After the `M4`, each `G1` carries `S` from 0 up to the cap. The text's
     last spindle word is `M5`. No `M3` is allowed. A spindle frame (`check_spindle`) is unchanged.
   - The job machine computes the cap from `ControllerFacts.s_max` and only while laser mode
     was reported on (`laser_read`, not `laser_off`, not `laser_unknown`); otherwise a powered
     frame is refused `FramePower`. The GRBL driver checks again with `$30` and `$32=1` exactly as
     read (grblHAL's `$32=2` is lathe mode), and names the cause in its refusal.
   - `M4` means the beam is off at standstill only with `$32=1`, which is why laser mode is a
     condition.
   - Every end of a frame leaves the laser off. A normal end runs the lap's own `M5`. A stop is a hold and
     a reset, then the driver writes `M5` and `M9` (`SAFETY`).
5. **Seamless laps in the driver.**
   - `ControllerCommand::Frame` gains `looped`. In a looped stream, once the lap's last line is
     **written**, the driver raises `Event::LapWritten` and does not wait for `Idle`.
   - The job machine answers with `ControllerCommand::FrameLap { job_id }`. The job is the
     replacement if there is one (it becomes `Status.frame_id`), otherwise the same frame. The
     hub passes `machine.frame_job()` as it does for `Frame` (F6).
   - The driver checks the words and the travel again, then appends the lap's lines to the same
     stream. Laser-mode GRBL does not stop at `M4`, `M5` or `S`, so the laps blend.
   - If the replacement misses the travel, the driver repeats the last good lap and raises
     `Event::LapRefused { detail }`. The machine keeps the old frame, drops `next` and shows the
     detail ("Outside the travel by 12 mm") in `Status.detail` while it stays `Framing`.
   - After `FrameLoopEnd`, the next `LapWritten` gets no `FrameLap`. The stream then ends as a
     one-shot frame does (`Idle`, `JobFinished`, `end_frame`).
   - Only the GRBL driver (`grbl/frame_lap.rs`) and `fake_controller.rs` raise `LapWritten` and
     take `FrameLap`; the driver does the laps, `virtual_grbl` is unchanged. Smoothie, LinuxCNC
     and Duet announce `looped: false` and frame once.
   - The driver drops the lines GRBL already answered when it appends a lap, so a long loop holds
     about two laps of lines.

## Consequences

- One mechanism, the existing frame slot, carries both the one-shot frame and the loop. A
  one-shot frame at 0 % keeps today's fresh connection and has no lease; a frame with `S` above
  0 runs over a held connection under the lease until its stream ends (decision 3).
- The app holds one loop connection per profile in `connector_frame_loop.rs`, as `connector_jog.rs`
  holds the jog. It also keeps a latest-wins slot for replacements, so a frame older than the
  last change is never sent after a newer one is ready (criterion 4).
- Frames with power above 0 depend on the controller's `$30` and `$32` being read. Smoothie and
  Marlin rows write no frame at all. A profile whose `S` maximum is above the controller's `$30`
  is refused `FramePower` at submit (`specs/0140` adrs P1).
- Not solved: a replacement that `--require-local-start` would otherwise confirm moves the box
  without a new press. It stays inside the travel and at most at the cap (criterion 8, Proposal).
- Tests: goldens for every new message and field; connector-core simulator tests for the lease,
  a late keep-alive, a closed connection, Pause, `FrameLoopEnd`, a replacement at the lap end, a
  refused replacement, and "`M5` is the last spindle word" (criterion 3); word-list tests at a cap
  of 0 and of 50 ‰, including `S` above the cap and `M4` before the first `G1`.
