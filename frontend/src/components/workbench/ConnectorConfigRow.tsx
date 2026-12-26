import { ArrowRightLeft, Check, CircleAlert, Info } from "lucide-react";
import { useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { writeSentence } from "@/lib/machineConfigLink";

/** Moves the focus to the Connector group's Test connection (UX 2.2): the pressed button leaves
 * the tree, so the focus would fall to the body. */
function focusTestConnection(from: HTMLElement | null) {
  window.setTimeout(() => {
    from?.closest("section")?.querySelector<HTMLElement>("button[aria-label='Test connection']")?.focus();
  }, 0);
}

/**
 * The Setup row of the Connector group and the block of a differing copy (`specs/bkdk` ux-notes
 * 2.2, 2.3): where the machine's setup lives, Move, and "Keep the connector's".
 */
export function ConnectorConfigRow({ machineId, workbenches }: { machineId: string; workbenches: WorkbenchesApi }) {
  const [failure, setFailure] = useState<string | null>(null);
  const [moving, setMoving] = useState(false);
  const root = useRef<HTMLDivElement | null>(null);
  const view = workbenches.machines.configView(machineId);
  // The session's last Move write outlives the link and a remount (S1b-C14); a refusal before any
  // write (a member, an older connector) is only local.
  const write = workbenches.machines.configWrite(machineId);
  const sessionFailure = write && write.key === "move" ? writeSentence(write) : null;
  const failureText = sessionFailure ?? failure;
  const line = failureText !== null ? `Not moved: ${failureText}` : null;
  // The sentence of a block is told by a region that stands from the start: a live region that
  // mounts with its text is not always announced.
  const announce = (
    <p role="status" aria-live="polite" className="sr-only">
      {view?.block ? view.block.sentence : ""}
    </p>
  );
  // A dropped connection removes the link, and with it the view: its failure line stays.
  if (view === null) {
    return (
      <div ref={root}>
        {announce}
        {line === null ? null : <FailureLine text={line} />}
      </div>
    );
  }
  const move = view.setup.move;
  const connector = view.connector;
  const press = () => {
    if (!move || move.greyed !== null || moving) return;
    setMoving(true);
    setFailure(null);
    void workbenches.machines.configMove(machineId).then((result) => {
      setMoving(false);
      setFailure(result);
      if (result === null) focusTestConnection(root.current);
    });
  };
  return (
    <div ref={root} className="flex flex-col gap-1 text-xs">
      {announce}
      <dl className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1">
        <dt className="text-[var(--panel-muted-fg)]">Setup</dt>
        <dd className="m-0 flex min-h-7 items-center justify-between gap-1 text-[var(--toolbar-icon)]">
          <span className="min-w-0 truncate">{view.setup.value}</span>
          {move ? (
            <Button
              icon={ArrowRightLeft}
              busy={moving}
              aria-label={`Move this machine's setup to ${connector}`}
              aria-disabled={move.greyed !== null || moving}
              aria-describedby={move.greyed !== null ? `${machineId}-move-why` : undefined}
              tooltip={
                move.greyed !== null ? (
                  <>
                    Move this machine&apos;s setup to {connector}
                    <br />
                    {move.greyed}
                  </>
                ) : (
                  `Move this machine's setup to ${connector}`
                )
              }
              onClick={press}
            >
              Move
            </Button>
          ) : null}
          {move && move.greyed !== null ? (
            <span id={`${machineId}-move-why`} className="sr-only">
              {move.greyed}
            </span>
          ) : null}
        </dd>
      </dl>
      {view.state_line ? (
        <p className="m-0 flex items-start gap-1 text-[var(--panel-muted-fg)]">
          <Info size={12} aria-hidden className="mt-0.5 shrink-0" />
          {view.state_line}
        </p>
      ) : null}
      {view.block ? (
        <div
          role="group"
          aria-label={view.block.sentence}
          className="flex flex-col gap-1 rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-2"
        >
          <p className="m-0">{view.block.sentence}</p>
          {/* The look of the "Machine differences" rows (`cac8`): the name, then the two values, wrapped to a second line when they do not fit; a screen reader gets the spoken sentence. */}
          <dl className="m-0 flex flex-col">
            {view.block.rows.map((row) => (
              <div key={row.name} className="flex min-h-5 flex-wrap items-baseline justify-between gap-x-2">
                <dt aria-hidden className="text-[var(--panel-muted-fg)]">{row.name}</dt>
                <dd className="m-0 ml-auto text-right text-[var(--toolbar-icon)]">
                  <span aria-hidden>
                    this Curvyo {row.this} · {connector} {row.connector}
                  </span>
                  <span className="sr-only">{row.spoken}</span>
                </dd>
              </div>
            ))}
          </dl>
          {view.block.more > 0 ? <p className="m-0 text-[var(--panel-muted-fg)]">and {view.block.more} more</p> : null}
          <Button
            icon={Check}
            variant="primary"
            className="self-start"
            onClick={() => {
              workbenches.machines.configKeep(machineId);
              focusTestConnection(root.current);
            }}
          >
            {`Keep ${connector}'s setup`}
          </Button>
        </div>
      ) : null}
      {line ? <FailureLine text={line} /> : null}
    </div>
  );
}

function FailureLine({ text }: { text: string }) {
  return (
    <p role="alert" className="m-0 flex items-start gap-1 text-[var(--destructive)]">
      <CircleAlert size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className="mt-px shrink-0" />
      <span>{text}</span>
    </p>
  );
}
