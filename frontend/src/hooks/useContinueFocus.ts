import { type RefObject, useEffect, useRef } from "react";

import { type MachineStep } from "@/lib/machineControls";

/**
 * Where the focus goes in the Continue bar (`specs/x0k2-continue-job` ux-notes 10): on opening to the first
 * open step's button, else Earlier, else Cancel, never the action; when the Machine step is done to Earlier,
 * else Cancel; and when the focused button goes away to the next step's button, else Earlier, else Cancel,
 * never the page's body. Returns the bar's `onFocus`, which remembers the focused control.
 */
export function useContinueFocus(box: RefObject<HTMLDivElement | null>, step: MachineStep | null, unreadable: boolean) {
  useEffect(() => {
    const bar = box.current;
    const first =
      bar?.querySelector<HTMLElement>("[data-step-button]") ??
      bar?.querySelector<HTMLElement>("[data-earlier]") ??
      bar?.querySelector<HTMLElement>("[data-cancel]");
    first?.focus();
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const lastStep = useRef<MachineStep | null>(step);
  useEffect(() => {
    const was = lastStep.current;
    lastStep.current = step;
    if (was === null || step !== null || unreadable) return;
    const bar = box.current;
    const active = document.activeElement;
    if (active !== null && active !== document.body && !bar?.querySelector('[aria-label="Machine"]')?.contains(active)) return;
    (bar?.querySelector<HTMLElement>("[data-earlier]:not([aria-disabled])") ?? bar?.querySelector<HTMLElement>("[data-cancel]"))?.focus();
  }, [step, unreadable]); // eslint-disable-line react-hooks/exhaustive-deps

  const focused = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const was = focused.current;
    if (was === null || was.isConnected) return;
    focused.current = null;
    if (document.activeElement !== null && document.activeElement !== document.body) return;
    const bar = box.current;
    (
      bar?.querySelector<HTMLElement>("[data-step-button]") ??
      bar?.querySelector<HTMLElement>("[data-earlier]") ??
      bar?.querySelector<HTMLElement>("[data-cancel]")
    )?.focus();
  });
  return (event: { target: EventTarget }) => {
    focused.current = event.target as HTMLElement;
  };
}
