# Plan for Machine list and operation pill on every output page

Build order (customer-lead brief 2026-12-05): slice 3, then 1, then 2. Frage 522 and 523 at default A.
No project format change (ML1). No new crate, no new dependency.

## Affected crates/modules

- `curvyo-editor-wasm/src/session/operations/{pill_remove,look_overlay,family_look}.rs` (slice 3).
- `curvyo-library-core` (hidden set), `curvyo-document-core/src/library_list.rs`,
  `curvyo-laser-core/src/machine_profiles.rs`, `curvyo-editor-wasm/src/session/{machines,plotter,embroidery,cnc}/`,
  `curvyo-app/src/machine_profiles.rs`, `frontend/src/components/workbench/MachinesTab.tsx` (slice 1).
- `frontend/src/components/workbench/MachinesTab.tsx` and its row components (slice 2).

## Tasks

### Slice 3: the pill on every output page

- [x] 1. Diagnose which kinds differ today (AC 13). Findings from the code: the laser page draws its pill
  through `chips_overlay` (cells kept in `PillRemove`, handle clearance, hovered or armed cell marked,
  `removable` read from `active_operations()` which is `None` on every family page). A plotter, embroidery
  and CNC page drew `chips_list(...)` directly from `family_chips`: no cells kept, so **no hover delete on any
  of the three** (CNC included, as the customer saw), no mark, and no clearance of the selection's handles
  (a pill under a handle reads as missing on a selected object). Laser works. A model test that draws a frame
  per kind finds the pill cells on all four kinds, so "pill missing on cutter and embroidery" is not
  reproduced in the model, only the handle overlap and the missing hover delete (open point for the demo).
- [x] 2. One pill path: `PillOps` (the operations of the active output page of any kind with each one's
  symbol, `pill_remove.rs`), `removable(&PillOps)`, `Session::pill_overlay` shared by the laser overlay and
  `family_look`; `family_chips` returns the owners (AC 9, 10, 13).
- [x] 3. Tests per kind in `pill_kinds_tests.rs`: one cell per operation (9), hover, arm, remove, undo, redo
  (10), disarm by leaving, Escape, a press elsewhere (10), a grouped object has no removable cell (11),
  Operations view off draws none (12). Format unchanged (14).

### Slice 1: Add machine offers predefined machines (Frage 523 A)

- [x] 4. Hidden set `machines-hidden.json` (desktop) and `curvyo.machines-hidden` (browser), grow-only, read and written by the host, pure text rules in `curvyo-library-core::hidden_builtins` (AC 2, 5). **Not done:** the synced map `hidden_machines` of the library list (ADR 0101 decision 3); the set is per device until it is built.
- [x] 5. `predefined(id)` and `listed(id)` per family; call sites move to `listed`; Add page falls back to
  `predefined` (AC 1, 4, 5). Test: hide Generic GRBL router, CNC export unchanged (AC 4).
- [x] 6. Delete for built-ins hides, Add machine pick (grouped by kind, Blank per kind), empty state (AC 1 to 3).

### Slice 2: collapsible machines (Frage 522 A)

- [x] 7. Flat list, row header with chevron, kind glyph, page-use dot, stored open state (AC 6).
- [x] 8. Collapse all / Expand all in the top row (AC 7, 8).

## Validation

Per slice: affected-crate nextest runs, `tsc`, `npm test`, `oxlint`; the full gate is the lead's.
