// Where the drafts for this computer's stopped connector are kept: the page's storage, so they
// survive a restart of the app (`specs/0177` UX notes 6.3).
import { type Drafts, NO_DRAFTS } from "@/lib/connectorDraft";

const DRAFTS_KEY = "curvyo.connector-launch.drafts";

export function readLocalDrafts(): Drafts {
  try {
    const kept = JSON.parse(window.localStorage.getItem(DRAFTS_KEY) ?? "null") as Partial<Drafts> | null;
    return { connector: kept?.connector ?? null, machines: kept?.machines ?? {} };
  } catch {
    return NO_DRAFTS;
  }
}

export function writeLocalDrafts(drafts: Drafts): void {
  try {
    window.localStorage.setItem(DRAFTS_KEY, JSON.stringify(drafts));
  } catch {
    /* The draft is a convenience; without storage the rows start from the file. */
  }
}
