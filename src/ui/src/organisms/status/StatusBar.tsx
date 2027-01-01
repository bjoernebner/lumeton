import { useAssignFieldName } from '../group/assignSubject';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Button } from '../../atoms/Button';
import { FoldChevron } from '../../atoms/FoldChevron';
import { OutputLamp } from '../../atoms/OutputLamp';
import { Tooltip } from '../../atoms/Tooltip';
import { WarningMark } from '../../atoms/WarningMark';
import { useHoverTooltip } from '../../hooks/useHoverTooltip';
import { cx } from '../../lib/cx';
import { isDesktopApp } from '../../lib/desktopApp';
import { outputChipLamp, outputChipTooltip } from '../../lib/dmxOutput';
import { documentTitle } from '../../lib/documentTitle';
import { midiChipLamp, midiChipTooltip, midiMessagesReceived } from '../../lib/midiInput';
import { formatRemoteCode } from '../../lib/remoteCode';
import { formatPercent } from '../../lib/valueWidgets';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { useLogStore } from '../../state/log';
import { useStatusNote } from '../../state/statusNote';
import { fieldContentsOf, shownFieldContent } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';

/**
 * The contents of the field below the main view. A click opens or closes one. `log` shows a warning while it
 * has an error that was not seen yet.
 */
function FieldKeys() {
  const workspace = useUiStore((s) => s.workspace);
  const shown = useUiStore(shownFieldContent);
  const toggleField = useUiStore((s) => s.toggleField);
  const seenSeq = useUiStore((s) => s.logSeenSeq);
  const unseenError = useLogStore((s) =>
    s.entries.some((entry) => entry.kind === 'error' && entry.seq > seenSeq),
  );
  const holdsName = useAssignFieldName();
  return (
    <>
      {fieldContentsOf(workspace).map((content) => {
        const open = shown === content;
        const name = content === 'holds' ? holdsName : content;
        return (
          <Button
            key={content}
            className={cx('status-field-key', open && 'is-open')}
            expanded={open}
            title={open ? `Close ${name}` : `Open ${name}`}
            onClick={() => toggleField(content)}
          >
            {content === 'log' && unseenError ? (
              <WarningMark title="Errors in the log" />
            ) : (
              <FoldChevron direction={open ? 'down' : 'up'} />
            )}
            {name}
          </Button>
        );
      })}
    </>
  );
}

