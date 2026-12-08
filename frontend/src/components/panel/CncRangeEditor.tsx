import { type ReactNode, useRef } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { unitGutter } from "@/lib/unitGutter";

/**
 * The range editor of the CNC panels (`specs/hhhm-cnc-materials` `ux-notes.md` 3.1, 6, design system
 * "Range editor"): a label row with its unit and an optional (i), then a Min and a Max field of
 * 112 px side by side. Either field commits on Enter or leaving it; a value that crosses its partner
 * is refused with the range named and kept as typed, and the partner's commit then sends both
 * numbers as one pair, so 300 to 500 becomes 600 to 800 in either order of typing. One commit is one
 * step. Nothing is clamped.
 */
export function CncRangeEditor({
  id,
  label,
  unit,
  names,
  shown,
  info,
  commit,
  onReturnFocus,
  autoFocus = false,
}: {
  /** A key that is stable for the edited range (the material and the range). */
  id: string;
  /** "Cutting speed", "Feed per tooth", "Spindle". */
  label: string;
  /** "m/min", "mm", "rpm". */
  unit: string;
  /** The words of the accessible names: "Cutting speed min, m/min" is `${names} min, ${unit}`. */
  names: string;
  /** The stored numbers as text. */
  shown: { min: string; max: string };
  /** The (i) beside the label. */
  info?: ReactNode;
  /** Sends a value: `"min"`, `"max"` or `"pair"` with its text ("min:max" for a pair); the message, empty when it read. */
  commit: (part: "min" | "max" | "pair", text: string) => string;
  onReturnFocus: () => void;
  autoFocus?: boolean;
}) {
  // A refused end waits for its partner (permit over refuse).
  const pending = useRef<{ part: "min" | "max"; text: string } | null>(null);
  const messages: Record<string, string> = {};
  const field = (part: "min" | "max") => {
    const key = `${id}:${part}`;
    return (
      <EntryField
        key={key}
        label={`${names} ${part}, ${unit}`}
        prefix={part === "min" ? "Min" : "Max"}
        shown={shown[part]}
        mixed={false}
        width={112}
        align="right"
        gutter={unitGutter("")}
        onSubmit={(text) => {
          const other = pending.current && pending.current.part !== part ? pending.current : null;
          const message = other
            ? commit("pair", part === "max" ? `${other.text}:${text}` : `${text}:${other.text}`)
            : commit(part, text);
          if (message === "") {
            pending.current = null;
            return "committed";
          }
          if (!other && /at most max|at least min/.test(message)) pending.current = { part, text };
          messages[key] = message;
          return `invalid:${key}`;
        }}
        messages={messages}
        onReturnFocus={onReturnFocus}
        commitOnBlur
        autoFocus={autoFocus && part === "min"}
      />
    );
  };
  return (
    <div role="group" aria-label={label} className="flex flex-col gap-1">
      <div className="flex h-7 items-center justify-between">
        <span className="text-xs font-semibold text-[var(--toolbar-icon)]">
          {label}, {unit}
        </span>
        {info}
      </div>
      <div className="flex gap-1">
        {field("min")}
        {field("max")}
      </div>
    </div>
  );
}
