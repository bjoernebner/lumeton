import { create } from 'zustand';
import {
  fixtureLabel,
  capabilityInstanceKind,
  capabilityInstanceLabel,
  capabilityNumber,
  fixtureTypeOf,
} from '../show/fixtureDisplay';
import { isDesktopApp } from '../lib/desktopApp';
import { libraryEntryNames } from '../lib/libraryTrees';
import { allFixtureTypes, allGroups, groupById } from '../show/showLookup';
import { controlParameters } from '../show/effectControls';
import { capabilityText } from '../show/fixtureParts';
import { isSceneGroup } from '../show/groupTypes';
import { markerLabel } from '../show/programMarkers';
import { trackClips } from '../show/trackClips';
import { connectedStores } from './connectedStores';
import type { EngineState } from './engineStore';

/** `edit` is an edit the UI did not send, e.g. a clip that does not fit the track. */
export type LogCategory =
  'engine' | 'edit' | 'protocol' | 'audio' | 'dmx' | 'midi' | 'link' | 'library' | 'desktop';

/** A `hint` comes from a command that worked (`ack.log`), or says why a gesture did nothing. */
export type LogKind = 'error' | 'hint';

export interface LogEntry {
  seq: number;
  time: string;
  category: LogCategory;
  kind: LogKind;
  message: string;
}

/** Older entries are dropped. */
const LOG_LIMIT = 500;

/** The newest entry is the last one. */
export const useLogStore = create<{ entries: readonly LogEntry[] }>(() => ({ entries: [] }));

type LogLine = Omit<LogEntry, 'seq'>;

/** Between the windows of the desktop app, which all show the same Log. A new window asks for it. */
type WindowMessage =
  { kind: 'line'; line: LogLine } | { kind: 'ask' } | { kind: 'answer'; lines: readonly LogLine[] };

/** Null in a browser, whose Log is its own. */
const otherWindows = isDesktopApp ? new BroadcastChannel('lumeton.log') : null;

// Every window hears every answer, so only one that still waits for its own takes it.
let waitingForAnswer = true;

if (otherWindows) {
  otherWindows.onmessage = ({ data }: MessageEvent<WindowMessage>) => {
    switch (data.kind) {
      case 'line':
        addLine(data.line);
        return;
      case 'ask':
        // The first window never gets an answer.
        waitingForAnswer = false;
        send({ kind: 'answer', lines: useLogStore.getState().entries });
        return;
      case 'answer':
        if (!waitingForAnswer) return;
        waitingForAnswer = false;
        useLogStore.setState({ entries: data.lines.map((line, at) => ({ ...line, seq: at + 1 })) });
    }
  };
  send({ kind: 'ask' });
}

/** One window writes what the engine tells all of them, else each line would be there once for each window. */
let isWriter = !isDesktopApp;
const writerKnown = isDesktopApp ? becomeWriter() : Promise.resolve();

/** Settles once it is known whether another window is the writer. If that one closes, the next one is. */
function becomeWriter(): Promise<void> {
  const writeUntilClosed = () => {
    isWriter = true;
    return new Promise<never>(() => {});
  };
  return new Promise((known) => {
    void navigator.locks.request('lumeton.log', { ifAvailable: true }, (lock) => {
      known();
      if (lock) return writeUntilClosed();
      void navigator.locks.request('lumeton.log', writeUntilClosed);
      return null;
    });
  });
}

function send(message: WindowMessage) {
  otherWindows?.postMessage(message);
}

/** Adds a line that only this window knows about, in all windows. Returns its `seq`. */
export function appendLog(category: LogCategory, message: string, kind: LogKind = 'error'): number {
  const line = newLine(category, message, kind);
  send({ kind: 'line', line });
  return addLine(line);
}

/** Adds a line about something the engine tells every window. */
export function appendCommonLog(
  category: LogCategory,
  message: string,
  kind: LogKind = 'error',
): void {
  const line = newLine(category, message, kind);
  void writerKnown.then(() => {
    if (!isWriter) return;
    send({ kind: 'line', line });
    addLine(line);
  });
}

function newLine(category: LogCategory, message: string, kind: LogKind): LogLine {
  const engine = connectedStores()?.engine.getState();
  const named = engine ? withNames(message, engine) : message;
  return { time: new Date().toLocaleTimeString(), category, kind, message: named };
}

function addLine(line: LogLine): number {
  const { entries } = useLogStore.getState();
  const seq = (entries[entries.length - 1]?.seq ?? 0) + 1;
  useLogStore.setState({ entries: [...entries, { ...line, seq }].slice(-LOG_LIMIT) });
  return seq;
}

/** Null while the Log is empty. */
export function newestLogSeq(): number | null {
  const { entries } = useLogStore.getState();
  return entries[entries.length - 1]?.seq ?? null;
}

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi;

/**
 * Replaces the ids in engine errors with names, when the line is written, so a later rename does not change
 * it.
 */
function withNames(message: string, state: EngineState): string {
  const { show } = state;
  const names = new Map(libraryEntryNames(state));
  for (const type of allFixtureTypes(show)) {
    names.set(type.id, type.name);
    for (const capability of type.capabilities) {
      names.set(capability.id, capabilityText(type, capability));
    }
  }
  for (const effect of show.effects) {
    names.set(effect.id, effect.name);
    for (const node of effect.nodes) {
      const parameters = controlParameters(node);
      for (const parameter of parameters) names.set(parameter.id, parameter.name);
      const ofParameters = parameters.map((parameter) => parameter.name).join(', ');
      names.set(node.id, node.control ? ofParameters : (node.label ?? node.type));
    }
  }
  for (const stage of show.stages) {
    for (const fixture of stage.fixtures) {
      names.set(fixture.id, fixtureLabel(fixture, stage.fixtureTypes));
      // A capability is named by its cell and its kind: `15.3 Color`.
      const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
      if (!fixtureType) continue;
      for (const capability of fixture.capabilityInstances) {
        const number = capabilityNumber({ fixture, fixtureType, capability });
        const label =
          capabilityInstanceKind(fixtureType, capability) === 'dim'
            ? 'Dim'
            : capabilityInstanceLabel(fixtureType, capability);
        names.set(capability.id, `${number} ${label}`);
      }
    }
  }
  for (const item of [...show.programs, ...allGroups(show), ...show.zones, ...show.stages]) {
    names.set(item.id, item.name);
  }
  for (const group of show.sceneGroups) {
    if (!isSceneGroup(group)) continue;
    for (const scene of group.content.scenes) names.set(scene.id, `"${scene.name}"`);
  }
  // A track has the name of its group.
  for (const track of show.programs.flatMap((program) => program.tracks)) {
    const group = groupById(show, track.groupId);
    if (group) names.set(track.id, group.name);
    for (const clip of trackClips(track)) names.set(clip.id, clip.name);
  }
  // A marker without a name goes by what it sets: `124 bpm`.
  for (const marker of show.programs.flatMap((program) => program.markers)) {
    names.set(marker.id, markerLabel(marker));
  }
  return message.replace(UUID, (id) => {
    const name = names.get(id.toLowerCase());
    return name === undefined ? id : `"${name}"`;
  });
}
