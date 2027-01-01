'use strict';

const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('lumetonOops', {
  restart: () => ipcRenderer.invoke('lumeton:oopsRestart'),
  resetSettings: () => ipcRenderer.invoke('lumeton:oopsResetSettings'),
  info: () => ipcRenderer.invoke('lumeton:oopsInfo'),
  openLogs: () => ipcRenderer.invoke('lumeton:oopsOpenLogs'),
  report: () => ipcRenderer.invoke('lumeton:oopsReport'),
  quit: () => ipcRenderer.invoke('lumeton:oopsQuit'),
});
