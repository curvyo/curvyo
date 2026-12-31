import { useContext, useEffect, useId, useRef, useState } from "react";

import { MessageInFlow } from "@/components/panel/entryMessage";
import { NumberField } from "@/components/ui/number-field";
import { ActionNotice } from "@/components/ui/notice";

export interface EntryFieldProps {
  /** The accessible name ("Stroke width, millimetres"). */
  label: string;
  /** The accessible description (a state line such as "From machine"); the invalid message wins. */
  description?: string;
  /** The committed value as text ("0.25", "#2F6FEE", "50"); ignored when mixed. */
  shown: string;
  /** The edited objects differ: empty, with the placeholder "Mixed". */
  mixed: boolean;
  /** The fixed unit inside the right edge ("mm", "%"), or none. */
  suffix?: string;
  /** Width in px. */
  width: number;
  /** The text shown while the field is empty and not mixed ("Solid, e.g. 6 4"). */
  placeholder?: string;
  /** Room kept free at the right for the suffix, px. Default 32 for a suffix of
   * two or more characters, 24 for one. */
  gutter?: number;
  /** Distance of the suffix from the right edge, px (6 by default). */
  suffixRight?: number;
  /** Takes focus when it mounts: the value field in its typing state. */
  autoFocus?: boolean;
  /** Replaces the shown text on mount and counts as an edit: the digit that
   * started typing. The caret goes to the end instead of selecting all. */
  initialText?: string;
  /** The field lost focus (Enter, Escape, a press elsewhere, a refused value
   * excepted): the value field leaves its typing state. */
  onClose?: () => void;
  /** The suffix is a 12 px word ("x width") instead of a 14 px unit. */
  smallSuffix?: boolean;
  /** The message chip hangs from the field's left edge instead of its right edge: for a field at the left of a narrow column. */
  messageFromLeft?: boolean;
  /** Hex fields are left-aligned, the number fields right-aligned. */
  align?: "left" | "right";
  /** Enter or Tab: `"committed"`, `"unchanged"`, `"pending"` (the commit waits for a connector's
   * answer: the typed text stays, see `keep`) or `"invalid:<code>"`. */
  onSubmit: (text: string) => string;
  /** The message of each `invalid:<code>`. */
  messages: Readonly<Record<string, string>>;
  /** After Enter or Escape: the keyboard goes back to the canvas. */
  onReturnFocus: () => void;
  /** After a committed Enter, in place of `onReturnFocus`: the form moves on to its next field
   * (`specs/0121` UX notes P14). */
  onEnter?: () => void;
  /** Marks the field as the panel's first focus target when it is the first
   * control. */
  firstFocus?: boolean;
  /** Leaving the field with edited text commits it, as Enter does (the
   * Document section's size fields, criterion 15); a refused value stays in
   * the field with its message. Otherwise leaving restores. */
  commitOnBlur?: boolean;
  /** The virtual keyboard a touch device shows: `decimal` for a plain number
   * (the Document size), `text` (the default) for hex and anything with text. */
  inputMode?: "text" | "decimal";
  /** The input element, for a control beside the field that moves focus here (the
   * double-click on a colour slider, `specs/0047-transform-polish/` criterion 23). */
  inputRef?: React.Ref<HTMLInputElement>;
  /** Up and Down step the typed text (Shift: by 10) and commit on key-up
   * (`specs/0028` ux-notes 12): returns the new text, `null` for none. */
  stepText?: (text: string, key: string, shift: boolean, ctrl: boolean) => string | null;
  /** A number field with a range (`specs/0141` UX notes §13): the input is a spin button that
   * reports its value and bounds to a screen reader. */
  range?: { now: number; min: number; max: number };
  /** A 12 px muted word inside the left edge ("Scan angle", `specs/0111` ux-notes 6.3); the
   * accessible name stays `label`. */
  prefix?: string;
  /** 13 px text instead of 14, for a field that must hold a nine-character hex in 84 px. */
  compact?: boolean;
  /** The placeholder is a value worked out from others, drawn in `--field-derived-fg` (an empty
   * head feed shows the machine's, `specs/qg91-machine-heads`). */
  derivedPlaceholder?: boolean;
  /** The field is marked invalid from outside (a refusal the form shows itself, such as a target
   * outside the travel); the field's own refusals work as before. */
  flagged?: boolean;
  /** The id of the line that says why the field is flagged; the input points at it. */
  flaggedBy?: string;
  /** A commit that went to a connector is on its way (`specs/bkdk` ux-notes 2.4): the field is
   * read-only and `aria-busy`, and keeps the typed text. */
  busy?: boolean;
  /** The typed text stays after a commit that answered `"pending"`, while this is true (the write
   * is on its way, was refused or another owner was first); it ends when this turns false, and
   * the field then shows the document's text again. */
  keep?: boolean;
}

