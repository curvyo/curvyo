// The recovery code field (`specs/yccg-cloud/ux-notes.md` 17.5): two lines high, mono, regrouped
// as the person types with the caret kept where they type, Enter acts and never breaks a line,
// and the one line under it. Restore and step 2 of Make use it alike.

import { type RefObject, useId, useLayoutEffect, useRef } from "react";

import { CODE_FIELD, MUTED } from "@/components/panel/devicesUi";

export function RecoveryCodeField({
  label,
  text,
  caret,
  line,
  invalid,
  readOnly,
  onText,
  onEnter,
  fieldRef,
}: {
  label: string;
  text: string;
  /** Where the caret goes after the last change (UTF-16 units). */
  caret: number;
  /** The line under the field, `""` when none. */
  line: string;
  invalid: boolean;
  readOnly: boolean;
  onText: (text: string, caret: number) => void;
  onEnter: () => void;
  fieldRef?: RefObject<HTMLTextAreaElement | null>;
}) {
  const own = useRef<HTMLTextAreaElement | null>(null);
  const field = fieldRef ?? own;
  const lineId = useId();
  // The regrouped text replaces the typed one: the caret goes back after the same characters.
  useLayoutEffect(() => {
    const element = field.current;
    if (element && document.activeElement === element) {
      element.setSelectionRange(caret, caret);
    }
  }, [field, text, caret]);
  return (
    <>
      <label className="flex flex-col gap-1">
        <span className="text-xs text-[var(--toolbar-icon)]">{label}</span>
        <textarea
          ref={field}
          autoFocus
          rows={2}
          autoComplete="off"
          spellCheck={false}
          autoCapitalize="characters"
          className={CODE_FIELD}
          value={text}
          readOnly={readOnly}
          aria-invalid={invalid}
          aria-describedby={line ? lineId : undefined}
          onChange={(event) => onText(event.target.value, event.target.selectionStart ?? event.target.value.length)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              onEnter();
            }
          }}
        />
      </label>
      {line ? (
        <p id={lineId} className={MUTED}>
          {line}
        </p>
      ) : null}
    </>
  );
}
