// The Test that follows the pick of a "not set up yet" row (`specs/crx6` criterion 24, UX notes
// 13.2 and 13.3): the group presses its own Test connection once, holds the focus on it, and
// reads Test's answer from the link store to decide where the focus goes. One follower per group;
// a new pick replaces it and the group's unmounting ends it.
import { type RefObject, useEffect, useRef } from "react";

import { type ConnectorLinkModel } from "@/hooks/useConnectorLink";
import { type PickState, START, answerOf, nextPickStep } from "@/lib/connectorPick";

/** The picked address, handed from the pane body to the group once. */
export interface PickRequest {
  address: string;
  /** Tells a second pick of the same address from the first. */
  id: number;
}

/** Where the focus goes after the answer: the setup form's Name or the pairing Code. */
export type Arrival = "name" | "code";

export function usePickedTest(args: {
  pick: PickRequest | null | undefined;
  /** The group has taken the pick: the pane body forgets it, so a later mount does not run it again. */
  onTaken: (() => void) | undefined;
  address: string;
  usable: boolean;
  model: ConnectorLinkModel;
  testButton: RefObject<HTMLButtonElement | null>;
  onArrive: (target: Arrival) => void;
}): void {
  const { pick, onTaken, address, usable, model, testButton, onArrive } = args;
  const follower = useRef<{ id: number; state: PickState; done: boolean } | null>(null);
  // Looks after every render: the store's answer arrives as a render of the group.
  const run = () => {
    if (pick && pick.address === address && follower.current?.id !== pick.id) {
      follower.current = { id: pick.id, state: START, done: false };
      onTaken?.();
    }
    const current = follower.current;
    if (current === null || current.done) return;
    const [step, next] = nextPickStep(current.state, {
      testReady: usable && address !== "" && model.busy === null,
      running: usable && model.busy === "test",
      answer: answerOf({
        maintenance: model.maintenance,
        closesInS: model.maintenanceInfo?.closesInS ?? null,
        paired: model.paired !== null,
        noStore: model.noStore,
        readErrorKind: model.readError?.kind ?? null,
      }),
      focusOnTest: testButton.current !== null && document.activeElement === testButton.current,
    });
    current.state = next;
    if (step === "press") {
      testButton.current?.focus({ preventScroll: true });
      model.test();
    } else if (step === "focusName") onArrive("name");
    else if (step === "focusCode") onArrive("code");
    if (step === "stop" || step === "focusName" || step === "focusCode") current.done = true;
  };
  useEffect(run);
}
