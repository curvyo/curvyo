// "Connect to a Curvyo cloud" (`specs/yccg-cloud/ux-notes.md` 6.1; desktop): an icon button at the
// Server field opens the list of clouds found on this network; a pick asks for a confirm that
// names the cloud and its address; only the confirm makes the host read the cloud's own
// `/.well-known/curvyo-cloud` over https. It sets the Server field and nothing else.

import { Check, Radar, X } from "lucide-react";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { MUTED } from "@/components/panel/devicesUi";
import { TryAgain } from "@/components/panel/WorkspaceShareBlock";
import { Button } from "@/components/ui/button";
import { FORM_BORDER, FORM_BOX } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { GLYPH } from "@/components/workbench/machineStyles";
import {
  type CloudFound,
  type Confirmed,
  type FoundCloud,
  createAttempts,
  noteOf,
  pickable,
  rowsOf,
  runConnect,
} from "@/lib/cloudFind";
import { confirmName, connectWords, findRule, findTexts } from "@/lib/cloudFindWasm";
import { createFindSession, type FindSession } from "@/lib/connectorDiscover";
import { cutMiddle } from "@/lib/cutMiddle";
import { invoke } from "@/platform/host";

interface Props {
  /** The Server field, beside the button. */
  field: ReactNode;
  /** Stores the cloud's address as the Server setting; returns the rule's refusal, "" when stored. */
  setServer: (address: string) => string;
  /** The Share tab is shown: the "address is" line under the field stays only while it is. */
  visible: boolean;
}

type Step = { kind: "list"; again: boolean } | { kind: "confirm"; entry: FoundCloud; busy: boolean; failure: string; retry: boolean };

