import { sendCommand } from '../connection';
import { dmxOutputKey } from '../../lib/dmxOutput';
import { sameMidiInput } from '../../lib/midiInput';
import type {
  DmxOutput,
  MidiChannels,
  MidiInput,
  Prefs,
  TempoSource,
  UsbConverterModel,
} from '../../protocol/wireTypes';
import { engineState } from './context';

/** `prefs.put` takes the whole document. */
function putPrefs(change: Partial<Prefs>) {
  const prefs = engineState()?.session.prefs;
  if (prefs) sendCommand('prefs.put', { ...prefs, ...change });
}

/** Saved on this computer, not in the show, and not undone. */
export const prefsCommands = {
  setTickRateHz: (tickHz: number) => putPrefs({ tickHz }),
  /** Below zero the light comes later. */
  setLightAheadMs: (lightAheadMs: number) => putPrefs({ lightAheadMs }),
  /** Null switches the output off. Otherwise it keeps its place in the list. */
  setDmxOutputUniverse: (output: DmxOutput, universe: number | null) => {
    const assignments = engineState()?.session.prefs.dmxOutputs ?? [];
    const key = dmxOutputKey(output);
    const listed = assignments.some((item) => dmxOutputKey(item.output) === key);
    const others = assignments.filter((item) => dmxOutputKey(item.output) !== key);
    if (universe === null) putPrefs({ dmxOutputs: others });
    else if (listed) {
      putPrefs({
        dmxOutputs: assignments.map((item) =>
          dmxOutputKey(item.output) === key ? { output, universe } : item,
        ),
      });
    } else putPrefs({ dmxOutputs: [...assignments, { output, universe }] });
  },
  /** Which interface a USB converter is. Its universe stays. */
  setUsbConverterModel: (serialNumber: string, model: UsbConverterModel) => {
    const others = (engineState()?.session.prefs.usbConverters ?? []).filter(
      (converter) => converter.serialNumber !== serialNumber,
    );
    putPrefs({ usbConverters: [...others, { serialNumber, model }] });
  },
  /** Null is `off`. Without an input there is no MIDI clock, so the tempo goes back to the markers. */
  setProgramControlInput: (input: MidiInput | null) => {
    const prefs = engineState()?.session.prefs;
    if (!prefs) return;
    const programControl = { ...prefs.programControl, input };
    if (input === null && prefs.tempo === 'midiClock')
      putPrefs({ programControl, tempo: 'markers' });
    else putPrefs({ programControl });
  },
  /** Null is `off`. */
  setDawInput: (dawInput: MidiInput | null) => putPrefs({ dawInput }),
  /** Null means no controller. Otherwise the input keeps its place in the list. */
  setControllerProfile: (input: MidiInput, profileId: string | null) => {
    const controllers = engineState()?.session.prefs.controllers ?? [];
    const listed = controllers.some((item) => sameMidiInput(item.input, input));
    const others = controllers.filter((item) => !sameMidiInput(item.input, input));
    if (profileId === null) putPrefs({ controllers: others });
    else if (listed) {
      putPrefs({
        controllers: controllers.map((item) =>
          sameMidiInput(item.input, input) ? { input, profileId } : item,
        ),
      });
    } else putPrefs({ controllers: [...controllers, { input, profileId }] });
  },
  setProgramControlChannels: (channels: MidiChannels) => {
    const programControl = engineState()?.session.prefs.programControl;
    if (programControl) putPrefs({ programControl: { ...programControl, channels } });
  },
  /** Never changes the program. */
  setTempoSource: (tempo: TempoSource) => putPrefs({ tempo }),
  /** For browsers on other devices. */
  setRemoteAccess: (remoteAccess: boolean) => putPrefs({ remoteAccess }),
  setTourSeen: () => putPrefs({ tourSeen: true }),
  /**
   * Until this is allowed, Linux keeps USB DMX interfaces from the user, and on Windows the DMX-1USB lacks
   * its driver. The system asks for admin rights.
   */
  allowUsbAccess: () => sendCommand('dmxOutput.allowUsbAccess', {}),
  /** The engine only looks for Art-Net nodes while this is on or the prefs hold an Art-Net port. */
  lookForArtNet: (looking: boolean) => sendCommand('dmxOutput.lookForArtNet', { looking }),
};
