const test = require('node:test');
const assert = require('node:assert/strict');
const net = require('node:net');
const { DiscordClient, encode, createDecoder, OP } = require('../src/discord');
const { buildActivity } = require('../src/activity');

const ID = '123456789012345678';
const times = { now: 5000, connectedAt: 3000, appStartedAt: 1000 };
const pipeName = () => `\\\\?\\pipe\\moonly-test-${process.pid}-${Math.random()}`;

async function fakeDiscord(t, onMessage) {
  const pipe = pipeName();
  const server = net.createServer((socket) => {
    socket.on('error', () => {});
    socket.on('data', createDecoder((op, data) => onMessage(socket, op, data)));
  });
  await new Promise((resolve) => server.listen(pipe, resolve));
  t.after(() => server.close());
  return pipe;
}

test('el decodificador une mensajes partidos y separa los pegados', () => {
  const seen = [];
  const decode = createDecoder((op, data) => seen.push([op, data]));
  const bytes = Buffer.concat([encode(1, { a: 'ñ†' }), encode(3, { b: 2 })]);
  for (const byte of bytes) decode(Buffer.from([byte]));
  decode(bytes);
  assert.deepEqual(seen, [[1, { a: 'ñ†' }], [3, { b: 2 }], [1, { a: 'ñ†' }], [3, { b: 2 }]]);
});

test('conecta y envía la actividad', async (t) => {
  let received;
  const pipe = await fakeDiscord(t, (socket, op, data) => {
    if (op === OP.HANDSHAKE) {
      assert.deepEqual(data, { v: 1, client_id: ID });
      return socket.write(encode(OP.FRAME, { evt: 'READY', data: { user: { username: 'ana' } } }));
    }
    received = data;
    socket.write(encode(OP.FRAME, { cmd: 'SET_ACTIVITY', nonce: data.nonce, data: {} }));
  });
  const client = new DiscordClient([pipeName(), pipe]);
  t.after(() => client.close());
  assert.equal((await client.connect(ID)).user.username, 'ana');
  await client.setActivity({ name: 'Hola' });
  assert.equal(received.cmd, 'SET_ACTIVITY');
  assert.deepEqual(received.args.activity, { name: 'Hola' });
});

test('un ID desconocido es un error definitivo', async (t) => {
  const pipe = await fakeDiscord(t, (socket) =>
    socket.end(encode(OP.CLOSE, { code: 4000, message: 'Invalid Client ID' })));
  await assert.rejects(new DiscordClient([pipe]).connect(ID), (e) => e.fatal === true);
});

test('sin Discord abierto da un mensaje claro', async () => {
  await assert.rejects(new DiscordClient([pipeName()]).connect(ID), /No encuentro Discord/);
});

test('construye una actividad completa', () => {
  const { activity, errors } = buildActivity({
    clientId: ID, type: 'watching', display: 'details', name: 'Moonly', details: 'Detalle', state: 'Estado',
    partySize: '1', partyMax: '4', timeMode: 'connection', largeImage: 'logo', largeText: 'Mi logo',
    button1Label: 'Web', button1Url: 'https://example.com',
  }, times);
  assert.deepEqual(errors, {});
  assert.deepEqual(activity, {
    type: 3, status_display_type: 2, name: 'Moonly', details: 'Detalle', state: 'Estado',
    party: { id: 'moonly-presence', size: [1, 4] }, timestamps: { start: 3000 },
    assets: { large_image: 'logo', large_text: 'Mi logo' },
    buttons: [{ label: 'Web', url: 'https://example.com' }],
  });
});

test('señala los campos incorrectos', () => {
  const { errors } = buildActivity({
    clientId: 'abc', details: 'x', stateUrl: 'javascript:alert(1)', partySize: 5, partyMax: 2,
    timeMode: 'custom', smallText: 'sin imagen', button1Label: 'Web', button2Url: 'https://example.com',
  }, times);
  assert.deepEqual(Object.keys(errors).sort(), [
    'button1Url', 'button2Label', 'clientId', 'details', 'partyMax', 'smallImage', 'stateUrl', 'timeStart']);
});
