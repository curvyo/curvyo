# Plan for Go to position (`kf5v`)

One slice, all criteria. Branch `story/go-to-position`. ADR notes GP1 to GP7, UX notes as written.

## Affected crates/modules
- `curvyo-connector-core`: new `go_position.rs` (`Here`, `PositionError`, `position_legs`); re-exported in `lib.rs`. No message, no protocol change.
- `curvyo-connector-ctl`: `goto.rs` and the `goto` verb through `position_legs` and `points.rs`'s `run_path`.
- `curvyo-editor-wasm`: `session/machine_pane/go_position.rs` (the row's view and the legs for the app, `machine_goto_json`); typed values per machine are session state in the frontend.
- `curvyo-app`: nothing (the existing `connector_path_hold` is reused, GP1).
- `frontend`: `GoToRow.tsx`, `useGoToPosition.ts`, `lib/goToPosition.ts`; wired in `JogTab.tsx`.
- `docs/design-system.md`: the "Go to position (`kf5v`)" row.

## Tasks
- [x] 1. `position_legs` tests first, then code: empty axes stay, XY only is one leg, Z up first, Z down last, equal-within-0.01 dropped, `Home first`, outside the travel in work coordinates (only when homed), every refused state, tool-change hold, no position (fulfils AC 2, 3, 4, 5, 8, 9, 10, 11, 17; GP2 to GP4)
- [x] 2. `curvyoctl goto --x --y --z`, no feed option, `FALLBACK_FEED`, tests in the style of the ctl points tests (AC 15, 16; GP7)
- [x] 3. `-io` test: two-leg Z-down path against the virtual GRBL; byte log has no `M3`, `M4`, `S` above 0 (AC 4, 7, 12, 17)
- [x] 4. wasm session view and legs: row enabling per role and state, refusal line, invalid axis, no Z field without Z (AC 1, 8 to 11, 17)
- [x] 5. Frontend row, hook, tests (AC 1, 2, 6, 11, 12, 13), design-system rows
- [x] 6. Gate on the touched crates
- [x] 7. Review round 2026-12-21: refused text is never sent (remembered per field, button greys with "Not a number"); Enter presses only where the button acts and keeps the focus in its field; no doubled `aria-describedby`; Home says "Going to position" during this move; ctl test sets up an unlocked machine for "Home first" plus one for "Alarm"; spec 8/10 order and UX notes words (AC 2, 8, 10, 11)

## Where the code differs from spec or ADR (reported, no criterion bent)
- The status carries no controller kind, so `Here` has none; a controller that takes no paths answers `NotForController` and its words reach the failure line (GP4 says the same: the connector decides).
- The work offset is not a separate input: it is `machine_position - position` of the same status (GP2).
- AC 14 and AC 6: the clamp words come from the Jog tab's existing Speed lines, no row of its own.

## Validation
Unit tests in core and ctl, one `-io` test on the virtual GRBL, wasm session tests, frontend tests. Manual: virtual GRBL
(`cargo run -p curvyo-connector-io --example grbl_virtual -- --real-time`) with the connector and the app.
