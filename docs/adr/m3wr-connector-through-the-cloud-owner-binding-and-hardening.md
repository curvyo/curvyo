# ADR m3wr: The connector through the cloud: ADR 0070 confirmed and amended, a started job always completes, owner binding, freshness, hardening

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slice d, revised the same day
after the customer's principle (below), revised 2026-12-09 (transport rule, criterion 124,
layouts). Not `needs-customer`: ADR 0070 (accepted 2026-11-17) and ADR 0071 (accepted 2026-11-18)
decided the persistence, security model and data leaving the
machine; ADR 0035 §7 already lets a job run on when its client goes; this ADR builds the relay
path, makes that rule explicit for every disturbance of the epic, and hardens the LAN path without
changing accepted behaviour. Amends ADR 0070 decisions 5 and 9 and its "freshness" consequence, and
ADR 0035 §4 (token lifetime), by notes on acceptance.

## Customer answers 2026-12-09

- **Transport rule** (ADR 7xv5): the connector's link to a cloud is `wss://` only; `ws://` only to
  loopback (decision 2). ADR 0070 decision 8b (built-in relay on a plain LAN address) is not built
  in this epic (decision 1).
- **Criterion 124, a service stop during a job:** the customer: little can be done; a restart
  policy that resumes the job at start is possible but itself critical. Decided in J9 and J16: a
  job is never resumed automatically; a termination signal finishes the running job before the
  connector exits; a second signal stops it safely; SIGKILL and power loss stay a documented limit.

## Customer answers 2026-12-08

- **Principle:** the material and the smooth completion of a started job rank as a high good; an
  aborted laser or CNC job often destroys material that may be a finished one-off. He suggested
  transferring the whole G-code file to the connector so that the job never depends on a network
  link. That is already so (decision 7, J0, checked against the code); this revision makes it and
  every consequence a numbered decision. The earlier "pause on link loss" alternative is dropped.
- **Frage eypw** (open, default A): the cloud has no certificate authority of its own; the
  connector trusts the operating system's roots (decision 2).
- **Frage 183b A**: one cloud per maker (ADR 0070 decision 8c) stands; nothing here assumes the
  cloud's operator is trusted (Noise `KK` end to end, decision 4).

## Context

ADR 0070 (machine room, Noise `KK` channel through `ChannelOpen/Msg/Close`, enrolment by CPace
under `curvyo-enrol-machine-v1`, LAN mode kept, built-in relay) is unbuilt. Since then ADR 0071
made enrolment an owner's `curvyoctl enrol` and a member's start wait for an owner's confirmation;
ADR 0107 lets the desktop app start a local connector and refuses its `Shutdown` while a job runs
unless the owner agrees; `0177` puts several machines behind one connector. Today's code
(`curvyo-connector-io`): a blocking TLS 1.3 server on `rustls`/`ring` with `MAX_CONNECTIONS = 8`
counted before authentication (`server.rs`), SPAKE2 codes of 10 minutes, one use, three wrong
tries, bearer tokens stored as SHA-256 and never expiring, the key in `identity.pem` (`0600`),
`admin.log` and `jobs.log` as plain appended lines, and a job fully transferred before `Start`.

## Decision

1. **Confirmed as written in ADR 0070:** the machine room per connector (decision 1), who may
   command (decision 2 with ADR 0071 decision 7), the relay holding no lease (3), what the relay
   stores and sees (4), no job queue on the relay (5: `ChannelOpen` to an offline connector is
   refused `offline`, within 10 s of the relay's ping rule), browser reach as a group device (6),
   LAN mode unchanged (8a), one cloud per maker (8c). The channel frames join relay protocol 4
   (ADR 17n3). (2026-12-09) The built-in relay (8b) is **not built in this epic**: ADR 0070 serves
   it on a plain `ws://` LAN address, which ADR 7xv5 forbids; it returns with the connector's TLS
   programme (EST, ADR 0035), a later story. A stand-alone connector is reached directly (8a).
2. **The connector's outbound link.** A blocking `tungstenite` client on its own thread. To a cloud
   with a `public_url` it dials `wss://` and checks the certificate against the native roots
   (`rustls-native-certs`, locked through `curvyo-storage-io`; settles ADR 0070 decision 9;
   `webpki-roots` is not used), so an operator CA is trusted by installing it in the host's store.
   (2026-12-09) Any other address is refused at start with ADR 7xv5's text and exit code 2,
   except `ws://` to a loopback cloud on the same host (`check_encrypted` of `curvyo-sync-core`,
   an edge the relay client needs anyway). The address text is the cloud's canonical address (ADR
   49wc decision 2) because it is bound into the Noise prologue. Reconnect after 1 s, doubling to
   60 s, with jitter.
