import { useEffect, useState, type ReactNode } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { EmptyState } from '../../atoms/EmptyState';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { useDropTarget } from '../../hooks/useDropTarget';
import { blendModeLabel } from '../../lib/blendModeLabel';
import { cx } from '../../lib/cx';
import { INSTANCE_MIME } from '../../lib/dragTypes';
import {
  blendFactorsText,
  chainValue,
  channelRoleLabel,
  channelsText,
  endStopText,
  fxChainSkipLabel,
  percentText,
  singleText,
} from '../../lib/fxChainLabels';
import {
  hueText,
  NEUTRAL_HUE,
  NEUTRAL_SCALE,
  NEUTRAL_SPEED,
  scaleText,
  speedText,
} from '../../lib/mixerKnobs';
import { siblingNumbers } from '../../lib/siblingNames';
import { FxChainCard, type FxChainRow } from '../../molecules/FxChainCard';
import type {
  CapabilityInstance,
  ParameterSample,
  Fixture,
  FixtureType,
  FxChainMix,
  FxChainOutputView,
  FxChainTrack,
  FxChainView,
  Group,
  Track,
} from '../../protocol/wireTypes';
import { groupScenes, sceneLabels, sceneOfClip } from '../../show/clipContent';
import {
  capabilityInstanceKind,
  capabilityInstanceLabel,
  capabilityNumber,
  findCapabilityInstance,
  fixtureTypeOf,
  type StageFixtures,
} from '../../show/fixtureDisplay';
import { channelsOf, findCapability, isMixed, type HeldBy } from '../../show/fixtureParts';
import { byGroupType, isEffectGroup } from '../../show/groupTypes';
import { shownSceneId } from '../../show/liveControls';
import { trackClips } from '../../show/trackClips';
import { commands } from '../../state/commands';
import {
  useEngineStore,
  useLiveStore,
  useLiveStoreApi,
  useShownMixerValue,
} from '../../state/connectedStores';
import { mixFxChain, type StageMix } from '../../state/liveStore';
import { useUiStore } from '../../state/uiStore';
import { useActiveProgram, useActiveStage, useAllGroups } from '../../state/useShowViews';
import { accentColorCss } from '../../theme/colorPalette';
import { openClip } from '../track/openClip';

/** The figures change ten times a second, so they can be read. The gauges follow every frame. */
const TEXT_REFRESH_MS = 100;

const isCapabilityDrag = (e: { dataTransfer: DataTransfer }) =>
  Array.from(e.dataTransfer.types).includes(INSTANCE_MIME);

/** The capability that the chain explains. */
type Explained = {
  fixture: Fixture;
  fixtureType: FixtureType;
  capability: CapabilityInstance;
};

/** Null once it is gone. */
function explainedOn(stage: StageFixtures, instanceId: string): Explained | null {
  const found = findCapabilityInstance(stage.fixtures, instanceId);
  const fixtureType = found && fixtureTypeOf(stage.fixtureTypes, found.fixture);
  return found && fixtureType
    ? { fixture: found.fixture, fixtureType, capability: found.capability }
    : null;
}

/** For the bar and the cards. */
function explainedLabel(explained: Explained): string {
  return capabilityInstanceLabel(explained.fixtureType, explained.capability);
}

/** The one picked last, as long as the stage has it. */
function useExplained(): Explained | null {
  const stage = useActiveStage();
  const liveInstance = useUiStore((s) => s.liveInstance);
  return liveInstance ? explainedOn(stage, liveInstance.instanceId) : null;
}

/** `fx chain 1 RGBW PAR ◐ Dim`, or only `fx chain`. */
export function FxChainTitle() {
  const shown = useExplained();
  return (
    <WorkspaceBarTitle
      kind="fx chain"
      name={shown ? `${explainedNumber(shown)} ${shown.fixtureType.name}` : undefined}
      after={
        shown ? (
          <>
            <span className="workspace-bar-symbol">
              <TypeSymbolOf explained={shown} />
            </span>
            <span className="workspace-bar-name shortens">{explainedLabel(shown)}</span>
          </>
        ) : undefined
      }
    />
  );
}

