// The Login and quotas section (`specs/yccg-cloud/ux-notes.md` 15.10, criteria 29 and 110): the
// Login required switch with its confirm (the room counts read when it opens, the grace period),
// the grace row, Create accounts at first sign-in and the quotas. The view switches only
// `optional` and `required`: off is the operator's command. Every sentence is Rust's.

import { ShieldCheck, UserPlus, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { FORM_BOX, HEADING, MUTED, SECTION } from "@/components/admin/adminUi";
import { QuotaFields } from "@/components/admin/QuotaFields";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { NumberField } from "@/components/ui/number-field";
import { TextField } from "@/components/ui/text-field";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import type { AdminApi } from "@/hooks/useCloudAdmin";
import { TYPED_GUARD_MS } from "@/lib/accountDelete";
import {
  OVERVIEW_PATH,
  type Overview,
  SETTINGS_PATH,
  readOverview,
  readSettingsAnswer,
  settingBody,
} from "@/lib/cloudAdmin";
import { adminTexts, refusalText } from "@/lib/cloudAdminText";
import { DEFAULT_GRACE_DAYS, editingAfter, graceEnded, isoDay, parseGraceDays, parseGraceEnd, refusalKey } from "@/lib/cloudAdminView";
import { ignoredKey } from "@/lib/sendArm";
import { cloud_admin_grace_tooltip, cloud_admin_login_tooltip, cloud_admin_require_confirm } from "@/wasm-bindings/curvyo_editor_wasm.js";

const TOGGLE = "admin-login-required";

/** The Inline confirm, start variant (accent): the sentence with the counts, the grace field,
 * Cancel (focused) and Require login (ignoring presses for 400 ms and a held key). */
function RequireConfirm({
  overview,
  busy,
  line,
  onCancel,
  onAct,
}: {
  overview: Overview;
  busy: boolean;
  line: string;
  onCancel: () => void;
  onAct: (days: string) => void;
}) {
  const text = adminTexts();
  const [days, setDays] = useState(String(overview.settings.graceDays || DEFAULT_GRACE_DAYS));
  const cancel = useRef<HTMLButtonElement>(null);
  const opened = useRef(Number.POSITIVE_INFINITY);
  useEffect(() => {
    opened.current = performance.now();
    cancel.current?.focus();
  }, []);
  const { unlinked, total } = overview.rooms;
  const sentence = cloud_admin_require_confirm(unlinked, total, parseGraceDays(days) ?? DEFAULT_GRACE_DAYS);
  return (
    <div
      role="group"
      aria-label={sentence}
      className={FORM_BOX}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onCancel();
        }
      }}
    >
      <p className="text-xs leading-4 text-[var(--toolbar-icon)]">{sentence}</p>
      <NumberField
        label={text.gracePeriod}
        unit={text.days}
        width={200}
        aria-label={text.gracePeriod}
        value={days}
        invalid={line !== ""}
        onChange={(event) => setDays(event.target.value)}
      />
      <div className="flex flex-wrap gap-2">
        <Button icon={X} ref={cancel} className="w-[118px]" onClick={onCancel}>
          {text.cancel}
        </Button>
        <Button
          variant="primary"
          icon={ShieldCheck}
          busy={busy}
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) {
              event.preventDefault();
            }
          }}
          onClick={() => {
            if (!busy && performance.now() - opened.current >= TYPED_GUARD_MS) {
              onAct(days);
            }
          }}
        >
          {text.requireLogin}
        </Button>
      </div>
      {line !== "" ? <AlertLine>{line}</AlertLine> : null}
    </div>
  );
}

/** The grace row: label, the date as typed (ISO), committed on Enter or blur. */
function GraceRow({ overview, send }: { overview: Overview; send: (day: string) => Promise<string> }) {
  const text = adminTexts();
  const end = overview.settings.graceEnd;
  const current = end === null ? "" : isoDay(end);
  const [value, setValue] = useState(current);
  const [typing, setTyping] = useState(false);
  const [line, setLine] = useState("");
  useEffect(() => {
    if (!typing) {
      setValue(current);
    }
  }, [current, typing]);
  const commit = async () => {
    if (value.trim() === current) {
      setTyping(editingAfter("same"));
      setValue(current);
      setLine("");
      return;
    }
    const day = parseGraceEnd(value);
    const refusal = day === null ? text.enterDate : await send(day);
    // A refusal stands beside what was typed (S6); Escape restores the stored day.
    setTyping(editingAfter(refusal === "" ? "saved" : "refused"));
    setLine(refusal);
  };
  const tooltip = cloud_admin_grace_tooltip(overview.rooms.unlinked);
  const ended = graceEnded(end, Date.now());
  return (
    <div className="flex flex-col gap-1">
      <label className={`flex flex-col gap-1 ${MUTED}`}>
        {ended ? text.graceEnded : text.graceEnds}
<Tooltip side="bottom" content={tooltip}>
                <TextField
          value={value}
          autoComplete="off"
          spellCheck={false}
          className="max-w-[160px]"
          aria-description={tooltip}
          invalid={line !== ""}
          onChange={(event) => {
            setTyping(true);
            setValue(event.target.value);
          }}
          onBlur={() => void commit()}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              void commit();
            } else if (event.key === "Escape" && line !== "") {
              event.preventDefault();
              setTyping(editingAfter("escape"));
              setLine("");
              setValue(current);
            }
          }}
        />
        </Tooltip>
      </label>
      {line !== "" ? <AlertLine>{line}</AlertLine> : null}
    </div>
  );
}