3. **Owner binding** (criteria 67, 76, 77, 86). The owner is the account the machine room is
   linked to (ADR zway decision 2). With accounts on, the relay tells the connector's connection
   the owner's display name in `Welcome` (informational; the cryptographic owner is the room's
   admin set). (2026-12-09) **Layout**, relay protocol 4 `Welcome` (tag `0x82`): `head_seq u64 ‖
   snapshot_seq u64 ‖ connection u64 ‖ owner_len u8 ‖ owner [owner_len]`, little-endian as every
   frame; `owner` is the linked account's display name in UTF-8 (at most 255 bytes, ADR k68q
   decision 4), `owner_len = 0` when the room is not linked or login is `"off"`; invalid UTF-8 or
   trailing bytes are malformed. A protocol 3 connection keeps the 24-byte `Welcome`. The relay
   cannot tell a machine room from a workspace, so every admitted member of a linked room
   receives the name, collaborators in a shared workspace included (security document §6)
   **(Proposal; the alternative is the enrolling app sending the name inside the channel, which
   the relay then never sends)**. A room linked to a disabled account is refused `account-disabled`: the connector
   shows "owner disabled" on its console and to LAN apps and keeps the LAN path; a running job is
   untouched (decision 7, J5). Moving to another owner is a fresh enrolment; the connector holds
   one machine room at a time **(Proposal)**. Without an account a machine room behaves as ADR
   0070, during ADR zway's grace too.
4. **Who may open a channel** (criteria 73, 91). The relay forwards `ChannelOpen` only between two
   admitted members of one machine room and answers a non-member `not-a-member` whether or not the
   target exists; the connector replays the keyring itself and refuses any non-member.
5. **Freshness against a withholding cloud** (criterion 75). Every channel handshake carries, in
   the Noise `KK` payload, the opener's heads of the machine room keyring; when the connector lacks
   entries the opener sends them inside the channel (`KeyringEntries`, additive), the connector
   validates them by its own replay, and a removed identity's channels close at once. A **start**
   from a peer whose heads the connector lacks waits until the entries arrived; the connector
   reports its heads in its own `Welcome` (the JSON message of `curvyo-connector-core`, inside TLS
   or the channel, not the relay frame), and an owner's app that holds more shows "This machine
   has not seen your latest change". (2026-12-09) Field, additive and absent when the connector
   is in no machine room: `"keyring_heads": ["<64 lower-case hex>", ...]`, the SHA-256 entry hashes
   (security document E3) of the machine room keyring's heads, ascending. A removal never stops a job that is running (J5). **Residual:** a
   withholding cloud together with a stolen owner device, while no honest owner device opens a
   channel, lets the stolen device start.
