// The Machine pane (`specs/3q0n-machine-setup-and-jog` UX notes 0.2 to 0.7): the canvas area's side
// pane for one machine profile, with the font preview's header frame. An owner has Set up, Jog,
// Settings and (a CNC machine at a connector) Tools, a member Settings and Tools; with one tab no
// strip is drawn and the tab's name stands in its place.
import { Maximize2, Minimize2, X } from "lucide-react";
import { useEffect, useState, useSyncExternalStore } from "react";

import { JogTab } from "@/components/machinePane/JogTab";
import { SettingsTab } from "@/components/machinePane/SettingsTab";
import { SetupTab } from "@/components/machinePane/SetupTab";
import { ToolsTab } from "@/components/machinePane/ToolsTab";
import { ErrorBoundary, PaneFailure } from "@/components/ui/ErrorBoundary";
import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import type { FramePage } from "@/hooks/useFramePage";
import type { MachinePaneApi } from "@/hooks/useMachinePane";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { useMachineSettingsIo } from "@/hooks/useMachineSettingsIo";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { PaneLayout } from "@/lib/fontPreviewLayout";
import { decodeJogView } from "@/lib/machineJogView";
import { linkJson } from "@/lib/machineSettingsView";
import { decodeSetupView, openingTab } from "@/lib/machineSetupView";
import { shownTab, stripTabs } from "@/lib/machineToolTable";
import {
  MACHINE_PANE_ID,
  type MachineTab,
  machineToggleId,
  machinePaneState,
  rememberTab,
  rememberedTab,
  reportShownTab,
  subscribeMachinePane,
} from "@/lib/machinePaneStore";
import type { MachineRow } from "@/lib/machinesView";
import { connectorMachine } from "@/lib/connectorMachine";
import { machineNamed } from "@/lib/connectorViews";
import { isTauri } from "@/platform/host";

const TAB_NAMES: Record<MachineTab, string> = { setup: "Set up", jog: "Jog", settings: "Settings", tools: "Tools" };

/** The row of profile `id` in the Machines tab's view. */
function rowOf(workbenches: WorkbenchesApi, id: string): MachineRow | undefined {
  return workbenches.machines.view?.sections.flatMap((s) => s.rows).find((r) => r.id === id);
}

