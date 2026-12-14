# ADR 658s: Workpiece probing cycles

**Status:** Proposed 2026-12-14 (architect). The spec names it `workpiece-probing` and marks it
**needs-customer for the cycle meanings**; the lead's brief records the customer's decisions as
made (Frage py0y A, vpxk A), so nothing is asked, the meanings stay **(Proposal)** and vetoable at
the demo, and the flag is kept here for the lead to close then. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 16 (S16-C1 to C15). Builds on
[qhxy](qhxy-machine-database-vendored-from-a-pinned-release.md) (`ProbeZ`, slice 8),
[sznq](sznq-jog-points-work-zeros-and-machine-moves.md) (`SetPoint`, `MovePath`),
[5r7c](5r7c-tool-change-description-sequence-and-tool-length.md) (stored plate and sensor
positions), [eaet](eaet-workholding-keep-out-in-route-and-toolpath.md) (keep-out) and
[je51](je51-measure-and-correct-one-proposal-function.md) (the offer).

## Context

A probe leg cannot be a `$J=` line (sznq), so slice 8 adds `ProbeZ`. Slice 16 needs X and Y in
both directions, two contacts per result, and multi-leg cycles (corner, centre, top). `cnc-core`
cannot depend on `connector-core` (ADR 0097 §8); the app's editor session joins them.

Options for who runs a cycle:
- **A. A pure cycle machine in `cnc-core`, driven by the app; the connector only runs single
  legs** (chosen). Same split as k08s (test run): connector state stays per leg, every leg is a
  checked owner message.
- **B. A connector-side cycle** (`StartProbeCycle`). Rejected: the geometry (radius, plate,
  directions) is the app's, and a cycle the app cannot see is a motion nobody watches.

## Decision

1. **One leg message** (S16-C3), additive, access `Motion` (owner only, S16-C12):
   ```rust
   Probe { axis: ProbeAxis, direction: Sign, max_travel: Millimetres, feed: Feed }
       -> Probed { contact: Option<[Millimetres; 3]>, text: Option<String> }
   ```
   `ProbeZ` stays and shares the line and failure code of `Probe { Z, Minus }`, **keeping its
   own stricter refusal**: not homed refuses `ProbeZ` even with `$22=0` (5r7c decision 10, note
   42), because its positions are machine positions. Lines:
   `G91 G38.2 <axis><sign><travel> F<feed>`, then `G90` (`curvyo-connector-core/src/probe.rs`
   pure, `curvyo-connector-io/src/grbl/probe.rs` from slice 8). Refusals in the connector, before
   a byte: not Idle; `$22=1` and not homed ("Home first", `HomeRequired`); `Pn:P` in the last
   status ("Probe is already closed", new `ProbeClosed`, S16-C5); travel under 1 mm or beyond the
   soft travel limit minus 1 mm when the travel is known. Failure (`ALARM:4`, `ALARM:5`,
   `error:`, alarm, door, Stop, lost link): no byte after the probe line except `G90` where the
   state allows it and the connector's own stop (S16-C4, C11).
2. **Cycles are pure** (`curvyo-cnc-core/src/probe_cycle/`: `cycle.rs`, `edge.rs`, `z_touch.rs`,
   `corner.rs`, `centre.rs`, `top.rs`), with their own leg type (no connector type in `cnc-core`):
   ```rust
   pub enum CycleKind { Edge { axis: XyAxis, sign: Sign }, ZTouch, Corner { x: Sign, y: Sign },
       Centre { approx_diameter: Millimetres, inside: bool }, Top }
   pub enum CycleAction { Probe(ProbeLeg), Retract(Retract), Offer(Offer), Failed(Failure) }
   pub fn step(cycle: &mut Cycle, event: CycleEvent) -> Vec<CycleAction>;
   ```
   Each contact is two legs: fast to contact, retract 1 mm, slow at 20 % of the feed; the two
   must agree within the typed repeatability (default 0.05 mm) or the result is discarded with
   both numbers (S16-C6, C7). Edge: contact plus or minus the typed radius by the direction
   (golden over four directions). Z touch: contact minus plate thickness. Centre: the mean of
   opposite contacts, legs limited by the approximate diameter, a diameter above the maximum
   travel refused with the number (S16-C9). The maker confirms a cycle once; each next leg runs
   only after the previous `Probed` was read; XY cycles never move Z; only Z touch lowers Z.
3. **Retracts** are one-leg `MovePath`s (`$J=G53`, cancellable with `0x85`), built by the editor
   session from `Retract`.
4. **Keep-out** (S16-C10): before each leg the session calls `eaet::crossings` on the leg; a
   crossing refuses the leg naming the fixture; with no known work offset the leg is "Not
   checked" and the cycle needs the You row "Fixtures not checked".
5. **Offer and Apply** (S16-C8): the result is shown through `je51::correct(Measured::Offset)`
   (system, axis, old, new) and applied on one press with sznq's `SetPoint` on the **active**
   system, `PointSet::Values` computed from the head's fresh machine position so that the work
   zero lands at the probed point; logged as today. A probed plate or sensor position is written
   into the tool-change description (5r7c) with its own confirmation, not as a work offset.
6. **Where it shows** (S16-C1): a Probe group next to Jog for an owner on a mill whose profile
   has a probe switch; editor-wasm `session/machine_pane/probe.rs`; no probe buttons for a laser,
   a member or the browser build; `Pn:P` shown only as reported. `curvyoctl` gets no probe verb
   (S16-C15).
7. **Test double** (S16-C13): the virtual GRBL's scriptable contact (S7-C22) grows to a scene of
   axis-aligned edges, a top and a round hole, so every cycle runs end to end in `[repo]` tests.

## Consequences

- No crate, no dependency. New protocol surface: `Probe`, `Probed` (generalised), `ProbeClosed`.
- S16-C14 (`[sim #56]` workpiece with noise) has no runnable target: the simulator probes only a
  setter and a plate (ADR g98j).
- Out of scope stays out: placing the job by a measured position, aligning to a rotated stock,
  surface scans.
