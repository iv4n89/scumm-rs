// Barrido de salas: carga cada sala con un modulo nuevo, la deja correr y
// guarda una captura. Detecta salas que no cargan, que tiran el motor
// (panic -> trap de WASM) o que se quedan en negro.
//
// Uso: WASM=port.wasm node tools/rooms.mjs <dir_datos> <dir_salida> [ticks] [ultima_sala]
// Escribe <dir_salida>/sala-NN.png y un resumen; sale con 1 si alguna sala
// falla. Una sala en negro puede ser normal (salas a oscuras, menus): mira
// la captura antes de darla por mala.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';

const [data, out, ticksArg, lastArg] = process.argv.slice(2);
if (!process.env.WASM || !data || !out) {
  console.error('uso: WASM=port.wasm node tools/rooms.mjs <dir_datos> <dir_salida> [ticks] [ultima_sala]');
  process.exit(2);
}
const TICKS = Number(ticksArg || 120);
const LAST = Number(lastArg || 99);
const wasm = readFileSync(process.env.WASM);
mkdirSync(out, { recursive: true });

const files = [];
for (let n = 0; existsSync(`${data}/${String(n).padStart(2, '0')}.LFL`); n++) {
  files.push(new Uint8Array(readFileSync(`${data}/${String(n).padStart(2, '0')}.LFL`)));
}

function crc32(buf) {
  let c = -1;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1;
  }
  return (c ^ -1) >>> 0;
}
function chunk(tag, body) {
  const len = Buffer.alloc(4); len.writeUInt32BE(body.length);
  const td = Buffer.concat([Buffer.from(tag), body]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}
function png(path, rgba, w, h) {
  const row = w * 4 + 1;
  const raw = Buffer.alloc(row * h);
  for (let y = 0; y < h; y++) raw.set(rgba.subarray(y * w * 4, (y + 1) * w * 4), y * row + 1);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  writeFileSync(path, Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
    chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0)),
  ]));
}

async function fresh() {
  const { instance } = await WebAssembly.instantiate(wasm, {});
  const ex = instance.exports;
  files.forEach((bytes, n) => {
    const ptr = ex.mm_alloc(bytes.length);
    new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
    if (ex.mm_load_lfl(n) !== 0) throw new Error('mm_load_lfl ' + n);
  });
  if (ex.mm_init() !== 0) throw new Error('mm_init');
  // El guion de arranque pone luces, paleta y variables; sin el, las salas
  // salen en negro.
  ex.mm_start_game();
  for (let t = 0; t < 10; t++) ex.mm_tick();
  return ex;
}

const result = { ok: [], dark: [], missing: [], crash: [] };
for (let room = 1; room <= LAST; room++) {
  const ex = await fresh();
  let stage = 'cargar';
  try {
    if (ex.mm_start_room(room) !== 0) {
      result.missing.push(room);
      continue;
    }
    stage = 'ejecutar';
    for (let t = 0; t < TICKS; t++) ex.mm_tick();
    stage = 'dibujar';
    const ptr = ex.mm_render();
    const rgba = new Uint8Array(ex.memory.buffer, ptr, 320 * 200 * 4);
    // Solo la zona de la sala (filas 8..144): el resto es interfaz.
    let lit = 0;
    for (let i = 320 * 8 * 4; i < 320 * 144 * 4; i += 4) if (rgba[i] | rgba[i + 1] | rgba[i + 2]) lit++;
    png(`${out}/sala-${String(room).padStart(2, '0')}.png`, rgba, 320, 200);
    (lit < 200 ? result.dark : result.ok).push(room);
  } catch (err) {
    result.crash.push(`${room} (${stage}: ${err.message})`);
  }
}

console.log('bien:    ', result.ok.join(' ') || '-');
console.log('en negro:', result.dark.join(' ') || '-');
console.log('no hay:  ', result.missing.join(' ') || '-');
console.log('caidas:  ', result.crash.join('; ') || '-');
process.exit(result.crash.length ? 1 : 0);