6. **Hardening of the connector.**
   - *Slots* (criterion 78): the 8 slots count authenticated connections only, and the eighth is
     kept for an owner: with 7 in use only an owner connection is admitted, so an owner can always
     reach Stop (J7). Before `Auth` or a finished pairing a connection is unauthenticated: at most
     2 per source address and 16 in total, closed after 10 s. Through the cloud, the connector
     accepts at most 8 channels with the same owner reservation.
   - *Pairing tries:* ADR 0071 decision 6 stays (10 minutes, one use, three wrong tries).
   - *Secrets* (criterion 79): key, token hashes, the machine-room identity and room keys are files
     in the state directory, `0600`, directory `0700`, owned by the service user; never in
     arguments, environment or logs. No OS key store **(Proposal)**: the typical host is a headless
     Pi; the file mode stops other users, nothing stops root.
   - *Token lifetime* (criterion 80): a LAN token is valid 90 days from issue; a token older than 45
     days is answered with a fresh one after `Auth` (`TokenRenewed{token}`, additive); expiry is
     checked only at `Auth`, never on an open connection (J4). Stored as hash plus issue date
     (`clients.json` format 3, golden file).
   - *Rotate credentials* (owner, app or `curvyoctl rotate`): a new TLS key and certificate, every
     token invalidated, a new connector identity in the machine room (`AddMember` new,
     `RemoveMember` old, `NewEpoch`, written by the owner's device over the channel); the app
     lists the devices that must reconnect. Allowed while a job runs and does not touch it (J12):
     it is a response to theft and must not wait hours for a job to end.
   - *Tamper-evident logs* (criterion 81): `admin.log` and `jobs.log` gain a last field, the hex
     SHA-256 of the previous line (the first line chains to a 16-byte random file id in a header
     line). `curvyoctl log verify` reports a changed, removed or inserted line; lines before the
     change are "before chaining". The head hash goes into the connector's `Welcome` (2026-12-09:
     additive field `"log_heads": {"admin": "<64 hex>", "jobs": "<64 hex>"}`, each the SHA-256 of
     the file's last line, or of its header line when it has no entry yet); owner apps keep the
     last seen one and report a log that no longer extends it.
7. **A started job always completes** (criteria 82, 113 to 119; R-MFG-013). Rule: **nothing on the
   network or account side ends, pauses or alters a started job.** A job ends only by (a) its
   program's end, (b) an explicit `Stop` or `Pause` from an authenticated client (owner or member:
   both may stop, `curvyo-connector-core/src/access.rs`; through the cloud, on the LAN or by
   `curvyoctl stop`), (c) the host's own act (a signal to the connector process), or
   (d) the machine itself (its stop button, an alarm, a limit switch, a door interlock, power).
   The job log names which (criterion 119). Each disturbance of the epic, decided:
   - **J0 Whole job on the connector before `Start`** (built). `SubmitJob{bytes, sha256}` announces
     the job; `JobChunk`s of at most 256 KiB arrive in order; `Assembly::push` refuses a gap,
     a repeat, an oversize (at most 64 MiB) or a byte outside the dialect; `Assembly::finish`
     computes SHA-256 over the **whole text** and compares it with the announced value before the
     job is held (`curvyo-connector-core/src/assembly.rs`, lines 142 and 181); only a held job
     can be started (`Start{job_id}`); the controller streams from the connector's own copy. The
     sender computes the hash over the whole text before the first chunk
     (`curvyo-connector-io/src/job_send.rs`; the browser computes it in wasm in slice d). The text
     is also written to `jobs/<id>.gcode` and checked again by `check_whole` when the connector
     restarts (`job_list/stored.rs`). Through the cloud the chunks travel inside the Noise channel
     (an AEAD per message), so the end-to-end integrity is the channel's tag per message and the
     SHA-256 over the whole text, checked on the connector before `Start` is possible. A transfer
     cut off or altered is refused, nothing reaches the machine (criterion 113).
   - **J1 Loss of the cloud link** (connector side): the connector reconnects (decision 2); its
     channels are gone; the job streams on from the connector's copy. Built for the LAN:
     `Hub::client_disconnected` drops only jobs still being received
     (`curvyo-connector-io/src/hub.rs`, `TransferAbandoned`).
   - **J2 Loss of the client** (browser tab, app, its network): the same; on return the app opens a
     channel and shows the connector's `Status` (criterion 117).
   - **J3 Cloud restart or upgrade**: the relay closes with 1012; J1 applies. A protocol change the
     connector does not speak leaves it on the LAN path.
   - **J4 Expiry mid-job** (a relay ticket, a cloud session, a 90-day connector token): expiry is
     checked only when a connection authenticates; no open connection is closed for it and no job
     is touched. A reconnect after expiry is refused until renewed; the job runs on.
   - **J5 Removal or disable mid-job** (the starting device removed from the group or the machine
     room, the account disabled or deleted, the machine room deleted by the operator): that side's
     channels close and its later commands are refused; the job runs to its end. Jobs that the
     removed identity sent and that have not started stay listed for an owner and lose their "run
     next automatically" flag, so nothing of a removed sender starts by itself. (2026-12-09,
     checked) The flag exists: `Entry::run_next_by: Option<Peer>` in `curvyo-connector-core`
     (`job_list`), set by `Message::SetRunNext`, carried out by `Machine::run_next` only after a
     `Completed` result, stored in `jobs/list.json` and kept across a restart. J5 clears
     `run_next_by` on every waiting entry whose `sent_by` or `run_next_by` names the removed
     identity; slice d gives a cloud `Peer` the member identity, so the match is exact. The owner's
     removal dialog offers "Stop the job it started" when one runs (UX note).
   - **J6 Key epoch change** of the machine room: channels are keyed by the identities' static keys
     and per-channel ephemerals, not by epoch keys; an epoch change closes no channel by itself.
   - **J7 Connection-slot limits** (decision 6): a full table refuses new connections and never
     closes an existing one; one slot and one channel stay reserved for an owner.
   - **J8 Keyring freshness**: the wait of decision 5 applies to `Start` and resume only; entries
     learnt mid-job close channels (J5), never the job.
   - **J9 Connector update or restart request**: no remote update exists (criterion 83); a
     `Shutdown` over the API is refused with "a job is running" unless an owner explicitly agreed
     to stop it (ADR 0107 decision 9, `hub/exit.rs` `check_shutdown`). (2026-12-09, criterion 124)
     **A termination signal finishes the job first:**
     - *First SIGTERM or SIGINT* while a job runs or is paused (`hub/exit.rs` `would_stop`): the
       connector does not stop it. It logs "Exit requested: finishing <job> first; send the signal
       again to stop it now", refuses `SubmitJob` and the `Start` of any other job with "The
       connector exits after this job", does not run the "run next automatically" chain, and keeps
       Pause, Resume, Stop and status on every path (LAN, cloud, `curvyoctl`, the terminal). When
       the job ends (completed, stopped, failed) it exits as today. A paused job counts as running:
       the maker resumes or stops it. A go to point (Focusing, Pulsing) is a held move, not a job,
       and stops at once as today. No job running: exit at once.
     - *Second SIGTERM or SIGINT*: today's safe stop (`stop_for_exit`: written interrupted at its
       line, `Stop`, at most `EXIT_STOP` 6 s), then exit. This is the operator's explicit
       override: `systemctl kill -s SIGTERM curvyo-connector` while a `systemctl stop` waits, or
       Ctrl-C twice in the foreground.
     - *Unit file* `curvyo-connector-server/dist/curvyo-connector.service`: `TimeoutStopSec=15`
       becomes `TimeoutStopSec=infinity`, so systemd never escalates a stop to SIGKILL on its own;
       `KillMode` stays the default `control-group` (one process); `Restart=on-failure` stays (a
       crash restores the list, J16). `systemctl stop` and `restart` then block until the job ends.
     - *Host shutdown or reboot*: systemd stops the unit and waits for it; the shipped
       `poweroff.target` and `reboot.target` carry `JobTimeoutSec=30min` with a forced action, after
       which `systemd-shutdown` sends SIGTERM to the remaining processes (the second signal: safe
       stop) and SIGKILL after its own wait. So a reboot waits up to 30 minutes for the job and then
       stops it safely. The implementer confirms both values on Debian and Raspberry Pi OS
       (`systemctl show poweroff.target -p JobTimeoutUSec -p JobTimeoutAction`) and writes them in
       the guide. Package upgrades that restart the service now wait for the job; the guide still
       excludes the service from `needrestart` and unattended restarts.
     - *Limits*, documented, not decided away: SIGKILL (`systemctl kill -s KILL`, the OOM killer, a
       forced shutdown's last step) and power loss cut the stream without a stop; what the
       controller then does with its buffer depends on its firmware and mode. Debt entry
       "SIGKILL, power loss and a forced shutdown cut a running job".
     - *Feasibility*, checked against the code: `signals.rs` takes the first signal only and
       swallows later ones (the handler is installed, no default action), so it forwards every
       signal as an event instead; `main.rs` waits on its exit channel for "job ended" or a second
       signal instead of calling `stop_for_exit` at once; the hub gets an "exit after the job" flag
       next to `frozen` that `would_stop` and the job end report; `curvyo-connector-core` gets one
       switch that refuses new starts and skips `run_next`, unit-tested there. Nothing in the hub
       or the machine stands in the way; the 15 s stop timeout of the unit file did.
   - **J10 Configuration change**: refused while a job is held, running or paused (built:
     `hub/setup.rs`, "A job is held or running; the configuration is not changed.");
     the same for the cloud settings of this epic ("cloud only", cloud room, enrolment change):
     refused with "a job is running" and possible after it ends (criterion 118).
   - **J11 Disk full or a failed write** of a log or the job store: a failed write never touches
     the machine; it is reported on the terminal. Built for the job store (`job_store.rs` ignores a
     failed write); Unverified for `admin.log` and `jobs.log` (the slice d implementer checks every
     write path and adds a test). A broken log chain is reported by `log verify`, never blocks.
   - **J12 Credential rotation**: allowed mid-job (decision 6); closes connections and channels,
     never the job. This overrides the word "credentials rotation" in criterion 118's list.
   - **J13 Rate limits** (decision 8): they slow a transfer, never a running job; `Stop` and
     `Pause` pass first.
   - **J14 Clock**: no job-path rule reads the wall clock (the hub uses monotonic time); a Pi
     without a real-time clock that steps its time changes no job.
   - **J15 The controller link** (USB or serial lost) is outside this epic: the controller stops
     when its stream stops, and the job ends failed with the controller's reason (`specs/0127`).
   - **J16 Power loss, crash or restart** (the connector host, or the machine): the connector
     restores its list from `jobs/list.json` and the texts; a started job comes back as
     **interrupted** at its last recorded line (written at most once per second, `hub/journal.rs`
     `LINE_PERIOD`), nothing starts by itself (`job_list/stored.rs` `restore`; a kept "run next"
     flag fires only after a `Completed` job), and an owner may restart it from a line
     (`specs/0118` 2e): the restart begins 16 planner blocks before the acknowledged line, so a few
     segments may burn twice and none is skipped, after the checks of `grbl/restart.rs`. That is
     today's offer; nothing in this epic changes it. (2026-12-09) **A job is never resumed
     automatically after a restart**, by the connector or by a service manager's restart policy,
     because: the controller was reset (opening the serial port resets GRBL; a power loss resets
     it too), so its position, work offset and modal state are unknown until it is homed, and a
     resume assumes the head is where the program left it; the machine was unobserved meanwhile
     (the workpiece moved or taken out, the lid open, a hand in the work area, air assist or
     extraction off, and the cause of the restart may be a fault or a fire); and an unexpected
     start after the power returns is what machinery safety forbids (Machinery Directive
     2006/42/EC Annex I 1.2.6, EN ISO 14118). Restart from a line stays a person's act at the
     machine's side, after its checks.
   **The safety side, weighed.** The rule means a remote maker cannot stop a job while his link is
   down: the connector does not stop on its own when a remote starter vanishes. It was weighed
   against the alternative (stop or pause on link loss) and rejected with the customer, because a
   stop ruins the work while the dangers of a running laser or spindle are the same whether or not
   a remote screen is connected. What remains at the machine: its own emergency stop and the
   controller's feed hold, the enclosure interlock where the machine has one, Ctrl-C on the
   connector's terminal, `curvyoctl stop` on the host, and the LAN path from any owner device.
   Motion that needs a person's hold (jogs, held moves) still stops within 300 ms without
   keep-alive (ADR 0070 amendment 2026-11-23). A start through the cloud shows once per session
   "If the link drops, Curvyo cannot stop this job from here; start only when someone can stop it
   at the machine" (**amended 2026-12-26, Frage 1tx9 C, customer decision: the app shows no such
   sentence and does not arm the first Start; the sentence lives in the connector guide,
   `docs/guides/connector.md`, and a Start through the cloud acts at the first press**), and a connector run with `--require-local-start` needs Enter at the machine on
   every path, the cloud included.
