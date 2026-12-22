# The connector as a service on Linux

`curvyo-connector-server` runs next to the laser as a systemd service and is set up from your own
computer, in the Curvyo desktop app or with `curvyoctl` (`specs/crx6-connector-three-ways`,
`specs/0128-connector-api-and-ctl`, ADR 0071). No shell on the
connector's host is needed after the install. The serial port itself is covered by
[connector-serial-linux.md](connector-serial-linux.md).

## Install

1. Copy the binary to `/usr/bin/curvyo-connector-server` and the unit
   `curvyo-connector-server/dist/curvyo-connector.service` to
   `/etc/systemd/system/curvyo-connector.service`.
2. `systemctl daemon-reload && systemctl enable --now curvyo-connector`.
3. `journalctl -u curvyo-connector` shows "Maintenance mode until <HH:MM> UTC" and the key
   fingerprint, eight groups of four.
4. First setup, from the Curvyo desktop app on another computer, within 30 minutes of the
   connector's start. With `avahi-daemon` running on the connector's host, the fresh connector
   announces itself under its host name: in the desktop app on Linux, Find connectors lists it as
   "<address> · not set up yet"; pick it, and the app runs Test connection. On macOS or Windows,
   or without `avahi-daemon` on the connector's host, type its address and press Test connection.
   Compare the fingerprint in the form with the journal line, fill the form and press Apply. The
   connector then announces itself at once under its new name (unless the applied setup says
   `advertise = false`). A connector on the app's own computer is never listed as "not set up
   yet"; that computer's connector is set up in the app's local form. After the 30 minutes the row
   leaves the list and the form is read-only; `systemctl restart curvyo-connector` opens the
   window again. `curvyoctl` does the same from a shell (below).

The unit runs under `DynamicUser=yes`; its state lives in `/var/lib/curvyo-connector`
(`StateDirectoryMode=0700`): `connector.toml`, `identity.pem`, `clients.json`, `jobs.log`,
`admin.log` and `lock`. A value set in `connector.toml` wins over a flag; there is no other
configuration file.

## Groups

The unit adds the group `dialout` (Debian, Ubuntu, Raspberry Pi OS, Fedora). Arch has no
`dialout`; the unit then fails with "Failed to resolve group". A drop-in fixes it:

```ini
# systemctl edit curvyo-connector
[Service]
SupplementaryGroups=
SupplementaryGroups=uucp
```

A Raspberry Pi's own UART (`/dev/ttyAMA0`) is not allowed by the unit; add
`DeviceAllow=char-ttyAMA rw` in the same drop-in.

## Set up with curvyoctl

From your computer on the same local network:

```text
curvyoctl identify --insecure 192.168.1.20
curvyoctl ports --insecure 192.168.1.20
curvyoctl apply-config --insecure 192.168.1.20 --fingerprint 3F2A-9C10-77B4-E2D1-0A5C-61F8-9B3E-4D27 -f connector.toml
curvyoctl pair --name Laptop --owner
```

`connector.toml`:

```toml
format = 1
name = "workshop-laser"
owner = "Marc's workshop"
[controller]
kind = "grbl-serial"
port = "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0"
baud = 115200
```

The setup window is open for 30 minutes after each start of an unconfigured connector, to local
addresses only, and nothing moves in it. Set the connector up before it is reachable through a
proxy or a tunnel: a relay makes every peer look local. A Pi without a real-time clock may print a
wrong "until HH:MM" before its clock is synchronised; the 30 minutes themselves are counted from
the start.

A second computer becomes an owner with `curvyoctl login 192.168.1.20 --code <code>`, the code
from `curvyoctl pair --name <any name> --owner` on the first one; the second computer is listed as
`curvyoctl@<its host name>`.

## A fixed machine

