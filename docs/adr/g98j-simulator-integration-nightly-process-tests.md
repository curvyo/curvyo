# ADR g98j: Simulator integration: the machine simulator as a nightly test process

**Status:** Proposed 2026-12-14 (architect). No `needs-customer` question: the customer asked that
every slice of
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md) be
demonstrable on a simulator (Frage vpxk A) built in
[`curvyo/machine-simulations`](https://github.com/curvyo/machine-simulations). How this repository
uses it is the architect's choice **(Proposal)**. Answers the `adrs.md` note 40 ("Missing ADR
`simulator-integration`") and the `[sim #n]` tags of S7 to S16.

## Context

What the simulator is, as read on 2026-12-14 (`gh repo view`, its README, `docs/guides/`,
`docs/config-formats.md`, issues 53 to 59). **Nothing was cloned, built or run for this ADR.**

- A Rust workspace (`machsim-core`, `-ctl`, `-server`, `-app`, `-firmware-io`), **AGPL-3.0**,
  Linux only (Unix sockets, ptys). It runs the **real firmware** as a separate process and taps
  its step pulses: grblHAL (GPL, fetched and built by `scripts/build_grblhal.sh` at a pinned
  commit), LinuxCNC 2.9.9 (`scripts/build_linuxcnc.sh`, micromamba, about 2 GB and 5 minutes),
  FluidNC, g2core. **No release, no tag**; issue #10 (Curvyo in CI) waits on Frage gcjd, default
  B: "Curvyo picks it up itself".
- `machsim-ctl run --scenario s.toml --dump end.json --control m.sock --tcp 0 [--pty]
  [--exit-when-idle]` starts grblHAL, sends the scenario's `$n=v` lines, then prints
  `tcp 127.0.0.1:<port>` and `control <path>`; `machsim-ctl dump --control m.sock` prints the
  state as one JSON line (`machsim-dump` format 1: `steps`, `position` computed from the tapped
  steps, `firmware.status`, `firmware.settings`, `firmware.offsets` with `PRB` and `TLO`,
  `alarms`, `lines`; simulated time only). Issue 53 part A is built; **faults (part B), reset
  (C) and time triggers (D) are not.** Scenario, dump and control are **grblHAL only**.
- Probing: a tool setter and a touch plate drive grblHAL's probe input (`[PRB:..:1]`, `ALARM:5`
  without contact); no edge, no workpiece side, no noise. Homing and limit switches: issue 54,
  open.
- LinuxCNC: `linuxcncrsh` on a loopback TCP port, real time only, about 10 s to start, **one run
  at a time per host**, no probing, jog, homing or feed hold yet, no scenario or dump; the INI is
  the simulator's own file.
- Smoothie and Duet: **do not exist.** Issues 58, 64 (SmoothieV2 on Renode) and 65 (RRF spike)
  are open.
- The machine file's `steps_per_mm` "must match the firmware's `$100..$102`; a mismatch is not
  detected", and the dump's `position` comes from the steps. So a scenario whose `$100` differs
  from the machine file by 2 % probably **is** SIM-C1 (a wrong true scale) today. This is read
  from the docs and **not verified**.

Constraints: `cargo build` never touches the network; no new workspace dependency unless it
passes `cargo deny`; the simulator runs only in the nightly profile; a skipped test must not be
taken for a passed one.

Options:
- **A. A process found by an environment variable, provisioned by a nightly CI job at a pinned
  commit** (chosen). Nothing enters `Cargo.toml` or `Cargo.lock`; the AGPL and GPL programs are
  run, never linked or shipped.
- **B. A git dependency on `machsim-core`** (like `vectrace`, ADR 0048). Rejected: it brings a
  3D app's dependency tree into `Cargo.lock`, an AGPL crate into the link, and still needs the
  firmware built outside Cargo.
- **C. A container image.** Rejected for now: none exists upstream, and building one here is a
  second build of their project. Revisit when upstream publishes one.
