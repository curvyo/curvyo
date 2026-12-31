# ADR gy9m: Connector hooks: machine add-ons driven by the connector

**Status:** Accepted 2026-12-11 (customer: Frage f7gq answered A, executable hooks; architect
draft 2026-12-10); refined 2026-12-12 for the build (section "As built / refined", decision
unchanged). Amended 2026-12-27 by [57jb](57jb-logical-outputs-in-the-machine-config.md): add-on kind
`switch`, the safe value after `end`, the hand switch `SetOutput` and `Addons.value`. It was `needs-customer`: an extension interface on the connector host
(`CLAUDE.md` §3: plugins; ADR 0005 is the editor's plugin model, this is a second, host-side one)
and code that runs with the connector's rights. Nothing is built from it before slice 4 starts;
slice 4 builds option A. Asked by `specs/qg91-machine-heads` slice 4 (add-ons) and the
customer's answer to Frage 908s (2026-12-10, translated): "A+B; it can also be a USB device. I
would propose an installable hook for the connector." Extends ADR 0071 (configuration, messages,
state directory, unit) by notes on acceptance. Choices marked (Proposal) are the architect's.

## Context

An add-on is equipment around a head (spec qg91: air pump first, later enclosure fan, camera,
rotary). The first need is an air pump's **flow** (percent of its output), set per operation, on
the customer's Ortur LM3 behind a connector on a Raspberry Pi.

Frage 908s answered **A+B**: both paths are wanted.
- **B, through the controller,** needs no connector code. `air_assist` already writes `M8`/`M9`
  (ADR 0065). grblHAL boards with an analog output take `M67 E<n> Q<v>`, synchronised with
  motion, and `M68`, immediate (as LinuxCNC; scaling per board, to verify in the slice).
- **A, from the connector host** (PWM on the Pi, or "a USB device"), is what this ADR is about.
  The customer proposes an "installable hook".

Facts that decide the shape:
1. **`connector.toml` is written over the network.** `ApplyConfig` (ADR 0071 decisions 2 and 5)
   comes from an owner on the LAN, through the relay (ADR 0070, m3wr), or from **anyone on the
   LAN during the 30-minute maintenance window** (Frage 243 A). A path, a command or a free-form
   byte string in it is therefore remote input.
2. **The service is sandboxed** (ADR 0071 decision 9): `DynamicUser`, `NoNewPrivileges`,
   `ProtectSystem=strict` (so `/etc` and `/usr` are read-only to it), `DevicePolicy=closed` with
   only `ttyUSB` and `ttyACM`. Anything it starts inherits that.
3. **The customer rejected shell work for setup** (Frage 242: "I don't like ssh"). Recovery from
   lost credentials already needs physical access or a shell once (ADR 0071 decision 8).
4. **The controller buffers ahead.** An `ok` from GRBL means "queued", not "done". A flow change
   made by the connector runs ahead of the head unless the stream is drained first. A dwell
   (`G4 P0`) synchronises the planner in GRBL, so its `ok` arrives after every earlier move
   (to verify against grblHAL and `virtual_grbl`).
5. **Hardware setup on the Pi is needed in every option:** PWM needs `dtoverlay=pwm` in
   `config.txt` (boot partition, editable on the SD card from any computer) and write access to
   `/sys/class/pwm/...` for the service user (Raspberry Pi OS: group `gpio`, to verify; needs a
   unit drop-in); a USB device other than `ttyUSB`/`ttyACM` needs a `DeviceAllow` drop-in.

## Options: what "installable hook" means

**A. Executable hooks, enabled by name (recommended).** A hook is an executable (script or
binary) in a root-owned directory: `/usr/lib/curvyo-connector/hooks/` for the ones we ship (first:
`pwm-sysfs`), `/etc/curvyo-connector/hooks/` for the maker's own. The owner **enables** one in
`connector.toml` by name with up to four integer arguments (`curvyoctl apply-config`, no shell):

