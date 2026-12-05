import { useEffect, useState } from "react";

import { STATUS_DELAY_MS } from "@/lib/nodeEditText";

/** The text for a screen-reader status region: follows `text` only after it has stayed the same for
 * 500 ms, so a drag does not announce every step (`0172` ux-notes 6.1). */
export function useDebouncedStatus(text: string): string {
  const [shown, setShown] = useState(text);
  useEffect(() => {
    const timer = window.setTimeout(() => setShown(text), STATUS_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [text]);
  return shown;
}
