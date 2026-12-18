import { TriangleAlert, X } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { GLYPH } from "@/components/ui/looks";
import { CONFIRM_GUARD_MS } from "@/lib/jobList";
import type { SafetyNotice } from "@/lib/safetyNotices";
import { ignoredKey } from "@/lib/sendArm";

/** The 1 px rule of the inline form frame, `--toolbar-icon` at 25 %. */
const RULE = "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)";

/** The footer variant's hazard list: whole at 1080 px, scrolling inside below that so the toolbar
 * stays in view (ux-notes 13.2, SU19; Proposal for the numbers). */
const FOOTER_LIST = "max-h-[max(6rem,calc(100dvh-700px))] overflow-y-auto";

/**
 * The text of a safety checklist (`specs/bjx3-safety-notices` ux-notes 1.1): the heading with its
 * warning glyph, one line per hazard with its bold word, a divider and the two fixed lines. It
 * is the whole block in the Machines tab and the top of the block before a start; `children` come
 * under it (the tick and the buttons).
 */
export function SafetyBlock({
  notice,
  sentence,
  listClass = "",
  children,
  groupProps,
}: {
  notice: SafetyNotice;
  /** A sentence above the heading (Continue job's question); it names the group with it. */
  sentence?: string;
  /** Extra classes of the hazard list: the footer variant caps its height there. */
  listClass?: string;
  children?: React.ReactNode;
  groupProps?: React.HTMLAttributes<HTMLDivElement> & { ref?: React.Ref<HTMLDivElement> };
}) {
  const heading = useId();
  const question = useId();
  const [emergency, ...responsibility] = notice.closing;
  return (
    <div
      role="group"
      aria-labelledby={sentence === undefined ? heading : `${question} ${heading}`}
      tabIndex={-1}
      data-safety-block={notice.family}
      {...groupProps}
      className="flex flex-col rounded-[5px] border p-2 outline-none"
      style={{ borderColor: RULE, background: "var(--panel-bg)" }}
    >
      {sentence === undefined ? null : (
        <p id={question} className="mb-2 text-xs leading-4 text-[var(--toolbar-icon)]">
          {sentence}
        </p>
      )}
      <h3 id={heading} className="flex items-center gap-1 text-sm font-semibold text-[var(--toolbar-icon)]">
        <TriangleAlert {...GLYPH} aria-hidden />
        {notice.heading}
      </h3>
      <ul role="list" className={`mt-2 flex flex-col gap-1 text-xs leading-4 text-[var(--toolbar-icon)] ${listClass}`}>
        {notice.hazards.map((hazard) => (
          <li key={hazard.word}>
            <span className="font-semibold">{`${hazard.word}.`}</span>{` ${hazard.text}`}
          </li>
        ))}
      </ul>
      <div aria-hidden className="my-2 h-px w-full shrink-0" style={{ background: RULE }} />
      <p className="text-xs leading-4 text-[var(--toolbar-icon)]">{emergency}</p>
      {responsibility.map((line) => (
        <p key={line} className="mt-1 text-xs leading-4 text-[var(--panel-muted-fg)]">
          {line}
        </p>
      ))}
      {children}
    </div>
  );
}

/** Whether `node` is in the Continue bar (`[data-context-bar]`), whose Home, Earlier and Later act on
 * the same flow and must not cancel the checklist. */
function inBar(node: Node): boolean {
  const element = node instanceof Element ? node : node.parentElement;
  return element?.closest("[data-context-bar]") != null;
}

/**
 * The checklist before a start (`specs/bjx3-safety-notices` ux-notes 2): the block with the tick
 * "Don't show this again" and Cancel / "Confirm and start". It scrolls into view and focuses
 * Cancel; Confirm ignores presses for 400 ms and a held key; it closes on Cancel, Escape, a press
 * outside and focus leaving, and has no timeout. `pointer` tells how Confirm was pressed. The same
 * component serves every start (`adrs.md` S5): `action` is its label ("Confirm and start",
 * "Confirm and pulse"), `sentence` the question above it (Continue job), `footer` the variant
 * above the Machine controls toolbar, whose hazard list scrolls inside on a short window (SU19).
 */
export function SafetyChecklist({
  notice,
  action = "Confirm and start",
  actionName,
  sentence,
  footer = false,
  cause = null,
  onCancel,
  onConfirm,
}: {
  notice: SafetyNotice;
  action?: string;
  /** The accessible name when it adds to the label ("Confirm and start from line 1,234"). */
  actionName?: string;
  sentence?: string;
  footer?: boolean;
  /** Why Confirm is greyed (Continue job's Machine step or a cause that applies by now); `null` when it acts. */
  cause?: string | null;
  onCancel: (pointer: boolean) => void;
  onConfirm: (tick: boolean, pointer: boolean) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const opened = useRef(Number.POSITIVE_INFINITY);
  const [tick, setTick] = useState(false);
  const latestCancel = useRef(onCancel);
  useEffect(() => {
    latestCancel.current = onCancel;
  }, [onCancel]);
  // Once, when it opens: in view, the focus on Cancel, the guard's start, a press outside closes.
  useEffect(() => {
    opened.current = performance.now();
    box.current?.scrollIntoView({ block: "start" });
    cancel.current?.focus({ preventScroll: true });
    const outside = (event: PointerEvent) => {
      if (box.current !== null && !box.current.contains(event.target as Node) && !inBar(event.target as Node)) latestCancel.current(true);
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  }, []);
  return (
    <SafetyBlock
      notice={notice}
      sentence={sentence}
      listClass={footer ? FOOTER_LIST : ""}
      groupProps={{
        ref: box,
        onKeyDown: (event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            onCancel(false);
          }
        },
        onBlur: (event) => {
          const next = event.relatedTarget as Node | null;
          if (next !== null && !inBar(next) && !event.currentTarget.contains(next)) onCancel(true);
        },
      }}
    >
      <label className="mt-2 flex items-center gap-2 text-xs text-[var(--toolbar-icon)]">
        <Checkbox checked={tick} aria-label="Don't show this again" onClick={() => setTick(!tick)} />
        Don't show this again
      </label>
      <div className="mt-2 flex gap-2">
        <Button icon={X} ref={cancel} className="shrink-0" onClick={(event) => onCancel(event.detail > 0)}>
          Cancel
        </Button>
        <button
          type="button"
          aria-disabled={cause !== null || undefined}
          aria-description={cause ?? undefined}
          className="flex h-7 min-w-0 flex-1 items-center justify-center whitespace-nowrap rounded-[5px] border border-[var(--armed-accent)] bg-white px-3 text-xs text-[var(--armed-accent)] outline-none hover:bg-[var(--armed-accent)] hover:text-white focus-visible:bg-[var(--armed-accent)] focus-visible:text-white focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 active:bg-[var(--armed-accent)] active:text-white pointer-coarse:h-9"
          aria-label={actionName}
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) event.preventDefault();
          }}
          onClick={(event) => {
            if (cause === null && performance.now() - opened.current >= CONFIRM_GUARD_MS) onConfirm(tick, event.detail > 0);
          }}
        >
          {action}
        </button>
      </div>
    </SafetyBlock>
  );
}
