import { useCallback, useEffect, useLayoutEffect, useMemo, useRef } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import type { TestCutView } from "@/components/TestCutBar";
import { storeExtensions } from "@/lib/extensionsFile";
import { flushCncToolWrites } from "@/lib/cncToolsFile";
import type { OutputsView } from "@/lib/outputsView";
import { type ConfigView, type ConfigWrite, flushConfigWrite, moveConfig, takeConfigs, type Given } from "@/lib/machineConfigLink";
import { decodeToolsView, flushToolTableWrite, takeTables, type GivenTables } from "@/lib/machineToolTable";
import { linkStore, connectorHost } from "@/hooks/useLinkEntry";
import { setConnectorMachines, takeMachines } from "@/lib/connectorMachine";
import { flushMachineWrites } from "@/lib/machineProfilesFile";
import { flushMaterialWrites } from "@/lib/materialsFile";
import type { CncView } from "@/lib/cncView";
import { decodeProgramLimit } from "@/lib/machineSettingsView";
import { decodeListing } from "@/lib/machinePick";
import { decodeMachinesView, decodePredefined, type MachinePicker, type MachinesView } from "@/lib/machinesView";
import { NO_WORKBENCHES, type WorkbenchList } from "@/workbenches/registry";

/** The active laser page's values (`manufacturing_view_json`), `null` on another page. */
/** One row of the Fabrics tab (`specs/0160` `ux-notes.md` 22.1). */
export interface FabricRow {
  id: string;
  name: string;
  builtin: boolean;
  damaged?: boolean;
  line2: string;
  values?: Record<string, number | boolean | string>;
  lines?: [string, string][];
}

/** One set of a cutter material (`specs/0159` UX 21.1). */
export interface CutterSetRow {
  tool: string;
  label: string;
  kind: string;
  pressure: number;
  speed: number;
  passes: number;
  source: string;
}

/** One row of the plotter Materials tab (`specs/0159` UX 21.1). */
export interface CutterMaterialRow {
  id: string;
  name: string;
  damaged: boolean;
  line2: string;
  thickness?: string | null;
  setting?: string;
  sets?: CutterSetRow[];
  freeTools?: { tool: string; label: string; kind: string }[];
  tests?: { id: string; line: string }[];
}

/** The plotter Materials tab: the page machine's materials, then damaged and newer records. */
export interface CutterMaterialsView {
  hpgl?: boolean;
  /** `0159` UX 24.2 (C39): false on a CutcutGo page, whose sets have no Pressure. */
  pressure?: boolean;
  maxSpeed?: number;
  nextName?: string;
  rows: CutterMaterialRow[];
}

/** The Fabrics tab's rows: built-ins, own, then damaged and newer records. */
export interface FabricsView {
  rows: FabricRow[];
}

export interface ManufacturingView {
  id: string;
  name: string;
  process: string;
  /** The status bar's right block: machine and work area. */
  status: string;
  /** The Machine block's values (`specs/0026-machine-profile`), `null` for a workbench without one. */
  machine: MachineView | null;
  /** The texts of the `Notice` blocks that apply, by notice id. */
  notices: Record<string, string>;
  fixtures: {
    id: string;
    name: string;
    kind: string | null;
    icon: string | null;
    visible: boolean;
    values: Record<string, number | string>;
  }[];
  /** The Machine group of every output page (ADR 0098 decision 4). */
  picker?: MachinePicker | null;
  /** The CNC page's own view (`specs/0161`), present on a CNC page only. */
  cnc?: CncView | null;
}

/** A corner of the output page, as stored. */
export type OriginCorner = "top_left" | "top_right" | "bottom_left" | "bottom_right";

/** One row of the machine profile list. */
export interface MachineProfileRow {
  id: string;
  name: string;
  width: number;
  height: number;
  builtin: boolean;
  chosen: boolean;
}

