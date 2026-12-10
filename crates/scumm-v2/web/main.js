// Pegamento minimo con el modulo WASM. Sin dependencias ni bundler.
//
// Plantilla comun de los ports de scumm-rs: lo propio de cada juego (datos,
// musica, nombres) llega en el objeto GAME de game.js, que la pagina carga
// antes que este fichero. Ver README de scumm-rs.
'use strict';

const SCREEN_W = 320;
const TICKS_PER_SECOND = 60;
const SAMPLE_RATE = 22050;
const NUM_SLOTS = 100;
const STORE = (key) => GAME.id + '-' + key;   // claves de localStorage
const SLOT_KEY = (n) => STORE('slot-' + n);
const META_KEY = (n) => STORE('slot-' + n + '-meta');   // sala, miniatura y fecha
const TEXT_SPEED_KEY = STORE('texto');
const QUICK_SLOT = 9;   // F6 / F9
document.title = GAME.title;

const canvas = document.getElementById('screen');
const view = createView(canvas);   // crt.js
const msg = document.getElementById('msg');
const MUSIC_OFF_KEY = STORE('musica-no');
const MUTED_KEY = STORE('sonido-no');

let ex = null;
let audio = null;
let muted = localStorage.getItem(MUTED_KEY) === '1';
const playing = new Map();   // id de sonido -> AudioBufferSourceNode
// Sonidos en bucle: se generan en continuo y se encadenan trozos.
const streams = new Map();   // id -> { next: tiempo de audio, nodes: Set }
const STREAM_CHUNK = 4096;
const STREAM_AHEAD = 0.5;    // segundos generados por delante
const slotGen = new Array(NUM_SLOTS).fill(0);   // mm_slot_gen ya copiado al almacen

function lflName(n) {
  return String(n).padStart(2, '0') + '.LFL';
}

// Mensajes: mientras carga, texto en la pagina; despues, un aviso breve
// dibujado por el motor (menu.rs) con la fuente del juego, que no tiene
// tildes ni signos de apertura.
let booted = false;

function setMsg(text) {
  if (!booted) {
    msg.textContent = text;
    return;
  }
  const plain = text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[¿¡]/g, '')
    .replace(/[^\x20-\x7e]/g, '');
  const bytes = new TextEncoder().encode(plain.charAt(0).toUpperCase() + plain.slice(1));
  const ptr = ex.mm_alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
  ex.mm_toast();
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

// --- musica ----------------------------------------------------------------
// Musica opcional encima del juego (por ejemplo, la de otra version). La
// decide GAME.music; prioridad, de mayor a menor:
//   1. musica disparada por un sonido del juego (GAME.music.soundTrack),
//      que entonces no se reproduce;
//   2. pista propia de la sala (GAME.music.roomTrack);
//   3. lo que diga GAME.music.track (personaje, escenas...).
// Si falta un fichero en music/, en ese momento suena lo que traiga el juego.
// Los sonidos de GAME.music.gameMusic son musica del propio juego: callan
// con "Musica: no" y cuando suena la pista de la sala.

const MUSIC_DIR = 'music/';
const MUSIC_VOLUME = 0.5;
const MUSIC_FADE = 0.6;          // segundos de fundido al cambiar de tema
const MUSIC_CACHE = 3;           // pistas decodificadas en memoria
const GAME_MUSIC = GAME.music || {};
const GAME_MUSIC_SOUNDS = new Set(GAME_MUSIC.gameMusic || []);
const roomTrack = (room) => (GAME_MUSIC.roomTrack ? GAME_MUSIC.roomTrack(room) : null) || null;
const soundTrack = (id, room) => (GAME_MUSIC.soundTrack ? GAME_MUSIC.soundTrack(id, room) : null) || null;

