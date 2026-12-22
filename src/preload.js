const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('moonly', {
  load: () => ipcRenderer.invoke('load'),
  save: (data) => ipcRenderer.invoke('save', data),
  connect: (form) => ipcRenderer.invoke('connect', form),
  update: (form) => ipcRenderer.invoke('update', form),
  disconnect: () => ipcRenderer.invoke('disconnect'),
  setAutoStart: (enabled) => ipcRenderer.invoke('set-auto-start', enabled),
  openPortal: () => ipcRenderer.invoke('open-portal'),
  onStatus: (fn) => ipcRenderer.on('status', (_event, status) => fn(status)),
});
