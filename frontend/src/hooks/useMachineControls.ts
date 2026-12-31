// The Machine controls footer of the Operations tab (`specs/0118-machine-control` UX notes
// sections 3 to 8; architect addendum M11): Send job..., the job commands and Home, the failure
// line of its own presses and their settle rules, on the page's one link store. The host holds the
// pin and the token; this hook only sees answers and statuses.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { connectorHost, linkStore, useLinkEntry } from "@/hooks/useLinkEntry";
import { type Busy, type LinkEntry } from "@/lib/connectorLink";
import { rampStartRefusal } from "@/lib/connectorText";
import {
  type CommandAnswer,
  type Line,
  type LinkError,
  type SendAnswer,
  type StatusMessage,
  HOME_REQUIRED_TEXT,
  NO_JOB_TO_PAUSE_TEXT,
  UNKNOWN_JOB_TEXT,
  UNREADABLE_TEXT,
  errorLine,
  refusalText,
} from "@/lib/connectorText";
import { type JobListMessage, type ListCall } from "@/lib/jobList";
import { type FocusPulse } from "@/lib/focusPoint";
import { connectorMachine } from "@/lib/connectorMachine";
import { type JogRequest } from "@/lib/jog";
import { type OwnPress, SETTLES, heldAfterSend, refusalEnds, stopNotSent } from "@/lib/machineControls";
import { connector_cloud_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** A command of the toolbar or Unlock. */
export type Command = keyof typeof SETTLES;

export interface MachineControlsModel {
  entry: LinkEntry;
  own: OwnPress;
  send: () => void;
  command: (kind: Command) => void;
  /** Frame (`specs/0118` 2b): sends the page's frame text; the answer is the connector's. */
  frame: (bytes: () => Uint8Array | undefined) => void;
  /** An owner's press on "Confirm frame" (W36). */
  confirmFrame: () => void;
  /** This app sent the frame that runs: only this app draws the head ring (W33). */
  sentFrame: boolean;
  /** The looped frame (`specs/0140` slice 3a, adrs P2): its start resolves with whether the
   * connector took it, a replacement and a keep-alive with whether the loop lives on here. */
  frameLoop: {
    /** `looped` false: a frame that lights the laser, run once on the held connection (3b). */
    start: (bytes: () => Uint8Array | undefined, looped?: boolean) => Promise<boolean>;
    replace: (text: Uint8Array) => Promise<boolean>;
    keep: () => Promise<boolean>;
    /** The release: the lap that runs is the last, its keep-alives go on. */
    end: () => void;
    /** Closes the loop's connection: once the frame ended, or as its stop. */
    close: () => void;
  };
  /** A press in the job list (`specs/0132`); resolves with the answer's kind when the connector
   * answered: "done", "stale", "ownerRequired", "refused" or "failed". */
  listPress: (call: ListCall, onRefused?: (cause: string) => void) => Promise<string>;
  /** The last list press found the list changed meanwhile: "The list changed" until the next
   * press in the list or push (UX notes section 4). */
  listChanged: boolean;
  /** The jog pad (`specs/0118` 16, 18): one step, a hold that resolves with whether the connector
   * took it, a keep-alive of the held press, and its release. */
  jog: {
    step: (request: JogRequest) => void;
    hold: (request: JogRequest) => Promise<boolean>;
    /** Resolves with whether the hold lives on; `false` ends the press. */
    keep: () => Promise<boolean>;
    release: () => void;
    /** Zero X Y or Zero Z of a CNC page's pad (`specs/0161` 97): one command, no notice. */
    zero: (axes: "xy" | "z") => void;
    /** The connector answered a typed jog with `UnknownType`: it is older than the Jog tab's
     * typed step and speed, which stay off until the link is renewed (`specs/3q0n` S4-C5). */
    unsupported: boolean;
  };
  /** The tool-change guide's presses (`specs/3q0n` S7-C16): Confirm of a You row (Measure and
   * Release are the Resume) and Retry probe; each is one command to the connector. */
  change: { confirm: (row: string) => void; retry: () => void };
  /** A press of the Focus point mode (`specs/0118` 34): the target in job file mm and the
   * profile's pulse; resolves with whether the connector took it. */
  goToPoint: (x: number, y: number, pulse: FocusPulse | null) => Promise<boolean>;
}

/** A call that threw: its own words when it has them ("Use the local network for this"), never a
 * known refusal turned into "Connector error" (`specs/yccg-cloud` UX review M4). */
function thrown(error: unknown): LinkError {
  const message = error instanceof Error && error.message !== "" ? error.message : "Connector error";
  return { kind: "other", message } as LinkError;
}

/** "Connector busy": the connector refused a command that no longer fits (UX notes section 5). */
const BUSY_TEXT = "Connector busy";

/** Resolves once the entry's status satisfies `done`, or after `ms`, or when the link drops. */
function settle(profileId: string, done: (s: StatusMessage | null) => boolean, ms: number): Promise<void> {
  return new Promise<void>((resolve) => {
    let off = () => {};
    let timer: ReturnType<typeof setTimeout> | undefined;
    const finish = () => {
      off();
      if (timer !== undefined) clearTimeout(timer);
      resolve();
    };
    if (ms === 0 || done(linkStore.get(profileId).status) || linkStore.get(profileId).lost) {
      resolve();
      return;
    }
    timer = setTimeout(finish, ms);
    off = linkStore.subscribe(() => {
      const entry = linkStore.get(profileId);
      if (done(entry.status) || entry.lost) finish();
    });
  });
}

/** The footer's model for one saved profile with a connector address; `enabled` is false in the
 * browser build. This reader bootstraps the entry (pairing and one status), because the Machine
 * block need not be mounted. The caller keys the component on the profile and address. */
export function useMachineControls(
  profileId: string,
  address: string,
  enabled: boolean,
  /** Whether the page's job holds a power ramp: its Start is refused on a door, an alarm or no status (S12-C7). */
  holdsRamp: () => boolean = () => false,
): MachineControlsModel {
  const [failure, setFailure] = useState<Line | null>(null);
  const [sentFrame, setSentFrame] = useState(false);
  const [typedOff, setTypedOff] = useState(false);
  // The list the line "The list changed" was shown against: a newer push ends it.
  const [changedAt, setChangedAt] = useState<JobListMessage | null | undefined>(undefined);
  const entry = useLinkEntry(profileId, address, enabled, true);
  const lastStatus = useRef<StatusMessage | null>(null);
  // The ring of this app's frame leaves with it, and a member's frame discarded while it waited
  // never runs: the next frame, of any app, starts unsent.
  const framingSeen = useRef(false);
  const lastFrameStatus = useRef<StatusMessage | null>(null);
  useEffect(() => {
    const was = lastFrameStatus.current;
    lastFrameStatus.current = entry.status;
    const waited = was?.state.name === "AwaitingLocalStart" && Boolean(was.frame_id);
    if (entry.status?.state.name === "Framing") framingSeen.current = true;
    else if (framingSeen.current || (waited && entry.status?.state.name !== "AwaitingLocalStart")) {
      framingSeen.current = false;
      setSentFrame(false);
    }
  }, [entry.status]);
  // The state "No job to pause" was given in; it ends with any other (`specs/0133` H8).
  const refusedAt = useRef<string | null>(null);

  // A refusal or failure ends when the job moves into another state that has a line count.
  useEffect(() => {
    const next = entry.status;
    if (next !== null && refusalEnds(lastStatus.current, next, refusedAt.current)) {
      setFailure(null);
      refusedAt.current = null;
    }
    lastStatus.current = next;
  }, [entry.status]);

  // "Stop did not reach ..." ends when the connector is reached again: its status shows the job.
  const wasLost = useRef(entry.lost);
  useEffect(() => {
    if (wasLost.current && !entry.lost) setFailure((now) => (now?.below === true ? null : now));
    wasLost.current = entry.lost;
  }, [entry.lost]);

  const latestList = useRef(entry.jobList);
  useEffect(() => {
    latestList.current = entry.jobList;
  }, [entry.jobList]);
  const listChanged = changedAt !== undefined && changedAt === entry.jobList;

  const listPress = async (call: ListCall, onRefused?: (cause: string) => void): Promise<string> => {
    if (!enabled) return "failed";
    setChangedAt(undefined);
    const answer = await connectorHost.invoke<{ kind: string; error?: LinkError; cause?: string }>("connector_list_command", {
      profileId,
      address,
      call,
    }).catch((error: unknown): { kind: string; error?: LinkError; cause?: string } => ({
      kind: "failed",
      error: thrown(error),
    }));
    if (answer.kind === "stale" || answer.kind === "ownerRequired") {
      setChangedAt(latestList.current);
    } else if (answer.kind === "refused" && answer.cause) {
      // A restart's refusal reads in the job block's line, once (`specs/0118` W71).
      show({ text: answer.cause, failure: true });
      // The Continue bar's steps come back with the connector's words (`specs/x0k2-continue-job` ux-notes 7).
      onRefused?.(answer.cause);
    } else if (answer.kind === "failed" && answer.error) {
      fail(answer.error);
    }
    return answer.kind;
  };

  const show = (line: Line | null) => {
    refusedAt.current = null;
    setFailure(line);
  };

  const fail = (error: LinkError) => {
    // A key change or a lost pairing shows in the Machine block too.
    linkStore.linkFailure(profileId, error);
    show(errorLine(error));
  };

  const guard = (kind: Busy, run: () => Promise<void>) => {
    if (!enabled || !linkStore.claim(profileId, kind)) return;
    void run().finally(() => linkStore.release(profileId));
  };

  /** A fresh status; `false` when the connector could not be read. */
  const refresh = async (): Promise<boolean> => {
    const answer = await linkStore.read(profileId, address);
    if (answer.kind === "failed") fail(answer.error);
    return answer.kind === "connected";
  };

  const send = () =>
    guard("send", async () => {
      show(null);
      // A job sent behind a held one waits in the list: it does not take the held name.
      const before = linkStore.get(profileId);
      const keep = (name: string, lines: number, bytes: number) => heldAfterSend(before, { name, lines, bytes, jobId: null });
      const answer = await connectorHost.invoke<SendAnswer>("connector_send_job", { profileId, address }).catch(
        (error: unknown): SendAnswer => ({ kind: "failed", error: thrown(error) }),
      );
      linkStore.patch(profileId, { sendingName: null });
      if (answer.kind === "ready") {
        linkStore.patch(profileId, { held: keep(answer.name, answer.lines, answer.bytes) ?? before.held });
        await refresh();
      } else if (answer.kind === "rejected") {
        linkStore.patch(profileId, { held: keep(answer.name, 0, 0) ?? before.held });
        show({ text: refusalText(answer.reason, entry.status?.alarm ?? null, answer.text), failure: true });
      } else if (answer.kind === "unreadable") {
        // The counts line names the chosen file, as for a refused job (`0064` UX notes §8).
        linkStore.patch(profileId, { held: keep(answer.name, 0, 0) ?? before.held });
        show({ text: UNREADABLE_TEXT, failure: true });
      } else if (answer.kind === "failed") {
        fail(answer.error);
      }
    });

  const runCommand = (kind: Command) =>
    guard(kind, async () => {
      show(null);
      // A Start of the footer ends the page's "Not started" line (`0134` UX notes section 6).
      if (kind === "start") linkStore.patch(profileId, { notStarted: null });
      // A power ramp fires: it never starts on a door, an alarm or without a status (S12-C7).
      const refusal = kind === "start" && holdsRamp() ? rampStartRefusal(linkStore.get(profileId).status) : null;
      if (refusal !== null) {
        show({ text: refusal, failure: true });
        return;
      }
      const answer = await connectorHost.invoke<CommandAnswer>("connector_command", { profileId, address, command: kind }).catch(
        (error: unknown): CommandAnswer => ({ kind: "failed", error: thrown(error) }),
      );
      const what = stopNotSent(kind, address, linkStore.get(profileId), answer);
      const unreached = what === null ? null : connector_cloud_text("stop-not-sent", what, linkStore.get(profileId).paired?.connectorName ?? "", "");
      if (unreached !== null) {
        // Through the cloud a Stop or Pause that found no channel within 10 s says so under the
        // job block, which keeps the last values (`specs/yccg-cloud` ux-notes 22.2 S1, S3).
        show({ text: unreached, failure: true, below: true });
      } else if (answer.kind === "failed") {
        fail(answer.error);
      } else if (answer.kind === "refused") {
        // The connector's own words, never the code's name or "Connector busy" (`specs/bkdk` UX 1.3).
        show({ text: kind === "start" || kind === "resume" ? `Not started: ${answer.text}` : answer.text, failure: true });
        await refresh();
      } else if (answer.kind === "unknownJob") {
        show({ text: UNKNOWN_JOB_TEXT, failure: true });
      } else if (answer.kind === "homeRequired") {
        // `require_home` is on and the machine is not homed (`specs/0169` criterion 19).
        show({ text: HOME_REQUIRED_TEXT, failure: true });
        await refresh();
      } else if (answer.kind === "wrongState" && kind === "home") {
        // A job started meanwhile (UX notes section 5); the fresh status shows the state.
        show({ text: BUSY_TEXT, failure: true });
        await refresh();
      } else if (answer.kind === "wrongState" && kind === "pause") {
        // The Home button's homing (or no job at all) has nothing to pause (`specs/0133` H8).
        show({ text: NO_JOB_TO_PAUSE_TEXT, failure: true });
        if (await refresh()) refusedAt.current = linkStore.get(profileId).status?.state.name ?? null;
      } else {
        // The connector's status says what changed; a fresh read also covers a lost connection.
        await refresh();
        // A real machine confirms later: the button stays busy until it does (`0127` G10 to G12).
        await settle(profileId, SETTLES[kind].done, SETTLES[kind].ms);
      }
    });

  /** The answer of a frame press: a busy connector reads "Connector busy" as for Home. */
  const frameAnswered = async (answer: CommandAnswer) => {
    if (answer.kind === "failed") {
      fail(answer.error);
    } else if (answer.kind === "refused") {
      // "Frame power refused: laser mode ($32) is off, or $30 is unknown or below Max power." (`specs/0140` criterion 2, LP4).
      show({ text: answer.text, failure: true });
    } else if (answer.kind === "wrongState") {
      show({ text: BUSY_TEXT, failure: true });
      await refresh();
    } else {
      await refresh();
    }
    setSentFrame(answer.kind === "done");
  };

  const frame = (bytes: () => Uint8Array | undefined) =>
    guard("frame", async () => {
      show(null);
      setSentFrame(false);
      const text = bytes();
      if (text === undefined) return;
      const answer = await connectorHost.invoke<CommandAnswer>("connector_send_frame", { profileId, address }, text).catch(
        (error: unknown): CommandAnswer => ({ kind: "failed", error: thrown(error) }),
      );
      await frameAnswered(answer);
    });

  const loopAnswer = (error: unknown): CommandAnswer => ({ kind: "failed", error: thrown(error) });
  const frameLoop = {
    start: (bytes: () => Uint8Array | undefined, looped = true) =>
      new Promise<boolean>((resolve) => {
        guard("frame", async () => {
          show(null);
          setSentFrame(false);
          const text = bytes();
          if (text === undefined) return resolve(false);
          const machine = connectorMachine(profileId);
          const answer = await connectorHost
            .invoke<CommandAnswer>("connector_frame_loop_start", { profileId, address, looped }, text)
            .catch(loopAnswer);
          if (answer.kind === "unsupported") {
            // An older connector after all: Loop or the frame power greys, nothing was sent (LP3).
            const now = linkStore.get(profileId);
            if (looped) linkStore.patch(profileId, { frameLoop: now.frameLoop === null ? null : false });
            else linkStore.patch(profileId, { framePowerCap: now.framePowerCap === null ? null : 0 });
            return resolve(false);
          }
          if (connectorMachine(profileId) !== machine) {
            // Another machine was picked while the frame went out: it stops where it runs.
            frameLoop.close();
            return resolve(false);
          }
          await frameAnswered(answer);
          resolve(answer.kind === "done");
        });
        if (linkStore.get(profileId).busy !== "frame") resolve(false);
      }),
    replace: async (text: Uint8Array) => {
      const answer = await connectorHost.invoke<CommandAnswer>("connector_frame_loop_replace", { profileId }, text).catch(loopAnswer);
      return answer.kind === "done";
    },
    keep: async () => {
      const answer = await connectorHost.invoke<CommandAnswer>("connector_frame_loop_keep", { profileId }).catch(loopAnswer);
      return answer.kind === "done";
    },
    end: () => {
      void connectorHost.invoke<CommandAnswer>("connector_frame_loop_end", { profileId }).catch(loopAnswer);
    },
    close: () => {
      void connectorHost.invoke<CommandAnswer>("connector_frame_loop_close", { profileId }).catch(loopAnswer);
    },
  };

  const confirmFrame = () =>
    guard("frame", async () => {
      show(null);
      setSentFrame(false);
      const answer = await connectorHost.invoke<CommandAnswer>("connector_command", { profileId, address, command: "confirm_frame" }).catch(
        (error: unknown): CommandAnswer => ({ kind: "failed", error: thrown(error) }),
      );
      // A confirmed member's frame draws no ring here: the requester's page placement is theirs (W35).
      if (answer.kind === "failed") fail(answer.error);
      else if (answer.kind === "wrongState") show({ text: BUSY_TEXT, failure: true });
      await refresh();
    });

  const jogFailed = (answer: CommandAnswer): boolean => {
    if (answer.kind === "unsupported") {
      setTypedOff(true);
    } else if (answer.kind === "failed") {
      fail(answer.error);
    } else if (answer.kind === "wrongState") {
      // The state moved on (a job started, an alarm): the fresh status names the cause.
      void refresh();
    }
    return answer.kind === "done";
  };
  const lostAnswer = (error: unknown): CommandAnswer => ({ kind: "failed", error: thrown(error) });
  const jog = {
    step: (request: JogRequest) => {
      if (!enabled) return;
      void connectorHost.invoke<CommandAnswer>("connector_command", { profileId, address, command: "jog", jog: request })
        .catch(lostAnswer)
        .then(jogFailed);
    },
    hold: async (request: JogRequest) => {
      if (!enabled) return false;
      const answer = await connectorHost.invoke<CommandAnswer>("connector_jog_hold", { profileId, address, jog: request }).catch(lostAnswer);
      return jogFailed(answer);
    },
    keep: async () => {
      // Quiet when nothing is held any more: the release came first.
      const answer = await connectorHost.invoke<CommandAnswer>("connector_jog_keep", { profileId }).catch(lostAnswer);
      if (answer.kind === "failed") jogFailed(answer);
      return answer.kind === "done";
    },
    release: () => {
      void connectorHost.invoke<CommandAnswer>("connector_jog_release", { profileId }).catch(lostAnswer);
    },
    zero: (axes: "xy" | "z") => {
      if (!enabled) return;
      const command = axes === "xy" ? "zero_xy" : "zero_z";
      void connectorHost.invoke<CommandAnswer>("connector_command", { profileId, address, command })
        .catch(lostAnswer)
        .then(jogFailed);
    },
    unsupported: typedOff,
  };

  const goToPoint = async (x: number, y: number, pulse: FocusPulse | null) => {
    if (!enabled) return false;
    show(null);
    const point = { x, y, pulse };
    const answer = await connectorHost.invoke<CommandAnswer>("connector_command", { profileId, address, command: "go_to_point", point }).catch(
      lostAnswer,
    );
    if (answer.kind === "failed") fail(answer.error);
    else if (answer.kind === "wrongState") show({ text: BUSY_TEXT, failure: true });
    await refresh();
    return answer.kind === "done";
  };

  const changeCommand = (command: string) => {
    if (!enabled) return;
    void connectorHost.invoke<CommandAnswer>("connector_command", { profileId, address, command })
      .then(async (answer) => {
        if (answer.kind === "failed") fail(answer.error);
        else await refresh();
      })
      .catch(() => show({ text: BUSY_TEXT, failure: true }));
  };
  // `command` and `change` keep their identity across renders: the footer publishes them to the
  // Tool change pane, and a fresh function each render would publish on every commit (UX review
  // M1, React #185). They call the latest render's closures.
  const latest = useRef({ runCommand, changeCommand });
  useLayoutEffect(() => {
    latest.current = { runCommand, changeCommand };
  });
  const command = useCallback((kind: Command) => latest.current.runCommand(kind), []);
  const change = useMemo(
    () => ({
      confirm: (row: string) => latest.current.changeCommand(`confirm_change_${row}`),
      retry: () => latest.current.changeCommand("retry_change"),
    }),
    [],
  );

  return {
    entry,
    own: { sending: entry.busy === "send", failure },
    change,
    goToPoint,
    send,
    command,
    frame,
    confirmFrame,
    sentFrame,
    frameLoop,
    listPress,
    listChanged,
    jog,
  };
}
