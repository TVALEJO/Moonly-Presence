// Convierte el formulario en la actividad que espera Discord y valida los campos.
const TYPES = { playing: 0, listening: 2, watching: 3, competing: 5 };
const DISPLAY = { name: 0, state: 1, details: 2 };

function isUrl(value) {
  try {
    return ['http:', 'https:'].includes(new URL(value).protocol);
  } catch {
    return false;
  }
}

function startOfDay(now) {
  const day = new Date(now);
  day.setHours(0, 0, 0, 0);
  return day.getTime();
}

// times: { now, connectedAt, appStartedAt } en milisegundos
function buildActivity(form, times) {
  const errors = {};
  const get = (key) => String(form[key] ?? '').trim();

  const text = (key, max = 128, min = 2) => {
    const value = get(key);
    if (value && (value.length < min || value.length > max)) {
      errors[key] = `Usa entre ${min} y ${max} caracteres.`;
    }
    return value || undefined;
  };
  const url = (key, max = 256) => {
    const value = get(key);
    if (value && (!isUrl(value) || value.length > max)) {
      errors[key] = 'Escribe un enlace completo, con https://';
    }
    return value || undefined;
  };

  if (!/^\d{17,20}$/.test(get('clientId'))) {
    errors.clientId = 'El ID son entre 17 y 20 números.';
  }

  const activity = {
    type: TYPES[form.type] ?? 0,
    status_display_type: DISPLAY[form.display] ?? 0,
    name: text('name'),
    details: text('details'),
    details_url: url('detailsUrl'),
    state: text('state'),
    state_url: url('stateUrl'),
  };

  const size = Number(form.partySize) || 0;
  const max = Number(form.partyMax) || 0;
  if (size || max) {
    if (size < 1 || max < size) errors.partyMax = 'El máximo debe ser igual o mayor que el grupo, y el grupo al menos 1.';
    else activity.party = { id: 'moonly-presence', size: [size, max] };
  }

  const start = {
    connection: times.connectedAt,
    update: times.now,
    app: times.appStartedAt,
    clock: startOfDay(times.now),
  }[form.timeMode];
  if (start) activity.timestamps = { start };
  if (form.timeMode === 'custom') {
    const from = get('timeStart') ? new Date(get('timeStart')).getTime() : undefined;
    const to = get('timeEnd') ? new Date(get('timeEnd')).getTime() : undefined;
    if (!from && !to) errors.timeStart = 'Elige al menos una fecha.';
    else if (from && to && to <= from) errors.timeEnd = 'El final debe ser posterior al inicio.';
    else activity.timestamps = { start: from, end: to };
  }

  const assets = {};
  for (const side of ['large', 'small']) {
    const image = text(`${side}Image`, 256, 1);
    const caption = text(`${side}Text`);
    const link = url(`${side}Url`);
    if (image) {
      Object.assign(assets, {
        [`${side}_image`]: image, [`${side}_text`]: caption, [`${side}_url`]: link,
      });
    } else if (caption || link) {
      errors[`${side}Image`] = 'Falta la imagen para este texto o enlace.';
    }
  }
  if (Object.keys(assets).length) activity.assets = assets;

  const buttons = [];
  for (const n of [1, 2]) {
    const label = text(`button${n}Label`, 32, 1);
    const link = url(`button${n}Url`, 512);
    if (label && link) buttons.push({ label, url: link });
    else if (label) errors[`button${n}Url`] = 'El botón necesita un enlace.';
    else if (link) errors[`button${n}Label`] = 'El botón necesita un texto.';
  }
  if (buttons.length) activity.buttons = buttons;

  // JSON elimina los campos undefined
  return { activity: JSON.parse(JSON.stringify(activity)), errors };
}

module.exports = { buildActivity };