export function MachinePane({
  api,
  workbenches,
  layout,
  frame,
  pageProfileId,
  onSwitchView,
  onReturnFocus,
}: {
  api: MachinePaneApi;
  workbenches: WorkbenchesApi;
  layout: PaneLayout;
  /** The active page's frame API and its laser machine profile (`null` on another page): the Jog
   * tab's Set origin here, Focus point and head ring work on it. */
  frame: FramePage;
  pageProfileId: string | null;
  onSwitchView: () => void;
  /** The canvas takes the focus (the toggle is not shown). */
  onReturnFocus: () => void;
}) {
  const id = api.profileId ?? "";
  const row = rowOf(workbenches, id);
  const address = row?.connection?.connector_address.trim() ?? "";
  const entry = useLinkEntry(id, address, isTauri && address !== "", false);
  // The Set up and Jog tabs are the owner's; their views say so (a member's is "not available").
  const link = linkJson(entry, isTauri);
  const setup = decodeSetupView(workbenches.machines.setupView(id, link));
  const jog = decodeJogView(workbenches.machines.jogView(id, link));
  // The opening tab is decided once per profile: answering makes `has_answers` true, which must
  // not move the pane to Settings in the middle of the assistant.
  const [open, setOpen] = useState<{ id: string; tab: MachineTab }>(() => ({
    id,
    tab: openingTab(rememberedTab(), setup !== null, setup?.has_answers ?? false),
  }));
  if (open.id !== id) setOpen({ id, tab: openingTab(rememberedTab(), setup !== null, setup?.has_answers ?? false) });
  // An opener that asked for a tab (the Operations toolbar's Jog) moves an open pane there too.
  const asked = useSyncExternalStore(subscribeMachinePane, machinePaneState, machinePaneState);
  const [seen, setSeen] = useState(asked.asked);
  if (seen !== asked.asked) {
    setSeen(asked.asked);
    if (asked.tab !== null) setOpen({ id, tab: asked.tab });
  }
  // The Tools tab is the CNC machine's with a connector address, in the desktop app only (`specs/cac8` slice 4, C41).
  const tools = isTauri ? workbenches.machines.toolsView(id) : null;
  const tabs = stripTabs(setup !== null, jog !== null, tools !== null);
  const shown: MachineTab = shownTab(open.tab, tabs);
  useEffect(() => {
    reportShownTab(shown);
    return () => reportShownTab(null);
  }, [shown]);
  const [focus, setFocus] = useState<{ key: string | null; byKey: boolean }>({ key: null, byKey: false });
  const choose = (next: MachineTab) => {
    setOpen({ id, tab: next });
    rememberTab(next);
  };
  const io = useMachineSettingsIo(id, row?.name ?? "", address, workbenches);
  // A deleted profile closes the pane (UX 0.2).
  const gone = row === undefined;
  const { close: closePane } = api;
  useEffect(() => {
    if (gone && workbenches.machines.view !== null) closePane();
  }, [gone, closePane, workbenches.machines.view]);
  const FullGlyph = layout.full ? Minimize2 : Maximize2;
  const close = () => {
    const inside = document.getElementById(MACHINE_PANE_ID)?.contains(document.activeElement) ?? false;
    api.close();
    if (!inside) return;
    const toggle = document.getElementById(machineToggleId(id));
    if (toggle) toggle.focus();
    else onReturnFocus();
  };
  if (row === undefined) return null;
  const firmware = entry.controller?.firmware ? `${entry.controller.name} ${entry.controller.firmware}` : "GRBL";
  const narrow = layout.width < 440;
  // The connector's name of the machine, only where it says something else (`specs/0177`).
  const machine = machineNamed(entry.machines, connectorMachine(id));
  const header = [row.name, ...(machine === null || machine === row.name ? [] : [machine]), firmware].join(" · ");
  return (
    <section
      id={MACHINE_PANE_ID}
      role="region"
      aria-label="Machine settings"
      className="flex min-h-0 flex-1 flex-col"
      onKeyDown={(event) => {
        // Escape in a field reverts the field's edit (its own rule); anywhere else it closes.
        if (event.key === "Escape" && !event.defaultPrevented && !(event.target instanceof HTMLInputElement)) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <header className="flex h-11 shrink-0 items-center gap-1 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2">
        {tabs.length === 1 ? (
          <h2 className="shrink-0 text-sm font-semibold text-[var(--toolbar-icon)]">Settings</h2>
        ) : (
          <ToggleGroup
            label="Machine view"
            options={tabs.map((tab) => ({ value: tab, label: TAB_NAMES[tab], tooltip: "", icon: null, text: TAB_NAMES[tab] }))}
            value={shown}
            onChange={(next: MachineTab) => choose(next)}
            itemWidth={64}
            onReturnFocus={onReturnFocus}
          />
        )}
        <span className="ml-3 min-w-0 flex-1 truncate text-xs text-[var(--panel-muted-fg)]">{header}</span>
        {layout.canSplit ? (
          <Tooltip side="bottom" content={layout.full ? "Split view" : "Full view"}>
            <button
              type="button"
              aria-label={layout.full ? "Split view" : "Full view"}
              className={iconButtonClass()}
              onClick={onSwitchView}
            >
              <FullGlyph {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
        <Tooltip side="bottom" content="Close machine settings">
          <button type="button" aria-label="Close machine settings" className={iconButtonClass()} onClick={close}>
            <X {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </header>
      <div className={`flex min-h-0 flex-1 flex-col ${layout.full ? "max-w-[640px]" : ""}`}>
        {/* A render error leaves the frame and the app usable; another machine or tab starts fresh. */}
        <ErrorBoundary
          key={`${row.id}-${shown}`}
          where="Machine pane"
          fallback={(error, reset) => <PaneFailure error={error} onRetry={reset} />}
        >
        {shown === "setup" && setup !== null ? (
          <SetupTab
            key={row.id}
            profileId={row.id}
            address={address}
            workbenches={workbenches}
            view={setup}
            io={io}
            narrow={narrow}
            onShowInSettings={(key, byKey) => {
              setFocus({ key, byKey });
              choose("settings");
            }}
            onReturnFocus={onReturnFocus}
          />
        ) : shown === "jog" && jog !== null ? (
          <JogTab
            key={row.id}
            profileId={row.id}
            address={address}
            view={jog}
            workbenches={workbenches}
            frame={frame}
            pageProfileId={pageProfileId}
            narrow={narrow}
            onReturnFocus={onReturnFocus}
          />
        ) : shown === "tools" && tools !== null ? (
          <ToolsTab key={row.id} id={row.id} view={tools} workbenches={workbenches} onReturnFocus={onReturnFocus} />
        ) : (
          <SettingsTab
            key={row.id}
            row={row}
            workbenches={workbenches}
            narrow={narrow}
            byKey={api.byKey && focus.key === null}
            focusKey={focus.key}
            focusByKey={focus.byKey}
            onReturnFocus={onReturnFocus}
          />
        )}
        </ErrorBoundary>
      </div>
    </section>
  );
}
