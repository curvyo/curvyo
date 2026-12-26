# ADR qyhc: ATC sequence on the GRBL family, route check and the Tool change pane

**Status:** Proposed 2026-12-14 (architect). This is ADR `atc-sequence-view` of
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 9 (S9-C1 to S9-C21). It rests on the customer's answer Frage vpxk A (ATC on grblHAL first,
on the simulator). It is not `needs-customer`: the view never reads a controller's macro. It
shows the sequence the maker configured, labelled "Controller does this". Everything else is
**(Proposal)**. It extends [ADR 5r7c](5r7c-tool-change-description-sequence-and-tool-length.md)
(the description and the writer), [ADR bnmk](bnmk-tool-change-guide-state-at-the-connector.md)
(the guide) and [ADR me2y](me2y-machine-pane-as-a-side-pane-with-session-state.md) (the side-pane
slot).

## Context

- grblHAL jobs already write `T<n> M6` (`gcode/m6_change.rs`). The virtual GRBL answers it with
  `error:20`.
- A grblHAL simulator with a magazine is simulator issue #55 (SIM-T4), which is not delivered.
  So every grblHAL ATC fact below is an **assumption to verify on SIM-T4**:
  - `$341` is the tool-change mode (0 normal, 1 manual touch off, 2 manual touch off at `G59.3`,
    3 automatic touch off at `G59.3`, 4 ignore `M6`);
  - `$342` is the probing distance, and `$343` and `$344` are the probe feeds;
  - an ATC comes from a plugin or a `tc.macro` file on the controller's file system, not from
    the core firmware;
  - the state shown while the macro runs is `Run` or `Tool`;
  - `$G` reports `T<n>`, and `$#` reports `[TLO:]`;
  - the codes and texts of the changer's failures (pocket empty, tool not released, sensor not
    triggered) are those of the firmware or plugin.

  Nothing in a `[VG]` criterion depends on them.
- Fixtures on a page have a footprint (kind, params, matrix) but **no height**. Slice 15 adds
  heights. The CNC manifest declares no fixture kinds of its own.
