// Pegamento minimo con el modulo WASM. Sin dependencias ni bundler.
'use strict';

const SCREEN_W = 320;
const SCREEN_H = 200;
const LAST_LFL = 53;
const TICKS_PER_SECOND = 60;
const SAMPLE_RATE = 22050;
const NUM_SLOTS = 100;
const SLOT_KEY = (n) => 'mmv2-slot-' + n;

const canvas = document.getElementById('screen');
const view = createView(canvas);   // crt.js
const msg = document.getElementById('msg');
const slotInput = document.getElementById('slot');
const btnMute = document.getElementById('btn-mute');
const btnMusic = document.getElementById('btn-music');
const MUSIC_OFF_KEY = 'mmv2-musica-no';

let ex = null;
let audio = null;
let muted = false;
const playing = new Map();   // id de sonido -> AudioBufferSourceNode
// Sonidos en bucle: se generan en continuo y se encadenan trozos.
const streams = new Map();   // id -> { next: tiempo de audio, nodes: Set }
const STREAM_CHUNK = 4096;
const STREAM_AHEAD = 0.5;    // segundos generados por delante
const slotLen = new Array(NUM_SLOTS).fill(0);

function lflName(n) {
  return String(n).padStart(2, '0') + '.LFL';
}

function setMsg(text) {
  msg.textContent = text;
}

// --- coordenadas logicas -------------------------------------------------

function toLogical(e) {
  return view.toLogical(e.clientX, e.clientY);
}

// --- sonido ---------------------------------------------------------------

function ensureAudio() {
  if (audio === null) {
    const Ctor = window.AudioContext || window.webkitAudioContext;
    if (!Ctor) return false;
    audio = new Ctor();
  }
  if (audio.state === 'suspended') audio.resume();
  return true;
}

function pcmToBuffer(n) {
  const pcm = new Int16Array(ex.memory.buffer, ex.mm_sound_pcm_ptr(), n);
  const buffer = audio.createBuffer(1, n, SAMPLE_RATE);
  const ch = buffer.getChannelData(0);
  for (let i = 0; i < n; i++) ch[i] = pcm[i] / 32768;
  return buffer;
}

function stopStream(id) {
  const s = streams.get(id);
  if (!s) return;
  for (const node of s.nodes) {
    try { node.stop(); } catch (_) { /* ya parado */ }
  }
  streams.delete(id);
  ex.mm_sound_stream_close(id);
}

function startStream(id) {
  if (!ex.mm_sound_stream_open(id, SAMPLE_RATE)) return;
  streams.set(id, { next: audio.currentTime + 0.05, nodes: new Set() });
  pumpStreams();
}

// Encola trozos hasta tener STREAM_AHEAD segundos por delante.
function pumpStreams() {
  if (audio === null) return;
  for (const [id, s] of Array.from(streams)) {
    if (s.next < audio.currentTime) s.next = audio.currentTime + 0.05;
    while (s.next < audio.currentTime + STREAM_AHEAD) {
      const n = ex.mm_sound_stream_read(id, STREAM_CHUNK);
      if (!n) {
        streams.delete(id);
        ex.mm_sound_stream_close(id);
        break;
      }
      const src = audio.createBufferSource();
      src.buffer = pcmToBuffer(n);
      src.connect(audio.destination);
      src.start(s.next);
      s.next += n / SAMPLE_RATE;
      s.nodes.add(src);
      src.onended = () => s.nodes.delete(src);
    }
  }
}

function stopSound(id) {
  stopStream(id);
  const src = playing.get(id);
  if (src) {
    try { src.stop(); } catch (_) { /* ya parado */ }
    playing.delete(id);
  }
}

function stopAllSounds() {
  for (const id of Array.from(playing.keys())) stopSound(id);
  for (const id of Array.from(streams.keys())) stopStream(id);
}

// --- musica de NES --------------------------------------------------------
// La version de DOS solo tiene musica en el titulo y la intro. Encima del
// juego suena la banda sonora de NES. Prioridad, de mayor a menor:
//   1. musica que suena dentro del juego (radio, Victrola, arcade...): sale
//      de los sonidos de DOS que la disparan, que entonces no se reproducen;
//   2. pista propia de la sala (titulo, plato de TV, editorial, Edsel...);
//   3. escenas "Mientras tanto..." sin el chaval actual: tema de los Edison;
//   4. tema del chaval que se controla (VAR_EGO).
// Si falta un fichero en music/, en ese momento suena lo que traiga el juego.

