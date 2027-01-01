import { Button } from '../../atoms/Button';
import { InfoMark } from '../../atoms/InfoMark';
import { OutputLamp } from '../../atoms/OutputLamp';
import { cx } from '../../lib/cx';
import { desktopOnly } from '../../lib/desktopApp';
import {
  dmxOutputIdentifier,
  dmxOutputKey,
  dmxOutputLabel,
  dmxOutputName,
  dmxOutputQuirks,
  isArtNetPort,
  lacksConverterModel,
  outputRowLamp,
  USB_CONVERTER_MODELS,
} from '../../lib/dmxOutput';
import { SelectInput, type SelectOption } from '../../molecules/SelectInput';
import type { DmxOutputView, StageUniverses, UsbConverterModel } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useLiveStore } from '../../state/connectedStores';
import { useActiveStage } from '../../state/useShowViews';

const OFF = '';

/**
 * `off` and the universes of the active stage. If the stage lacks the chosen universe it is still listed, for
 * the next show.
 */
function universeOptions(chosen: number | null, universes: StageUniverses): SelectOption[] {
  const options = [
    { value: OFF, label: 'off' },
    ...universes.map((universe) => ({
      value: String(universe),
      label: `universe ${universe}`,
    })),
  ];
  if (chosen !== null && !universes.includes(chosen)) {
    options.push({ value: String(chosen), label: `universe ${chosen}` });
  }
  return options;
}

const CONVERTER_MODEL_OPTIONS: SelectOption[] = Object.entries(USB_CONVERTER_MODELS).map(
  ([value, label]) => ({ value, label }),
);
const NO_MODEL_YET: SelectOption = { value: '', label: 'which one is it?', inactive: true };

/** Two kinds of interface report the same converter, so the user says which one it is. */
function ConverterModelSelect({
  serialNumber,
  model,
}: {
  serialNumber: string;
  model: UsbConverterModel | null;
}) {
  return (
    <SelectInput
      value={model ?? ''}
      ariaLabel={`Type of ${serialNumber}`}
      options={
        model === null ? [NO_MODEL_YET, ...CONVERTER_MODEL_OPTIONS] : CONVERTER_MODEL_OPTIONS
      }
      emphasizeEmpty
      onChange={(value) => commands.setUsbConverterModel(serialNumber, value as UsbConverterModel)}
    />
  );
}

/** For the button that asks for admin rights. */
function WarningTriangle() {
  return (
    <svg className="usb-access-mark" viewBox="0 0 16 16" aria-hidden>
      <path d="M8 1.5 15 14H1z" fill="currentColor" />
      <path d="M8 6v4M8 11.6v.4" stroke="var(--ui-panel)" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

function OutputRow({ item, universes }: { item: DmxOutputView; universes: StageUniverses }) {
  const name = dmxOutputName(item);
  const identifier = dmxOutputIdentifier(item);
  const quirks = dmxOutputQuirks(item.output);
  const node =
    item.artNet === null ? undefined : `${item.artNet.nodeName} at ${item.artNet.ipAddress}`;
  return (
    <div
      className={cx('dmx-output-row', item.status.state === 'notConnected' && 'is-away')}
      title={item.status.state === 'error' ? item.status.reason : undefined}
    >
      <span className="dmx-output-identifier mono shortens" title={identifier ?? undefined}>
        {identifier ?? 'no serial number'}
      </span>
      {item.output.kind === 'usbConverter' ? (
        <ConverterModelSelect serialNumber={item.output.serialNumber} model={item.converterModel} />
      ) : (
        <span className="dmx-output-name-cell">
          <span className="dmx-output-name shortens" title={node}>
            {name}
          </span>
          {quirks !== null && <InfoMark text={quirks} />}
        </span>
      )}
      <SelectInput
        value={item.universe === null ? OFF : String(item.universe)}
        ariaLabel={`Universe of ${dmxOutputLabel(item)}`}
        options={universeOptions(item.universe, universes)}
        disabled={lacksConverterModel(item)}
        onChange={(value) =>
          commands.setDmxOutputUniverse(item.output, value === OFF ? null : Number(value))
        }
      />
      <OutputLamp {...outputRowLamp(item.status)} />
    </div>
  );
}

/**
 * The DMX outputs in the groups `usb` and `art-net`: all that are present or have a universe. A new one
 * starts as `off`. The key beside `usb` only shows while the system keeps a device from Lumeton.
 */
export function DmxOutputList() {
  const outputs = useLiveStore((s) => s.dmxOutputs);
  const universes = useActiveStage().universes;
  const usb = outputs.filter((item) => !isArtNetPort(item.output));
  const artNet = outputs.filter((item) => isArtNetPort(item.output));
  const accessDenied = usb.some((item) => item.usbAccessDenied);
  return (
    <div className="dmx-output-list">
      <div className="settings-group">
        usb
        {accessDenied && (
          // A disabled button gets no pointer events, so the span carries the tooltip.
          <span title={desktopOnly}>
            <Button
              className="usb-access-key"
              title={
                desktopOnly
                  ? undefined
                  : 'This computer does not let Lumeton use a USB DMX interface yet. Asks for admin rights to allow it, then the interface works right away.'
              }
              disabled={desktopOnly !== undefined}
              onClick={() => commands.allowUsbAccess()}
            >
              <WarningTriangle />
              allow USB access
            </Button>
          </span>
        )}
      </div>
      {usb.map((item) => (
        <OutputRow key={dmxOutputKey(item.output)} item={item} universes={universes} />
      ))}
      {usb.length === 0 ? <div className="settings-placeholder">no interface found</div> : null}
      <div className="settings-group">art-net</div>
      {artNet.map((item) => (
        <OutputRow key={dmxOutputKey(item.output)} item={item} universes={universes} />
      ))}
      {artNet.length === 0 ? (
        <div className="settings-placeholder">no Art-Net nodes found</div>
      ) : null}
    </div>
  );
}
