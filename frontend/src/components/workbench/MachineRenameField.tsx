/**
 * The rename field of a connector's machine (`specs/0177` ux-notes 3.1): Enter and blur write a
 * name the connector takes, Escape cancels, a refused one stays with its reason.
 */
import { useEffect, useRef, useState } from "react";

import { RenameField } from "@/components/ui/rename-field";
import { ActionNotice } from "@/components/ui/notice";

export function MachineRenameField({ name, fault, onRename, onClose }: {
  name: string;
  /** What is wrong with a typed name, "" for nothing. */
  fault: (text: string) => string;
  onRename: (name: string) => void;
  /** `focus`: the name takes the focus back. */
  onClose: (focus: boolean) => void;
}) {
  const [text, setText] = useState(name);
  const [refusal, setRefusal] = useState("");
  const field = useRef<HTMLInputElement>(null);
  /** A closed field's own blur does nothing. */
  const closed = useRef(false);
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, []);
  const close = (focus: boolean) => {
    closed.current = true;
    onClose(focus);
  };
  const commit = (focus: boolean) => {
    if (closed.current) return;
    if (text === name) return close(focus);
    const wrong = fault(text);
    if (wrong !== "") return setRefusal(wrong);
    onRename(text);
    close(focus);
  };
  return (
    <span className="relative block w-[196px]">
      <RenameField
        inputRef={field}
        aria-label={`Name of ${name}`}
        value={text}
        invalid={refusal !== ""}
        className="w-full"
        onChange={(event) => {
          setText(event.target.value);
          setRefusal("");
        }}
        onBlur={() => commit(false)}
        onKeyDown={(event) => {
          // The list's and the tab's row keys are not the field's.
          event.stopPropagation();
          if (event.key !== "Enter" && event.key !== "Escape") return;
          event.preventDefault();
          if (event.key === "Enter") commit(true);
          else close(true);
        }}
      />
      {refusal === "" ? null : (
        <ActionNotice refusal maxWidth={228} className="absolute left-0 top-full z-30 mt-1">
          {refusal}
        </ActionNotice>
      )}
    </span>
  );
}
