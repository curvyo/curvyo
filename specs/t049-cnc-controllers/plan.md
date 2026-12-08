# Plan: t049 CNC controllers

Implementer, 2026-12-08. All four slices in one branch `story/cnc-controllers` (criteria 1 to 31).
Every controller is "Untested on hardware, verified by golden files only" (Frage fw2m A): the
goldens follow the documentation below and nothing else. The G-code file carries no status line
(CC6); the status is data on `Dialect` (`hardware: Option<&str>`, CC2).

## Affected crates

- `curvyo-cnc-core`: `gcode/rules.rs`, `gcode/mod.rs`, `gcode/chords.rs` (new), `gcode/text.rs`,
  `gcode/manual_change.rs`, `gcode/dialects/` (seven new files), `profile_file.rs`, tests and
  fixtures.
- `curvyo-document-core`: `format_version` 108 (doc block, constant, 14 laser export goldens).
- `curvyo-editor-wasm`: `machines/fields.rs`, `machines/mod.rs` (`PickRowView.status`,
  `selected`), `cnc/export.rs`, `cnc/tool_order.rs`, tests `cnc_page_format_v108.rs`, guard arms.
- `curvyo-app`: the save dialog filter name (`file_type` plus status).
- `curvyo-connector-io`: six goldens in `grbl_virtual_cnc.rs`.
- `frontend`: `InlinePickList`, `MachineBody.tsx` `ChoiceField`, pick types.
- Docs: `docs/guides/adding-a-machine-type.md`, `docs/design-system.md`, `docs/requirements.md`.

## Tasks

1. [x] Documentation pass per controller (below). Criteria 7, 12, 30.
2. [ ] `Rules`: `DwellUnit::{Milliseconds, SecondsWord}`, `CommentStyle`, `ArcWords`, `end`,
   `ChangeStyle::ManualPause { stop, probe }`; writer reads them (tests first). Criteria 17 to 20, 25, 26.
3. [ ] `Dialect.hardware`, `probe()`, `OutputFormat::hardware_tested()`; table tests (criteria 15, 25, 30, 31).
4. [ ] Seven descriptor files and registry lines; GRBL twins share GRBL's `Rules`. Criteria 1 to 4, 9 to 11, 16, 21, 26.
5. [ ] Goldens `cnc_<key>_{two_parts,drill_peck,tool_change}`; word lists, reader support
   (`;` comments, `G4 S`), chords test. Criteria 2, 3, 7, 13, 17 to 20, 22, 27.
6. [ ] `format_version` 108, record format 14, `cnc_page_v108.curvyo` and damaged variant. Criteria 5, 6, 14, 24, 29.
7. [ ] Wasm: twelve rows with status and `selected`, save dialog type line, probe and Connection
   facts. Criteria 1, 8, 11, 23, 30.
8. [ ] Frontend: two-line rows, option names, focus return, button name.
9. [ ] Virtual GRBL goldens for the twins (criterion 4). Docs. Gate.

## Documentation per controller (what each word follows)

Sources fetched 2026-12-08. "unverified" cells keep the spec's conservative word.

### Duet / RRF (read against its documentation)
Source: https://docs.duet3d.com/User_manual/Reference/Gcodes (the GCode dictionary text
https://forum.duet3d.com/assets/uploads/files/1698193016508-duet3d-gcode-dictionary.txt).
- `G4`: "P time in milliseconds, S time in seconds" -> `Milliseconds`.
- `M30`: "Delete a file on the SD card" (not a program end). `M2` exists from 3.5b1 and "behaves
  just like M0". **Deviation:** `end` is empty (spec table said `M30 (verify)`, ADR CC1 warned).
- `M0`: runs stop.g/cancel.g, motors idle, heaters off; `M1` runs sleep.g: neither pauses a job.
  `M226`: "Initiates a pause ... intended for use in the GCode file being printed". **Deviation:**
  the pause word is `M226` (spec said `M0` where documented).
- Comments: `;` always; `( )` "in CNC mode only". The header is written before `M453`, so
  `Semicolon` is required.
- `M453`: "Switches to CNC mode", no parameters in RRF 3.3 and later. `M3 S<rpm>`, `M5` as the
  active tool's spindle (error without an active tool or spindle: a note, no new word).
- `G17` (3.3beta1 and later), `G21`, `G90`, `G94` ("CNC specific. Supported from 3.5"). `G2`/`G3`
  "center point at (X=current_X+5 ...)": incremental IJ.
- No `M6` (tool change is `Tn`), no `G40`/`G49`/`G80`/`G43`, no canned cycles documented: `Plain` drills.
- Probe: `G38.x` uses the probe's configured feed (`M558 F`), ignoring our `F`; `G10 L20`'s `P` is
  "coordinate system number" with no `P0` documented. **Deviation:** `probe: false` (spec: only
  if the same word; it is not). No probe fields, no stick-out line.

### Smoothie (read against its documentation and source)
Sources: http://smoothieware.org/supported-g-codes (current table) and the Smoothieware source
`src/modules/robot/Robot.cpp` (`case 4` G4, `case 10` G10).
- `G4`: "In grbl mode P is float seconds" and "in reprap P is milliseconds"; `S` is `get_int`
  whole seconds in both modes. **Deviation from criterion 17 and CC1:** `G4 S<whole seconds>`
  (rounded up) is the only word right in both modes; `P3000` would be 50 minutes in grbl mode.
  New `DwellUnit::SecondsWord`.