const music = {
  want: null,        // pista que toca segun el estado del juego
  playing: null,     // pista que suena (o que termino, si no hace bucle)
  node: null,        // AudioBufferSourceNode sonando
  gain: null,
  cache: new Map(),  // nombre -> AudioBuffer
  missing: new Set(),
  loops: {},         // nombre -> [inicio, fin] en segundos (music/loops.json)
  overlays: [],      // [{ id, track }] musica disparada por sonidos del juego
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
  if (available(roomTrack(room))) return roomTrack(room);
  if (!GAME_MUSIC.track) return null;
  return GAME_MUSIC.track({
    room,
    var: (n) => ex.mm_var(n),
    actorRoom: (a) => ex.mm_actor_room(a),
    available,
  }) || null;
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

// Eventos de sonido del motor. Devuelve true si la musica sustituye al
// sonido del juego y este no debe reproducirse.
function musicSoundEvent(type, id) {
  if (type === 3) {
    music.overlays = music.overlays.filter((o) => !music.loops[o.track]);
    return false;
  }
  if (type === 2) {
    music.overlays = music.overlays.filter((o) => o.id !== id || !music.loops[o.track]);
    return false;
  }
  if (music.off) return GAME_MUSIC_SOUNDS.has(id);
  if (GAME_MUSIC_SOUNDS.has(id) && available(roomTrack(ex.mm_current_room()))) return true;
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

function setMeta(n, bytes) {
  const ptr = ex.mm_alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
  ex.mm_slot_meta_set(n);
}

// Datos del hueco que guarda el motor (sala y miniatura) mas la fecha, que
// pone la pagina; el motor los ensena en la pantalla de partidas.
function storeMeta(n) {
  const len = ex.mm_slot_meta_len(n);
  if (len === 0) return;
  const d = new Date();
  const two = (v) => String(v).padStart(2, '0');
  const when = new TextEncoder().encode(`${two(d.getDate())}/${two(d.getMonth() + 1)} ${two(d.getHours())}:${two(d.getMinutes())}`);
  const base = new Uint8Array(ex.memory.buffer, ex.mm_slot_meta_ptr(n), len).slice(0, 1 + 80 * 32);
  const meta = new Uint8Array(base.length + when.length);
  meta.set(base);
  meta.set(when, base.length);
  setMeta(n, meta);
  try {
    localStorage.setItem(META_KEY(n), b64encode(meta));
  } catch {
    // sin sitio: la partida importa mas que su miniatura
  }
}

function restoreSlots() {
  for (let n = 0; n < NUM_SLOTS; n++) {
    const text = localStorage.getItem(SLOT_KEY(n));
    if (!text) continue;
    try {
      const blob = b64decode(text);
      const ptr = ex.mm_alloc(blob.length);
      new Uint8Array(ex.memory.buffer, ptr, blob.length).set(blob);
      if (ex.mm_slot_set(n) === 0) slotGen[n] = ex.mm_slot_gen(n);
      const meta = localStorage.getItem(META_KEY(n));
      if (meta) setMeta(n, b64decode(meta));
    } catch (err) {
      console.warn('hueco ' + n + ' no restaurado', err);
    }
  }
}

// El juego tambien guarda por su cuenta (guiones): se sincroniza el almacen
// local con los huecos del motor cada vez que se escriben (no basta con
// mirar el tamano: dos partidas distintas suelen medir lo mismo).
function syncSlots() {
  for (let n = 0; n < NUM_SLOTS; n++) {
    const gen = ex.mm_slot_gen(n);
    if (gen === slotGen[n]) continue;
    const len = ex.mm_slot_len(n);
    if (len === 0) continue;
    const blob = new Uint8Array(ex.memory.buffer, ex.mm_slot_ptr(n), len).slice();
    try {
      localStorage.setItem(SLOT_KEY(n), b64encode(blob));
      slotGen[n] = gen;
      storeMeta(n);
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
const NO_AUTOSAVE_ROOMS = new Set(GAME.noAutosaveRooms || []);   // titulo, menu...

function autosave() {
  if (ex === null || NO_AUTOSAVE_ROOMS.has(ex.mm_current_room())) return;
  if (ex.mm_save_state(AUTOSAVE_SLOT) === 0) syncSlots();
}

function forgetAutosave() {
  localStorage.removeItem(SLOT_KEY(AUTOSAVE_SLOT));
  localStorage.removeItem(META_KEY(AUTOSAVE_SLOT));
  slotGen[AUTOSAVE_SLOT] = ex.mm_slot_gen(AUTOSAVE_SLOT);   // que syncSlots no lo reescriba
}

// --- arranque ------------------------------------------------------------

async function boot() {
  const res = await fetch(GAME.wasm);
  if (!res.ok) throw new Error('no se pudo leer ' + GAME.wasm);
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  ex = instance.exports;

  // Se piden todos a la vez (en movil, uno tras otro tardaba mucho) y se
  // entregan al motor en orden.
  let done = 0;
  const files = await Promise.all(Array.from({ length: GAME.lastLfl + 1 }, async (_, n) => {
    const r = await fetch('data/' + lflName(n));
    if (!r.ok) throw new Error('no se pudo leer data/' + lflName(n));
    const bytes = new Uint8Array(await r.arrayBuffer());
    setMsg('cargando ' + ++done + '/' + (GAME.lastLfl + 1) + '…');
    return bytes;
  }));
  files.forEach((bytes, n) => {
    const ptr = ex.mm_alloc(bytes.length);
    new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
    if (ex.mm_load_lfl(n) !== 0) throw new Error('mm_load_lfl(' + n + ')');
  });

  if (ex.mm_init() !== 0) throw new Error('mm_init: indice o cadena de recursos invalida');

  restoreSlots();
  ex.mm_set_text_speed(Number(localStorage.getItem(TEXT_SPEED_KEY) ?? 1));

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
      for (let k = 0; k < (fastForward || ffLatched ? FF_SPEED : 1); k++) ex.mm_tick();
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
    // aqui solo se hace vibrar el movil.
    if (ex.mm_dead_end() >= 0 && navigator.vibrate) navigator.vibrate(200);
    pollUiActions();

    // Pantalla alta (layout.rs): el motor reparte el alto que sobre.
    ex.mm_set_screen_height(view.wantedHeight());
    const ptr = ex.mm_render();
    const h = ex.mm_screen_height();
    // La memoria puede crecer entre frames: hay que rehacer la vista.
    view.draw(new Uint8Array(ex.memory.buffer, ptr, SCREEN_W * h * 4), h);

    if (now >= syncAt) {
      syncSlots();
      syncAt = now + 2000;
    }
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
  loadMusicLoops();

  booted = true;
  msg.hidden = true;
  installUi();
  installInput();
  if (debugRoom !== null) setMsg('sala ' + debugRoom);
  else if (resumed) setMsg('continúas donde lo dejaste');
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
  // Con la interfaz del motor abierta, en tactil se pulsa y se suelta en
  // el momento (para arrastrar el deslizador de "Volver atras").
  let uiGesture = false;

  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  canvas.addEventListener('pointermove', (e) => {
    const [x, y] = toLogical(e);
    ex.mm_mouse_move(x, y);
  });

  // El menu del motor se maneja con clics normales; tras cada uno se
  // atienden sus peticiones (importar necesita hacerse dentro del gesto).
  const click = (x, y, button) => {
    ex.mm_mouse_down(x, y, button);
    ex.mm_mouse_up(x, y, button);
    pollUiActions();
  };

  canvas.addEventListener('pointerdown', (e) => {
    // Solo el primer dedo: un segundo dejaba suelto el temporizador de la
    // pulsacion larga del primero (clic derecho fantasma).
    if (!e.isPrimary) return;
    ensureAudio();
    const [x, y] = toLogical(e);
    canvas.setPointerCapture(e.pointerId);
    ex.mm_mouse_move(x, y);
    if (e.pointerType === 'mouse') {
      const button = e.button === 2 ? 2 : 1;
      ex.mm_mouse_down(x, y, button);
      pollUiActions();
      return;
    }
    uiGesture = ex.mm_ui_open() !== 0;
    if (uiGesture) {
      ex.mm_mouse_down(x, y, 1);
      pollUiActions();
      return;
    }
    // En tactil el clic se hace al soltar; una pulsacion larga hace de
    // boton derecho.
    longPress = false;
    pressTimer = setTimeout(() => {
      longPress = true;
      if (ex.mm_ui_open() === 0) click(x, y, 2);
    }, 500);
  });

  function release(e) {
    if (!e.isPrimary) return;
    if (pressTimer !== null) {
      clearTimeout(pressTimer);
      pressTimer = null;
    }
    const [x, y] = toLogical(e);
    if (e.pointerType === 'mouse') {
      ex.mm_mouse_up(x, y, e.button === 2 ? 2 : 1);
    } else if (uiGesture) {
      uiGesture = false;
      ex.mm_mouse_up(x, y, 1);
    } else if (!longPress) {
      ex.mm_mouse_move(x, y);
      click(x, y, 1);
      buzz();
    }
  }

  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', () => {
    if (uiGesture) {
      uiGesture = false;
      ex.mm_mouse_up(0, 0, 1);
    }
    if (pressTimer !== null) {
      clearTimeout(pressTimer);
      pressTimer = null;
    }
    longPress = true;
  });

  // Rueda del raton: pasa el inventario (las teclas U / J del juego); con
  // el menu abierto, mueve la seleccion.
  let wheel = 0;
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    wheel += e.deltaY;
    if (Math.abs(wheel) < 40) return;
    const down = wheel > 0;
    wheel = 0;
    ex.mm_key(ex.mm_ui_open() !== 0 ? (down ? 2 : 1) : (down ? 106 : 117));
    pollUiActions();
  }, { passive: false });

  // En el ordenador, el juego se pausa al cambiar de ventana y sigue al
  // volver (como la barra espaciadora).
  let autoPaused = false;
  if (!touchScreen) {
    window.addEventListener('blur', () => {
      if (ex.mm_paused() === 0 && ex.mm_ui_open() === 0) {
        ex.mm_key(32);
        autoPaused = true;
      }
    });
    window.addEventListener('focus', () => {
      if (autoPaused && ex.mm_paused() !== 0) ex.mm_key(32);
      autoPaused = false;
    });
  }

  // Teclado: ESC salta escenas (o abre el menu); el resto se pasa como
  // ASCII.
  window.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (!keyboardSeen) {
      keyboardSeen = true;
      ex.mm_ui_set(UI_OPT.keyboard, 1);
    }
    if (ex.mm_ui_open() !== 0) {
      const code = { ArrowUp: 1, ArrowDown: 2, ArrowLeft: 3, ArrowRight: 4, Backspace: 8,
        Enter: 13, Escape: 27, ' ': 32, Tab: 9, F1: 315 }[e.key]
        ?? (e.key.length === 1 ? e.key.toLowerCase().charCodeAt(0) : 0);
      if (code === 0) return;
      e.preventDefault();
      ex.mm_key(code);
      pollUiActions();
      return;
    }
    // Retroceso abre el deslizador de "Volver atras" (menu.rs).
    if (e.key === 'Backspace') {
      e.preventDefault();
      ensureAudio();
      ex.mm_key(8);
      pollUiActions();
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
    // Guardado y carga rapidos (hueco QUICK_SLOT).
    if (e.key === 'F6' || e.key === 'F9') {
      e.preventDefault();
      if (e.key === 'F6') {
        if (ex.mm_save_state(QUICK_SLOT) === 0) {
          syncSlots();
          setMsg('guardado rápido');
        }
      } else if (ex.mm_slot_len(QUICK_SLOT) > 0 && ex.mm_load_state(QUICK_SLOT) === 0) {
        stopAllSounds();
        setMsg('cargado el guardado rápido');
      } else {
        setMsg('no hay guardado rápido (F6 para guardar)');
      }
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
    pollUiActions();
  });
}

// --- avance rapido -------------------------------------------------------
// Mientras se mantiene Ctrl o el boton, el juego corre a FF_SPEED (para
// paseos largos y escenas ya vistas). El sonido sigue a velocidad normal.
const FF_SPEED = 4;
let fastForward = false;

let ffLatched = false;   // "Velocidad: x4" en el menu

function setFastForward(on) {
  fastForward = on;
}

window.addEventListener('keydown', (e) => { if (e.key === 'Control') setFastForward(true); });
window.addEventListener('keyup', (e) => { if (e.key === 'Control') setFastForward(false); });
window.addEventListener('blur', () => setFastForward(false));

// --- exportar e importar partidas ----------------------------------------
// Un archivo JSON con todos los huecos (incluido el autoguardado), en el
// mismo base64 que se usa en localStorage.

const EXPORT_FORMAT = GAME.exportFormat || GAME.id + '-partidas';
const games = (n) => n === 1 ? '1 partida' : n + ' partidas';

function exportSaves() {
  syncSlots();
  const slots = {};
  const meta = {};
  for (let n = 0; n < NUM_SLOTS; n++) {
    const text = localStorage.getItem(SLOT_KEY(n));
    if (text) slots[n] = text;
    const m = localStorage.getItem(META_KEY(n));
    if (text && m) meta[n] = m;
  }
  if (!Object.keys(slots).length) {
    setMsg('no hay partidas guardadas que exportar');
    return;
  }
  const blob = new Blob([JSON.stringify({ format: EXPORT_FORMAT, version: 1, slots, meta })], { type: 'application/json' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = (GAME.exportName || GAME.id + '-partidas') + '-' + new Date().toISOString().slice(0, 10) + '.json';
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
    slotGen[n] = ex.mm_slot_gen(n);
    const m = data.meta && typeof data.meta[key] === 'string' ? data.meta[key] : null;
    try {
      if (m) {
        setMeta(n, b64decode(m));
        localStorage.setItem(META_KEY(n), m);
      } else {
        setMeta(n, new Uint8Array(0));
        localStorage.removeItem(META_KEY(n));
      }
    } catch {
      // miniatura rota: la partida vale igual
    }
    count++;
  }
  setMsg(games(count) + ' importada' + (count === 1 ? '' : 's') + ' (Cargar para jugar)');
}

function releaseHints() {
  if (ex !== null) ex.mm_key_hints(0);
}
window.addEventListener('keyup', (e) => { if (e.key === 'Shift') releaseHints(); });
window.addEventListener('blur', releaseHints);

// --- opciones e interfaz del motor (menu.rs) ------------------------------
// El menu lo dibuja y lo maneja el motor; la pagina le cuenta el estado de
// lo que depende del navegador y atiende sus peticiones.

const CRT_KEY = STORE('crt');
const PIXEL_KEY = STORE('pixel');
const VIBRATION_KEY = STORE('vibracion-no');
const UI_OPT = { sound: 0, music: 1, crt: 2, crtAvailable: 3, fastForward: 4, keyboard: 5,
  fullscreen: 6, fullscreenAvailable: 7, vibration: 8, touch: 9, pixel: 10 };
const UI_ACTION = { sound: 1, music: 2, crt: 3, fastForward: 4, exportSaves: 5, importSaves: 6, newGame: 7,
  fullscreen: 8, vibration: 9, pixel: 10, textSpeed: 11 };
let crtOn = localStorage.getItem(CRT_KEY) === '1';
let pixelOn = localStorage.getItem(PIXEL_KEY) === '1';
let vibrationOn = localStorage.getItem(VIBRATION_KEY) !== '1';
const touchScreen = navigator.maxTouchPoints > 0 || window.matchMedia('(pointer: coarse)').matches;
const canVibrate = touchScreen && typeof navigator.vibrate === 'function';
let keyboardSeen = false;

function pushUiOptions() {
  ex.mm_ui_set(UI_OPT.sound, muted ? 0 : 1);
  ex.mm_ui_set(UI_OPT.music, music.off ? 0 : 1);
  ex.mm_ui_set(UI_OPT.crt, crtOn ? 1 : 0);
  ex.mm_ui_set(UI_OPT.crtAvailable, view.hasCrt ? 1 : 0);
  ex.mm_ui_set(UI_OPT.fastForward, ffLatched ? 1 : 0);
  ex.mm_ui_set(UI_OPT.keyboard, keyboardSeen ? 1 : 0);
  ex.mm_ui_set(UI_OPT.fullscreen, document.fullscreenElement ? 1 : 0);
  ex.mm_ui_set(UI_OPT.fullscreenAvailable, document.fullscreenEnabled ? 1 : 0);
  ex.mm_ui_set(UI_OPT.vibration, vibrationOn ? 1 : 0);
  ex.mm_ui_set(UI_OPT.touch, canVibrate ? 1 : 0);
  ex.mm_ui_set(UI_OPT.pixel, pixelOn ? 1 : 0);
}

// Pantalla completa (si el navegador la permite; en iPhone no).
function toggleFullscreen() {
  if (document.fullscreenElement) {
    document.exitFullscreen().catch(() => {});
  } else {
    document.documentElement.requestFullscreen({ navigationUI: 'hide' })
      .catch(() => setMsg('el navegador no deja poner pantalla completa'));
  }
}

// Vibracion breve al tocar (solo pantallas tactiles).
function buzz() {
  if (canVibrate && vibrationOn) navigator.vibrate(8);
}

// Que la pantalla no se apague mientras se juega (escenas largas).
let wakeLock = null;
async function keepAwake() {
  if (!('wakeLock' in navigator) || document.visibilityState !== 'visible' || wakeLock !== null) return;
  try {
    wakeLock = await navigator.wakeLock.request('screen');
    wakeLock.addEventListener('release', () => { wakeLock = null; });
  } catch {
    wakeLock = null;
  }
}

function pollUiActions() {
  for (let a = ex.mm_ui_action(); a !== 0; a = ex.mm_ui_action()) {
    switch (a) {
      case UI_ACTION.sound:
        muted = !muted;
        localStorage.setItem(MUTED_KEY, muted ? '1' : '0');
        if (muted) {
          stopAllSounds();
          stopMusic();
        } else {
          ensureAudio();
        }
        break;
      case UI_ACTION.music:
        music.off = !music.off;
        localStorage.setItem(MUSIC_OFF_KEY, music.off ? '1' : '0');
        if (music.off) {
          stopMusic();
          music.overlays = [];
          for (const id of GAME_MUSIC_SOUNDS) stopSound(id);
        }
        break;
      case UI_ACTION.crt:
        crtOn = !crtOn;
        localStorage.setItem(CRT_KEY, crtOn ? '1' : '0');
        view.setOptions({ crt: crtOn });
        break;
      case UI_ACTION.fastForward:
        ffLatched = !ffLatched;
        break;
      case UI_ACTION.fullscreen:
        toggleFullscreen();
        break;
      case UI_ACTION.vibration:
        vibrationOn = !vibrationOn;
        localStorage.setItem(VIBRATION_KEY, vibrationOn ? '0' : '1');
        buzz();
        break;
      case UI_ACTION.textSpeed:
        localStorage.setItem(TEXT_SPEED_KEY, String(ex.mm_text_speed()));
        break;
      case UI_ACTION.pixel:
        pixelOn = !pixelOn;
        localStorage.setItem(PIXEL_KEY, pixelOn ? '1' : '0');
        view.setOptions({ pixel: pixelOn });
        break;
      case UI_ACTION.exportSaves:
        exportSaves();
        break;
      case UI_ACTION.importSaves:
        document.getElementById('import-file').click();
        break;
      case UI_ACTION.newGame:
        ensureAudio();
        stopAllSounds();
        ex.mm_start_game();
        forgetAutosave();
        setMsg('partida nueva');
        break;
    }
    pushUiOptions();
  }
}

function installUi() {
  view.setOptions({ crt: crtOn, pixel: pixelOn });
  document.addEventListener('fullscreenchange', pushUiOptions);
  keepAwake();
  document.addEventListener('visibilitychange', keepAwake);
  // Con raton fino (ordenador) se supone teclado: se ensena el "?".
  keyboardSeen = window.matchMedia('(pointer: fine)').matches;
  pushUiOptions();
  const fileInput = document.getElementById('import-file');
  fileInput.addEventListener('change', () => {
    if (fileInput.files.length) importSaves(fileInput.files[0]);
    fileInput.value = '';
  });
}

// Instalable como app y jugable sin conexion (sw.js). Solo en https o en
// localhost, donde el navegador lo permite.
if ('serviceWorker' in navigator && (location.protocol === 'https:' || location.hostname === 'localhost')) {
  navigator.serviceWorker.register('sw.js').catch((err) => console.warn('sin modo sin conexion', err));
}

boot().catch((err) => {
  setMsg('error: ' + err.message);
  console.error(err);
});
