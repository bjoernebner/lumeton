import type { Ack } from '../../protocol/wireTypes';
import { sendCommand, sendFileCommand } from '../connection';
import { NO_CHECK } from '../uiSlices/checkSlice';
import { useUiStore } from '../uiStore';

/** Undo and redo can change the number of keys, so the selected indexes would point to other ones. */
function letKeysGo(ack: Ack) {
  const ui = useUiStore.getState();
  if (ack.ok && ui.selectedKeys) ui.selectKeys(null);
}

export const showCommands = {
  newShow: (onAck?: (ack: Ack) => void) => sendCommand('show.new', {}, onAck),
  /** The engine drops the light of the check when a show opens, so its answers go too. */
  openShow: (path: string) =>
    sendFileCommand('show.open', { path }, (ack) => {
      if (ack.ok) useUiStore.getState().setCheck(NO_CHECK);
    }),
  openDemoShow: (onAck: (ack: Ack) => void) =>
    sendFileCommand('show.openDemo', {}, (ack) => {
      if (ack.ok) useUiStore.getState().setCheck(NO_CHECK);
      onAck(ack);
    }),
  saveShow: (onAck?: (ack: Ack) => void) => sendFileCommand('show.save', {}, onAck),
  saveShowAs: (path: string, onAck?: (ack: Ack) => void) =>
    sendFileCommand('show.saveAs', { path }, onAck),
  undo: () => sendCommand('session.undo', {}, letKeysGo),
  redo: () => sendCommand('session.redo', {}, letKeysGo),
};
