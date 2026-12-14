# ADR w7dv: Jog input arming for keyboard and gamepad at the desktop app

**Status:** Proposed 2026-12-14 (architect). It rests on the customer's answers of 2026-12-13:
Frage a9kf B (each device armed on its own), Frage rva5 A plus C (armed per session; loss of
focus, device or connection disarms; 10 minutes idle disarms), Frage v22x A (the app first).
These amend `0118` criterion 11 and its Out of scope. No `needs-customer` question is open. The
split between frontend and core is the architect's choice **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 5 (S5-C1 to S5-C14). The arm clock is shared with slice 6
([ADR 2sak](2sak-connector-input-hooks-jog-device-at-the-connector.md)).

## Context

- The pad's jogs go webview → `curvyo-app::connector_jog` → connector; the webview sends the
  keep-alives and Rust sends none, so a frozen webview stops the head (`0118` adrs J8).
- The browser Gamepad API gives polled snapshots (`navigator.getGamepads()`: `axes` in -1..1,
  `buttons` 0..1, the W3C "standard" layout when known), plus connect and disconnect events.
  Tauri's web views: WebView2 and WKWebView have it; **WebKitGTK on Linux is to be verified**.
- Keyboard events reach the focused element only.

Options for where devices are read:
- **A. The webview reads (Gamepad API, key events); a pure machine in core decides** (chosen).
  No new dependency; keep-alive stays in the webview; the safety rules are Rust with tests.
- **B. `curvyo-app` reads gamepads with `gilrs`** (MIT OR Apache-2.0). Rejected: a new
  dependency tree (udev/evdev on Linux, platform code on each OS), a second input path beside
  the webview's, and a Rust-side keep-alive that a frozen webview would no longer stop.
- **C. Everything in TypeScript.** Rejected: the arm, neutral and idle rules are safety rules;
  they belong in core tests the customer reads (`CLAUDE.md` §4 review guide).

## Decision

1. **The arm clock is one type for the app and the connector**, `connector-core::jog_arm`:
   ```rust
   pub const ARM_IDLE: Duration = Duration::from_secs(600);
   pub struct ArmClock { last_input: Duration }
   impl ArmClock { pub fn arm(now: Duration) -> Self; pub fn touch(&mut self, now: Duration);
       pub fn expired(&self, now: Duration) -> bool; pub fn remaining(&self, now: Duration) -> Duration; }
   ```
   Time is passed in; nothing reads a clock (S5-C10, S6-C4).
2. **The device machine is pure**, `connector-core::jog_devices` (wasm32, no I/O):
   ```rust
   pub enum DeviceId { Keyboard, Gamepad(u32) }          // the Gamepad API's index
   pub struct Mapping { /* stick, D-pad, triggers, step button: indices; deadzone 0.05..=0.5 */ }
   pub enum Input { Snapshot { id: DeviceId, axes: Vec<f32>, buttons: Vec<f32> },
       Key { code: JogKey, down: bool }, Arm(DeviceId), Disarm(DeviceId), Gone(DeviceId),
       PadFocus(bool), WindowBlur, Machine(MachineFact), Tick }
   pub enum JogOut { Hold { axis: JogAxis, direction: JogDirection }, Keep, Release,
       StepChanged(usize), Disarmed { id: DeviceId, cause: DisarmCause } }
   impl JogDevices { pub fn input(&mut self, input: Input, now: Duration) -> Vec<JogOut>; }
   ```
   - **Disarmed devices emit nothing** (S5-C2): no `Hold`, `Keep` or `Release`, whatever comes.
   - **Arming moves nothing**; a device emits only after every mapped axis and button has been
     neutral once since it was armed (S5-C3).
   - One held jog at a time over all devices, one axis at a time (the dominant stick axis);
     a second device waits until the first releases. Release, a stick back inside the deadzone,
     or a lost device gives exactly one `Release` (S5-C6).
   - `WindowBlur`, the pad losing focus, `Machine(Stop | JobStarted | Hold | Alarm | Lost |
     MachineChanged)` disarm **every** device and release a held jog (S5-C7, C9). `Gone(id)`
     disarms that device only (S5-C8).
   - `Arm` is refused while a job runs, except in the tool-change hold; a device armed before
     the hold began cannot jog in it (S5-C11; the job start already disarmed it).
   - `Tick` checks each device's `ArmClock`; any input of a device touches its own clock only
     (S5-C10). The keyboard emits only while `PadFocus(true)` (S5-C5).
   - Start and Back are never mapped to a job action; no button stops a job (S5-C4).
3. **The frontend is the reader and the sender, nothing more.**
   - `frontend/src/lib/jogDevices.ts`: while the Jog tab is shown and the window is focused, a
     `requestAnimationFrame` loop reads `getGamepads()`, passes snapshots, keys, focus and blur,
     connect and disconnect, and `performance.now()` to the session, and turns each `JogOut`
     into the existing jog calls (`Hold` → `Jog` with `hold`, `Keep` → `JogKeep`, `Release` →
     `JogStop`). Steps and speeds are the pad's (ADR 3yy1), so every clamp of S4-C5 and S4-C6
     applies.
   - The session wrapper `editor-wasm` `session/machine_pane/devices.rs` holds one
     `JogDevices` per window; it is never saved (S5-C13).
   - Mapping, deadzone and step per device: `localStorage` (`curvyo.jog-devices`), keyed by the
     Gamepad API's `id` string; never in the project or the profile.
   - **No Gamepad API** (`navigator.getGamepads` missing): the Devices row lists only the
     keyboard and says "No gamepad support in this window"; nothing falls back (spec slice 5).
4. **The connector does not know the app's arm.** It sees ordinary owner jogs, so every rule of
   `0118` criteria 8 to 14 and slice 4 holds unchanged, and a member is refused as today
   (S5-C12).
5. **Tests.** Core: `ArmClock` and `JogDevices` table tests with an injected clock (arm, neutral
   gate, deadzone, release, blur, gone, idle, job start, change hold); a property test that a
   disarmed machine never emits. Frontend: injected `getGamepads` and key events drive the real
   wasm machine (S5-C14). io: a recording controller shows zero bytes for every disarmed case.
   A spike on the Linux build checks WebKitGTK's Gamepad API before the slice starts; its result
   goes into this ADR.

## Consequences

- No new dependency; the Linux gamepad path depends on WebKitGTK's support (and its
  `libmanette` build option). If it is missing there, the maker on Linux uses the keyboard or
  the connector route of slice 6.
- A frozen webview still stops the head (the dead man), and a frozen tab loop can neither start
  nor keep a jog.
- The arm rules for app and connector are one clock and one constant.

## Concepts this touches

`specs/0118` criteria 11, 18 and Out of scope (amended by rva5); ADR 3yy1 (pad, typed values);
ADR 2sak (connector arm); ADR me2y (session state).

## Built differently (slice 5, 2026-12-14, implementer)

- **`JogOut` is `Press { key }`, `Release`, `StepNext`, `Disarmed`**, not `Hold`, `Keep` and `Release`: the page feeds a device press into the pad's own press reducer (a step within 300 ms, a hold past it, keep-alives, one `0x85`), so no second hold implementation exists. The key is a screen key (`PadKey`); the page maps it to an axis with the origin corner. `Input` gained `Seen`, `Blocked` and `SetMapping`, and `WindowBlur` has the sibling `PaneBlur`.
- The reading of a snapshot is its own module, `jog_gamepad.rs`.
- **The spike is open:** the Gamepad API was not verified in the desktop web view (no gamepad on the build machine); see `docs/technical-debt.md`.
