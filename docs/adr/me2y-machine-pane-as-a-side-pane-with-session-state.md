# ADR me2y: The Machine pane is a side pane with session state

**Status:** Proposed 2026-12-13 (architect). The customer decided on 2026-12-13, after the
screen spikes:
- the pane has three tabs, Set up, Jog and Settings;
- every Settings group is always open;
- the assistant is a tab (Frage p712);
- the jog pad lives only in the Jog tab (Frage hcyd).

The state split below is the architect's **(Proposal)**. No customer decision is needed. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slices 1, 1b, 2 and 3.

## Context

The canvas area has one side pane at a time: page preview, font preview, image adjust and the CNC
3D preview. The "one at a time" rule is a pairwise hook today (`usePaneExclusion(fontOpen,
adjustOpen, ...)`); the 3D pane and the page preview pane keep their own flags. Connector traffic
runs through Tauri commands in `curvyo-app` (`connector_read_settings`). The frontend hands the
answer to the wasm session (`read_machine_of`), and the session fills the machine profile.

Options:
- **A. A frontend pane component and one side-pane slot; the settings model lives in the
  editor-wasm session, its logic in core** (chosen).
- **B. A second window.** Rejected: the app is one window (design system), and jogging next to
  the canvas is the point.
- **C. A section of the right-hand panel.** Rejected by the customer's decision (side pane) and by
  the rule that operations are tools, not popping panel sections.
- **D. The whole table model in TypeScript.** Rejected: the diff, the tolerance, the lock and role
  rules and the enabling need core tests (criterion 7), and `curvyoctl` must apply the same rules.

## Decision

1. **One side-pane slot.** The frontend holds one value:
   `SidePane = none | page | font | adjust | cnc3d | machine { profileId, tab }`. Opening one
   closes the other.
   - This replaces `usePaneExclusion`; the old pairwise code goes in the same PR (dead code is
     deleted where it becomes dead).
   - The pane is opened from a machine row of the Machines tab, and from the Operations tab's Jog
     button (on the Jog tab). It shows that row's profile and its connector, and stays on it until
     it is opened for another row.
2. **Tabs.**
   - A tab appears when it has content: Jog and Settings in slice 1, Set up from slice 1b.
   - A member sees only Settings, read-only.
   - Slice 1 moves the existing jog pad component into the Jog tab and deletes the Operations
     footer pad and its toggle in that PR. There is one component, and nothing is copied.
   - The Program group (slice 3, [ADR hg07](hg07-program-lines-in-the-machine-profile.md)) is a
     group of the Settings tab. It edits the machine profile through `edit_machine_record`, so
     it does not take part in Write.
3. **State ownership.**
   - **Frontend:** whether the pane is open, the profile id, the active tab, the scroll position
     and the group index. Tab memory is frontend state. The spec says "per session" and
     `ux-notes.md` §1 says "on this computer". If the final UX note keeps "on this computer", the
     tab is kept per profile in `localStorage`. It is never in the project or the profile.
   - **editor-wasm session, `session/machine_pane/`:** a `SettingsModel` per profile id:
     - `read: Option<Read { table, locks, connector_name, at_ms }>`;
     - `edits: BTreeMap<SettingKey, SettingText>`, from typed rows, Load and the assistant;
     - `skipped_lines` of the last Load;
     - `failure: Option<String>`;
     - `in_flight: bool`.

     It is kept while the app runs and is never saved. Rows are built from `connector-core`'s
     catalogue, `same` and `diff` ([ADR fv64](fv64-machine-settings-read-and-write-through-the-connector.md))
     and the locks ([ADR xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md)).
   - **Core:** the wording of a refused write is one function in `connector-core`. The job machine
     and the pane both use it, so the app's cause ("A job is running") is the connector's.
   - **`curvyo-app`:** the I/O only (`connector_read_settings`, `connector_write_settings`). The
     frontend calls them and passes the answer JSON to the session.
4. **Session API (wasm, sketch):**
   - `machine_settings_take_read(profile_id, json, now_ms)` keeps the table and locks, and fills
     the profile through the existing `read_machine_of` rule.
   - `machine_settings_rows(profile_id)` returns the view rows: group, key, name, value, unit,
     range, changed, locked and editable.
   - `machine_settings_edit(profile_id, key, text)` and `machine_settings_revert(profile_id, key)`.
   - `machine_settings_load(profile_id, text)` and `machine_settings_save_text(profile_id, comment)`.
   - `machine_settings_write_request(profile_id)` returns the `WriteSettings` JSON with `base`,
     or the cause it is disabled.
   - `machine_settings_take_written(profile_id, json, now_ms)`.
   - `machine_settings_enabling(profile_id, connector_state, role)`.

   The frontend saves files through the Tauri dialog on the desktop and a download in the
   browser.
5. **Nothing writes on its own:** not on open, on reconnect or on typing (`0118` criterion 11).
   Whether opening the tab sends a Read is the UX note's choice; it never writes.
6. **The project file does not change.** The pane and the table are session state, so there is no
   feature (criterion 7). The profile changes only through the existing fill rule and the record
   fields of [ADR s0nm](s0nm-setup-assistant-answers-and-class-table-in-library-core.md) and
   ADR hg07.

## Consequences

- The side-pane refactor touches the existing panes' open and close paths once. Their tests are
  the safety net.
- The browser build has no connector path for settings, the same as Read from machine today. The
  Settings tab there shows Load and Save only. Whether it shows at all is the UX note's choice.
- Edits survive closing the pane but not quitting the app. A Load from a saved file is the way
  back.