const MUSIC_DIR = 'music/';
const MUSIC_VOLUME = 0.5;
const MUSIC_FADE = 0.6;          // segundos de fundido al cambiar de tema
const MUSIC_CACHE = 3;           // pistas decodificadas en memoria
const CUTSCENE_DELAY = 1500;     // ms de escena antes de pasar al tema Edison
const VAR_CURSORSTATE = 21;      // vale 200 durante una escena (o2_cutscene)

// VAR_EGO -> tema del chaval.
const KID_TRACK = {
  1: 'syd', 2: 'razor', 3: 'dave', 4: 'michael', 5: 'bernard', 6: 'wendy', 7: 'jeff',
};
// Salas con pista propia.
const ROOM_TRACK = {
  45: 'titulo', 33: 'titulo',              // titulo/seleccion e intro
  2: 'dr_fred', 31: 'dr_fred',             // laboratorio del Dr. Fred
  40: 'mark', 41: 'mark',                  // anuncio y oficina de la editorial
  42: 'talk_show',                         // plato de television
  32: 'edsel', 46: 'edsel', 48: 'edsel',   // el Edsel despega
  39: 'arcade',                            // records de Lio de Meteoritos
};
// Musica de DOS de la intro: calla si suena el titulo de NES.
const DOS_INTRO_MUSIC = new Set([56, 57, 58]);

// Sonido de DOS -> pista de NES que lo sustituye (o null si se deja).
function soundTrack(id, room) {
  switch (id) {
    case 20: // radio o equipo de musica encendidos
      if (room === 20) return 'eddie_van_tentacle';
      if (room === 21) return 'radio_espacial';
      return 'doo_dop_deep';
    case 44: return 'tentaculo';                       // disco en la Victrola
    case 11: return room === 18 ? 'arcade' : null;      // Lio de Meteoritos
    case 59: return 'fusion_nuclear';                  // alarma del reactor
    case 69: return 'explosion';
    case 55: return 'final';
    default: return null;
  }
}

const music = {
  want: null,        // pista que toca segun el estado del juego
  playing: null,     // pista que suena (o que termino, si no hace bucle)
  node: null,        // AudioBufferSourceNode sonando
  gain: null,
  cache: new Map(),  // nombre -> AudioBuffer
  missing: new Set(),
  loops: {},         // nombre -> [inicio, fin] en segundos (music/loops.json)
  overlays: [],      // [{ id, track }] musica disparada por sonidos de DOS
  cutsceneSince: 0,
  off: localStorage.getItem(MUSIC_OFF_KEY) === '1',   // boton "Musica: no"
};

function available(name) {
  return name !== null && !music.missing.has(name);
}

function wantedTrack() {
  for (let i = music.overlays.length - 1; i >= 0; i--) {
    if (available(music.overlays[i].track)) return music.overlays[i].track;
  }
  const room = ex.mm_current_room();
  if (available(ROOM_TRACK[room] || null)) return ROOM_TRACK[room];
  const ego = ex.mm_var(0);
  const meanwhile = ex.mm_var(VAR_CURSORSTATE) === 200 && ex.mm_actor_room(ego) !== room;
  if (!meanwhile) music.cutsceneSince = 0;
  else if (music.cutsceneSince === 0) music.cutsceneSince = performance.now();
  if (meanwhile && performance.now() - music.cutsceneSince >= CUTSCENE_DELAY && available('edison')) {
    return 'edison';
  }
  return KID_TRACK[ego] || null;
}

async function loadTrack(name) {
  if (music.cache.has(name)) return music.cache.get(name);
  if (music.missing.has(name)) return null;
  try {
    const res = await fetch(MUSIC_DIR + name + '.mp3');
    if (!res.ok) throw new Error(res.status);
    const buffer = await audio.decodeAudioData(await res.arrayBuffer());
    music.cache.set(name, buffer);
    while (music.cache.size > MUSIC_CACHE) {
      music.cache.delete(music.cache.keys().next().value);
    }
    return buffer;
  } catch (_) {
    music.missing.add(name);
    return null;
  }
}

function fadeOutMusic() {
  if (music.node === null) return;
  const { node, gain } = music;
  const t = audio.currentTime;
  node.onended = null;
  gain.gain.cancelScheduledValues(t);
  gain.gain.setValueAtTime(gain.gain.value, t);
  gain.gain.linearRampToValueAtTime(0, t + MUSIC_FADE);
  try { node.stop(t + MUSIC_FADE + 0.05); } catch (_) { /* ya parado */ }
  music.node = null;
  music.gain = null;
}