A connector built into one machine (a mill's embedded Linux) can be fixed to it. On the connector's
own computer run `curvyoctl fixed on`, or put `fixed = true` into `connector.toml` (format 10).
From then on the connector refuses a change of what it is: its name and the whole `[controller]`
table except `homing_timeout_s`, that is the kind, the port or host, the baud rate and the Laser or
Mill flag. The refusal is `InvalidConfig` naming the field ("controller.baud: fixed to this machine
at the connector"), and the whole message is refused, so nothing is half done.

Everything else stays editable from the Curvyo app (GRBL; other families: `curvyoctl`): Require Home, the homing timeout, the log level
and every machine parameter (travel, power, rates), so a swapped 40 W head gets its new values with
no walk to the machine. The app shows the frozen values as text with the line "Fixed to this
machine at the connector <name> · curvyoctl fixed off".

The mark is set and lifted only on the connector's own computer, with `curvyoctl fixed on|off` or by
editing the file: the app, also the one on that computer, and `curvyoctl` from another computer are
refused. Each change is one `config-changed` line in `admin.log`. An older connector refuses the
file as written by a newer version. A reset deletes the mark with the rest of the state. The app notices a mark set while it is open
at its next read (Test connection, reconnect). Lifting the mark keeps `format = 10`.

## Network machines (`grbl-tcp`): read this first

A controller of `kind = "grbl-tcp"` (`host`, `port`; for example an Ortur Laser Master 3 over
Wi-Fi, `specs/0173-connector-network`) is reached over plain TCP. **Warning:**

- The controller firmware has **no TLS and no password**. Anyone on the same network as the
  controller can drive the laser directly, with or without Curvyo.
- The connector connects to it **without complaint**: no key, no confirmation, no warning at
  start. The link between the connector and the controller is **unencrypted**; an observer on that
  network reads the whole job text, the status and the `$$` settings, and an active attacker there
  can also command the machine. This is exception X4 of rule R-SYS-015
  ([security document §12.3](../security/cloud-cryptography-and-data.md#12-transport-encryption-rule-normative)),
  decided by the customer on 2026-12-09.
- Recommended setup: put the controller on its **own isolated network**, for example a Raspberry
  Pi as the access point for the machine, running the connector, reachable for the apps over the
  LAN through the connector's TLS (the pinned listener or the cloud). Then only the connector can
  reach the controller.

## The job list

While a job runs or waits for its start, the connector takes further jobs into a list of at most
20 jobs and 256 MiB together; owners reorder it and press Start, members add and remove their own
jobs. The list is kept in `<state dir>/jobs/` and comes back after a restart: a job that ran shows
"Interrupted at line <n>" and is never restarted by itself. A job is on disk a moment after the
connector answered that it holds it, so a crash in that moment loses it. The waiting texts also
stay in RAM (about 320 MiB at most); a Pi needs 512 MB.

## Maintenance tasks

The connector counts the time its jobs ran (a pause and Frame, Jog and Home do not count) into the
maintenance tasks its owners add in the app, and keeps them in `<state dir>/service.json` (mode
0600). It is written when a job stops, whenever a task changes and once a minute while a job runs,
so a power cut loses at most a minute of counting. A job exported as a file and run elsewhere is
not counted. A file that cannot be read is moved to `service.json.damaged`, the connector starts
without tasks and `admin.log` says `service-dropped`. Reset deletes the tasks and counters with the
rest of the state.

A task in Days counts whole days on the connector's own clock, also while no job runs or the
connector is off. A Raspberry Pi without a real-time clock counts Days wrong until the network
time has set its clock. Update the apps and the connector together. An older connector starts
without tasks when Days, other units or a longer history were used; they stay in
`service.json.damaged`. An older app shows only the tasks in Job hours.

A task in Spindle hours counts the time a job ran with the spindle on (`M3` or `M4` with S above
0); a pause and the hold at a tool change do not count. A task in Cut metres counts the length a
plotter job cut or drew with the blade or pen down: HPGL and GP-GL from the commands the connector
wrote, CutcutGo G-code from the moves below its first Z height. Both read what the connector sent
or GRBL acknowledged, and the controller's buffer runs ahead of the spindle or the knife, so a
stopped job can over-count by at most what was in that buffer. A GP-GL job sent by an older app,
and G-code without a Z move, cannot be measured: the task then says "This job type is not
measured" until the next job that can.

## Add-ons and hooks

An air pump (or another add-on) can be driven from the connector's host by a **hook**, a program
root installs in `/usr/lib/curvyo-connector/hooks/` or `/etc/curvyo-connector/hooks/` and an owner
enables by name in `connector.toml` (`[[addons]]`, configuration format 4). The shipped
`pwm-sysfs` hook is the binary `curvyo-hook-pwm-sysfs`; install it with
`sudo install -o root -g root -m 0755 curvyo-hook-pwm-sysfs /usr/lib/curvyo-connector/hooks/pwm-sysfs`.
The contract, the trust rule and the Raspberry Pi PWM setup are in
[connector-hooks.md](connector-hooks.md).

## Reset

`curvyoctl reset --confirm workshop-laser` stops a running job, deletes the state (clients, logs and maintenance tasks) and ends the
service; it stays stopped until the next boot or `systemctl start`. On the host,
`curvyo-connector-server --reset --state-dir /var/lib/curvyo-connector` does the same while the
service is stopped. If every owner credential is lost on every computer, the only way back is that
host-side reset.
