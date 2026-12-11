// The words of a page on a cloud's origin (`specs/yccg-cloud/ux-notes.md` 5.1 to 5.3), read from
// Rust, and the one line that stands where nothing of the cloud can work from this page.

import { type CloudPlace, elsewhereLink } from "@/lib/cloudOrigin";
import { viewShown } from "@/lib/relaySocket";
import { cloud_elsewhere, cloud_texts_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface CloudTexts {
  needsHttps: string;
  howToSetUpHttps: string;
  proxyGuideUrl: string;
  openItThere: string;
  copyAddress: string;
  copied: string;
}

let texts: CloudTexts | null = null;
/** The fixed texts from Rust; empty strings before the wasm module is ready. */
export function cloudTexts(): CloudTexts {
  try {
    texts ??= JSON.parse(cloud_texts_json()) as CloudTexts;
  } catch {
    return { needsHttps: "", howToSetUpHttps: "", proxyGuideUrl: "", openItThere: "", copyAddress: "", copied: "" };
  }
  return texts;
}

/** The line that takes the place of Add device and Restore with passkey. */
export interface CloudLine {
  text: string;
  /** The link's words and target, both "" when the line has no link. */
  link: string;
  href: string;
  /** The guide opens in a new tab; the cloud's own address in this one. */
  newTab: boolean;
}

/** The line for `place`, or `null`: the insecure context (ux-notes 5.2) or another public URL
 * (5.3). */
export function cloudLineOf(place: CloudPlace): CloudLine | null {
  if (place.kind === "insecure") {
    const t = cloudTexts();
    return { text: t.needsHttps, link: t.howToSetUpHttps, href: t.proxyGuideUrl, newTab: true };
  }
  if (place.kind === "elsewhere") {
    let text = "";
    try {
      text = cloud_elsewhere(viewShown(place.address));
    } catch {
      // The module is not ready yet: the next render has the words.
    }
    // The link is the checked origin of an `https` public URL, never the raw text; any other
    // address is named without a link.
    const href = elsewhereLink(place);
    return { text, link: href === "" ? "" : cloudTexts().openItThere, href, newTab: false };
  }
  return null;
}
