import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { Button } from '../../atoms/Button';
import { CommitField } from '../../atoms/CommitField';
import { Tooltip } from '../../atoms/Tooltip';
import { useHoverTooltip } from '../../hooks/useHoverTooltip';
import { BLACKOUT_KEY, KEY_COMMANDS, SETTINGS_KEY, WORKSPACE_KEYS } from '../../lib/keyCommands';
import { cx } from '../../lib/cx';
import { isDesktopApp } from '../../lib/desktopApp';
import { meterError, parseMeter } from '../../lib/meter';
import { midiInputName } from '../../lib/midiInput';
import { unitDecimals, unitFigure } from '../../lib/unitDecimals';
import { ContextMenu } from '../../molecules/ContextMenu';
import { VolumeKnob } from '../../molecules/VolumeKnob';
import { MetronomeLamps } from '../../molecules/MetronomeLamps';
import { NumberField } from '../../molecules/NumberField';
import { ReadoutField } from '../../molecules/ReadoutField';
import { TapKeys } from '../../molecules/TapKeys';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { useAudioRest } from '../../state/useAudioRest';
import { useActiveTempoMap } from '../../state/useShowViews';
import { formatBarPosition, meterText } from '../../show/tempoMap';
import type { TempoSource } from '../../protocol/wireTypes';
import { useUiStore } from '../../state/uiStore';
import { WORKSPACE_TABS, type SelectingWorkspace } from '../../state/uiLayout';
import { ProgramChoice } from './ProgramChoice';

