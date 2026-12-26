import { CircleAlert } from "lucide-react";

/**
 * The sentence under a field of a moved machine for its write (`specs/bkdk` ux-notes 2.4): the
 * connector's refusal in the field's refusal look, or the 3 s alert ("Changed by another owner",
 * "Not saved: Connection lost"). `text` is `useWriteAlert`'s; `null` draws nothing.
 */
export function WriteAlertLine({ text, refusal, id }: { text: string | null; refusal: boolean; id?: string }) {
  if (text === null) return null;
  return (
    <p
      id={id}
      role={refusal ? undefined : "alert"}
      className={`mt-1 flex items-start gap-1 text-xs ${refusal ? "text-[var(--field-invalid)]" : "text-[var(--destructive)]"}`}
    >
      <CircleAlert size={12} aria-hidden className="mt-0.5 shrink-0" />
      {text}
    </p>
  );
}