```toml
[[addons]]            # at most 2 entries (decision 3: 2 x 5 s ends fit the unit's 15 s stop)
id = "air"            # [a-z0-9-]{1,32}
kind = "air-pump"     # fixed enum; the only kind today
flow = true           # percent steps, or only on/off (0 and 100)
hook = "pwm-sysfs"    # an installed hook's file name, [a-z0-9-]{1,32}, no "/"
args = [0, 0, 40000]  # at most 4 integers 0..=1,000,000 (here: chip, channel, period in ns)
```

- *Install:* our hooks come with the connector package (the same act as installing the
  connector). Own hooks: root copies a file into `/etc/curvyo-connector/hooks/` (shell once, or the
  SD card's root partition), plus a unit drop-in if the device needs one (fact 5).
- *Covers:* anything a program can drive (PWM, USB serial relays, USB HID, vendor tools) without
  a connector release.
- *Cost:* own hooks need root on the host once; a hook is foreign code (security rules below).

**B. Declarative add-ons, driven by the connector's own drivers.** No foreign code. `[[addons]]`
names a built-in `driver`: `pwm-sysfs` (`chip`, `channel`, `period_ns`) or `serial-line` (a
`/dev/serial/by-id/` path from `ListPorts` that is never the controller's port, `baud`, and hex
byte strings `on`, `off`, `flow` with the single placeholder `{p}` = percent as decimal ASCII, at
most 64 bytes each).
- *Install:* nothing on the host beyond fact 5; everything by `curvyoctl apply-config`.
- *Covers:* PWM pins and relays that speak simple bytes over USB serial. A USB HID relay or any
  device with a handshake needs a new driver and a connector release.
- *Cost:* we write, test and maintain drivers for hardware we do not own; the byte template is a
  small language arriving over the network (bounded as above).

**C. Both: B's two drivers plus A's hooks for everything else.** Most coverage, most code: two
ways to do the same thing, two test paths, a larger configuration surface.

**Rejected.**
- *A compiled-in list of device models* ("Ortur air pump v2"): a release per pump; we own none.
- *Hooks uploaded through `curvyoctl` or the app:* an owner token (and through the relay, a
  machine room admin's device) would become code execution on the Pi. Today a stolen owner token
  can run the laser; it must not also get a shell.
- *Hooks active by presence in the directory, no configuration:* shipped hooks could then not be
  chosen or given their pin without a shell.
- *ADR 0005's wasm plugins:* their sandbox has no file system or device access (0005 §7; a grant
  model is its own ADR), `wasmtime` is heavy on a Pi, and 0005 §6 already files "run a
  user-configured program" as interop, not as plugins.
- *A separate network device* (908s C): not chosen by the customer.

## Decision (for option A; B and C differ only where noted)

1. **Security rules** (all options where they apply).
   - **Who installs:** only root on the host. An owner's credential only **enables** an installed
     hook by name (deliberately not "the owner installs": owner tokens also arrive through the
     relay). The connector reads hooks only from the two directories (or `--hooks-dir`, a
     command-line flag only root's unit file or a test sets; refused inside the state directory).
     It refuses a hook, or a directory on its path, that is not owned by root, or is group- or
     world-writable, as sshd's StrictModes; only under `--hooks-dir` may the owner also be the
     connector's own user (tests), never in the two default directories. Symlinks are followed and the target checked. Reset
     does not touch hooks.
   - **What the network can never do:** no message, `connector.toml` key, `curvyoctl` command,
     relay path, project or job installs, uploads, changes or renames a hook, or names a path or
     a command. `ApplyConfig` may only pick an installed hook by name and give it integers; an
     unknown name answers `InvalidConfig` naming the field. (B's one exception: a serial path
     checked against `ListPorts`, as `[controller] port` already is.)
   - **What a hook receives:** no shell (`Command::new(path)`, never `sh -c`); environment
     cleared, then only `PATH=/usr/bin:/bin`, `CURVYO_HOOK_PROTOCOL=1`, `CURVYO_EVENT`
     (`start`, `set`, `end`), `CURVYO_ADDON` (the configured id), `CURVYO_VALUE` (`set`: an
     integer 0 to 100; `end`: `done`, `stopped` or `failed`), `CURVYO_ARGS` (the configured
     integers, space-separated). Working directory `/`, stdin `/dev/null`, stdout and stderr to
     the journal (truncated to 4 KiB). **Never a string from a project, a job, a file name or a
     client name;** every value is an enum or an integer the connector formatted itself.
   - **What a hook is, plainly:** code that runs as the connector's user inside the unit's
     sandbox. It can read what the connector reads, **including `identity.pem` and the paired
     clients' tokens**, and use every device the unit allows. `NoNewPrivileges` keeps it from
     gaining more. Installing a hook means trusting it as much as the connector.
   - **Accountability:** at every start `admin.log` records each configured hook's name, path and
     SHA-256, so `curvyoctl audit` shows what code is installed; every failed call is a line too.
   - **Maintenance mode and foreground mode run no hook** (foreground mode has no `[[addons]]`);
     tests use a configured connector in a temporary state directory with `--hooks-dir`.
   - **Bystanders in the window:** whoever claims a fresh connector (Frage 243 A) can enable a
     shipped hook with any integers, e.g. toggle another PWM pin. That is within the accepted
     risk (the claimant can already run the laser); it is no code of their choosing.
   - *B and C:* the `serial-line` port is never the controller's (else configuration could write
     `$` settings to GRBL); templates take `{p}` only.

2. **When an add-on changes: only at an operation boundary, synchronised.** The laser job writer
   emits, where the laser is off, `G4 P0` and then the marker `(curvyo addon <id> <percent>)`.
   The connector holds the marker until the dwell's `ok`, runs `set`, and does not send the
   marker. Strict grammar in core; a marker with an unknown id or a bad number is passed on as an
   ordinary comment (GRBL ignores comments) with a `jobs.log` line: nothing runs, nothing is
   refused. An older connector passes every marker to GRBL harmlessly; the app writes markers
   only for add-ons the connector announced. `start` runs before the first line, `end` after the
   job ends. Restart from line re-applies each add-on's last value before the restart line. No
   event on Pause (the controller keeps `M8` on during a hold too).

3. **Failure: pause, never stop.** One constant timeout, 5 s (Proposal; no option, §5); a hook
   still running then is killed and counts as failed, as a non-zero exit does. Hooks run on one
   thread in order, never under the hub lock.
   - `start` or `set` fails while a job runs: the connector **pauses** before the next line
     (feed hold, as an owner's Pause; before the first line nothing has moved). Status names the
     add-on and the cause (exit code or timeout). **Resume** retries the call first; an owner may
     **Resume without the add-on** for the rest of the job (logged in `admin.log`). Stop keeps the
     job listed for Restart from line. Why not "run on": a laser without air assist can flame up
     and soil the lens (fire-relevant); why not stop: the material stays resumable (m3wr's
     principle, permit over refuse).
   - `end` fails: the job is already over; a notice on the Connector row ("Air pump hook failed
     at job end: check the pump") and a log line.
   - **The connector knows only that the call succeeded, never that air flows.** The machine's
     own safety (lid switch, emergency stop, a flow sensor wired to the controller) stays the
     maker's.
   - Every configured add-on gets `end stopped` at connector start, so a pump left on by a
     crash, SIGKILL or power loss is turned off; between the loss and the next start its state
     is unknown (documented limit, as m3wr's).
   - A hook must not leave processes behind; the unit's control-group kill removes leftovers at
     stop. A configured hook that is missing or unsafe at start makes its add-on unusable (shown
     to the app); the connector runs on.

4. **How the app learns the add-ons** (protocol 1, additive, as `specs/zxzg` MM4). The app sends
   `GetAddons`; the connector answers `Addons { addons: [{ id, kind, flow, usable, cause }] }`,
   to members and owners. No push to connections that did not ask (an older app's watcher drops
   the link on an unknown `type`). An older connector answers `Error { UnknownType }`: the app
   shows no connector add-ons and writes no markers. `Status` gains one optional field for the
   pause cause, whose values reach only apps that asked for add-ons; an older app shows a plain
   "Paused". `Resume` gains an optional `skip_addons`. `[[addons]]` raises `CONFIG_FORMAT` to the
   next number; an older connector refuses the file naming the key (existing rule). Golden files
   for each message, the marker, and both configuration spellings.

5. **What stays through the controller, independent of hooks.** `air_assist` keeps writing
   `M8`/`M9` (ADR 0065). Analog flow on grblHAL is `M67 E<n> Q<v>` written by
   `curvyo-laser-core`'s job writer from a machine profile field; the connector streams it as
   any line. A machine uses either path per add-on. Where the flow value lives (operation or
   profile) and its record and project bumps are decided in `specs/qg91-machine-heads/adrs.md`.

6. **Crates; no new crate, no new dependency, no trait.**
   - `curvyo-connector-core`, new module `addon` (pure, wasm32): `AddonId`, `AddonKind`,
     `FlowPercent`, the `[[addons]]` configuration and its validation, the event enum and its
     environment rendering, the marker parser, the failure decision, the two messages. The add-on
     list is shared by the connector and the editor (which already depends on core).
   - `curvyo-connector-io`, new module `hooks`: directory and ownership checks (`cfg(unix)`;
     elsewhere no hooks), spawn, `try_wait` loop, kill, the SHA-256 line (std and `sha2`, which
     `-io` already has). The hub's streamer holds a marker until the sync `ok`.
   - `curvyo-connector-server`: `--hooks-dir`; the unit file unchanged; the guide gets the PWM
     drop-in (fact 5) and the hook contract (`docs/guides/connector-hooks.md`, new).
   - Add-ons are an enum over kinds, as `ControllerConfig`. Tests run tiny hook scripts from
     `tests/fixtures/hooks/` against the fake controller: no test double, no trait.
   - *B:* a `pwm` and a `serial_line` module in `-io` instead of `hooks` (serial reuses the
     `serialport` feature). *C:* all three.

7. **The hook contract is versioned** (`CURVYO_HOOK_PROTOCOL=1`): events and variables may be
   added; none is removed or changed in meaning without a new protocol number. It is unstable
   (may break with notice in the changelog) until the customer has run a hook of his own
   for one release, as ADR 0005 §3's trigger.

## Consequences

- The customer's own pump runs from the Pi with the shipped `pwm-sysfs` hook, enabled by
  `curvyoctl`; the only host work is fact 5's one-time PWM setup, which every option needs.
- Any other device (USB relay, HID, vendor tool) is a hook the maker installs as root, without a
  connector release; that needs a shell or the SD card once, which Frage 242 wanted to avoid.
  Option B avoids it at the cost of covering fewer devices.
- **A hook is trusted code on the Pi** with read access to the connector's keys and tokens. The
  network can enable and parameterise only what root installed, with integers.
- A failed air pump call pauses the job; the maker resumes, resumes without air, or stops and
  restarts from a line. Air that fails without the hook noticing is not detected.
- Flow changes cost a short stop at operation boundaries (the drain before the marker).
- The editor's job writer, the profile or operation field and the frontend are slice 4's plan;
  this ADR only fixes the connector side and the marker.

## As built / refined 2026-12-12 (architect, for `specs/qg91-machine-heads` criteria 34 to 57)

The decision is unchanged (option A). These notes make it buildable without further questions;
`specs/qg91-machine-heads/adrs.md` H13 to H22 hold the app side.

- **R1. Configuration** (`curvyo-connector-core::addon::config`; criterion 45).
  - `AddonConfig { id: AddonId, kind: AddonKind, flow: bool, hook: HookName, args: Vec<HookArg> }`;
    `AddonId` and `HookName` are `[a-z0-9-]{1,32}` newtypes (so no `/`, no `.`, no `..`),
    `AddonKind` is the enum `air-pump`, `HookArg` an integer 0 to 1,000,000, at most 4; at most 2
    entries; ids unique. `ConnectorConfig.addons` is `#[serde(default, skip_serializing_if =
    "Vec::is_empty")]` and keeps `deny_unknown_fields`. Each refusal is `InvalidConfig` naming
    the field (`addons[1].hook`).
  - `needed_format()` returns **4** when `addons` is not empty; a file without add-ons keeps its
    old format, so `CONFIG_FORMAT` becomes 4 and a connector of format 3 refuses only files that
    use `[[addons]]` ("written by a newer version").
  - **"Not installed" is the connector's check, not core's:** the `ApplyConfig` handler resolves
    each `hook` in its hook folders (R2) and refuses an unknown or unsafe name with
    `InvalidConfig`. `curvyoctl apply-config` gets no new logic: it parses the file into the core
    type and sends it. The desktop app's own writer of `connector.toml` (ADR 0107) round-trips the
    core type and so keeps `[[addons]]` (a test).
  - Maintenance mode has no configuration and foreground mode has no `[[addons]]`: neither runs a
    hook.
- **R2. Folders and the ownership rule** (`curvyo-connector-io::hooks::folders`, `cfg(unix)`;
  criterion 46).
  - Lookup: `/etc/curvyo-connector/hooks/<name>` first, then `/usr/lib/curvyo-connector/hooks/<name>`
    (the maker's own file overrides a shipped one of the same name, as systemd's folders do); with
    `--hooks-dir <dir>` only that folder. `--hooks-dir` is refused when its canonical path is the
    state directory or inside it.
  - What is checked: the hook folder itself, every directory between it and the hook, the hook's
    canonical target, and the target's parent directory when the target lies outside the folder.
    The folder's ancestors are not checked (`/usr`, `/etc` are the system's; a test folder under
    `/tmp` would fail on `/tmp`'s 1777).
  - The verdict is a **pure function** over `(uid, mode, file type)` and the allowed owners: uid 0
    in the default folders; uid 0 or the owner of the state directory (the connector's own user,
    which the connector created it as; std has no `geteuid`) under `--hooks-dir`. Refused:
    another owner, `g+w` or `o+w`, a target that is not a regular file with its owner's execute
    bit. Causes: `missing`, `not-root-owned`, `writable`, `not-executable`.
  - Checked at connector start, after every accepted `ApplyConfig`, and again before each job's
    `start` event, so a hook installed later is found without a restart.
- **R3. Spawning** (`hooks::spawn`; criteria 48, 51).
  - `Command::new(<canonical path>)`, **no arguments** (a test asserts `get_args()` is empty),
    `env_clear()` then exactly `PATH`, `CURVYO_HOOK_PROTOCOL`, `CURVYO_EVENT`, `CURVYO_ADDON`,
    `CURVYO_VALUE` (left out for `start`), `CURVYO_ARGS`; `current_dir("/")`; stdin null; stdout
    and stderr piped; `process_group(0)`.
  - Two reader threads per call read each pipe to its end, keep the first 4 KiB for the log line
    and discard the rest, so a chatty hook never blocks on a full pipe.
  - A `try_wait` loop up to the limit; on timeout `Child::kill()` on the hook, then `wait`. The
    reader threads are not joined after a kill: a process the hook left behind (a shell's
    `sleep`) may hold the pipes open, and its threads end when it does. Decision 3 stands: a hook
    must not leave processes behind, and the unit's control-group kill removes them at stop.
    Std only, so decision 6's "no new dependency" holds (a group kill would need `rustix`'s
    `process` feature in `-io`; not taken).
  - Exit 0 is success; any other exit or a kill is a failure with `exit <n>` or `timed out`.
- **R4. The runner** (`hooks::Runner`; criteria 49, 51). One thread, an `mpsc` queue, one call at
  a time; each request carries a reply channel. The hub never waits for a reply under its lock.
  The limit is a constructor argument: `HOOK_TIMEOUT = 5 s` in the server, about 300 ms in tests.
- **R5. Streaming** (`grbl/stream.rs`; criteria 40, 49, 50).
  - When the next line parses as a marker (`addon::marker`, strict grammar: `(curvyo addon <id>
    <0-100>)`, single spaces, nothing else, at most 64 bytes) with a configured, usable, not
    skipped id, the streamer sends nothing more until every sent line is acknowledged (the
    preceding `G4 P0` makes that "executed"), asks the runner for `set`, and on success goes on
    with the line after the marker. The marker is never sent to the controller and still counts as
    a line for progress and Restart from line.
  - A marker with an unknown id or a bad number is sent on as a comment with a `jobs.log` line.
    A skipped add-on's marker is dropped silently. Only GRBL links see markers (the laser writes
    them).
  - `start` runs after the job's Start and before its first line; `end` after `Done`, `Alarm` or
    a lost controller with `done`, `stopped` or `failed`. `end` runs for a skipped add-on too (the
    pump may still be on from an earlier `set`).
  - Restart from line: `addon::values_before(text, line)` gives each add-on's last value; each is
    `set` before the first line.
- **R6. Failure** (`addon::on_failure`, pure; criteria 52 to 54). `start`/`set` failing while a
  job runs: the existing `Paused` state (the stream is drained, so the feed hold the connector
  sends as an owner's Pause holds nothing in flight); `Status.addon_failure { id, cause }` only to
  connections that sent `GetAddons`. `Resume` retries the failed call first and stays paused when
  it fails again; an owner's `Resume { skip_addons: true }` skips every add-on for the rest of the
  job and writes `addon-skipped <id> <client>` to `admin.log`; a member's `skip_addons` is
  `OwnerRequired`. `end` failing: the job result stays; a notice on the Connector row and a log
  line. At connector start every configured, usable add-on gets `end stopped` once, before the
  server takes connections (at most 2 x 5 s).
- **R7. Accountability** (criterion 55). `admin.log`: `hook <id> <name> <path> sha256=<hex>` per
  configured add-on at start (SHA-256 streamed with `sha2`), `hook-failed <id> <event> <cause>`,
  `addon-skipped`. `curvyoctl audit` shows them as it shows every `admin.log` line.
- **R8. Messages** (criteria 43, 44, 57). `GetAddons`; `Addons { addons: [{ id, kind, flow,
  usable, cause }] }` (`cause` one of R2's causes or the last failed call's `exit <n>` / `timed
  out`, left out when none; at most 2 entries), answered and pushed only to connections that
  asked. The payload types live in `addon/wire.rs`; `message.rs` gets the enum arms only.
- **R9. The shipped hook `pwm-sysfs`** (criterion 56).
  - A Rust program, not a script: the logic in `curvyo-connector-io::hooks::pwm_sysfs::run(root,
    vars)`, the binary `curvyo-connector-server/src/bin/curvyo-hook-pwm-sysfs.rs`, installed by
    copy as `/usr/lib/curvyo-connector/hooks/pwm-sysfs` (root, 0755; the service guide's install
    step).
  - **The stand-in:** the binary takes an optional first argument, the sysfs root, default
    `/sys/class/pwm`. The connector never passes arguments (R3's test), so in production the root
    is always `/sys/class/pwm`. It is not an environment variable, which the connector clears.
    Two tests: `pwm_sysfs::run(root, vars)` in `-io` against a temporary root (every event, the
    write order, exit codes); and end to end in `curvyo-connector-server/tests/` (the only place
    `CARGO_BIN_EXE_curvyo-hook-pwm-sysfs` exists): the test writes a wrapper hook `pwm-sysfs`
    into its `--hooks-dir`, `#!/bin/sh` + `exec <built binary> <temporary sysfs root>` with both
    paths written in, and runs a job with markers on the fake controller (criterion 56's "40 %,
    then 80 %").
  - Args: chip, channel, period in ns. `start`: export the channel when `pwmchip<c>/pwm<n>` is
    missing (write `<n>` to `export`, wait up to 1 s for the folder). `set v`: write `duty_cycle`
    0 first (the kernel refuses a period below the duty), then `period`, then `duty_cycle` =
    period x v / 100 in whole ns, then `enable` = 1 for v above 0, else 0. `end`: `duty_cycle` 0,
    `enable` 0. Exit 2 for bad variables or arguments, 3 for a failed write, the reason on stderr.
  - On the Pi (guide, not CI): `dtoverlay=pwm` in `config.txt`, and a unit drop-in
    `SupplementaryGroups=dialout gpio` for write access (Raspberry Pi OS gives the PWM files to
    `gpio`; to verify at the demo). `ProtectSystem=strict` leaves `/sys` writable.
- **R10. Testing without root** (criteria 46 to 56).
  - Fixture hooks are `#!/bin/sh` scripts in `curvyo-connector-io/tests/fixtures/hooks/`
    (`record`, `fail` exit 3, `slow` waits for a file, `noisy` writes 1 MiB). Each test copies
    them into a fresh temporary directory and sets `0755` explicitly (a CI umask of 002 would
    make them group-writable and refused). A hook writes next to itself through `$0`'s folder,
    so it needs no variable. `record` appends `env` minus the shell's own `PWD`, `SHLVL`, `_`,
    sorted, and the test compares it exactly.
  - The connector runs in-process with a temporary state directory and `--hooks-dir` (owned by
    the test user, which only `--hooks-dir` allows), against the fake controller.
  - "Not owned by root" and the mode rules: the pure verdict of R2 as a table (uid 0 / own uid /
    other uid x modes x file types), plus files made group- or world-writable with `chmod` and a
    symlink to such a file in the folder.
  - `curvyoctl apply-config` with `[[addons]]`: the existing ctl integration tests against that
    in-process connector (valid file, unknown hook, a third entry, a path-like name).
  - The 5 s limit: the injected limit with the `slow` hook; no wall-time measurement is
    asserted; a `GetStatus` answered while `slow` runs proves the hub is free (criterion 49).
  - Not in CI: a real Pi's PWM, the drop-in, a real grblHAL board.

## Concepts this touches

- ADR 0071 decisions 2 (maintenance runs no hook), 4 (messages), 5 (`[[addons]]`), 9 (unit,
  guide); ADR 0070 and m3wr (owners through the relay; a started job completes); ADR 0065
  (`M8`/`M9`); ADR 0005 §6, §7 (why hooks are not plugins); ADR 7xv5 (nothing new on the network).
- `specs/qg91-machine-heads` slice 4 (H8), `specs/zxzg-machine-maintenance` MM4 (request, then
  answer), `specs/0132` (job list, restart from line).

## Question for the customer (Frage f7gq, CONN-HOOKS): answered A on 2026-12-11

What is an installable hook on the connector? (Your 908s answer A+B stands whatever you pick.)
- A: A program or script in a protected folder on the Pi (ours ship with the connector, your own
  need root on the Pi once); you switch it on with `curvyoctl` and give it numbers only.
- B: No foreign programs: the connector itself drives a PWM pin or a USB serial line that you
  describe in its configuration; other devices need a connector update.
- C: Both.
- Recommendation: A. Default if unanswered: A.
- Answer (customer, 2026-12-11): A. Options B and C are not built.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): `[[addons]]` moves into `[[machines]]` and add-on ids are unique per machine. The hook environment gains
`CURVYO_MACHINE` with the machine's id, an addition that decision 7 allows. An add-on is off or on for its machine only.