function formatClock(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

/** In bars; the tooltip has the time. */
function PositionReadout() {
  const playhead = useLiveStore((s) => s.playhead);
  const seconds = useLiveStore((s) => s.playheadSeconds);
  const map = useActiveTempoMap();
  const tooltip = useHoverTooltip(true);
  return (
    <span className="pos-readout mono" {...tooltip.handlers}>
      {formatBarPosition(map, playhead)}
      {tooltip.anchor && <Tooltip anchor={tooltip.anchor} text={`${formatClock(seconds)} min`} />}
    </span>
  );
}

/** On its own, so the frames of the live message do not render the whole bar. */
function LiveMetronomeLamps({ playing }: { playing: boolean }) {
  const beatInBar = useLiveStore((s) => s.beatInBar);
  return <MetronomeLamps beatInBar={beatInBar} playing={playing} />;
}

/**
 * The current tempo. A typed one goes to the last marker at or before the playhead that sets a tempo, or
 * with taps to the tapped tempo, which the program does not know. The MIDI clock and Link bring their own.
 */
function TempoReadout({ source }: { source: TempoSource }) {
  const programRules = useEngineStore((s) => s.catalog.program);
  const input = useEngineStore((s) => s.session.prefs.programControl.input);
  const bpm = useLiveStore((s) => s.bpm);
  const value = unitFigure(bpm, 'bpm');
  if (source === 'midiClock') {
    return (
      <ReadoutField
        value={value}
        unit="midi"
        title={input ? `Tempo from MIDI clock, ${midiInputName(input)}` : 'Tempo from MIDI clock'}
        className="transport-tempo"
      />
    );
  }
  if (source === 'link') {
    return (
      <ReadoutField
        value={value}
        unit="link"
        title="Tempo from Ableton Link"
        className="transport-tempo"
      />
    );
  }
  const taps = source === 'tap';
  return (
    <ReadoutField
      value={value}
      unit={taps ? 'tap' : 'bpm'}
      title={taps ? 'Tapped tempo' : 'Tempo at the playhead'}
      className="transport-tempo"
      editor={(close) => (
        <NumberField
          value={bpm}
          min={programRules.minBpm}
          max={programRules.maxBpm}
          decimals={unitDecimals('bpm', 0)}
          ariaLabel={taps ? 'Tapped tempo in bpm' : 'Tempo at the playhead in bpm'}
          typing
          onTypingEnd={close}
          onChange={taps ? commands.setTappedTempo : commands.setTempoAtPlayhead}
        />
      )}
    />
  );
}

/** The meter at the playhead. A typed one replaces the meter that applies there. */
function MeterReadout() {
  const programRules = useEngineStore((s) => s.catalog.program);
  const numerator = useLiveStore((s) => s.meterNumerator);
  const denominator = useLiveStore((s) => s.meterDenominator);
  const text = meterText(numerator, denominator);
  return (
    <ReadoutField
      value={text}
      title="Meter at the playhead"
      className="transport-meter"
      editor={(close) => (
        <CommitField
          className="value-field"
          value={text}
          ariaLabel="Meter at the playhead, as 7/8"
          autoFocus
          selectOnMount
          check={{ field: 'Meter', refusal: (typed) => meterError(typed, programRules) }}
          onCommit={(typed) => {
            const meter = parseMeter(typed);
            if (meter) commands.setMeterAtPlayhead(meter.num, meter.den);
          }}
          onEscape={close}
          onBlurDone={close}
        />
      )}
    />
  );
}

/** The tooltips. */
const TAB_TITLES: Record<SelectingWorkspace, string> = {
  arrange: 'Arrange: the program on a timeline',
  perform: 'Perform: launch clips live',
  monitor: 'Monitor: the light on the stage and where it comes from',
  effect: 'Effect: the graph of an effect',
  patch: 'Patch: the stage, its fixtures and their types',
  assign: 'Assign: what the groups and zones hold on the stage',
};

/** From left to right. */
const TAB_ORDER: readonly SelectingWorkspace[] = WORKSPACE_TABS.flat();

type TabMenu = { x: number; y: number; workspace: SelectingWorkspace };

function WorkspaceTab({
  workspace,
  place,
  active,
  onMenu,
}: {
  workspace: SelectingWorkspace;
  /** For the delay of its animation. */
  place: number;
  active: boolean;
  onMenu: (menu: TabMenu) => void;
}) {
  const setWorkspace = useUiStore((s) => s.setWorkspace);
  const tooltip = useHoverTooltip(true);
  return (
    <button
      type="button"
      role="tab"
      aria-selected={active}
      aria-keyshortcuts={WORKSPACE_KEYS[workspace].cap}
      className={cx('workspace-tab', active && 'is-active')}
      style={{ '--tab-place': place } as CSSProperties}
      data-tour={`tab/${workspace}`}
      onClick={() => setWorkspace(workspace)}
      onContextMenu={(e) => {
        if (!isDesktopApp) return;
        e.preventDefault();
        onMenu({ x: e.clientX, y: e.clientY, workspace });
      }}
      {...tooltip.handlers}
    >
      {workspace}
      {tooltip.anchor && (
        <Tooltip
          anchor={tooltip.anchor}
          text={TAB_TITLES[workspace]}
          shortcut={WORKSPACE_KEYS[workspace]}
        />
      )}
    </button>
  );
}

/** So the animation plays only once per window. */
let switchedOn = false;

/** In layers, so that `transport.css` can animate the letters one after another. */
function Wordmark() {
  const src = `${import.meta.env.BASE_URL}brand/lumeton-wordmark-outlined.svg`;
  return (
    <span className="app-wordmark">
      <img className="app-wordmark-dark" src={src} alt="" />
      <span className="app-wordmark-glow">
        <img className="app-wordmark-ring" src={src} alt="" />
      </span>
      <img className="app-wordmark-letters" src={src} alt="Lumeton" />
      <img className="app-wordmark-ring" src={src} alt="" />
    </span>
  );
}

/**
 * The wordmark opens the settings, the tabs switch the workspace. In the desktop app a right-click on a tab
 * opens a new window.
 */
function WorkspaceTabs() {
  const workspace = useUiStore((s) => s.workspace);
  const openSettings = useUiStore((s) => s.openSettings);
  const [menu, setMenu] = useState<TabMenu | null>(null);
  const [switchesOn] = useState(() => !switchedOn);
  useEffect(() => {
    switchedOn = true;
  }, []);
  return (
    <div className={cx('transport-left', switchesOn && 'is-switching-on')}>
      <Button
        className={cx('transport-brand', workspace === 'settings' && 'is-active')}
        title="Settings"
        shortcut={SETTINGS_KEY}
        onClick={() => openSettings()}
      >
        <Wordmark />
      </Button>
      <nav className="workspace-tabs" role="tablist" aria-label="Workspace">
        {WORKSPACE_TABS.map((group, index) => (
          <span key={group[0]} className="workspace-tab-group">
            {index > 0 ? <span className="workspace-tabs-gap" aria-hidden /> : null}
            {group.map((id) => (
              <WorkspaceTab
                key={id}
                workspace={id}
                place={TAB_ORDER.indexOf(id)}
                active={workspace === id}
                onMenu={setMenu}
              />
            ))}
          </span>
        ))}
      </nav>
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          items={[
            {
              label: 'Open in New Window',
              onSelect: () => window.lumetonDesktop?.openWindow(menu.workspace),
            },
          ]}
          onClose={() => setMenu(null)}
        />
      ) : null}
    </div>
  );
}

