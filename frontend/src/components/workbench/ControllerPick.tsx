import { type ReactNode, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { TEXT_BUTTON } from "@/components/workbench/ConnectorProgramRows";
import { type Form, NO_PORTS, controllerValue, pickPort, portRows, typePort } from "@/lib/connectorLaunch";

/**
 * The Controller pick of the Start form and of another computer's setup form: the list, Detect
 * ports beside it and, after "Other port…", the field for a port that detection does not find.
 */
export function ControllerPick({
  form,
  onForm,
  ports,
  detect,
  detectButton,
}: {
  form: Form;
  onForm: (next: Form) => void;
  ports: string[];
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
            className={`${TEXT_BUTTON} w-full justify-between`}
            rows={portRows(ports, form)}
            emptyNote={ports.length === 0 ? NO_PORTS : undefined}
            onOpen={detect}
            onPick={(id) => {
              setTyping(id === "other");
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
          onCommit={(port) => {
            const next = typePort(form, port);
            if (next !== form) onForm(next);
          }}
          onClose={() => setTyping(false)}
          onReturnFocus={() => box.current?.querySelector<HTMLElement>('[data-pick-list="controller"]')?.focus()}
        />
      ) : null}
    </div>
  );
}

/** A free-text "Serial port" field; the committed text arrives trimmed. */
export function SerialPortField({
  shown,
  width,
  autoFocus = false,
  onCommit,
  onClose,
  onReturnFocus = () => {},
}: {
  shown: string;
  width: number;
  autoFocus?: boolean;
  onCommit: (port: string) => void;
  onClose?: () => void;
  onReturnFocus?: () => void;
}) {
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
        onCommit(port.trim());
        return "committed";
      }}
      onClose={onClose}
      messages={{}}
      onReturnFocus={onReturnFocus}
    />
  );
}
