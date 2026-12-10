// Juega una secuencia de acciones contra el modulo WASM de un port, en Node
// y sin navegador. Sirve para probar el motor y un juego de punta a punta.
//
// Uso: WASM=ruta/al/port.wasm node tools/play.mjs <dir_datos> <accion>...
//   <dir_datos>  los NN.LFL tal cual vienen en el disco (se cargan desde
//                00.LFL hasta el primero que falte)
//   Variable H=alto de pantalla (200 por defecto; hasta 400, pantalla alta).
//
// Acciones:
//   f:N          ejecuta N ticks de 1/60 s
//   c:X,Y        clic izquierdo en coordenadas de pantalla (320 x alto)
//   r:X,Y        clic derecho
//   m:X,Y        mueve el cursor
//   k:CODIGO     tecla: numero (27 ESC, 13 Enter, 8 Retroceso, 315 F1,
//                319 F5) o un caracter (k:a)
//   png:RUTA     captura x2 en PNG
//   s            estado: sala, guiones vivos, variables, posicion del ego
//   v:N          imprime la variable N
//   set:N,V      escribe V en la variable N
//   o:OBJ        dueño y estado del objeto (dueño 15 = en la sala)
//   ost:OBJ,E    pone el estado E al objeto
//   give:OBJ[,A] mete OBJ en el inventario del actor A (por defecto el ego);
//                el objeto tiene que estar en la sala actual
//   new          partida nueva
//   room:N       carga la sala N directamente (depuracion)
//   go:R,X,Y     lleva al ego a la sala R en X,Y con la camara (depuracion)
//   tab[:-1]     siguiente objetivo tocable (Tab); enter: clic en el
//   hints:0|1    letras de los verbos (Mayus)
//   sv:N / ld:N  guardar / cargar el hueco N
//   h            crc del fotograma (comparar fotogramas)
//   tron / troff traza de opcodes: troff imprime "guion opcode posicion"
//   kids         informe del panel de personajes
//   ui           1 si la interfaz propia (menu, paneles) esta abierta
//
// Ojo: un clic en un objeto solo forma la frase de verbos; hace falta un
// segundo clic en el mismo sitio para ejecutarla.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';

const [data, ...actions] = process.argv.slice(2);
if (!process.env.WASM || !data) {
  console.error('uso: WASM=port.wasm node tools/play.mjs <dir_datos> <accion>...');
  process.exit(2);
}
const { instance } = await WebAssembly.instantiate(readFileSync(process.env.WASM), {});
const ex = instance.exports;

const lfl = (n) => `${data}/${String(n).padStart(2, '0')}.LFL`;
let last = -1;
for (let n = 0; existsSync(lfl(n)); n++) {
  const bytes = new Uint8Array(readFileSync(lfl(n)));
  const ptr = ex.mm_alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
  if (ex.mm_load_lfl(n) !== 0) throw new Error('mm_load_lfl ' + n);
  last = n;
}
if (last < 0) throw new Error('no hay ' + lfl(0));
if (ex.mm_init() !== 0) throw new Error('mm_init: indice o recursos invalidos');
ex.mm_set_screen_height(Number(process.env.H || 200));
ex.mm_start_game();
console.log(`cargados 00..${String(last).padStart(2, '0')}.LFL`);

