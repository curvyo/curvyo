// The Connection group's Connector pick (`specs/yccg-cloud` ux-notes 22.5; criteria 69, 92, Frage
// 3fhf A): "By address" or one enrolled connector of the device group, a plain write into the
// devices list. Absent outside a device group on a cloud (criterion 90).
import { useContext, useState, useSyncExternalStore } from "react";
import { Plus, Server } from "lucide-react";

import { EnrolForm } from "@/components/workbench/ConnectorsSection";
import { EnrolContext } from "@/components/workbench/EnrolContext";
import { ENROL_ROW } from "@/lib/enrolBind";
import { InlinePickList } from "@/components/InlinePickList";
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

/** The pick of machine `machine` (its name for the accessible name). */
export function ConnectorPick({ profileId, machine }: { profileId: string; machine: string }) {
  const rows = useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const enrol = useContext(EnrolContext);
  const [form, setForm] = useState(false);
  if (!inCloudGroup()) return null;
  const room = boundRoom(profileId);
  const chosen = rows.find((r) => r.room === room) ?? null;
  const held = chosen !== null && HOLDS_A_JOB.has(chosen.status?.name ?? "");
  const label = connector_cloud_text("pick-label", chosen?.label ?? "", "", "");
  const picks = [
    { id: BY_ADDRESS, name: connector_cloud_word("by-address"), detail: "" },
    ...rows.map((r) => {
      // The row's line 2 of the Connectors section as its detail and in its name (22.4, 22.13).
      const path = (r.room === room ? pathOf(profileId) : null) ?? "cloud";
      const detail = r.state === "ready" ? rowDetail(r, path) : stateWord(r.state);
      return { id: r.room, name: r.label, detail, icon: Server, ariaLabel: detail === "" ? r.label : `${r.label}, ${detail}`, tooltip: false as const };
    }),
    ...(enrol ? [{ id: ENROL_ROW, name: connector_cloud_word("enrol-from-pick"), detail: "", icon: Plus }] : []),
  ];
  return (
    <div title={held ? connector_cloud_word("job-running") : undefined} className="flex flex-col gap-1">
      <InlinePickList
        label={label}
        ariaLabel={connector_cloud_text("pick-name", machine, "", "")}
        rows={held ? [] : picks}
        name={PICK_NAME}
        onPick={(id) => {
          if (id !== ENROL_ROW) {
            bindProfile(profileId, id);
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
