// A labelled text field of the Share tab that commits on Enter or blur (`specs/0092` UX notes
// §2.1).

import { type ReactNode, useId, useState } from "react";

import { FIELD } from "@/components/panel/devicesUi";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";

export /** A labelled text field that commits on Enter or when it loses focus, Escape restores. */
function SettingField({
  label,
  value,
  placeholder,
  onCommit,
  readOnly = false,
  mono = false,
  autoFocus = false,
  standing = "",
  title,
  below = null,
}: {
  label: string;
  value: string;
  placeholder?: string;
  onCommit: (text: string) => string;
  readOnly?: boolean;
  mono?: boolean;
  autoFocus?: boolean;
  /** A refusal that stands from the start (a stored value the rule no longer allows); a commit's
   * own refusal replaces it. */
  standing?: string;
  /** The full text as the field's tooltip, when it shows a shorter form of it. */
  title?: string;
  /** Under the field, in place of the refusal line while there is none. */
  below?: ReactNode;
}) {
  const [text, setText] = useState(value);
  const [message, setMessage] = useState("");
  const id = useId();
  const shown = message || standing;
  const commit = () => {
    if (text === value) {
      setMessage("");
      return;
    }
    const refusal = onCommit(text);
    setMessage(refusal);
  };
  return (
    <>
      <div className="flex flex-col gap-1">
        <label htmlFor={id} className="text-xs text-[var(--toolbar-icon)]">
          {label}
        </label>
        <Tooltip content={title} side="left">
        <input
          id={id}
          className={`${FIELD} ${mono ? "font-mono text-xs" : ""}`}
          value={text}
          placeholder={placeholder}
          readOnly={readOnly}
          autoFocus={autoFocus}
          aria-invalid={shown !== ""}
          aria-describedby={shown ? `${id}-message` : undefined}
          onChange={(event) => setText(event.target.value)}
          onBlur={() => !readOnly && commit()}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              commit();
            } else if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              setText(value);
              setMessage("");
            }
          }}
        />
        </Tooltip>
        {shown ? <AlertLine id={`${id}-message`}>{shown}</AlertLine> : null}
      </div>
      {shown ? null : below}
    </>
  );
}