8. **Priority and rates** (criterion 88). The connector reads each channel through a token bucket
   (Proposal: 50 messages per second, bursts of 200); `Stop` and `Pause` jump the queue; job
   chunks are bounded by the job list limits (spec `0132`).
9. **Path and updates.** With both paths available the app uses the LAN path when it holds a LAN
   pairing for the machine, else the cloud, and shows which (criterion 92). No remote update; the
   app compares the connector's version with its minimum (criterion 83).
10. **Crates:** as ADR 0070 decision 9, no new crate; the Avahi code moves to `curvyo-dnssd-io`
    (ADR 49wc). `curvyo-connector-io` gains `rustls-native-certs` (locked) as a direct dependency
    and, with the relay client, an edge to `curvyo-sync-core` (frames, `check_encrypted`).

## Consequences

- A job's fate depends only on the connector, the machine and an explicit command; every network,
  account and key event of the epic is decided not to reach it (J1 to J14), with tests in
  criterion 114.
- A remote maker gives up the ability to stop while disconnected; the start confirm says so.
- (2026-12-09) A service stop or reboot waits for the running job (a reboot at most the targets'
  30 minutes, then a safe stop); a second signal stops it now; only SIGKILL and power loss cut it.
- The connector becomes the first native relay client; its link, channel mux and keyring replay
  join the hand-written Noise `KK` in the focused security review.
