# ADRs for pen display

Architect, 2026-11-27. ADR 0094 for the input route (Frage 408 A, customer 2026-11-26), ADR 0095
for the Pencil of slice 1, ADR 0096 for the pen window of slice 2 (accepted, Frage 415 A). No new crate,
no new dependency, no `unsafe`, no document format change.

- [ADR 0094](../../docs/adr/0094-native-pen-input-on-linux-through-gdk-events-of-the-webview.md)
  (Proposed; Accepted once slice 0 has measured it):
  - reader: `curvyo-app::pen_input` (Linux only) connects a GDK `event` handler on each
    WebKitWebView through `with_webview`, always "proceed", keeps Pen/Eraser events or events with
    a pressure axis; one mechanism for X11 and Wayland (decision 1; slice 0 criteria 1, 5);
  - GDK motion compression off on the webview's window, measured in slice 0 (decision 2);
  - sample: `curvyo-ui-core::pen_sample::PenSample` (CSS px in the viewport, `Pressure` 0 to 1,
    tilt -1 to 1, tip or eraser, hover/contact/out, barrel bits, source-clock ms) (decision 3;
    slice 0 criterion 1, slice 1 criteria 1 to 3);
  - one `PenBatch` per frame over a `tauri::ipc::Channel` from `pen_watch` (decision 4);
  - frontend: Pointer Events route the gesture, native samples are its only geometry and
    pressure; Windows, macOS and the browser build feed the same shape from Pointer Events
    (decisions 5, 6; slice 0 criteria 2, 3);
  - nothing stored or sent (decision 7; slice 0 criterion 4);
  - what slice 0 must measure and the named fallbacks (decisions 8, 9; slice 0 criterion 5).
- [ADR 0001](../../docs/adr/0001-ui-framework-and-canvas-rendering.md): Tauri 2 and WebKitGTK stay;
  the frontend still forwards input, now with samples.
- [ADR 0053](../../docs/adr/0053-editable-curves-and-width-profiles.md): slice 1 writes pressure
  into its centre line and width profile; no new format.
- [ADR 0095](../../docs/adr/0095-pencil-stroke-pipeline-pen-samples-to-a-fitted-centre-line-with-a-width-profile.md)
  (Accepted 2026-11-27, merged with PR #525):
  - `WasmSession::pen_samples(flat)` once per frame, 9-value records, beside `pointer_*`;
    `frontend/src/platform/penSamples.ts` feeds it for the Pencil, no touch (decisions 1, 2;
    criteria 10, 11);
  - own `Tool::Pencil` (key `P`), state machine `ui-core::pencil_tool`, the Pen's Freehand mode
    untouched; eraser end deletes objects within the 8 px hit rule as "Erase" (decision 3;
    criteria 1, 11, 12, 15, 16);
  - the `centre_line` piece fit moves to `geometry-core::cubic_fit`; `geometry-core::stroke_fit`
    fits with the Smoothing accuracy (floor 0.05 mm), a 60° corner rule and a width tolerance of
    5 % of Max − Min (decisions 4, 5; criteria 2, 5, 7, 9, 13);
  - `ui-core::pencil_pressure` (has-pressure rule, smoothing, Soft, Linear, Firm, Min/Max, base
    width = Max) and `ui-core::speed_pressure` (300 mm/s) (decision 6; criteria 3, 4, 8);
  - preview: the hollow outline of the raw samples; outline only after release; CPU-time budgets
    (decisions 7, 8; criteria 2, 10);
  - an ordinary path with width points, no format change (decision 9; criteria 5, 6, 14, 17).
- Session-side record (spec slice 1, "architect to do"): the session receives `PenSample`s as flat
  9-value records (ADR 0095 decision 1), decodes them in `ui-core::pen_sample`, and keeps per
  stroke only document point, time and width (`ui-core::pencil_tool::stroke`); nothing of it is
  written to the document.
- ADR 0095 amendment 2026-11-28 for slice 3 (Proposed, architect; S1 to S12 at the end of ADR 0095):
  - S1 rope in `ui-core::pencil_tool::rope` inside `PencilStroke::push`, positions only, pen arrays
    kept for width, speed and too-short; `rope_mm = px / view.scale()` from the first sample;
    catch-up as a line segment; `pin_start(E)` for a continue (3a criteria 1 to 7, 3c criterion 15);
  - S2 `geometry-core::stroke_fit::live::LiveFit`: seams every 6 mm of tip arc, G1 by forced end
    tangents, final chunks cached, only the open chunk refitted; the ladder per run inside each
    chunk; release = chunks + open chunk + catch-up, then consolidation within 0.09 mm; profile per
    chunk and at release at 2.5 % of Max − Min (criteria 8 to 10, 9);
  - S3 cost: per-chunk draw-list cache per view, `tests/pencil_live_cpu_time.rs` (criterion 11);
  - S4 continue and close through 0034's `extend_path`/`close_paths` with new
    `PathGrowth.profile`, planner `ui-core::pencil_edit` (criteria 13 to 18);
  - S5 redraw: exact cuts with 0036's split rule, new `Document::replace_stretch`
    (criteria 19 to 21);
  - S6 `geometry-core::profile_splice`: kept widths exact, 2 mm blends, closed profiles allowed by
    ADR 0053, seam rule (criteria 16, 18, 20, 28);
  - S7 shared project: uniform only; a profiled path cannot exist there (criterion 24);
  - S8 Segment erase: 0036's `contour_of` partners (group members, clones and one-outline text in;
    compound rings, multi-outline text, pictures, guides out), new `cut_parameters_of`, pure
    `ui-core::segment_erase`, one batch "erase", no spatial index (criteria 25 to 33);
  - S9 to S12 settings and names, no format change, module split, build order (criterion 34).