- Fixtures and the stock are in page (work) coordinates. Pockets, sensor and route are machine
  positions. Joining them needs the work offset, which is known only from the controller
  (`Status.work_offset`, or `G54` from sznq's `ReadPoints`).

Options:

- **A. One changer model with two paths**, written moves or controller macro, with the path
  chosen in the description (chosen). The spec's two paths share the pockets, sensor and route,
  the view and the guide. Only the writer and the actor differ.
- **B. A changer trait with an implementation per controller.** Rejected by `CLAUDE.md` §6 and
  §5: one machine family, no second implementation yet.
- **C. Path 2 only, waiting for #55.** Rejected: the customer asked to see the sequence, and
  path 1 is verifiable on the virtual GRBL today.

## Decision

1. **The description.** `Scenario::Changer(ChangerSetup)` in `cnc-core/src/change_setup.rs`:
   - `path`: `Written` or `ControllerMacro`;
   - `pockets: Vec<Pocket { tool: u32, at: MachineXy, pick_z: MachineZ }>`;
   - `drawbar: Drawbar { word: Mist | Flood, dwell: Seconds }`. Path 1 releases with `M7` or `M8`
     and engages with `M9`, the only outputs GRBL has. Any other output is a connector hook
     (gy9m), outside this slice;
   - `sensor: Sensor`;
   - `safe_z`, `max_probe_travel` and `route`, as 5r7c.

   Pockets are approached vertically only. A horizontal slide-in waits for a machine that needs
   it. `check` adds the S9-C1 refusals: a pocket or the sensor outside the travel, two pockets
   within 1 mm, and a safe Z above the Z travel.

   The CNC record gets `changer`, with its own record bump after slice 7's. The page copy gets
   the feature `cnc.tool_changer` v1, readonly, with golden `cnc_tool_changer_v1.curvyo`.
2. **Path 1, written moves** (`gcode/setup_change.rs`, the steps from `change_sequence.rs`). The
   writer emits the S9-C2 order:
   - `M5` and the dwell;
   - safe Z, then the old pocket, `pick_z`, and the drawbar release;
   - **hold** with the You row `ToolOutOfHolder`;
   - safe Z, then the new pocket, `pick_z`, and engage;
   - **hold** with the You row `ToolInHolder`;
   - safe Z, then the route to the sensor and the probe;
   - the **measure hold**, where the connector inserts `G43.1` as in 5r7c decision 6;
   - safe Z, the route back, and the spin-up.

   The goldens are `cnc_grbl_atc_route.nc` (two tools) and `_3.nc` (three tools). The two You
   rows are always there: Curvyo cannot detect a tool (S9-C7). A tool-presence input is left out
   until a machine has one and asks for it.
3. **Path 2, controller macro** (grblHAL):
   - The writer keeps `T<n> M6` (golden `cnc_grblhal_atc_m6.nc`).
   - The connector sends the line like any other and does not intercept it.
   - The plan's rows for the change carry the actor `Controller` (bnmk gains it), and their
     state follows only:
     - reported positions within 0.05 mm of the configured points (S9-C9);
     - after the line's `ok`, a `$G` and `$#` read, which give tool number and TLO as facts
       (S9-C13).
   - Before #55 every row stays "Controller does this" (S9-C16).
   - On the virtual GRBL, `error:20` ends the job at that line with the controller's text and
     no resume (S9-C8, the existing error path).
   - The failure mapping (`connector-core/src/change_guide/changer_failure.rs`) is a table from a
     controller code or text to `Failure::{PocketEmpty, ToolNotReleased, SensorNotTriggered}`.
     It is filled from SIM-T4. An unknown failure is `ChangerStopped { text }` with Stop only.
     Retry is offered for `PocketEmpty` and `SensorNotTriggered` and never for
     `ToolNotReleased` (S9-C10 to S9-C12).
4. **Route check, `cnc-core/src/change_route.rs`, pure.**
   - `obstacles(stock, fixtures, work_offset, tool_radius) -> Vec<Obstacle { name, outline,
     top: Option<MachineZ> }>`:
     - footprints in machine XY, grown by the tool's radius plus 2 mm (S8-C10);
     - the stock's top from `5mrn`;
     - fixture tops are `None` until slice 15.
   - `check(legs, safe_z, &obstacles) -> Vec<LegFlag>` flags a leg that crosses a grown outline
     when the top is unknown or `safe_z < top + 5 mm`.
   - **An unknown top is flagged and never refused.** Permit over refuse: the job is still
     written (S9-C4), and "Raise safe Z" is offered only for a known top.
   - With no work offset known, `check` returns `NotChecked`, and the pane shows the legs in
     that state.
   - The writer runs the same check at write time when the editor passes an offset. The goldens
     pass a fixed one (S9-C3).
5. **The Tool change pane**, a new kind in me2y's slot:
   `SidePane = ... | toolChange { profileId }` (split, divider, Full view, Close).
   - The editor-wasm model `session/tool_change_pane.rs` builds `ToolChangeView` in machine
     coordinates from:
     - the description;
     - `change_route::obstacles`;
     - the guide's `GuideView`, live from `Status.change` or the Play bar's `offline()`;
     - the head's reported position.

     The view holds the work area, the stock, the obstacles with flags, the pockets, the sensor,
     the legs with one label each, the head and the steps.
   - The frontend `components/toolChange/ToolChangePane.tsx` draws it as SVG. It shows no text
     beyond each step's own words (S9-C14).
   - The Play bar plays the route offline, with no connector (S9-C17).
   - Read-only and failure rules are bnmk's, unchanged: one pending You row and Stop while a job
     runs, members read only, and S9-C19 to S9-C20.

## Consequences

- There is no new crate, no dependency and no changer trait. LinuxCNC (slice 10) reuses path 2
  with `G43` from its own writer.
- **Risk:** every `[#55]` criterion and the failure table depend on grblHAL facts that are
  still unverified. The ADR `simulator-integration` (pinning `curvyo/machine-simulations` for
  the nightly run) is not written yet and is needed before they can pass.
- **Risk:** with fixture heights unknown, every route over a clamp is flagged until slice 15.
  That is noisy, but safe.
- **Risk:** path 1's drawbar on `M7` or `M8` assumes the coolant outputs are wired to the
  drawbar. The view says which word it writes, and the description names it.
  - The polarity is fixed: output on means released, output off means clamped. That way a
    reset, `M30`, an alarm or `M9` (all of which switch coolant off) leave the tool clamped.
  - The CNC writer emits no coolant words today, so nothing collides with it.
  - Stock GRBL 1.1 builds have `M7` disabled (`ENABLE_M7`). This is to verify on SIM-T1, and the
    assistant offers `M8` first.

**2026-12-25 (bkdk slice 1b, Frage vg4t B, S1b-C25):** for a machine that is connected, the record holds a copy of the config the connector holds, and Send writes from the connector's config (the page's job goes as canonical text, bkdk S1b-C20); a config the connector holds and the app takes is a change of the record like a local edit, and R4's offer "Update <n> pages" (ADR 0098 decision 5) is made after it, too; the pages keep their copy until it is pressed. The mechanism of this ADR is unchanged.
