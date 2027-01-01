import { useEffect, useState } from 'react';
import { ColorSwatch } from '../../atoms/ColorSwatch';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { cx } from '../../lib/cx';
import { siblingNumbers } from '../../lib/siblingNames';
import { textMatches } from '../../lib/textMatches';
import { BrowserRow } from '../../molecules/BrowserRow';
import { BrowserSection } from '../../molecules/BrowserSection';
import type { Group, Zone } from '../../protocol/wireTypes';
import { byGroupType, groupTypeLabel } from '../../show/groupTypes';
import { heldOnStage } from '../../show/showLookup';
import { ALL_ZONE_NAME, groupsInZone, notSetUpTitle, warningGroupIds } from '../../show/zones';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useAllGroups, useOpenGroup, useSelection } from '../../state/useShowViews';
import { accentColorCss } from '../../theme/colorPalette';
import { GroupMenu } from '../group/GroupMenu';
import { useZoneMenuItems } from '../stage/useZoneMenuItems';
import { newGroupItems } from '../track/newGroupItems';
import { useNoRoomForGroup } from '../track/useNewGroup';

/** Differs from the name field in the Inspector. */
const zoneRowRenameId = (zoneId: string) => `zoneRow/${zoneId}`;

/** In `monitor` a click on a group shows its lamps. */
export function MonitorGroups({ search }: { search: string }) {
  const groups = useAllGroups();
  const folded = useUiStore((s) => s.foldedBrowserSections);
  const toggleSection = useUiStore((s) => s.toggleBrowserSection);
  return (
    <BrowserSection
      name="groups"
      open={!folded.has('groups')}
      onToggle={() => toggleSection('groups')}
    >
      <GroupRows groups={groups.filter((group) => textMatches(search, group.name))} monitoring />
    </BrowserSection>
  );
}

/**
 * Groups and zones in `assign`. A click opens one, and the field below the stage shows its content. A new one
 * opens its name field.
 */
export function AssignSections({ search }: { search: string }) {
  const groups = useAllGroups();
  const zones = useEngineStore((s) => s.show.zones);
  const folded = useUiStore((s) => s.foldedBrowserSections);
  const toggleSection = useUiStore((s) => s.toggleBrowserSection);
  const unfoldSection = useUiStore((s) => s.unfoldBrowserSection);
  const inlineRenameId = useUiStore((s) => s.inlineRenameId);
  const noRoom = useNoRoomForGroup();
  // A name field in a folded section unfolds it.
  useEffect(() => {
    if (inlineRenameId === null) return;
    if (groups.some((group) => group.id === inlineRenameId)) unfoldSection('groups');
    if (zones.some((zone) => zoneRowRenameId(zone.id) === inlineRenameId)) unfoldSection('zones');
  }, [inlineRenameId, groups, zones, unfoldSection]);
  return (
    <>
      <BrowserSection
        name="groups"
        open={!folded.has('groups')}
        onToggle={() => toggleSection('groups')}
        add={{ title: 'New group', action: { items: newGroupItems() }, blockedBy: noRoom }}
      >
        <GroupRows groups={groups.filter((group) => textMatches(search, group.name))} />
      </BrowserSection>
      <BrowserSection
        name="zones"
        open={!folded.has('zones')}
        onToggle={() => toggleSection('zones')}
        add={{ title: 'New zone', action: { add: () => commands.addZone(zoneRowRenameId) } }}
      >
        <ZoneRows
          zones={zones.filter((zone) => textMatches(search, zone.name))}
          showsAll={textMatches(search, ALL_ZONE_NAME)}
        />
      </BrowserSection>
    </>
  );
}

/**
 * The groups in track order. A click opens a group, a double-click renames it. With `monitoring` a click only
 * shows its lamps, and a double-click opens it in `assign`.
 */