- [ADR 0096](../../docs/adr/0096-pen-window-a-second-webview-with-its-own-session-kept-equal-through-a-local-bridge.md)
  (Accepted 2026-11-27, customer, Frage 415 A):
  - a second webview `pen` with its own wasm session and peer id, opened from a pack of the main
    session (decision 1; criterion 1);
  - a forwarding hub `curvyo-app::pen_window`, a pure codec `ui-core::window_bridge`, updates,
    assets, presence and view once per frame (decisions 2, 3; criteria 1, 2, 5);
  - selection shared, tool, view and drags per window, Follow view (decision 4; criteria 2, 5);
  - the main window owns path, save, unsaved state and recovery copy; undo per window
    (decisions 5, 6; criterion 1);
  - lifecycle and remembered size, position, Follow flag (decision 7; criterion 3);
  - the pen reader attaches to each webview; only main holds the relay link (decisions 8, 10).
  - amendment 2026-11-27 for 2a (criteria 1 to 20) and the hooks of 2b:
    - A2 close order: a pen close is never held; main asks first, Cancel keeps both, then pen
      closes, then main (2a criteria 10, 11);
    - A3 no reopen at start, "offered" = the command (2a criterion 16);
    - A4 `pen_window.json` format 1 in `app_config_dir()` (`ui-core::pen_window_place`, golden
      `pen_window_v1.json`); 2b format 2 adds `follow_view`, `canvas_only` (2a 16, 2b 4, 5);
    - A5 wire: `pen_window_open/close`, `bridge_watch(channel)`, `bridge_send(raw)`, hub's
      `PEER_GONE`; one bundle per frame (assets, updates with `needs`, selection, controls);
      export, import, mark; main `sync_export` after a pen import (2a 2 to 5, 8, 19);
    - A6 refusal or seq gap → reload from main's `Session::pack`, fresh pen peer id; `Hold` and
      `Release` around main's fate dialogs; `Save` (2a 9, 12, 13, 18);
    - A7 relay: pen-peer ops pass the checks (read in code, local-relay test), `pen_peer` in
      presence; pressure strokes are not shared at all yet (extended path history) (2a 17);
    - A8 main-bound commands refused for the pen page by `curvyo-app::window_commands`, built in
      2a (2b criterion 7);
    - A9 pen reader per window label (2a 7); A10 module layout; A11 build order.

## Notes for the product owner and UX

- Slice 0 criterion 1's "pointer type pen" comes from the native sample on Linux; WebKitGTK's own
  Pointer Event may say "mouse" for the pen. The probe should show both columns (criterion 5).
- Decision 8's targets (at least 120 samples per second, median delay at most one frame) are
  Proposals; the product owner may put them into criterion 5.
- ADR 0095 consequences: the fit keeps samples within the Smoothing value (default 0.4 mm), and the
  preview shows the raw samples. So criterion 2's 0.1 mm and criterion 10's 0.15 mm hold only at a
  Smoothing of at most 0.1 mm. Suggested: criterion 2 states "with Smoothing 0.1 mm", and
  criterion 10 reads "within the Smoothing value plus 5 % of Max − Min of the last preview".
  Alternatively the preview shows the fitted curve live, which is slice 3.