/**
 * The FX Chain in the Inspector of `monitor`, for the capability picked last there. Shows the blind mix while
 * the stage does (`shownMix`).
 */
export function FxChain() {
  const mix = useLiveStore((s) => s.shownMix);
  const stage = useActiveStage();
  const selectFixture = useUiStore((s) => s.selectFixture);
  const drop = useDropTarget(isCapabilityDrag, (e) => {
    const found = findCapabilityInstance(stage.fixtures, e.dataTransfer.getData(INSTANCE_MIME));
    if (found) selectFixture(found.fixture.id, found.capability.id);
  });
  const shown = useExplained();
  return (
    <section
      className={cx('fx-chain', drop.over && 'is-drop')}
      aria-label="FX Chain"
      {...drop.handlers}
    >
      {shown ? (
        <FxChainCards explained={shown} mix={mix} />
      ) : (
        <EmptyState>select a fixture to see its fx chain</EmptyState>
      )}
    </section>
  );
}

function TypeSymbolOf({ explained }: { explained: Explained }) {
  const kind = explainedKind(explained);
  return kind ? <TypeSymbol type={kind} /> : null;
}

/** Null once its type lacks it. */
function explainedKind(explained: Explained): HeldBy | null {
  return capabilityInstanceKind(explained.fixtureType, explained.capability);
}

/** The first channel of a Generic capability; null for a Dim, Color or Motion. */
function explainedChannel(explained: Explained): number | null {
  const capability = findCapability(explained.fixtureType, explained.capability.capabilityId);
  if (!capability || isMixed(capability)) return null;
  return channelsOf(capability)[0] ?? null;
}

/** With its cell if needed (`15.3`). */
function explainedNumber(explained: Explained): string {
  return capabilityNumber(explained);
}

/**
 * The chain at most ten times a second. It follows the live messages and not a timer, because Chromium slows
 * timers down in background windows.
 */
function useFxChainText(mix: StageMix): FxChainView | null {
  const live = useLiveStoreApi();
  const [chain, setChain] = useState(() => mixFxChain(live.getState(), mix));
  useEffect(() => {
    let takenAt = 0;
    // After a switch of the mix the next message counts, even if its chain has not changed.
    let taken: FxChainView | null | undefined = undefined;
    return live.subscribe((state) => {
      const now = performance.now();
      const chain = mixFxChain(state, mix);
      if (chain === taken || now - takenAt < TEXT_REFRESH_MS) return;
      takenAt = now;
      taken = chain;
      setChain(chain);
    });
  }, [live, mix]);
  return chain;
}

/** By the kind of a value. */
const MIXED_OF_VALUE: Partial<Record<FxChainMix['kind'], HeldBy>> = {
  dim: 'dim',
  color: 'color',
  motion: 'motion',
};

/**
 * The cards of the chain in the order in which the engine computes: the base value, the tracks, the master,
 * and `output`, which stays fixed at the bottom. For a Generic capability these are all tracks that can write
 * its channel.
 */
