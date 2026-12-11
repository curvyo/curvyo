// The page's place on a Curvyo cloud (`specs/yccg-cloud` W3): asks the page's own origin for
// `/.well-known/curvyo-cloud` once, only where the transport rule accepts that origin (`https`,
// or `http` on this computer). A relative path: the page never asks another origin (criterion 3).

import { useEffect, useState } from "react";

import {
  type CloudPlace,
  NO_CLOUD,
  WELL_KNOWN_PATH,
  asksWellKnown,
  cloudPlace,
  originAddress,
  readWellKnown,
} from "@/lib/cloudOrigin";
import { wasmReady } from "@/lib/editorSession";
import { holdRelaySockets } from "@/lib/relaySocket";
import { isTauri } from "@/platform/host";
import { check_server_address, normalize_server_address } from "@/wasm-bindings/curvyo_editor_wasm.js";

const RULE = { normalize: normalize_server_address, refusal: check_server_address };

/** Where this page stands; `none` until the cloud answered, and for good off a cloud. */
export function useCloudOrigin(): CloudPlace {
  const [place, setPlace] = useState<CloudPlace>(() => {
    if (isTauri || typeof window === "undefined" || window.isSecureContext) {
      return NO_CLOUD;
    }
    // An insecure page is known at once: hold the sockets before any effect dials.
    holdRelaySockets(true);
    return { kind: "insecure" };
  });
  useEffect(() => {
    if (isTauri || !window.isSecureContext) {
      return undefined;
    }
    let cancelled = false;
    void (async () => {
      await wasmReady();
      const own = originAddress(window.location, RULE);
      if (!asksWellKnown(isTauri, window.isSecureContext, own)) {
        return;
      }
      try {
        const response = await fetch(WELL_KNOWN_PATH, { cache: "no-store", credentials: "omit", redirect: "error" });
        const known = response.ok ? readWellKnown(await response.text()) : null;
        if (!cancelled) {
          setPlace(cloudPlace(isTauri, true, own, known, RULE));
        }
      } catch {
        // No answer: not a cloud's origin (a static host, the dev server).
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);
  return place;
}
