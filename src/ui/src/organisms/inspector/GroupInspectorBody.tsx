import { Button } from '../../atoms/Button';
import { ColorSwatch } from '../../atoms/ColorSwatch';
import { WarningMark } from '../../atoms/WarningMark';
import { OnOffSwitch } from '../../atoms/OnOffSwitch';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup } from '../../molecules/NumberFieldGroup';
import { SelectInput } from '../../molecules/SelectInput';
import { SettingSection } from '../../molecules/SettingSection';
import type {
  AccentColor,
  Group,
  HoldsKind,
  Mask,
  MaskShape,
  MotionInvert,
  MotionMapping,
  ZoneAxis,
} from '../../protocol/wireTypes';
import { fittingOnStage } from '../../show/groupFill';
import {
  groupHeldBy,
  groupMayHoldZone,
  groupTypeLabel,
  isEffectGroup,
  isSceneGroup,
} from '../../show/groupTypes';
import { MOTION_INVERTS, NO_INVERT } from '../../show/motionInvert';
import { groupGridOf, heldOnStage } from '../../show/showLookup';
import {
  ALL_ZONE_NAME,
  notSetUpOn,
  notSetUpTitle,
  zoneAssignmentOf,
  zoneName,
} from '../../show/zones';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';
import { ACCENT_PALETTE } from '../../theme/colorPalette';
import { GroupBlendRow } from './GroupBlendRow';

const MOTION_MAPPING_OPTIONS: { value: MotionMapping; label: string }[] = [
  { value: 'realDegrees', label: 'degrees' },
  { value: 'fullTravel', label: 'travel' },
];

const HOLDS_OPTIONS: { value: HoldsKind; label: string }[] = [
  { value: 'grid', label: 'grid' },
  { value: 'zone', label: 'zone' },
];

const COLOR_OPTIONS = ACCENT_PALETTE.map(({ id, color, name }) => ({
  value: id,
  label: name.toLowerCase(),
  icon: <ColorSwatch className="group-color-option" color={color} />,
}));

/** The settings of a group. In Arrange and Perform only what matters for its track. */
export function GroupInspectorBody({ group }: { group: Group }) {
  const asTrack = useUiStore((s) => s.workspace === 'arrange' || s.workspace === 'perform');
  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow label="kind" title="Fixed when the group was made">
          <TypeSymbol type={group.content.type} decorative />
          <SettingText>{groupTypeLabel(group.content.type)}</SettingText>
        </SettingRow>
        <SettingRow label="color">
          <SelectInput
            value={group.color}
            options={COLOR_OPTIONS}
            ariaLabel="Group color"
            onChange={(color) => commands.setGroupColor(group.id, color as AccentColor)}
          />
        </SettingRow>
        {groupMayHoldZone(group.content.type) && !asTrack ? <HoldsRows group={group} /> : null}
        {group.content.type === 'motion' && !asTrack ? (
          <SettingRow
            label="motion"
            title="Real degrees: pan about the vertical, tilt from straight down; every head points the same way in the room, whatever its mounting. Full travel: the whole travel of each head. Holds on every stage."
          >
            <SegmentedControl
              options={MOTION_MAPPING_OPTIONS}
              selected={group.content.motionMapping}
              ariaLabel="Motion mapping"
              onSelect={(mapping) =>
                commands.setGroupMotionMapping(group.id, mapping as MotionMapping)
              }
            />
          </SettingRow>
        ) : null}
        {asTrack && isEffectGroup(group) ? <GroupBlendRow group={group} /> : null}
      </SettingSection>
      <OnStageSection group={group} asTrack={asTrack} />
      {group.holds.kind === 'zone' && !asTrack ? (
        <MaskSection group={group} mask={group.holds.mask} />
      ) : null}
    </div>
  );
}

/** The wire uses `zoneId` null for `All`. */
const ALL_ZONE = '';
/** The option that adds a zone. */
const NEW_ZONE = '+';