function FxChainCards({ explained, mix }: { explained: Explained; mix: StageMix }) {
  const instanceId = explained.capability.id;
  const program = useActiveProgram();
  const groups = useAllGroups();
  const live = useLiveStoreApi();
  const liveChain = useLiveStore((s) => mixFxChain(s, mix));
  const textChain = useFxChainText(mix);
  // The engine computes the chain only for this instance. All windows share the focus, so when another window
  // drops it, this one asks again.
  useEffect(() => {
    commands.setFxChainFocus(instanceId);
    const unsubscribe = live.subscribe((state, before) => {
      if (before.fxChain !== null && state.fxChain === null) {
        commands.setFxChainFocus(instanceId);
      }
    });
    return () => {
      unsubscribe();
      commands.setFxChainFocus(null);
    };
  }, [instanceId, live]);

  // The chain of another instance does not count.
  const gauges = liveChain?.instanceId === instanceId ? liveChain : null;
  const text = textChain?.instanceId === instanceId ? textChain : gauges;
  const kind = explainedKind(explained);
  const ofChannel = kind === null || kind === 'fixture';
  const numbers = siblingNumbers(groups, byGroupType);
  // A track can have several entries, so they match by index.
  const gaugeOf = (index: number, trackId: string) => {
    const entry = gauges?.tracks[index];
    return entry?.trackId === trackId ? entry.mix : undefined;
  };
  const baseMix: FxChainMix = text?.base ?? { kind: 'empty' };
  const tracks = text?.tracks ?? [];
  // Dim, Color and Motion have a start value, other channels a default.
  const mixedBelow =
    !ofChannel || (text !== null && MIXED_OF_VALUE[text.afterMaster.kind] !== undefined);
  const mixedCount = ofChannel
    ? tracks.filter((entry) => MIXED_OF_VALUE[entry.mix.kind] !== undefined).length
    : tracks.length;
  const trackCard = (entry: FxChainTrack, index: number) => {
    const track = program.tracks.find((item) => item.id === entry.trackId);
    const group = groups.find((item) => item.id === track?.groupId);
    if (!track || !group) return null;
    return (
      <Wired key={`${entry.trackId}/${index}`}>
        <TrackCard
          entry={entry}
          track={track}
          group={group}
          number={numbers.get(group.id)}
          programId={program.id}
          gauge={gaugeOf(index, entry.trackId)}
        />
      </Wired>
    );
  };

  return (
    <>
      <div className="fx-chain-scroll">
        <FxChainCard
          kind="base"
          name={mixedBelow ? 'start' : 'default'}
          tag={text?.baseBlindFull ? 'blind' : undefined}
          value={chainValue(baseMix)}
          gauge={gauges?.base}
          title={
            text?.baseBlindFull
              ? 'No blind group holds this Dim, so blind shows it full.'
              : mixedBelow
                ? 'The start value below every track: Dim 0 %, Color white, Motion home'
                : 'What the channel sends while no track plays it'
          }
        />
        {tracks.slice(0, mixedCount).map((entry, index) => trackCard(entry, index))}
        {text ? (
          <MasterCard
            kind={ofChannel ? (MIXED_OF_VALUE[text.afterMaster.kind] ?? null) : kind}
            afterMaster={text.afterMaster}
            gauge={gauges?.afterMaster}
          />
        ) : null}
        {tracks.slice(mixedCount).map((entry, index) => trackCard(entry, mixedCount + index))}
        <span className="fx-chain-wire is-tail" />
      </div>
      <div className="fx-chain-pinned">
        <span className="fx-chain-wire is-into" />
        <OutputCard
          explained={explained}
          kind={kind}
          output={text?.output ?? null}
          afterMaster={text?.afterMaster ?? null}
          gauge={gauges?.output.mix}
          mix={mix}
        />
      </div>
    </>
  );
}

/** Draws the line from the card before it. */
function Wired({ children }: { children: ReactNode }) {
  return (
    <>
      <span className="fx-chain-wire" />
      {children}
    </>
  );
}

/**
 * A track with its clip, its settings and the value after it. A click selects the clip, or the track if there
 * is none.
 */
