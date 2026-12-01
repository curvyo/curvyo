import { Plus, Save, X } from "lucide-react";
import { useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { PickGlyph } from "@/components/panel/PickGlyph";
import type { TestCutView } from "@/components/TestCutBar";
import { Button } from "@/components/ui/button";
import { PICK_COLOUR } from "@/lib/picks";

const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";
const CELL = "flex h-7 w-[40px] items-center justify-center rounded-[5px] border text-xs";
const PICKS = [
  { key: "best", kind: "best", label: "Best" },
  { key: "second", kind: "second_best", label: "Second best" },
] as const;

interface CutTestDetailProps {
  test: TestCutView;
  /** Marks cell `cell` with `mark`; a second press clears it. */
  onMark: (mark: "best" | "second", cell: number) => void;
  /** Save as material: `into` empty for a new one; the id, or `invalid:<message>`. */
  onSave: (name: string, into: string) => string;
}

/**
 * The selected test cut's detail at the head of the plotter Materials tab (`specs/0159` criterion
 * 62, `ux-notes.md` 21.4, the laser's test detail of `0112` 8.2): the test id and its axes line,
 * the pick control with Best and Second best only, the result table of one row of cells headed by
 * their pressure, the pick line and Save as material with its target picked from an inline list.
 */
export function CutTestDetail({ test, onMark, onSave }: CutTestDetailProps) {
  const [pick, setPick] = useState<"best" | "second">("best");
  const [saving, setSaving] = useState<{ name: string; into: string } | null>(null);
  const [error, setError] = useState("");
  const target = test.materials.find((m) => m.id === saving?.into);
  const save = () => {
    if (!saving) return;
    const result = onSave(saving.name, saving.into);
    if (result.startsWith("invalid:")) {
      setError(result.slice("invalid:".length));
      return;
    }
    setSaving(null);
    setError("");
  };
  return (
    <section aria-label={`Test ${test.testId}`} className="flex flex-col gap-2 border-b border-[var(--lane-line)] pb-2">
      <div className="flex flex-col">
        <span className="font-mono text-base font-semibold tracking-[0.08em] text-[var(--toolbar-icon)]">{test.testId}</span>
        <span className="truncate text-sm text-[var(--toolbar-icon)]">{test.name}</span>
      </div>
      <p className={`${MUTED} tabular-nums`}>
        {test.pressureFrom} to {test.pressureTo} %, {test.speed} mm/s, {test.passes} ×
      </p>
      <h3 className="text-xs font-semibold text-[var(--toolbar-icon)]">Picks</h3>
      <div role="radiogroup" aria-label="Pick kind" className="flex w-[228px] gap-1">
        {PICKS.map((one) => (
          <button
            key={one.key}
            type="button"
            role="radio"
            aria-checked={pick === one.key}
            onClick={() => setPick(one.key)}
            className={`flex h-7 w-[112px] items-center gap-1 rounded-[5px] border px-2 text-left text-xs focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
              pick === one.key
                ? "border-[var(--toolbar-icon-active-bg)] bg-[var(--toolbar-icon-active-bg)] font-semibold text-[var(--toolbar-icon-active-fg)]"
                : "border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
            }`}
          >
            <span style={{ color: pick === one.key ? undefined : PICK_COLOUR[one.kind] }} className="flex shrink-0">
              <PickGlyph kind={one.kind} />
            </span>
            <span className="min-w-0 truncate">{one.label}</span>
          </button>
        ))}
      </div>
      <table aria-label="Result" className="border-separate border-spacing-1 self-start">
        <thead>
          <tr>
            {test.pressures.map((p, i) => (
              <th key={i} scope="col" className={`${MUTED} font-normal tabular-nums`}>
                {p} %
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <tr>
            {test.pressures.map((p, i) => {
              const kind = test.best === i ? "best" : test.second === i ? "second_best" : null;
              const label = kind === "best" ? "Best" : kind === "second_best" ? "Second best" : "";
              return (
                <td key={i}>
                  <button
                    type="button"
                    aria-label={`${p} %${label ? `, ${label}` : ""}`}
                    aria-pressed={kind !== null}
                    onClick={() => onMark(pick, i)}
                    className={`${CELL} border-[var(--field-border)] text-[var(--toolbar-icon)] ${kind ? "bg-[var(--value-fill)]" : ""}`}
                  >
                    {kind ? (
                      <span style={{ color: PICK_COLOUR[kind] }} className="flex">
                        <PickGlyph kind={kind} size={12} />
                      </span>
                    ) : null}
                  </button>
                </td>
              );
            })}
          </tr>
        </tbody>
      </table>
      {test.bestLine ? (
        <p className="flex items-start gap-1 text-sm tabular-nums text-[var(--toolbar-icon)]">
          <span style={{ color: PICK_COLOUR.best }} className="mt-[3px] flex shrink-0">
            <PickGlyph kind="best" size={12} />
          </span>
          <span className="min-w-0">{test.bestLine}</span>
        </p>
      ) : null}
      {test.bestLine && saving ? (
        <div className="flex flex-col gap-2">
          <InlinePickList
            label={target ? `Replace ${target.name}` : "New material"}
            rows={[
              { id: "", name: "New material", detail: "" },
              ...test.materials.map((m) => ({ id: m.id, name: `Replace ${m.name}`, detail: "" })),
            ]}
            onPick={(id) => setSaving({ ...saving, into: id })}
            className="flex h-7 w-[228px] items-center justify-between gap-1 rounded-[5px] border border-[var(--field-border)] px-2 text-left text-sm text-[var(--toolbar-icon)]"
          />
          {saving.into === "" ? (
            <label className="flex flex-col gap-1 text-xs text-[var(--panel-muted-fg)]">
              Name
              <input
                autoFocus
                aria-label="Name"
                maxLength={60}
                value={saving.name}
                onChange={(e) => setSaving({ ...saving, name: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === "Enter") save();
                  if (e.key === "Escape") setSaving(null);
                }}
                className="h-7 w-[228px] rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm text-[var(--toolbar-icon)]"
              />
            </label>
          ) : null}
          {error ? <p className="text-xs text-[var(--destructive)]">{error}</p> : null}
          <div className="flex gap-2">
            <Button icon={X} onClick={() => setSaving(null)}>Cancel</Button>
            <Button variant="primary" icon={Save} onClick={save}>Save</Button>
          </div>
        </div>
      ) : test.bestLine ? (
        <Button icon={Plus} onClick={() => setSaving({ name: "", into: "" })} className="min-w-[228px]">
          Save as material
        </Button>
      ) : null}
    </section>
  );
}
