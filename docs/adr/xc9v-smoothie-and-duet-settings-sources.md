# ADR xc9v: Smoothieware and Duet as settings sources

**Status:** Proposed 2026-12-14 (architect). Inherits ADR rgmg's needs-customer flag (a new
controller kind each); the brief records Frage 8dpk as decided (Smoothie, then Duet, after
LinuxCNC), so nothing is asked. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slices 10b (S10b-C1 to C7) and 10c (S10c-C1 to C8). Builds on
[ADR rgmg](rgmg-linuxcnc-live-controller-and-file-settings-sources.md), whose seam it extends by
two enum arms and no new abstraction.

## Context

Every firmware fact here is **to verify against the firmware's documentation and, when it
exists, the simulator** (issue 58; no Smoothie or Duet simulator exists on 2026-12-14, issues 64
and 65 are spikes). Smoothieware: a flat `config` (or `config.txt`) of `key value  # comment` on
its SD card; `config-get <source> <key>` and `config-set <source> <key> <value>` on its console;
`M119` endstops; reached over USB serial or Telnet. Duet / RepRapFirmware: `config.g`, a G-code
file run at start (`M92`, `M203`, `M201`, `M208`, `M98 P"file"` includes), the object model
(`M409`), `M503` prints the config; files are read and written over its HTTP interface or
`M28`/`M29` and `M560` over serial.

Options:
- **A. Two more arms of rgmg's `SettingsSource`, the file store shared, the transport per
  kind** (chosen).
- **B. Wait with the shape until the simulators exist.** Rejected as the plan: the parsers,
  diffs and backups are `[repo]` criteria that need no simulator; only the transport waits.

## Decision

1. **Kinds and arms.** `SettingsSource::{SmoothieConfig, DuetConfigG}`;
   `ControllerConfig::{SmoothieSerial, SmoothieTcp, DuetHttp}` with folders
   `curvyo-connector-io/src/smoothie/` and `duet/` implementing the existing `Controller`
   trait; 10b and 10c are each their own PR after 10a. Config format: 9 for either kind.
2. **Smoothie (10b).** Pure `smoothie_config.rs` in core: byte-preserving parse, rows keyed
   `smoothie:<key>` (`KeyKind::Smoothie(String)`), unknown keys read-only, `unified_diff`.
   Write: the connector reads the whole file back first (`cat` of the config, **to verify**) and
   keeps it as the backup (size and SHA-256 checked, as rgmg 5), then sends **one `config-set sd
   <key> <value>` per changed key**, reads each back with `config-get` and stops at the first
   error or mismatch (as fv64's stop at the first refusal). No reset is sent; rows say "Takes
   effect after a reset". The diff shown is key, old, new (S10b-C2), not a file diff, because
   the file itself is not uploaded.
3. **Duet (10c).** Pure `duet_config_g.rs`: parse `config.g` lines; each parameter of a
   recognised M-code (`M92 X`, `M203 Y`, `M201 Z`, `M208 X` low and high) is a row keyed
   `duet:M92.X` (`KeyKind::DuetParam { code, letter }`; the prefix rule of rgmg 3), other lines
   read-only; `apply` changes only
   that parameter's text. An `M98` include or a later line that sets the same parameter (for
   example `config-override.g` after `M501`) is followed when the connector can read the file,
   and the row shows the effective value and the file (S10c-C2). Write: the rgmg flow with a
   file upload (diff of `config.g`, Confirm with the file hash, backup kept on the connector
   host, upload of `config.g` only, read back and compared). No runtime `M92` or `M203`, no
   reset.
4. **Points on Duet.** The Second position row is absent (`G30` is bed probing); the Park
   position row only if the firmware has `G28.1`-like storage (**to verify**, else absent).
   Both are already GRBL-only in 10a (rgmg 9): 10c offers no point writes either.
5. **Facts.** Both kinds fill their column of rgmg's `facts.rs` (`M119`, the object model).
6. **Stop** is the firmware's own (`M112` is an emergency stop that needs a reset on both;
   the kind chooses the softer stop if one exists, **to verify**); no motion in 10b or 10c.

## Consequences

- No crate, no dependency (Duet's HTTP needs only a minimal `std` HTTP/1.1 client for a known
  host; if that grows beyond a module, a new ADR). Config format 9.
- `[sim #58]` criteria have **no** runnable target today (ADR g98j); the PRs claim only `[repo]`.
- Risk: Duet's file interface differs between RRF 3 standalone, SBC mode and firmware versions;
  10c starts with the one the simulator implements.