function TrackCard({
  entry,
  track,
  group,
  number,
  programId,
  gauge,
}: {
  entry: FxChainTrack;
  track: Track;
  group: Group;
  number: number | undefined;
  programId: string;
  gauge: FxChainMix | undefined;
}) {
  const showTrack = useUiStore((s) => s.showTrack);
  const sceneSamples = useLiveStore(
    useShallow((s) =>
      s.liveControls.filter((item) => item.trackId === track.id && item.parameter === 'scene'),
    ),
  );
  const mix = isEffectGroup(group) ? group.content.mix : null;
  const speed = useShownMixerValue(
    { knob: 'speed', groupId: group.id },
    mix?.speed ?? NEUTRAL_SPEED,
  );
  const scale = useShownMixerValue(
    { knob: 'scale', groupId: group.id },
    mix?.scale ?? NEUTRAL_SCALE,
  );
  const clip = entry.clip
    ? trackClips(track).find((item) => item.id === entry.clip?.id)
    : undefined;
  const onClick = () => {
    if (entry.clip)
      openClip({
        programId,
        trackId: track.id,
        clipId: entry.clip.id,
        onPad: entry.clip.source === 'pad',
      });
    else showTrack(group.id);
  };
  const common = {
    name: group.name,
    number,
    accent: accentColorCss(group.color),
    tag: entry.clip?.source === 'pad' ? 'pad' : undefined,
    title: clip ? `Select clip ${clip.name}` : `Go to track ${group.name}`,
    onClick,
  };
  if (entry.skipReason)
    return <FxChainCard kind="off" sub={fxChainSkipLabel(entry.skipReason)} {...common} />;

  const sceneSetting = clip && sceneOfClip(clip);
  let rows: FxChainRow[];
  if (sceneSetting && clip) {
    const name = sceneNameNow(track.id, clip.id, sceneSetting.sceneId, group, sceneSamples);
    rows = [
      { kind: 'pairs', left: { key: 'scene', value: name, moved: true, word: true } },
      { kind: 'empty' },
      { kind: 'empty' },
    ];
  } else {
    const blend = {
      key: 'blend',
      value: percentText(entry.blend.blend),
      moved: entry.blend.blend < 1,
    };
    const factors = blendFactorsText(entry.blend);
    const masked = group.holds.kind === 'zone' && group.holds.mask !== undefined;
    rows = [
      {
        kind: 'pairs',
        left: {
          key: 'mode',
          value: clip ? blendModeLabel(clip.blendMode).toLowerCase() : '-',
          moved: true,
          word: true,
        },
        right: masked
          ? { key: 'mask', value: percentText(entry.mask), moved: entry.mask < 1 }
          : undefined,
      },
      {
        kind: 'pairs',
        left: { key: 'speed', value: speedText(speed), moved: speed !== NEUTRAL_SPEED },
        right: { key: 'scale', value: scaleText(scale), moved: scale !== NEUTRAL_SCALE },
      },
      factors ? { kind: 'pairNote', left: blend, note: factors } : { kind: 'pairs', left: blend },
    ];
  }
  const after = chainValue(entry.mix);
  const before = singleText(chainValue(entry.played));
  return (
    <FxChainCard
      kind="track"
      sub={clip?.name}
      rows={rows}
      value={after}
      before={before !== null && before !== singleText(after) ? before : null}
      gauge={gauge}
      {...common}
    />
  );
}

/** Follows its curve. */
function sceneNameNow(
  trackId: string,
  clipId: string,
  setting: Parameters<typeof shownSceneId>[1],
  group: Group,
  samples: readonly ParameterSample[],
): string {
  const scenes = groupScenes(group);
  const sceneIds = scenes.map((scene) => scene.id);
  const target = { trackId, clipId, parameter: 'scene' as const };
  const sceneId = shownSceneId(target, setting, sceneIds, samples, {});
  return sceneLabels(scenes)[sceneIds.indexOf(sceneId ?? '')] ?? '';
}

/**
 * The master strip and the value after it. What has no effect on this capability is faded. `kind` is the Dim,
 * Color or Motion whose value it shows.
 */
function MasterCard({
  kind,
  afterMaster,
  gauge,
}: {
  kind: HeldBy | null;
  afterMaster: FxChainMix;
  gauge: FxChainMix | undefined;
}) {
  const stored = useEngineStore((s) => s.show.master);
  const speed = useShownMixerValue({ knob: 'masterSpeed' }, stored.speed);
  const hue = useShownMixerValue({ knob: 'masterHue' }, stored.hue);
  const masterDim = useShownMixerValue({ knob: 'masterDim' }, stored.masterDim);
  const speedActs = speed !== NEUTRAL_SPEED;
  const hueActs = kind === 'color' && hue !== NEUTRAL_HUE;
  const masterDimActs = kind === 'dim' && masterDim < 1;
  return (
    <Wired>
      <FxChainCard
        kind="master"
        name="master"
        rows={[
          {
            kind: 'pairs',
            left: { key: 'speed', value: speedText(speed), moved: speedActs },
            right: { key: 'hue', value: hueText(hue), moved: hueActs },
          },
          {
            kind: 'keyEnd',
            pair: { key: 'master dim', value: percentText(masterDim), moved: masterDimActs },
          },
        ]}
        value={chainValue(afterMaster)}
        gauge={gauge}
      />
    </Wired>
  );
}