/** A lamp or a warning with a name; the tooltip has the details. An `inert` chip cannot be clicked. */
function StatusChip({
  title,
  label,
  inert = false,
  onClick,
  children,
}: {
  title: string;
  label: string;
  inert?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  const tooltip = useHoverTooltip(inert);
  if (!inert) {
    return (
      <Button className="output-lamp-button" title={title} label={label} onClick={onClick}>
        {children}
      </Button>
    );
  }
  return (
    <span className="output-lamp-button is-inert" aria-label={label} {...tooltip.handlers}>
      {children}
      {tooltip.anchor && <Tooltip anchor={tooltip.anchor} text={title} />}
    </span>
  );
}

/** The worst state of all outputs for the universes of the stage. A click opens the settings. */
function OutputLampButton() {
  const outputs = useLiveStore((s) => s.dmxOutputs);
  const universes = useActiveStage().universes;
  const openSettings = useUiStore((s) => s.openSettings);
  return (
    <StatusChip
      title={outputChipTooltip(outputs, universes)}
      label="DMX output"
      onClick={() => openSettings('dmx')}
    >
      <OutputLamp {...outputChipLamp(outputs)} />
    </StatusChip>
  );
}

/**
 * The state of the program control input. It flashes on data from every input in use. A click opens the
 * settings.
 */
function MidiLampButton() {
  const status = useLiveStore((s) => s.programControlInput);
  const programControl = useEngineStore((s) => s.session.prefs.programControl);
  const dawInput = useEngineStore((s) => s.session.prefs.dawInput);
  const received = useLiveStore((s) =>
    midiMessagesReceived([
      { input: programControl.input, status: s.programControlInput },
      { input: dawInput, status: s.dawInput },
      ...s.controllerInputs,
    ]),
  );
  const openSettings = useUiStore((s) => s.openSettings);
  return (
    <StatusChip
      title={midiChipTooltip(programControl, status)}
      label="MIDI input"
      onClick={() => openSettings('midi')}
    >
      <OutputLamp {...midiChipLamp(status, received)} />
    </StatusChip>
  );
}

/**
 * The address for browsers on other devices, null without a network. A browser shows the address it uses
 * itself.
 */
function useRemoteAddress(): string | null {
  const [address, setAddress] = useState<string | null>(null);
  useEffect(() => window.lumetonDesktop?.onRemoteAddress(setAddress), []);
  return isDesktopApp ? address : `http://${window.location.host}`;
}

function remoteChipTooltip(code: string | null, address: string | null): string {
  if (code === null) return 'Remote access off';
  const parts = ['Remote access on', address, `code ${formatRemoteCode(code)}`];
  return parts.filter((part) => part !== null).join(' · ');
}

/** A click opens the menu with the checkbox, which only the desktop app has. */
function RemoteChip() {
  const code = useEngineStore((s) => s.session.remoteCode);
  const address = useRemoteAddress();
  const lamp = useRef<HTMLSpanElement>(null);
  const openMenu = () => {
    const chip = lamp.current?.closest('.output-lamp-button')?.getBoundingClientRect();
    if (chip) window.lumetonDesktop?.popupRemoteAccessMenu(chip.left, chip.top);
  };
  return (
    <StatusChip
      title={remoteChipTooltip(code, address)}
      label="Remote access"
      inert={!isDesktopApp}
      onClick={openMenu}
    >
      <span ref={lamp}>
        <OutputLamp tone={code === null ? 'quiet' : 'live'} word="remote" />
      </span>
    </StatusChip>
  );
}

/** Only while the light comes too late. A click opens the settings with the tick rate. */
function EngineBehindChip() {
  const reason = useLiveStore((s) => s.engineBehind);
  const openSettings = useUiStore((s) => s.openSettings);
  if (reason === null) return null;
  return (
    <StatusChip title={reason} label="Engine behind" onClick={() => openSettings('dmx')}>
      <span className="status-engine-behind">
        <WarningMark />
        engine behind
      </span>
    </StatusChip>
  );
}

/** 0 to 1, null until it is measured. */
function useCpuLoad(): number | null {
  const [load, setLoad] = useState<number | null>(null);
  useEffect(() => window.lumetonDesktop?.onCpuLoad(setLoad), []);
  return load;
}

/** No warning even at full load, which is fine as long as the engine keeps up. */
function CpuLoad({ tickHz }: { tickHz: number }) {
  const load = useCpuLoad();
  const figure = load === null ? '' : formatPercent(load * 100);
  return (
    <span
      className="status-item"
      title={`CPU load of the whole computer · engine ${Math.round(tickHz)} Hz`}
    >
      cpu
      <span className="status-cpu-bar" aria-hidden>
        <span className="status-cpu-bar-fill" style={{ width: figure }} />
      </span>
      <span className="status-cpu-figure mono">{figure}</span>
    </span>
  );
}

/** For a browser, which cannot measure the computer that runs Lumeton. */
function EngineRate({ tickHz }: { tickHz: number }) {
  return (
    <span className="status-item" title="Engine tick rate">
      engine{' '}
      <span className="mono">
        {Math.round(tickHz)}
        <span className="figure-word">Hz</span>
      </span>
    </span>
  );
}

function StatusNote() {
  const text = useStatusNote((s) => s.text);
  if (!text) return null;
  return (
    <span className="status-note shortens" role="status" title={text}>
      {text}
    </span>
  );
}

export function StatusBar() {
  const tickHz = useLiveStore((s) => s.tickHz);
  const path = useEngineStore((s) => s.session.path);
  const dirty = useEngineStore((s) => s.session.dirty);
  const where = path ?? 'Not saved to a file yet';
  return (
    <footer className="status-bar">
      <FieldKeys />
      <StatusNote />
      <span className="status-spacer" />
      <EngineBehindChip />
      <span className="status-item shortens" title={where}>
        <span className="status-document-name shortens">{documentTitle(path)}</span>
        <span className="status-document-state">{dirty ? 'unsaved' : 'saved'}</span>
      </span>
      {isDesktopApp ? <CpuLoad tickHz={tickHz} /> : <EngineRate tickHz={tickHz} />}
      <RemoteChip />
      <MidiLampButton />
      <OutputLampButton />
    </footer>
  );
}
