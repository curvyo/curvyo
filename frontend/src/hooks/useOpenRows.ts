// Which rows of the Connectors section are open, kept on this computer. A connector first seen with
// no machine or several starts open, every other one closed (`specs/0177` ux-notes 2).
import { useEffect, useRef, useState } from "react";

const OPEN_KEY = "curvyo.connector-rows-open";
const SEEN_KEY = "curvyo.connector-rows-seen";
function readKeys(store: string): Set<string> {
  try {
    return new Set(JSON.parse(window.localStorage.getItem(store) ?? "[]") as string[]);
  } catch {
    return new Set();
  }
}

function writeKeys(store: string, keys: Set<string>) {
  try {
    window.localStorage.setItem(store, JSON.stringify([...keys]));
  } catch {
    // A per-viewer convenience: nothing else depends on it.
  }
}

const readOpen = () => readKeys(OPEN_KEY);
export const writeOpen = (open: Set<string>) => writeKeys(OPEN_KEY, open);
const seenKeys = () => readKeys(SEEN_KEY);
const addSeen = (keys: readonly string[]) => writeKeys(SEEN_KEY, new Set([...seenKeys(), ...keys]));

/** The keys of the rows that are open, remembered; a connector listed for the first time with
 * several machines or none starts open, and it opens when it gets its second machine
 * (`specs/0177` ux-notes 2.2). */
export function useOpenRows(listed: readonly { key: string; count: number | null }[]) {
  const [open, setOpen] = useState(readOpen);
  const keep = (next: Set<string>) => {
    setOpen(next);
    writeOpen(next);
  };
  const fresh = listed.filter((c) => c.count !== null && c.count !== 1 && !seenKeys().has(c.key));
  const counts = useRef(new Map<string, number>());
  const unseen = listed.filter((c) => c.count !== null && !seenKeys().has(c.key)).map((c) => c.key);
  useEffect(() => {
    const grown = listed.filter((c) => counts.current.get(c.key) === 1 && (c.count ?? 0) > 1).map((c) => c.key);
    for (const c of listed) if (c.count !== null) counts.current.set(c.key, c.count);
    if (unseen.length > 0) addSeen(unseen);
    const due = [...fresh.map((c) => c.key), ...grown].filter((key) => !open.has(key));
    if (due.length > 0) keep(new Set([...open, ...due]));
  });
  const toggle = (key: string, next: boolean) => {
    const copy = new Set(open);
    if (next) copy.add(key);
    else copy.delete(key);
    keep(copy);
  };
  return { open, setOpen: keep, toggle };
}
