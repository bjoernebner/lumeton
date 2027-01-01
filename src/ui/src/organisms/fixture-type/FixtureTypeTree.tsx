import { useLayoutEffect, useMemo, useRef, useState, type DragEvent } from 'react';
import { Button } from '../../atoms/Button';
import { EmptyState } from '../../atoms/EmptyState';
import { FoldChevron } from '../../atoms/FoldChevron';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { WarningMark } from '../../atoms/WarningMark';
import { cx } from '../../lib/cx';
import { TYPE_CAPABILITY_MIME } from '../../lib/dragTypes';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import { DisclosureButton } from '../../molecules/DisclosureButton';
import { InlineEdit } from '../../molecules/InlineEdit';
import type {
  FixtureType,
  FixtureTypeWarning,
  SourceFormat,
  SourceOffer,
} from '../../protocol/wireTypes';
import { CAPABILITY_KINDS } from '../../show/capabilityDraft';
import {
  heldBy,
  capabilityLabel,
  capabilityNumbers,
  findCapability,
  findPart,
  groupKindOf,
  KIND_LABELS,
  partNameNumbers,
  pathToPart,
} from '../../show/fixtureParts';
import { capabilityWarning } from '../../show/fixtureWarnings';
import {
  capabilityChannels,
  holdsCapabilities,
  partIdOfNode,
  typeNodeId,
  typeRowsByPart,
  type TypeNode,
  type TypeTreeRow,
} from '../../show/typeTree';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { readSourceOffers } from '../../state/connection';
import { useUiStore } from '../../state/uiStore';
import { typeNodeMenuItems } from './typeNodeMenuItems';
import { useSelectedInType } from './useSelectedInType';

const SOURCE_NAMES: Record<SourceFormat, string> = {
  gdtf: 'gdtf',
  ofl: 'ofl',
  qlcPlus: 'qlc+',
  lightkey: 'lightkey',
};

/**
 * The parts and capabilities of the open fixture type. Capabilities can be dragged onto parts, and the last
 * row adds new ones. `readOnly` is for a library type.
 */
