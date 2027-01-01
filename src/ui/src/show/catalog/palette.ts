import { pinTakesWire } from './wiring';
import type {
  Catalog,
  NodeCategory,
  PalettePin,
  PaletteResult,
  ValueKind,
} from '../../protocol/wireTypes';

/** A node type in the search. Controls are not included, because they are added in the rail. */
interface PaletteEntry {
  section: NodeCategory;
  /** The name as shown: `Phase Shift`. */
  label: string;
  /** The name in files: `PhaseShift`. */
  type: string;
  description: string;
  inputs: readonly PalettePin[];
  results: readonly PaletteResult[];
}

/**
 * The wire the search was opened with. `takes`: the wire comes from a result and needs an input. `gives`: it
 * comes from an input and needs a result.
 */
export type SearchWire = { direction: 'takes' | 'gives'; kind: ValueKind };

export interface SearchRow {
  /** The name in files: `PhaseShift`. */
  type: string;
  label: string;
  description: string;
  /** The pin of the new node for the wire. */
  pin?: { name: string; label: string };
}

export interface SearchGroup {
  /** `matches` is the single group of a query, without a heading. */
  section: NodeCategory | 'matches';
  label: string;
  rows: SearchRow[];
}

/** The entries that fit the wire, and the rest, which is folded below. */
export interface SearchResult {
  groups: SearchGroup[];
  others: SearchRow[];
}

function paletteEntries(catalog: Catalog): PaletteEntry[] {
  return catalog.nodes.map((node) => ({
    section: node.category,
    label: node.label,
    type: node.type,
    description: node.description,
    inputs: node.pins,
    results: node.results,
  }));
}

/** The first pin that fits. */
function fittingPin(entry: PaletteEntry, wire: SearchWire) {
  if (wire.direction === 'takes') {
    return entry.inputs.find((pin) => pinTakesWire(pin, wire.kind));
  }
  return entry.results.find((result) => result.kind === wire.kind);
}

const compact = (text: string) => text.toLowerCase().replaceAll(' ', '');

/** Lower is better: start of a name, inside a name, description. Undefined without a match. */
function matchRank(entry: PaletteEntry, query: string): number | undefined {
  const wanted = compact(query);
  if (!wanted) return 0;
  const names = [entry.label, entry.type].map(compact);
  if (names.some((name) => name.startsWith(wanted))) return 0;
  if (names.some((name) => name.includes(wanted))) return 1;
  if (entry.description.toLowerCase().includes(query.trim().toLowerCase())) return 2;
  return undefined;
}

/**
 * Without a query the rows follow the categories, otherwise they are ranked. The order never depends on what
 * was used last.
 */
export function searchPalette(
  catalog: Catalog,
  query: string,
  wire: SearchWire | null,
): SearchResult {
  const fitting: Array<{ rank: number; entry: PaletteEntry; row: SearchRow }> = [];
  const others: Array<{ rank: number; row: SearchRow }> = [];
  for (const entry of paletteEntries(catalog)) {
    const rank = matchRank(entry, query);
    if (rank === undefined) continue;
    const base = { type: entry.type, label: entry.label, description: entry.description };
    const pin = wire ? fittingPin(entry, wire) : undefined;
    if (wire && !pin) {
      others.push({ rank, row: base });
      continue;
    }
    fitting.push({
      rank,
      entry,
      row: pin ? { ...base, pin: { name: pin.name, label: pin.label } } : base,
    });
  }
  const byRank = <T extends { rank: number }>(items: T[]) =>
    [...items].sort((a, b) => a.rank - b.rank);
  if (query.trim()) {
    const rows = byRank(fitting).map((item) => item.row);
    return {
      groups: rows.length > 0 ? [{ section: 'matches', label: '', rows }] : [],
      others: byRank(others).map((item) => item.row),
    };
  }
  const groups: SearchGroup[] = [];
  for (const { entry, row } of fitting) {
    let group = groups.find((item) => item.section === entry.section);
    if (!group) {
      group = { section: entry.section, label: entry.section, rows: [] };
      groups.push(group);
    }
    group.rows.push(row);
  }
  return { groups, others: others.map((item) => item.row) };
}
