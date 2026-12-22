const { app, BrowserWindow, Menu, Tray, ipcMain, shell } = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const { DiscordClient } = require('./discord');
const { buildActivity } = require('./activity');

const RETRY_MS = 10000;
const ICON = path.join(__dirname, '..', 'assets', 'icon.png');
const TRAY_ICON = path.join(__dirname, '..', 'assets', 'tray.png');
const appStartedAt = Date.now();
// Windows abre la app con este argumento: arranca en la bandeja y conecta sola.
const HIDDEN_ARG = '--hidden';
const startHidden = process.argv.includes(HIDDEN_ARG);

let win;
let tray;
let quitting = false;

let client = null;      // conexión en uso
let form = null;        // último formulario enviado; null = el usuario no quiere conexión
let connectedAt = 0;
let retryTimer = null;
let status = { state: 'off' };

function setStatus(next) {
  status = next;
  if (win && !win.isDestroyed()) win.webContents.send('status', status);
  tray?.setToolTip(`Moonly Presence: ${next.state === 'on' ? 'conectado' : 'desconectado'}`);
}

function build(data) {
  return buildActivity(data, { now: Date.now(), connectedAt: connectedAt || Date.now(), appStartedAt });
}

function dropClient() {
  clearTimeout(retryTimer);
  const old = client;
  client = null;
  connectedAt = 0;
  old?.close();
}

function handleLoss(error) {
  dropClient();
  if (error?.fatal) form = null;
  if (!form) return setStatus({ state: 'off', error: error?.message });
  setStatus({ state: 'retrying', error: error?.message });
  retryTimer = setTimeout(openConnection, RETRY_MS);
}

async function openConnection() {
  dropClient();
  setStatus({ state: 'connecting' });
  const current = new DiscordClient(process.env.MOONLY_PIPE ? [process.env.MOONLY_PIPE] : undefined);
  client = current;
  current.on('close', (error) => { if (client === current) handleLoss(error); });
  try {
    const ready = await current.connect(form.clientId.trim());
    if (client !== current) return;
    connectedAt = Date.now();
    setStatus({ state: 'on', user: ready.user?.global_name || ready.user?.username, connectedAt });
    await sendActivity();
  } catch (error) {
    if (client === current) handleLoss(error);
  }
}

// Un rechazo de Discord a los datos no corta la conexión: solo se muestra.
async function sendActivity() {
  const current = client;
  try {
    await current.setActivity(build(form).activity);
    if (client === current) setStatus({ ...status, error: undefined, updatedAt: Date.now() });
  } catch (error) {
    if (client === current) setStatus({ ...status, error: `Discord rechazó los datos: ${error.message}` });
  }
}

const dataFile = () => path.join(app.getPath('userData'), 'perfiles.json');

// La app se llamaba «Nexo Presence»: la primera vez se copian sus perfiles.
function importOldProfiles() {
  const old = path.join(path.dirname(app.getPath('userData')), 'Nexo Presence', 'perfiles.json');
  if (!fs.existsSync(dataFile()) && fs.existsSync(old)) fs.copyFileSync(old, dataFile());
}

function readData() {
  let data = null;
  try {
    data = JSON.parse(fs.readFileSync(dataFile(), 'utf8'));
  } catch (error) {
    // Si el archivo está dañado se aparta en vez de sobrescribirlo.
    if (error.code !== 'ENOENT') fs.renameSync(dataFile(), `${dataFile()}.${Date.now()}.bak`);
  }
  return data;
}

// Solo en la app instalada: en desarrollo se registraría electron.exe.
function getAutoStart() {
  if (!app.isPackaged) return null;
  // openAtLogin no reconoce la entrada en Windows cuando lleva argumentos.
  return app.getLoginItemSettings().executableWillLaunchAtLogin;
}

ipcMain.handle('load', () => ({ data: readData(), status, appStartedAt, autoStart: getAutoStart() }));

ipcMain.handle('set-auto-start', (_event, enabled) => {
  if (app.isPackaged) {
    app.setLoginItemSettings({
      openAtLogin: enabled, name: 'Moonly Presence', path: process.execPath, args: [HIDDEN_ARG],
    });
  }
  return getAutoStart();
});

ipcMain.handle('save', (_event, data) => {
  const temp = `${dataFile()}.tmp`;
  fs.writeFileSync(temp, JSON.stringify(data, null, 2));
  fs.renameSync(temp, dataFile());
});

function startConnection(data) {
  const { errors } = build(data);
  if (Object.keys(errors).length) return errors;
  form = data;
  openConnection();
  return {};
}

ipcMain.handle('connect', (_event, data) => startConnection(data));

ipcMain.handle('update', async (_event, data) => {
  const { errors } = build(data);
  if (Object.keys(errors).length) return errors;
  if (status.state !== 'on') return {};
  const newId = data.clientId.trim() !== form.clientId.trim();
  form = data;
  if (newId) openConnection();
  else await sendActivity();
  return {};
});

ipcMain.handle('disconnect', () => {
  form = null;
  dropClient();
  setStatus({ state: 'off' });
});

ipcMain.handle('open-portal', () => shell.openExternal('https://discord.com/developers/applications'));

function showWindow() {
  win.show();
  win.focus();
}

function createWindow() {
  win = new BrowserWindow({
    show: !startHidden,
    width: 1040,
    height: 780,
    minWidth: 860,
    minHeight: 560,
    backgroundColor: '#141113',
    icon: ICON,
    webPreferences: { preload: path.join(__dirname, 'preload.js') },
  });
  win.setMenu(null);
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', (event) => event.preventDefault());
  // Con la presencia activa, cerrar la ventana la deja en la bandeja.
  win.on('close', (event) => {
    if (quitting || !form) return;
    event.preventDefault();
    win.hide();
  });
  win.loadFile(path.join(__dirname, 'ui', 'index.html'));
}

if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', showWindow);
  app.on('before-quit', () => {
    quitting = true;
    form = null;
    dropClient();
  });
  app.on('window-all-closed', () => app.quit());
  app.whenReady().then(() => {
    importOldProfiles();
    const data = startHidden ? readData() : null;
    createWindow();
    tray = new Tray(TRAY_ICON);
    tray.setToolTip('Moonly Presence');
    tray.setContextMenu(Menu.buildFromTemplate([
      { label: 'Abrir', click: showWindow },
      { label: 'Salir', click: () => app.quit() },
    ]));
    tray.on('click', showWindow);
    if (startHidden) {
      const errors = startConnection(data?.profiles?.[data.current] ?? {});
      if (Object.keys(errors).length) showWindow();
    }
  });
}