/**
 * What goes out: the channels, everything that acts after the master, and the value read back from the bytes.
 */
function OutputCard({
  explained,
  kind,
  output,
  afterMaster,
  gauge,
  mix,
}: {
  explained: Explained;
  kind: HeldBy | null;
  output: FxChainOutputView | null;
  afterMaster: FxChainMix | null;
  gauge: FxChainMix | undefined;
  mix: StageMix;
}) {
  const stage = useActiveStage();
  const showInFxChain = useUiStore((s) => s.showInFxChain);
  const channels = output?.channels ?? [];
  // A click on the name explains that capability instead.
  const linked = (instanceId: string) => {
    const found = explainedOn(stage, instanceId);
    if (!found) return null;
    const label = explainedLabel(found);
    const other = found.fixture.id !== explained.fixture.id;
    return { found, name: other ? `${explainedNumber(found)} ${label}` : label };
  };
  const linkName = (instanceId: string) => linked(instanceId)?.name ?? '';
  const link = (instanceId: string): ReactNode => {
    const target = linked(instanceId);
    if (!target) return null;
    const { found, name } = target;
    return (
      <button
        type="button"
        className="fx-chain-link"
        onClick={() => showInFxChain(found.fixture.id, found.capability.id)}
      >
        {name}
      </button>
    );
  };
  // The capability whose range holds the value of a shared channel.
  const channel = explainedChannel(explained);
  const shared =
    channel !== null &&
    explained.fixtureType.capabilities.filter((item) => channelsOf(item).includes(channel)).length >
      1;
  const lies = shared && output?.byteInstanceId && linkName(output.byteInstanceId);
  const sub =
    [channelsText(channels), lies].filter(Boolean).join(' · ') ||
    (kind === 'dim' && output ? 'on the color' : output ? 'no channel' : null);
  // `words` is the plain text for the tooltip.
  const notes: { shown: ReactNode; words: string }[] = [];
  const note = (words: string, shown: ReactNode = words) => notes.push({ shown, words });
  if (output?.blackout) note('blackout');
  if (output?.held === 'aiming') note('held while aiming');
  if (output?.held === 'check') note('held by the check');
  if (output?.held === 'test') note('held by the test');
  if (output?.setBy) note(`set by ${linkName(output.setBy)}`, <>set by {link(output.setBy)}</>);
  if (output?.dim && output.dim.level < 0.995) {
    const word = output.dim.level < 0.005 ? 'dark' : 'dimmed';
    const level = percentText(output.dim.level);
    note(
      `${word}: ${linkName(output.dim.instanceId)} ${level}`,
      <>
        {word}: {link(output.dim.instanceId)} {level}
      </>,
    );
  }
  const endStop = afterMaster && endStopText(afterMaster);
  if (endStop) note(endStop);
  const bytes = channels.map((channel) => (
    <span key={channel.address} className="fx-chain-byte">
      <span className="fx-chain-byte-label">{channelRoleLabel(channel.role)}</span>
      {channel.byte}
    </span>
  ));
  const line = (index: number): FxChainRow => {
    const shown = notes[index];
    return shown === undefined
      ? { kind: 'empty' }
      : { kind: 'line', content: shown.shown, tone: 'note' };
  };
  // From the third note on they fold into `+n more`.
  const hidden = notes.slice(1);
  const secondLine: FxChainRow =
    notes.length > 2
      ? {
          kind: 'line',
          content: (
            <span title={hidden.map((item) => item.words).join('\n')}>+{hidden.length} more</span>
          ),
          tone: 'note',
        }
      : line(1);
  return (
    <FxChainCard
      kind="output"
      name="output"
      sub={sub}
      rows={[line(0), secondLine, { kind: 'line', content: bytes, tone: 'bytes' }]}
      value={output ? chainValue(output.mix) : undefined}
      gauge={gauge}
      title={
        mix === 'blind'
          ? 'What the blind groups would send; nothing of it goes out'
          : 'What goes out on DMX'
      }
    />
  );
}
