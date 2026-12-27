// The Machine pane's Tools tab (`specs/cac8` slice 4, `ux-notes.md` 11): the machine's tool table
// as rows an owner adds, edits and deletes (one write each, no History step) and anyone reads
// as the last table seen. The rules, the states and every word live in the session
// (`curvyoctl`-equal rules in `curvyo-connector-core`); this lays the view out.
import { CircleAlert, Info } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { useDeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import {
  addCommand,
  focusAfterDelete,
  isWriting,
  nextRowKeys,
  type RowKeys,
  type ToolsView,
} from "@/lib/machineToolTable";

import { AddBar } from "./ToolAddBar";
import { TIP } from "./ToolFields";
import { ToolRowView } from "./ToolRowView";

export function ToolsTab({
  id,
  view,
  workbenches,
  onReturnFocus,
}: {
  id: string;
  view: ToolsView;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const [unfolded, setUnfolded] = useState<number | null>(null);
  const [added, setAdded] = useState<number | null>(null);
  // The numbers the table had when "+ Tool" was picked: the row that appears is the new one.
  const [before, setBefore] = useState<number[] | null>(null);
  // The words of an edit the session did not make (a refusal before anything was sent).
  const [said, setSaid] = useState<string | null>(null);
  const arm = useDeleteArm();
  const region = useRef<HTMLDivElement>(null);
  const afterDelete = useRef<{ number: number; next: number | null } | null>(
    null,
  );
  // A stored Number commit: the unfolded row carries over to its new number when the push arrives.
  const renamed = useRef<{ from: number; to: number } | null>(null);
  // Each row keeps its component while a push moves it (`ux-notes.md` 11.8).
  const keys = useRef<RowKeys>({ keys: new Map(), toolIds: new Map(), counter: 0 });
  // The control in the tab that last had the focus: when it is gone from the page after a render
  // (a row deleted elsewhere, the connection lost, a member, "+ Tool" greyed) the focus goes to
  // the region (`ux-notes.md` 11.9). A focus that moved out of the tab forgets it.
  const lastFocus = useRef<Element | null>(null);
  const numbers = view.rows.map((r) => r.number);
  const writing = view.write?.state === "writing";
  const rowsKey = numbers.join(",");
  const rowKeys = nextRowKeys(keys.current, view.rows, renamed.current);
  useEffect(() => {
    keys.current = rowKeys;
  });

  // The failure the tab told does not come back with the tab (`ux-notes.md` 11.8).
  const forget = useRef(workbenches.machines.toolsForget);
  forget.current = workbenches.machines.toolsForget;
  useEffect(() => () => forget.current(id), [id]);

  // The row an add made appears unfolded, its Number field selected.
  useEffect(() => {
    if (before === null) return;
    const fresh = numbers.find((n) => !before.includes(n));
    if (fresh !== undefined) {
      setUnfolded(fresh);
      setAdded(fresh);
      setBefore(null);
    } else if (!writing && view.write?.op !== "add") setBefore(null);
    // `numbers` is `rowsKey`.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [rowsKey, writing, before]);

  // After a delete the focus goes to the next row's button, else the previous, else "+ Tool".
  useEffect(() => {
    const done = afterDelete.current;
    if (done === null || numbers.includes(done.number)) return;
    afterDelete.current = null;
    const root = region.current;
    const to =
      done.next === null
        ? null
        : root?.querySelector<HTMLElement>(`[data-tool-row="${done.next}"]`);
    (
      to ??
      root?.querySelector<HTMLElement>('button[aria-label="Add tool"]') ??
      root
    )?.focus();
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [rowsKey]);

  // An unfolded row that left the table folds (deleted elsewhere).
  useEffect(() => {
    if (unfolded !== null && !numbers.includes(unfolded)) {
      const rename = renamed.current;
      if (
        rename !== null &&
        rename.from === unfolded &&
        numbers.includes(rename.to)
      ) {
        // The row was renumbered by the maker: it stays unfolded and keeps the focus.
        renamed.current = null;
        setUnfolded(rename.to);
        setAdded((a) => (a === rename.from ? rename.to : a));
        return;
      }
      setUnfolded(null);
    }
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [rowsKey]);

  // After every render: the control that had the focus left the page, so the region takes it.
  useEffect(() => {
    const last = lastFocus.current;
    const root = region.current;
    if (last === null || root === null || last.isConnected) return;
    lastFocus.current = null;
    if (!root.contains(document.activeElement)) root.focus();
  });

  const failure = said ?? view.failure;
  const send = (command: object) => {
    const words = workbenches.machines.toolsEdit(id, command);
    setSaid(words === "" ? null : words);
    return words;
  };
  return (
    <div
      ref={region}
      role="region"
      aria-label="Tool table"
      tabIndex={-1}
      className="flex min-h-0 flex-1 flex-col overflow-y-auto outline-none"
      onFocus={(event) => {
        lastFocus.current = event.target;
      }}
      onBlur={(event) => {
        // A control that is removed may blur after it left the page: that one is kept.
        const to = event.relatedTarget;
        const stays = to instanceof Node && event.currentTarget.contains(to);
        if (event.target.isConnected && !stays) lastFocus.current = null;
      }}
    >
      <AddBar
        view={view}
        adding={isWriting(view, "add")}
        onPick={(pick) => {
          setBefore(numbers);
          if (send(addCommand(pick)) !== "") setBefore(null);
        }}
      >
        <span className="ml-auto min-w-0 truncate text-[11px] text-[var(--panel-muted-fg)]">
          {view.countLine}
        </span>
      </AddBar>
      {view.line === null ? null : (
        <p className={`${TIP} flex items-start gap-1 px-3 pt-2`}>
          {view.state === "newer" ? (
            <Info size={12} className="mt-0.5 shrink-0" aria-hidden />
          ) : null}
          {view.line}
        </p>
      )}
      {failure === null ? null : (
        <p
          role="alert"
          className="flex items-start gap-1 px-3 pt-2 text-xs text-[var(--destructive)]"
        >
          <CircleAlert size={14} className="mt-px shrink-0" aria-hidden />
          {failure}
        </p>
      )}
      {view.rows.length === 0 ? null : (
        <ul aria-label="Tool table" className="flex flex-col px-2 py-1">
          {view.rows.map((row) => (
            <ToolRowView
              key={rowKeys.keys.get(row.number)}
              view={view}
              row={row}
              id={id}
              workbenches={workbenches}
              unfolded={unfolded === row.number}
              added={added === row.number}
              arm={arm}
              busyPocket={view.pocketBusy}
              onFold={() => {
                setAdded(null);
                setUnfolded(unfolded === row.number ? null : row.number);
              }}
              onSent={() => setSaid(null)}
              onRename={(to) => {
                renamed.current = { from: row.number, to };
              }}
              onDelete={() => {
                afterDelete.current = {
                  number: row.number,
                  next: focusAfterDelete(view.rows, row.number),
                };
                if (send({ op: "delete", number: row.number }) !== "")
                  afterDelete.current = null;
              }}
              onPocket={(pocket) => {
                const words = workbenches.machines.toolsPocket(
                  id,
                  row.number,
                  pocket,
                );
                setSaid(words === "" ? null : words);
              }}
              onReturnFocus={onReturnFocus}
            />
          ))}
        </ul>
      )}
      <div role="status" aria-live="polite" className="sr-only">
        {arm.status}
      </div>
    </div>
  );
}