async function startTrack(name) {
  const buffer = await loadTrack(name);
  if (music.want !== name || muted) return;
  if (buffer === null) {
    music.playing = null;   // sin fichero: que se reevalue la prioridad
    return;
  }
  const t = audio.currentTime;
  const gain = audio.createGain();
  gain.gain.setValueAtTime(0, t);
  gain.gain.linearRampToValueAtTime(MUSIC_VOLUME, t + MUSIC_FADE);
  gain.connect(audio.destination);
  const src = audio.createBufferSource();
  src.buffer = buffer;
  const loop = music.loops[name];
  if (loop) {
    src.loop = true;
    src.loopStart = loop[0];
    src.loopEnd = loop[1];
  } else {
    // Pista de una sola vez: al acabar deja de mandar la musica que la disparo.
    src.onended = () => {
      if (music.node !== src) return;
      music.node = null;
      music.overlays = music.overlays.filter((o) => o.track !== name);
    };
  }
  src.connect(gain);
  src.start();
  music.node = src;
  music.gain = gain;
}

// Se llama cada frame: cambia de pista cuando cambia el estado del juego.
function updateMusic() {
  if (audio === null || muted || music.off) return;
  const want = wantedTrack();
  if (want === music.want && (music.playing === want || !available(want))) return;
  music.want = want;
  music.playing = want;
  fadeOutMusic();
  if (want !== null) startTrack(want);
}

function stopMusic() {
  if (audio !== null) fadeOutMusic();
  music.want = null;
  music.playing = null;
}

// Eventos de sonido del motor. Devuelve true si la musica de NES sustituye
// al sonido de DOS y este no debe reproducirse.
function musicSoundEvent(type, id) {
  if (type === 3) {
    music.overlays = music.overlays.filter((o) => !music.loops[o.track]);
    return false;
  }
  if (type === 2) {
    music.overlays = music.overlays.filter((o) => o.id !== id || !music.loops[o.track]);
    return false;
  }
  if (music.off) return DOS_INTRO_MUSIC.has(id);
  if (DOS_INTRO_MUSIC.has(id) && available(ROOM_TRACK[ex.mm_current_room()] || null)) return true;
  const track = soundTrack(id, ex.mm_current_room());
  if (!available(track)) return false;
  music.overlays = music.overlays.filter((o) => o.id !== id);
  music.overlays.push({ id, track });
  if (music.playing === track) music.playing = null;   // relanzar si se repite
  return true;
}

async function loadMusicLoops() {
  try {
    const res = await fetch(MUSIC_DIR + 'loops.json');
    if (res.ok) music.loops = await res.json();
  } catch (_) { /* opcional */ }
}

function playSound(id) {
  stopSound(id);
  if (muted || !ensureAudio()) return;
  if ((ex.mm_sound_info(id) & 2) !== 0) {
    startStream(id);
    return;
  }
  const n = ex.mm_render_sound(id, SAMPLE_RATE);
  if (!n) return;
  const src = audio.createBufferSource();
  src.buffer = pcmToBuffer(n);
  src.connect(audio.destination);
  src.start();
  playing.set(id, src);
  src.onended = () => { if (playing.get(id) === src) playing.delete(id); };
}

function drainSoundEvents() {
  // mm_sound_events() recoge la cola; solo despues la longitud es la buena.
  const ptr = ex.mm_sound_events();
  const len = ex.mm_sound_events_len();
  if (!len) return;
  const ev = new Uint8Array(ex.memory.buffer, ptr, len).slice();
  for (let i = 0; i + 2 < ev.length; i += 3) {
    const type = ev[i];
    const id = ev[i + 1] | (ev[i + 2] << 8);
    const replaced = musicSoundEvent(type, id);
    if (type === 1) { if (!replaced) playSound(id); }
    else if (type === 2) stopSound(id);
    else if (type === 3) stopAllSounds();
  }
}

// --- guardar / cargar ----------------------------------------------------

function b64encode(u8) {
  let s = '';
  for (let i = 0; i < u8.length; i += 0x8000) {
    s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000));
  }
  return btoa(s);
}

