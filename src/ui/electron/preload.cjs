'use strict';

// The bridge between the desktop shell and the page. No show logic here.
const { contextBridge, ipcRenderer, webUtils } = require('electron');

const CPU_LOOK_MS = 1000;

contextBridge.exposeInMainWorld('lumetonDesktop', {
  /** The absolute path of a WAV or MP3 file, or null if canceled. */
  pickProgramAudio: () => ipcRenderer.invoke('lumeton:pickProgramAudio'),
  /** Checks a path and returns it, absolute. The file is only linked, not copied. */
  linkProgramAudioPath: (absolutePath) =>
    ipcRenderer.invoke('lumeton:linkProgramAudio', absolutePath),
  showAudioInFolder: (audioPath) => ipcRenderer.invoke('lumeton:showAudioInFolder', audioPath),
  /** The absolute path, or null if canceled. */
  pickOpenFile: (kind) => ipcRenderer.invoke('lumeton:pickOpenFile', kind),
  /** The absolute path with the ending of the kind, or null if canceled. */
  pickSaveFile: (kind, suggestedName) =>
    ipcRenderer.invoke('lumeton:pickSaveFile', kind, suggestedName),
  /** Null while untitled. Restart in the Oops window opens this file. */
  setShowPath: (path) => ipcRenderer.send('lumeton:showPath', path),
  /** Closing Lumeton then asks the page first. */
  setShowUnsaved: (unsaved) => ipcRenderer.send('lumeton:showUnsaved', unsaved),
  /** Closing a window then asks the page, which keeps it open. */
  setLocked: (locked) => ipcRenderer.send('lumeton:locked', locked),
  /** Keeps the computer and its screen awake. */
  setKeepAwake: (on) => ipcRenderer.send('lumeton:keepAwake', on),
  /** The page cannot draw any more; the shell reloads it. */
  pageFailed: (reason) => ipcRenderer.send('lumeton:pageFailed', reason),
  /** Closes Lumeton after the page has asked about unsaved changes. */
  quit: () => ipcRenderer.send('lumeton:quit'),
  /** A folder is opened, a file is selected in its folder. */
  showInFolder: (path) => ipcRenderer.invoke('lumeton:showInFolder', path),
  /** The entries of the application menu with a shortcut. */
  menuKeys: () => ipcRenderer.invoke('lumeton:menuKeys'),
  /** The version and the licenses of the third-party libraries. */
  aboutLumeton: () => ipcRenderer.invoke('lumeton:aboutLumeton'),
  /** For `File › Remote Access`: the six digits while remote access is on, else null. */
  setRemoteCode: (code) => ipcRenderer.send('lumeton:remoteCode', code),
  /**
   * The address for a browser on another device, or null without a network. Called at once and after every
   * change; returns an unsubscribe function.
   */
  onRemoteAddress: (handler) => {
    const listener = (_event, address) => {
      if (typeof handler === 'function') handler(address);
    };
    ipcRenderer.on('lumeton:remoteAddress', listener);
    ipcRenderer.send('lumeton:wantsRemoteAddress');
    return () => ipcRenderer.removeListener('lumeton:remoteAddress', listener);
  },
  /**
   * What Lumeton is doing while it starts, or null once the engine listens. Called at once and after every
   * change; returns an unsubscribe function.
   */
  onStartLine: (handler) => {
    const listener = (_event, line) => {
      if (typeof handler === 'function') handler(line);
    };
    ipcRenderer.on('lumeton:startLine', listener);
    ipcRenderer.send('lumeton:wantsStartLine');
    return () => ipcRenderer.removeListener('lumeton:startLine', listener);
  },
  /**
   * The load of the whole computer, 0 to 1, about once a second. Measures until the returned function is
   * called or the page is gone.
   */
  onCpuLoad: (handler) => {
    let ended = false;
    const measure = async () => {
      let before = await ipcRenderer.invoke('lumeton:cpuTimes');
      while (!ended) {
        // Counts from the last answer: a busy shell answers late, and two close answers give a wrong load.
        await new Promise((resolve) => setTimeout(resolve, CPU_LOOK_MS));
        const now = await ipcRenderer.invoke('lumeton:cpuTimes');
        // The system counts in coarse steps, so a full load can come out a little above 1.
        const load = Math.min(1, (now.worked - before.worked) / (now.possible - before.possible));
        if (!ended) handler(load);
        before = now;
      }
    };
    void measure();
    return () => {
      ended = true;
    };
  },
  openWindow: (workspace) => ipcRenderer.send('lumeton:openWindow', workspace),
  /** Opens the `Remote Access` menu at this point of the window. */
  popupRemoteAccessMenu: (x, y) => ipcRenderer.send('lumeton:popupRemoteAccessMenu', x, y),
  /** Menu actions from the shell. Returns an unsubscribe function. */
  onMenuAction: (handler) => {
    const listener = (_event, action) => {
      // Confirms that this page still responds; without it the shell asks itself.
      if (action === 'close') ipcRenderer.send('lumeton:heardClose');
      if (typeof handler === 'function') handler(action);
    };
    ipcRenderer.on('lumeton:menuAction', listener);
    return () => ipcRenderer.removeListener('lumeton:menuAction', listener);
  },
  /**
   * The absolute paths of files the user double-clicked, including those from before the subscription.
   * Returns an unsubscribe function.
   */
  onOpenedFile: (handler) => {
    const listener = (_event, path) => {
      if (typeof handler === 'function') handler(path);
    };
    ipcRenderer.on('lumeton:openedFile', listener);
    ipcRenderer.send('lumeton:takesOpenedFiles');
    return () => {
      ipcRenderer.removeListener('lumeton:openedFile', listener);
      ipcRenderer.send('lumeton:leavesOpenedFiles');
    };
  },
  /** The path of a dropped file, empty if there is none. */
  pathForFile: (file) => {
    try {
      return webUtils.getPathForFile(file) || '';
    } catch {
      return '';
    }
  },
});
