import { Radar } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { GLYPH } from "@/components/workbench/machineStyles";
import {
  type FindSession,
  type Found,
  addressOfRow,
  createFindSession,
  noteOf,
  rowsOf,
  runsTestOnPick,
} from "@/lib/connectorDiscover";
import { invoke } from "@/platform/host";

interface Props {
  /** The Connector address field, 196 wide beside the button. */
  field: ReactNode;
  /** A pick fills the Connector address; `test` is set for a "not set up yet" row, whose Test the Connector group runs. */
  onPick: (address: string, test: boolean) => void;
}

/**
 * The Find connectors button and its Discovered list (`specs/0173` slice 3, UX notes section 5):
 * the host searches the local network only while the list is open, the list is read every 500 ms,
 * and every way of closing it ends the search. A pick fills the address and pairs nothing; the pick
 * of a "not set up yet" row also runs Test connection (`specs/crx6` slice 4).
 */
export function ConnectorFind({ field, onPick }: Props) {
  const [found, setFound] = useState<Found | null>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const session = useRef<FindSession | null>(null);
  if (session.current === null) {
    session.current = createFindSession({
      invoke: (command) => invoke(command),
      every: (run, ms) => {
        const timer = window.setInterval(run, ms);
        return () => window.clearInterval(timer);
      },
      onFound: setFound,
    });
  }
  // Unmounting (the machine folds, another tab, the panel closing) ends the search, and so does
  // the window closing.
  useEffect(() => {
    const live = session.current;
    const leave = () => live?.close();
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("pagehide", leave);
      leave();
    };
  }, []);
  return (
    <div ref={wrap}>
      <InlinePickList
        label="Find connectors"
        listLabel="Connectors on the network"
        className=""
        dense
        closeOnOutside
        lead={field}
        rows={rowsOf(found)}
        emptyNote={noteOf(found)}
        onOpen={() => {
          setFound(null);
          session.current?.open();
        }}
        onClose={() => session.current?.close()}
        onPick={(id) => {
          const address = addressOfRow(found, id);
          if (address === null) return;
          const test = runsTestOnPick(found, id);
          onPick(address, test);
          if (!test) focusPairing(wrap.current);
        }}
        renderTrigger={({ open: shown, controls, press, onKeyDown, buttonRef }) => (
          <SymbolButton
            name="Find connectors"
            enabled
            toggle={{ expanded: shown, controls }}
            buttonRef={(node) => {
              if (typeof buttonRef === "function") buttonRef(node);
              else if (buttonRef) buttonRef.current = node;
            }}
            onKeyDown={onKeyDown}
            onPress={press}
          >
            <Radar {...GLYPH} />
          </SymbolButton>
        )}
      />
    </div>
  );
}

/** After a pick the focus goes to the Code field of the Pair row, or to Test connection when the
 * connector is already paired (UX notes 5.4). The new address's group mounts a moment later. */
function focusPairing(from: HTMLElement | null): void {
  const section = from?.closest("section[aria-label=Connection]");
  let tries = 0;
  const attempt = () => {
    const code = section?.querySelector<HTMLElement>("input[aria-label=Code]");
    const test = section?.querySelector<HTMLElement>("button[aria-label='Test connection']");
    tries += 1;
    if (code) code.focus({ preventScroll: true });
    else if (tries >= 6 && test) test.focus({ preventScroll: true });
    else if (tries < 6) window.setTimeout(attempt, 100);
  };
  window.setTimeout(attempt, 0);
}
