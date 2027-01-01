import { byGroupType } from '../../show/groupTypes';
import { useState, type MouseEvent } from 'react';
import { TypeSymbol, type SymbolType } from '../../atoms/TypeSymbol';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { fileLabelFromAudioPath } from '../../lib/audioPath';
import { fixtureLabel, capabilityInstanceKind } from '../../show/fixtureDisplay';
import { inspectorNameId } from '../../lib/inspectorNameId';
import { isKeyCommand, KEY_COMMANDS } from '../../lib/keyCommands';
import { siblingNumbers } from '../../lib/siblingNames';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import { InlineEdit } from '../../molecules/InlineEdit';
import { rowMenu } from '../../molecules/rowMenu';
import { isTypingTarget, ShortcutLayer, useShortcut } from '../../keyboard/shortcuts';
import { clipEffectId } from '../../show/clipContent';
import { cardName, graphCard, isFixedCard } from '../../show/effectGraph';
import { wholeFixtureIdsIn } from '../../show/lampPick';
import { findTypeNode, typeNodeId } from '../../show/typeTree';
import {
  heldBy,
  capabilityLabel,
  capabilityNumbers,
  findCapability,
  findPart,
} from '../../show/fixtureParts';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { exportToFile } from '../../state/fileDialogs';
import { stageModeOf } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import { useAllGroups, useDeleteBlockedReason } from '../../state/useShowViews';
import { typeNodeMenuItems } from '../fixture-type/typeNodeMenuItems';
import { fxChainItem } from '../fx-chain/showInFxChain';
import { GroupMenu } from '../group/GroupMenu';
import { graphNodeMenuItems } from '../node-editor/graphNodeMenuItems';
import { fixtureMenuItems } from '../stage/fixtureMenuItems';
import { ZoneMenu } from '../stage/ZoneMenu';
import { clipMenuItems } from '../track/clipMenuItems';
import { inspectorKind } from './inspectorKind';
import type { InspectorSubject } from './inspectorSubject';

/** The content of the bar for a subject. */
interface TitleParts {
  readonly symbol?: SymbolType | null;
  readonly name?: string;
  readonly number?: number | undefined;
  /** Missing for a name that is fixed or derived. */
  readonly rename?: { readonly id: string; readonly onRename: (name: string) => void };
  /** For a group shown as a track. */
  readonly link?: { readonly title: string; readonly onOpen: () => void };
}

const fromLibrary = (subject: InspectorSubject | null) =>
  subject !== null && 'fromLibrary' in subject && subject.fromLibrary;

/**
 * The bar of the Inspector with kind, symbol and name. A double-click or F2 renames, a right-click opens the
 * menu of the object.
 */
export function InspectorTitle({ subject }: { subject: InspectorSubject | null }) {
  const parts = useTitleParts(subject);
  const naming = useUiStore(
    (s) => parts.rename !== undefined && s.inlineRenameId === parts.rename.id,
  );
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const rename = parts.rename;
  useShortcut(ShortcutLayer.app, (e) => {
    if (!rename || !isKeyCommand(e, KEY_COMMANDS.renameInInspector) || isTypingTarget(e.target)) {
      return false;
    }
    startInlineRename(rename.id);
    return true;
  });
  const openMenu = (e: MouseEvent) => {
    e.preventDefault();
    setMenuAt({ x: e.clientX, y: e.clientY });
  };
  return (
    <>
      <WorkspaceBarTitle
        kind={inspectorKind(subject)}
        symbol={parts.symbol ? <TypeSymbol type={parts.symbol} /> : undefined}
        name={parts.name}
        number={parts.number}
        nameField={
          naming && rename ? (
            <InlineEdit
              label={parts.name ?? ''}
              onRename={rename.onRename}
              onDone={clearInlineRename}
            />
          ) : undefined
        }
        nameLink={parts.link}
        after={
          fromLibrary(subject) ? (
            <span className="workspace-bar-state">library · read only</span>
          ) : undefined
        }
        onNameDoubleClick={rename ? () => startInlineRename(rename.id) : undefined}
        onContextMenu={subject ? openMenu : undefined}
      />
      {menuAt && subject ? (
        <SubjectMenu subject={subject} at={menuAt} onClose={() => setMenuAt(null)} />
      ) : null}
    </>
  );
}

