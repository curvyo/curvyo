// The pin of each enrolled machine room (`specs/yccg-cloud` adrs.md §d.7 A1, note "carried heads"):
// the room's genesis and the member-list heads the group carries in the devices list (the union of
// every group device's slot). No wasm and no React import: the glue's write is passed in, so the
// tests drive it with a stand-in.

/** One `machines` entry's pin as the devices list gives it. */
export interface PinSource {
  room: string;
  genesis?: string | null;
  heads?: string[];
}

export interface MachinePins {
  /** The group's `machines` map changed: the pins are the entries' (a removed room's is gone). */
  set(machines: PinSource[]): void;
  /** The pinned genesis of `room` (64 hex), "" for an entry without one. */
  genesis(room: string): string;
  /** The heads a served list must hold, as the JSON array `WasmMachineRoom.connect` takes. */
  headsJson(room: string): string;
  /** A verified channel's heads: handed to this device's slot (the glue writes only a changed set), then part of the pin. */
  onHeads(room: string, heads: string[]): void;
}

/** `write(room, headsJson)` stores this device's slot of the devices list (the glue's
 * `set_machine_heads`; it writes nothing for an unchanged set); `null` outside a group. */
export function createMachinePins(write: () => ((room: string, headsJson: string) => unknown) | null): MachinePins {
  const pins = new Map<string, { genesis: string; heads: string[] }>();
  return {
    set(machines) {
      pins.clear();
      for (const m of machines) pins.set(m.room, { genesis: m.genesis ?? "", heads: [...(m.heads ?? [])].sort() });
    },
    genesis: (room) => pins.get(room)?.genesis ?? "",
    headsJson: (room) => JSON.stringify(pins.get(room)?.heads ?? []),
    onHeads(room, heads) {
      const pin = pins.get(room);
      if (!pin || heads.length === 0) return;
      // The devices list takes a moment to say it back: the next dial of this session starts from
      // these heads at once. A failed write loses nothing but the share with the group; it never
      // reaches the channel, which keeps running.
      pin.heads = [...new Set([...pin.heads, ...heads])].sort();
      try {
        write()?.(room, JSON.stringify([...heads].sort()));
      } catch {
        // The slot stays as it was; the heads return at the next verified channel.
      }
    },
  };
}