- **D. Wait for a release artefact (issue #10, option A).** Not chosen as the start: nothing
  exists. Decision 2 switches to it when it does.

## Decision

1. **Pin.** `scripts/machsim/PIN` holds one commit SHA of `curvyo/machine-simulations`
   (no tag exists; the lead asks upstream for tags in issue #10). A Renovate `customManagers`
   entry (git-refs datasource) proposes bumps, as for the machine database (ADR qhxy).
2. **Install script, outside Cargo.** `scripts/machsim/install.sh [--linuxcnc]` clones the
   repository at `PIN` into `target/machsim/<sha>/` (inside the project, gitignored), runs
   `scripts/build_grblhal.sh`, `cargo build --release -p machsim-ctl` there, and with
   `--linuxcnc` also `scripts/build_linuxcnc.sh`; it prints the one line
   `CURVYO_MACHSIM=<dir>`. Idempotent: a finished `<sha>` directory is reused. This step fetches
   from the network; it is a provisioning step of the nightly job and of a developer who wants
   it, **never part of `cargo build`, `cargo nextest` or the pull-request gate.** When upstream
   publishes release archives, the script downloads one and checks a `sha256` from `PIN` instead.
3. **Test harness in `curvyo-connector-io/tests/support/machsim.rs`** (dev code, no new
   dependency; `serde_json` is already a dependency of the crate):
   ```rust
   pub enum Found { Ready(Machsim), Missing(String) }
   pub fn find() -> Found;                               // CURVYO_MACHSIM, then the files under it
   pub fn require(criterion: &str) -> Option<Machsim>;   // the skip-or-fail rule, decision 5
   impl Machsim {
       pub fn grblhal(&self, scenario: &Path, config: &Path) -> GrblRun;  // --tcp 0 --control
       pub fn linuxcnc(&self) -> LinuxcncRun;                             // linuxcncrsh port
   }
   impl GrblRun { pub fn tcp(&self) -> SocketAddr; pub fn dump(&self) -> Dump; }  // Drop kills
   impl LinuxcncRun { pub fn tcp(&self) -> SocketAddr; pub fn ini(&self) -> IniGuard; }
   ```
   A LinuxCNC run has **no dump, scenario or control socket** (grblHAL only upstream), and
   `machsim-ctl run --controller linuxcnc` takes no INI argument (checked in its `args.rs`): it
   runs the cloned tree's `firmware-configs/linuxcnc/machsim-3axis/machsim-3axis.ini`. So the
   S10a test points the connector's `ini` at that file, `IniGuard` copies it first and puts it
   back on `Drop`, and `install.sh` checks `git diff --quiet firmware-configs/` before reuse
   (a dirty tree is checked out again, so a changed INI never reaches the cache). Facts come from
   `linuxcncrsh` itself. The lead asks upstream (#57) for an `--ini <file>` flag.
   The connector side under test is the one already built: `ControllerConfig::GrblTcp` (0173) at
   the printed port, so the GRBL driver, the hub and the session run unchanged. Our own
   scenarios and machine files live in `curvyo-connector-io/tests/fixtures/machsim/`
   (`machines/`, `jobs/`, `scenarios/`), passed with `--config`, so no upstream example is
   relied on. Values are compared from the dump (simulated time); waits are deadlines on a
   child process, like the connector's existing real-I/O tests, never sleeps that decide a
   result.
4. **Nightly only, Linux only, one at a time.** Test files are named `sim_<spec>_<slice>.rs`
   (tests `sim_3q0n_s11::...` in the `all` binary) with `#![cfg(target_os = "linux")]`.
   `.config/nextest.toml`: the default profile's `default-filter` leaves out `test(/^sim_/)`; a
   test group `machsim = { max-threads = 1 }` holds them (LinuxCNC cannot run twice; grblHAL
   runs share the CPU). The existing nightly `test` leg passes `-E 'not test(/^sim_/)'`.
   A new job **`simulator (nightly)`** in `ci.yml`, like `connector-pi`: ubuntu, schedule and
   `workflow_dispatch` only; `actions/cache` keyed on `PIN` for `target/machsim/`; runs
   `install.sh --linuxcnc`; then `CURVYO_MACHSIM=... CURVYO_MACHSIM_REQUIRED=1 cargo nextest run
   --workspace --profile nightly -E 'test(/^sim_/)'`.
5. **Missing simulator: skip locally, fail where it is required.** `require(criterion)` returns
   `None` and prints exactly `SKIPPED <criterion>: machine simulator not installed
   (scripts/machsim/install.sh)` when `CURVYO_MACHSIM` is unset or incomplete **and**
   `CURVYO_MACHSIM_REQUIRED` is not `1`; with `CURVYO_MACHSIM_REQUIRED=1` it **panics** with the
   same text. Only the simulator job sets it, so a skipped test can never be reported green
   there, and a developer without the simulator is not blocked. The job also fails when its log
   holds a `SKIPPED sim_` line (a second guard against a test that forgot `require`). A PR that
   claims a `[sim #n]` criterion links the simulator job's run, never a local skip. The same rule
   is recommended for ADR 2sak's uinput test (`CURVYO_UINPUT_REQUIRED=1` in its job), which
   today skips although 2sak says fail; that change is the lead's.
6. **One fact per scenario.** A `[sim #n]` test names its criterion, its upstream issue and
   the dump keys it reads; when upstream changes `machsim-dump`'s `format_version`, the harness
   refuses with the version it found (no silent reinterpretation).

### Which `[sim #n]` criteria can run today

| Criterion | Today | Why |
|---|---|---|
| S1 to S4c, S6 (settings, `$J=`, `0x85`, `$#`, `G10 L20`) as an extra end-to-end | Yes, grblHAL | Real firmware; not tagged `[sim]` in the spec, a free extra |
| S7-C22 SIM-T3 (plate, setter, `[PRB:]`, `TLO`, `ALARM:5`) | Yes, grblHAL | n030 setter and plate are built |
| S11-C12 (true scale 2 % off) | **Probably**, grblHAL | `$100` against the machine file's `steps_per_mm` (verify first) |
| S14-C7 (loop converges in two rounds) | **Probably** | Same mechanism as S11-C12 |
| S10a-C11 (INI read, diff, backup, write, re-read; state and position) | Partly | `linuxcncrsh` state and position work; the INI is the cloned tree's file, guarded and restored; the write takes effect only at the next start; probe and home facts wait for #57 |
| S12-C13 (power meter), S15-C12 (crash events), S16-C14 (scripted workpiece) | No | #56 open |
| S14-C8 (lost steps), SIM-M1 to M4 | No | #59 open |
| S10b-C5, C6, S10c-C6, C7 | No | #58: no Smoothie or Duet simulator exists |
| S9 `[#55]` grblHAL ATC | No | `$341=1..3` need homing, "not supported" upstream |
| Fault paths (dropped link, `error:<n>` at a line) | No | kthx part B not built |

## Consequences

- `Cargo.lock`, `deny.toml` and the pull-request gate do not change. The nightly run gains one
  job of roughly 10 minutes plus a cold build of about 15 minutes per new `PIN` (estimate, not
  measured).
- A `[sim]` criterion is "verified" only by a green simulator job at the PIN named in the PR.
- Risks: upstream's CLI or dump changes under a bumped PIN (caught by decision 6 and the
  Renovate PR's own run); LinuxCNC start-up time on a shared runner; the steps-per-mm mismatch
  may be fixed upstream as a bug, after which S11-C12 waits for SIM-C1 in #59.
- Not verified here: that `install.sh` as described builds on `ubuntu-latest`, the run times,
  that `--tcp 0` with `GrblTcp` connects without a handshake difference, and every row marked
  "Probably".
