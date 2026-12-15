// The correction step (`specs/3q0n-machine-setup-and-jog` UX 14): the one block that ends every
// measured correction, here slice 11's steps per mm. It draws the session's result and sends the
// press back; it never computes or words a proposal. The press writes nothing by itself: the
// session answers it with the one write of that key, and nothing is announced when it went.
import { Check, House, Lock, LocateFixed, TriangleAlert, Upload } from "lucide-react";
import { useEffect, useRef } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { type AgainUnit, CONFIRM_GUARD_MS, type CorrectionResult, MILLIMETRES, type PressWord, resultLine } from "@/lib/correctionView";

const ICONS = { Write: Upload, Use: Check, Apply: LocateFixed } as const;

const MUTED = "text-xs text-[var(--panel-muted-fg)]";

export function CorrectionStep({
  result,
  again,
  onAgain,
  onPress,
  onReturnFocus,
  pressLabel = "Write",
  unit = MILLIMETRES,
  onHome,
}: {
  result: CorrectionResult;
  /** The second measurement's field when the core asks for one. */
  again: { text: string } | null;
  onAgain: (text: string) => void;
  onPress: () => void;
  onReturnFocus: () => void;
  /** The press's word: Write for a controller setting, Use for a value of the profile (UX 16.7). */
  pressLabel?: PressWord;
  /** The unit of the second measurement (UX 14.5). */
  unit?: AgainUnit;
  /** Home, offered with a lost position (UX 14.7); absent where the step has no Home. */
  onHome?: () => void;
}) {
  const row = result.row;
  // A press just after the row appeared is ignored (UX 14.3).
  const shownAt = useRef(0);
  const rowKey = row === null ? "" : `${row.key}:${row.new}`;
  useEffect(() => {
    shownAt.current = performance.now();
  }, [rowKey]);
  const line = resultLine(result);
  const press = row?.press;
  return (
    <div className="mt-2">
      {result.measured_line !== null ? <p className={MUTED}>{result.measured_line}</p> : null}
      {again !== null ? (
        <div className="mt-1 flex items-center gap-2">
          <EntryField
            key={`again-${again.text}`}
            label={`Measured again, ${unit.word}`}
            shown={again.text}
            mixed={false}
            suffix={unit.suffix}
            width={152}
            messages={{ e: "A positive number" }}
            onReturnFocus={onReturnFocus}
            commitOnBlur
            inputMode="decimal"
            onSubmit={(text) => {
              onAgain(text);
              return /^[0-9][0-9,]*\.?[0-9]*$/.test(text.trim()) && Number(text.replace(/,/g, "")) > 0 ? "committed" : "invalid:e";
            }}
          />
        </div>
      ) : null}
      {line !== null && result.kind === "lost" ? (
        <div className="mt-1 flex flex-col items-start gap-1">
          <p className="flex items-center gap-1 text-xs text-[var(--destructive)]">
            <TriangleAlert size={12} aria-hidden />
            <span>{line}</span>
          </p>
          {onHome !== undefined ? (
            <Button size="bar" variant="secondary" icon={House} aria-label="Home the machine" onClick={onHome}>
              Home
            </Button>
          ) : null}
        </div>
      ) : line !== null ? (
        <p className="mt-1 text-sm text-[var(--toolbar-icon)]">{line}</p>
      ) : null}
      {row !== null && press !== undefined ? (
        <ul aria-label="Proposed correction" className="mt-1">
          <li aria-hidden className="flex h-5 items-center gap-1 text-[11px] text-[var(--panel-muted-fg)]">
            <span className="ml-auto w-16 text-right">Was</span>
            <span className="w-32 text-right">New</span>
            <span className="w-16 text-right">Change</span>
            <span className="w-20" />
          </li>
          <li role="group" aria-label={row.aria} className="flex min-h-11 flex-wrap items-center gap-x-2 gap-y-0" data-setting={row.key}>
            <span className="flex w-3 shrink-0 justify-center">
              <span aria-hidden className="size-1.5 rounded-full bg-[var(--editor-accent)]" />
            </span>
            <span className="min-w-0 truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
            <span className="shrink-0 text-[11px] text-[var(--panel-muted-fg)]">{row.key}</span>
            <span className="ml-auto w-16 shrink-0 text-right text-xs tabular-nums text-[var(--panel-muted-fg)]">{row.was}</span>
            <span className="w-32 shrink-0 text-right text-sm font-semibold tabular-nums text-[var(--toolbar-icon)]">{row.new}</span>
            <span className="w-16 shrink-0 text-right text-xs tabular-nums text-[var(--toolbar-icon)]">{row.change}</span>
            {row.locked !== null ? (
              <Tooltip side="left" content={row.locked}>
                <span role="img" aria-label={row.locked} className="flex w-20 items-center justify-center text-[var(--panel-muted-fg)]">
                  <Lock size={14} aria-hidden />
                </span>
              </Tooltip>
            ) : (
              <Button
                size="bar"
                variant="primary"
                icon={ICONS[pressLabel]}
                busy={press.busy}
                aria-label={row.press_name}
                aria-disabled={press.enabled ? undefined : true}
                aria-description={press.cause ?? undefined}
                onClick={() => {
                  if (!press.enabled || press.busy || performance.now() - shownAt.current < CONFIRM_GUARD_MS) return;
                  onPress();
                }}
              >
                {pressLabel}
              </Button>
            )}
            <span className={`basis-full pl-5 ${MUTED}`}>{row.locked !== null ? `${row.source} · locked, not changed` : row.source}</span>
          </li>
          {row.far !== null ? (
            <li className={`flex items-center gap-1 pl-5 ${MUTED}`}>
              <TriangleAlert size={12} aria-hidden />
              <span>{row.far}</span>
            </li>
          ) : null}
        </ul>
      ) : null}
      <div className="sr-only" role="status">
        {result.announce}
      </div>
    </div>
  );
}
