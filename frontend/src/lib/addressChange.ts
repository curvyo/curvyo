// "Change address..." as a sequence (ADR 7xv5 decision 4, `specs/yccg-cloud/ux-notes.md` 3.3):
// check the typed text, prove with the room probe that the new address is the same cloud, and only
// then rewrite. The pieces that touch the host, the sockets and the sessions come in as
// functions, so the rule "nothing is written unless the probe says same cloud" is tested alone.

import type { ProbeResult } from "@/lib/roomProbe";

/** What the form shows under the field: the key of a Rust sentence (`address_change_problem`), or
 * `plain` for the rule's own refusal text. */
export type ChangeProblem =
  | "empty"
  | "not-an-address"
  | "plain"
  | "unreachable"
  | "not-held"
  | "removed"
  | "not-curvyo"
  | "timed-out"
  | "write-refused";

/** How a change ended. `what` names the workspace a refused write belongs to (empty: devices). */
export type ChangeOutcome =
  | { kind: "done" }
  | { kind: "cancelled" }
  | { kind: "problem"; problem: ChangeProblem; address: string; what: string };

/** The seams of one change. */
export interface ChangeSteps {
  /** The old address, in its normal form. */
  old: string;
  /** `normalize_server_address`: "" for anything that is not an address. */
  normalize: (text: string) => string;
  /** The rule's refusal text for an address, "" when it may be dialled. */
  refusal: (address: string) => string;
  /** The room probe on `address`, or `"no-room"` when this device stores no keyring in "Used by"
   * (nothing was uploaded, nothing can split). */
  probe: (address: string, signal: AbortSignal) => Promise<ProbeResult | "no-room">;
  /** Rewrites the group, the workspaces and the tab's server in one step, all or none; `""` on
   * success, else the name of what the host refused (empty string name: devices). */
  commit: (address: string) => Promise<{ ok: true } | { ok: false; what: string }>;
}

/** Runs one change of address to what the maker typed. */
export async function changeAddress(
  typed: string,
  steps: ChangeSteps,
  signal: AbortSignal,
): Promise<ChangeOutcome> {
  const problem = (kind: ChangeProblem, address = "", what = ""): ChangeOutcome => ({
    kind: "problem",
    problem: kind,
    address,
    what,
  });
  if (typed.trim() === "") {
    return problem("empty");
  }
  const address = steps.normalize(typed);
  if (address === "") {
    return problem("not-an-address");
  }
  if (steps.refusal(address) !== "" || address === steps.old) {
    return problem("plain", address);
  }
  const proof = await steps.probe(address, signal);
  if (signal.aborted || proof === "cancelled") {
    return { kind: "cancelled" };
  }
  switch (proof) {
    case "same-cloud":
    case "no-room":
      break;
    case "not-held":
    case "removed":
    case "not-curvyo":
    case "timed-out":
      return problem(proof, address);
    default:
      // Unreachable, a TLS failure, an unspoken refusal.
      return problem("unreachable", address);
  }
  const written = await steps.commit(address);
  return written.ok ? { kind: "done" } : problem("write-refused", address, written.what);
}