/**
 * A typed field of the properties panel (`specs/0007-stroke-and-fill-styling`
 * criterion 36, `specs/0017-style-panel-rework` criteria 12, 30 and 42,
 * `docs/design-system.md`, "Number field"): the hex field, the dash pattern line,
 * the Document size fields. Nothing previews
 * while typing. Enter commits and returns focus to the canvas; Tab commits and
 * moves on; Escape or a press elsewhere restores the shown value and writes
 * nothing. Enter on text the maker did not touch writes nothing. A refused
 * value keeps focus, selects the text and shows a message chip below the field
 * (an overlay, so no row shifts) until the next keystroke. The rules are
 * Rust's; this holds the text, the caret and the invalid mark.
 */
export function EntryField({
  label,
  shown,
  mixed,
  suffix,
  width,
  placeholder,
  gutter,
  smallSuffix = false,
  messageFromLeft = false,
  suffixRight = 6,
  autoFocus = false,
  initialText,
  onClose,
  align = "right",
  onSubmit,
  messages,
  onReturnFocus,
  onEnter,
  firstFocus = false,
  commitOnBlur = false,
  inputMode = "text",
  inputRef,
  description,
  stepText,
  prefix,
  compact = false,
  range,
  derivedPlaceholder = false,
  flagged = false,
  flaggedBy,
  busy = false,
  keep = false,
}: EntryFieldProps) {
  const messageId = useId();
  const inFlow = useContext(MessageInFlow);
  const display = mixed ? "" : shown;
  const [text, setText] = useState(initialText ?? display);
  const [invalid, setInvalid] = useState<string | null>(null);
  const editing = useRef(autoFocus);
  const touched = useRef(initialText !== undefined);
  const input = useRef<HTMLInputElement>(null);
  const skipSelect = useRef(initialText !== undefined);
  const stepped = useRef(false);

  // Focus stolen right after the entry opened (the canvas takes it back after the press that
  // opened it, a re-render elsewhere) must not close it: refocus once in the first moments.
  const settling = useRef(autoFocus);
  useEffect(() => {
    if (!autoFocus) {
      return;
    }
    settling.current = true;
    input.current?.focus();
    const timer = window.setTimeout(() => {
      settling.current = false;
    }, 150);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // A commit that waits for a connector's answer keeps the typed text (`keep`).
  const kept = useRef(false);
  // Follow the document while the maker is not typing.
  useEffect(() => {
    if (!keep) kept.current = false;
    if (!editing.current && !kept.current) {
      setText(display);
      setInvalid(null);
    }
  }, [display, keep]);

  const restore = (force = false) => {
    editing.current = false;
    touched.current = false;
    if (force) kept.current = false;
    if (kept.current) return;
    setText(display);
    setInvalid(null);
  };

  /** What follows a commit that was not refused: a pending one keeps the typed text. */
  const committed = (outcome: string) => {
    kept.current = outcome === "pending";
  };

  /** Commits the typed text if it was touched. `true` when focus may leave. */
  const submit = (input: HTMLInputElement): boolean => {
    if (!touched.current) {
      return true;
    }
    const outcome = onSubmit(text);
    if (outcome.startsWith("invalid:")) {
      setInvalid(outcome.slice("invalid:".length));
      input.select();
      return false;
    }
    committed(outcome);
    editing.current = false;
    touched.current = false;
    return true;
  };

  const message = invalid ? (messages[invalid] ?? "Not a valid value") : null;

  const field = (
    <NumberField
        width={width}
        label={prefix}
        unit={mixed ? undefined : suffix}
        unitPx={gutter}
        unitRight={suffixRight}
        largeUnit={!smallSuffix}
        align={align}
        compact={compact}
        derivedPlaceholder={derivedPlaceholder}
        invalid={invalid !== null || flagged}
        readOnly={busy || undefined}
        aria-readonly={busy || undefined}
        aria-busy={busy || undefined}
        inputClassName="style-field"
        inputRef={(node) => {
          input.current = node;
          if (typeof inputRef === "function") {
            inputRef(node);
          } else if (inputRef) {
            inputRef.current = node;
          }
        }}
        inputMode={inputMode}
        aria-label={label}
        role={range ? "spinbutton" : undefined}
        aria-valuenow={range?.now}
        aria-valuemin={range?.min}
        aria-valuemax={range?.max}
        aria-describedby={invalid ? messageId : flagged ? flaggedBy : undefined}
        aria-description={invalid ? undefined : description}
        placeholder={mixed ? "Mixed" : placeholder}
        value={text}
        data-first-focus={firstFocus ? "" : undefined}
        onFocus={(event) => {
          editing.current = true;
          if (skipSelect.current) {
            skipSelect.current = false;
            const end = event.currentTarget.value.length;
            event.currentTarget.setSelectionRange(end, end);
          } else {
            event.currentTarget.select();
          }
        }}
        onChange={(event) => {
          kept.current = false;
          touched.current = true;
          setText(event.target.value);
          setInvalid(null);
        }}
        onBlur={() => {
          if (settling.current) {
            settling.current = false;
            input.current?.focus();
            return;
          }
          if (!(commitOnBlur && touched.current)) {
            restore();
            onClose?.();
            return;
          }
          const outcome = onSubmit(text);
          committed(outcome);
          editing.current = false;
          if (outcome.startsWith("invalid:")) {
            // The text stays, with its message, until the next keystroke.
            setInvalid(outcome.slice("invalid:".length));
          } else {
            // Committed or unchanged: the field shows the document's text
            // again (" 300 " on 300 mm becomes "300"), also when nothing
            // changed and so no new text arrives.
            restore();
            onClose?.();
          }
        }}
        onKeyUp={(event) => {
          if (stepped.current && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
            stepped.current = false;
            submit(event.currentTarget);
          }
        }}
        onKeyDown={(event) => {
          const stepper = stepText?.(text, event.key, event.shiftKey, event.ctrlKey || event.metaKey);
          if (stepper !== undefined && stepper !== null) {
            event.preventDefault();
            stepped.current = true;
            touched.current = true;
            setText(stepper);
            setInvalid(null);
          } else if (event.key === "Enter") {
            event.preventDefault();
            settling.current = false;
            if (submit(event.currentTarget)) {
              event.currentTarget.blur();
              if (onEnter) onEnter();
              else onReturnFocus();
            }
          } else if (event.key === "Tab") {
            // Tab commits and moves on; a refused value keeps focus.
            if (!submit(event.currentTarget)) {
              event.preventDefault();
            }
          } else if (event.key === "Escape") {
            event.preventDefault();
            settling.current = false;
            restore(true);
            event.currentTarget.blur();
            onReturnFocus();
          }
        }}
      >
      {message && !inFlow && (
        <ActionNotice
          refusal
          maxWidth={244}
          id={messageId}
          className={`absolute top-full ${messageFromLeft ? "left-0" : "right-0"} z-30 mt-1`}
        >
          {message}
        </ActionNotice>
      )}
    </NumberField>
  );
  if (!inFlow) return field;
  return (
    <div className="flex flex-col gap-1">
      {field}
      {message ? (
        <ActionNotice refusal maxWidth={228} id={messageId}>
          {message}
        </ActionNotice>
      ) : null}
    </div>
  );
}
