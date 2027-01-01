import { useEffect } from 'react';
import { NumberField } from '../../molecules/NumberField';
import { commands } from '../../state/commands';
import { connectedStores, useConnectionStore, useEngineStore } from '../../state/connectedStores';
import { DmxOutputList } from './DmxOutputList';
import { SettingsPageHead } from './SettingsPageHead';

/** The page `dmx`: the engine first, because the lists of outputs below change their length. */
export function DmxPage() {
  const tickHz = useEngineStore((s) => s.session.prefs.tickHz);
  const lightAheadMs = useEngineStore((s) => s.session.prefs.lightAheadMs);
  const rules = useEngineStore((s) => s.catalog.prefs);
  // The engine looks for Art-Net nodes while this page is open, and a new connection has to ask again.
  const connection = useConnectionStore((s) => s.stores);
  useEffect(() => {
    if (!connection) return;
    commands.lookForArtNet(true);
    return () => {
      if (connectedStores() === connection) commands.lookForArtNet(false);
    };
  }, [connection]);
  return (
    <>
      <SettingsPageHead title="dmx" />
      <div className="settings-group">engine</div>
      <div
        className="settings-line is-dmx"
        title={`How often Lumeton computes a frame and sends DMX. Default ${rules.defaultTickHz} Hz.`}
      >
        <span className="settings-line-label">tick rate</span>
        <NumberField
          value={tickHz}
          min={rules.minTickHz}
          max={rules.maxTickHz}
          unit="Hz"
          ariaLabel="Tick rate in Hz"
          onChange={(hz) => commands.setTickRateHz(hz)}
        />
      </div>
      <div
        className="settings-line is-dmx"
        title={`How much earlier Lumeton computes the light, so it arrives together with the sound. Below 0 the light comes later. Default ${rules.defaultLightAheadMs} ms.`}
      >
        <span className="settings-line-label">light ahead</span>
        <NumberField
          value={lightAheadMs}
          min={rules.minLightAheadMs}
          max={rules.maxLightAheadMs}
          unit="ms"
          ariaLabel="Light ahead in milliseconds"
          onChange={(ms) => commands.setLightAheadMs(ms)}
        />
      </div>
      <DmxOutputList />
    </>
  );
}
