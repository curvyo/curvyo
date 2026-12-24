// Enrolling a connector from this device (`specs/yccg-cloud` plan D3.3, ux-notes 22.3, criterion
// 67): the code joins the connector's slot on the group's cloud, both sides show the four words and
// the other's key, Pair founds the machine room (genesis, the connector, the sealed record), and the
// welcome goes to the connector once the relay stored the record. The devices list then names the
// connector, so every device of the group lists it.
import { useCallback, useRef, useState } from "react";

import { WasmMachineEnrol, type WasmMachineRoom } from "@/wasm-bindings/curvyo_editor_wasm.js";
import type { CloudGroupApi } from "@/lib/devicesApi";
import { openChecked } from "@/lib/relaySocket";
import { ticketFor } from "@/lib/backupLinks";
import type { RelayWebSocket } from "@/lib/openRelaySocket";

export type EnrolStep =
  | { kind: "code" }
  | { kind: "connecting" }
  | { kind: "compare"; name: string; fingerprint: string; words: string[] }
  | { kind: "enrolling"; name: string }
  | { kind: "failed"; word: string; triesLeft: number | null };

const unhex = (text: string): Uint8Array => new Uint8Array((text.match(/../g) ?? []).map((b) => parseInt(b, 16)));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

type EnrolEvent =
  | { kind: "compare"; name: string; fingerprint: string; words: string[] }
  | { kind: "wrongCode"; triesLeft: number }
  | { kind: "enrolled" }
  | { kind: "failed"; word: string };

export interface EnrolApi {
  step: EnrolStep;
  /** Joins `code`; the form shows Connecting... until the comparison. */
  connect: (code: string) => void;
  /** Pair: founds the machine room and sends the welcome; `onDone` gets the room (32 hex). */
  pair: () => void;
  /** Words differ, Escape: the enrolment stops on both sides. */
  cancel: () => void;
  /** Try again: back to the code. */
  reset: () => void;
  /** The room of the last enrolment that ended with Pair (32 hex), `null` before one: the form
   * closes and the new row opens (ux-notes 22.3 step 3, 22.13; UX review M3). */
  done: string | null;
}

