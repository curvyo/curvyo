// The Connection group's Connector pick (`specs/yccg-cloud` ux-notes 22.5; criteria 69, 92, Frage
// 3fhf A): "By address" or one enrolled connector of the device group, a plain write into the
// devices list. Absent outside a device group on a cloud (criterion 90).
import { useContext, useState, useSyncExternalStore } from "react";
import { CircleAlert, Plus, Server } from "lucide-react";

import { EnrolForm } from "@/components/workbench/ConnectorsSection";
import { EnrolContext } from "@/components/workbench/EnrolContext";
import { ENROL_ROW } from "@/lib/enrolBind";
import { InlinePickList } from "@/components/InlinePickList";
import { cloudRows, pickedRow } from "@/lib/connectorPickRows";
import { fieldClass } from "@/components/ui/looks";
import { bindProfile, boundRoom, connectorsStore, enrolBind, inCloudGroup, pathOf } from "@/lib/cloudConnectors";
import { connector_cloud_text, connector_cloud_word, connector_machine_state } from "@/wasm-bindings/curvyo_editor_wasm.js";

const PICK = fieldClass({ extra: "flex w-[228px] items-center justify-between px-2 pointer-coarse:min-h-9" });
const BY_ADDRESS = "";

/** The row's line 2 word of a connector (22.4). */
function stateWord(state: string): string {
  const keys: Record<string, string> = {
    ready: "",
    notVerified: "not-verified-word",
    deleted: "deleted-word",
    enrolledElsewhere: "enrolled-elsewhere-word",
    ownerDisabled: "owner-disabled-word",
    lost: "connection-lost",
    offline: "offline-word",
    connecting: "connecting",
    removed: "removed-word",
    cloudTooOld: "cloud-too-old",
    connectorTooOld: "update-word",
  };
  const key = keys[state] ?? "connecting";
  return key === "" ? "" : connector_cloud_word(key);
}

/** The pick's `data-pick-list` name: the focus finds the trigger again after a pick. */
const PICK_NAME = "connector-pick";

/** The detail of a reachable connector: "Through the cloud · Idle" (the 22.4 row's line 2). */
function rowDetail(row: { status: { name: string; percent: number | null } | null }, path: "cloud" | "lan"): string {
  const machine = connector_machine_state(row.status?.name ?? "Idle", row.status?.percent ?? -1);
  return connector_cloud_text("reachable-line", path, machine, "");
}

/** The machine states in which the connector holds a job (S5: the pick greys). */
const HOLDS_A_JOB = new Set(["Run", "Hold", "Running", "Paused", "Held"]);

/** The pick of machine `machine` (its name for the accessible name). `machineId` is the machine
 * of the connector the profile holds; a row of one of several writes it. */
export function ConnectorPick({
  profileId,
  machine,
  machineId,
  onMachine,
}: {
  profileId: string;
  machine: string;
  machineId: string | null;
  onMachine: (id: string) => void;
}) {
  const rows = useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const enrol = useContext(EnrolContext);
  const [form, setForm] = useState(false);
  if (!inCloudGroup()) return null;
  const room = boundRoom(profileId);
  const chosen = rows.find((r) => r.room === room) ?? null;
  const held = chosen !== null && HOLDS_A_JOB.has(chosen.status?.name ?? "");
  const several = chosen?.machines && chosen.machines.length > 1;
  const bound = chosen?.machines?.find((m) => m.id === machineId) ?? null;
  const label = connector_cloud_text("pick-label", several && bound ? `${chosen.label} · ${bound.name}` : (chosen?.label ?? ""), "", "");
  const removed = chosen?.machines != null && machineId !== null && bound === null;
  const picks = [
    { id: BY_ADDRESS, name: connector_cloud_word("by-address"), detail: "" },
    ...cloudRows(rows).map(({ id, name, room: of, machine: one }) => {
      // The row's line 2 of the Connectors section as its detail and in its name (22.4, 22.13).
      const r = rows.find((row) => row.room === of)!;
      const path = (r.room === room ? pathOf(profileId) : null) ?? "cloud";
      const percent = one?.job && one.job.lines > 0 ? Math.floor((one.job.line * 100) / one.job.lines) : null;
      const status = one ? { name: one.state.name, percent } : r.status;
      const detail = r.state === "ready" ? rowDetail({ status }, path) : stateWord(r.state);
      return { id, name, detail, icon: Server, ariaLabel: detail === "" ? name : `${name}, ${detail}`, tooltip: false as const };
    }),
    ...(enrol ? [{ id: ENROL_ROW, name: connector_cloud_word("enrol-from-pick"), detail: "", icon: Plus }] : []),
  ];
  return (
    <div className="flex flex-col gap-1">
      <InlinePickList
        label={label}
        ariaLabel={connector_cloud_text("pick-name", machine, "", "")}
        labelFull={label}
        rows={picks}
        greyed={held ? connector_cloud_word("job-running") : undefined}
        name={PICK_NAME}
        onPick={(id) => {
          if (id !== ENROL_ROW) {
            const picked = pickedRow(id);
            bindProfile(profileId, picked.room);
            const listed = rows.find((r) => r.room === picked.room)?.machines;
            const sole = listed?.length === 1 ? (listed[0]?.id ?? "") : "";
            // Another connector: the id held so far means nothing there.
            if (picked.machine !== null || picked.room !== room) onMachine(picked.machine ?? sole);
            // The trigger keeps the focus after a pick by keyboard (22.13; UX review S4).
            requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-pick-list="${PICK_NAME}"]`)?.focus());
            return;
          }
          // 22.3's form in place under the pick; the enrolment's end binds this machine.
          enrolBind.startFor(profileId);
          setForm(true);
        }}
        className={PICK}
      />
      {removed ? (
        <p role="status" className="flex items-start gap-1 text-xs text-[var(--destructive)]">
          <CircleAlert size={12} aria-hidden className="mt-0.5 shrink-0" />
          <span>Machine removed</span>
        </p>
      ) : null}
      {/* The enrolment's end binds the machine (a store change), which closes the form. */}
      {form && enrol && enrolBind.pendingFor() === profileId ? (
        <EnrolForm
          enrol={enrol}
          onClose={() => {
            enrolBind.cancel();
            setForm(false);
          }}
        />
      ) : null}
    </div>
  );
}
