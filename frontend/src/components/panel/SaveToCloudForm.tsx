import { Check, Folder, X } from "lucide-react";
import { useEffect, useId, useRef } from "react";

import { FORM_BOX } from "@/components/panel/AddPageGroup";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import type { SaveToCloudApi } from "@/hooks/useSaveToCloud";
import type { PickRow } from "@/lib/cloudList";
import { scrollTopToShow } from "@/lib/scrollNearest";
import { cloud_list_save_name, cloud_list_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The inline form of Save to cloud... (`specs/yccg-cloud` `ux-notes.md` 18.6): the document's name
 * and the workspace to put it in. Enter saves, Escape cancels. */
export function SaveToCloudForm({
  api,
  cloud,
  project,
  rows,
}: {
  api: SaveToCloudApi;
  cloud: string;
  project: string;
  rows: PickRow[];
}) {
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const refusalId = useId();
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
    // The preselected workspace shows in its list, which holds five rows (c1 UX pass 2, N3).
    const box = list.current;
    const chosen = box?.querySelector<HTMLElement>('[aria-selected="true"]');
    if (box && chosen) {
      box.scrollTop = scrollTopToShow(box.scrollTop, box.clientHeight, chosen.offsetTop, chosen.offsetHeight);
    }
  }, []);
  const chosen = (id: string) => rows.find((row) => row.id === id)?.name ?? "";
  return (
    <div
      role="group"
      aria-label={cloud_list_save_name(project, cloud)}
      aria-busy={api.busy || undefined}
      className={`${FORM_BOX} mt-2`}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          api.cancel();
        }
      }}
    >
      <label className="flex flex-col gap-1 text-xs text-[var(--toolbar-icon)]">
        {cloud_list_text("document-name-field")}
        <input
          ref={field}
          value={api.name}
          readOnly={api.busy}
          aria-invalid={api.refusal !== "" || undefined}
          aria-describedby={api.refusal !== "" ? refusalId : undefined}
          className="rounded-[5px] border border-[var(--panel-border)] bg-transparent px-2 py-1 text-sm outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          onChange={(event) => api.setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              api.save(chosen, true);
            }
          }}
        />
      </label>
      {api.refusal !== "" ? (
        <p id={refusalId} role="alert" className="text-xs text-[var(--field-invalid)]">
          {api.refusal}
        </p>
      ) : null}
      <div className="text-xs text-[var(--toolbar-icon)]">
        <span id={`${refusalId}-pick`}>{cloud_list_text("workspace-pick")}</span>
        <ul ref={list} role="listbox" aria-labelledby={`${refusalId}-pick`} className="relative mt-1 max-h-40 overflow-y-auto">
          {rows.map((row) => (
            <li
              key={row.id}
              role="option"
              aria-selected={api.pick === row.id}
              aria-disabled={row.reason !== "" || undefined}
              aria-description={row.reason || undefined}
              title={row.reason || undefined}
              tabIndex={api.pick === row.id ? 0 : -1}
              className={`flex h-8 cursor-default items-center gap-2 rounded-[5px] px-2 pointer-coarse:h-9 ${
                api.pick === row.id ? "bg-[color-mix(in_srgb,var(--editor-accent)_14%,transparent)] font-semibold" : ""
              } ${row.reason !== "" ? "opacity-40" : ""}`}
              onClick={() => row.reason === "" && api.setPick(row.id)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && row.reason === "") {
                  event.preventDefault();
                  api.setPick(row.id);
                  api.save(chosen, true);
                }
              }}
            >
              <Folder className="size-4 shrink-0" aria-hidden />
              <span className="min-w-0 truncate">{row.name}</span>
            </li>
          ))}
        </ul>
      </div>
      <div className="flex justify-between gap-2">
        <Button icon={X} onClick={api.cancel}>Cancel</Button>
        <Button icon={Check} variant="primary" aria-disabled={api.busy || api.pick === null || undefined} onClick={(event) => api.save(chosen, event.detail === 0)}>
          {api.busy ? cloud_list_text("saving") : cloud_list_text("save")}
        </Button>
      </div>
      {api.alert !== "" ? <AlertLine>{api.alert}</AlertLine> : null}
    </div>
  );
}
