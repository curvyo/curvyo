# ADR 2sak: Connector input hooks: a jog device at the connector

**Status:** Proposed 2026-12-14 (architect). This is ADR `connector-input-hooks` of
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 6 (S6-C1 to S6-C10). It rests on the customer's answers: Frage f7gq A (executable hooks
installed by root, enabled by name with integers, ADR gy9m), Frage v22x (app first, then the
connector), Frage rva5 A plus C (arm, 10 minutes idle). It reads f7gq A as covering an input
hook, because nothing new is installed by the network and the hook gets no more rights than an
add-on hook; so it is not `needs-customer`. Everything else is **(Proposal)**. A sibling of
[ADR gy9m](gy9m-connector-hooks.md); extends [ADR xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md)
(origin check) and [ADR 0071](0071-connector-api-ctl-and-maintenance-mode.md) (config, unit).

## Context

gy9m's hooks are **short-lived and driven by the connector**: one call per event, a 5 s kill, no
network, no identity. An input hook is the other way round: it runs as long as the connector,
reads a device and **sends** jogs. The criteria ask that it holds a client token like any client
(S6-C1), that the connector applies the app's rules to it (S6-C2), and that the workspace gains
no crate and no dependency (`Cargo.lock` unchanged).

Facts: the Pi unit has `DevicePolicy=closed` (only `ttyUSB`, `ttyACM`); reading
`/dev/input/eventN` needs only `open` and `read` (24-byte `input_event` records on 64-bit
Linux), while grabbing a device or creating a uinput device needs `ioctl`. `libc`, `nix` and
`rustix` are in `Cargo.lock` only as transitive dependencies; adding one to a workspace crate
changes `Cargo.lock`.

Options:
- **A. A long-running hook started by the connector, connecting back as a client with a token
  the connector mints** (chosen). Same session code, roles, states and refusals as the app.
- **B. A pipe protocol between connector and hook, no token.** Rejected: a second, special
  path into the hub, and S6-C1/C2 ask for a token.
- **C. Its own systemd unit with a hand-placed token.** Rejected: shell work on the Pi
  (Frage 242), a second unit to keep in step.
- **D. The connector reads evdev itself.** Rejected: device code inside the connector; S6-C1
  asks for its own program.

## Decision

1. **Install and enable as gy9m.** The binary ships with the connector package as
   `/usr/lib/curvyo-connector/hooks/jog-input` (root, 0755); a maker's own input hook goes into
   `/etc/curvyo-connector/hooks/`. gy9m R2's folders and ownership verdict and R7's audit line
   apply unchanged. Nothing on the network installs, uploads or names a path.
2. **Configuration**, `connector.toml`, config **format 7** when present (format 6 is sznq's
   point lock keys):
   ```toml
   [[inputs]]           # at most 1 (Proposal)
   id = "dial"          # [a-z0-9-]{1,32}
   hook = "jog-input"   # an installed hook's name
   args = [2]           # at most 4 integers 0..=1,000,000 (here: the first step's index)
   ```
   `curvyoctl hook add <name> [--id <id>] [--arg <n>]...` and `hook remove <id>` edit this
   through `GetConfig` and `ApplyConfig` (owner); no new message. When an `ApplyConfig` adds an
   entry, the connector **mints a client** `hook-<id>`, role owner, marked `hook = "<id>"` in
   the client store, and logs `input-hook-added <id> <client>`; removing the entry revokes it.
   The role can be changed like any client's, which is how S6-C2's member case is set up.