function b64decode(text) {
  const s = atob(text);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

function restoreSlots() {
  for (let n = 0; n < NUM_SLOTS; n++) {
    const text = localStorage.getItem(SLOT_KEY(n));
    if (!text) continue;
    try {
      const blob = b64decode(text);
      const ptr = ex.mm_alloc(blob.length);
      new Uint8Array(ex.memory.buffer, ptr, blob.length).set(blob);
      if (ex.mm_slot_set(n) === 0) slotLen[n] = blob.length;
    } catch (err) {
      console.warn('hueco ' + n + ' no restaurado', err);
    }
  }
}

// El juego tambien guarda por su cuenta (guiones): se sincroniza el almacen
// local con los huecos del motor cuando cambia su tamano.
function syncSlots() {
  for (let n = 0; n < NUM_SLOTS; n++) {
    const len = ex.mm_slot_len(n);
    if (len === slotLen[n]) continue;
    if (len === 0) {
      localStorage.removeItem(SLOT_KEY(n));
      slotLen[n] = 0;
      continue;
    }
    const blob = new Uint8Array(ex.memory.buffer, ex.mm_slot_ptr(n), len).slice();
    try {
      localStorage.setItem(SLOT_KEY(n), b64encode(blob));
      slotLen[n] = len;
    } catch (err) {
      setMsg('no se pudo guardar en el navegador (almacen lleno)');
      return;
    }
  }
}

// --- autoguardado ---------------------------------------------------------
// Hueco 0 (fuera de la barra y del menu del juego, que usan 1..). Se guarda
// al ocultar o cerrar la pagina (en movil el navegador puede matar la
// pestana sin avisar) y cada minuto; al abrir la web se continua desde ahi.

const AUTOSAVE_SLOT = 0;
const AUTOSAVE_MS = 60000;
const NO_AUTOSAVE_ROOMS = new Set([45, 33, 50]);   // titulo, intro, menu

function autosave() {
  if (ex === null || NO_AUTOSAVE_ROOMS.has(ex.mm_current_room())) return;
  if (ex.mm_save_state(AUTOSAVE_SLOT) === 0) syncSlots();
}

function forgetAutosave() {
  localStorage.removeItem(SLOT_KEY(AUTOSAVE_SLOT));
  slotLen[AUTOSAVE_SLOT] = ex.mm_slot_len(AUTOSAVE_SLOT);   // que syncSlots no lo reescriba
}

function currentSlot() {
  const n = Number(slotInput.value);
  if (!Number.isInteger(n) || n < 1 || n >= NUM_SLOTS) {
    setMsg('hueco no valido (1-99)');
    return -1;
  }
  return n;
}

// --- arranque ------------------------------------------------------------

async function boot() {
  const res = await fetch('maniac_web.wasm');
  if (!res.ok) throw new Error('no se pudo leer maniac_web.wasm');
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  ex = instance.exports;

  for (let n = 0; n <= LAST_LFL; n++) {
    const r = await fetch('data/' + lflName(n));
    if (!r.ok) throw new Error('no se pudo leer data/' + lflName(n));
    const bytes = new Uint8Array(await r.arrayBuffer());
    const ptr = ex.mm_alloc(bytes.length);
    new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
    if (ex.mm_load_lfl(n) !== 0) throw new Error('mm_load_lfl(' + n + ')');
    setMsg('cargando ' + n + '/' + LAST_LFL + '…');
  }

  if (ex.mm_init() !== 0) throw new Error('mm_init: indice o cadena de recursos invalida');

  restoreSlots();

  const params = new URLSearchParams(location.search);
  const debugRoom = params.get('sala');
  if (debugRoom !== null) {
    if (ex.mm_start_room(Number(debugRoom)) !== 0) throw new Error('no existe la sala ' + debugRoom);
  } else {
    ex.mm_start_game();
  }
  const resumed = debugRoom === null && ex.mm_slot_len(AUTOSAVE_SLOT) > 0
    && ex.mm_load_state(AUTOSAVE_SLOT) === 0;

  const tickMs = 1000 / (Number(params.get('fps')) || TICKS_PER_SECOND);
  let last = performance.now();
  let debt = 0;
  let syncAt = last + 2000;

  function frame(now) {
    debt += now - last;
    last = now;
    let ticks = 0;
    while (debt >= tickMs && ticks < 5) {
      for (let k = 0; k < (fastForward ? FF_SPEED : 1); k++) ex.mm_tick();
      debt -= tickMs;
      ticks++;
    }
    if (debt > tickMs * 5) debt = 0;   // tras una pausa larga no se acelera

    drainSoundEvents();
    pumpStreams();
    updateMusic();
    if (audio !== null) {
      const paused = ex.mm_paused() !== 0;
      if (paused && audio.state === 'running') audio.suspend();
      else if (!paused && audio.state === 'suspended' && !muted) audio.resume();
    }

    // Callejon sin salida (deadends.rs): el aviso lo dibuja el motor;
    // aqui se deja tambien en la barra y se hace vibrar el movil.
    if (ex.mm_dead_end() >= 0) {
      setMsg('callejón sin salida: ⟲ Atrás (o Retroceso) vuelve atrás en el tiempo');
      if (navigator.vibrate) navigator.vibrate(200);
    }

    const ptr = ex.mm_render();
    // La memoria puede crecer entre frames: hay que rehacer la vista.
    view.draw(new Uint8Array(ex.memory.buffer, ptr, SCREEN_W * SCREEN_H * 4));

    if (now >= syncAt) {
      syncSlots();
      syncAt = now + 2000;
    }
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
  loadMusicLoops();

  setMsg(debugRoom !== null ? 'sala ' + debugRoom
    : resumed ? 'continúas donde lo dejaste (Nueva para empezar de cero)' : 'listo');
  installInput();
  installUi();
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') autosave();
  });
  window.addEventListener('pagehide', autosave);
  setInterval(autosave, AUTOSAVE_MS);
}