function useTitleParts(subject: InspectorSubject | null): TitleParts {
  const effects = useEngineStore((s) => s.show.effects);
  const groups = useAllGroups();
  const catalog = useEngineStore((s) => s.catalog);
  const inGroups = useUiStore((s) => s.workspace === 'assign');
  const openGroup = useUiStore((s) => s.openGroup);
  switch (subject?.kind) {
    case undefined:
      return {};
    case 'effect': {
      const { effect, nodeIds, fromLibrary } = subject;
      if (nodeIds.length > 1) return {};
      const [only] = nodeIds;
      if (only !== undefined) {
        const card = graphCard(effect, only, catalog);
        return { name: card && cardName(card) };
      }
      return {
        symbol: effect.type,
        name: effect.name,
        rename: fromLibrary
          ? undefined
          : {
              id: inspectorNameId(effect.id),
              onRename: (name) => commands.renameEffect(effect.id, name),
            },
      };
    }
    case 'fixtureType':
      return fixtureTypeTitle(subject);
    case 'zone':
      return {
        name: subject.name,
        rename:
          subject.zoneId === null
            ? undefined
            : {
                id: inspectorNameId(subject.zoneId),
                onRename: (name) => subject.zoneId && commands.renameZone(subject.zoneId, name),
              },
      };
    case 'group': {
      const { group } = subject;
      return {
        symbol: group.content.type,
        name: group.name,
        number: siblingNumbers(groups, byGroupType).get(group.id),
        rename: {
          id: inspectorNameId(group.id),
          onRename: (name) => commands.renameGroup(group.id, name),
        },
        // Groups are filled in `assign`.
        link: inGroups
          ? undefined
          : { title: `Open ${group.name} in assign`, onOpen: () => openGroup(group.id) },
      };
    }
    case 'scene': {
      const { group, scene } = subject;
      return {
        symbol: 'scene',
        name: scene.name,
        rename: {
          id: inspectorNameId(scene.id),
          onRename: (name) => commands.renameScene(group.id, scene.id, name),
        },
      };
    }
    case 'clip': {
      const { track, clip } = subject;
      const effectId = clipEffectId(clip);
      const effect = effectId === null ? undefined : effects.find((item) => item.id === effectId);
      return {
        symbol: effectId === null ? 'scene' : (effect?.type ?? null),
        name: clip.name,
        rename: {
          id: inspectorNameId(clip.id),
          onRename: (name) => commands.renameClip(track.id, clip.id, name),
        },
      };
    }
    case 'fixture':
      return { name: fixtureLabel(subject.fixture, subject.fixtureTypes) };
    case 'capability': {
      const { fixture, fixtureType, capability } = subject;
      // The kind in the bar says which capability it is.
      return {
        symbol: capabilityInstanceKind(fixtureType, capability),
        name: fixtureLabel(fixture, [fixtureType]),
      };
    }
    case 'audio':
      return {
        name: subject.program.audioPath ? fileLabelFromAudioPath(subject.program.audioPath) : '',
      };
    case 'stage':
      return {
        name: subject.name,
        rename: subject.fromLibrary
          ? undefined
          : {
              id: inspectorNameId(subject.id),
              onRename: (name) => commands.renameStage(subject.id, name),
            },
      };
    case 'lamps':
      return {};
  }
}

function fixtureTypeTitle(subject: Extract<InspectorSubject, { kind: 'fixtureType' }>): TitleParts {
  const { fixtureType, inside, fromLibrary } = subject;
  const editable = !fromLibrary;
  switch (inside?.kind) {
    case undefined:
      return {
        name: fixtureType.name,
        rename: editable
          ? {
              id: inspectorNameId(fixtureType.id),
              onRename: (name) => commands.renameFixtureType(fixtureType.id, name),
            }
          : undefined,
      };
    case 'part': {
      const part = findPart(fixtureType, inside.partId);
      return {
        name: part?.name,
        rename:
          editable && part
            ? {
                id: inspectorNameId(part.id),
                onRename: (name) =>
                  commands.setFixtureTypePartFields(fixtureType.id, part.id, { name }),
              }
            : undefined,
      };
    }
    case 'capability': {
      // Only a Custom capability has a name of its own.
      const found = findCapability(fixtureType, inside.capabilityId);
      if (!found) return { symbol: null, name: undefined };
      return {
        symbol: heldBy(found),
        name: capabilityLabel(found),
        number: capabilityNumbers(fixtureType).get(found.id),
        rename:
          editable && found.kind === 'custom'
            ? {
                id: inspectorNameId(found.id),
                onRename: (name) => commands.renameTypeNode(fixtureType.id, inside, name),
              }
            : undefined,
      };
    }
  }
}

