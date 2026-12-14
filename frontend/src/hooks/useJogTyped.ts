// What the Jog tab remembers on this computer, per profile: the typed step and speed (`specs/3q0n`
// ADR 3yy1 decision 6). Not in the project, not synced; a storage that is blocked or empty means
// "1 mm at 1,000 mm/min".
import { useState } from "react";

import { type TypedValues, readTyped, writeTyped } from "@/lib/jog";

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** The remembered values of `profileId`'s pad and a setter that remembers the new ones. */
export function useJogTyped(profileId: string): [TypedValues, (values: TypedValues) => void] {
  const [values, set] = useState<TypedValues>(() => readTyped(storage(), profileId));
  return [
    values,
    (next) => {
      set(next);
      writeTyped(storage(), profileId, next);
    },
  ];
}
