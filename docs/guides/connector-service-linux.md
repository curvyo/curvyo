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

   A connector with several machines announces itself once, not once for each machine, and says
   nothing about its machines: Find connectors lists it once, and the app reads its machines over
   the paired connection. `advertise` is the connector's.

The unit runs under `DynamicUser=yes`; its state lives in `/var/lib/curvyo-connector`
(`StateDirectoryMode=0700`): `connector.toml`, `identity.pem`, `clients.json`, `admin.log`,
`lock` and the machine's folder `machines/<id>/` ([below](#configuration-format-and-the-state-directory)). A value set in `connector.toml` wins over a flag; there is no other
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

## Several machines

A connector runs the machines of the `[[machines]]` list in `connector.toml`. The commands about one
machine take `--machine <name|id>`, before or after the command: `status`, `confirm-start`, `stop`,
`unlock`, `jobs`, `points`, `goto`, `hook`, `jog`, `settings`, `tools` and `fixed`. With one machine
it is not needed.

```text
curvyoctl status                          # every machine: name, id, kind, state, job, lines
curvyoctl status --machine Router
curvyoctl --machine Router stop
curvyoctl tools apply table.json --machine Router
```

With several machines, `status` without `--machine` prints all of them; every other command about a
machine refuses with "Name a machine with --machine" and the names. A name is matched without regard
to case. The other commands are about the connector and refuse `--machine`; `<connector>` and
`--connector` name the connector. `get-config` and `apply-config` carry the whole list: an entry
matches by `id`, without one by name; a dropped entry removes its machine and a new one adds one.
`log verify` checks `admin.log` and the job log of every machine.

## A fixed machine

A connector built into one machine (a mill's embedded Linux) can be fixed to it. On the connector's
own computer run `curvyoctl fixed on` (with `--machine <name>` when it runs several), or put `fixed = true` under the machine in `connector.toml`.
From then on the connector refuses a change of what it is: the machine's name and its whole `[machines.controller]`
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
at its next read (Test connection, reconnect).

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
jobs. The list is kept in `<state dir>/machines/<id>/jobs/` and comes back after a restart: a job that ran shows
"Interrupted at line <n>" and is never restarted by itself. A job is on disk a moment after the
connector answered that it holds it, so a crash in that moment loses it. The waiting texts also
stay in RAM (about 320 MiB at most); a Pi needs 512 MB.

## Maintenance tasks

The connector counts the time its jobs ran (a pause and Frame, Jog and Home do not count) into the
maintenance tasks its owners add in the app, and keeps them in `<state dir>/machines/<id>/service.json` (mode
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
enables by name in `connector.toml` (`[[machines.addons]]`). The shipped
`pwm-sysfs` hook is the binary `curvyo-hook-pwm-sysfs`; install it with
`sudo install -o root -g root -m 0755 curvyo-hook-pwm-sysfs /usr/lib/curvyo-connector/hooks/pwm-sysfs`.
The contract, the trust rule and the Raspberry Pi PWM setup are in
[connector-hooks.md](connector-hooks.md).

## Stopping the service while a job runs

A started job completes (`specs/yccg-cloud` criterion 124). The first SIGTERM or SIGINT
(`systemctl stop`, a reboot, Ctrl+C in a terminal) does not stop a running or paused job: the
journal says "Exit requested: finishing <job> first; send the signal again to stop it now", the
connector takes no new job and no start ("The connector exits after this job"), skips run next,
and exits once the job has ended ("<job> completed; exiting"). Stop, Pause and the emergency stop
stay available in the apps. A **second** signal stops the job as Stop would (feed hold, then reset,
at most 6 s) and exits; `jobs.log` then says `Stopped: second signal at line <n>`. Without a
job the connector exits at once. A stop from an app is `Stopped` in `jobs.log`, and `admin.log`
names who stopped it (`job-stopped`, the client's name, `terminal` for the host's terminal).

The unit has `TimeoutStopSec=infinity`, so systemd never kills the connector on its own while a
job finishes; a shutdown or reboot waits for the job. To stop at once, send the second signal:
`systemctl kill -s TERM curvyo-connector` after the first. Only SIGKILL (`systemctl kill -s KILL`)
or a power cut end it without the safe stop.

Automatic updates restart services: `needrestart` (Debian, Ubuntu) asks or restarts
`curvyo-connector` after a library update, and `unattended-upgrades` may reboot. Both send the
first signal only, so a running job still completes, but the restart waits for it. To keep
`needrestart` from restarting the connector at all, add
`$nrconf{override_rc}{qr(^curvyo-connector)} = 0;` to `/etc/needrestart/conf.d/curvyo.conf`.
After a restart a job is never resumed by itself: it comes back "Interrupted at line <n>". After
SIGKILL or a power cut the next start finds the job started: the journal says "<job> was
interrupted near line <n>; it does not start by itself", `jobs.log` gets `Interrupted: ended
without a stop near line <n>` once, and the job waits in the list for a new start.

## Tokens and Rotate credentials

A paired computer's token is valid for 90 days from its making. At a login 45 days or later the
connector gives the app a new one, which replaces the old one at its first use; an app that
connects at least every 45 days never has to pair again. The desktop app and `curvyoctl` keep the
new token where they keep the old one: the app in the system's credential store (Secret Service
on Linux, the login Keychain on macOS, the Credential Manager on Windows) or, without one, in its
passphrase file; `curvyoctl` in the same kind of store, record `curvyoctl/<key hash>`. A token older than 90 days is refused
("This token expired; pair this computer again."). The connector's own clock decides; a
Raspberry Pi without a clock that is behind never expires a token.

`curvyoctl rotate --confirm workshop-laser` (or Rotate credentials in the app) gives the connector
a new key and removes every token: this computer keeps its pairing under the new key, every other
client must pair again (the command lists them) and is disconnected. A running job is not touched.
Compare the new fingerprint (journal: "Rotated the credentials: new key fingerprint ...") before you
pair the others again.

## The logs and `curvyoctl log verify`

`admin.log` and the `jobs.log` of each machine (`machines/<id>/jobs.log`) are append only and hash-chained: each line written since this version
ends with ` n=<n> prev=<SHA-256 of the line before>`, after one header line `#chain v1 id=...`.
Older lines stay before the header, unchained. On the host,
`sudo curvyoctl log verify --state-dir /var/lib/private/curvyo-connector` (the default is
`/var/lib/curvyo-connector`) prints one line per log, for example
`admin.log: 120 lines, chain intact (lines 1 to 14 before chaining)` or
`jobs.log: 300 lines, chain broken at line 212: changed`, and exits with 1 when a chain is broken.
The last line of a log can only be checked against what the owner apps saw. A log that cannot be
written never stops or pauses a job; the journal says so at most once a minute.

## The cloud link

A connector enrolled in a Curvyo cloud: enrolment, the states and their texts, Cloud only, what the
cloud server sees and the app's rows are in [The connector through the cloud](connector.md).

## The machine config

`machine-config.json` in the machine's folder (`machines/<id>/`) is the config the connector translates canonical jobs with (heights, tool-change
description, program lines; `specs/bkdk-canonical-machine-interface`, ADR x7wr). An owner stores it with `SetMachineConfig`, any paired
client reads it with `GetMachineConfig`; every store is one `admin.log` line `machine-config-set` with the client and the file's
SHA-256 (`base`). The file is written atomically (a temporary file, then a rename) and never edited by hand: a file that is not JSON or
breaks a rule of its format is kept as `machine-config.json.damaged` (`admin.log`: `machine-config-dropped`) and the connector starts
with no config. A file of a newer format (a downgraded connector) is left as it is, never rewritten, and canonical jobs are refused
with "This machine's config needs a newer connector". **Reset keeps this file**, so the heights and safety values survive a
re-pairing; delete it by hand to forget them.

## The tool table

`tool-table.json` in the machine's folder is the machine's tool table (tool number, library link, pocket, length, cutting values;
`specs/cac8-machine-follows-the-controller`, ADR nht4). An owner stores it with `SetToolTable`, any paired
client reads it with `GetToolTable`; every store is one `admin.log` line `tool-table-set` with the client and the file's SHA-256 (`base`). The file is
written atomically and never edited by hand: a file that is not JSON or breaks a rule of its format is kept as
`tool-table.json.damaged` (`admin.log`: `tool-table-dropped`) and the connector starts with no table. A file of a newer format is
left as it is and read as "needs a newer Curvyo". **Reset keeps this file** as well as `machine-config.json`.

## Reset

`curvyoctl reset --confirm workshop-laser` stops a running job, deletes the state (clients, logs and maintenance tasks, but not
`machine-config.json` and `tool-table.json`, see "The machine config" and "The tool table") and ends the service; it stays stopped until the next boot or `systemctl start`. On the host,
`curvyo-connector-server --reset --state-dir /var/lib/curvyo-connector` does the same while the
service is stopped. If every owner credential is lost on every computer, the only way back is that
host-side reset.

## Configuration format and the state directory

`connector.toml` is written in **format 12**: the connector's own keys (`name`, `owner`, `listen`,
`log_level`, `advertise`) at the top and each machine under `[[machines]]` with `name`,
`require_home`, `fixed` and its `[machines.controller]`, `[[machines.addons]]`, `[machines.locks]`
and `[[machines.inputs]]`. A file may list several machines or none. Two machines on one device (the
same port under any of its names, the same address, the same USB device) are refused with both names.
Files of format 1 to 11 are still read (their one machine is named after the connector) and
are not rewritten until something changes. The connector writes each machine's `id` into the file; an
id is never given again, and one from `removed/` is refused.

