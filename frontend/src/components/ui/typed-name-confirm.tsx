import { type LucideIcon, X } from "lucide-react";
import { type ReactNode, type Ref, useEffect, useId, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { TextField } from "@/components/ui/text-field";
import { enabledSince, firstSentence, nameMatches, typedActAllowed } from "@/lib/accountDelete";
import { ignoredKey } from "@/lib/sendArm";

interface TypedNameConfirmProps {
  /** The sentence, in Rust: it names the act and what it costs; its first sentence is also the group's name (the rest is read once, as the paragraph). */
  sentence: string;
  /** Between the sentence and the field: the room table of the admin's Delete. */
  children?: ReactNode;
  /** The field's label ("Type marc to delete"), in Rust. */
  label: string;
  /** The greyed action's reason ("Type marc to delete."), in Rust. */
  reason: string;
  /** The name as the person sees it: the field must equal it, after trimming. */
  name: string;
  actionLabel: string;
  actionIcon: LucideIcon;
  cancelLabel: string;
  /** The act runs (the action's busy look; the field and Cancel stay). */
  busy?: boolean;
  onCancel: () => void;
  onAct: () => void;
  /** The group's class (the admin's inline form frame, or the panel's column). */
  className?: string;
  actionRef?: Ref<HTMLButtonElement>;
}

/**
 * The typed-name variant of the Inline confirm (`docs/ui-elements.md` §3, ux-notes 15.8): the
 * destructive confirm with a text field between the sentence and the buttons. The field takes
 * the focus because typing is the first act; the action is `aria-disabled` (a Tab stop with its
 * reason) until the trimmed field equals the name, ignores presses for 400 ms from the moment it
 * became enabled and a held key; Enter in the field acts only then; Escape and Cancel close it.
 */
export function TypedNameConfirm({
  sentence,
  children,
  label,
  reason,
  name,
  actionLabel,
  actionIcon,
  cancelLabel,
  busy = false,
  onCancel,
  onAct,
  className = "flex flex-col gap-2",
  actionRef,
}: TypedNameConfirmProps) {
  const [typed, setTyped] = useState("");
  const first = firstSentence(sentence);
  const nameId = useId();
  const field = useRef<HTMLInputElement>(null);
  const since = useRef<number | null>(null);
  const matches = nameMatches(typed, name);
  useEffect(() => {
    field.current?.focus();
  }, []);
  const act = () => {
    if (!busy && typedActAllowed(since.current, performance.now())) {
      onAct();
    }
  };
  return (
    <div
      role="group"
      aria-labelledby={nameId}
      className={className}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onCancel();
        }
      }}
    >
      {/* The group is named by its first sentence, which the paragraph leaves out of the tree: a
          screen reader says it once, as the name (UX review b4b second pass, minor 7). */}
      <p className="text-xs leading-4 text-[var(--toolbar-icon)]">
        <span id={nameId} aria-hidden="true">
          {first}
        </span>
        {sentence.slice(first.length)}
      </p>
      {children}
      <label className="flex flex-col gap-1 text-xs text-[var(--panel-muted-fg)]">
        {label}
        <TextField
          inputRef={field}
          value={typed}
          autoComplete="off"
          spellCheck={false}
          dir="auto"
          className="pointer-coarse:h-9"
          aria-describedby={undefined}
          onChange={(event) => {
            const text = event.target.value;
            since.current = enabledSince(since.current, nameMatches(text, name), performance.now());
            setTyped(text);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              act();
            }
          }}
        />
      </label>
      <div className="flex flex-wrap gap-2">
        <Button icon={X} className="w-[76px]" onClick={onCancel}>
          {cancelLabel}
        </Button>
        <Button
          variant="destructive"
          icon={actionIcon}
          ref={actionRef}
          busy={busy}
          aria-disabled={!matches || undefined}
          aria-description={matches ? undefined : reason}
          tooltip={matches ? undefined : reason}
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) {
              event.preventDefault();
            }
          }}
          onClick={act}
        >
          {actionLabel}
        </Button>
      </div>
    </div>
  );
}