export function CloudFinder({ field, setServer, visible }: Props) {
  const texts = findTexts();
  const [found, setFound] = useState<CloudFound | null>(null);
  const [step, setStep] = useState<Step>({ kind: "list", again: false });
  const [note, setNote] = useState("");
  const wrap = useRef<HTMLDivElement>(null);
  const radar = useRef<HTMLButtonElement | null>(null);
  const connectButton = useRef<HTMLButtonElement>(null);
  // Cancel, Escape and unmounting drop the answer of a Connect that is still running.
  const attempts = useRef(createAttempts());
  // The list opens afresh (and the Radar button takes the focus) when this changes: after Cancel.
  const [reopen, setReopen] = useState(0);
  // Success hands the focus to the Server field once the list is back and rendered.
  const focusField = useRef(false);
  const session = useRef<FindSession | null>(null);
  if (session.current === null) {
    session.current = createFindSession<CloudFound>({
      invoke: (command) => invoke(command),
      every: (run, ms) => {
        const timer = window.setInterval(run, ms);
        return () => window.clearInterval(timer);
      },
      onFound: setFound,
      commands: {
        start: () => invoke("cloud_discover_start"),
        read: () => invoke("cloud_discover_read"),
        stop: () => invoke("cloud_discover_stop"),
      },
    });
  }
  useEffect(() => {
    const live = session.current;
    const leave = () => live?.close();
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("pagehide", leave);
      leave();
    };
  }, []);
  useEffect(() => {
    const live = attempts.current;
    return () => live.drop();
  }, []);
  useLayoutEffect(() => {
    if (focusField.current && step.kind === "list") {
      focusField.current = false;
      wrap.current?.querySelector<HTMLElement>("input")?.focus();
    }
  }, [step]);
  // The line "This cloud's address is ..." stays until the tab is hidden.
  useEffect(() => () => setNote(""), [visible]);

  const noteLine = note !== "" ? <p role="status" className={MUTED}>{note}</p> : null;
  const cancel = () => {
    attempts.current.drop();
    setStep({ kind: "list", again: true });
    setReopen((n) => n + 1);
  };
  let replacement: { content: ReactNode; onCancel: () => void } | undefined;
  if (step.kind === "confirm") {
    const { entry } = step;
    const shown = findRule.shown(findRule.normalize(entry.url));
    const run = () => {
      setStep({ ...step, busy: true, failure: "", retry: false });
      void runConnect(
        entry,
        {
          rule: findRule,
          words: connectWords,
          confirm: (url) => invoke("cloud_confirm", { url }) as Promise<Confirmed>,
        },
        attempts.current,
        (outcome) => {
          if (outcome.kind === "failed") {
            setStep({ kind: "confirm", entry, busy: false, failure: outcome.text, retry: outcome.retry });
            return;
          }
          const refusal = setServer(outcome.address);
          if (refusal !== "") {
            setStep({ kind: "confirm", entry, busy: false, failure: refusal, retry: false });
            return;
          }
          setNote(outcome.note);
          focusField.current = true;
          setStep({ kind: "list", again: false });
        },
      );
    };
    replacement = {
      onCancel: cancel,
      content: (
        <div
          role="group"
          aria-label={confirmName(entry.name)}
          aria-busy={step.busy || undefined}
          className={FORM_BOX.replace("w-[244px]", "w-full").replace("gap-1", "gap-2")}
          style={FORM_BORDER}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              cancel();
            }
          }}
        >
          <div className="flex min-w-0 flex-col">
            <span className="truncate text-sm" title={entry.name}>
              {entry.name}
            </span>
            <span className="truncate font-mono text-xs text-[var(--panel-muted-fg)]" title={shown}>
              {cutMiddle(shown, 30)}
            </span>
          </div>
          {step.busy ? (
            <p role="status" aria-live="polite" className={MUTED}>
              {texts.connecting}
            </p>
          ) : null}
          {step.failure !== "" ? (
            <div className="flex items-start gap-2">
              <div className="min-w-0 flex-1">
                <AlertLine>{step.failure}</AlertLine>
              </div>
              {step.retry ? (
                <TryAgain
                  onPress={() => {
                    // Try again leaves while it runs: the focus goes to Connect first.
                    connectButton.current?.focus();
                    run();
                  }}
                />
              ) : null}
            </div>
          ) : null}
          <div className="flex gap-2">
            <Button icon={X} className="min-w-0 flex-1" autoFocus onClick={cancel}>
              {texts.cancel}
            </Button>
            <Button
              ref={connectButton}
              variant="primary"
              icon={Check}
              className="min-w-0 flex-1"
              aria-disabled={step.busy}
              onClick={run}
            >
              {texts.connect}
            </Button>
          </div>
        </div>
      ),
    };
  }
  const note_ = noteOf(found, texts);
  return (
    <div ref={wrap} className="flex flex-col gap-1">
      <InlinePickList
        label={texts.button}
        listLabel={texts.list}
        className=""
        dense
        closeOnOutside
        reopen={reopen}
        replacement={replacement}
        lead={<div className="min-w-0 flex-1">{field}</div>}
        rows={rowsOf(found, findRule, texts).map((row) => ({
          id: row.id,
          name: row.name,
          detail: "",
          status: row.second,
          statusFull: row.full,
          disabled: row.disabled,
        }))}
        emptyNote={note_?.text}
        emptyAction={
          note_?.retry ? (
            <TryAgain
              onPress={() => {
                // The button that was pressed leaves with the status line: focus the Radar button.
                radar.current?.focus();
                setFound(null);
                session.current?.close();
                session.current?.open();
              }}
            />
          ) : undefined
        }
        onOpen={() => {
          setFound(null);
          session.current?.open();
        }}
        onClose={() => session.current?.close()}
        onPick={(id) => {
          // A refused row is never picked; the list already ignores it, and this checks again.
          const entry = pickable(found, id, findRule);
          if (entry !== null) setStep({ kind: "confirm", entry, busy: false, failure: "", retry: false });
        }}
        renderTrigger={({ open: shown, controls, press, onKeyDown, buttonRef }) => (
          <div className="pt-5">
            <SymbolButton
              name={texts.button}
              enabled
              toggle={{ expanded: shown, controls }}
              buttonRef={(node) => {
                radar.current = node;
                if (typeof buttonRef === "function") buttonRef(node);
                else if (buttonRef) buttonRef.current = node;
              }}
              onKeyDown={onKeyDown}
              onPress={press}
            >
              <Radar {...GLYPH} />
            </SymbolButton>
          </div>
        )}
      />
      {noteLine}
    </div>
  );
}