3. **Lifetime.** In configured mode only (maintenance and foreground run no hook), the connector
   starts each input hook once it listens, and restarts it after an exit with a back-off of 1, 2,
   4 ... 60 s (injected clock in tests). Spawn as gy9m R3 (no arguments, cleared environment,
   `/` as working directory, process group), but **no time limit**. The environment, every
   value formatted by the connector: `CURVYO_HOOK_PROTOCOL=1`, `CURVYO_HOOK_KIND=input`,
   `CURVYO_INPUT=<id>`, `CURVYO_ARGS`, `CURVYO_CONNECTOR=<ip:port>` (the address the connector
   listens on; loopback when it listens on a wildcard; xw54's same-host rule counts both as
   local),
   `CURVYO_CONNECTOR_PIN=<SPKI hex>`. The token is the first line on **stdin**, never in the
   environment; stdin stays open, and its end tells the hook that the connector is gone.
4. **Who the hook is.** It greets with `Hello.software = "curvyo-hook"` and authenticates with
   its token. The session takes the kind from the **client record**, not from `Hello`: a
   `hook`-marked token is kind `Hook` whatever it greets with. `ClientKind` gains `Hook`;
   `Peer` gains `hook: bool`. `Hook` counts as `App` in xw54's `lock_change` and in the
   `ApplyConfig` lock check, so a hook never locks, unlocks or arms. Everything else is the app's
   path (S6-C2).