- ADR 0096 decision 4: a stroke or drag in progress shows in the other window only once committed;
  the 200 ms of 2a criterion 2 counts from the release.
- 2a criterion 17 (2026-11-27, ADR 0096 A12): the link carries width profiles (unshared
  projects: pressure strokes appear in the other window with their profile). In a shared project
  ADR 0053 refuses creating a width profile; today a Pencil stroke with pressure in a shared
  project, from either window, is committed as a uniform stroke at Max width, unselected, with no
  notice, and it reaches collaborators that way. Suggested wording: "a stroke drawn in the pen
  window reaches a collaborator through the main window's next sync export, as the same stroke
  drawn in the main window would (in a shared project without its width profile, ADR 0053)".
  The silent drop without a notice is a slice-1 defect to decide.
- 2b criterion 7's allow-list is built in 2a (ADR 0096 A8): the pen page exists there, and the
  main page's start (`reset_project`, `set_dirty`) would otherwise change the main window's
  project state. Suggested: 2a gets a criterion "the pen page's host calls outside the allow-list
  are refused"; 2b criterion 7 checks the Pen layout against it.
- 2a criterion 10, crash: detected on Linux through WebKitGTK's `web-process-terminated`; on
  Windows and macOS only the window's destruction is seen (out of scope for tuning in 2a).
- Slice 3 (2026-11-28, ADR 0095 amendment), criteria the product owner may want to reword:
  - 3a criterion 1: "identical to slice 1" cannot hold once 3b replaces slice 1's release fit.
    Suggested: "at 0 every sample is a tip unchanged: the same batches give the same stroke as with
    the stabiliser stage left out".
  - 3b criterion 10: the moving part is 6 mm + 1.6 mm (up to 4 mm at Smoothing 100 %) + the batch's
    own length, so 12 mm holds only for short batches. Suggested: add "each batch adding at most
    4 mm of stroke (2 mm at Smoothing 100 %)", and "except once, when the stroke first shows usable
    pressure (all widths are recomputed)".
  - 3b criterion 9: holds by construction when "the last preview" is the preview of all contact
    samples; say so (a lift in the same batch as the last contact samples has no separate frame).
  - 3b criterion 11: name what is measured: `pen_samples` of the batch plus the frame's draw list,
    the minimum of 5 replays.
  - 3c criterion 14: a Pencil stroke's end node has a zero handle on its open side, so "E's handle as
    stored" starts the new part with a kink. Suggested: "when the stroke leaves E within 60 degrees
    of P's direction, the join is smooth (E's open-side handle becomes the fitted one); otherwise E
    keeps its stored handle".
  - 3c criterion 20: "linearly" cannot be met with ADR 0053's smoothstep between two points.
    Suggested "smoothly (the profile's own interpolation)".
  - 3c SPP words and criterion 21: add "a path with Spiro or B-spline curves" to what is not a plain
    path (ADR 0053 decision 4; `extend_path` refuses them).
  - 3c criterion 24, second sentence: no case exists; a document that ever held a profile is not
    shared. Suggested: drop it, or "(cannot occur: ADR 0053 keeps such documents unshared)".
  - 3d criterion 26: state the partner rule of S8 (0036's contours: paths, shapes, clones and
    one-outline text, group members included; compound paths, texts of several outlines, pictures
    and guides do not stop an erase).
  - 3d criterion 30: add Spiro and B-spline paths to what is left alone; the notice then needs a
    word for them (UX).
  - 3d criteria 28, 29: say what is selected afterwards (S8 Proposal: removed objects leave the
    selection, pieces are not selected, as Object mode).
  - Across, criterion 34: slice 1's acceptance tests should pass (node counts through consolidation,
    S2); the unit test "a drawn L keeps at most 5 anchors" depends on consolidation and is the first
    to watch.


## Slices 4 and 5 (architect, 2026-11-29)

