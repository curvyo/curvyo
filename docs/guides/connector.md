# The connector through the cloud

A connector reached through a Curvyo cloud (`specs/yccg-cloud` criteria 95 and 106): enrolment,
moving, the link's files and states, rotation, the app's rows, logs, Cloud only, and what the cloud
server can and cannot see. Installing the connector as a service, its systemd values, the
signals, the job list, `curvyoctl log verify` and Rotate credentials on the local network are in
[the connector service guide](connector-service-linux.md); the cloud itself is in
[the server guide](sync-server.md) and [Cloud operations](cloud-operations.md).

## The cloud link

A connector enrolled in a Curvyo cloud keeps one outbound connection to its machine room there,
so the owner's and the members' apps reach it from anywhere. Nothing is opened on your network for
it: the connector dials out.

- **Enrol.** On the local network or on the host, as the owner:
  `curvyoctl enrol workshop-laser --cloud https://cloud.example.org`. It prints a one-time code
  (valid 5 minutes) and waits. Give `--cloud` the address the app shows for its cloud, exactly
  (the same host name and port): the address is part of the pairing, so a connector that names
  another address of the same server (`127.0.0.1` for `localhost`, another port) gets "Wrong code"
  however the code is typed. In an owner's Curvyo app open the Machines tab, press **Enrol a
  connector** (the plus beside **Connectors**; the section shows only while the app is in a device
  group on a cloud, and the plus only on an owner's device), enter the code and press Connect.
  Both sides show four words and the other side's key; compare them, then press **Pair** in the
  app (Words differ stops both sides). The app founds the machine room and names it. `curvyoctl` then prints the
  room and the owner. A second `enrol` is refused while the connector is enrolled, and so is an
  enrolment while a job is received, waiting or running. `Ctrl-C` cancels; a cancelled or expired
  enrolment leaves nothing behind.
- **Move to another cloud or room.** `curvyoctl enrol workshop-laser --cloud <url> --replace`
  first rotates the credentials (as `rotate`, below), leaves the old room and then enrols anew;
  its first line says which room the binding ended in.
- **See the link.** `curvyoctl cloud workshop-laser` prints the address, the room, the state and
  the owner; `curvyoctl status` has the rows `Cloud` and `Owner`.

- **Files.** `cloud/link.json` (the cloud's address, the room id, the room's first entry, the
  link's state), `cloud/identity.key` (the connector's member key, secret), `cloud/keyring.bin`
  (the room's members) and, while a rotation waits, `cloud/next-identity.key`, in the state
  directory, all `0600` in a `0700` folder. The connector refuses to start when anyone but its own user may read them; fix
  it with `chmod 600` on the file named.
- **Encrypted only.** The address is `wss://` (TLS 1.3, checked against the host's trusted
  certificates, so a company CA installed on the host works). A `ws://` address is used only for
  this computer itself (`localhost`); `ws://` to another computer stops the start with exit 2 and
  "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the
  server's wss:// address."
- **Through the cloud the cloud learns nothing of your jobs**: every frame between an app and the
  connector is end-to-end encrypted (Noise) inside the cloud connection; the cloud sees who opened
  a channel to the connector, when, and how many bytes.
- **Lost link.** The connector dials again after 1 s, then waits twice as long each time up to
  60 s (with some randomness). A refusal by the cloud is retried every 60 s: `cloud-too-old`,
  `owner-disabled`, `login-required`. `deleted` (the room is gone) and `removed` (the connector
  is no longer a member) are written to `link.json` and the connector stops dialling. Each change
  is one `admin.log` line `cloud <state>` and one journal line, for example `Cloud: online`,
  `Cloud: link lost; trying again` (once per loss), `Cloud: online again after 2 min 14 s`,
  `Cloud: owner disabled on cloud.example.org; the local network still works`.
- **Rotate credentials** on an enrolled connector also makes a new cloud key; until an owner's
  Curvyo app has moved the room to it, only owners reach the connector through the cloud
  (`Cloud: the new cloud key waits for an owner's Curvyo app`).
- **A member's start** through the cloud waits for an owner, as on the local network.
- **A started job completes.** Neither a lost cloud link nor anything the cloud does stops, pauses
  or resumes a job; an app that loses its channel loses only the job it was still sending.

> **Start through the cloud only when someone can stop it at the machine.** If the connection
> drops while a job runs, you can no longer stop or pause that job from the device you started it
> on, and it runs to its end. The app does not warn you before a Start or Resume through the cloud:
> the first press starts, as on the local network. Whether a job is safe to start from somewhere
> else is your decision (customer decision of 2026-12-26, Frage 1tx9 C).
- **In the app.** Every device of the group lists the connector under **Connectors** with one
  line: `Through the cloud · Idle` (or `On the local network · Running 42 %`) while it answers,
  otherwise `Connecting...`, `Offline`, `Connection lost`, `Not verified`, `Owner
  disabled`, `Deleted on the server`, `Enrolled elsewhere`, `Removed from your devices` or `This
  cloud must be updated for machines`. A machine profile's Connection group starts with **Connector**: `By address`
  (the local network as before) or one enrolled connector; a connector with several machines has one
  row per machine (`Laser PC · Router`), each listed under the connector with its state. The choice
  is stored in the group's devices list, so every device of the group sees it. A browser always
  goes through the cloud; the desktop app takes the local network when the same connector (its
  pinned key equals the one the enrolment recorded) answers there within 2 s, otherwise the cloud.
  Through the cloud the app carries sending a job, the status, Stop, Pause and the job list; jog,
  frame, settings and setup say "Use the local network for this". "Not verified" means the
  encrypted channel failed its check (a changed, replayed, reordered or dropped message, or a
  key that is not the room's): nothing was sent and the app does not try again by itself for
  60 s; Test connection retries. An app also says it when the cloud serves the connector's member
  list as it was before a change this group has seen (a server restored from an older backup);
  the group's devices carry what they accepted in the devices list, so the way out is Remove and
  enrol again (`cloud-operations.md`, Backup and restore). A job sent through the cloud is in the job list with the
  sending device's name and the first group of its key, for example `Laptop (K3QF)`.
- **What the cloud server sees.** Who (a member key of the room) opens a channel to the connector,
  when, how long and how many bytes; whether the connector is online (`admin rooms`, the admin
  view's Connector column: online since a minute, or offline). It does not see the job, its name,
  the machine's state, the device names or the machine record (sealed with the room's key).
- **Cloud only.** To reach the connector only through the cloud, set
  `listen = "127.0.0.1:7447"` in `connector.toml`: `curvyoctl` on the host still works, the local
  network finds nothing.
- **Logs.** A job started (or sent) through the cloud ends its `jobs.log` line with
  `via=cloud member=<8 hex>`; the app's name there is the name it gave followed by the first group
  of its fingerprint, for example `Marc's browser (K3QF)`. A channel the connector refuses is
  `channel-refused` in `admin.log`.

## Stopping, logs and the service

- **Signals and the service.** SIGTERM and SIGINT never interrupt a started job; the systemd unit's
  values (`TimeoutStopSec`, `KillMode`, the restart policy) and why are in
  [Stopping the service while a job runs](connector-service-linux.md#stopping-the-service-while-a-job-runs).
- **Controller failed.** A fault in the code that talks to the controller does not end the
  connector: the job ends as after a lost link, a GRBL or Smoothieware machine is sent its stop,
  the machine shows "Controller failed" and is tried again after 1, 2, 4 up to 60 s. No job
  resumes by itself.
- **Log verification.** `curvyoctl log verify` checks the chained `admin.log` and `jobs.log`, the
  cloud's lines included: [The logs and `curvyoctl log verify`](connector-service-linux.md#the-logs-and-curvyoctl-log-verify).
- **Rotate credentials** on the local network: [Tokens and Rotate credentials](connector-service-linux.md#tokens-and-rotate-credentials).
