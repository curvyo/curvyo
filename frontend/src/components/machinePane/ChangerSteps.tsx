// The bodies of the Set up steps Tool changer and Magazine (`specs/3q0n-machine-setup-and-jog`
// slice 9, S9-C22, UX notes 13.9). The sensor step is the slice 7 one. Positions and heights are
// typed or taken from the head and never guessed; every refusal is the session's words (S9-C1).
import { LocateFixed, Plus } from "lucide-react";

import { type BodyProps, Num, SetHere, Strip, WORD, round } from "@/components/machinePane/ChangeFields";
import { Trash } from "@/components/machinePane/PointRow";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import { type ChangeDraft, type PocketDraft } from "@/lib/toolChangeSetup";

const PATHS = [
  { value: "written", label: "Curvyo writes the moves", tooltip: "", icon: null, text: "Curvyo writes the moves", width: 188 },
  { value: "controller_macro", label: "The controller's macro", tooltip: "Needs grblHAL", icon: null, text: "The controller's macro", width: 188 },
] as const;

/** Step "Tool changer": who runs the change, the safe Z, the drawbar and its dwell. */
export function ChangerBody({ setup, here, onReturnFocus }: BodyProps) {
  const d = setup.draft;
  const written = d.path !== "controller_macro";
  const macroOk = setup.facts?.controller_macro ?? false;
  return (
    <>
      <p className="mt-2 mb-1 text-xs text-[var(--panel-muted-fg)]">Who runs the change?</p>
      <ToggleGroup
        label="Who runs the change?"
        options={PATHS}
        value={d.path ?? "written"}
        // The macro is grblHAL's: on another dialect it stays unpicked.
        onChange={(v) => {
          if (v === "written" || macroOk) setup.change({ path: v });
        }}
        itemWidth={188}
        onReturnFocus={onReturnFocus}
      />
      <div className="mt-2 flex flex-wrap items-center gap-1">
        <Num setup={setup} field="safe_z" label="Safe Z" unit="mm" shown={d.safe_z} width={152} next={(n) => ({ ...d, safe_z: n })} onReturnFocus={onReturnFocus} />
        <span className={WORD}>machine</span>
        <SetHere name="Set the safe Z from here" here={here} onTake={(p) => setup.change({ safe_z: round(p[2]) })} />
      </div>
      {written ? (
        <>
          <p className="mt-2 mb-1 text-xs text-[var(--panel-muted-fg)]">Drawbar opens with</p>
          <Strip
            label="Drawbar opens with"
            options={[["M7", "M7"], ["M8", "M8"]]}
            value={d.drawbar ?? "M8"}
            onPick={(v) => setup.change({ drawbar: v as "M7" | "M8" })}
            onReturnFocus={onReturnFocus}
          />
          <div className="mt-1">
            <Num setup={setup} field="dwell" label="Dwell" unit="s" shown={d.dwell} width={112} next={(n) => ({ ...d, dwell: n })} onReturnFocus={onReturnFocus} />
          </div>
        </>
      ) : null}
    </>
  );
}

const wholeNumber = (text: string) => (/^\d+$/.test(text.trim()) ? Number(text.trim()) : null);

/** The next tool number: one above the largest in the magazine. */
function nextTool(pockets: PocketDraft[]): number {
  return pockets.reduce((m, p) => Math.max(m, p.tool ?? 0), 0) + 1;
}

function ToolField({ n, pocket, onTool, onReturnFocus }: { n: number; pocket: PocketDraft; onTool: (tool: number) => void; onReturnFocus: () => void }) {
  return (
    <EntryField
      label={`Tool in pocket ${n}`}
      prefix="T"
      shown={pocket.tool === undefined ? "" : String(pocket.tool)}
      mixed={false}
      width={64}
      messages={{ e: "Not a whole number" }}
      onReturnFocus={onReturnFocus}
      commitOnBlur
      inputMode="decimal"
      onSubmit={(text) => {
        const tool = wholeNumber(text);
        if (tool === null) return "invalid:e";
        onTool(tool);
        return "committed";
      }}
    />
  );
}

