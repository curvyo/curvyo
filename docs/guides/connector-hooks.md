# Connector hooks: add-ons driven by the connector

How the connector drives machine add-ons (first: an air pump's flow) through **hooks**: small
programs on the connector's host that the connector calls at fixed moments of a job. Decided in
[ADR gy9m](../adr/gy9m-connector-hooks.md) (option A); built for `specs/qg91-machine-heads` slice 4.

## Who installs a hook

- Only **root on the host** installs a hook. The connector reads hooks from two folders only:
  `/etc/curvyo-connector/hooks/` (your own, looked up first) and
  `/usr/lib/curvyo-connector/hooks/` (shipped with the connector, first: `pwm-sysfs`).
- A hook, and every folder between its hook folder and the hook, must be **owned by root** and
  **not group- or world-writable**, and the hook must be a regular file with its owner's execute
  bit (as sshd's `StrictModes`). Symlinks are followed and the target is checked. A hook that breaks
  a rule makes its add-on unusable with that cause ("Hook missing", "Not owned by root"); the
  connector runs on.
- `--hooks-dir <dir>` (a command-line flag of the connector, only root's unit file or a test sets it)
  replaces both folders; there the connector's own user may also own the hooks. It is refused when
  the folder is the state directory or lies inside it.
- **Nothing on the network installs, uploads, changes or renames a hook** or names a path or a
  command: no message, `connector.toml` key, `curvyoctl` command, relay path, project or job.

## Enabling a hook

An owner enables an installed hook **by name** in `connector.toml` with up to four integers, and
applies it with `curvyoctl apply-config` (no shell):

```toml
format = 4

[[addons]]            # at most 2 entries
id = "air"            # [a-z0-9-]{1,32}: the id the app picks and the job's markers name
kind = "air-pump"     # the only kind today
flow = true           # percent steps; false: only on/off (0 and 100)
hook = "pwm-sysfs"    # an installed hook's file name, [a-z0-9-]{1,32}, no "/"
args = [0, 0, 40000]  # at most 4 integers 0 to 1,000,000 (here: chip, channel, period in ns)
```

A file with `[[addons]]` needs configuration format 4; a connector before it refuses the file
("written by a newer version"). A hook that is not installed or not safe is refused with
`InvalidConfig` naming the field (`addons[0].hook`). The app shows the announced add-ons in the
Machines tab's Connection group, read-only.

## The contract (hook protocol 1)

The connector runs the hook **without a shell and without arguments**, with working directory `/`,
stdin `/dev/null`, stdout and stderr to the connector's journal (the first 4 KiB), and a
**cleared environment** that holds exactly:

| Variable | Value |
|---|---|
| `PATH` | `/usr/bin:/bin` |
| `CURVYO_HOOK_PROTOCOL` | `1` |
| `CURVYO_EVENT` | `start`, `set` or `end` |
| `CURVYO_ADDON` | the add-on's id (`air`) |
| `CURVYO_VALUE` | `set`: an integer 0 to 100; `end`: `done`, `stopped` or `failed`; absent for `start` |
| `CURVYO_ARGS` | the configured integers, space-separated |

No string from a project, a job, a file name or a client name ever reaches a hook.

- **Events.** `start` before the job's first line; `set` at an operation boundary, after every
  earlier move has run (the job writes `G4 P0` and then the marker `(curvyo addon air 40)`; the
  connector waits for the dwell's `ok`, runs `set`, and never sends the marker to the
  controller); `end` after the job ended, with its result. A Restart from line first sets each
  add-on's last value before the restart line. A Pause runs no event. At every connector start
  each add-on gets `end stopped` once, so a pump left on by a crash is turned off.
- **Exit codes.** 0 is success; anything else is a failure.
- **Time limit.** 5 seconds per call (one constant, no option); a hook still running then is killed
  and counts as failed ("timed out"). A hook must not leave processes behind.
- **Failure.** A failed `start` or `set` while a job runs **pauses** the job before its next line;
  the app reads "Paused: Air pump hook failed (exit 1)". **Resume** retries the call first; an owner
  may **Resume without the add-on** for the rest of the job (written to `admin.log`). A failed `end`
  leaves the job result as it is and shows "Air pump hook failed at job end: check the pump".
- **Stability.** Events and variables may be added; none is removed or changed in meaning without a
  new protocol number. Protocol 1 is unstable (may break with notice in the changelog) until a
  maker has run a hook of their own for one release.

## Trust

A hook runs **as the connector's user inside its sandbox**. It can read what the connector reads,
**including `identity.pem` and the paired apps' tokens**, and use every device the unit allows.
Installing a hook means trusting it as much as the connector. At every start `admin.log` records
each configured hook's name, path and SHA-256 (`curvyoctl audit` shows them), and every failed call
is a line too. Maintenance mode and foreground mode run no hook.

The connector knows only that a call succeeded, never that air flows: the machine's own safety
(lid switch, emergency stop, a flow sensor wired to the controller) stays yours.

## The shipped hook `pwm-sysfs`

Drives one channel of a Linux PWM chip under `/sys/class/pwm`. Args: chip, channel, period in ns.
`start` exports the channel when it is missing; `set v` writes `duty_cycle` 0, the period, then
`duty_cycle` = period x v / 100 (whole ns) and `enable` 1 for v above 0, else 0; `end` writes
`duty_cycle` 0 and `enable` 0. Exit 2 for bad variables or arguments, 3 for a failed write. It is
the binary `curvyo-hook-pwm-sysfs`, installed by copy:

```text
sudo install -o root -g root -m 0755 curvyo-hook-pwm-sysfs /usr/lib/curvyo-connector/hooks/pwm-sysfs
```

**One-time setup on a Raspberry Pi** (not tested in CI; to verify at the demo):

1. Add `dtoverlay=pwm` to `config.txt` on the boot partition (editable on the SD card from any
   computer) and reboot.
2. Give the service user write access to the PWM files: a unit drop-in
   `sudo systemctl edit curvyo-connector` with

   ```ini
   [Service]
   SupplementaryGroups=dialout gpio
   ```

   (Raspberry Pi OS gives the PWM files to the group `gpio`.) `ProtectSystem=strict` leaves `/sys`
   writable.
3. Enable the hook in `connector.toml` as above and apply it with `curvyoctl apply-config`.

A USB device other than `ttyUSB`/`ttyACM` needs a `DeviceAllow` drop-in for the hook to reach it.

## The controller route (no hook)

On a grblHAL board with an analog output the laser writes `M67 E<output> Q<flow>` itself (machine
Output "grblHAL", Air pump Drive "Controller (analog)"); the flow is the whole percent 0 to 100,
which fits a PWM output set up for a 0 to 100 input range. **The scale on a real board is not
verified in CI**; check it at the first run.