- ADR 0095 amendment 2026-11-29, slice 4 (Proposed; B1 to B10 in ADR 0095):
  - one `PencilStroke`, rope and `LiveFit` for all brushes with Round's accuracy and width tolerance (B2; criteria 4, 5, 8);
  - new `geometry-core::nib_sweep::nib_sweep_outline(centre, width, profile, angle, tolerance)`: corner trajectories (exact translated cubics at constant W, fitted within 0.004 mm at varying W), split at folds, positive loops through `offset_rebuild::rebuild` NonZero; curves, ≤ 1 node per 2 mm pinned; reusable by `0033` Calligraphic (B3; criteria 2, 3, 7);
  - Marker = `variable_stroke_outline` with round cap and join (B4; criterion 8);
  - new `ui-core::pencil_brush`, new `Document::create_outlines(outlines, &Style)`, labels `calligraphy_stroke`, `marker_stroke` (B5; criteria 6, 10 to 14, 29);
  - preview: `PreviewNib` in `pencil_preview`, chunk cache unchanged, no union per frame (B6; criterion 9);
  - Blob: `ui-core::blob_merge`, box prefilter, 0016 intersection > 0.001 mm², union written by `replace_with_path_at` in the stroke's batch, new id, lowest candidate's style, place and memberships (`session/memberships.rs`), CPU test 200 ms (B7; criteria 15 to 22);
  - presets: `WidthPreset::points()` at Max, no profile fit (B8; criteria 23 to 27); wasm API, no format change (B9); build order (B10).
- ADR 0095 amendment 2026-11-29, slice 5 (Proposed; H1 to H7):
  - own recogniser `geometry-core::stroke_shapes::recognise_stroke(tips)` with 0088's simplest-first rule and area guard; vectrace's `fit_outline` is private and trace-tuned, so it is not called (H1; criteria 3 to 8, 11);
  - `ui-core::shape_builder` maps to `Shape::{Rect, Ellipse, Polygon, Star}`, an open `ArcKind::Arc` ellipse, or a two-node path (H2; criteria 3, 5, 10);
  - `ui-core::pencil_tool::hold::HoldWatch` on the sample clock and the host's frame clock (new `pen_frame(time_ms)`), never compared with each other (H3; criteria 16 to 19);
  - two steps: "Pencil stroke", then `convert_to_shape` through new `Document::replace_with_primitive` (H4; criteria 1, 2, 9, 20, 21);
  - `ui-core::scribble`: per-leg `hit_test_objects_along`, cached per final leg, `scribble_delete` (H5; criteria 25 to 31); settings, API, build order (H6, H7).

### Notes for the product owner (criteria to reword, slices 4 and 5)