- `clients.json` and both logs change format (additive, golden files).
- Under any answer to Frage sw00 the channel stays end to end.

## Note 2026-12-23 (`yccg-cloud` slices d and e, architect build design)

Details: `specs/yccg-cloud/adrs.md`, "Slices d and e, build design (2026-12-23)". Amends, all
**(Proposal)**, no customer question:
- Decision 1: the channel frames join relay **protocol 6**, not 4 (a protocol 5 relay ends the
  session on an unknown tag); a machine-linked room refuses a `Hello` below 6.
- Decision 3: the owner's display name travels in a new relay frame `Owner` (`0x9a`), sent only in
  rooms linked with the new kind `machine`; the relay `Welcome` stays 24 bytes in every protocol
  (its planned `owner_len ‖ owner` tail is not built). So collaborators of a shared workspace no
  longer receive an account name. A member of a machine-linked room whose owner is enabled is
  admitted acting for that owner, after the grace too (criterion 86).
- Decision 5: the keyring heads travel in the connector protocol's `Hello` and `Welcome` (both
  paths), not in the Noise payload, whose payload is the channel version byte only; a start from a
  peer whose heads the connector lacks is refused `KeyringBehind` and repeated by the app after
  `KeyringEntries`. The connector keeps the entries it validated (`cloud/keyring.bin`) and refuses
  a cloud that serves an older keyring.