/**
 * The volume of the program audio. Its word is the mute key, and a drag also unmutes. Both are settings of
 * this computer, not of the program.
 */
function ProgramVolume() {
  const volume = useLiveStore((s) => s.audioVolume);
  const muted = useLiveStore((s) => s.audioMuted);
  const rest = useAudioRest();
  // The store only shows it after the engine has answered.
  const liftedRef = useRef(false);
  return (
    <VolumeKnob
      legend="volume"
      mute={{
        muted,
        mutedLegend: 'muted',
        title: muted ? 'Unmute audio' : 'Mute audio',
        onToggle: () => commands.setProgramAudioMuted(!muted),
      }}
      rest={rest}
      value={muted ? 0 : volume}
      ariaLabel="Audio volume"
      onChange={(share) => {
        if (muted && !liftedRef.current) {
          liftedRef.current = true;
          commands.setProgramAudioMuted(false);
        }
        commands.setProgramAudioVolume(share);
      }}
      onChangeEnd={() => {
        liftedRef.current = false;
        commands.endGesture();
      }}
    />
  );
}

/** In ms, for two blinks. */
const LOCK_BLINK_MS = 640;

/** The lock. It blinks when it has stopped an input, so the user sees why nothing happened. */
function LockKey() {
  const locked = useUiStore((s) => s.locked);
  const lockedPresses = useUiStore((s) => s.lockedPresses);
  const [blinkedPresses, setBlinkedPresses] = useState(lockedPresses);
  useEffect(() => {
    if (lockedPresses === blinkedPresses) return;
    const timer = window.setTimeout(() => setBlinkedPresses(lockedPresses), LOCK_BLINK_MS);
    return () => window.clearTimeout(timer);
  }, [lockedPresses, blinkedPresses]);
  return (
    <Button
      look="text"
      className={cx('transport-lock', lockedPresses !== blinkedPresses && 'is-blinking')}
      title={locked ? 'Unlock' : 'Lock screen and keyboard'}
      pressed={locked}
      onClick={() => commands.setLocked(!locked)}
    >
      lock
    </Button>
  );
}

/** The bar at the top. All zones have a fixed width, so nothing moves when a name changes. */
export function TransportBar() {
  const playing = useLiveStore((s) => s.playing);
  const blackout = useLiveStore((s) => s.blackout);
  const tempoSource = useEngineStore((s) => s.session.prefs.tempo);

  return (
    <header className={cx('transport', playing && 'is-playing')}>
      <WorkspaceTabs />

      <div className="transport-center">
        <div className="transport-places">
          <ProgramChoice />
        </div>

        <div className="transport-controls">
          <Button
            look="icon"
            title="Stop and go to the start"
            shortcut={KEY_COMMANDS.stopToStart}
            onClick={commands.stop}
          >
            <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
              <rect x="2" y="2" width="10" height="10" rx="1" />
            </svg>
          </Button>
          <Button
            look="icon"
            title={playing ? 'Pause' : 'Play'}
            shortcut={KEY_COMMANDS.playPause}
            className="transport-play"
            pressed={playing}
            onClick={commands.togglePlay}
          >
            {playing ? (
              <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
                <rect x="2" y="2" width="3.5" height="10" rx="0.5" />
                <rect x="8.5" y="2" width="3.5" height="10" rx="0.5" />
              </svg>
            ) : (
              <svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor">
                <path d="M3 1.5v11l9-5.5L3 1.5z" />
              </svg>
            )}
          </Button>
        </div>

        <div className="transport-display">
          <PositionReadout />
          <span className="transport-display-divider" aria-hidden />
          <LiveMetronomeLamps playing={playing} />
          <span className="transport-display-divider" aria-hidden />
          <TempoReadout source={tempoSource} />
          <span className="transport-display-divider" aria-hidden />
          <MeterReadout />
        </div>
        {(tempoSource === 'tap' || tempoSource === 'midiClock') && (
          <div className="transport-tap">
            <TapKeys
              steps={tempoSource === 'midiClock'}
              onTap={commands.tapTempo}
              onNudge={commands.nudge}
            />
          </div>
        )}
      </div>

      <div className="transport-right">
        <ProgramVolume />
        <span className="transport-divider" aria-hidden />
        <Button
          look="text"
          title={blackout ? 'Blackout on' : 'Blackout'}
          shortcut={BLACKOUT_KEY}
          pressed={blackout}
          className="transport-blackout"
          onClick={commands.toggleBlackout}
        >
          blackout
        </Button>
        <LockKey />
      </div>
    </header>
  );
}