- 4a criterion 4: ±0.02 mm cannot hold; W comes from the width profile, within 2.5 % of Max − Min (0.045 mm at Min 0.2, Max 2), plus the outline's 0.01 mm on each side. Suggested: "±(2.5 % of Max − Min + 0.02 mm), 0.065 mm here".
- 4a criterion 8: Stroke to path of the Round stroke has round ends only when that stroke has round caps. Suggested: "of the Round stroke with round caps and joins".
- 4a criterion 9: "within 0.05 mm of the last preview" cannot hold; release consolidation moves the centre line up to 0.08 mm (ADR 0095 S2). Suggested 0.1 mm, as 3b criterion 9.
- 4a criterion 3: the node target is pinned by the kernel test; if it fails with pressure, the named fallback is 1 node per 1.5 mm (PO's call).
- 4b criterion 16: add "Bézier curves and no width points" (0016 refuses Spiro, B-spline and profiled operands).
- 4b criterion 17: "stays a smooth outline" holds for Calligraphy and for a Marker without pressure; a Marker with pressure is polygonal, as Stroke to path of any profiled path is. Also say the merged shape is a new object (new id).
- Slice 5 "What is already there": a star is its own kind `Shape::Star`, not a polygon with an inner ratio.
- 5a criterion 2: "the current stroke width" = the stroke width the session gives a new path; say so.
- 5a criterion 7: "a circle of 58.5 mm" is a diameter; say "diameter".
- 5a criterion 11: "runs once per stroke" → "once per hold and once at the lift".
- 5b criterion 18: the frame time comes from the host once per frame (`pen_frame`); tests use integer-ms times.

### Architect review of slice 3's public API (2026-11-29; merged with PR #528 without this review)

Verdict: APPROVE with should-fix items, nothing must-fix.
- Should-fix (§5 size): `Document::replace_stretch` (76 lines), `plan_growth` (72), `profile_splice` (76) and `LiveFit::finish` (68) are over ~60 lines and not justified in the PR: split the checks from the writes. `stroke_fit/live.rs` has 501 lines: move `ChunkView` and the seam logic out.
- Should-fix (§5 units): `SpliceSpan::New.widths` carries millimetres as bare `f64` in `(f64, f64)`, and `ChunkView::samples` returns the width as `Option<f64>`: use `Length` for the millimetres.
- Should-fix (§5 doc): the module doc of `stroke_fit/runs.rs` names three things joined by "and": one sentence, one responsibility.
- Should-fix: `LiveFit::extend(all, widths_from)` indexes `all` by earlier indices and panics on a shorter list: add `# Panics` or a guard.
- Fixed in the ADR: S2 said 0.09 mm, the code's `MERGE_MM` is 0.08 mm.
- Fine: `PathEditError::{Shared, InvalidWidthProfile}` (`thiserror`, checked before the first write), `PathGrowth.profile` (`None` keeps the old refusal; refused with `absorb`, a compound path or when shared), `replace_stretch` (all checks before writes, `invariant:` comments), `write_changed` and `check_replacement`/`replace_points` `pub(crate)`, `cut_parameters_of` (reuses the 0036 kernel with a box prefilter), `profile_splice` (one responsibility), no format change.

## Slice 6 (architect, 2026-11-29; Frage 484 at default B)

- ADR 0095 amendment 2026-11-29, slice 6 (Proposed; W1 to W11 in ADR 0095); note in ADR 0028:
  - ink = ordinary Round, uniform Pencil strokes in the document; `ui-core::handwriting::ink::InkSet` (ids plus commit snapshots, lift time in both clocks) only in the session; the other window, save, autosave and recovery see plain paths (W1; criteria 2, 3, 16, 19);
  - `ui-core::handwriting::lines`: marks (dots, umlauts, t bar) joined to the stroke below, vertical-overlap chains with an x-gap limit, a Theil-Sen baseline, H = 90th percentile (W2; criterion 4);
  - `render` + `crop`: centre lines drawn by distance coverage, width 0.12 H, frame 1.25 H above to 0.5 H below the baseline = 48 px, black on white, at most 3200 columns, `LineCrop` with `pad = [0, 0]`; no new dependency (W3; criterion 5);
  - the pool's existing `ocr_read_crops`, no detector, **no vectrace release**; `TraceRunner.readCrops` split out keeping `null` lines; own runner per window, at most 2 workers, warmed on mode entry (W4; criterion 6);
  - no recogniser seam under B; an enum and a second worker entry come with option A (W5);
  - one job per session; a late result is written only if every stroke still equals its snapshot and the document was not replaced, else dropped silently; reads are not cancelled mid-line (W6; criteria 3, 7);
  - one batch `handwriting_to_text`, only the read lines' strokes deleted, `MIN_HAND_CONFIDENCE` 0.5 (W7; criteria 8, 10, 11, 13);
  - size = H, x-height-only lines scaled by the face's x/H ratio, level text at the first baseline, left bearing compensated (W8; criterion 9);
  - cost, memory and the three no-network tests (W9; criteria 6, 14, 20); single-line-face fixtures and a nightly CER guard (W10; criteria 15, 17, 18); layout, no format change, build order with the first CER measurement as step 2 (W11).

### Notes for the product owner (criteria to reword, slice 6)

- Criterion 9: Curvyo's text Size is the capital height (`0074` criterion 12), so "H divided by the cap-height ratio" makes the text too large by about 1/0.7. Suggested: "the size is H". Also: for a line of x-height letters only ("noon") the 90th percentile is the x-height; suggested "for a line with a capital, digit or ascender; otherwise H is scaled by the face's x-height ratio (W8)".
- Criterion 8: "the ink strokes of the set are deleted" loses a line that could not be read. Suggested: "the strokes of the lines that were read are deleted; the strokes of an unread line stay as drawn".
- Criterion 14 vs 12: in a shared project the strokes and the text travel through the project's sync, and in the browser build the weights are a same-origin request. Suggested: "the conversion sends nothing: no request leaves the app's own origin and none carries ink, crops or text; in a shared project strokes and text travel as every edit does".
- Criterion 5: Smoothing changes the committed path, so "the same crop at any Smoothing" cannot hold. Suggested: "the same paths give the same crop at any zoom, Follow view and window".
- Criterion 11: add "the returned strokes are plain strokes, not ink: a pause does not read them again".
- Criterion 17: Hershey Sans 1 is under the Hershey licence, not OFL. Suggested "single-line faces the app ships (EMS Allure, EMS Readability: OFL-1.1; Hershey Sans 1: Hershey licence)"; Hershey Script 1 only as a cursive diagnostic; no outline font thinned (0117 centre lines of outlines give spurs).
- Criterion 18: "where the existing OCR model tests run" = `curvyo-editor-wasm/tests/`, the guard in the nightly profile, three lines as a smoke test in the gate.
- Criterion 3: the frame clock must tick while ink waits; `pen_frame` is today called only during contact (slice 5 H3), so `penSamples.ts` keeps calling it while `handwriting_waiting()` (implementer, no criterion change).