export function FixtureTypeTree({
  fixtureType,
  width,
  readOnly = false,
}: {
  fixtureType: FixtureType;
  /** As dragged by the user, or the default. */
  width: number;
  readOnly?: boolean;
}) {
  const [menu, setMenu] = useState<{ x: number; y: number; row: TypeTreeRow } | null>(null);
  // The menu of a key that adds something.
  const [createMenu, setCreateMenu] = useState<{
    x: number;
    y: number;
    heading?: string;
    items: ContextMenuItem[];
  } | null>(null);
  const [dropPartId, setDropPartId] = useState<string | null | undefined>(undefined);
  const capabilityKey = useRef<HTMLSpanElement>(null);
  const sourceKey = useRef<HTMLSpanElement>(null);
  const selected = useSelectedInType(fixtureType);
  const warnings = useEngineStore((s) => s.fixtureTypeWarnings);
  const offerCount = useEngineStore((s) => s.sourceOfferCounts[fixtureType.id]);
  const numbers = useMemo(() => partNameNumbers(fixtureType), [fixtureType]);
  const kindNumbers = useMemo(() => capabilityNumbers(fixtureType), [fixtureType]);
  const stored = useUiStore((s) => s.typeTreeRows);
  const setRow = useUiStore((s) => s.setTypeTreeRow);
  const selectInFixtureType = useUiStore((s) => s.selectInFixtureType);

  // Parts with a capability are open by default.
  const rowKey = (node: TypeNode) => `${fixtureType.id}/${typeNodeId(node)}`;
  const opensByDefault = (partId: string) => {
    const part = findPart(fixtureType, partId);
    return part !== null && holdsCapabilities(fixtureType, part);
  };
  const isOpen = (node: TypeNode) =>
    node.kind === 'part' && (stored.get(rowKey(node)) ?? opensByDefault(node.partId));
  const rows = typeRowsByPart(fixtureType, isOpen);

  const selectedId = selected && typeNodeId(selected);
  // `+ part` adds into the selected part.
  const addPartId = selected ? partIdOfNode(fixtureType, selected) : null;

  // Opens the tree to a new selection.
  const revealedId = useRef<string | null>(null);
  useLayoutEffect(() => {
    if (!selected || selectedId === revealedId.current) return;
    const above = rowsAbove(fixtureType, selected);
    if (!above) return;
    revealedId.current = selectedId;
    for (const partId of above) {
      const node: TypeNode = { kind: 'part', partId };
      if (!isOpen(node)) setRow(rowKey(node), true);
    }
  });

  /** Drops into the part of the row, or into the type itself. */
  const dropOn = (partId: string | null) => ({
    onDragOver: (e: DragEvent) => {
      const carried = Array.from(e.dataTransfer.types).includes(TYPE_CAPABILITY_MIME);
      if (readOnly || !carried) return;
      e.preventDefault();
      e.stopPropagation();
      e.dataTransfer.dropEffect = 'move';
      setDropPartId(partId);
    },
    onDrop: (e: DragEvent) => {
      const capabilityId = e.dataTransfer.getData(TYPE_CAPABILITY_MIME);
      if (readOnly || !capabilityId) return;
      e.preventDefault();
      e.stopPropagation();
      setDropPartId(undefined);
      commands.moveCapabilityToPart(fixtureType.id, capabilityId, partId);
    },
  });

  return (
    <div
      className="type-tree"
      style={{
        flex: `0 0 ${width}px`,
      }}
      role="tree"
      aria-label={fixtureType.name}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropPartId(undefined);
      }}
      {...dropOn(null)}
    >
      <div className="type-tree-rows">
        <div className="type-tree-row type-tree-head">
          <span className="type-tree-head-name">name</span>
          <span className="type-tree-head-channels">ch</span>
        </div>
        {rows.map((row) => {
          const id = typeNodeId(row.node);
          return (
            <TypeTreeLine
              key={id}
              row={row}
              fixtureType={fixtureType}
              readOnly={readOnly}
              number={
                row.found.kind === 'part'
                  ? numbers.get(row.found.part.id)
                  : kindNumbers.get(row.found.capability.id)
              }
              warning={rowWarning(fixtureType, warnings, row)}
              selected={id === selectedId}
              isDrop={dropPartId != null && row.found.kind === 'part' && dropPartId === row.partId}
              onSelect={() => selectInFixtureType(fixtureType.id, row.node)}
              onToggle={() => setRow(rowKey(row.node), !isOpen(row.node))}
              onMenu={(x, y) => setMenu({ x, y, row })}
              drop={dropOn(row.partId)}
            />
          );
        })}
        {readOnly ? null : (
          <div className="type-tree-create">
            <span className="type-tree-create-keys">
              <Button
                className="type-tree-create-key"
                onClick={() => {
                  const at = capabilityKey.current?.getBoundingClientRect();
                  if (!at) return;
                  setCreateMenu({
                    x: at.left,
                    y: at.bottom + 2,
                    items: CAPABILITY_KINDS.map((kind) => ({
                      label: KIND_LABELS[kind],
                      icon: <TypeSymbol type={groupKindOf(kind)} decorative />,
                      onSelect: () => commands.addCapability(fixtureType.id, kind, addPartId),
                    })),
                  });
                }}
              >
                <span ref={capabilityKey}>+ capability</span>
              </Button>
              <Button
                className="type-tree-create-key"
                onClick={() => commands.addTypePart(fixtureType.id, addPartId)}
              >
                + part
              </Button>
              {fixtureType.source ? (
                <Button
                  className="type-tree-create-key"
                  title={`${fixtureType.source.fileName}, ${fixtureType.source.mode}`}
                  onClick={() => {
                    const at = sourceKey.current?.getBoundingClientRect();
                    if (!at) return;
                    const fileName = fixtureType.source?.fileName;
                    readSourceOffers(fixtureType.id, (offers, present) =>
                      setCreateMenu({
                        x: at.left,
                        y: at.bottom + 2,
                        ...(fileName ? { heading: fileName } : {}),
                        items: offerItems(fixtureType, offers, present),
                      }),
                    );
                  }}
                >
                  <span ref={sourceKey}>
                    {`+ from ${SOURCE_NAMES[fixtureType.source.format]}`}
                    {offerCount === undefined ? null : (
                      <>
                        {' ('}
                        <span className="mono">{offerCount}</span>)
                      </>
                    )}
                  </span>
                </Button>
              ) : null}
            </span>
          </div>
        )}
      </div>
      {createMenu ? (
        <ContextMenu
          x={createMenu.x}
          y={createMenu.y}
          {...(createMenu.heading === undefined ? {} : { heading: createMenu.heading })}
          items={createMenu.items}
          onClose={() => setCreateMenu(null)}
        />
      ) : null}
      {rows.length === 0 ? (
        <EmptyState>{`${fixtureType.name} has no capabilities`}</EmptyState>
      ) : null}
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={typeNodeMenuItems(
            fixtureType,
            menu.row.node,
            menu.row.found,
            typeNodeId(menu.row.node),
          )}
        />
      ) : null}
    </div>
  );
}

/** Null while the type does not have the node. */
function rowsAbove(fixtureType: FixtureType, node: TypeNode): string[] | null {
  if (node.kind === 'part') {
    const path = pathToPart(fixtureType, node.partId);
    return path && path.slice(0, -1).map((part) => part.id);
  }
  // The parts down to that of the capability.
  const found = findCapability(fixtureType, node.capabilityId);
  if (!found) return null;
  const partId = found.partId;
  return partId ? (pathToPart(fixtureType, partId) ?? []).map((part) => part.id) : [];
}

