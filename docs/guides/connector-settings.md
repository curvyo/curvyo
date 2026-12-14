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
curvyoctl settings [--connector <name>] get [<key>...]
curvyoctl settings [--connector <name>] set <key>=<value>...
curvyoctl settings [--connector <name>] export -f <file>
curvyoctl settings [--connector <name>] import -f <file>
curvyoctl settings [--connector <name>] diff -f <file>
curvyoctl settings [--connector <name>] lock <key>... | --all
curvyoctl settings [--connector <name>] unlock <key>... | --all
curvyoctl settings [--connector <name>] locks
```

`<key>` is `$110` or `110`. `get` prints the `$$` shape sorted by number, so its output is the file
the panel's Load takes; `export` writes the file the panel's Save writes. `set` and `import` need an
owner and print one result per key (`written`, `unchanged`, `refused, error:3, ...`, `not sent`);
the exit code is 0 only when every row was written or already held. `import` sends the rows of the
file that differ from the controller (within 0.0005), each with the value it read as a guard, so a
row whose value changed on the machine meanwhile is not sent. `diff` prints `$110: 500.000 -> 900`
for the rows of the file that differ and writes nothing.

## Locks

A lock is a rule the connector keeps for one `$` setting: it refuses every write of that key, from
whoever sends it (the panel's Write, the setup assistant, `curvyoctl settings set` and `import`),
and sends **no byte** to the controller for it. Its purpose is to protect a set-up value against an
accident of an owner and against the Curvyo app. Values stay readable.

- **Setting.** `curvyoctl settings lock <key>...` or `lock --all`, as an owner from any computer, or
  a `[locks]` section in `connector.toml` (config format 5). `lock --all` locks every row of the table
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
- **`connector.toml`.** `[locks]` holds one entry per key, `"$110" = { by = "Marc", at = "2026-12-13T14:05:00Z" }`;
  `{}` is valid. The file's `format` is 5 when it has locks, and an older connector refuses it. A hand
  edit is picked up at the next start or by `curvyoctl apply-config`; `apply-config` and the app's own
  configuration writer keep the locks, and a changed `[locks]` in an applied configuration needs the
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

## Known gaps

See `docs/technical-debt.md`: no `--machine` (waits for `specs/0177`), locks are per connector and
not yet per machine.