// --- entrada -------------------------------------------------------------

function installInput() {
  let pressTimer = null;
  let longPress = false;

  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  canvas.addEventListener('pointermove', (e) => {
    const [x, y] = toLogical(e);
    ex.mm_mouse_move(x, y);
  });

  canvas.addEventListener('pointerdown', (e) => {
    ensureAudio();
    const [x, y] = toLogical(e);
    canvas.setPointerCapture(e.pointerId);
    ex.mm_mouse_move(x, y);
    if (e.pointerType === 'mouse') {
      const button = e.button === 2 ? 2 : 1;
      ex.mm_mouse_down(x, y, button);
      return;
    }
    // En tactil el clic se hace al soltar; una pulsacion larga hace de
    // boton derecho.
    longPress = false;
    pressTimer = setTimeout(() => {
      longPress = true;
      ex.mm_mouse_down(x, y, 2);
      ex.mm_mouse_up(x, y, 2);
    }, 500);
  });

  function release(e) {
    if (pressTimer !== null) {
      clearTimeout(pressTimer);
      pressTimer = null;
    }
    const [x, y] = toLogical(e);
    if (e.pointerType === 'mouse') {
      ex.mm_mouse_up(x, y, e.button === 2 ? 2 : 1);
    } else if (!longPress) {
      ex.mm_mouse_move(x, y);
      ex.mm_mouse_down(x, y, 1);
      ex.mm_mouse_up(x, y, 1);
    }
  }

  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', () => {
    if (pressTimer !== null) {
      clearTimeout(pressTimer);
      pressTimer = null;
    }
    longPress = true;
  });

  // Teclado: ESC salta escenas; el resto se pasa como ASCII.
  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.target instanceof HTMLInputElement) return;
    if (e.key === 'Backspace') {
      e.preventDefault();
      rewind();
      return;
    }
    // Ayudas de teclado (motor, hotspots.rs): Tab recorre lo que se puede
    // tocar, Enter hace clic ahi y Mayus muestra las teclas de los verbos.
    if (e.key === 'Shift') {
      ex.mm_key_hints(1);
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      ex.mm_hotspot(e.shiftKey ? -1 : 1);
      return;
    }
    if (e.key === 'Enter' && ex.mm_hotspot_click()) {
      e.preventDefault();
      ensureAudio();
      return;
    }
    let code = 0;
    const fkey = /^F([1-9])$/.exec(e.key);
    if (fkey) code = 314 + Number(fkey[1]);   // F1..F9 -> 315..323 (F5: menu)
    else if (e.key === 'Escape') code = 27;
    else if (e.key === 'Enter') code = 13;
    else if (e.key === ' ') code = 32;
    else if (e.key.length === 1) code = e.key.toLowerCase().charCodeAt(0);
    if (code === 0 || code >= 0x200) return;
    e.preventDefault();
    ensureAudio();
    ex.mm_key(code);
  });
}

