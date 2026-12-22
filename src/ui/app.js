const $ = (id) => document.getElementById(id);
const formEl = $('form');
const fields = [...formEl.querySelectorAll('[name]')];
const DEFAULTS = { type: 'playing', display: 'name', timeMode: 'connection' };
const TYPE_TEXT = { playing: 'Jugando', listening: 'Escuchando', watching: 'Viendo', competing: 'Compitiendo' };

let data = { current: 'Principal', profiles: { Principal: { ...DEFAULTS } } };
let status = { state: 'off' };
let appStartedAt = Date.now();
let saveTimer;

// ---------- Perfiles ----------
const readForm = () => Object.fromEntries(fields.map((f) => [f.name, f.value]));

function writeForm(values) {
  for (const field of fields) field.value = values[field.name] ?? DEFAULTS[field.name] ?? '';
  showErrors({});
  renderPreview();
}

function renderProfiles() {
  $('profile').replaceChildren(...Object.keys(data.profiles).map((name) => new Option(name, name)));
  $('profile').value = data.current;
  $('remove').disabled = Object.keys(data.profiles).length < 2;
}

async function save() {
  clearTimeout(saveTimer);
  data.profiles[data.current] = readForm();
  try {
    await window.moonly.save(data);
  } catch {
    $('message').textContent = 'No se pudo guardar el perfil en el disco.';
  }
}

function openProfile(name) {
  data.current = name;
  renderProfiles();
  writeForm(data.profiles[name]);
  save();
}

function askName(title, action, value) {
  $('dialogTitle').textContent = title;
  $('accept').textContent = action;
  $('profileName').value = value;
  $('profileName').setCustomValidity('');
  $('dialog').returnValue = '';
  $('dialog').showModal();
  $('profileName').select();
  return new Promise((resolve) => {
    $('dialog').addEventListener('close', () => {
      resolve($('dialog').returnValue === 'ok' ? $('profileName').value.trim() : null);
    }, { once: true });
  });
}

let allowedName = null; // nombre que ya usa el perfil al renombrar
$('dialogForm').addEventListener('submit', (event) => {
  event.preventDefault();
  const name = $('profileName').value.trim();
  const taken = Object.hasOwn(data.profiles, name) && name !== allowedName;
  $('profileName').setCustomValidity(
    !name ? 'Escribe un nombre.' : name === '__proto__' ? 'Elige otro nombre.' : taken ? 'Ya existe un perfil con ese nombre.' : '');
  if ($('profileName').reportValidity()) $('dialog').close('ok');
});
$('profileName').addEventListener('input', () => $('profileName').setCustomValidity(''));
$('cancel').onclick = () => $('dialog').close();

$('new').onclick = async () => {
  await save();
  allowedName = null;
  const name = await askName('Nombre del perfil nuevo', 'Crear perfil', '');
  if (!name) return;
  data.profiles[name] = { ...DEFAULTS, clientId: $('clientId').value };
  openProfile(name);
};

$('rename').onclick = async () => {
  await save();
  allowedName = data.current;
  const name = await askName('Nuevo nombre del perfil', 'Renombrar', data.current);
  if (!name || name === data.current) return;
  data.profiles = Object.fromEntries(
    Object.entries(data.profiles).map(([key, value]) => [key === data.current ? name : key, value]));
  openProfile(name);
};

$('remove').onclick = () => {
  if (!confirm(`¿Eliminar el perfil «${data.current}»? No se puede deshacer.`)) return;
  delete data.profiles[data.current];
  openProfile(Object.keys(data.profiles)[0]);
};

$('profile').onchange = async () => {
  const next = $('profile').value;
  await save();
  openProfile(next);
};

formEl.addEventListener('submit', (event) => event.preventDefault());
formEl.addEventListener('input', (event) => {
  if (!event.target.name) return;
  clearError(event.target);
  renderPreview();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 400);
});

// ---------- Errores ----------
function clearError(field) {
  field.removeAttribute('aria-invalid');
  field.removeAttribute('aria-describedby');
  $(`${field.id}-error`)?.remove();
}

