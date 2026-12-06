import { useId, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { DIVIDE_RANGE, divideRefusalText } from "@/lib/nodeEditText";

/**
 * The Divide into field of the Node bar (`0172` UX notes 19.1): a whole number from 2 to 20, Up
 * and Down step it, Enter or leaving the field commits, a rejected text keeps the field open
 * with its message and the old value in force.
 */
export function DivideGroup({ divide }: { divide: { parts: number; commit: (text: string) => string } }) {
  const [draft, setDraft] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const messageId = useId();
  const ref = useRef<HTMLInputElement>(null);
  const text = draft ?? String(divide.parts);
  const commit = (value: string): boolean => {
    const refusal = divideRefusalText(divide.commit(value));
    if (refusal !== null) {
      setMessage(refusal);
      return false;
    }
    setDraft(null);
    setMessage(null);
    return true;
  };
  const step = (by: number) => {
    const next = Math.min(DIVIDE_RANGE.max, Math.max(DIVIDE_RANGE.min, divide.parts + by));
    commit(String(next));
  };
  return (
    <div className="relative my-1">
      <Tooltip
        side="bottom"
        content={
          <div className="max-w-[260px]">
            <div className="font-semibold whitespace-nowrap">Divide into</div>
            <div style={{ color: "var(--panel-muted-fg)" }}>Parts per segment, 2 to 20.</div>
          </div>
        }
      >
        <input
          ref={ref}
          type="text"
          inputMode="numeric"
          autoComplete="off"
          spellCheck={false}
          aria-label="Divide into"
          aria-invalid={message !== null || undefined}
          aria-describedby={message ? messageId : undefined}
          value={text}
          onFocus={(event) => event.currentTarget.select()}
          onChange={(event) => {
            setDraft(event.target.value);
            setMessage(null);
          }}
          onBlur={() => {
            if (draft !== null && !commit(draft)) {
              setDraft(null);
              setMessage(null);
            }
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              event.stopPropagation();
              if (draft !== null) commit(draft);
            } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
              event.preventDefault();
              event.stopPropagation();
              step(event.key === "ArrowUp" ? 1 : -1);
            } else if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              setDraft(null);
              setMessage(null);
            }
          }}
          className={`h-7 w-12 rounded-[5px] bg-white px-2 text-right text-sm tabular-nums ring-1 outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
            message ? "ring-2 ring-[var(--field-invalid)]" : "ring-[var(--field-border)]"
          }`}
        />
      </Tooltip>
      {message ? (
        <p id={messageId} className="absolute top-full left-0 z-30 mt-0.5 text-xs whitespace-nowrap text-[var(--field-invalid)]">
          {message}
        </p>
      ) : null}
    </div>
  );
}
