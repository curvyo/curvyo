// The wasm side of "Connect to a Curvyo cloud": the fixed words and the transport rule, read from
// Rust (`curvyo-ui-core`'s `cloud_find_text`, `curvyo-sync-core`'s rule). Only wiring: the logic
// is `cloudFind.ts`.

import type { ConnectWords, FindRule, FindTexts } from "@/lib/cloudFind";
import {
  check_server_address,
  cloud_elsewhere,
  cloud_find_cannot_reach,
  cloud_find_confirm_name,
  cloud_find_not_a_cloud,
  cloud_find_texts_json,
  normalize_server_address,
  server_shown,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

const EMPTY: FindTexts = {
  button: "",
  list: "",
  searching: "",
  noneFound: "",
  unavailable: "",
  cancel: "",
  connect: "",
  connecting: "",
  plainRow: "",
  plainRowShort: "",
};

let texts: FindTexts | null = null;
/** The fixed words from Rust; empty strings before the wasm module is ready. */
export function findTexts(): FindTexts {
  try {
    texts ??= JSON.parse(cloud_find_texts_json()) as FindTexts;
  } catch {
    return EMPTY;
  }
  return texts;
}

/** The rule and the shown form as the wasm module answers them. */
export const findRule: FindRule = {
  normalize: normalize_server_address,
  refusal: check_server_address,
  shown: server_shown,
};

/** The sentences that name an address, from Rust. */
export const connectWords: ConnectWords = {
  cannotReach: cloud_find_cannot_reach,
  notACloud: cloud_find_not_a_cloud,
  elsewhere: cloud_elsewhere,
};

/** "Connect to Workshop". */
export function confirmName(name: string): string {
  return cloud_find_confirm_name(name);
}
