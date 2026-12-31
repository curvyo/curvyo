# Controller settings from the Machine pane and `curvyoctl settings`

`specs/3q0n-machine-setup-and-jog` slice 1, ADR fv64. GRBL and grblHAL only; other controllers
answer "Not available for this controller".

## The Machine pane

In the Machines tab a maker's laser or CNC machine on a GRBL-family output has a **Machine
settings** button next to Add page. It opens the canvas area's side pane with the **Settings** tab:

- **Read** asks the controller for a fresh `$$`; **Write n** sends exactly the changed rows, one
  `$<n>=<v>` each, waits for `ok`, stops at the first refusal and shows the controller's words;
  **Load** and **Save** read and write a text file of `$n=v` lines (a `$$` pasted from a console
  loads too; blank lines, `;` comments, `ok` and `<...>` status lines are ignored).
- A changed row has a dot and a revert press. Nothing is written but by Write: not on open, not on
  reconnect, not on typing.
- Only an owner of the connector writes or loads. A member sees the values and may Read and Save.
- A write is refused, with the cause in words, while a job runs, the machine is in an alarm, or the
  connector has no controller. Every row the controller took is one `admin.log` line
  (`setting-written`, client, number, old and new value).
- A value the controller prints as text (grblHAL's `$300`) is shown and never written.

## `curvyoctl settings`

```text
curvyoctl settings [--connector <name>] [--machine <name|id>] get [<key>...]
curvyoctl settings [--connector <name>] [--machine <name|id>] set <key>=<value>...
curvyoctl settings [--connector <name>] [--machine <name|id>] export -f <file>
curvyoctl settings [--connector <name>] [--machine <name|id>] import -f <file>
curvyoctl settings [--connector <name>] [--machine <name|id>] diff -f <file>
curvyoctl settings [--connector <name>] [--machine <name|id>] lock <key>... | --all
curvyoctl settings [--connector <name>] [--machine <name|id>] unlock <key>... | --all
curvyoctl settings [--connector <name>] [--machine <name|id>] locks
```

`<key>` is `$110` or `110`. `get` prints the `$$` shape sorted by number, so its output is the file
the panel's Load takes; `export` writes the file the panel's Save writes. `set` and `import` need an
owner and print one result per key (`written`, `unchanged`, `refused, error:3, ...`, `not sent`);
the exit code is 0 only when every row was written or already held. `import` sends the rows of the
file that differ from the controller (within 0.0005), each with the value it read as a guard, so a
row whose value changed on the machine meanwhile is not sent. `diff` prints `$110: 500.000 -> 900`
for the rows of the file that differ and writes nothing.

On a connector with several machines `--machine` names the machine, here as on `points`, `goto` and
`tools`; `--connector` names the connector.

## Locks

A lock is a rule the connector keeps for one `$` setting: it refuses every write of that key, from
whoever sends it (the panel's Write, the setup assistant, `curvyoctl settings set` and `import`),
and sends **no byte** to the controller for it. Its purpose is to protect a set-up value against an
accident of an owner and against the Curvyo app. Values stay readable.

- **Setting.** `curvyoctl settings lock <key>...` or `lock --all`, as an owner from any computer, or
  a `[machines.locks]` section in `connector.toml`. `lock --all` locks every row of the table
  the connector read last (`curvyoctl` reads first); a row a later read adds starts unlocked.
- **Lifting.** `curvyoctl settings unlock <key>...` or `unlock --all`, **on the connector's host
  only**: the connection must come from a loopback address or from the host's own address. From
  another computer the answer is `UnlockLocalOnly` and the lock stays; edit `connector.toml` on the
  host instead. The Curvyo app neither sets nor lifts a lock (`LockedAtConnector`); the pane shows
  the lock glyph, "n locked at the connector <name> · curvyoctl settings unlock", and says "locked,
  not changed" or "n rows locked, not written: ..." where a Write, a Load or the assistant skipped a
  row.
- **`locks`** lists each lock with who set it and when, and "n of m locked" (m is the table the
  connector read last). A hand-written entry has neither; it reads "connector.toml".
- **`connector.toml`.** `[machines.locks]` holds one entry per key, `"$110" = { by = "Marc", at = "2026-12-13T14:05:00Z" }`;
  `{}` is valid. An older connector refuses the file's format 12. A hand
  edit is picked up at the next start or by `curvyoctl apply-config`; `apply-config` and the app's own
  configuration writer keep the locks, and a changed `[machines.locks]` in an applied configuration needs the
  same rights as `lock` and `unlock`.
- **Foreground mode** (no `connector.toml`) holds locks in memory until the program ends. A full
  `reset` deletes them with everything else.
- Every `lock` and `unlock` is one `admin.log` line (`settings-locked`, `settings-unlocked`) with the
  client, the keys (or "all, n keys") and whether the call was local.

**A lock is protection against accidental change, not a safety device.** It is a rule of the
connector and nothing more: anyone who types into the controller's own console, uses a USB cable to
the board, or holds an owner token and runs `curvyoctl` (or any program that greets as `curvyoctl`,
which the connector only knows by its own word) gets past it, and a tunnel or reverse proxy on the
host makes a remote peer look like the loopback. Nothing in the app calls a lock "secure".

## Points: `curvyoctl points` and the Jog tab

The controller's stored positions and work zeros (`3q0n` slice 4c, ADR sznq). Owner only, GRBL family.

- **`curvyoctl points list`** reads `$#` and `$G` and prints one line per row: the work zeros
  `G54` to `G59` ("Work zero 1" to "Work zero 6", the active one marked), the temporary offset `G92`,
  the stored positions `G28` ("Park position") and `G30` ("Second position"), in machine millimetres;
  a row the controller did not print says "not read", never a guess.
- **`points set <row> --here [--axes X,Y,Z]`** writes the head's place into the row: `G28.1`/`G30.1`
  for the two stored positions (only `--here`), `G10 L20 P<n>` with `0` on the picked axes for a work
  zero, `G92` with `0` on them for the temporary offset. **`points set <G54..G59> --x <mm> --y <mm>
  --z <mm>`** makes the head's place read those work coordinates (`G10 L20 P<n>` with the typed axes
  only). **`points active <G54..G59>`** sends the system's own word. **`points clear G92`** sends `G92.1`.
  Every write is one result line; a locked row is "not sent, locked at the connector".
- **`points go <row> [--raise <mm>] [--lower]`** moves the head to the row's machine position with the
  laser or spindle off, as `$J=G90 G53 G21 ...` jog lines (never `G28`/`G30` as a move), so `0x85`
  cancels them without losing the position and the 300 ms dead man applies; `curvyoctl` sends
  keep-alives until the head stands. On a mill (the controller's `$32` is not laser mode) `--raise` is
  the profile's Change height, a work Z, and is required: Z is raised to it (left out when the head is
  already higher), then X and Y, and the move stops there. **`--lower`** is the second step, one Z leg
  to the row's Z, only when the head stands at the row's X and Y. On a laser it is one X Y line and Z
  stays; `--lower` is refused there. A target outside the travel is refused (`Outside the travel`), never clamped, when the
  machine is homed; with `$22=1` and not homed it is `Home first`; with `$22=0` nothing in Curvyo checks
  the travel and the controller's soft limits decide.
- **Zero X Y and Zero Z** of the CNC pad read `$G` right before and write `G10 L20 P<n>` of the active
  system (`P1` while `G54` is active, so the bytes equal the earlier ones then); with no `$G` answer
  nothing is written.
- **Locks.** `curvyoctl settings lock G54 active-system` locks a point row by name (`G28`, `G30`,
  `G54` to `G59`, `G92`, `active-system`); a locked row is skipped by Set, Make active and Clear and
  Go to still works. A lock on a work zero's key also blocks Zero X Y and Zero Z of the pad while that
  system is the active one (nothing is written, the pane says "locked, not changed"). `lock --all`
  keeps its meaning: the `$` keys of the table read last, so "Lock everything" locks no point.
- **Own points** (named points of the machine profile) live in the profile record and the app, not at
  the connector; `curvyoctl points` does not see them.
- Every point write is one `admin.log` line `point-set` with the line written.

## LinuxCNC: the INI file as the source (slice 10a, ADR rgmg)

A connector with `kind = "linuxcnc-rsh"` (`port`, `host` defaults to `127.0.0.1`) and
`ini = "/abs/path/mill.ini"` runs on the LinuxCNC host and reads and writes that file; without `ini`
the Settings tab has no rows ("Settings need the Curvyo adapter on the LinuxCNC host"). The
`linuxcncrsh` password travels in clear text. Since `specs/bkdk` slice 1 the connector also takes
**jobs**: Send, Start, Pause, Resume, Stop and Continue job. Every other motion message (Home, Jog,
Frame, points, probe) still answers "Not for LinuxCNC yet", and the connector never sends
`set machine on` or `set estop off`: somebody else switches the machine on.

- **A job is a file run.** The connector writes the job as `<state>/machines/<id>/linuxcnc/run-<id>.ngc` on the
  LinuxCNC host and, before `set run`, checks it: `get estop` and `get machine`, `set mode auto`,
  `get error` read until `ERROR OK`, `set open <absolute path>`, `get error` again, and `get program`
  equal to that path. An ACK from `linuxcncrsh` only means "received", so a start that fails any of
  these reads is "Not started: <words>" and nothing runs. Without `ini` (not on the LinuxCNC host)
  every job message answers "Jobs need the Curvyo adapter on the LinuxCNC host".
- **Machine off or in E-stop** (S1-C42): Start answers "LinuxCNC is off" with no `set` sent; Start in
  the app is greyed "Controller state: Machine off" or "... E-stop". A `NAK` while the machine is on
  means another session has control: "Not started: No control of LinuxCNC", and the next Start sends
  `set enable` again.
- **The end of a run** is read after `PROGRAM_STATUS IDLE` from `get error`, `get estop` and
  `get machine`: our Stop is Stopped, an error text is an interrupted job (it comes back as an
  interrupted row), E-stop or machine off is an Alarm, otherwise Completed.
- **The `M6` wait** is read from HAL, never from the job text: while a job runs the connector asks
  `halcmd getp iocontrol.0.tool-change` (read-only) and shows Paused with "Waiting for the tool change
  at the controller" while it is TRUE. It needs `halcmd` on the connector's `PATH` (source
  `linuxcnc-env`); without it the job shows plain Running and a notice says so. Resume is refused
  there: the tool change is confirmed at the controller. Pause during the wait does nothing.