export function LoginSettings({ api }: { api: AdminApi }) {
  const text = adminTexts();
  const { overview, call, setOverview, say } = api;
  const [confirm, setConfirm] = useState<"closed" | "counting" | "open" | "working">("closed");
  const [line, setLine] = useState("");
  const [confirmLine, setConfirmLine] = useState("");
  const root = useRef<HTMLElement>(null);
  const wasConfirm = useRef(false);
  useEffect(() => {
    // Cancel, Escape and a done switch put the focus back on the switch.
    if (wasConfirm.current && confirm === "closed") {
      root.current?.querySelector<HTMLElement>(`[data-control="${TOGGLE}"]`)?.focus();
    }
    wasConfirm.current = confirm !== "closed";
  }, [confirm]);
  if (overview === null) {
    return (
      <section ref={root} aria-labelledby="admin-login" className={SECTION}>
        <h2 id="admin-login" tabIndex={-1} className={HEADING}>
          {text.loginAndQuotas}
        </h2>
      </section>
    );
  }
  const settings = overview.settings;
  const required = settings.login === "required";

  /** Writes one setting and takes the answer into the overview; returns the cloud's result. */
  const set = async (key: string, value: string | number | boolean | null) => {
    const result = await call(SETTINGS_PATH, readSettingsAnswer, settingBody(key, value));
    if (result.kind === "ok") {
      const answer = result.value;
      setOverview({ ...overview, settings: answer.settings, effectiveLogin: answer.effectiveLogin, offBecause: answer.offBecause, rooms: answer.rooms });
    }
    return result;
  };

  const open = async () => {
    setLine("");
    setConfirmLine("");
    setConfirm("counting");
    say(text.countingRooms);
    const fresh = await call(OVERVIEW_PATH, readOverview);
    say("");
    if (fresh.kind === "ok") {
      setOverview(fresh.value);
      setConfirm("open");
      return;
    }
    const key = refusalKey(fresh);
    setLine(key === null ? "" : refusalText(key));
    setConfirm("closed");
  };

  const requireLogin = async (daysText: string) => {
    const days = parseGraceDays(daysText);
    if (days === null) {
      setConfirmLine(text.enterDays);
      return;
    }
    setConfirm("working");
    setConfirmLine("");
    if (days !== settings.graceDays) {
      const first = await set("grace_days", days);
      if (first.kind !== "ok") {
        const key = refusalKey(first, "enterDays");
        setConfirmLine(key === null ? "" : refusalText(key));
        setConfirm("open");
        return;
      }
    }
    const result = await set("login", "required");
    if (result.kind === "ok") {
      setConfirm("closed");
      return;
    }
    // `no-provider` and `no-https` are reachable only when the configuration changed under a
    // running page: the refusal stands under the switch, as the confirm closes.
    const key = refusalKey(result);
    setLine(key === null ? "" : refusalText(key));
    setConfirm("closed");
  };

  const turnOff = async () => {
    setLine("");
    const result = await set("login", "optional");
    const key = refusalKey(result);
    setLine(key === null ? "" : refusalText(key));
  };

  const tooltip = cloud_admin_login_tooltip(required, settings.graceEnd ?? -1, graceEnded(settings.graceEnd, Date.now()));
  return (
    <section ref={root} aria-labelledby="admin-login" className={SECTION}>
      <h2 id="admin-login" tabIndex={-1} className={HEADING}>
        {text.loginAndQuotas}
      </h2>
      <div className="flex w-full max-w-[320px] flex-col gap-2">
        <ToggleButton
          label={text.loginRequired}
          icon={ShieldCheck}
          pressed={required}
          control={TOGGLE}
          tooltip={tooltip}
          extra={{ "aria-description": tooltip, ...(confirm === "counting" || confirm === "working" ? { "aria-disabled": "true" } : {}) }}
          onPressedChange={(next) => {
            if (next) {
              void open();
            } else {
              void turnOff();
            }
          }}
        />
        {confirm === "open" || confirm === "working" ? (
          <RequireConfirm
            overview={overview}
            busy={confirm === "working"}
            line={confirmLine}
            onCancel={() => setConfirm("closed")}
            onAct={(days) => void requireLogin(days)}
          />
        ) : null}
        {line !== "" ? <AlertLine>{line}</AlertLine> : null}
        {required ? (
          <GraceRow
            overview={overview}
            send={async (day) => {
              const result = await set("grace_end", day);
              const key = refusalKey(result, "enterDate");
              return key === null ? "" : refusalText(key);
            }}
          />
        ) : null}
        <ToggleButton
          label={text.createOnFirstLogin}
          icon={UserPlus}
          pressed={settings.createOnFirstLogin}
          tooltip={text.createTooltip}
          extra={{ "aria-description": text.createTooltip }}
          onPressedChange={(next) => void set("create_on_first_login", next)}
        />
      </div>
      <QuotaFields
        roomQuota={settings.roomQuota}
        totalQuota={settings.totalQuota}
        send={(key, quota) => set(key, quota)}
      />
    </section>
  );
}