/** A grid or a zone, for the whole show. */
function HoldsRows({ group }: { group: Group }) {
  const { holds } = group;
  const zones = useEngineStore((s) => s.show.zones);
  const select = useUiStore((s) => s.select);
  const openGroup = useUiStore((s) => s.openGroup);
  return (
    <>
      <SettingRow
        label="holds"
        title={`Grid: what you put into the group's grid on each stage; its clips run over columns and rows. Zone: every ${groupTypeLabel(group.content.type)} capability in the zone, on every stage; its clips run through the zone in meters. Switching keeps the clips and converts their axes.`}
      >
        <SegmentedControl
          options={HOLDS_OPTIONS}
          selected={holds.kind}
          ariaLabel="What the group holds"
          onSelect={(kind) => commands.setGroupHolds(group.id, kind)}
        />
      </SettingRow>
      {holds.kind === 'zone' ? (
        <SettingRow label="zone">
          <SelectInput
            value={holds.zoneId ?? ALL_ZONE}
            link={{
              title: `Open ${zoneName(zones, holds.zoneId)} in assign`,
              onOpen: () => {
                openGroup(group.id);
                select({ kind: 'zone', zoneId: holds.zoneId });
              },
            }}
            options={[
              { value: ALL_ZONE, label: ALL_ZONE_NAME },
              ...zones.map((zone) => ({ value: zone.id, label: zone.name })),
              { value: NEW_ZONE, label: '+ zone', startsPart: true },
            ]}
            ariaLabel="Zone of the group"
            onChange={(zoneId) => {
              if (zoneId === NEW_ZONE) {
                openGroup(group.id);
                commands.addZoneForGroup(group.id);
              } else commands.setGroupZone(group.id, zoneId === ALL_ZONE ? null : zoneId);
            }}
          />
        </SettingRow>
      ) : null}
    </>
  );
}

/**
 * How many capabilities the group plays on the active stage. If it is not set up there, the user can fill it
 * or leave it out.
 */
function OnStageSection({ group, asTrack }: { group: Group; asTrack: boolean }) {
  const stage = useActiveStage();
  const grid = groupGridOf(stage, group.id);
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const held = heldOnStage(groupsOnStages, stage, group).length;
  const ofKind = fittingOnStage(stage, group).size;
  const maxCells = useEngineStore((s) => s.catalog.show.maxGroupCells);
  const zoneAssignment = zoneAssignmentOf(stage, group.id);
  const notSetUp = notSetUpOn(groupsOnStages, stage, group.id);
  const leftOut = notSetUp && stage.showSetup.groupsLeftOut.includes(group.id);
  const inAssign = useUiStore((s) => s.workspace === 'assign');
  const openGroup = useUiStore((s) => s.openGroup);
  const invert = (grid ?? zoneAssignment)?.invert ?? NO_INVERT;
  const setInvert = (next: MotionInvert) =>
    group.holds.kind === 'zone'
      ? commands.setZoneGroupInvert(group.id, next)
      : commands.setGroupInvert(group.id, next);
  const kindWord =
    groupHeldBy(group.content.type) === 'fixture'
      ? 'capabilities'
      : groupTypeLabel(group.content.type);
  return (
    <SettingSection head={<span className="shortens">on {stage.name}</span>} title={stage.name}>
      <SettingRow
        label="plays"
        title={`What ${group.name} plays on ${stage.name}`}
        stacked={notSetUp && !leftOut}
      >
        {leftOut ? (
          <span className="group-left-out">
            <SettingText>left out</SettingText>
            <Button
              look="text"
              title={`${group.name} warns again on ${stage.name} while it is not set up`}
              onClick={() => commands.setGroupLeftOut(group.id, false)}
            >
              take in
            </Button>
          </span>
        ) : notSetUp ? (
          <span className="group-not-set-up">
            <span className="group-not-set-up-line">
              <WarningMark title={notSetUpTitle(stage.name)} />
              <span className="group-not-set-up-text">not set up on {stage.name}</span>
            </span>
            <span className="group-set-up-keys">
              {inAssign ? null : (
                <Button
                  look="text"
                  title={`Open ${group.name} in assign, where it is filled`}
                  onClick={() => openGroup(group.id)}
                >
                  open in assign
                </Button>
              )}
              <Button
                look="text"
                title={`Leave ${group.name} out on ${stage.name}: the venue has nothing for it`}
                onClick={() => commands.setGroupLeftOut(group.id, true)}
              >
                leave out
              </Button>
            </span>
          </span>
        ) : (
          <SettingText>
            {held} of {ofKind} {kindWord}
          </SettingText>
        )}
      </SettingRow>
      {asTrack || !grid || isSceneGroup(group) ? null : (
        <SettingRow
          label="size"
          fieldKey={
            <Button
              look="field"
              className="field-word-key"
              title="Swap columns and rows"
              onClick={() => commands.flipGroup(group.id)}
            >
              flip
            </Button>
          }
          stacked
        >
          <NumberFieldGroup ariaLabel="Size in columns and rows">
            <NumberField
              form="part"
              partName="columns"
              value={grid.columns}
              min={1}
              max={Math.floor(maxCells / grid.rows)}
              ariaLabel="Columns"
              title="Columns; new ones come empty on the right, and only empty ones can go"
              onChange={(columns) => commands.resizeGroup(group.id, columns, grid.rows)}
            />
            <NumberField
              form="part"
              partName="rows"
              value={grid.rows}
              min={1}
              max={Math.floor(maxCells / grid.columns)}
              ariaLabel="Rows"
              title="Rows; new ones come empty at the bottom, and only empty ones can go"
              onChange={(rows) => commands.resizeGroup(group.id, grid.columns, rows)}
            />
          </NumberFieldGroup>
        </SettingRow>
      )}
      {!asTrack && !notSetUp && group.content.type === 'motion'
        ? MOTION_INVERTS[group.content.motionMapping].map(({ key, name, turns }) => (
            <SettingRow
              key={key}
              label={`invert ${name}`}
              title={`Turns ${turns} around on ${stage.name}, for heads that hang the other way here`}
            >
              <OnOffSwitch
                on={invert[key]}
                ariaLabel={`Invert ${name} on ${stage.name}`}
                onChange={(on) => setInvert({ ...invert, [key]: on })}
              />
            </SettingRow>
          ))
        : null}
    </SettingSection>
  );
}

