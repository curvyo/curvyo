// The room quota and the total quota (`specs/yccg-cloud/ux-notes.md` 15.10): number fields in GB,
// committed on Enter or blur, the refusals of the account quota under them.

import { useEffect, useState } from "react";

import { AlertLine } from "@/components/ui/notice";
import { NumberField } from "@/components/ui/number-field";
import { adminTexts, refusalText } from "@/lib/cloudAdminText";
import { editingAfter, gbText, quotaCommit, refusalKey } from "@/lib/cloudAdminView";
import type { AdminResult } from "@/lib/cloudAdmin";

/** One quota field: `current` is the setting in bytes, `none` whether an empty field is allowed
 * (the total quota), `send` writes it and answers the cloud's result. */
function QuotaField({
  label,
  current,
  none,
  send,
}: {
  label: string;
  current: number | null;
  none: boolean;
  send: (quota: number | null) => Promise<AdminResult<unknown>>;
}) {
  const text = adminTexts();
  const [value, setValue] = useState(gbText(current));
  const [line, setLine] = useState("");
  const [typing, setTyping] = useState(false);
  useEffect(() => {
    if (!typing) {
      setValue(gbText(current));
    }
  }, [current, typing]);
  const commit = async () => {
    const step = quotaCommit(value, current, none);
    if (step.kind === "same") {
      setTyping(editingAfter("same"));
      setLine("");
      setValue(gbText(current));
      return;
    }
    if (step.kind === "error") {
      // The refusal stands beside what was typed, not beside the stored value (S6).
      setTyping(editingAfter("refused"));
      setLine(text[step.key]);
      return;
    }
    const result = await send(step.quota);
    const key = refusalKey(result, "enterSize");
    setTyping(editingAfter(key === null ? "saved" : "refused"));
    setLine(key === null ? "" : refusalText(key));
  };
  return (
    <div className="flex flex-col gap-1">
      <NumberField
        label={label}
        unit={text.gb}
        width={240}
        aria-label={label}
        value={value}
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
            setValue(gbText(current));
          }
        }}
      />
      {line !== "" ? <AlertLine>{line}</AlertLine> : null}
    </div>
  );
}

export function QuotaFields({
  roomQuota,
  totalQuota,
  send,
}: {
  roomQuota: number;
  totalQuota: number | null;
  send: (key: "room_quota" | "total_quota", quota: number | null) => Promise<AdminResult<unknown>>;
}) {
  const text = adminTexts();
  return (
    <div className="flex flex-col gap-2">
      <QuotaField label={text.roomQuota} current={roomQuota} none={false} send={(q) => send("room_quota", q)} />
      <QuotaField label={text.totalQuota} current={totalQuota} none send={(q) => send("total_quota", q)} />
    </div>
  );
}
