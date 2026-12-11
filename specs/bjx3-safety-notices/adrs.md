# ADRs for bjx3 safety notices

Architect, 2026-12-09, for `specification.md` as it stood on 2026-12-09 (Fragen hrfc B and 0mzd A
answered; 6aa3, gnxz and cqw4 designed on their defaults A, A and A). Everything is a
**(Proposal)** unless it quotes a criterion, an ADR or a customer answer.

**No new numbered ADR.** The notice adds nothing to:
- the project file, records or the library;
- the connector protocol;
- the crates, dependencies or traits.

**No `format_version` or record bump.** The tick is a per-device preference, like the collapsed
panel (`frontend/src/lib/panelCollapsed.ts`).

**Only Frage 6aa3 C would need an ADR:** a tick synced through the library is data leaving the
machine, so it would be `needs-customer`. The default A needs none.

## ADRs and specs this feature depends on

- **`0134`** (the armed press of Send to machine) and **`0118`** (Machine controls Start, Frame,
  and criterion 9: laser off during every motion).
- **ADR 0098** (the Machines tab on every page kind).
- **ADR 0011** §3 (crate edges): the texts go into a crate the editor already depends on (S1).

## Decisions

**S1. Texts and the show rule** (`curvyo-library-core`, new module `safety_notice.rs`; criteria 5
to 7, 9, 11).
- **Why this crate.**
  - It holds `Family` (`record_kind.rs`), the one family key shared by every machine family, and
    it is pure and wasm32.
  - `curvyo-editor-wasm` already depends on it, so no edge changes (ADR 0011 §3).
  - The crate doc comment gains one sentence for this module.
- **Rejected:**
  - a `safety_notice` module per family crate: the same `Hazard` type twice;
  - `curvyo-ui-core`: the pen, node and selection interaction layer, whose doc names that one
    responsibility; the texts are data about families, which is where library-core's `Family`
    already lives;
  - the TypeScript: the customer reads the `.rs`, and the spec asks for a core test.
- **Data:**
  - `Hazard { word, consequence, lines: &[&str] }`;
  - `Notice { version: u32, hazards: &[Hazard], closing: &[&str] }`, where `closing` holds the two
    responsibility lines of Frage 0mzd;
  - `notice(Family) -> Option<&'static Notice>`. It returns `Some` for Laser in slice 1, Cnc in
    slice 3, and `None` for Cutter and Embroidery until slice 4.
- **Amended (as built).** `Hazard { word, text }`; `Notice` gains `heading`. Shape test: at most 8
  hazards, each line (word included) at most 70 characters; the (version, sha256) pin stays.
- **Rule:** `shows(family, ticked: Option<u32>) -> bool`. It is true when the family has a notice
  and `ticked` is not its current `version`, so an older tick never hides a newer text (Frage
  gnxz A).
- **A guard against silent text edits.** A test hashes each notice's text and compares it with a
  pinned `(version, hash)` pair. Changing the words without raising `version` fails the test
  (criterion 11).
- **Shape test.** A second test checks every hazard: one consequence line and 2 to 4 imperative
  lines, ASCII English (criterion 9).

**S2. The tick on this device** (Frage 6aa3 A; criteria 7, 8).
- **Storage.** Webview `localStorage`, key `curvyo.safety-notices`, value
  `{"laser": <version>}`. It is guarded as `panelCollapsed.ts` is.
  - Storage that cannot be read, or a damaged value, means **show the notice**: the safe
    direction.
  - A storage write that fails changes nothing else.
- **Turning the notice back on.** The "Show before starting" switch removes the family's entry.
- **Browser build.** `localStorage` belongs to the origin, and the browser app is served by each
  connector. So the tick holds per browser and connector address, not per app install. A private
  window shows the notice every time. This is accepted, since it errs towards showing.
- **Never written** to the `.curvyo` file, a record or the library. A test reads all three
  (criterion 8).

**S3. Where the notice is shown** (criteria 1 to 4, 10, 12). The frontend owns the inline
checklist:
- in `SendToMachine.tsx` at the arming step;
- in slice 2, the Start of `MachineControls.tsx`.

The editor exports `notice(family)` and `shows(..)` through wasm. The notice changes nothing that
is sent:
- not the job, the gate, the G-code or the connector;
- the connector does not enforce it (spec Out of scope).

**Consequence: two starts bypass the notice.** Neither runs in the app, which is in line with Out
of scope:
- `curvyoctl confirm-start`;
- Enter at the host under `--require-local-start`.

**S4. Frame covers the Start** (Frage hrfc B; slice 2).
- **Where it is kept.** A per-connector flag `frameConfirmed` in the frontend's `connectorLink.ts`
  entry, the one source of a connector's state in the page. It is held in memory only.
- **What clears it:**
  - the job's end (`Done`, Alarm);
  - a change of `Link`, a lost watcher or a reconnect;
  - the page moving to another machine;
  - the app closing.
- **A rule with no subject yet:** see finding 1.

## Slice order

1. **Slice 1, the first one the customer can try end to end** (criteria 1 to 12 plus the Machines
   tab switch; one PR, no format change). The commits:
   - (a) core: `safety_notice.rs` with the laser text and the tests;
   - (b) the wasm export;
   - (c) frontend: the checklist, the tick, the switch.

   To try it: the fake connector, press Send twice, tick, then turn it back on.
2. Slice 2: Machine controls Start. Frame waits for `0140` (finding 1).
3. Slice 3: the CNC text, data only. It can join slice 1 if the PO wants, because the GRBL-family
   CNC Send already exists.
4. Slice 4: plotter and embroidery texts.

## Findings for the PO (each with its default)

1. **"Frame with the laser on" does not exist.** `0118` criterion 9 keeps the laser off for every
   motion, Frame included. Frage 310 put a laser-on frame into `0140`'s frame loop, and `0140` is a
   Draft. So slice 2's Frame part and "Frame covers the Start" have nothing to attach to today.
   - Default: slice 2 builds the Start only. The Frame rule (S4) lands with `0140`.
2. **The one laser-on action outside a job today is the focus pulse** (`0118` criterion 35, when
   the profile's pulse is on). The spec does not cover it. Default: no notice on the pulse (a
   low-power single pulse at standstill). The PO may add it to slice 2.
3. **The switch is in slice 2, but the customer called it required.** Slice 1 would ship a tick
   with no way back. Default: move the Machines tab Safety notices row into slice 1 (small, data
   already there).
4. **"Per app install" in Frage 6aa3** is per browser and connector address in the browser build
   (S2). Default: accept and say so in the spec.
5. **Criterion 9's "fits without scrolling at 1080 px"** is a UX measurement, not a core test. The
   core test checks the shape only. Default: the UX review checks the height.
