import { Check, FolderPlus, KeySquare, X } from "lucide-react";
import { useEffect, useId, useRef } from "react";

import { FORM_BOX } from "@/components/panel/AddPageGroup";
import { Button } from "@/components/ui/button";
import { GLYPH } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import type { NewWorkspaceApi } from "@/hooks/useNewWorkspace";
import { keysDescription } from "@/lib/keysStep";
import { cloud_list_text, recovery_code_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The inline form of New workspace and its keys step (`specs/yccg-cloud` `ux-notes.md` 18.4 and
 * 18.5), in the Inline form box under the cloud's heading. Every word is `cloud_list_text`'s. */
/** How long the keys step follows the panel's growth (ms). */
const FOLLOW_MS = 3000;

/** Scrolls `element` into its scrolling panel's view now and whenever the panel's content grows
 * within [`FOLLOW_MS`] while the focus is inside it; the stop. */
function keepInView(element: HTMLElement | null): (() => void) | undefined {
  if (!element) {
    return undefined;
  }
  let panel: HTMLElement | null = element.parentElement;
  while (panel && !/(auto|scroll)/.test(getComputedStyle(panel).overflowY)) {
    panel = panel.parentElement;
  }
  const show = () => {
    if (!element.contains(document.activeElement)) {
      return;
    }
    element.scrollIntoView({ block: "nearest" });
  };
  // Whatever scrolled the panel (this, the focus, a row that keeps its place) closed the tooltip.
  let reopening = 0;
  const onScroll = () => {
    window.clearTimeout(reopening);
    reopening = window.setTimeout(() => reopenTooltip(element), REOPEN_MS);
  };
  panel?.addEventListener("scroll", onScroll);
  requestAnimationFrame(show);
  const content = panel?.firstElementChild;
  const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => requestAnimationFrame(show));
  if (content) {
    observer?.observe(content);
  }
  const stop = () => {
    observer?.disconnect();
    panel?.removeEventListener("scroll", onScroll);
  };
  const timer = window.setTimeout(stop, FOLLOW_MS);
  return () => {
    window.clearTimeout(timer);
    window.clearTimeout(reopening);
    stop();
  };
}

/** How long after a scroll the focused button's tooltip opens again (ms): after Radix closed it. */
const REOPEN_MS = 50;

/** A scroll of the panel around a tooltip's trigger closes its tooltip (Radix): the button of the
 * step that has the keyboard focus shows its tooltip again (18.5; c1 UX pass 9, N43). */
function reopenTooltip(element: HTMLElement): void {
  const focused = document.activeElement;
  if (focused instanceof HTMLElement && element.contains(focused) && focused.matches(":focus-visible")) {
    focused.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
  }
}

export function NewWorkspaceForm({ api }: { api: NewWorkspaceApi }) {
  const field = useRef<HTMLInputElement>(null);
  const make = useRef<HTMLButtonElement>(null);
  const notNow = useRef<HTMLButtonElement>(null);
  const createButton = useRef<HTMLButtonElement>(null);
  const refusalId = useId();
  const box = useRef<HTMLDivElement>(null);
  const keys = api.phase === "keys";
  const cancelling = api.phase === "cancelling";
  useEffect(() => {
    if (keys) {
      // A greyed Make a recovery code keeps its Tab stop, but the focus goes to Not now (18.5).
      (api.keysGrey !== "" ? notNow : make).current?.focus();
      // The step shows in the panel's visible area with Not now, also when the workspace opened
      // above it grows the panel after the step showed (its tree arrives later; c1 UX pass 2 and
      // 3, N5): every growth of the panel's content in the first seconds scrolls it into view
      // again while the focus is in the step.
      return keepInView(box.current);
    } else if (api.phase === "form") {
      field.current?.focus();
      field.current?.select();
    } else if (api.phase === "not-made") {
      // Not made: the focus goes to Create, which is the retry (18.8).
      createButton.current?.focus();
    }
    return undefined;
    // The greyed state is read when the step appears, not followed afterwards.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [keys, api.phase]);
  const reason = cloud_list_text("keys-reason");
  const making = api.phase === "making" || cancelling;
  return (
    <div
      ref={box}
      role="group"
      aria-label={keys ? api.name : cloud_list_text("new-workspace")}
      aria-busy={making || undefined}
      data-new-workspace-form={keys ? "keys" : ""}
      className={`${FORM_BOX} mt-2`}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          if (keys) api.notNow();
          else api.cancel("heading");
        }
      }}
    >
      {keys ? (
        <>
          {/* Frage dfq7 B: exactly two buttons and no line; the reason is Make's tooltip and its
              accessible description (18.5). */}
          <div className="flex flex-col gap-2">
            <Tooltip
              side="left"
              content={
                api.keysGrey === "" ? (
                  reason
                ) : (
                  <>
                    <div>{reason}</div>
                    <div className="text-[var(--panel-muted-fg)]">{api.keysGrey}</div>
                  </>
                )
              }
            >
              <Button
                ref={make}
                icon={KeySquare}
                variant="primary"
                aria-disabled={api.keysGrey !== "" ? true : undefined}
                aria-description={keysDescription(reason, api.keysGrey)}
                onClick={api.makeCode}
              >
                {recovery_code_text("make")}
              </Button>
            </Tooltip>
            <Button ref={notNow} icon={X} onClick={api.notNow}>{cloud_list_text("not-now")}</Button>
          </div>
        </>
      ) : (
        <>
          <label className="flex items-center gap-2 text-xs text-[var(--toolbar-icon)]">
            <FolderPlus {...GLYPH} aria-hidden />
            <input
              ref={field}
              value={api.name}
              readOnly={making}
              aria-label={cloud_list_text("new-name-field")}
              aria-invalid={api.refusal !== "" || undefined}
              aria-describedby={api.refusal !== "" ? refusalId : undefined}
              className="min-w-0 flex-1 rounded-[5px] border border-[var(--panel-border)] bg-transparent px-2 py-1 text-sm outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              onChange={(event) => api.setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  api.create(true);
                }
              }}
            />
          </label>
          {api.refusal !== "" ? (
            <p id={refusalId} role="alert" className="text-xs text-[var(--field-invalid)]">
              {api.refusal}
            </p>
          ) : null}
          {/* Cancel after "not made" deletes the room it made: it never says a workspace is being
              made (c1 UX pass 3, N4b). */}
          {making ? (
            <span className="sr-only" role="status">
              {cloud_list_text(cancelling ? "deleting" : "making")}
            </span>
          ) : null}
          <div className="flex justify-between gap-2">
            <Button
              icon={X}
              busy={cancelling}
              aria-disabled={cancelling || undefined}
              onClick={(event) => api.cancel(event.detail === 0 ? "heading" : "canvas")}
            >
              Cancel
            </Button>
            <Button
              ref={createButton}
              icon={Check}
              variant="primary"
              busy={api.phase === "making"}
              data-new-create=""
              aria-disabled={making || undefined}
              onClick={(event) => api.create(event.detail === 0)}
            >
              {cloud_list_text("create")}
            </Button>
          </div>
          {api.alert !== "" ? <AlertLine>{api.alert}</AlertLine> : null}
        </>
      )}
    </div>
  );
}