- `M30`: "Delete file from SD card". `M0`/`M1`: "do not appear to implement" them. **Deviation:**
  `end` empty; pause word `M600` ("Suspend the print after queued moves finish"), resume `M601`.
- Comments: "begin at a semicolon" only. **Deviation from CC1:** `Semicolon` (no `( )` documented).
- `G2`/`G3` "relative coordinates IJ"; `G17`, `G21`, `G90`, `G91`, `G94`, `G38.2`, `G10 L20`
  (source: `P0` is the current system) documented: `probe: true`.
- No canned cycles in the current table: `Plain`. Note "a space in front of a line affected by a
  modal G code": every written motion carries its `G`, a test asserts no line starts with an axis letter.

### Masso (partly read against its documentation)
Sources: https://docs.masso.com.au/cam-post-processors, https://docs.masso.com.au/supported-g-codes/g04-dwell,
https://sherline.com/?p=64254.
- `G04` unit "Milliseconds", example `N10 G04 P2000` "Pauses for 2 seconds". **Deviation from
  criterion 11:** `Milliseconds`.
- "MASSO does not use G43 (tool length offset) or G49". **Deviation:** `M6(None)`, preamble
  without `G49` (`G40 G80` only). `T<n> M6` order is required (Sherline page): kept.
- Listed: `G17 G21 G40 G80 G81 G83 G90 G94 G98 M3 M5 M6 M30` ("end the program and rewind"),
  `( )` comments. `G91.1` and `G64` are not listed, so not written.
- Unverified: IJ semantics (page did not load), the extensions (`.nc` kept).

### UCCNC (read against the user manual)
Source: http://www.cncdrive.com/UCCNC/UCCNC_usersmanual.pdf (sections 4 "Supported codes", M-codes,
settings).
- `G4`: "keep the axes unmoving for the period of time in milliseconds"; setting "Measure dwell in
  seconds instead of msec: By default ... milliseconds". **Deviation from criterion 11:**
  `Milliseconds` and a header note naming the setting.
- Supported groups: `G4`, `G0` to `G3`, `G73`, `G80` to `G83`, `G17`, `G90`/`G91`, `G94`, `G40`,
  `G43 H`, `G49`, `G98`, `G64`; `M3`, `M5`, `M6` ("M6 T2"; also `T` before), `M30` ("stop the
  program and rewind"). No `G91.1`: not written. Comments in `( )`.
- Unverified: whether IJ is incremental (the manual says "I and J specifies the center"; RS274
  default kept), the extension.

### GRBL M3 and GRBL-STM
- GRBL M3: Frage 58ma default A, writes GRBL's rules. Source for `M3 S` mills: GRBL 1.1 wiki
  (https://github.com/gnea/grbl/wiki/Grbl-v1.1-Commands), unverified for the customer's list item.
- GRBL-STM: https://relatedrepos.com/gh/usbcnc/grbl ("port of GRBL 1.1 to STM32F103") and
  https://www.github.com/thomast777/grbl32 ("refer to gnea/grbl for the core GRBL codes"): same G-code.

### Generic
Conservative by definition (criterion 26): the words every controller reads; nothing to verify.
`probe: false`, `M0` pause, chords for arcs, `G4 P<s>` with a decimal point.

### Criterion 12: Mach3, Mach4, LinuxCNC
- LinuxCNC: https://linuxcnc.org/docs/html/gcode/g-code.html confirmed `G4 P` in seconds, `G43`
  without `H` = "currently loaded tool", `G64 P`, `G83` with `Q`/`G98`, incremental IJ by default.
  No difference: golden unchanged.
- Mach3 and Mach4: the manual PDF could not be read here (compressed, no text layer for the
  extractor). **Unverified**, goldens unchanged, no re-cut, so the 0.01 mm re-cut test has nothing to compare.
- grblHAL and GRBL: unchanged.

## Deviations from the spec and the ADRs (documentation wins)

| Controller | Spec / ADR said | Written | Because |
|---|---|---|---|
| Duet | end `M30`/`M2`, pause `M0`, probe if same | no end line, pause `M226`, no probe | `M30` deletes a file, `M0`/`M2` stop the job, `G10 L20 P0` and the probe feed are not the same words |
| Smoothie | `G4 P` ms, `( )`, `M0`, `M30`/`M2` | `G4 S` whole seconds, `;`, `M600`, no end line | grbl mode reads `P` as seconds; only `;` documented; `M0` not implemented, `M30` deletes a file |
| Masso | `G4 P` seconds, `G43 H` | `G4 P` ms, no `G43`, no `G49` | Masso docs: `P` is milliseconds, "does not use G43 or G49" |
| UCCNC | `G4 P` seconds with a point | `G4 P` ms plus a header note | manual: ms by default, setting "Measure dwell in seconds" |
| Mach3, Mach4 | check word by word | unchanged | manual unreadable here: unverified, goldens byte-identical (criterion 12: nothing re-cut) |

Unverified cells: Mach3 and Mach4 (all words), Masso IJ semantics and extension, UCCNC IJ semantics
and extension, GRBL M3 meaning, Smoothie `( )` comments (not used), Smoothie `S` with a fraction
(whole seconds written, rounded up), RRF `M3 S` needs an active tool with a spindle (`M453` only
switches the mode, the user's `config.g` must define the spindle).

Attribution note: the lead asked for `Co-Authored-By: Claude Fable 5.2`; this run's model is
Sonnet 5.5, so the commits carry the accurate trailer.

## Validation
`cargo nextest run --workspace -E 'package(<crate>)'` per crate, then the full gate of CLAUDE.md §7.
