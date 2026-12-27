/**
 * The Machine pane's Jog tab (`specs/3q0n-machine-setup-and-jog` slice 4, UX notes section 6): the
 * session's view of the pad, the typed step and speed after the clamp, a press's request, and the
 * words of the footer. Pure, so it is tested without a window; the rules (who has the tab, the
 * clamp, the laser's Z) are the session's and the connector's.
 */
import type { LinkEntry } from "./connectorLink.ts";
import { notForController } from "./machineControls.ts";
import type { JogRequest } from "./jog.ts";
import { type Corner } from "./jog.ts";

/** The pad's facts of one profile. */
export interface JogView {
  available: boolean;
  /** The machine family's key, as the safety notices name it. */
  family: string;
  /** A CNC machine's pad: Zero X Y in the centre, the Z column with Zero Z, no Focus point. */
  cnc: boolean;
  origin: Corner;
  /** The Z column is drawn: always on a CNC machine, on a laser only with a motorised Z. */
  z_column: boolean;
}

/** The two typed fields as the session judges them. */
export interface TypedView {
  step_error: string | null;
  speed_error: string | null;
  /** One line per clamp that applies, in words. */
  lines: string[];
}

/** The session's answer for a press: the values to send, or why nothing is sent. */
export type PressAnswer = { ok: { distance: number; feed: number; clamps: string[] } } | { error: string };

export function decodeJogView(json: string): JogView | null {
  try {
    const view = JSON.parse(json) as JogView | null;
    return view !== null && view.available === true ? view : null;
  } catch {
    return null;
  }
}

export function decodeTyped(json: string): TypedView {
  try {
    const view = JSON.parse(json) as TypedView | null;
    if (view !== null && Array.isArray(view.lines)) return view;
  } catch {
    // Fall through: no refusal, no clamp line.
  }
  return { step_error: null, speed_error: null, lines: [] };
}

export function decodePress(json: string): PressAnswer {
  try {
    const answer = JSON.parse(json) as { ok?: { distance: number; feed: number; clamps: string[] } | null; error?: string | null } | null;
    if (answer?.ok) return { ok: answer.ok };
    return { error: answer?.error ?? "Not available" };
  } catch {
    return { error: "Not available" };
  }
}

/**
 * The request of a press: the arrow's axis and way with the typed values the session clamped, or,
 * on a connector that does not know typed jogs, the closed step the strip shows. `null` sends
 * nothing (the session refused the press, UX 6.4).
 */
export function requestOf(base: JogRequest, answer: PressAnswer, typedSupported: boolean, strip: JogRequest["step"] | null): JogRequest | null {
  if (!typedSupported) return { axis: base.axis, direction: base.direction, step: strip ?? "1" };
  if ("error" in answer) return null;
  return { axis: base.axis, direction: base.direction, distance: answer.ok.distance, feed: answer.ok.feed };
}

/** The footer's state line (UX 6.5): the connection's cause, else the state in words. */
export function stateLine(entry: LinkEntry, cause: string | null): string {
  if (entry.lost) return "Connection lost";
  if (cause !== null && entry.status === null) return cause;
  const name = entry.status?.state.name;
  switch (name) {
    case undefined:
      return cause ?? "";
    case "NoController":
      return "No controller";
    case "AwaitingLocalStart":
      return "Waiting";
    default:
      return name;
  }
}

/** Why Unlock is greyed, the first cause that applies (UX 6.3, 6.6); `null` when it is offered. */
export function unlockCause(entry: LinkEntry, padCause: string | null): string | null {
  // The connector refuses Unlock on LinuxCNC, Smoothieware and Duet: its alarm is cleared at the controller (`specs/bkdk` UX 1.4).
  const without = notForController(entry);
  if (without !== null) return without;
  if (entry.lost) return "Connection lost";
  if (entry.status === null || entry.status === undefined) return padCause ?? "Testing";
  if (entry.status.state.name !== "Alarm") return "Not in Alarm";
  return null;
}