A serial port the connector writes gets the name that stays with the adapter: `/dev/serial/by-id/...`
when the adapter has a serial number of its own, else `/dev/serial/by-path/...` (the USB socket). A port
you do not change is left as it is written, except once: the change that turns a file of format 1 to
11 into format 12 gives its port the stable name when the adapter is plugged in.

What belongs to the machine lives in `machines/<id>/`: `machine.json` (name and controller kind),
`jobs/`, `jobs.log`, `service.json`, `machine-config.json`, `tool-table.json`, `backups/` and
`linuxcnc/`. A state directory of an older version is moved there once at the first start; a stopped
move finishes at the next one. A reset keeps `machine-config.json` and `tool-table.json` in the
folder. If the connector had one machine, the next setup's machine takes them over (of several the one
of its name, else the first); if it had several, only a machine of the same name does, then or later.

`running.json` exists while the connector runs: the address it is bound to and whether it announces
itself. A changed `listen` or `advertise` counts from the next start, and this file tells the app on the
same computer what is in use until then. A file left by a crash is ignored; do not edit it.

**Machines come and go while the connector runs.** An owner's app adds, renames and removes them;
the other machines and their jobs go on. A rename changes the name only: id, folder and paired apps
stay. A machine with a job, with waiting jobs or in motion is not removed. Each change is one
`admin.log` line (`machine-added`, `machine-renamed`, `machine-removed`). A removed machine's config,
tool table and `backups/` go to `removed/<id>/`, which the connector never reads again and a Reset
deletes; its queue, job log and tasks are deleted, and the log line carries the last head of its job
log. A machine deleted by hand from `connector.toml` is treated the same at the next start (address
`local file`). With several machines the journal's lines about one begin with its name.