/** The Machine block's values: the copy, its state against the library, the library rows. */
export interface MachineView {
  copy: {
    id: string | null;
    name: string;
    origin: OriginCorner;
    max_feed: number;
    max_power: number;
    /** Default power in percent, one decimal (`specs/0150` criterion 1). */
    default_power: number;
    /** Default speed in mm/min, at most `max_feed`. */
    default_speed: number;
    laser_mode: boolean;
    /** The machine has a motorised Z axis (`specs/0111` criterion 22). */
    motorised_z: boolean;
    /** Air assist is on (`specs/0029` criterion 25). */
    air_assist: boolean;
    /** The Focus point mode's pulse (`specs/0118` 35 a): on, its power in percent, its length. */
    focus_pulse: boolean;
    pulse_power: number;
    pulse_length: number;
    /** The output format's name, "GRBL", or "unknown" for a damaged value (criterion 39). */
    output: string;
    width: number;
    height: number;
  };
  builtin: boolean;
  state: "differs" | "missing" | null;
  can_update: boolean;
  /** The profile's fixture count, "Fixtures in profile: N" (`specs/0102` 9.1). */
  fixtures_in_profile: number;
  /** How many fixture sets the profile holds (`0113`). */
  fixture_sets_in_profile: number;
  name_notice: string | null;
  connection: { connector_address: string; controller_port: string; baud_rate: number } | null;
  library_notices: string[];
  profiles: MachineProfileRow[];
}

/** 16 random bytes for a new profile id (core has no random source, ADR 0038 §5). */
function randomBytes(): Uint8Array {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return bytes;
}

/** The page kinds read and the laser page commands; each command syncs the editor. */
/** A change of the own points of a machine profile (slice 4c). */
export type OwnChange =
  | { kind: "add"; point: { name: string; x: number; y: number; z?: number } }
  | { kind: "rename"; index: number; name: string }
  | { kind: "move"; index: number; at: { x: number; y: number; z?: number } }
  | { kind: "delete"; index: number };

