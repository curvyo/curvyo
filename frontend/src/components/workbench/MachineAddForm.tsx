/**
 * The form of a connector's new machine (`specs/0177` ux-notes 4.2), in the place of the Machine
 * button or under a profile's Machine pick: its name, what it is and what drives it.
 */
import { Plus, RefreshCw, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { MessageInFlow } from "@/components/panel/entryMessage";
import { Button } from "@/components/ui/button";
import { ControllerPick } from "@/components/workbench/ControllerPick";
import { RowFailure } from "@/components/workbench/ConnectorMachineList";
import { BaudRow, MachineKindRow, NetworkRows } from "@/components/workbench/ConnectorProgramRows";
import { GLYPH } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { editFailure } from "@/hooks/useMachineListEdit";
import { DEFAULT_FORM, type Form, type Issue, type MachineKind, hostOf, issueOf, startCause } from "@/lib/connectorLaunch";
import { type ConnectorPlace, editList, readDevices } from "@/lib/connectorListEdit";
import type { DeviceOffer, ListedMachine } from "@/lib/connectorSetup";
import { usedByOf } from "@/lib/connectorUsedBy";
import { connector_machine_free_name, connector_machine_name_fault } from "@/wasm-bindings/curvyo_editor_wasm.js";

export function MachineAddForm({
  place,
  names,
  wanted = "",
  kind = "beam",
  boxed = false,
  onAdded,
  onCancel,
}: {
  place: ConnectorPlace;
  /** The names the connector's machines have. */
  names: readonly string[];
  /** The name the machine should get: the profile's. */
  wanted?: string;
  kind?: MachineKind;
  /** In the Connectors section the form stands on its own ground. */
  boxed?: boolean;
  onAdded: (id: string | null, machines: ListedMachine[] | null) => void;
  onCancel: () => void;
}) {
  const others = JSON.stringify(names);
  const [name, setName] = useState(() => connector_machine_free_name(wanted, others));
  const [nameRefusal, setNameRefusal] = useState("");
  const [form, setForm] = useState<Form>({ ...DEFAULT_FORM, machineKind: kind });
  const [refused, setRefusedKeys] = useState<ReadonlySet<Issue>>(new Set());
  const [devices, setDevices] = useState<DeviceOffer>({ ports: [], taken: [] });
  const [detecting, setDetecting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const nameField = useRef<HTMLInputElement | null>(null);
  const usedBy = useMemo(() => usedByOf(devices.taken, ""), [devices]);
  const setRefused = (issue: Issue, on: boolean) =>
    setRefusedKeys((old) => new Set(on ? [...old, issue] : [...old].filter((key) => key !== issue)));

  const live = useRef(true);
  const asked = useRef(place);
  asked.current = place;
  const detect = useCallback(() => {
    setDetecting(true);
    void readDevices(asked.current).then((answer) => {
      if (!live.current) return;
      setDetecting(false);
      if (answer.kind === "devices") setDevices({ ports: answer.ports, taken: answer.taken });
    });
  }, []);
  useEffect(() => {
    live.current = true;
    detect();
    return () => {
      live.current = false;
    };
  }, [detect]);

  const issue = nameRefusal !== "" ? "name" : ([...refused][0] ?? issueOf(form));
  const cause = issue === null ? null : startCause(issue);
  const add = () => {
    const settings = hostOf(form);
    if (cause !== null || settings === null || busy) return;
    setBusy(true);
    setFailure(null);
    void editList(place, { act: "add", name, settings }).then((answer) => {
      if (answer.kind === "edited") {
        onAdded(answer.added, answer.machines);
        return;
      }
      setBusy(false);
      setFailure(editFailure(answer));
    });
  };
  // Escape in a field with typed text gives that text back; anywhere else it is Cancel.
  const edited = useRef(false);
  const escapes = useRef(false);
  return (
    <div
      role="group"
      aria-label="Add machine"
      className={boxed ? "-ml-4 w-[244px] rounded-[8px] p-2" : "w-[228px]"}
      style={boxed ? { background: "var(--toolbar-bg)" } : undefined}
      onChangeCapture={() => (edited.current = true)}
      onBlurCapture={() => (edited.current = false)}
      onKeyDownCapture={() => (escapes.current = !edited.current)}
      onKeyDown={(event) => {
        // The keys of the rows around the form are not its own.
        event.stopPropagation();
        if (event.key === "Enter" || event.key === "Escape") edited.current = false;
        if (event.key === "Escape" && escapes.current && !busy) {
          event.preventDefault();
          onCancel();
        }
      }}
    >
      <MessageInFlow.Provider value>
      <div inert={busy || undefined} className="flex flex-col gap-1">
        <EntryField
          label="Machine name"
          prefix="Name"
          shown={name}
          mixed={false}
          width={228}
          align="left"
          inputMode="text"
          autoFocus
          commitOnBlur
          inputRef={nameField}
          onSubmit={(text) => {
            const wrong = connector_machine_name_fault(text, others);
            setNameRefusal(wrong);
            if (wrong !== "") return "invalid:name";
            setName(text);
            return text === name ? "unchanged" : "committed";
          }}
          onClose={() => setNameRefusal("")}
          messages={{ name: nameRefusal }}
          onReturnFocus={() => nameField.current?.focus()}
        />
        <MachineKindRow form={form} onForm={setForm} />
        <ControllerPick
          form={form}
          onForm={setForm}
          ports={devices.ports}
          usedBy={usedBy}
          onRefused={setRefused}
          detect={detect}
          detectButton={
            <SymbolButton name="Detect ports" enabled busy={detecting} onPress={detect}>
              <RefreshCw {...GLYPH} />
            </SymbolButton>
          }
        />
        {form.controller === "network" ? <NetworkRows form={form} onForm={setForm} onRefused={setRefused} usedBy={usedBy} /> : null}
        {form.controller === "serial" ? <BaudRow form={form} onForm={setForm} onRefused={setRefused} /> : null}
      </div>
      </MessageInFlow.Provider>
      <div className="mt-1 grid grid-cols-2 gap-2">
        <Button icon={X} size="bar" aria-disabled={busy || undefined} onClick={onCancel}>
          Cancel
        </Button>
        <Button
          variant="primary"
          icon={Plus}
          size="bar"
          busy={busy}
          aria-disabled={cause !== null || busy || undefined}
          aria-description={cause ?? undefined}
          tooltip={
            cause === null ? undefined : (
              <>
                <div>Add</div>
                <div className="text-muted-foreground">{cause}</div>
              </>
            )
          }
          onClick={add}
        >
          Add
        </Button>
      </div>
      {failure === null ? null : <RowFailure text={failure} />}
    </div>
  );
}
