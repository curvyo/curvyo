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
import { originStart } from "@/lib/desktopStart";
import { wasmReady } from "@/lib/editorSession";
import { relayCredentials } from "@/lib/relayCredentialState";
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
    const start = originStart(isTauri, window.isSecureContext);
    if (start === "desktop") {
      // The desktop's place is its Account block's (it holds the connections until the host
      // answered); ending the wait here let the first dial go out without a ticket.
      return undefined;
    }
    if (start === "off") {
      // No cloud origin, so no session: connections need not wait for one.
      relayCredentials.setPlace(false);
      return undefined;
    }
    let cancelled = false;
    void (async () => {
      await wasmReady();
      const own = originAddress(window.location, RULE);
      if (!asksWellKnown(isTauri, window.isSecureContext, own)) {
        relayCredentials.setPlace(false);
        return;
      }
      try {
        const response = await fetch(WELL_KNOWN_PATH, { cache: "no-store", credentials: "omit", redirect: "error" });
        const known = response.ok ? readWellKnown(await response.text()) : null;
        const placed = cloudPlace(isTauri, true, own, known, RULE);
        // Only the cloud's own origin has a session to ask; the account hook says whether it holds one.
        relayCredentials.setPlace(placed.kind === "cloud", placed.kind === "cloud" ? placed.address : "");
        if (!cancelled) {
          setPlace(placed);
        }
      } catch {
        // No answer: not a cloud's origin (a static host, the dev server).
        relayCredentials.setPlace(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);
  return place;
}
