// What the cloud's `/api/admin/*` answers mean (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10,
// `curvyo-sync-server/src/api_admin.rs`): one reader per shape, one for the status and error
// word of every call, and the request bodies. No words are here: every text is
// `curvyo-ui-core::cloud_admin_text`'s through `lib/cloudAdminText.ts`. Pure, so
// `tests/cloudAdmin.test.ts` covers it without a bundler.

import { noAnswer } from "./account.ts";

export const OVERVIEW_PATH = "/api/admin/overview";
export const ACCOUNTS_PATH = "/api/admin/accounts";
export const IDENTITIES_PATH = "/api/admin/identities";
export const SETTINGS_PATH = "/api/admin/settings";
export const ACCOUNT_PATH = "/api/admin/account";
export const ALLOW_PATH = "/api/admin/allow";

/** `GET /api/admin/rooms?account=<id>`. */
export function roomsPath(account: string): string {
  return `/api/admin/rooms?account=${encodeURIComponent(account)}`;
}

/** What one admin call came to. `ended`: the cloud answered 404, the admin window is gone (every
 * admin path is a path that does not exist for anybody else, criterion 37); `word`: the cloud's
 * own error word (`no-provider`, `day-in-the-past`, `store`, ...); `offline`: no answer. */
export type AdminResult<T> =
  | { kind: "ok"; value: T }
  | { kind: "ended" }
  | { kind: "word"; word: string }
  | { kind: "offline" };

function object(value: unknown): Record<string, unknown> | null {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : null;
}

/** Reads one answer: `read` turns the JSON body of a 200 into the value, or `null`. */
export function readCall<T>(status: number, text: string, read: (body: Record<string, unknown>) => T | null): AdminResult<T> {
  if (noAnswer(status, text)) {
    return { kind: "offline" };
  }
  if (status === 404) {
    return { kind: "ended" };
  }
  let body: Record<string, unknown> | null = null;
  try {
    body = object(JSON.parse(text));
  } catch {
    body = null;
  }
  if (status === 200) {
    const value = body === null ? null : read(body);
    return value === null ? { kind: "word", word: "unreadable" } : { kind: "ok", value };
  }
  const word = body !== null && typeof body.error === "string" ? body.error : "unreadable";
  return { kind: "word", word: status === 403 ? "forbidden" : word };
}

/** The settings of `GET /api/admin/overview` and of a settings answer. */
export interface Settings {
  roomQuota: number;
  totalQuota: number | null;
  login: "off" | "optional" | "required";
  graceDays: number;
  /** Unix seconds; `null` while no grace is set. */
  graceEnd: number | null;
  createOnFirstLogin: boolean;
}

export interface RoomCounts {
  total: number;
  unlinked: number;
  unlinkedBytes: number;
}

export interface ProviderRow {
  id: string;
  name: string;
  issuer: string;
  emailDomain: string;
  group: string;
  ready: boolean;
}

export interface AdminRow {
  provider: string;
  /** A subject, or `""` when the entry names a group. */
  subject: string;
  group: string;
}

export interface Overview {
  settings: Settings;
  /** The login in force: `off` only when the settings could not be applied. */
  effectiveLogin: string;
  offBecause: string | null;
  rooms: RoomCounts;
  providers: ProviderRow[];
  admins: AdminRow[];
}

function whole(value: unknown): number | null {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : null;
}

function readSettings(value: unknown): Settings | null {
  const s = object(value);
  if (s === null) {
    return null;
  }
  const roomQuota = whole(s.room_quota);
  const graceDays = whole(s.grace_days);
  const total = s.total_quota === null ? null : whole(s.total_quota);
  const end = s.grace_end === null ? null : whole(s.grace_end);
  const login = s.login;
  if (
    roomQuota === null ||
    graceDays === null ||
    (s.total_quota !== null && total === null) ||
    (s.grace_end !== null && end === null) ||
    (login !== "off" && login !== "optional" && login !== "required") ||
    typeof s.create_on_first_login !== "boolean"
  ) {
    return null;
  }
  return { roomQuota, totalQuota: total, login, graceDays, graceEnd: end, createOnFirstLogin: s.create_on_first_login };
}

function readCounts(value: unknown): RoomCounts | null {
  const c = object(value);
  if (c === null) {
    return null;
  }
  const total = whole(c.total);
  const unlinked = whole(c.unlinked);
  const unlinkedBytes = whole(c.unlinked_bytes);
  return total === null || unlinked === null || unlinkedBytes === null ? null : { total, unlinked, unlinkedBytes };
}