5. **The arm is connector state**, in the job machine, never persisted (S6-C3, C4, C6):
   - `Machine.hook_arm: Option<ArmClock>` (ADR w7dv's clock, `ARM_IDLE` = 10 min).
   - Every message of access kind `Motion` from a `hook` peer (`Jog`, `JogBy`, `JogKeep`,
     `MovePath`, `GoToPoint`, `SetZero`) without a live arm gets the new `ErrorCode::NotArmed`
     and **zero bytes**; an accepted one touches the clock. `JogStop` is always taken.
   - Disarm on: `DisarmJog`, expiry, a job start, Hold, Alarm, a lost controller, the hook's
     session closing (device unplugged or process ended; its held jog is cancelled with `0x85`
     by the existing close rule), and connector restart (memory only).
   - `Status` gains `hook_armed: bool` (left out when false), shown to every client as
     "Armed (hook)" (S6-C8).
6. **Arm messages** (protocol 1, additive), new access kind `Arm` (owner):
   `ArmJog`, `DisarmJog`, `GetJogArm`, each answered
   `JogArm { armed: bool, remaining_s: Option<u32>, by: Option<String> }`. The rule is pure,
   beside xw54's `lock_change`:
   ```rust
   pub enum ArmChange { Arm, Disarm, Status }
   pub fn arm_change(change: ArmChange, role: Option<Role>, kind: ClientKind, local: bool)
       -> Result<(), ErrorCode>;
   ```
   A member gets `OwnerRequired`; `Arm` needs kind `Ctl` **and** `local` (xw54's same-host
   rule), else the new `ErrorCode::ArmLocalOnly`, so neither the app nor the hook can arm;
   `Disarm` and `Status` are any owner's. `admin.log` gets one line per call (S6-C7):
   `jog-armed`, `jog-disarmed` (with the cause, also for the connector's own disarms) and
   `jog-arm-status`, each with client and time. `curvyoctl jog arm|disarm|status` (`curvyo-connector-ctl/src/jog.rs`).
7. **The hook program; no new crate.** A binary beside `curvyo-hook-pwm-sysfs`:
   `curvyo-connector-server/src/bin/curvyo-hook-jog-input.rs`, `cfg(unix)`, refusing to start on
   a target whose `input_event` is not 24 bytes.
   - Pure, `connector-core::input_event`: `decode(&[u8; 24]) -> InputEvent { kind, code, value }`
     and `DialMap`, which turns events into jog intents: `REL_DIAL`/`REL_WHEEL` ticks → one
     `Jog` step each on the selected axis; a button cycles the axis, another the step; `ABS_HAT0X`
     / `ABS_HAT0Y` (-1, 0, 1) → a held jog with `JogKeep` every 100 ms and `JogStop` at 0.
     Analog sticks are not mapped (their range needs an `ioctl`).
   - I/O, `connector-io::hooks::jog_input`: picks devices under `/dev/input/by-id/` that are
     gamepads (`*-event-joystick`) or dials (`REL_DIAL` without `REL_X` in
     `/sys/class/input/eventN/device/capabilities/rel`), reads with plain `std::fs::File`
     (`read_exact`, no grab, no `ioctl`, no `unsafe`), connects with `client::connect`, and
     exits with code 4 when the device is gone (`ENODEV`) and 0 at the end of stdin. Only
     events while `Status.hook_armed` is true are sent; the connector enforces it anyway.
   - **The stand-in:** an optional first argument is a device file to read instead of scanning
     (the connector never passes arguments, gy9m R3), as pwm-sysfs's sysfs root (gy9m R9).
8. **The unit on the Pi** (guide `docs/guides/connector-hooks.md`, not CI): a drop-in
   `DeviceAllow=char-input r` and `SupplementaryGroups=input`, as gy9m fact 5's PWM drop-in.
9. **Tests** (S6-C9, C10):
   - *Every push:* core goldens for `decode` and `DialMap`; `arm_change` table; the job machine
     with an injected clock (no arm → zero bytes, 10-minute expiry, every disarm cause). One
     end-to-end test in `curvyo-connector-server/tests/input_hook.rs` (`cfg(unix)`): an
     in-process configured connector with `--hooks-dir`, a wrapper hook
     `exec <built binary> <fifo>`, a FIFO made with the `mkfifo` command (std has no `mkfifo`,
     and `libc` as a dev-dependency would change `Cargo.lock`) and fed with scripted 24-byte
     records (closing it is the unplug), and the recording fake controller.
     No `/dev/uinput` is needed, so CI without it runs these.
   - *Nightly, host:* `input_hook_uinput_nightly.rs` (Linux only) creates a real device with
     `scripts/uinput_replay.py` (Python standard library: `fcntl.ioctl` and `struct`, no
     package, no Rust `unsafe`, `Cargo.lock` unchanged) and replays the same script. The
     nightly Linux job runs `sudo modprobe uinput` and opens `/dev/uinput` to the runner user
     first; the test **fails** when `/dev/uinput` is not writable, it does not skip.
   - *Nightly, QEMU:* a new Linux job `connector-pi (nightly)` cross-builds
     `aarch64-unknown-linux-gnu` (rustup target and the `gcc-aarch64-linux-gnu` linker: CI tools,
     not workspace dependencies), boots a pinned Debian arm64 cloud image (SHA-256 in the job)
     under `qemu-system-aarch64 -M virt`, installs the connector as the systemd unit with the
     drop-in, and runs the same replay inside the guest as root. The controller is the in-repo
     virtual GRBL on the host over TCP (`grbl-tcp`) until ADR `simulator-integration` pins
     `curvyo/machine-simulations`. This proves rights, device path and start-up.

## Consequences

- A jog dial or gamepad on the Pi jogs with the app closed, only after `curvyoctl jog arm` on the
  host, for at most 10 idle minutes, with the app's rules.
- The hook is trusted code with an owner token (gy9m's trust statement holds, plus that token).
  Revoking it is `hook remove` or the existing client removal.
- Analog sticks, keyboards and grabbing a device are not in this slice; each needs an `ioctl`
  or more mapping and gets its own decision.
- A real Pi and a real dial are never needed in CI.

## Concepts this touches

ADR gy9m (folders, verdict, spawn, audit, contract versioning), xw54 (same-host rule,
`ClientKind`), w7dv (`ArmClock`), 3yy1 (`JogBy`), 0071 decisions 2, 5, 9; `specs/0118`
criterion 18 (dead man).

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): `[[inputs]]` moves into `[[machines]]`, at most one per machine, with ids unique in the whole file. Arming is per
machine. The hook gets `CURVYO_MACHINE` with the machine's id. The connector shows it only that machine, so its messages need
no machine name and cannot reach another one.
