import { ChannelFader } from '../../molecules/ChannelFader';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { levelText } from '../../lib/mixerKnobs';
import { MixerPlace } from '../../molecules/MixerPlace';
import { PerformStopButton } from '../../molecules/PerformStopButton';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore, useShownMixerValue } from '../../state/connectedStores';
import { MixerControl } from './MixerControl';
import { LevelKnob, MASTER_CAP, MasterKnobControls } from './MixerKnobParts';

/**
 * The master strip: `stop perform`, the knobs `speed` and `hue`, and the Master Dim. The values are saved
 * with the show.
 */
export function MasterStrip({ full }: { full: boolean }) {
  const master = useEngineStore((s) => s.show.master);
  const masterDim = useShownMixerValue({ knob: 'masterDim' }, master.masterDim);
  const resetMasterDim = () => {
    commands.setMasterDim(1);
    commands.endGesture();
  };
  const anyBusy = useLiveStore((s) =>
    s.performs.some((item) => item.row !== null || item.waiting?.kind === 'launch'),
  );
  const allStopsWait = useLiveStore(
    (s) => s.performs.length > 0 && s.performs.every((item) => item.waiting?.kind === 'stop'),
  );
  const dimProps = {
    value: masterDim,
    ariaLabel: 'Master Dim',
    onChange: commands.setMasterDim,
    onChangeEnd: commands.endGesture,
    onReset: resetMasterDim,
  };
  const legend = {
    name: (
      <>
        <TypeSymbol type="dim" decorative />
        dim
      </>
    ),
    value: levelText(masterDim),
    neutral: masterDim === 1,
  };
  const dim = (
    <MixerControl
      title="Scales every dimmer. Double-click resets."
      gesture="double-click"
      reset={{ onSelect: resetMasterDim, disabled: masterDim === 1 }}
    >
      {() =>
        full ? (
          <ChannelFader {...dimProps} color={MASTER_CAP} />
        ) : (
          <MixerPlace compact fader legend={legend}>
            <LevelKnob {...dimProps} accent={MASTER_CAP} />
          </MixerPlace>
        )
      }
    </MixerControl>
  );
  return (
    <div className="mixer-strip mixer-master" aria-label="Master">
      <div className="mixer-head">
        <span className="mixer-head-slab" aria-hidden />
        <PerformStopButton
          word="stop perform"
          title="Stop all perform clips"
          waiting={allStopsWait}
          disabled={!anyBusy}
          onStop={commands.stopAllPerform}
        />
      </div>
      {full ? (
        <>
          <MasterKnobControls full />
          <MixerPlace fader legend={legend}>
            {dim}
          </MixerPlace>
        </>
      ) : (
        <div className="mixer-compact">
          <MasterKnobControls full={false} />
          {dim}
        </div>
      )}
    </div>
  );
}