function text(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function readProviders(value: unknown): ProviderRow[] | null {
  if (!Array.isArray(value)) {
    return null;
  }
  const rows: ProviderRow[] = [];
  for (const entry of value) {
    const p = object(entry);
    const id = text(p?.id);
    const name = text(p?.name);
    const issuer = text(p?.issuer);
    if (p === null || id === null || name === null || issuer === null || typeof p.ready !== "boolean") {
      return null;
    }
    rows.push({ id, name, issuer, emailDomain: text(p.email_domain) ?? "", group: text(p.allow_group) ?? "", ready: p.ready });
  }
  return rows;
}

function readAdmins(value: unknown): AdminRow[] | null {
  if (!Array.isArray(value)) {
    return null;
  }
  const rows: AdminRow[] = [];
  for (const entry of value) {
    const a = object(entry);
    const provider = text(a?.provider);
    if (a === null || provider === null) {
      return null;
    }
    rows.push({ provider, subject: text(a.subject) ?? "", group: text(a.group) ?? "" });
  }
  return rows;
}

function readEffective(value: unknown): { login: string; offBecause: string | null } | null {
  const e = object(value);
  const login = text(e?.login);
  if (e === null || login === null) {
    return null;
  }
  return { login, offBecause: text(e.off_because) };
}

/** `GET /api/admin/overview`. */
export function readOverview(body: Record<string, unknown>): Overview | null {
  const settings = readSettings(body.settings);
  const effective = readEffective(body.effective_login);
  const rooms = readCounts(body.rooms);
  const providers = readProviders(body.providers);
  const admins = readAdmins(body.admins);
  if (settings === null || effective === null || rooms === null || providers === null || admins === null) {
    return null;
  }
  return { settings, effectiveLogin: effective.login, offBecause: effective.offBecause, rooms, providers, admins };
}

/** What a settings answer carries: the settings now, the login in force and the room counts the
 * Require login sentence reads. */
export interface SettingsAnswer {
  settings: Settings;
  effectiveLogin: string;
  offBecause: string | null;
  rooms: RoomCounts;
}

/** `POST /api/admin/settings` (200). */
export function readSettingsAnswer(body: Record<string, unknown>): SettingsAnswer | null {
  const settings = readSettings(body.settings);
  const effective = readEffective(body.effective_login);
  const rooms = readCounts(body.rooms);
  return settings === null || effective === null || rooms === null
    ? null
    : { settings, effectiveLogin: effective.login, offBecause: effective.offBecause, rooms };
}

export interface Account {
  id: string;
  name: string;
  /** The provider's name. */
  provider: string;
  /** `YYYY-MM-DD`. */
  created: string;
  lastSignIn: string;
  admin: boolean;
  /** The row of the admin who is looking: Disable and Delete are greyed on it. */
  own: boolean;
  rooms: number;
  bytes: number;
  quota: number | null;
  status: "enabled" | "disabled" | "deleting";
}

/** `GET /api/admin/accounts`. */
export function readAccounts(body: Record<string, unknown>): Account[] | null {
  if (!Array.isArray(body.accounts)) {
    return null;
  }
  const rows: Account[] = [];
  for (const entry of body.accounts) {
    const a = object(entry);
    const id = text(a?.account);
    const name = text(a?.name);
    const provider = text(a?.provider);
    const created = text(a?.created);
    const lastSignIn = text(a?.last_sign_in);
    const rooms = whole(a?.rooms);
    const bytes = whole(a?.bytes);
    const quota = a?.quota === null ? null : whole(a?.quota);
    const status = a?.status;
    if (
      a === null ||
      id === null ||
      name === null ||
      provider === null ||
      created === null ||
      lastSignIn === null ||
      rooms === null ||
      bytes === null ||
      (a.quota !== null && quota === null) ||
      typeof a.admin !== "boolean" ||
      typeof a.own !== "boolean" ||
      (status !== "enabled" && status !== "disabled" && status !== "deleting")
    ) {
      return null;
    }
    rows.push({ id, name, provider, created, lastSignIn, admin: a.admin, own: a.own, rooms, bytes, quota, status });
  }
  return rows;
}

/** One room of an account, as the disable warning lists it. */
export interface Room {
  /** The first 8 hex digits. */
  id: string;
  bytes: number;
  /** `YYYY-MM-DD`, `""` when unknown. */
  lastWrite: string;
  members: number;
  online: number;
  alsoUsedBy: string[];
  withoutAccount: number;
  /** A connector's room only (`specs/yccg-cloud` criterion 87): online since these Unix seconds,
   * or `"offline"`; absent for any other room. */
  connector?: number | "offline";
}

/** `GET /api/admin/rooms?account=`. */
export function readRooms(body: Record<string, unknown>): Room[] | null {
  if (!Array.isArray(body.rooms)) {
    return null;
  }
  const rooms: Room[] = [];
  for (const entry of body.rooms) {
    const r = object(entry);
    const id = text(r?.room);
    const bytes = whole(r?.bytes);
    const members = whole(r?.members);
    const online = whole(r?.online);
    const without = whole(r?.members_without_account);
    const names = r?.also_used_by;
    if (
      r === null ||
      id === null ||
      bytes === null ||
      members === null ||
      online === null ||
      without === null ||
      !Array.isArray(names) ||
      !names.every((n) => typeof n === "string")
    ) {
      return null;
    }
    const seen = r.connector;
    const connector =
      seen === "offline" ? ("offline" as const) : typeof seen === "object" && seen !== null ? whole((seen as Record<string, unknown>).online_since) : null;
    rooms.push({
      id,
      bytes,
      lastWrite: text(r.last_write) ?? "",
      members,
      online,
      alsoUsedBy: names as string[],
      withoutAccount: without,
      ...(connector === null ? {} : { connector }),
    });
  }
  return rooms;
}

/** One refused sign-in of the last 24 hours. */
export interface Refused {
  /** Unix seconds. */
  time: number;
  /** The provider's id. */
  provider: string;
  ref: string;
  reason: "no-account" | "email-domain" | "group" | "disabled" | "full";
  name: string;
}

const REASONS: readonly string[] = ["no-account", "email-domain", "group", "disabled", "full"];

/** `GET /api/admin/identities`. */
export function readIdentities(body: Record<string, unknown>): Refused[] | null {
  if (!Array.isArray(body.identities)) {
    return null;
  }
  const rows: Refused[] = [];
  for (const entry of body.identities) {
    const r = object(entry);
    const time = whole(r?.time);
    const provider = text(r?.provider);
    const ref = text(r?.ref);
    const reason = text(r?.reason);
    const name = text(r?.name);
    if (r === null || time === null || provider === null || ref === null || reason === null || name === null || !REASONS.includes(reason)) {
      return null;
    }
    rows.push({ time, provider, ref, reason: reason as Refused["reason"], name });
  }
  return rows;
}

/** An act that answers `{"ok":true}`: the value is the whole body. */
export function readOk(body: Record<string, unknown>): Record<string, unknown> | null {
  return body.ok === true ? body : null;
}

/** The body of `POST /api/admin/settings`. */
export function settingBody(key: string, value: string | number | boolean | null): string {
  return JSON.stringify({ key, value });
}

/** The body of `POST /api/admin/account`: disable, enable, a quota in bytes (`null` clears it) or
 * a deletion with the typed name. */
export type AccountAct =
  | { action: "disable" }
  | { action: "enable" }
  | { action: "quota"; quota: number | null }
  | { action: "delete"; name: string };

export function accountBody(account: string, act: AccountAct): string {
  return JSON.stringify({ account, ...act });
}

/** The body of `POST /api/admin/allow`. */
export function allowBody(ref: string): string {
  return JSON.stringify({ ref });
}

/** The admin right `/api/me` names: `active`, `renew` (older than 12 hours) or `none`. A signed-out
 * answer, a damaged one and the b1 `true` read as `none` or `active`. */
export type AdminWindow = "active" | "renew" | "none";

export function readAdminWindow(text: string): AdminWindow {
  try {
    const body = object(JSON.parse(text));
    if (body === null || body.signed_in !== true) {
      return "none";
    }
    const admin = body.admin;
    return admin === "active" || admin === true ? "active" : admin === "renew" ? "renew" : "none";
  } catch {
    return "none";
  }
}

/** The cloud's own name from `/.well-known/curvyo-cloud`, shown beside the page's heading; `""`
 * when the document says none. */
export function readCloudName(text: string): string {
  try {
    const body = object(JSON.parse(text));
    return typeof body?.name === "string" ? body.name : "";
  } catch {
    return "";
  }
}
