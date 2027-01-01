import { Button } from '../../atoms/Button';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { SettingRow } from '../../atoms/SettingRow';
import { NumberFieldGroup, NumberFieldPartText } from '../../molecules/NumberFieldGroup';
import type { PatchAddress } from '../../protocol/wireTypes';
import type { CheckAnswer, CheckedFixture } from '../../show/checkAnswers';
import { channelCountOf } from '../../show/fixtureParts';
import { freeAddressBeside, patchAddressText } from '../../show/fixturePatch';
import {
  BEAM_WAYS,
  BEAM_WAY_LABELS,
  motionOf,
  testDegrees,
  waysAcross,
  type BeamWay,
} from '../../show/mountingFinder';
import {
  applyFoundRotation,
  changeTypeOfFixture,
  foundRotation,
  moveFixtureTo,
} from '../../state/checkFixes';
import { useEngineStore } from '../../state/connectedStores';
import { answerMounting, moveHeadAgain } from '../../state/fixtureCheck';
import type { MountingAnswers } from '../../state/uiSlices/checkSlice';
import { FixtureTypeRow } from '../inspector/FixtureInspectorBody';

/** What can be corrected after an answer: the mounting of a head, or the address and the type. */
export function CheckFixes({
  mounting,
  asked,
  given,
}: {
  mounting: MountingAnswers;
  asked: CheckedFixture;
  given: CheckAnswer | undefined;
}) {
  const { fixture, fixtureType } = asked;
  if (given === 'movesOtherwise') return <MountingRows mounting={mounting} asked={asked} />;
  return (
    <>
      {given && given !== 'asOnStage' ? (
        <AddressRow asked={asked} byChannel={given === 'lightsOtherwise'} />
      ) : null}
      {given === 'lightsOtherwise' || given === 'none' ? (
        <FixtureTypeRow fixture={fixture} onChange={changeTypeOfFixture} />
      ) : null}
      {motionOf(fixtureType) ? (
        <SettingRow label="head">
          <Button look="text" title="The head moves again" onClick={moveHeadAgain}>
            again
          </Button>
        </SettingRow>
      ) : null}
    </>
  );
}

/** Moves the fixture to this address and asks again. */
function AddressKey({ to, title }: { to: PatchAddress | null; title: string }) {
  return to ? (
    <Button look="text" title={title} onClick={() => moveFixtureTo(to)}>
      {patchAddressText(to)}
    </Button>
  ) : null;
}

/**
 * A fixture that lights otherwise may be a channel off, so `byChannel` offers the channels beside it. Else the
 * next free places. Taken addresses are never offered.
 */
function AddressRow({
  asked: { fixture, fixtureType },
  byChannel,
}: {
  asked: CheckedFixture;
  byChannel: boolean;
}) {
  const lastAddress = useEngineStore((s) => s.catalog.show.lastAddress);
  const patches = useEngineStore((s) => s.fixturePatches);
  const footprint = Math.max(1, channelCountOf(fixtureType));
  const beside = (direction: -1 | 1): PatchAddress | null =>
    freeAddressBeside(patches, fixture, footprint, {
      step: direction * (byChannel ? 1 : footprint),
      tries: byChannel ? 1 : lastAddress,
      lastAddress,
    });
  const moves = (way: 'earlier' | 'later') =>
    byChannel ? `Patches it one channel ${way}` : `Patches it ${way}, where it has room`;
  return (
    <SettingRow label="address">
      <span className="check-keys">
        <AddressKey to={beside(-1)} title={moves('earlier')} />
        <span className="check-address">{patchAddressText(fixture.startAddress)}</span>
        <AddressKey to={beside(1)} title={moves('later')} />
      </span>
    </SettingRow>
  );
}

const wayOptions = (ways: readonly BeamWay[]) =>
  ways.map((way) => ({ value: way, label: BEAM_WAY_LABELS[way] }));

const PAN_TURNS = [
  { value: 'clockwise', label: 'clockwise' },
  { value: 'counterclockwise', label: 'counterclockwise' },
] as const;

/**
 * Three questions after `moves otherwise`: the direction of the beam at rest, after a tilt, and the direction of
 * the pan. Then the resulting rotation, which `apply` writes.
 */
function MountingRows({
  mounting,
  asked: { fixtureType },
}: {
  mounting: MountingAnswers;
  asked: CheckedFixture;
}) {
  const motion = motionOf(fixtureType);
  if (!motion) return null;
  // A positive pan turns counterclockwise seen from the base.
  const asTyped = testDegrees(motion.pan) > 0 ? 'counterclockwise' : 'clockwise';
  const turn = PAN_TURNS.find(({ value }) => (value === asTyped) === mounting.pansAsTyped);
  const rotation = foundRotation(fixtureType, mounting);
  return (
    <>
      <SettingRow label="beam at rest" stacked>
        <SegmentedControl
          options={wayOptions(BEAM_WAYS)}
          selected={mounting.home}
          ariaLabel="Where the beam goes at rest"
          onSelect={(home) => answerMounting({ home })}
        />
      </SettingRow>
      {mounting.home ? (
        <SettingRow label="beam tilted" stacked>
          <SegmentedControl
            options={wayOptions(waysAcross(mounting.home))}
            selected={mounting.tilted}
            ariaLabel={`Where the beam goes tilted ${Math.abs(testDegrees(motion.tilt))}°`}
            onSelect={(tilted) => answerMounting({ tilted })}
          />
        </SettingRow>
      ) : null}
      {mounting.tilted ? (
        <SettingRow label="pan turns" stacked>
          <SegmentedControl
            options={PAN_TURNS}
            selected={turn?.value ?? null}
            ariaLabel="Which way the head pans, seen from its base"
            onSelect={(value) => answerMounting({ pansAsTyped: value === asTyped })}
          />
          <Button look="text" title="The head pans again" onClick={moveHeadAgain}>
            again
          </Button>
        </SettingRow>
      ) : null}
      {rotation ? (
        <SettingRow label="rotation" stacked>
          <NumberFieldGroup ariaLabel="Rotation found" found>
            <NumberFieldPartText partName="x">{`${rotation.rotationXDeg}°`}</NumberFieldPartText>
            <NumberFieldPartText partName="y">{`${rotation.rotationYDeg}°`}</NumberFieldPartText>
            <NumberFieldPartText partName="z">{`${rotation.rotationZDeg}°`}</NumberFieldPartText>
          </NumberFieldGroup>
          <Button
            look="text"
            title={
              mounting.pansAsTyped
                ? 'Writes the rotation'
                : 'Writes the rotation and swaps the pan ends of the type'
            }
            onClick={applyFoundRotation}
          >
            apply
          </Button>
        </SettingRow>
      ) : null}
    </>
  );
}