/** Step "Magazine": one row per pocket, and the refusals of S9-C1 under the list. */
export function MagazineBody({ setup, here, onReturnFocus }: BodyProps) {
  const d = setup.draft;
  const pockets = d.pockets ?? [];
  const arm = useDeleteArm();
  const put = (next: PocketDraft[]) => setup.change({ pockets: next });
  const edit = (i: number, patch: Partial<PocketDraft>) => put(pockets.map((p, k) => (k === i ? { ...p, ...patch } : p)));
  const typed = (i: number, patch: (n: number) => Partial<PocketDraft>): ((n: number) => ChangeDraft) => (n) => ({
    ...d,
    pockets: pockets.map((p, k) => (k === i ? { ...p, ...patch(n) } : p)),
  });
  const refusal = setup.refusal(d);
  const line = refusal?.field === "pockets" ? refusal.message : null;
  const off = here.cause !== null || here.position === null;
  return (
    <>
      <ul role="list" aria-label="Pockets" className="mt-2 flex flex-col gap-1">
        {pockets.map((p, i) => {
          const id = `pocket:${i}`;
          const [x, y] = p.at ?? [undefined, undefined];
          return (
            <li key={id} data-arm-zone={id} className="flex flex-col gap-1 rounded-[5px] p-1 data-[armed=true]:bg-[color-mix(in_srgb,var(--destructive)_12%,transparent)]" data-armed={arm.armed === id}>
              <div className="flex min-h-7 items-center gap-2">
                <span className="w-16 text-sm text-[var(--toolbar-icon)]">{`Pocket ${i + 1}`}</span>
                <ToolField n={i + 1} pocket={p} onTool={(tool) => edit(i, { tool })} onReturnFocus={onReturnFocus} />
                <span className="grow" />
                <SetHere
                  name={`Set pocket ${i + 1} from here`}
                  here={here}
                  onTake={(pos) => edit(i, { at: [round(pos[0]), round(pos[1])], pick_z: round(pos[2]) })}
                />
                <Trash
                  id={id}
                  name={`pocket ${i + 1}`}
                  armed={arm.armed === id}
                  onPress={() =>
                    arm.press(id, `Press again to delete pocket ${i + 1}`, () => {
                      put(pockets.filter((_, k) => k !== i));
                      return `Pocket ${i + 1} deleted`;
                    })
                  }
                />
              </div>
              <div className="flex flex-wrap items-center gap-1 pl-[72px]">
                <Num setup={setup} field="pocket" label="X" unit="mm" shown={x} width={104} next={typed(i, (n) => ({ at: [n, y] }))} onReturnFocus={onReturnFocus} />
                <Num setup={setup} field="pocket" label="Y" unit="mm" shown={y} width={104} next={typed(i, (n) => ({ at: [x, n] }))} onReturnFocus={onReturnFocus} />
                <Num setup={setup} field="pocket" label="Pick Z" unit="mm" shown={p.pick_z} width={136} next={typed(i, (n) => ({ pick_z: n }))} onReturnFocus={onReturnFocus} />
                <span className={WORD}>machine</span>
              </div>
            </li>
          );
        })}
      </ul>
      <div className="mt-2 flex flex-wrap items-center gap-1">
        <Button
          variant="secondary"
          size="bar"
          icon={LocateFixed}
          aria-disabled={off ? true : undefined}
          aria-description={here.cause ?? undefined}
          tooltip={here.cause ?? "Add a pocket at the head's position"}
          onClick={() => {
            if (off || here.position === null) return;
            const [px, py, pz] = here.position;
            put([...pockets, { tool: nextTool(pockets), at: [round(px), round(py)], pick_z: round(pz) }]);
          }}
        >
          Add pocket here
        </Button>
        <Button variant="secondary" size="bar" icon={Plus} onClick={() => put([...pockets, { tool: nextTool(pockets) }])}>
          Add pocket
        </Button>
      </div>
      {line !== null ? (
        <div className="mt-2">
          <AlertLine>{line}</AlertLine>
        </div>
      ) : null}
    </>
  );
}
