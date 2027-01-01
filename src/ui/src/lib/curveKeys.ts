import type { AutomationKey } from '../protocol/wireTypes';
import { QUARTER_BEAT } from './grid';

/** Two keys on one beat make a jump. A key is therefore identified by its index, never by its beat. */
const MAX_KEYS_PER_BEAT = 2;

type Key = AutomationKey<number>;

/** The sorted keys, and the indexes of those the edit has set. */
export interface EditedKeys {
  keys: Key[];
  set: number[];
}

/** `index` is the one before the move. */
export interface KeyMove {
  index: number;
  beat: number;
  value: number;
}

/**
 * Sorts by beat and keeps the order on one beat. Two keys with the same beat and value would hide each other,
 * so they become one.
 */
function ordered(keys: readonly { key: Key; isSet: boolean }[]): EditedKeys {
  const edited: EditedKeys = { keys: [], set: [] };
  for (const { key, isSet } of [...keys].sort((a, b) => a.key.beat - b.key.beat)) {
    const before = edited.keys.at(-1);
    if (before?.beat === key.beat && before.value === key.value) edited.keys.pop();
    edited.keys.push(key);
    const index = edited.keys.length - 1;
    if (isSet && edited.set.at(-1) !== index) edited.set.push(index);
  }
  return edited;
}

/** Behind a key on the same beat. Undefined if there are two already. */
export function addKey(keys: readonly Key[], added: Key): EditedKeys | undefined {
  if (keys.filter((key) => key.beat === added.beat).length === MAX_KEYS_PER_BEAT) return undefined;
  return ordered([...keys.map((key) => ({ key, isSet: false })), { key: added, isSet: true }]);
}

/** Keys that meet on one beat keep their order. */
export function moveKeys(keys: readonly Key[], moves: readonly KeyMove[]): EditedKeys {
  const moved = new Map(moves.map((move) => [move.index, move]));
  return ordered(
    keys.map((key, index) => {
      const move = moved.get(index);
      if (!move) return { key, isSet: false };
      return { key: { ...key, beat: move.beat, value: move.value }, isSet: true };
    }),
  );
}

/** How much of `step` the keys can move together without passing `firstBeat` or making a third key on a beat. */
export function stepWithRoom(
  keys: readonly Key[],
  indexes: readonly number[],
  step: number,
  firstBeat: number,
): number {
  const moving = new Set(indexes);
  const hasRoom = (by: number) => {
    const counts = new Map<number, number>();
    return keys.every((key, index) => {
      const beat = moving.has(index) ? key.beat + by : key.beat;
      const count = (counts.get(beat) ?? 0) + 1;
      counts.set(beat, count);
      return count <= MAX_KEYS_PER_BEAT;
    });
  };
  const first = Math.min(...keys.filter((_, index) => moving.has(index)).map((key) => key.beat));
  let fitting = Math.max(step, firstBeat - first);
  while (fitting !== 0 && !hasRoom(fitting)) {
    fitting = Math.sign(fitting) * Math.max(0, Math.abs(fitting) - QUARTER_BEAT);
  }
  return fitting;
}

/**
 * Replaces the keys in the span of `inserted`. At both ends a key stays if a segment from outside leads to
 * it, so the curve around the span does not change.
 */
export function insertKeys(keys: readonly Key[], inserted: readonly Key[]): EditedKeys | undefined {
  const start = inserted[0]?.beat;
  const end = inserted.at(-1)?.beat;
  if (start === undefined || end === undefined) return undefined;
  const before = keys.filter((key) => key.beat < start);
  const after = keys.filter((key) => key.beat > end);
  const hasRoomAt = (beat: number) =>
    inserted.filter((key) => key.beat === beat).length < MAX_KEYS_PER_BEAT;
  // After a hold the curve jumps, so nothing leads to the key.
  const runsIn = before.length > 0 && before.at(-1)?.outSegment !== 'hold' && hasRoomAt(start);
  const runsOut = after.length > 0 && start < end && hasRoomAt(end);
  const arriving = runsIn ? keys.find((key) => key.beat === start) : undefined;
  const leaving = runsOut ? keys.findLast((key) => key.beat === end) : undefined;
  const kept = (key: Key) => ({ key, isSet: false });
  return ordered([
    ...before.map(kept),
    ...(arriving ? [kept(arriving)] : []),
    ...inserted.map((key) => ({ key, isSet: true })),
    ...(leaving ? [kept(leaving)] : []),
    ...after.map(kept),
  ]);
}