function GroupRows({
  groups,
  monitoring = false,
}: {
  groups: readonly Group[];
  monitoring?: boolean;
}) {
  const all = useAllGroups();
  const openGroupId = useOpenGroup()?.id;
  const selection = useSelection();
  const onGroups = selection?.kind !== 'zone';
  const selectedGroupId = selection?.kind === 'group' ? selection.groupId : undefined;
  const select = useUiStore((s) => s.select);
  const openGroup = useUiStore((s) => s.openGroup);
  const inlineRenameId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const stage = useActiveStage();
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const warned = warningGroupIds(groupsOnStages, stage);
  const numbers = siblingNumbers(all, byGroupType);
  const [menu, setMenu] = useState<{ x: number; y: number; groupId: string } | null>(null);
  const menuGroup = menu ? all.find((group) => group.id === menu.groupId) : undefined;
  return (
    <ul className="tree-list">
      {groups.map((group) => (
        <li
          key={group.id}
          className={cx(heldOnStage(groupsOnStages, stage, group).length === 0 && 'is-faded')}
          onDoubleClick={monitoring ? undefined : () => startInlineRename(group.id)}
          // A right-click selects the group too, so the Delete key acts on the same one.
          onContextMenu={(e) => {
            if (monitoring) return;
            e.preventDefault();
            select({ kind: 'group', groupId: group.id });
            setMenu({ x: e.clientX, y: e.clientY, groupId: group.id });
          }}
        >
          <BrowserRow
            leading={
              <>
                <ColorSwatch className="group-color-bar" color={accentColorCss(group.color)} />
                <TypeSymbol type={group.content.type} decorative />
              </>
            }
            label={group.name}
            labelNumber={numbers.get(group.id)}
            warning={warned.includes(group.id) ? notSetUpTitle(stage.name) : null}
            title={`${groupTypeLabel(group.content.type)} group`}
            isPlace={!monitoring && onGroups && group.id === openGroupId}
            selected={group.id === selectedGroupId}
            onSelect={() => select({ kind: 'group', groupId: group.id })}
            open={
              monitoring
                ? { label: 'Open in Assign', onOpen: () => openGroup(group.id) }
                : undefined
            }
            onRename={monitoring ? undefined : (name) => commands.renameGroup(group.id, name)}
            renaming={inlineRenameId === group.id}
            onRenameDone={clearInlineRename}
          />
        </li>
      ))}
      {menuGroup && menu ? (
        <GroupMenu
          group={menuGroup}
          at={menu}
          renameId={menuGroup.id}
          onClose={() => setMenu(null)}
        />
      ) : null}
    </ul>
  );
}

/** The zones with the colors of their groups. `All` is always there and has no menu. */
function ZoneRows({ zones, showsAll }: { zones: readonly Zone[]; showsAll: boolean }) {
  const all = useEngineStore((s) => s.show.zones);
  const groups = useAllGroups();
  const selection = useSelection();
  const onZones = selection?.kind === 'zone';
  // Without a selection `All` is shown.
  const chosenZoneId = selection?.kind === 'zone' ? selection.zoneId : null;
  const select = useUiStore((s) => s.select);
  const numbers = siblingNumbers(all);
  return (
    <ul className="tree-list">
      {showsAll ? (
        <li>
          <BrowserRow
            label={ALL_ZONE_NAME}
            title="The whole stage"
            isPlace={onZones && chosenZoneId === null}
            selected={selection?.kind === 'zone' && chosenZoneId === null}
            onSelect={() => select({ kind: 'zone', zoneId: null })}
          />
        </li>
      ) : null}
      {zones.map((zone) => (
        <li key={zone.id}>
          <ZoneRow
            zone={zone}
            number={numbers.get(zone.id)}
            holders={groupsInZone(groups, zone.id)}
            chosen={onZones && chosenZoneId === zone.id}
            selected={chosenZoneId === zone.id}
          />
        </li>
      ))}
    </ul>
  );
}

function ZoneRow({
  zone,
  number,
  holders,
  chosen,
  selected,
}: {
  zone: Zone;
  number: number | undefined;
  /** In track order. */
  holders: readonly Group[];
  chosen: boolean;
  selected: boolean;
}) {
  const select = useUiStore((s) => s.select);
  const renameId = zoneRowRenameId(zone.id);
  const renaming = useUiStore((s) => s.inlineRenameId === renameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const menuItems = useZoneMenuItems(zone.id);
  return (
    <BrowserRow
      isPlace={chosen}
      selected={selected}
      label={zone.name}
      labelNumber={number}
      trailing={
        holders.length > 0
          ? holders.map((group) => (
              <ColorSwatch
                key={group.id}
                className="group-color-bar"
                color={accentColorCss(group.color)}
              />
            ))
          : null
      }
      title={
        holders.length > 0 ? `Used by ${holders.map((group) => group.name).join(', ')}` : undefined
      }
      onSelect={() => select({ kind: 'zone', zoneId: zone.id })}
      onRename={(name) => commands.renameZone(zone.id, name)}
      renaming={renaming}
      onRenameStart={() => startInlineRename(renameId)}
      onRenameDone={clearInlineRename}
      menuItems={menuItems}
    />
  );
}
