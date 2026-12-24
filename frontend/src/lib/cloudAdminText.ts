// The words of the cloud admin page, read from Rust (`curvyo-ui-core::cloud_admin_text`): the fixed
// texts as one object and the sentences that name an account, a count or a size. No sentence is
// written here.

import type { RefusalKey } from "@/lib/cloudAdminView";
import { cloud_admin_texts_json, devices_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface AdminTexts {
  title: string;
  back: string;
  accounts: string;
  findAccount: string;
  requests: string;
  loginAndQuotas: string;
  providersAndAdmins: string;
  providersTooltip: string;
  providers: string;
  admins: string;
  name: string;
  provider: string;
  created: string;
  lastSignIn: string;
  rooms: string;
  stored: string;
  quota: string;
  state: string;
  room: string;
  size: string;
  lastWrite: string;
  members: string;
  online: string;
  alsoUsedBy: string;
  connector: string;
  time: string;
  reference: string;
  reason: string;
  id: string;
  issuer: string;
  filters: string;
  named: string;
  disabled: string;
  admin: string;
  ready: string;
  cannotBeReached: string;
  dash: string;
  disable: string;
  enable: string;
  delete: string;
  allow: string;
  allowed: string;
  cancel: string;
  disabling: string;
  deleting: string;
  deletingWord: string;
  countingRooms: string;
  loginRequired: string;
  requireLogin: string;
  gracePeriod: string;
  days: string;
  graceEnds: string;
  graceEnded: string;
  createOnFirstLogin: string;
  createTooltip: string;
  roomQuota: string;
  totalQuota: string;
  gb: string;
  freshSignIn: string;
  rightsEnded: string;
  noRefused: string;
  accountLimit: string;
  filterReason: string;
  ownReason: string;
  enterSize: string;
  sizeTooSmall: string;
  enterDate: string;
  datePast: string;
  enterDays: string;
  noProvider: string;
  noHttps: string;
  storeFailed: string;
  failed: string;
  unknownAccount: string;
}

let cached: AdminTexts | null = null;

export function adminTexts(): AdminTexts {
  cached ??= JSON.parse(cloud_admin_texts_json()) as AdminTexts;
  return cached;
}

/** The text of a refusal key (`lib/cloudAdminView.ts`). */
export function refusalText(key: RefusalKey): string {
  if (key === "notConnected") {
    return devices_text("not-connected");
  }
  return key === "ownAccount" ? adminTexts().ownReason : adminTexts()[key];
}
