# ADRs for kf5v (go to position)

Architect, 2026-12-20. Short dated notes, no new ADR file: no new crate, no new dependency, **no protocol change**, no
project `format_version` change. Everything here is a **(Proposal)** unless it quotes an ADR, a criterion or a
customer answer (Frage 4r3x A). The spec is [specification.md](specification.md); the code was read on `main` at
`77dcfad06`.

## ADRs this feature uses

| ADR | What it decides for this feature (one line) | Used for |
|---|---|---|
| [sznq](../../docs/adr/sznq-jog-points-work-zeros-and-machine-moves.md) | `MovePath` of `$J=G90 G53` legs, checked by `check_path`, held like a jog; Go to position is one more client of it | the message |
| [3yy1](../../docs/adr/3yy1-jog-pad-in-the-machine-pane-with-typed-step-and-speed.md) | The Jog tab's typed Speed and its clamp words (`jog_entry`) | the feed |
| [e7py](../../docs/adr/e7py-open-connector-protocol.md) | Not used: nothing is added to the protocol | |

## What the code does today (answers to "Not verified")

- **Jog lines.**
  - A pad jog is `$J=G91 G21 <axis><d> F<f>` (`curvyo-connector-io/src/grbl/jog/write.rs:194`).
  - The focus move is `$J=G90 G21 X.. Y..` (`grbl/focus.rs:35`).
  - `MovePath` writes `$J=G90 G53 G21 X.. Y.. Z.. F..` in machine coordinates, one leg in GRBL's buffer at a time. The
    next leg goes out only after a report shows the head at the leg's end; any other report ends the path with
    `0x85` and no further line (`grbl/path.rs`).
  - `M5` and `M9` go out before the first motion byte unless the spindle is already off (`laser_off_first`).
  - The feed is capped at the slowest maximum rate of the moving axes (`leg_feed`).
- **Travel box.** `TravelBox` in `curvyo-connector-core/src/jog.rs` covers X Y and Z when `$132` is known.
  `check_path` (`move_path.rs`) refuses in this order:
  1. a malformed path;
  2. `HomeRequired` (`$22=1` and not homed since identification);
  3. `OutsideTravel`, only when homed and the travel is known.

  It never clamps. Unhomed with homing off, or with the travel unknown, the controller's soft limits decide.
- **States.** `MovePath` is taken where a jog is (`machine/jog.rs` `refusal`): `Idle`, `Ready` and `Done` unless the
  controller word is busy (`Controller state: Door.` and so on). It is also taken **while paused in a tool-change
  hold**. It is refused in `Running`, `Paused`, `Receiving`, `AwaitingLocalStart`, `Homing`, `Framing`, `Focusing`,
  `Pulsing`, `NoController` and `Alarm`, and with "Jogging." while another motion runs. Door, Check and Sleep are
  controller words, not connector states.
- **Owner and holding.** Only an owner may send it (`access.rs`). It is a held press: it lives on `JogKeep`, ends on
  `JogStop` or Stop, and another client gets "Another client holds the jog." (`hub/motion.rs`).
- **Coordinates.** `Status.position` is the work position (WPos, or MPos minus WCO, `grbl/replies.rs:91`).
  `machine_position` is MPos and `work_offset` is WCO. The Jog tab's readout shows `position`
  (`machineControls.ts` `positionReadout`).
- **Log.** `MovePath` adds one `jobs.log` line `Jog: <client>` per run of one client's motions (`hub/motion.rs`
  `log_jog`).
- **Other controllers.**
  - GRBL and grblHAL (serial and TCP, one driver) run paths.
  - The fake controller takes them.
  - HPGL and GP-GL answer `JogFailed`.
  - LinuxCNC, Smoothieware and Duet are Stop-only and answer `NotForController` ("Not for <name> yet",
    `hub/stop_only.rs`).
  - Jog is built only for the GRBL family.
- **`curvyoctl`.** It has `jog arm|disarm|status` (the jog device) and `points go <row> [--raise] [--lower]`.
  `points.rs` has `position`, `rates` and `run_path`, which sends a `MovePath` and keeps it alive.
- **The app.** Go to point computes legs in editor-wasm (`machine_pane/points.rs`) and sends them with the existing
  hold command (`curvyo-app/src/connector_points.rs`, `Message::MovePath`).

## Decisions

**GP1: Reuse `MovePath`; no new message.** Everything the spec asks of the motion is already in `MovePath`: laser off
first, one leg at a time, cancel with no further leg, the home and travel checks without clamping, the per-axis feed
cap, owner only, the held press with keep-alive, and the holder rule. The app reuses the existing hold command, so
there is no new Tauri command.
- Rejected: a new `GoToPosition` message in work coordinates. It would be an e7py minor addition and would duplicate
  every check above.
- Rejected: `GoToPoint`. It uses job-file coordinates, clamps to the travel and carries a pulse.