const NO_MASK = 'none';

const MASK_AXIS_OPTIONS: { value: ZoneAxis | typeof NO_MASK; label: string }[] = [
  { value: NO_MASK, label: 'none' },
  { value: 'width', label: 'width' },
  { value: 'depth', label: 'depth' },
  { value: 'height', label: 'height' },
];

const MASK_SHAPE_OPTIONS: { value: MaskShape; label: string }[] = [
  { value: 'linear', label: 'linear' },
  { value: 'mirrored', label: 'mirrored' },
];

/** The mask of a group with a zone, along one axis of its box. */
function MaskSection({ group, mask }: { group: Group; mask: Mask | undefined }) {
  return (
    <SettingSection head="mask">
      <SettingRow label="axis" title="The axis of the zone box the mask falls off along">
        <SelectInput
          value={mask?.axis ?? NO_MASK}
          options={MASK_AXIS_OPTIONS}
          ariaLabel="Axis of the mask"
          onChange={(axis) =>
            commands.setGroupMask(
              group.id,
              axis === NO_MASK
                ? undefined
                : {
                    axis: axis as ZoneAxis,
                    shape: mask?.shape ?? 'linear',
                    reverse: mask?.reverse ?? false,
                  },
            )
          }
        />
      </SettingRow>
      {mask ? (
        <>
          <SettingRow
            label="shape"
            title="Linear: from nothing at the start of the axis to full at its end. Mirrored: full in the middle of the box, nothing at both faces."
          >
            <SegmentedControl
              options={MASK_SHAPE_OPTIONS}
              selected={mask.shape}
              ariaLabel="Shape of the mask"
              onSelect={(shape) =>
                commands.setGroupMask(group.id, { ...mask, shape: shape as MaskShape })
              }
            />
          </SettingRow>
          <SettingRow label="reverse" title="Turns the mask around: full where it was nothing">
            <OnOffSwitch
              on={mask.reverse}
              ariaLabel="Reverse the mask"
              onChange={(reverse) => commands.setGroupMask(group.id, { ...mask, reverse })}
            />
          </SettingRow>
        </>
      ) : null}
    </SettingSection>
  );
}