/** One enrolment at a time from `cloud`'s group; `onDone(room, name)` after the welcome. */
export function useEnrol(cloud: CloudGroupApi | undefined, onDone: (room: string, name: string) => void): EnrolApi {
  const [step, setStep] = useState<EnrolStep>({ kind: "code" });
  const [done, setDone] = useState<string | null>(null);
  const enrol = useRef<WasmMachineEnrol | null>(null);
  const socket = useRef<RelayWebSocket | null>(null);
  const roomSocket = useRef<RelayWebSocket | null>(null);
  const room = useRef<WasmMachineRoom | null>(null);
  const identity = useRef<Uint8Array | null>(null);
  const name = useRef("");
  // The wrong codes this device typed per connector slot: the connector counts every try, the
  // joiner hears only "wrong" (criterion 67 b; UX review M2).
  const wrongBySlot = useRef(new Map<number, number>());
  const slot = useRef<number | null>(null);

  const flush = () => {
    const s = socket.current;
    const e = enrol.current;
    if (!s || !e || s.readyState !== 1) return;
    for (let b = e.next_send(); b !== undefined; b = e.next_send()) s.send(new Uint8Array(b));
    if (e.wants_close()) s.close();
  };

  const flushRoom = () => {
    const s = roomSocket.current;
    const r = room.current;
    if (!s || !r || s.readyState !== 1) return;
    for (let b = r.next_send(); b !== undefined; b = r.next_send()) s.send(new Uint8Array(b));
  };

  const onEvents = useCallback(
    (json: string) => {
      for (const event of JSON.parse(json) as EnrolEvent[]) {
        if (event.kind === "compare") {
          name.current = event.name;
          setStep({ kind: "compare", name: event.name, fingerprint: event.fingerprint, words: event.words });
        } else if (event.kind === "wrongCode") {
          if (slot.current !== null) wrongBySlot.current.set(slot.current, (wrongBySlot.current.get(slot.current) ?? 0) + 1);
          setStep({ kind: "failed", word: "wrong-code", triesLeft: event.triesLeft });
        } else if (event.kind === "failed") {
          setStep((now) => (now.kind === "failed" ? now : { kind: "failed", word: event.word, triesLeft: null }));
        }
      }
      flush();
    },
    // `flush` reads refs only.
    [],
  );

  const close = () => {
    socket.current?.close();
    socket.current = null;
    roomSocket.current?.close();
    roomSocket.current = null;
    enrol.current?.free();
    enrol.current = null;
    room.current?.free();
    room.current = null;
  };

  const connect = (code: string) => {
    if (!cloud || cloud.server === "") return;
    setStep({ kind: "connecting" });
    void (async () => {
      const keys = await cloud.keys("");
      if (!keys) {
        setStep({ kind: "failed", word: "lost", triesLeft: null });
        return;
      }
      identity.current = unhex(keys.identity);
      const label = cloud.group()?.own_name() || cloud.label();
      const joined = WasmMachineEnrol.join(cloud.server, code, identity.current, label, random(32));
      const opened = openChecked(cloud.server);
      if (!joined || !opened.ok) {
        joined?.free();
        setStep({ kind: "failed", word: "lost", triesLeft: null });
        return;
      }
      const joinedSlot = joined.slot();
      slot.current = joinedSlot;
      joined.count_wrong_before(wrongBySlot.current.get(joinedSlot) ?? 0);
      enrol.current = joined;
      const s = opened.socket;
      s.binaryType = "arraybuffer";
      socket.current = s;
      s.onopen = () => flush();
      s.onmessage = (event: MessageEvent) => {
        if (enrol.current) onEvents(enrol.current.receive(new Uint8Array(event.data as ArrayBuffer)));
      };
      s.onclose = () => {
        if (socket.current === s && enrol.current) onEvents(enrol.current.closed());
      };
    })();
  };

  const pair = () => {
    const e = enrol.current;
    const id = identity.current;
    if (!cloud || !e || !id) return;
    setStep({ kind: "enrolling", name: name.current });
    void (async () => {
      // A signed-in device links the room to its account as a machine room on the founding
      // connection: the ticket goes first, the signed `Link{machine}` after the admission
      // (adrs.md §d.2.1; UX review S1: "Belongs to", the owner on the connector's console).
      const ticket = await ticketFor(cloud.server).catch(() => null);
      if (enrol.current !== e) return;
      found(e, id, ticket);
    })();
  };

  const found = (e: WasmMachineEnrol, id: Uint8Array, ticket: { frame: Uint8Array; account: Uint8Array } | null) => {
    if (!cloud) return;
    const label = cloud.group()?.own_name() || cloud.label();
    const r = e.pair(random(104), id, cloud.server, label, Date.now());
    const opened = openChecked(cloud.server);
    if (!r || !opened.ok) {
      setStep({ kind: "failed", word: "lost", triesLeft: null });
      return;
    }
    if (ticket) r.link_to_account(ticket.account);
    room.current = r;
    const roomHex = e.room_hex();
    const genesisHex = e.genesis_hex();
    const s = opened.socket;
    s.binaryType = "arraybuffer";
    roomSocket.current = s;
    s.onopen = () => {
      if (ticket) s.send(new Uint8Array(ticket.frame));
      flushRoom();
    };
    s.onmessage = (event: MessageEvent) => {
      const current = room.current;
      if (!current) return;
      const events = JSON.parse(current.receive(new Uint8Array(event.data as ArrayBuffer), Date.now())) as { kind: string }[];
      flushRoom();
      if (events.some((ev) => ev.kind === "stored") && enrol.current) {
        onEvents(enrol.current.welcome());
        cloud.group()?.set_machine(roomHex, name.current, genesisHex, "[]");
        const done = name.current;
        close();
        wrongBySlot.current.clear();
        setStep({ kind: "code" });
        setDone(roomHex);
        onDone(roomHex, done);
      } else if (events.some((ev) => ev.kind === "refused")) {
        setStep({ kind: "failed", word: "refused", triesLeft: null });
      }
    };
    s.onclose = () => {
      if (roomSocket.current === s) setStep({ kind: "failed", word: "lost", triesLeft: null });
    };
  };

  const cancel = () => {
    if (enrol.current) onEvents(enrol.current.cancel());
    close();
    setStep({ kind: "code" });
  };

  const reset = () => {
    close();
    setStep({ kind: "code" });
  };

  return { step, connect, pair, cancel, reset, done };
}