export function useWorkbenches(editor: EditorSession) {
  const { getSession, sync, syncRevision } = editor;
  const list = useMemo<WorkbenchList>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.workbenches_json()) as WorkbenchList) : NO_WORKBENCHES;
  }, [getSession, syncRevision]);
  const view = useMemo<ManufacturingView | null>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.manufacturing_view_json()) as ManufacturingView | null) : null;
  }, [getSession, syncRevision]);
  const addressOfRef = useRef<(id: string) => string>(() => "");
  const run = useCallback(
    <T,>(command: (session: NonNullable<ReturnType<typeof getSession>>) => T): T | undefined => {
      const session = getSession();
      if (!session) {
        return undefined;
      }
      const result = command(session);
      sync();
      void flushMachineWrites(session, sync);
      void flushConfigWrite(session, addressOfRef.current, (command, args) => connectorHost.invoke(command, args), sync);
      void flushToolTableWrite(session, addressOfRef.current, (command, args) => connectorHost.invoke(command, args), sync);
      void flushCncToolWrites(session, sync);
      void flushMaterialWrites(session, sync);
      return result;
    },
    [getSession, sync],
  );
  const profiles = useMemo<MachineProfileRow[]>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.machine_profiles_json()) as MachineProfileRow[]) : [];
  }, [getSession, syncRevision]);
  const embroideryProfiles = useMemo<MachineProfileRow[]>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.embroidery_profiles_json()) as MachineProfileRow[]) : [];
  }, [getSession, syncRevision]);
  const cncProfiles = useMemo<MachineProfileRow[]>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.cnc_profiles_json()) as MachineProfileRow[]) : [];
  }, [getSession, syncRevision]);
  const machinesView = useMemo<MachinesView | null>(() => {
    void syncRevision;
    const session = getSession();
    return session ? decodeMachinesView(session.machines_view_json()) : null;
  }, [getSession, syncRevision]);
  // A machine that was picked, bound by itself or taken away is another connection. A layout
  // effect: the readers' first commands already name it.
  useLayoutEffect(() => {
    const rows = (machinesView?.sections ?? []).flatMap((section) => section.rows);
    for (const id of setConnectorMachines(rows)) {
      linkStore.rebind(id);
      void linkStore.reread(id, rows.find((r) => r.id === id)?.connection?.connector_address ?? "");
    }
  }, [machinesView]);
  // The connector's machine config goes to the session once per change, per machine.
  const given = useRef<Given>(new Map());
  const givenTables = useRef<GivenTables>(new Map());
  const givenMachines = useRef(new Map<string, unknown>());
  useEffect(() => {
    const rows = (machinesView?.sections ?? []).flatMap((section) => section.rows);
    const ids = rows.filter((r) => r.connection !== null && !r.builtin).map((r) => r.id);
    addressOfRef.current = (id) => rows.find((r) => r.id === id)?.connection?.connector_address ?? "";
    const take = () => {
      const session = getSession();
      if (session && takeMachines(session, ids, (id) => linkStore.get(id), givenMachines.current, Date.now())) sync();
      if (session && takeConfigs(session, ids, (id) => linkStore.get(id), given.current, Date.now())) sync();
      // The tool table of a CNC machine goes the same way (`specs/cac8` slice 4).
      if (session && takeTables(session, ids, (id) => linkStore.get(id), givenTables.current, Date.now())) sync();
      // An edit that waited behind a write goes out once the push arrived.
      if (session) void flushConfigWrite(session, addressOfRef.current, (command, args) => connectorHost.invoke(command, args), sync);
      if (session) void flushToolTableWrite(session, addressOfRef.current, (command, args) => connectorHost.invoke(command, args), sync);
    };
    take();
    return linkStore.subscribe(take);
  }, [machinesView, getSession, sync]);
  const fabricsView = useMemo<FabricsView>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.fabrics_view_json()) as FabricsView) : { rows: [] };
  }, [getSession, syncRevision]);
  const cutterView = useMemo<CutterMaterialsView>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.cutter_materials_view_json()) as CutterMaterialsView) : { rows: [] };
  }, [getSession, syncRevision]);
  // The selected test cut's detail in the plotter Materials tab (`specs/0159` UX 21.4).
  const testCutView = useMemo<TestCutView | null>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.test_cut_view_json()) as TestCutView | null) : null;
  }, [getSession, syncRevision]);
  const plotterProfiles = useMemo<MachineProfileRow[]>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.plotter_profiles_json()) as MachineProfileRow[]) : [];
  }, [getSession, syncRevision]);
  return {
    list,
    view,
    /** The machine list of the Add page group, the starting profile chosen. */
    profiles,
    /** The machine lists of the other families' kinds, by process (`specs/0159` criterion 2). */
    familyProfiles: {
      "curvyo.cutter": plotterProfiles,
      "curvyo.embroidery": embroideryProfiles,
      "curvyo.cnc": cncProfiles,
    } as Record<string, MachineProfileRow[]>,
    /** The tools of a CNC page (`specs/0161`, Tools tab). */
    cnc: {
      /** A button of the add bar: a tool of `kind` (`flat`, `ball`, `v_bit`, `drill`); the new id. */
      addTool: (kind: "flat" | "ball" | "v_bit" | "drill") => run((session) => session.add_cnc_tool(kind, randomBytes())) ?? "",
      /** A field of an own tool: empty, or the field message. */
      setTool: (id: string, field: string, text: string) => run((session) => session.edit_cnc_tool(id, field, text)) ?? "",
      /** The armed trash's second press: the own tool leaves the library, pages keep a copy. */
      removeTool: (id: string) => run((session) => session.remove_cnc_tool(id)) ?? false,
      /** F2 or a double-click: empty, or the name message. */
      renameTool: (id: string, name: string) => run((session) => session.rename_cnc_tool(id, name)) ?? "",
      /** Duplicate (Ctrl+D): the new own tool's id. */
      duplicateTool: (id: string) => run((session) => session.duplicate_cnc_tool(id, randomBytes())) ?? "",
      /** Save to library of a page's copy: the library id. */
      saveTool: (id: string) => run((session) => session.save_cnc_tool_to_library(id, randomBytes())) ?? "",
      /** "+ Material": the new row's index, -1 when none was added. */
      addFeed: (id: string) => run((session) => session.add_cnc_tool_feed(id)) ?? -1,
      /** A field of a material row (`material` renames it): empty, or the field message. */
      setFeed: (id: string, index: number, field: string, text: string) =>
        run((session) => session.edit_cnc_tool_feed(id, index, field, text)) ?? "",
      removeFeed: (id: string, index: number) => run((session) => session.remove_cnc_tool_feed(id, index)) ?? false,
      /** "New material" of the Materials group (`specs/hhhm-cnc-materials`): the new id. */
      addMaterial: () => run((session) => session.add_cnc_material(randomBytes())) ?? "",
      /** F2 or a double-click on an own material: empty, or the name message. */
      renameMaterial: (id: string, name: string) => run((session) => session.rename_cnc_material(id, name)) ?? "",
      /** A field of an own material (`cutting_min`, `cutting_max`, `fz_min`, `fz_max`, `note`, or a whole
       * range as `cutting` or `fz` with "min:max"): empty, or the range text. */
      setMaterial: (id: string, field: string, text: string) => run((session) => session.edit_cnc_material(id, field, text)) ?? "",
      /** Duplicate (Ctrl+D): the new own material's id. */
      duplicateMaterial: (id: string) => run((session) => session.duplicate_cnc_material(id, randomBytes())) ?? "",
      /** The armed trash's second press: pages keep their copy. */
      removeMaterial: (id: string) => run((session) => session.remove_cnc_material(id)) ?? false,
      /** Save to library of a page's copy. */
      saveMaterial: (id: string) => run((session) => session.save_cnc_material_to_library(id)) ?? false,
    },
    /** The Machine group of any output page (ADR 0098 decision 4): pick, reset and save. */
    output: {
      pick: (id: string) => run((session) => session.pick_output_profile(id)) ?? false,
      reset: () => run((session) => session.reset_output_profile()) ?? false,
      saveAs: () => run((session) => session.save_output_profile(randomBytes(), Date.now())) ?? "",
      /** The page's work area `index` of a plotter or embroidery machine (lead decision 2026-11-28). */
      pickWorkArea: (index: number) => run((session) => session.pick_work_area(index)) ?? false,
      /** The laser page's Head pick (`specs/qg91-machine-heads` criterion 6): one step "Change head". */
      pickHead: (id: string) => run((session) => session.pick_machine_head(id)) ?? false,
      /** The embroidery page's Fabric pick (`specs/0160` criterion 97): an id, `""` for No fabric. */
      useFabric: (id: string) => run((session) => session.use_fabric(id)) ?? false,
      /** The CNC page's Material ("Default" or a Feeds row's name), one step. */
      useCncMaterial: (name: string, id = "") => run((session) => session.use_cnc_material(name, id)) ?? false,
      /** The CNC page's Safe range in whole percent (`specs/hhhm-cnc-materials` criterion 12), one step. */
      setCncSafeRange: (percent: number) => run((session) => session.set_cnc_safe_range(percent)) ?? false,
      /** Save to library of the page's missing fabric (criterion 100). */
      saveFabric: () => run((session) => session.save_fabric_to_library()) ?? false,
    },
    /** The Fabrics tab (`specs/0160` criteria 94 to 96): its rows and the own fabrics' edits. */
    fabrics: {
      view: fabricsView,
      /** New fabric: the new id, or `invalid:<message>`. */
      add: (name: string) => run((session) => session.add_fabric(name, randomBytes())) ?? "",
      duplicate: (id: string) => run((session) => session.duplicate_fabric(id, randomBytes())) ?? "",
      /** Empty, or the name message. */
      rename: (id: string, name: string) => run((session) => session.rename_fabric(id, name)) ?? "",
      /** Empty, or the field message. */
      edit: (id: string, key: string, text: string) => run((session) => session.edit_fabric(id, key, text)) ?? "",
      remove: (id: string) => run((session) => session.delete_fabric(id)) ?? false,
      /** Moves an own fabric to `index` of the own fabrics (Up, Down, drag): a list preference. */
      move: (id: string, index: number) => run((session) => session.move_fabric(id, index)) ?? false,
    },
    /** The plotter Materials tab (`specs/0159` criteria 56, 57): rows and edits. */
    cutterMaterials: {
      view: cutterView,
      /** New material: the new id, or `invalid:<message>`. */
      add: (name: string, thickness: string) => run((session) => session.add_cutter_material(name, thickness, randomBytes())) ?? "",
      /** Empty, or the name message. */
      rename: (id: string, name: string) => run((session) => session.rename_cutter_material(id, name)) ?? "",
      /** `thickness_mm`, `design_space_setting` or `<tool>.<field>`: empty, or the field message. */
      edit: (id: string, key: string, text: string) => run((session) => session.edit_cutter_material(id, key, text)) ?? "",
      addSet: (id: string, tool: string) => run((session) => session.add_cutter_set(id, tool)) ?? false,
      removeSet: (id: string, tool: string) => run((session) => session.delete_cutter_set(id, tool)) ?? false,
      remove: (id: string) => run((session) => session.delete_cutter_material(id)) ?? false,
      move: (id: string, index: number) => run((session) => session.move_cutter_material(id, index)) ?? false,
      /** The selected test cut, `null` when none is selected. */
      test: testCutView,
      /** A press on result cell `cell` with the pressed pick: marks it, a second press clears it. */
      markTest: (mark: "best" | "second", cell: number) =>
        testCutView ? (run((session) => session.mark_test_cut(JSON.stringify(testCutView.id), mark, cell)) ?? false) : false,
      /** Save as material: `into` empty for a new one; the id, or `invalid:<message>`. */
      saveTest: (name: string, into: string) =>
        testCutView
          ? (run((session) => session.save_test_cut_as_material(JSON.stringify(testCutView.id), name, "", into, randomBytes())) ?? "")
          : "",
    },
    /** The Machines tab (ADR 0098 decisions 4 and 5): its view and its edits. */
    machines: {
      view: machinesView,
      /** The config link of `id` (Setup row, block), `null` while the connector is out of reach. */
      configView: (id: string) => JSON.parse(getSession()?.machine_config_view_json(id) ?? "null") as ConfigView | null,
      /** The Outputs group of `id` (`specs/bkdk` slice 2), `null` while it is not shown. */
      outputsView: (id: string, addons: string, jobState: string, pins: string) =>
        JSON.parse(getSession()?.machine_outputs_json(id, addons, jobState, pins) ?? "null") as OutputsView | null,
      /** One edit of `id`'s outputs: the empty string when made, else the words. */
      outputsEdit: (id: string, command: object) => run((session) => session.machine_outputs_edit(id, JSON.stringify(command))) ?? "",
      /** The hand switch of output `output` of `id`'s connector: "" when sent, else the refusal. */
      setOutput: async (id: string, output: number, value: number) => {
        let answer: { kind: string; message?: string; error?: { message?: string } };
        try {
          answer = await connectorHost.invoke("connector_set_output", { profileId: id, address: addressOfRef.current(id), output, value });
        } catch {
          return "Connection lost";
        }
        if (answer.kind === "sent") {
          // a hand switch in a hold: the next failure after Resume is the restore's (S2b-C12)
          if (linkStore.get(id).status?.state.name === "Paused") linkStore.patch(id, { handSwitched: true });
          return "";
        }
        return answer.message ?? answer.error?.message ?? "Connection lost";
      },
      /** The last write of `id`'s config, which outlives the link: its failure stays told. */
      /** The Tools tab of `id` (`specs/cac8` slice 4), `null` where the tab is absent. */
      toolsView: (id: string) => decodeToolsView(getSession()?.machine_tool_table_view_json(id)),
      /** One edit of `id`'s tool table (`{"op":"set"|"add"|"delete",..}`): the empty string when made, else the words. */
      toolsEdit: (id: string, command: object) => run((session) => session.machine_tool_table_edit(id, JSON.stringify(command))) ?? "",
      /** The pocket pick of tool `number` in `id`'s machine config: the empty string when made, else the words. */
      toolsPocket: (id: string, number: number, pocket: number) => run((session) => session.machine_tool_pocket_pick(id, number, pocket)) ?? "",
      /** The Tools tab of `id` closed: the failure it told is forgotten. */
      toolsForget: (id: string) => void run((session) => session.machine_tool_failure_forget(id)),
      configWrite: (id: string) => JSON.parse(getSession()?.machine_config_write_json(id) ?? "null") as ConfigWrite | null,
      /** Move the copy's setup to the connector: `null` on success, else the cause. */
      configMove: (id: string) => {
        const session = getSession();
        return session
          ? moveConfig(session, id, addressOfRef.current, (command, args) => connectorHost.invoke(command, args), sync)
          : Promise.resolve("Needs a newer connector");
      },
      /** Keep the connector's setup: the copy takes it. */
      configKeep: (id: string) => {
        if (getSession()?.machine_config_keep(id, Date.now())) sync();
      },
      /** A field from typed text: `{ notice }`, `{ error }` or `{}`. */
      set: (id: string, field: string, text: string) =>
        JSON.parse(run((session) => session.set_machine_value(id, field, text, Date.now())) ?? "{}") as {
          notice?: string;
          error?: string;
        },
      /** The Machine pane's Settings tab of `id` as JSON, for the link `link` (`specs/3q0n`). */
      settingsView: (id: string, link: string) => getSession()?.machine_settings_view_json(id, link) ?? "null",
      /** A typed Program field held to the limits (slice 3); the text and the sentence if it was cut. */
      programLimit: (text: string) => decodeProgramLimit(getSession()?.machine_program_limit_json(text) ?? "null"),
      setupView: (id: string, link: string) => getSession()?.machine_setup_view_json(id, link) ?? "null",
      /** The Jog tab's facts of `id` (`specs/3q0n` slice 4): the tab, family, origin and Z column. */
      jogView: (id: string, link: string) => getSession()?.machine_jog_view_json(id, link) ?? "null",
      /** The typed step and speed of `id` judged and clamped to the last read settings. */
      jogTyped: (id: string, step: string, speed: string) => getSession()?.machine_jog_typed_json(id, step, speed) ?? "null",
      /** A press on `axis` with the typed values: what to send, or why nothing is sent; `rapid` is a Ctrl press (S5-C15). */
      jogRequest: (id: string, axis: string, step: string, speed: string, rapid = false) =>
        (rapid
          ? getSession()?.machine_jog_rapid_request_json(id, axis, step, speed)
          : getSession()?.machine_jog_request_json(id, axis, step, speed)) ?? "null",
      /** One jog-device input (`specs/3q0n` slice 5) at the page's monotonic time: the arm machine's answer. */
      devices: (input: string, nowMs: number) => getSession()?.machine_devices_json(input, nowMs) ?? "null",
      /** The Jog tab's points list of `id` (`specs/3q0n` slice 4c): rows, own points, the homing words. */
      pointsView: (id: string, link: string, homed: boolean) =>
        getSession()?.machine_points_view_json(id, link, homed) ?? "null",
      /** Takes the host's read or write answer of the points. */
      pointsTake: (id: string, answer: string) => getSession()?.machine_points_take(id, answer, Date.now()) ?? false,
      /** The legs of Go to or Lower Z, or why there are none. */
      pointsGo: (id: string, request: string, head: string) =>
        getSession()?.machine_points_go_json(id, request, head) ?? "null",
      /** The Go to position row of `id` (`specs/kf5v`): fields, refusals and the legs; `typed` is the three texts as JSON. */
      goto: (id: string, link: string, typed: string, status: string, speed: string) =>
        getSession()?.machine_goto_json(id, link, typed, status, speed) ?? "null",
      /** An own point: add, rename, move (Set from here) and delete; `{}` or `{ error }`. */
      pointsOwn: (id: string, change: OwnChange) => {
        const now = Date.now();
        const run2 = (call: (session: NonNullable<ReturnType<typeof getSession>>) => string): { error?: string } =>
          JSON.parse(run((session) => call(session)) ?? "{}") as { error?: string };
        switch (change.kind) {
          case "add":
            return run2((s2) => s2.machine_points_own_add(id, JSON.stringify(change.point), now));
          case "rename":
            return run2((s2) => s2.machine_points_own_rename(id, change.index, change.name, now));
          case "move":
            return run2((s2) => s2.machine_points_own_move(id, change.index, JSON.stringify(change.at), now));
          case "delete":
            return run2((s2) => s2.machine_points_own_delete(id, change.index, now));
        }
      },
      /** The eye of own point `index` of `id` (`specs/0140-laser-positioning` LP14): its cross on the laser page. */
      pointShown: (id: string, index: number, on: boolean) => run((session) => session.set_profile_point_shown(id, index, on)) ?? false,
      /** The Set up tab's Test runs step of `id` (`specs/3q0n` slice 4b): its view for the link and head `ctx`. */
      testRunView: (id: string, ctx: string) => getSession()?.machine_test_run_view_json(id, ctx) ?? "null",
      /** A change of state or link told to the run: the actions it asks for. */
      testRunSync: (id: string, ctx: string) => run((session) => session.machine_test_run_sync(id, ctx)),
      /** One event of the step (a tick, a press, a write answered): the actions to do. */
      testRunEvent: (id: string, event: string, ctx: string) =>
        run((session) => session.machine_test_run_event(id, event, ctx, Date.now())),
      /** The legs of the run's pattern from the head, or why there are none. */
      testRunLegs: (id: string, ctx: string) => getSession()?.machine_test_run_legs_json(id, ctx),
      /** The Set up tab's Calibrate step of `id` (`specs/3q0n` slice 11): its view for the link and head `ctx`. */
      calibrateView: (id: string, ctx: string) => getSession()?.machine_calibrate_view_json(id, ctx) ?? "null",
      /** A change of state, link or the clock told to the step: the actions it asks for. */
      calibrateSync: (id: string, ctx: string) => run((session) => session.machine_calibrate_sync(id, ctx, Date.now())),
      /** One event of the step (a press, a number typed, a write answered): the actions to do. */
      calibrateEvent: (id: string, event: string, ctx: string) =>
        run((session) => session.machine_calibrate_event(id, event, ctx, Date.now())),
      /** The leg the next press of Mark sends, or why there is none. */
      calibrateLegs: (id: string, ctx: string) => getSession()?.machine_calibrate_legs_json(id, ctx),
      /** The Set up tab's Power step of `id` (`specs/3q0n` slice 12): its view for the link `ctx`. */
      powerView: (id: string, ctx: string) => getSession()?.machine_power_view_json(id, ctx) ?? "null",
      /** Place a ramp (`specs/3q0n` S12-C1): the Test grid tool on the active page; the refusal, empty when armed. */
      placeRamp: (id: string) => run((session) => session.machine_place_ramp(id)) ?? "",
      /** Whether a power ramp lies on the active page (S12-C7). */
      holdsRamp: () => getSession()?.active_page_holds_ramp() ?? false,
      /** One event of the step (a tick, a reading, a press, an end): the actions to do. */
      powerEvent: (id: string, event: string, ctx: string) =>
        run((session) => session.machine_power_event(id, event, ctx, Date.now())),
      /** The tool change's facts of `id` and the session's check of a draft: reads only, so they
       * may run while rendering (nothing syncs or draws). */
      changeView: (id: string) => getSession()?.machine_change_view_json(id) ?? "{}",
      /** The legs of a Measure press outside a change, from the stored description: `{ legs, ... }` or `{ error }`. */
      measureLegs: (id: string, request: string, head: string) => getSession()?.machine_measure_legs_json(id, request, head) ?? "null",
      changeResolve: (id: string, draft: string) => getSession()?.machine_change_resolve_json(id, draft) ?? "{}",
      /** The Jog tab's Probe section (`specs/3q0n` slice 16): whether profile `id` has one, with its feed and plate. */
      probeDefaults: (id: string) => getSession()?.machine_probe_defaults_json(id) ?? "null",
      /** The legs of a probe request and the refusal that would stop it; nothing starts. */
      probePlan: (request: string) => getSession()?.machine_probe_plan_json(request) ?? "{}",
      /** Starts the cycle; it moves nothing. */
      probeStart: (id: string, request: string) => run((session) => session.machine_probe_start(id, request)) ?? "{}",
      /** The press of the current leg: the one message to send, or a refusal. */
      probePress: (id: string) => run((session) => session.machine_probe_press(id)) ?? "{}",
      /** What the controller said of the running leg: the next message, the proposal or the failure. */
      probeEvent: (id: string, event: string) => run((session) => session.machine_probe_event(id, event)) ?? "{}",
      /** The section's state. */
      probeView: (id: string) => run((session) => session.machine_probe_view_json(id)) ?? "null",
      /** The proposal of one axis, and with `apply` the one `SetPoint` that writes it. */
      probeProposal: (id: string, request: string) => run((session) => session.machine_probe_proposal_json(id, request)) ?? "{}",
      /** The connector's answer of the `SetPoint` an Apply handed out: only a confirmed write spends
       * the axis' row; else the row stays and the answer says why. */
      probeWritten: (id: string, request: string) => run((session) => session.machine_probe_written(id, request)) ?? "{}",
      /** Ends the cycle; nothing was applied. */
      probeEnd: (id: string) => void run((session) => session.machine_probe_end(id)),
      /** How many settings of `id` differ from the controller (the toggle's pending dot). */
      settingsChanged: (id: string) => getSession()?.machine_settings_changed(id) ?? 0,
      /** A command on the session's Settings model; the machines view follows. */
      withSession: run,
      duplicate: (id: string) => run((session) => session.duplicate_machine(id, randomBytes(), Date.now())) ?? "",
      /** Add head to laser machine `id` (`specs/qg91-machine-heads`): one step, whether it was added. */
      addHead: (id: string) => run((session) => session.add_machine_head(id, randomBytes(), Date.now())) ?? false,
      /** Add machine with the predefined machine `predefined`: its copy as an own machine, one
       * step; the new id. */
      add: (predefined: string) => run((session) => session.add_machine(predefined, randomBytes(), Date.now())) ?? "",
      /** The machine database pick (`specs/cac8` slice 3): the listing of `family` (`laser` or `cnc`),
       * the line of a choice, and the pick in the Machines tab (one step, no page changes); the new id. */
      database: {
        /** The families the database has machines for, each with the process its page kind uses. */
        families: (): { family: string; word: string; process: string }[] => {
          try {
            const value: unknown = JSON.parse(getSession()?.database_families_json() ?? "[]");
            return Array.isArray(value) ? (value as { family: string; word: string; process: string }[]) : [];
          } catch {
            return [];
          }
        },
        listing: (family: string) => decodeListing(getSession()?.database_listing_json(family) ?? ""),
        choice: (family: string, entry: string, variants: string) => getSession()?.database_choice_json(family, entry, variants) ?? "{}",
        add: (family: string, entry: string, variants: string) =>
          run((session) => session.add_machine_from_database(family, entry, variants, randomBytes(), Date.now())) ?? "",
      },
      /** The predefined machines of Add machine, grouped by kind (`specs/0171` criterion 1). */
      predefined: () => decodePredefined(getSession()?.predefined_machines_json() ?? "[]"),
      rename: (id: string, name: string) => run((session) => session.rename_machine(id, name, Date.now())) ?? false,
      /** The Connection group of laser machine `id`: a library write without a step; the notice. */
      setConnection: (id: string, address: string, port: string, baud: number) =>
        run((session) => session.set_machine_connection_of(id, address, port, baud, Date.now())) ?? "",
      /** The maker's pick of the machine on the profile's connector; empty for none. */
      setConnectorMachine: (id: string, machine: string) => void run((session) => session.set_connector_machine(id, machine, Date.now())),
      /** "Add to my machines": the listed machine of the connector at `address` (empty for one
       * reached by its room) as a machine of its family, one step; the new id (`specs/0177` 62). */
      addConnectorMachine: (machine: { id: string; name: string; kind: string; spindle?: boolean }, address: string) =>
        run((session) =>
          session.add_connector_machine(machine.id, machine.name, machine.kind, machine.spindle === true, address, randomBytes(), Date.now()),
        ) ?? "",
      /** This computer's connector started on `port`: its profiles follow. */
      followLocalPort: (port: number, oldPort: number, machines: string[]) =>
        void run((session) => session.follow_local_port(port, oldPort, JSON.stringify(machines), Date.now())),
      /** The block "Differs from machine" of the active page (`id` empty) or of machine `id`
       * from the controller's settings (`specs/cac8`), read on every render: nothing is sent. */
      differences: (id: string, settingsJson: string) => getSession()?.machine_differences_json(id, settingsJson) ?? "null",
      /** Take from machine on the active page (`id` empty) or machine `id`: one step, nothing is
       * sent to the controller. Whether anything changed. */
      takeFromMachine: (id: string, settingsJson: string) =>
        run((session) => session.take_from_machine(id, settingsJson, Date.now())) ?? false,
      remove: (id: string) => run((session) => session.delete_machine(id)) ?? false,
      follow: () => run((session) => session.follow_machine()) ?? false,
      keep: () => {
        run((session) => session.keep_machine_pages());
      },
    },
    /** Add page with the Kind switch (`specs/0098` criteria 1 to 4); the new page's id. */
    addPage: (kind: string, profile: string) => {
      // The drawing tools' context ends before the canvas changes owner.
      editor.setTool("select");
      return run((session) => session.add_page_of_kind(kind, profile)) ?? "";
    },
    /** Add page with a machine of the database (`specs/cac8` slice 3): machine and page in one step;
     * the new page's id. */
    addPageFromDatabase: (process: string, entry: string, variants: string) => {
      editor.setTool("select");
      return run((session) => session.add_page_with_database_machine(process, entry, variants, randomBytes(), Date.now())) ?? "";
    },
    /** Place page (`specs/0100` criterion 15): drawing page `id` at the active laser page's
     * centre. Whether it was placed. */
    placePage: (id: string) => run((session) => session.place_page_on_active(id)) ?? false,
    setExtensionEnabled: (id: string, enabled: boolean) => {
      const text = run((session) => session.set_extension_enabled(id, enabled));
      if (text !== undefined) {
        storeExtensions(text);
      }
    },
  };
}
export type WorkbenchesApi = ReturnType<typeof useWorkbenches>;