- Decision 6: slots counted after authentication (2 per address, 16 unauthenticated, 10 s; 8
  authenticated, the eighth for an owner; 8 channels, 4 in handshake); a renewal keeps the old token
  valid until the new one is used; Rotate credentials changes the cloud identity through
  `cloud/next-identity.key`, written by the first owner device that connects; log lines carry
  `n=` besides `prev=` so a removal, a change and an insertion are told apart.
- Decision 8: the channel carries credit (4 data records in flight) and a priority record for Stop
  and Pause; the 50 per second, 200 burst bucket paces the credit.
- "Cloud only" is `listen = "127.0.0.1:7447"`; no configuration format change.
- (Reconciliation, same day, with the spec and the UX notes.) J5: the sentence "The owner's
  removal dialog offers 'Stop the job it started' when one runs (UX note)" is withdrawn: My
  devices' Remove is an armed action with no dialog, and a stop inside a removal would make a
  removal look like it ends a job (ux-notes 22.8, D11); Stop stays where it always is. A removal
  also ends the removed device's LAN pairing when that app sent its member id in `Auth`.
- Decision 3: moving to another owner (`curvyoctl enrol --replace`) first writes the connector's
  self-removal in the old machine room, so the old owner's devices learn that it left; the relay
  learns a connector's room from the link kind `machine` or the connector's `Serving` frame
  (protocol 6, tag `0x1e`), and the security document's "cannot tell a machine room from a
  workspace" is replaced by the exact wording of `specs/yccg-cloud/adrs.md` §d.5 §6.
- Decision 1 and ADR 0070 decision 9: Noise `KK` is the `snow` crate (0.10, audited, Apache-2.0 OR
  MIT, no new transitive package) behind a pure wrapper in `curvyo-crypto-core`, with a
  hand-written fallback only if it fails its `cargo deny` and wasm32 gate (§d.2.2).

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): one enrolment, one room and one channel serve all machines of a connector. The machine's id is inside the sealed
frames, so the relay and the server do not change. A Stop or Pause on the priority path acts on the machine it names. J9,
J10 and J12 ask every machine. The log heads are one for `admin.log` and one per machine for its job log. The web app
that the cloud serves speaks protocol 2 only after its image is updated.