let tick = 0;
// Variables de SCUMM v2 utiles (vars.rs).
const VARS = { EGO: 0, CAMX: 2, HAVE_MSG: 3, ROOM: 4, CHARCNT: 7, CURSOR: 21, TNEXT: 25, SENT_VERB: 26, SENT_OBJ1: 27, CLICK_AREA: 32 };
function state() {
  const v = Object.entries(VARS).map(([n, i]) => n + '=' + ex.mm_var(i)).join(' ');
  console.log(`[t=${tick}] sala=${ex.mm_current_room()} guiones=${ex.mm_live_scripts()} ${v}`);
  const ego = ex.mm_var(0);
  console.log(`  ego ${ego}: pos=${ex.mm_actor_x(ego)},${ex.mm_actor_y(ego)} caja=${ex.mm_actor_box(ego)}`);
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
function frame() {
  const ptr = ex.mm_render();   // puede hacer crecer la memoria: leerla despues
  const h = ex.mm_screen_height();
  return { rgba: new Uint8Array(ex.memory.buffer, ptr, 320 * h * 4), h };
}
function png(out) {
  const { rgba, h } = frame();
  const W = 320, S = 2;
  const row = W * S * 4 + 1;
  const raw = Buffer.alloc(row * h * S);
  for (let y = 0; y < h * S; y++) {
    for (let x = 0; x < W * S; x++) {
      const s = ((y / S | 0) * W + (x / S | 0)) * 4;
      raw.set(rgba.subarray(s, s + 4), y * row + 1 + x * 4);
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(W * S, 0); ihdr.writeUInt32BE(h * S, 4); ihdr[8] = 8; ihdr[9] = 6;
  writeFileSync(out, Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
    chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0)),
  ]));
  console.log('escrito ' + out);
}
function trace() {
  // Registros de 9 bytes: guion (i32), opcode (u8), posicion (u32).
  const len = ex.mm_trace_len();
  const b = Buffer.from(new Uint8Array(ex.memory.buffer, ex.mm_trace_ptr(), len));
  for (let i = 0; i + 9 <= len; i += 9) {
    console.log(`  guion ${b.readInt32LE(i)} op ${b[i + 4].toString(16).padStart(2, '0')} @${b.readUInt32LE(i + 5)}`);
  }
}

for (const a of actions) {
  const [cmd, arg = ''] = a.split(/:(.*)/s);
  const [x, y] = arg.split(',').map(Number);
  switch (cmd) {
    case 'f': for (let i = 0; i < Number(arg); i++) { ex.mm_tick(); tick++; } break;
    case 'c': ex.mm_mouse_move(x, y); ex.mm_mouse_down(x, y, 1); ex.mm_mouse_up(x, y, 1); break;
    case 'r': ex.mm_mouse_move(x, y); ex.mm_mouse_down(x, y, 2); ex.mm_mouse_up(x, y, 2); break;
    case 'm': ex.mm_mouse_move(x, y); break;
    case 'k': ex.mm_key(/^\d+$/.test(arg) ? Number(arg) : arg.charCodeAt(0)); break;
    case 'png': png(arg); break;
    case 's': state(); break;
    case 'v': console.log(`var ${arg} = ${ex.mm_var(Number(arg))}`); break;
    case 'set': ex.mm_set_var(x, y); break;
    case 'o': console.log(`objeto ${x}: dueño=${ex.mm_obj_owner(x)} estado=${ex.mm_obj_state(x)}`); break;
    case 'ost': ex.mm_set_obj_state(x, y); break;
    case 'give': {
      const actor = arg.includes(',') ? y : ex.mm_var(0);
      console.log('dar', x, 'a', actor, ex.mm_give(x, actor) === 0 ? 'ok' : 'FALLO (no esta en la sala?)');
      break;
    }
    case 'go': { const [rm, gx, gy] = arg.split(',').map(Number); console.log('go', ex.mm_put_ego(rm, gx, gy) === 0 ? 'ok' : 'FALLO'); break; }
    case 'new': ex.mm_start_game(); break;
    case 'room': console.log('sala', arg, ex.mm_start_room(Number(arg)) === 0 ? 'ok' : 'FALLO'); break;
    case 'tab': ex.mm_hotspot(Number(arg || 1)); break;
    case 'enter': console.log('enter', ex.mm_hotspot_click() ? 'clic' : 'sin objetivo'); break;
    case 'hints': ex.mm_key_hints(Number(arg)); break;
    case 'sv': console.log('guardar', arg, ex.mm_save_state(Number(arg)) === 0 ? 'ok' : 'FALLO'); break;
    case 'ld': console.log('cargar', arg, ex.mm_load_state(Number(arg)) === 0 ? 'ok' : 'FALLO'); break;
    case 'h': console.log(`[t=${tick}] crc=${crc32(frame().rgba).toString(16)}`); break;
    case 'tron': ex.mm_set_trace(true); break;
    case 'troff': trace(); ex.mm_set_trace(false); break;   // leer antes de apagar: apagar la borra
    case 'kids': {
      const n = ex.mm_kids_report();
      console.log(Buffer.from(new Uint8Array(ex.memory.buffer, ex.mm_report_ptr(), n)).toString('latin1'));
      break;
    }
    case 'ui': console.log('ui', ex.mm_ui_open()); break;
    default: throw new Error('accion desconocida: ' + a);
  }
}
