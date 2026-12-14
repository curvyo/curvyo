# ADR 3yy1: The jog pad in the Machine pane, with a typed step and speed

**Status:** Proposed 2026-12-14 (architect). It rests on the customer's answers of 2026-12-13:
Frage hcyd (the pad lives only in the Jog tab), Frage a9kf B (each device armed on its own,
slice 5). No `needs-customer` question is open. Message shape, clamp and storage are the
architect's choices **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 4 (S4-C1 to S4-C12). Amends [ADR me2y](me2y-machine-pane-as-a-side-pane-with-session-state.md)
decision 2: the pad moves in **slice 4**, not slice 1. Builds on `specs/0118` adrs J3 to J8 and
`specs/0161` adrs CN40, CN41.

## Context

The jog of `0118` and `0161` slice 8 is built end to end:
- `connector-core`: `jog.rs` (`JogAxis`, `JogDirection`, the closed `JogStep` with its feed,
  `TravelBox`, `clamp`, `JOG_DEAD_MAN` = 300 ms), `machine/jog.rs` (states, one queued step, the
  dead man, `cancel_jog` → `ControllerCommand::JogCancel`).
- `connector-io`: `grbl/jog.rs` (laser off first, `$J=` lines, feed capped at `$110`/`$111`/`$112`,
  XY travel clamp when homed, hold increments at most 250 ms ahead, `0x85` until GRBL stands),
  `hub/motion.rs`, `session/motion.rs` (a closed connection ends a hold).
- `curvyo-app`: `connector_jog.rs` (the webview sends the keep-alives; Rust sends none).
- `frontend`: `panel/JogPad.tsx` inside `panel/MachineControls.tsx` (the Operations footer).

`Message` is `#[serde(tag = "type")]` **without** `deny_unknown_fields`: an older connector
ignores unknown fields of a known variant. A typed distance added to `Jog` would therefore be
dropped silently by an older connector, which would move by the closed step instead.

Options for the typed step and speed:
- **A. A new variant `JogBy`** (chosen). An older connector answers `UnknownType`; the app then
  disables the two fields with the cause in words. `Jog` stays byte for byte (S4-C10).
- **B. Optional `distance` and `feed` on `Jog`.** Rejected: silent fallback to another distance
  on an older connector (above).
- **C. More closed steps.** Rejected: the customer asked for typed values (`0118` Frage 315 B).

## Decision

1. **One pad, one place.**
   - `frontend/src/components/panel/JogPad.tsx` moves (git move, not a copy) to
     `components/machinePane/JogTab.tsx` with its hooks (`useJogView`, `lib/jog.ts`).
   - `MachineControls.tsx` no longer renders the pad. The footer toggle, its state and every
     line only the footer pad used are deleted in the same PR.
   - The Operations toolbar keeps a **Jog** button that sets the side-pane slot to
     `machine { profileId, tab: "jog" }` (me2y decision 1) and looks pressed while the pane shows
     that tab. The laser's Frame row stays in the Operations controls.
   - A member has no Jog tab; the connector still refuses with `OwnerRequired` (access kind
     `Motion`, unchanged).
2. **`JogBy`** (protocol 1, additive), access kind `Motion`:
   ```rust
   JogBy { axis: JogAxis, direction: JogDirection, distance: Millimetres, feed: Feed,
           #[serde(default, skip_serializing_if = "Not::not")] hold: bool }
   ```
   - `distance` is `> 0` and at most 10,000 mm (`within_reach`), `feed` `> 0`; else `Malformed`.
   - The job machine treats it as `Jog` with these two values instead of `step.distance()` and
     `step.feed()`: same states, same queue of one, same dead man, same `0x85`. Internally
     `machine/jog.rs` takes `(distance, feed)` for both variants; `Jog` maps its step first.
   - The closed steps keep sending `Jog`, so every existing byte and test stays (S4-C10).
3. **The clamp is pure and shown** (S4-C5), new module `connector-core::jog_entry`:
   ```rust
   pub struct TypedJog { pub distance: Millimetres, pub feed: Feed, pub clamps: Vec<JogClamp> }
   pub enum JogClamp { Speed { key: SettingKey, max: Feed }, Distance { key: SettingKey, max: Millimetres } }
   pub enum EntryError { NotPositive, NotANumber, TooLarge }
   pub fn typed_jog(step: &str, speed: &str, axis: JogAxis, table: &ControllerSettings)
       -> Result<TypedJog, EntryError>;
   impl JogClamp { pub fn words(&self) -> String; } // "Speed clamped to $110 = 5,000 mm/min"
   ```
   - The feed is capped at the axis' `$110`/`$111`/`$112`, the distance at the axis' travel
     (`$130`/`$131`/`$132`). An unknown setting caps nothing and adds no clamp.
   - A golden table test covers every row of S4-C5. The editor-wasm session calls it while the
     maker types; the value sent is the clamped one.
4. **The connector clamps again** (S4-C6; it never trusts the client):
   - The feed cap of `grbl/jog.rs` (`capped`) applies to `JogBy` unchanged.
   - `TravelBox` gains Z: `[-$132, 0]` when `$132` is known (the one travel type; ADR sznq's
     `check_path` and ADR k08s's pattern use it too). `clamp` then clamps Z like X and Y when
     homed; today Z is only bounded by GRBL's soft limits.
   - **Not homed:** the machine position is not tied to the travel, so the connector clamps
     only the distance to the travel's size. GRBL's soft limits (`error:15`) or an alarm then
     end the jog with the controller's words and no further byte (SIM-J1).
5. **Laser Z** (S4-C9): the pad draws the Z column only when the profile says `motorised_z`.
   The connector does not know the profile; the editor-wasm session refuses a Z jog on such a
   laser before anything is sent (a wasm test proves zero calls). Every jog keeps the laser-off
   guarantee of `grbl/jog.rs` (`M5`, `M9` first).
6. **Where state lives.**
   - Typed step and speed: `localStorage` per computer and per profile id
     (`curvyo.jog.<profileId>`), never in the project or the profile (S4-C12).
   - The pad's enabling per role and state: editor-wasm `session/machine_pane/jog.rs`, beside
     `enabling.rs`.
   - The head on the canvas (S4-C11): the Status' `machine_position` and `work_offset`, drawn by
     the overlay `0118` 2b already uses for Frame. Opening or switching to the tab sends only
     `GetStatus`.
7. **Tests.** Core: `typed_jog` golden; `JogBy` through the job machine (states, dead man,
   queue); the Z box. io: recording controller for `JogBy` bytes and the unhomed case. Wasm: the
   pad's enabling per role and state. Frontend: the Operations footer has no pad, the Jog button
   opens the tab. The `0118` and `0161` jog tests run unchanged.

## Consequences

- A connector older than this slice still jogs with the closed steps; only the typed fields are
  off there.
- `format_version` and the record formats are unchanged; only `localStorage` grows.
- The pad is reachable only through the pane. A maker who used the footer pad presses Jog once
  more; that is the customer's choice (Frage hcyd).

## Concepts this touches

ADR 0035 (protocol 1 additive), ADR me2y (side-pane slot, decision 2 amended), ADR fv64
(`ControllerSettings`, `SettingKey`), `specs/0118` criteria 8 to 21, `specs/0161` criteria 95 to
105, `qg91` (`motorised_z`).