**GP2: Work coordinates become machine coordinates in the client, from one status.**
- **Conversion.** For each typed axis, the machine target is `typed + (machine_position − position)` from the same
  `Status`, so the offset and the position are always a matching pair. The legs are `$J=G90 G53 G21` lines, and the
  readout ends at the typed numbers.
- **No position.** Without both positions in the status, Go to position is disabled with "No position from the
  machine".
- Rejected: `$J=G90 G21` in the active work system (the spec's line). It would need the new message above, and the
  connector checks the travel in machine coordinates.

**GP3: One pure leg function in `curvyo-connector-core`, a new module `go_position.rs`.**
- **Where.** It is not in `points/go.rs`, whose rule says that no leg there lowers Z except `lower_leg`. Go to
  position lowers Z on purpose.
- **Signature.** `position_legs(typed: [Option<Millimetres>; 3], at: &Here, feed: Feed) -> Result<Vec<Leg>,
  PositionError>`. `Here` is taken from one `Status`: `position`, `machine_position`, `state` and `tool_change`.
  `curvyoctl` gets the same `Status`. The function returns `PositionError::ChangeHold` while paused in a tool-change
  hold and `PositionError::NoPosition` without both positions. Every other state is the connector's to refuse.
- **Legs.**
  - An axis left empty is absent from every leg.
  - An axis equal to the current one within 0.01 mm is dropped.
  - If Z goes up, the Z leg comes first, then XY. If Z goes down, XY comes first, then Z.
  - Only Z or only XY gives one leg, and nothing to move gives no leg and sends nothing.
- **No added raise.** An XY-only target moves at the current Z, as a jog does. The raise to the Change height belongs
  to Go to point.
- **Laser with a motorised Z.** It uses the same order, and the caller offers a Z field only where the machine has a
  Z axis.
- **Callers.** The app (editor-wasm) and `curvyoctl` both call it.

**GP4: Refusals and their order, in the client, then again at the connector.**
1. Member: there is no Jog tab, and the connector answers `OwnerRequired`.
2. Fields: "Not a number" per field; Go to is disabled when every field is empty.
3. State: the connector's own words for the state or controller word ("A job is running.", "Homing.",
   "Controller state: Door.", "Alarm.", "Jogging."). The client also refuses **paused in a tool-change hold**, which
   `MovePath` would take; this keeps the spec's "does not, until asked". The rule is `position_legs`'s `ChangeHold`
   (GP3), so the app and `curvyoctl` agree. The app greys the control with the connector's words from the last status.
4. "No position from the machine".
5. "Home first" (`HomeRequired`).
6. Outside the travel, with the axis and range in words (`OutsideTravel`).

Steps 5 and 6 are `check_path`, run by the client on its last status and again by the connector, whose answer
decides.

**GP5: The second leg after Stop or an error.** It is never sent: the connector writes a leg only after a report shows
the previous one ended at its target. Stop, a lost connection or a missing `JogKeep` send `0x85` and drop the rest
(sznq decision 4, `grbl/path.rs`). The app does not resend.

**GP6: Feed.** Each leg carries the Jog tab's Speed (the typed speed, else the step's feed). The connector caps it per
moving axis (`leg_feed`). The client shows the clamp in words with `jog_entry`'s wording, computed from the last read
`$110` to `$112`.

**GP7: Log and `curvyoctl`.**
- **Log.** The log stays the `Jog: <client>` line of `MovePath`. A per-press `Go to: <client> X.. Y.. Z..` line would
  need the typed work values on the wire, which is a protocol change for a log line.
- **`curvyoctl goto [--x <mm>] [--y <mm>] [--z <mm>]`.** It reads the status, calls `position_legs`, and sends with
  `points.rs`'s `run_path`. The feed is `FALLBACK_FEED` (3,000 mm/min, capped by the connector), as for `points go`.
  There is no feed option.

## Corrections the specification needs

- **C5:** the lines are `$J=G90 G53 G21 ...` in machine coordinates, sent as `MovePath` (GP1, GP2). Its "the
  connector's jog cancel then ends it, ADR sznq" holds.
- **C8:** the state list is the connector's (`refusal`). Framing, Focusing and Pulsing are refused too. Door, Check and
  Sleep are controller words. The tool-change hold is refused by the client (GP4).
- **C9:** the check runs only when homed. "Homing is on and the connector knows the travel" gives Home first earlier.
- **C14:** no `Go to:` line; the existing `Jog: <client>` line covers it, and the jobs.log golden is unchanged (GP7).
- **C15:** no feed option, and the speed cap words come from the connector's cap (GP7).
- **C3:** the 0.01 mm holds. `position` updates past 1e-6 mm (`grbl/replies.rs:19`), so the offset taken from one
  status is exact to well under 0.01 mm.
- **C17:** "the app's `connector_command` covers the new command" becomes "no new command"; the existing hold command
  is reused. `-io` needs no new code, only a test of a two-leg Z-down path on the virtual GRBL.
