import { type ReactNode, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { TEXT_BUTTON } from "@/components/workbench/ConnectorProgramRows";
import { type Form, type Issue, NO_PORTS, type UsedBy, controllerFull, controllerValue, pickPort, portRows, typePort } from "@/lib/connectorLaunch";

/**
 * The Controller pick of the Connector program form and of the add form: the list, Detect ports
 * beside it and, after "Other port…", the field for a port that detection does not find. A port
 * that another machine drives cannot be picked (`specs/0177` ux-notes 4.3).
 */
export function ControllerPick({
  form,
  onForm,
  ports,
  usedBy,
  onRefused,
  detect,
  detectButton,
}: {
  form: Form;
  onForm: (next: Form) => void;
  ports: string[];
  usedBy: UsedBy;
  /** Whether the typed port was refused, for the form's own button. */
  onRefused: (issue: Issue, refused: boolean) => void;
  detect: () => void;
  detectButton: ReactNode;
}) {
  const [typing, setTyping] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  return (
    <div ref={box} className="flex flex-col gap-1">
      <div className="flex items-start gap-1">
        <div className="w-[196px]">
          <InlinePickList
            name="controller"
            label={`Controller: ${controllerValue(form)}`}
            labelFull={`Controller: ${controllerFull(form)}`}
            cutStartAfter={form.controller === "serial" ? "Controller: " : undefined}
            className={`${TEXT_BUTTON} w-full justify-between`}
            rows={portRows(ports, form, usedBy)}
            emptyNote={ports.length === 0 ? NO_PORTS : undefined}
            onOpen={detect}
            onPick={(id) => {
              setTyping(id === "other");
              onRefused("used", false);
              if (id !== "other") onForm(pickPort(form, id));
            }}
          />
        </div>
        {detectButton}
      </div>
      {typing ? (
        <SerialPortField
          shown=""
          width={228}
          autoFocus
          usedBy={usedBy}
          onTaken={(taken) => onRefused("used", taken)}
          onCommit={(port) => {
            const next = typePort(form, port);
            if (next !== form) onForm(next);
          }}
          onClose={() => {
            onRefused("used", false);
            setTyping(false);
          }}
          onReturnFocus={() => box.current?.querySelector<HTMLElement>('[data-pick-list="controller"]')?.focus()}
        />
      ) : null}
    </div>
  );
}

/** A free-text "Serial port" field; the committed text arrives trimmed. A port of another machine
 * is refused in place. */
export function SerialPortField({
  shown,
  width,
  autoFocus = false,
  usedBy,
  onTaken,
  onCommit,
  onClose,
  onReturnFocus = () => {},
}: {
  shown: string;
  width: number;
  autoFocus?: boolean;
  usedBy?: UsedBy;
  onTaken?: (taken: boolean) => void;
  onCommit: (port: string) => void;
  onClose?: () => void;
  onReturnFocus?: () => void;
}) {
  const [refusal, setRefusal] = useState("");
  return (
    <EntryField
      label="Serial port"
      prefix="Serial port"
      shown={shown}
      mixed={false}
      width={width}
      align="left"
      inputMode="text"
      autoFocus={autoFocus}
      commitOnBlur
      onSubmit={(port) => {
        const used = usedBy?.port(port.trim()) ?? "";
        setRefusal(used);
        onTaken?.(used !== "");
        if (used !== "") return "invalid:used";
        onCommit(port.trim());
        return "committed";
      }}
      onClose={onClose}
      messages={{ used: refusal }}
      onReturnFocus={onReturnFocus}
    />
  );
}
