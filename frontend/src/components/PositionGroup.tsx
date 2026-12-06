import { useEffect, useId, useRef, useState } from "react";

import { NumberField } from "@/components/ui/number-field";
import { Tooltip } from "@/components/ui/tooltip";
import type { NodePositionApi } from "@/hooks/useNodePosition";
import { unitWord } from "@/lib/barLength";
import { POSITION_DIMMED_NOTE, positionCentreNote, positionDescription, positionFieldName, positionRefusalText } from "@/lib/nodeEditText";

/**
 * One of the X and Y fields (`0172` UX notes 18.1): the shared `NumberField`, not a `ValueField`,
 * 126 x 28 px, the label inside the left edge and the unit inside the right. It shows the
 * session's text until the maker types; Enter, Tab or a press elsewhere commits (before that press
 * acts), Escape restores and returns the focus to the canvas.
 */
function PositionField({
  axis,
  api,
  onReturnFocus,
  focusRef,
}: {
  axis: "x" | "y";
  api: NodePositionApi;
  onReturnFocus: () => void;
  focusRef?: React.RefObject<HTMLInputElement | null>;
}) {
  const { view } = api;
  const [draft, setDraft] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const messageId = useId();
  const own = useRef<HTMLInputElement>(null);
  const ref = focusRef ?? own;
  const shown = axis === "x" ? view.x : view.y;
  const text = draft ?? shown;
  const latest = useRef({ draft, api });
  useEffect(() => {
    latest.current = { draft, api };
  });
  const finish = () => {
    latest.current.draft = null;
    setDraft(null);
    setMessage(null);
  };
  // Returns whether the field may be left: nothing typed, or the session took it.
  const commit = (): boolean => {
    const { draft: typed, api: current } = latest.current;
    if (typed === null) return true;
    const result = current.commit(axis, typed);
    const refusal = positionRefusalText(result);
    if (refusal !== null) {
      setMessage(refusal);
      return false;
    }
    finish();
    return true;
  };
  // A press anywhere else commits before the press acts (capture phase, before the canvas's own).
  useEffect(() => {
    if (draft === null) return undefined;
    const onPress = (event: PointerEvent) => {
      if (event.target instanceof Node && ref.current?.contains(event.target)) return;
      if (!commit()) finish();
    };
    window.addEventListener("pointerdown", onPress, true);
    return () => window.removeEventListener("pointerdown", onPress, true);
    // `commit` reads the latest values from a ref.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draft === null]);
  // A change of the selection or of the session value drops text that was never committed.
  useEffect(() => {
    if (!view.enabled) finish();
  }, [view.enabled]);
  const name = positionFieldName(axis, unitWord(view.unit));
  const note = view.enabled ? positionCentreNote(view.count) : POSITION_DIMMED_NOTE;
  return (
    <div className="relative my-1">
      <Tooltip
        side="bottom"
        content={
          <div className="max-w-[260px]">
            <div className="font-semibold whitespace-nowrap">{axis.toUpperCase()}</div>
            {note ? <div style={{ color: "var(--panel-muted-fg)" }}>{note}</div> : null}
          </div>
        }
      >
        {/* 126 px, the placement chip's W and H: 72 px of text hold "−1234.567" beside the
            label and a two-letter unit (100 px clipped "101.837" under "mm"). */}
        <span className="block">
          <NumberField
            width={126}
            label={axis.toUpperCase()}
            unit={view.unit}
            invalid={message !== null}
            dimmed={!view.enabled}
            inputRef={ref}
            data-node-position={axis}
            aria-label={name}
            aria-description={positionDescription(view.count)}
            aria-disabled={!view.enabled || undefined}
            aria-describedby={message ? messageId : undefined}
            readOnly={!view.enabled}
            value={text}
            onFocus={(event) => event.currentTarget.select()}
            onChange={(event) => {
              if (!view.enabled) return;
              setDraft(event.target.value);
              setMessage(null);
            }}
            onBlur={() => {
              if (!commit()) finish();
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                event.stopPropagation();
                if (commit()) onReturnFocus();
              } else if (event.key === "Escape") {
                event.preventDefault();
                event.stopPropagation();
                finish();
                onReturnFocus();
              } else if (event.key === "Tab" && !commit()) {
                // A refused text keeps the focus.
                event.preventDefault();
              }
            }}
          />
        </span>
      </Tooltip>
      {message ? (
        <p id={messageId} className="absolute top-full left-0 z-30 mt-0.5 text-xs whitespace-nowrap text-[var(--field-invalid)]">
          {message}
        </p>
      ) : null}
    </div>
  );
}

/** The Position group of the Node bar (`0172` UX notes 17, group 3): X and Y, 4 px apart. */
export function PositionGroup({ api, onReturnFocus }: { api: NodePositionApi; onReturnFocus: () => void }) {
  const xRef = useRef<HTMLInputElement>(null);
  // Enter on the canvas puts the focus in X with its text selected. Only a request made while the
  // group is shown counts: the Node bar mounts again after every operation bar and tool change,
  // and an old request must not pull the focus off the canvas then.
  const seenSeq = useRef(api.focusSeq);
  useEffect(() => {
    if (api.focusSeq === seenSeq.current) return;
    seenSeq.current = api.focusSeq;
    xRef.current?.focus();
  }, [api.focusSeq]);
  return (
    <div role="group" aria-label="Position" className="flex items-center gap-1">
      <div className="mx-1 h-5 w-px bg-border" aria-hidden />
      <PositionField axis="x" api={api} onReturnFocus={onReturnFocus} focusRef={xRef} />
      <PositionField axis="y" api={api} onReturnFocus={onReturnFocus} />
    </div>
  );
}
