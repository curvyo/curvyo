// The key a connector form is read again under (`specs/0177` criterion 41).
import { useState } from "react";

import { nextSeed } from "@/lib/connectorDraft";

export function useSeedKey(machineId: string | null, unbound: boolean): number {
  const [seed, setSeed] = useState({ machineId, unbound, key: 0 });
  const next = nextSeed(seed, machineId, unbound);
  if (next !== seed) setSeed(next);
  return next.key;
}
