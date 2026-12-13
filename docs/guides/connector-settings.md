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
```

`<key>` is `$110` or `110`. `get` prints the `$$` shape sorted by number, so its output is the file
the panel's Load takes; `export` writes the file the panel's Save writes. `set` and `import` need an
owner and print one result per key (`written`, `unchanged`, `refused, error:3, ...`, `not sent`);
the exit code is 0 only when every row was written or already held. `import` sends the rows of the
file that differ from the controller (within 0.0005), each with the value it read as a guard, so a
row whose value changed on the machine meanwhile is not sent. `diff` prints `$110: 500.000 -> 900`
for the rows of the file that differ and writes nothing.

## Known gaps

See `docs/technical-debt.md`: no `--machine` (waits for `specs/0177`), no value locks (slice 2).
