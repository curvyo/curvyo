# The connector without a machine

How to run `curvyo-connector-server` against a simulated controller, to try sending, jogging,
settings and **Continue job** without a laser or a mill. Sending to a connector works in the
desktop app only. The serial port of a real machine is covered by
[connector-serial-linux.md](connector-serial-linux.md), the service by
[connector-service-linux.md](connector-service-linux.md).

There are two simulators. The machine simulator shows the machine and runs real firmware; the
built-in virtual GRBL needs nothing but this repository.

## 1. Start a simulator

### The machine simulator (`machsim-app`)

Its own repository, [curvyo/machine-simulations](https://github.com/curvyo/machine-simulations)
(AGPL-3.0, Linux only, run as a separate program). Build it once in its checkout:

```bash
scripts/build_grblhal.sh
cargo build --release
```

Start it and set up a machine a sender drives:

```bash
target/release/machsim-app
```

1. **Start server** (`Enter`).
2. **Machine**: pick one, for example `longmill 30`.
3. **Controller**: grblHAL.
4. **Play**: "Nothing: a sender connects", and ask for a serial device.
5. **Open**. The strip "Connect your sender to" shows the TCP address and the serial device
   (a path such as `/dev/pts/7`), each with a Copy button.

The same without the start screen, on a fixed port and with a serial device; the server prints
`tcp 127.0.0.1:5000` and `pty /dev/pts/<n>`, and `machsim-app` in a second terminal shows it:

```bash
target/release/machsim-server --live --machine probe-router --job probe-demo --tcp 127.0.0.1:5000 --pty
```

These steps are taken from the simulator's README as of 2026-12-17; they were not run for this
guide.

### LinuxCNC (`machsim-ctl`)

A LinuxCNC 2.9.9 simulation in the same repository; start it with

```bash
target/machine-simulations/target/debug/machsim-ctl run --controller linuxcnc --events <file>
```

It prints `tcp 127.0.0.1:<port>` (`linuxcncrsh`) after 10 to 20 seconds. Point a connector with
`kind = "linuxcnc-rsh"` and `ini = "<path to the machine's INI>"` at it (`curvyoctl apply-config -f`).
For a job:

1. Source the simulator's `firmware/linuxcnc-env.sh`, so `halcmd` is on the `PATH` of the connector.
2. Switch the machine on in a separate session (`linuxcncrsh`, `set enable EMCTOO`, `set estop off`,
   `set machine on`): Curvyo never does. Home it there too (`set home 0` to `2`).
3. Send a mill job from a LinuxCNC page, then Start. A job with a second tool waits at `M6`: the
   simulator's HAL loop answers `tool-changed` by itself, so break it by hand to see the wait:
   `halcmd unlinkp iocontrol.0.tool-changed`, `halcmd setp iocontrol.0.tool-changed 0`; answer the
   change with `halcmd setp iocontrol.0.tool-changed 1`.
4. Never `get spindle` on it: it ends the simulator. Stop it by its process id, not by name.

### The built-in virtual GRBL

A GRBL 1.1 on a pseudo-terminal, part of this repository. As a router:

```bash
cargo run -p curvyo-connector-io --example grbl_virtual -- --real-time
```

It prints `Virtual GRBL 1.1 on /dev/pts/<n>`. `--real-time` runs it at the wall clock; without it
the machine is as fast as the host. `--probe-z <mm>` puts a probe plate's top at that machine Z.
As a laser:

```bash
cargo run -p curvyo-connector-io --example grbl_pty
```

## 2. Start the connector against it

With the serial device the simulator named (for a mill with `--spindle`, for a laser without):

```bash
cargo run -p curvyo-connector-server --bin curvyo-connector-server -- --serial /dev/pts/7 --spindle --pair --state-dir /tmp/curvyo-connector-sim
```

The connector prints, for the virtual GRBL:

```text
Curvyo connector 0.1.0, protocol 2
Listening on 0.0.0.0:7447
Key fingerprint: 5A78 BE95 4297 B145 E6BB 0607 D1A8 B94D
Pairing code: FBEG-M03J, valid for 10 minutes
Serial port /dev/pts/7, 115200 baud
GRBL 1.1h on /dev/pts/7: laser mode off, max power 12000, travel 300 x 300 mm
```

- `--bin curvyo-connector-server` is needed: the package holds three programs.
- `--state-dir` names a folder of its own. The run flags are refused when the state folder
  already holds a `connector.toml`, which is the case once the desktop app has started its own
  connector (ADR 0107).
- `--listen 127.0.0.1:7448` picks another address when port 7447 is taken by that connector.
- An empty line on the terminal is the start press for a job that waits for the start at the
  machine; the line `pair` prints a new pairing code.

Over TCP instead of a serial device there are no run flags: the controller is set in a
`connector.toml` with `kind = "grbl-tcp"`, `host` and `port`
([connector-service-linux.md](connector-service-linux.md#network-machines-grbl-tcp-read-this-first)).
The serial device is the shorter way for a simulator.

## 3. Pair the app

In the desktop app, Machine tab, group **Connector**: enter the connector's address
(`127.0.0.1:7447`), the pairing code under **Code**, and press **Pair**. **Paired with** then
names the connector and **Controller** the machine it found.

## What trips people up

- `cargo run -p curvyo-connector-server` alone ends with "could not determine which binary to
  run": add `--bin curvyo-connector-server`.
- The pseudo-terminal path changes with every start of the simulator; start the connector again
  with the new one.
- A pairing code is valid for 10 minutes.
- The machine simulator has no limit switches yet: with the homing cycle switched on (`$22`),
  `$H` may not finish, and GRBL asks for a homing after `$22` is switched on. Leave `$20` and
  `$22` off for the simulator when that blocks.
- The machine in Curvyo and the controller's settings are two things until
  `specs/cac8-machine-follows-the-controller` is built: after a change of the travel (`$130` to
  `$132`), press Read to take it into the profile.

## Without any simulator

`--fake-controller` attaches a controller that moves nothing and only plays lines
(`--fake-lines-per-second <n>`, `--fake-alarm-at-line <n>`):

```bash
cargo run -p curvyo-connector-server --bin curvyo-connector-server -- --fake-controller --pair --state-dir /tmp/curvyo-connector-fake
```

## Canonical jobs from Curvyo (bkdk slice 1b)

When the connector holds the machine config of the job's mode (spindle or laser), Curvyo sends the job as canonical
text (format `rs274ngc`, first line `(curvyo canonical 1 <mode>)`, or `2` when the job needs E6 to E8) with the job's tool table, and the connector
translates it once to the controller's dialect with its own config; the bytes equal what Export writes while the page's copy says what the connector holds. There is no dialect-text fallback for a machine the connector holds a config for
(Frage r4q1): a change raised over a fixture is `(curvyo change_safe_z <z>)` (E6), the stock's centre for a plate on the
workpiece is `(curvyo stock_centre <x> <y>)` (E7), a laser job that homes first is `(curvyo home)` (E8), all canonical 2;
the change height and the spin-up are fields of the spindle section (`change_height_mm`, default 30, and `spin_up_s`,
default 3, each written only when not the default; config format stays 1); reference marks are named in the canonical
lines of the job map. A connector that announced canonical versions without 2 greys Send for such a job ("This machine
needs a newer connector"). Send job... reads the first line of a file the same way:
`(curvyo canonical` sends it as `rs274ngc`, anything else as `gcode`. A LAN or cloud connector without the version
refuses it in the app. On a GRBL controller the laser section needs the controller's `$30`; without it Send is greyed
("The controller reports no S maximum").

## Hooks without hardware (bkdk slice 2)

Outputs on a connector hook (a relay, a light, the air pump's flow) run with no machine: two fixture hooks that only
write down what the connector called. The fixtures are `curvyo-connector-io/tests/fixtures/hooks/record` (one hook, used
under two ids) and the test that uses them, `curvyo-connector-io/tests/hub_outputs_bkdk.rs` (`s2_c16_*`), runs the whole
chain on the built-in virtual GRBL's simulator with no hardware.

1. Make a folder with the hook twice, as plain executable files you own (`--hooks-dir` lets the connector's user own them):

   ```bash
   mkdir -p ~/curvyo-hooks
   cat > ~/curvyo-hooks/record <<'SH'
   #!/bin/sh
   dir=$(dirname "$0")
   env | grep -e '^CURVYO_' | sort >> "$dir/record.out"
   echo "--" >> "$dir/record.out"
   SH
   chmod 755 ~/curvyo-hooks/record
   ```

2. Enable it as two add-ons in `connector.toml` and apply it (`curvyoctl apply-config`); start the connector with
   `--hooks-dir ~/curvyo-hooks`:

   ```toml
   format = 11

   [[addons]]
   id = "air"
   kind = "air-pump"
   flow = true
   hook = "record"

   [[addons]]
   id = "relay"
   kind = "switch"
   flow = false
   hook = "record"
   ```

3. In the app, move the laser machine (Machines tab, Setup row, **Move**), pick the Air pump's Drive **Connector hook**
   with Hook `air` (the config becomes format 2, the air is output 1), and add the output **Relay** on the hook `relay`
   with Safe Off in the Settings tab's **Outputs** group. The file `~/curvyo-hooks/record.out` then shows, for each call,
   `CURVYO_ADDON`, `CURVYO_EVENT` (`start`, `set`, `end`) and `CURVYO_VALUE`.

What to expect, and what the virtual GRBL receives:

| You do | The file shows | The virtual GRBL receives |
|---|---|---|
| Relay **On**, then **Off**, no job | `relay start`, `relay set 100`, `relay set 0` | nothing |
| A laser job with an air flow | `air start`, `relay start`, `air set <flow>` before each operation, then `air end done`, `relay end done` | a `G4 P0` for each call; no marker, no `M67`, no `M64` |
| **Send job...** with `(curvyo canonical 1 laser)`, `M4 S0`, `G0 X0 Y0`, `M64 P2`, `G1 X5 Y0 S500 F6000`, `M65 P2`, `M5`, `M2` | `relay set 100` and `relay set 0` at those places | `G4 P0` where the hook runs, the moves as written |
| Stop a job while the relay is on | `relay end stopped`, and with a safe value above 0 `relay start`, `relay set <safe>` | nothing for the relay |

## Outputs from operations (bkdk slice 2b)

An operation can name one output of the machine; the job switches it on for that operation and back to its safe value after
it, and the hand switch also works while a job is held and for pin outputs. All of it runs with no machine on the
fixtures of "Hooks without hardware" and the virtual GRBL; `curvyo-connector-io/tests/acceptance_bkdk_s2b_e2e.rs`
(`s2b_c15_*`) runs steps (a) to (e) from the texts the app sends (the goldens of
`curvyo-editor-wasm/tests/fixtures/operation_outputs/`).

1. Set up the hooks as above (the add-on `relay` on the fixture hook, `--hooks-dir ~/curvyo-hooks`). For the pin steps start the
   virtual GRBL as grblHAL, which takes `M62` to `M65`, `M67` and `M68` and prints each pin change; plain GRBL 1.1 answers them
   `error:20`:

   ```bash
   cargo run -p curvyo-connector-io --example grbl_virtual -- --grblhal
   ```

2. In the Machine pane's Outputs group have **Relay** (output 2, hook `relay`, Safe Off) and **Light** (output 3, pin 3). The
   machine's dialect key decides what a pin may do: `laser-grblhal` and `mill-grblhal` write pin words, `laser-grbl` and
   `mill-grbl` do not and the pick says so ("Pin 3 · laser-grbl writes no M62").

3. On a laser or mill page open an operation's settings: the row **Output** sits under the number fields (after Step-down on a
   mill). Pick **Relay** on Cut 1 and leave Cut 2 on **None**. Each pick is one History step "Edit output".

What to expect:

| Step | You do | The file (`record.out`) and the log show |
|---|---|---|
| (a) | A laser page, Cut 1 on Relay, Cut 2 on None, Send | `relay set 100` before Cut 1's moves, `relay set 0` after them, none around Cut 2; the log shows `G4 P0` and no marker |
| (b) | The same page against a connector whose config is keyed `laser-grblhal`, Cut 1 on Light | `M62 P3` before and `M63 P3` after Cut 1's moves in the log |
| (c) | A mill page, the same | the hook on `mill-grbl` runs end to end. On `mill-grblhal` the pin words are in the job's text (Export, or the Send preview): Send stops at the mill file's `T1 M6` with `error:20` because the virtual machine has no changer, so the job ends Failed at that line before the pin words run; the pin words by hand (d) need no changer |
| (d) | Pause inside Cut 1, press Relay **Off** and Light **Off** (the switches are enabled while a job is held), then Resume | `relay set 0`, the pin's word in the log; Resume shows busy ("Resuming"), then `relay set 100` and the pin's job value come first, then the job goes on |
| (e) | Stop in the middle of Cut 1 | `relay end stopped` and the relay at its safe value, the pin off in the log; no notice in the app |

Resume never runs the job with a hand value: an output that was switched by hand is set back first. If that fails (rename the
hook's file and press Resume) the pause line reads "Paused: Relay not set back (<cause>)", Resume stays enabled and tries
again, Stop takes the safe values. While a job runs, every switch is greyed "A job is running".

## Smoothie and Duet without hardware (bkdk slice 3)

Both doubles are written from the vendors' firmware documentation, **not from firmware**. Every word they speak that the
documentation did not settle is listed in `docs/technical-debt.md` ("What bkdk slice 3 leaves"); a job that runs here proves
that Curvyo speaks the words it chose, not that a board agrees. The simulators of `curvyo/machine-simulations` have neither
controller yet (a spike there is the next step).

### Smoothieware

```bash
cargo run -p curvyo-connector-io --example smoothie_virtual -- --tcp 5009 --real-time
```

It prints `Virtual Smoothieware on 127.0.0.1:5009`. Without `--real-time` it runs as fast as the host allows;
`--error-at-line <n>` answers the n-th line with an `error`. Start the connector with an empty state folder (`--pair` is refused once a `connector.toml` is there), apply this
`connector.toml` with `curvyoctl`, and pair as its owner:

```toml
format = 9
name = "smoothie-sim"
owner = "Me"
[controller]
kind = "smoothie-tcp"
host = "127.0.0.1"
port = 5009
```

```bash
cargo run -p curvyo-connector-server --bin curvyo-connector-server -- --state-dir /tmp/curvyo-connector-smoothie &
cargo run -p curvyo-connector-ctl --bin curvyoctl -- apply-config --insecure 127.0.0.1:7447 -f connector.toml
cargo run -p curvyo-connector-ctl --bin curvyoctl -- pair --name Laptop --owner
```

`curvyoctl pair` prints the pairing code. Start the double first (it waits for one connection). `curvyoctl` keeps its pairing in
the computer's credential store; without one it stops with "no credential store on this computer" (a bare VM): use the desktop
computer. The double prints each move it runs (`move to X.. Y.. Z.. at .. s`), so its log of moves can be read next to the app.

Pair the app with that code as in section 3 and try it:

1. Open a CNC page whose machine has the output format **Smoothieware** (key `mill-smoothie`), press **Send** and **Start**.
   The job runs to Done and the double's moves are the page's moves (the test that checks this without the app: `cargo nextest run --workspace -E 'package(curvyo-connector-io) & test(s3j_c15)'`).
2. With a second tool the job is **Paused at the change** (`M600` is held, never sent); **Resume** goes on.
3. Press **Pause**, then **Stop** in the middle, then **Continue job**: the connector sends the entry lines in the Smoothie
   dialect and the rest of the job. A Pause waits for the queued moves (up to 32); a Stop while the board moves loses its
   position, and Continue after that is refused by name.

The steps above were checked by the tests of `curvyo-connector-io` (`smoothie_jobs_bkdk_s3j`, `duet_jobs_bkdk_s3j`), which drive
the connector's hub over the doubles; the example programs were smoke-tested by hand, and the app was not driven through them.

### Duet

```bash
cargo run -p curvyo-connector-io --example duet_virtual -- --tcp 8080 --real-time
```

`--close` makes it close the connection after every answer (the other transport mode), `--unhomed` reports the axes as not
homed, `--error-at-line <n>` answers the n-th line of the next file with an `Error:` reply. `connector.toml`, `kind =
"duet-http"`, `host = "127.0.0.1"`, `port = 8080`, `format = 9`, applied and paired as above; then the same demo with a CNC page of key `mill-duet`:
the job is uploaded to `0:/gcodes/curvyo-job.g`, read back, and started with `M32`; **Pause** is `M25`, **Resume** `M24`,
**Stop** is `M25` then `M0`; a Continue job uploads `curvyo-continue.g` and needs the axes homed ("Not homed" otherwise).

### What these two do not do

Home, Jog, Frame and Unlock stay greyed ("Not for Smoothieware yet", "Not for Duet yet"), neither takes an output (Send and
Export refuse "Output n: ... takes no outputs yet" by name), and a Duet standalone board's `config.g` is not read over HTTP.

The connector's `connector.toml` format stays 11 (`CONFIG_FORMAT`); the two kinds need format 9, which they already did.

## Laser dialects without hardware (bkdk slice 4)

The three laser tables (Smoothieware, FluidNC, Marlin) are written from the firmware documentation ADR zy8h cites, **not from
firmware**, and neither double is the firmware: the virtual GRBL is not FluidNC and `smoothie_virtual` is not Smoothieware.
A job that runs here proves that Curvyo speaks the words the table chose, not that a board agrees. Every word is listed as
unverified in `docs/technical-debt.md` ("What bkdk slice 4 leaves").

1. **Export, each dialect.** In the Machines tab, own laser machine, set the Output format to **Smoothie**, **FluidNC** or
   **Marlin** (the three rows read "Untested on hardware"), then **Export job file** on a laser page. The files equal the goldens of
   the formats crate's own repository (https://github.com/curvyo/machine-formats, at the tag the workspace `Cargo.toml` pins):
   `tests/fixtures/laser_smoothie_dynamic.gcode`, `laser_fluidnc_dynamic.gcode` and `laser_marlin_dynamic.gcode` (with the
   Laser mode switch off: `..._constant.gcode`); they run in that repository's CI. What a dialect cannot write is refused by
   name and Export is greyed with the words: an air pump or air assist on Smoothieware ("Smoothieware has no air assist word
   yet"), outputs and constant power the same way. Marlin's Max power and Smoothie's read "Set by the dialect".
2. **FluidNC on the virtual GRBL.** Start `cargo run -p curvyo-connector-io --example grbl_pty`, connect a GRBL connector to it
   (sections 2 and 3), set the laser's Output to **FluidNC**, **Send**, **Start**. The job runs to Done and the virtual GRBL
   receives the `laser-fluidnc` lines with its own `$30` as the scale. Without a `$30` Send is greyed "The controller reports no
   S maximum". The test that checks this without the app:
   `cargo nextest run --workspace -E 'package(curvyo-connector-io) & test(s4_c13)'`.
3. **Smoothieware on `smoothie_virtual`.** Start the double and the connector as in "Smoothie and Duet without hardware"
   above, set the laser's Output to **Smoothie**, **Send**, **Start**, then Pause, Resume and Stop. The job runs to Done and
   the double prints each burn with its power as a fraction. Home, Jog and Frame stay greyed "Not for Smoothieware yet", and
   Continue job on a laser job reads "Not for laser jobs yet". Without the app:
   `cargo nextest run --workspace -E 'package(curvyo-connector-io) & test(s4_c12)'`.
4. **Marlin.** The page offers Export only: no Send button, no Connection group, no Machine pane toggle.

The app and the three exports were checked by the tests named above; the browser was not driven through these steps (the
tester's checklist is `specs/bkdk-canonical-machine-interface/ux-notes.md` 9.10). `connector.toml` stays at format 11 and the
machine config at format 2; the three keys `laser-smoothie`, `laser-fluidnc` and `laser-marlin` are new values in the existing
dialect key list.

## Plotters without hardware (bkdk slice 5)

The plotter writers (HPGL, GP-GL, CutcutGo, DXF, Design Space SVG) live in `machine-formats-core::plotter` (repository
https://github.com/curvyo/machine-formats, a git dependency since the cut) and write from a
`PlotterJob` that `curvyo-cutter-core` converts the builder's job into. Nothing here is a Graphtec, Silhouette, Cricut or
Brother machine, and none of the doubles is one: a job that runs shows that the bytes are the ones the goldens hold, not that a
cutter agrees.

1. **Export, each format.** In the Machines tab pick a cutter (Generic HPGL cutter, Silhouette Cameo 4, Cricut Maker
   (CutcutGo), Brother ScanNCut SDX, Cricut Maker 3), then **Export job file** on a plotter page. The files equal the goldens in
   `curvyo-cutter-core/tests/fixtures/` (`cutter_hpgl_*.plt`, `cutter_gpgl_*.gpgl` and `cutter_graphtec_*.gpgl`,
   `cutter_cutcutgo_*.nc`, `cutter_scanncut_*.dxf`, `cutter_mat*.svg`) and, for a hand-written job, the crate's own
   `tests/fixtures/plotter/` in its repository. Without the app:
   `cargo nextest run --workspace -E 'package(curvyo-cutter-core)' --status-level fail`.
2. **HPGL on the fake cutter.** `cargo run -p curvyo-connector-io --example hpgl_fake -- --record /tmp/page.plt` prints
   `Fake HPGL cutter on /dev/pts/<n>`. Run a connector with `[controller] kind = "hpgl-serial"`, that port and
   `flow_control = "xon-xoff"`, pair the app and **Send** an HPGL page. The record `/tmp/page.plt` equals the page's Export.
   Without the app: `cargo nextest run --workspace -E 'package(curvyo-connector-io) & test(p100_every_hpgl_golden)'` sends each
   HPGL golden through the connector and compares the bytes.
3. **CutcutGo on the virtual GRBL.** Start `cargo run -p curvyo-connector-io --example grbl_virtual` (section 1), connect a
   GRBL connector, set the page's machine to a CutcutGo cutter, **Send**, **Start**. The job runs to Done. Without the app:
   `cargo nextest run --workspace -E 'package(curvyo-connector-io) & test(p87_the_cutcutgo_goldens)'`.
4. **What has no double.** There is **no GP-GL fake cutter**: a GP-GL send is shown by `curvyo-connector-io`'s
   `plotter_send_0159` test (`p100_every_gpgl_golden`) only. DXF and Design Space have no Send. **Embroidery** files (DST, JEF,
   EXP, PES, VP3, XXX, U01) have no link at all: Export only. Ruida, Epilog and xTool have no code (`1n95` slices H to J, not
   built).

The commands in 1 to 3 without the app were run when this section was written; the app steps and the browser were not driven
(tester's checklist `specs/bkdk-canonical-machine-interface/ux-notes.md` 10.3). No wire, `connector.toml` or config format
changes.

## The machine's tool table (cac8 slice 4)

A connector keeps one tool table per machine next to the machine config, in its state directory (`tool-table.json`; same
base hash, same `ConfigChanged` refusal, same push). A row has a number (T1 to T99), a library tool, a pocket, a length and the
cutting values. Frage fr9x is open and its default is built: a job still uses the library tool's cutting values, the table's
are only shown. Only the **number** reaches the job file. The table is for the Mill family; laser, plotter and embroidery
pages have no Tools tab. Nothing here is a real tool changer: the virtual GRBL only shows that the numbers and the record agree.

1. **Start.** Start the virtual GRBL and the connector as in sections 1 and 2 (`--spindle --pair --state-dir
   /tmp/curvyo-connector-sim`) and pair the app (section 3).
2. **Add, edit, delete.** Open a CNC page. The Machine pane's **Tools** tab shows an empty table. **+ Tool** adds from the
   library (T1, T2); unfold a row to edit its length; the trash turns the row soft red, press again to delete.
3. **Restart and a second client.** Stop the connector and start it with the same `--state-dir`: the table is there again.
   `cargo run -p curvyo-connector-ctl --bin curvyoctl -- tools print` prints it as JSON. Edit in the app and print again, or
   `curvyoctl tools apply <file>` and see the app's tab change. `apply` reads the stored table's `base` right before it stores,
   so it stores over an edit made between `print` and `apply` and never answers `ConfigChanged` for an old file. To see the
   stale-base refusal, use two app windows: edit a field in one, then edit the same table in the other before it shows the push.
4. **A member.** Pair a second client as a member (`pair` on the connector's terminal): its Tools tab is read-only.
5. **Offline copy and the job.** Stop the connector. The tab shows the app's copy read-only with "Edit while connected to
   <connector>". **Export job file** for a page that uses a tool of the table: the file's `T` is the table's number, a tool not
   in the table takes the next number no row uses. An older connector answers `UnknownType` and counts as having no table.
6. **A pocket.** With a changer in the connector's machine config (the config section above), pick a pocket for a row: the
   pocket's `tool` in the config record becomes the row's number (a swap with the pocket's old number, since a pocket cannot
   be empty; `docs/technical-debt.md`). The table file is unchanged by it.

Without the app: `cargo nextest run --workspace -E 'package(curvyo-connector-core) | package(curvyo-connector-io) |
package(curvyo-connector-ctl) | package(curvyo-cnc-core) | package(curvyo-editor-wasm)' --status-level fail` (the `cac8` tests,
for example `c22_a_restart_answers_the_same_table_and_base` in `curvyo-connector-io`). The CNC profile record goes to format
21 for the stored copy; the project `format_version` is unchanged; the connector wire only gained messages.

The app steps and the browser were not driven when this section was written (the customer's check, `specs/cac8-machine-follows-the-controller/ux-notes.md` section 14).
