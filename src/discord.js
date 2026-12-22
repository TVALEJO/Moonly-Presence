// Cliente mínimo del protocolo IPC local de Discord.
// Cada mensaje: opcode (int32 LE) + longitud (int32 LE) + JSON en UTF-8.
const net = require('node:net');
const { randomUUID } = require('node:crypto');
const { EventEmitter } = require('node:events');

const OP = { HANDSHAKE: 0, FRAME: 1, CLOSE: 2, PING: 3, PONG: 4 };
const TIMEOUT = 10000;

function encode(op, data) {
  const body = Buffer.from(JSON.stringify(data));
  const head = Buffer.alloc(8);
  head.writeInt32LE(op, 0);
  head.writeInt32LE(body.length, 4);
  return Buffer.concat([head, body]);
}

// Un mensaje puede llegar partido o pegado a otro: se acumula hasta tenerlo entero.
function createDecoder(onMessage) {
  let buffer = Buffer.alloc(0);
  return (chunk) => {
    buffer = Buffer.concat([buffer, chunk]);
    while (buffer.length >= 8) {
      const length = buffer.readInt32LE(4);
      if (buffer.length < 8 + length) return;
      const op = buffer.readInt32LE(0);
      const body = buffer.subarray(8, 8 + length).toString();
      buffer = buffer.subarray(8 + length);
      onMessage(op, JSON.parse(body));
    }
  };
}

const defaultPipes = () =>
  Array.from({ length: 10 }, (_, i) => `\\\\?\\pipe\\discord-ipc-${i}`);

function openPipe(path) {
  return new Promise((resolve, reject) => {
    const socket = net.createConnection(path);
    socket.once('error', reject);
    socket.once('connect', () => {
      socket.off('error', reject);
      resolve(socket);
    });
  });
}

// Emite 'close' (Error | null) una sola vez cuando se pierde la conexión.
class DiscordClient extends EventEmitter {
  constructor(pipes = defaultPipes()) {
    super();
    this.pipes = pipes;
    this.pending = new Map();
    this.socket = null;
    this.closed = false;
  }

  async connect(clientId) {
    for (const path of this.pipes) {
      try {
        this.socket = await openPipe(path);
        break;
      } catch { /* se prueba el siguiente */ }
    }
    if (!this.socket) throw new Error('No encuentro Discord. Abre la app de escritorio.');
    if (this.closed) {
      this.socket.destroy();
      throw new Error('Conexión cancelada.');
    }

    const socket = this.socket;
    const ready = this.#wait('ready');
    const decode = createDecoder((op, data) => this.#handle(op, data));
    socket.on('data', (chunk) => {
      try { decode(chunk); } catch (error) { this.#finish(error); }
    });
    socket.on('error', (error) => this.#finish(error));
    socket.on('close', () => this.#finish(new Error('Discord cerró la conexión.')));
    socket.write(encode(OP.HANDSHAKE, { v: 1, client_id: clientId }));
    return ready;
  }

  setActivity(activity) {
    const nonce = randomUUID();
    const reply = this.#wait(nonce);
    this.socket.write(encode(OP.FRAME, {
      cmd: 'SET_ACTIVITY',
      args: { pid: process.pid, activity },
      nonce,
    }));
    return reply;
  }

  // Al cerrar la conexión, Discord retira la presencia.
  close() {
    this.#finish(null);
  }

  #wait(key) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(key);
        reject(new Error('Discord no respondió.'));
      }, TIMEOUT);
      this.pending.set(key, { resolve, reject, timer });
    });
  }

  #settle(key, error, value) {
    const entry = this.pending.get(key);
    if (!entry) return;
    this.pending.delete(key);
    clearTimeout(entry.timer);
    if (error) entry.reject(error);
    else entry.resolve(value);
  }

  #handle(op, data) {
    if (op === OP.PING) return this.socket.write(encode(OP.PONG, data));
    if (op === OP.CLOSE) {
      const error = new Error(
        data.code === 4000 ? 'Discord no reconoce ese ID de aplicación.' : data.message);
      error.fatal = data.code === 4000;
      return this.#finish(error);
    }
    if (op !== OP.FRAME) return;
    if (data.evt === 'READY') return this.#settle('ready', null, data.data);
    if (data.evt === 'ERROR') return this.#settle(data.nonce, new Error(data.data.message));
    this.#settle(data.nonce, null, data.data);
  }

  #finish(error) {
    if (this.closed) return;
    this.closed = true;
    for (const key of [...this.pending.keys()]) {
      this.#settle(key, error ?? new Error('Conexión cancelada.'));
    }
    this.socket?.destroy();
    this.emit('close', error);
  }
}

module.exports = { DiscordClient, encode, createDecoder, OP };