/** Null without a warning. */
function rowWarning(
  fixtureType: FixtureType,
  warnings: readonly FixtureTypeWarning[],
  row: TypeTreeRow,
): string | null {
  const { found } = row;
  if (found.kind !== 'capability') return null;
  return capabilityWarning(fixtureType, warnings, found.capability.id);
}

/**
 * What the source file still offers, with an entry `All` if there are several. Without any, one disabled
 * entry says why.
 */
function offerItems(
  fixtureType: FixtureType,
  offers: readonly SourceOffer[],
  present: boolean,
): ContextMenuItem[] {
  if (!present) return [{ label: 'Not on this computer', onSelect: () => {}, disabled: true }];
  if (offers.length === 0)
    return [{ label: 'Nothing more to add', onSelect: () => {}, disabled: true }];
  const add = (picked: readonly SourceOffer[]) => () =>
    commands.addSourceOffers(
      fixtureType.id,
      picked.map((offer) => offer.index),
    );
  const each: ContextMenuItem[] = offers.map((offer, index) => ({
    label: capabilityLabel(offer.capability),
    icon: <TypeSymbol type={heldBy(offer.capability)} />,
    detail: `ch ${capabilityChannels(offer.capability)}`,
    startsPart: index === 0 && offers.length > 1,
    onSelect: add([offer]),
  }));
  return offers.length > 1 ? [{ label: 'All', onSelect: add(offers) }, ...each] : each;
}

function TypeTreeLine({
  row,
  fixtureType,
  readOnly,
  number,
  warning,
  selected,
  isDrop,
  onSelect,
  onToggle,
  onMenu,
  drop,
}: {
  row: TypeTreeRow;
  fixtureType: FixtureType;
  readOnly: boolean;
  /** Tells parts and capabilities of the same name apart. */
  number: number | undefined;
  warning: string | null;
  selected: boolean;
  isDrop: boolean;
  onSelect: () => void;
  onToggle: () => void;
  onMenu: (x: number, y: number) => void;
  drop: { onDragOver: (e: DragEvent) => void; onDrop: (e: DragEvent) => void };
}) {
  const { node, found, level } = row;
  const id = typeNodeId(node);
  const renaming = useUiStore((s) => s.inlineRenameId === id);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const line = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (selected) line.current?.scrollIntoView({ block: 'nearest' });
  }, [selected]);
  const name = found.kind === 'part' ? found.part.name : capabilityLabel(found.capability);
  const named = found.kind === 'part' || found.capability.kind === 'custom';
  const carriedId = found.kind === 'capability' ? found.capability.id : null;
  return (
    <div
      ref={line}
      role="treeitem"
      aria-selected={selected}
      aria-expanded={row.open ?? undefined}
      aria-level={level + 1}
      className={cx('type-tree-row', selected && 'is-selected', isDrop && 'is-drop')}
      draggable={carriedId !== null && !renaming && !readOnly}
      onDragStart={(e) => {
        if (!carriedId) return;
        e.dataTransfer.setData(TYPE_CAPABILITY_MIME, carriedId);
        e.dataTransfer.effectAllowed = 'move';
      }}
      onClick={onSelect}
      onDoubleClick={() => {
        if (!readOnly && named) startInlineRename(id);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        onSelect();
        if (!readOnly) onMenu(e.clientX, e.clientY);
      }}
      {...drop}
    >
      <span
        className="type-tree-name"
        style={{ paddingLeft: level * 16 }}
        title={number === undefined ? name : `${name} ${number}`}
      >
        {row.open === null ? (
          <span className="tree-node-expand" aria-hidden />
        ) : (
          <DisclosureButton
            className="tree-node-expand"
            expanded={row.open}
            label={`${row.open ? 'Fold' : 'Unfold'} ${name}`}
            onToggle={onToggle}
          >
            <FoldChevron direction={row.open ? 'down' : 'right'} />
          </DisclosureButton>
        )}
        {found.kind === 'capability' ? <TypeSymbol type={heldBy(found.capability)} /> : null}
        {renaming && !readOnly && named ? (
          <InlineEdit
            label={name}
            onRename={(next) => commands.renameTypeNode(fixtureType.id, node, next)}
            onDone={clearInlineRename}
          />
        ) : (
          <NameWithSuffix name={name} number={number} shortens />
        )}
        {warning ? <WarningMark title={warning} /> : null}
      </span>
      <span className="type-tree-channels">
        <span className="type-tree-channel-figure">{row.channels}</span>
      </span>
    </div>
  );
}