// Maquina del tiempo: el motor guarda una instantanea cada 5 s (5 minutos).
function rewind() {
  ensureAudio();
  const secs = ex.mm_rewind();
  setMsg(secs < 0 ? 'no hay nada a lo que volver' : 'has vuelto ' + secs + ' s atrás');
}

// --- avance rapido -------------------------------------------------------
// Mientras se mantiene Ctrl o el boton, el juego corre a FF_SPEED (para
// paseos largos y escenas ya vistas). El sonido sigue a velocidad normal.
const FF_SPEED = 4;
let fastForward = false;

function setFastForward(on) {
  fastForward = on;
  document.getElementById('btn-ff').classList.toggle('on', on);
}

window.addEventListener('keydown', (e) => { if (e.key === 'Control') setFastForward(true); });
window.addEventListener('keyup', (e) => { if (e.key === 'Control') setFastForward(false); });
window.addEventListener('blur', () => setFastForward(false));

// --- panel de chavales (kids.rs) -----------------------------------------

function renderKids() {
  const panel = document.getElementById('kids');
  if (panel.hidden || ex === null) return;
  const len = ex.mm_kids_report();
  const text = new TextDecoder('latin1').decode(new Uint8Array(ex.memory.buffer, ex.mm_report_ptr(), len));
  panel.replaceChildren();
  for (const line of text.split('\n')) {
    if (!line) continue;
    const [, name, room, cur, items] = line.split('\t');
    const h = document.createElement('h3');
    h.textContent = name;
    if (cur === '1') h.className = 'cur';
    const p = document.createElement('p');
    const r = document.createElement('span');
    r.className = 'room';
    r.textContent = room;
    p.append(r, document.createElement('br'), items ? items.split('|').join(', ') : 'no lleva nada');
    panel.append(h, p);
  }
  if (!panel.childElementCount) panel.textContent = 'Aún no hay chavales en juego.';
}

// --- exportar e importar partidas ----------------------------------------
// Un archivo JSON con todos los huecos (incluido el autoguardado), en el
// mismo base64 que se usa en localStorage.

const EXPORT_FORMAT = 'maniac-mansion-v2-partidas';
const games = (n) => n === 1 ? '1 partida' : n + ' partidas';

