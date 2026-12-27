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
Curvyo connector 0.1.0, protocol 1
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