- **Continue job** writes an entry file (retract in machine coordinates `G53 G0 Z`, travel, spindle with
  its dwell, descent at feed, the tool length `G43` when it was on) followed by the job from its line,
  and runs it from its first line; never `set run <n>`. A stop inside a canned cycle is refused.
- `get spindle` is never sent: on LinuxCNC 2.9.9 it ends `linuxcncrsh` and LinuxCNC with it.

- **Keys** are `ini:SECTION.NAME` (upper case); a lock key is quoted: `"ini:AXIS_X.MAX_VELOCITY" = {}`
  Only numeric keys Curvyo names are written; a key that stands twice or whose value runs
  over several lines is shown, never written.
- **A write** shows the diff first (the panel in place of the table; `curvyoctl settings set ... --yes`
  prints it without `--yes` and writes with it), refuses when the file changed since the read, keeps a
  verified backup `<state>/machines/<id>/backups/mill.ini.<UTC time>.bak` and replaces the file atomically.
  Only the changed values' text differs. A configured path that is a symbolic link is not written.
  LinuxCNC reads the file at its start: "Takes effect after LinuxCNC restarts"; Curvyo never restarts it.
- `curvyoctl settings export -f f.ini` writes the INI text; `import -f` and `diff -f` take an INI text
  and change only the numeric keys both files have.
- Verified on the LinuxCNC 2.9.9 simulator (2026-12-24): the verbose echo, `SET X ACK|NAK`, the `get` replies named above. Not verified: a `NAK` to Pause or Resume (shown as a terminal notice only), the `G98` return height, `rel_act_pos` as the work position on a machine with `G92`.

## Known gaps

See `docs/technical-debt.md` for the points list's gaps (slice 4c). Locks are per machine; a removed machine takes its
own with it.