/** The same menu as on the row of the object. Null for objects without one. */
function SubjectMenu({
  subject,
  at,
  onClose,
}: {
  subject: InspectorSubject;
  at: { x: number; y: number };
  onClose: () => void;
}) {
  const items = useSubjectMenuItems(subject);
  switch (subject.kind) {
    case 'group':
      return (
        <GroupMenu
          group={subject.group}
          at={at}
          renameId={inspectorNameId(subject.group.id)}
          onClose={onClose}
        />
      );
    case 'zone':
      return subject.zoneId === null ? null : (
        <ZoneMenu zoneId={subject.zoneId} at={at} onClose={onClose} />
      );
    default:
      return items.length > 0 ? (
        <ContextMenu x={at.x} y={at.y} items={items} onClose={onClose} />
      ) : null;
  }
}

function useSubjectMenuItems(subject: InspectorSubject): ContextMenuItem[] {
  const blocked = useDeleteBlockedReason();
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const catalog = useEngineStore((s) => s.catalog);
  const stageMode = useUiStore(stageModeOf);
  const rename = (id: string): ContextMenuItem => ({
    label: 'Rename',
    onSelect: () => startInlineRename(inspectorNameId(id)),
  });
  switch (subject.kind) {
    case 'clip': {
      const { track, group, clip } = subject;
      const onPad = track.performClips.some((placed) => placed?.clip.id === clip.id);
      return clipMenuItems({
        trackId: track.id,
        groupId: group.id,
        clip,
        duplicate: () =>
          onPad
            ? commands.duplicatePerformClip(track.id, clip.id)
            : commands.duplicateClip(track.id, clip.id),
      });
    }
    case 'scene': {
      const { group, scene } = subject;
      return [
        rename(scene.id),
        ...rowMenu({
          remove: () => commands.removeScene(group.id, scene.id),
          removeBlockedBy: blocked(scene.id),
        }),
      ];
    }
    case 'effect': {
      const { effect, nodeIds, fromLibrary } = subject;
      if (fromLibrary) return [];
      if (nodeIds.length > 0) {
        const removable = nodeIds.filter((id) => {
          const card = graphCard(effect, id, catalog);
          return card !== undefined && !isFixedCard(card);
        });
        return graphNodeMenuItems(effect, catalog, removable);
      }
      return [
        rename(effect.id),
        ...rowMenu({
          exportToLibrary: () => commands.exportEffectToLibrary(effect.id),
          exportToFile: () => void exportToFile('effect', effect, 'show'),
          remove: () => commands.removeEffect(effect.id),
          removeBlockedBy: blocked(effect.id),
        }),
      ];
    }
    case 'fixtureType': {
      const { fixtureType, inside, fromLibrary } = subject;
      if (fromLibrary) return [];
      if (inside) {
        const found = findTypeNode(fixtureType, inside);
        return found
          ? typeNodeMenuItems(fixtureType, inside, found, inspectorNameId(typeNodeId(inside)))
          : [];
      }
      return [
        rename(fixtureType.id),
        ...rowMenu({
          exportToLibrary: () => commands.exportFixtureTypeToLibrary(fixtureType.id),
          exportToFile: () => void exportToFile('fixtureType', fixtureType, 'show'),
          remove: () => commands.removeFixtureType(fixtureType.id),
          removeBlockedBy: blocked(fixtureType.id),
        }),
      ];
    }
    case 'stage':
      if (subject.fromLibrary) return [];
      return [
        rename(subject.id),
        ...rowMenu({
          exportToFile: () => void exportToFile('stage', subject, 'show'),
          remove: () => commands.removeStage(subject.id),
          removeBlockedBy: blocked(subject.id),
        }),
      ];
    case 'fixture':
      // Fixtures are only edited in `patch`.
      return stageMode === 'patch'
        ? fixtureMenuItems([subject.fixture.id], blocked(subject.fixture.id))
        : [];
    case 'lamps': {
      // Only fixtures that are selected whole.
      const fixtureIds = wholeFixtureIdsIn(subject.picks);
      if (fixtureIds.length === 0) return [];
      return fixtureMenuItems(
        fixtureIds,
        fixtureIds.map((id) => blocked(id)).find((reason) => reason !== null) ?? null,
      );
    }
    case 'capability':
      return [fxChainItem(subject.fixture.id, subject.capability.id)];
    default:
      return [];
  }
}