function showErrors(errors) {
  fields.forEach(clearError);
  const wrong = fields.filter((field) => errors[field.name]);
  for (const field of wrong) {
    const note = document.createElement('p');
    note.className = 'error';
    note.id = `${field.id}-error`;
    note.textContent = errors[field.name];
    field.after(note);
    field.setAttribute('aria-invalid', 'true');
    field.setAttribute('aria-describedby', note.id);
  }
  wrong[0]?.focus();
}

// ---------- Vista previa ----------
function setText(id, text) {
  $(id).textContent = text;
  $(id).hidden = !text;
}

function setImage(imageId, keyId, value) {
  const img = $(imageId);
  const isLink = /^https?:\/\//i.test(value);
  img.hidden = !isLink;
  if (isLink && img.getAttribute('src') !== value) img.src = value;
  if (!isLink) img.removeAttribute('src');
  setText(keyId, isLink ? '' : value);
}
for (const [imageId, keyId] of [['pLarge', 'pLargeKey'], ['pSmall', 'pSmallKey']]) {
  $(imageId).onerror = () => { $(imageId).hidden = true; setText(keyId, 'No carga'); };
}

function clock(ms) {
  const total = Math.max(0, Math.floor(ms / 1000));
  const [h, m, s] = [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60];
  const two = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

function renderTime() {
  const now = Date.now();
  const mode = $('timeMode').value;
  let text = '';
  if (mode === 'custom') {
    const start = Date.parse($('timeStart').value);
    const end = Date.parse($('timeEnd').value);
    if (end) text = `Quedan ${clock(end - now)}`;
    else if (start) text = clock(now - start);
  } else if (mode !== 'none') {
    const start = {
      connection: status.connectedAt ?? now,
      update: status.updatedAt ?? now,
      app: appStartedAt,
      clock: new Date().setHours(0, 0, 0, 0),
    }[mode];
    text = clock(now - start);
  }
  setText('pTime', text);
}

function renderPreview() {
  const f = readForm();
  $('customTime').hidden = f.timeMode !== 'custom';
  $('pType').textContent = TYPE_TEXT[f.type];
  $('pName').textContent = f.name || 'Nombre de tu app';
  setText('pDetails', f.details);
  const party = Number(f.partySize) && Number(f.partyMax) ? `(${f.partySize} de ${f.partyMax})` : '';
  setText('pState', [f.state, party].filter(Boolean).join(' '));
  setImage('pLarge', 'pLargeKey', f.largeImage.trim());
  setImage('pSmall', 'pSmallKey', f.smallImage.trim());
  $('pArt').hidden = !f.largeImage.trim() && !f.smallImage.trim();
  $('pButtons').replaceChildren(...[f.button1Label, f.button2Label].filter(Boolean).map((label) => {
    const el = document.createElement('span');
    el.textContent = label;
    return el;
  }));
  renderTime();
}
setInterval(renderTime, 1000);

// ---------- Conexión ----------
function renderStatus(next) {
  status = next;
  const { state, user, error } = next;
  $('status').dataset.state = state;
  $('status').textContent = {
    off: 'Desconectado', connecting: 'Conectando…',
    retrying: 'Sin conexión. Reintento cada 10 segundos.', on: `Conectado como ${user}`,
  }[state];
  $('message').textContent = error ?? '';
  $('main').textContent = state === 'on' ? 'Actualizar presencia' : 'Conectar';
  $('main').disabled = state === 'connecting';
  $('disconnect').hidden = state === 'off';
  renderTime();
}

$('main').onclick = async () => {
  await save();
  const action = status.state === 'on' ? window.moonly.update : window.moonly.connect;
  showErrors(await action(readForm()));
};
$('disconnect').onclick = () => window.moonly.disconnect();
$('autoStart').onchange = async () => {
  $('autoStart').checked = await window.moonly.setAutoStart($('autoStart').checked);
};
$('portal').onclick = () => window.moonly.openPortal();
window.moonly.onStatus(renderStatus);

(async () => {
  const loaded = await window.moonly.load();
  appStartedAt = loaded.appStartedAt;
  if (loaded.data?.profiles?.[loaded.data.current]) data = loaded.data;
  renderProfiles();
  writeForm(data.profiles[data.current]);
  renderStatus(loaded.status);
  $('autoStartRow').hidden = loaded.autoStart === null;
  $('autoStart').checked = loaded.autoStart === true;
})();