function exportSaves() {
  syncSlots();
  const slots = {};
  for (let n = 0; n < NUM_SLOTS; n++) {
    const text = localStorage.getItem(SLOT_KEY(n));
    if (text) slots[n] = text;
  }
  if (!Object.keys(slots).length) {
    setMsg('no hay partidas guardadas que exportar');
    return;
  }
  const blob = new Blob([JSON.stringify({ format: EXPORT_FORMAT, version: 1, slots })], { type: 'application/json' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = 'maniac-mansion-partidas-' + new Date().toISOString().slice(0, 10) + '.json';
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
  setMsg(games(Object.keys(slots).length) + ' exportada' + (Object.keys(slots).length === 1 ? '' : 's'));
}

async function importSaves(file) {
  let data;
  try {
    data = JSON.parse(await file.text());
  } catch {
    data = null;
  }
  if (!data || data.format !== EXPORT_FORMAT || typeof data.slots !== 'object') {
    setMsg('ese archivo no es una exportación de partidas');
    return;
  }
  let count = 0;
  for (const [key, text] of Object.entries(data.slots)) {
    const n = Number(key);
    if (!Number.isInteger(n) || n < 0 || n >= NUM_SLOTS || typeof text !== 'string') continue;
    let blob;
    try {
      blob = b64decode(text);
    } catch {
      continue;
    }
    const ptr = ex.mm_alloc(blob.length);
    new Uint8Array(ex.memory.buffer, ptr, blob.length).set(blob);
    if (ex.mm_slot_set(n) !== 0) continue;
    localStorage.setItem(SLOT_KEY(n), text);
    slotLen[n] = blob.length;
    count++;
  }
  setMsg(games(count) + ' importada' + (count === 1 ? '' : 's') + ' (Cargar para jugar)');
}

function releaseHints() {
  if (ex !== null) ex.mm_key_hints(0);
}
window.addEventListener('keyup', (e) => { if (e.key === 'Shift') releaseHints(); });
window.addEventListener('blur', releaseHints);

// Opciones de imagen (crt.js), recordadas en el navegador.
const CRT_KEY = 'mmv2-crt';
const ASPECT_KEY = 'mmv2-4x3';

function installViewOptions() {
  const btnCrt = document.getElementById('btn-crt');
  const btnAspect = document.getElementById('btn-aspect');
  const state = {
    crt: localStorage.getItem(CRT_KEY) === '1',
    aspect43: localStorage.getItem(ASPECT_KEY) === '1',
  };
  const apply = () => {
    view.setOptions(state);
    btnCrt.textContent = state.crt ? 'CRT: sí' : 'CRT: no';
    btnAspect.textContent = state.aspect43 ? '4:3' : '16:10';
    localStorage.setItem(CRT_KEY, state.crt ? '1' : '0');
    localStorage.setItem(ASPECT_KEY, state.aspect43 ? '1' : '0');
  };
  if (!view.hasCrt) btnCrt.hidden = true;
  btnCrt.addEventListener('click', () => { state.crt = !state.crt; apply(); });
  btnAspect.addEventListener('click', () => { state.aspect43 = !state.aspect43; apply(); });
  apply();
}

function installUi() {
  installViewOptions();
  const btnFf = document.getElementById('btn-ff');
  btnFf.addEventListener('pointerdown', (e) => { btnFf.setPointerCapture(e.pointerId); setFastForward(true); });
  btnFf.addEventListener('pointerup', () => setFastForward(false));
  btnFf.addEventListener('pointercancel', () => setFastForward(false));
  btnFf.addEventListener('contextmenu', (e) => e.preventDefault());

  const btnKids = document.getElementById('btn-kids');
  btnKids.addEventListener('click', () => {
    const panel = document.getElementById('kids');
    panel.hidden = !panel.hidden;
    renderKids();
  });
  setInterval(renderKids, 500);

  document.getElementById('btn-export').addEventListener('click', exportSaves);
  const fileInput = document.getElementById('import-file');
  document.getElementById('btn-import').addEventListener('click', () => fileInput.click());
  fileInput.addEventListener('change', () => {
    if (fileInput.files.length) importSaves(fileInput.files[0]);
    fileInput.value = '';
  });
  const btnRewind = document.getElementById('btn-rewind');
  btnRewind.addEventListener('click', rewind);
  setInterval(() => {
    const age = ex.mm_rewind_age();
    btnRewind.disabled = age < 0;
    btnRewind.textContent = age < 0 ? '⟲ Atrás' : '⟲ ' + age + ' s';
  }, 500);

  document.getElementById('btn-new').addEventListener('click', () => {
    ensureAudio();
    stopAllSounds();
    ex.mm_start_game();
    forgetAutosave();
    setMsg('partida nueva');
  });

  document.getElementById('btn-save').addEventListener('click', () => {
    const n = currentSlot();
    if (n < 0) return;
    if (ex.mm_save_state(n) !== 0) {
      setMsg('no se pudo guardar');
      return;
    }
    syncSlots();
    setMsg('guardado en el hueco ' + n);
  });

  document.getElementById('btn-load').addEventListener('click', () => {
    const n = currentSlot();
    if (n < 0) return;
    if (ex.mm_load_state(n) !== 0) {
      setMsg(ex.mm_slot_len(n) === 0
        ? 'el hueco ' + n + ' esta vacio'
        : 'el hueco ' + n + ' es de una version anterior y no se puede cargar');
      return;
    }
    stopAllSounds();
    setMsg('cargado el hueco ' + n);
  });

  // Teclas para pantallas sin teclado.
  const keyButton = (id, code) => {
    document.getElementById(id).addEventListener('click', () => {
      ensureAudio();
      ex.mm_key(code);
    });
  };
  keyButton('btn-esc', 27);
  keyButton('btn-menu', 319);
  keyButton('btn-pause', 32);

  const showMusic = () => { btnMusic.textContent = music.off ? 'Música: no' : 'Música: sí'; };
  showMusic();
  btnMusic.addEventListener('click', () => {
    music.off = !music.off;
    localStorage.setItem(MUSIC_OFF_KEY, music.off ? '1' : '0');
    showMusic();
    if (music.off) {
      stopMusic();
      music.overlays = [];
      for (const id of DOS_INTRO_MUSIC) stopSound(id);
    }
  });

  btnMute.addEventListener('click', () => {
    muted = !muted;
    btnMute.textContent = muted ? 'Sonido: no' : 'Sonido: sí';
    if (muted) {
      stopAllSounds();
      stopMusic();
    }
  });
}

boot().catch((err) => {
  setMsg('error: ' + err.message);
  console.error(err);
});
