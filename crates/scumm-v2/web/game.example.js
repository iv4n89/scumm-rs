// game.js de ejemplo para un port de scumm-rs. Cada port pone el suyo junto
// a la plantilla (index.html, main.js, crt.js); main.js lo lee como GAME.
'use strict';

const GAME = {
  // Prefijo de las claves de localStorage (partidas, opciones). No lo
  // cambies una vez publicado o se pierden las partidas guardadas.
  id: 'zakv2',
  // Titulo de la pestana.
  title: 'Zak McKracken',
  // Modulo WASM del port (cdylib) y ultimo fichero NN.LFL de data/.
  wasm: 'zak_web.wasm',
  lastLfl: 59,
  // Salas en las que no se autoguarda (titulo, intro, menu de guardar...).
  noAutosaveRooms: [],
  // Opcional: nombre del formato y del fichero al exportar partidas.
  // exportFormat: 'zakv2-partidas',
  // exportName: 'zak-partidas',

  // Opcional: musica en mp3 dentro de music/ (con loops.json para los
  // bucles: { "pista": [inicio, fin] } en segundos).
  music: {
    // Sonidos del juego que son musica: callan con "Musica: no" y cuando
    // suena la pista de la sala.
    gameMusic: [],
    // Pista propia de una sala, o null.
    roomTrack(room) { return null; },
    // Pista que sustituye a un sonido del juego (radio, tocadiscos...), o null.
    soundTrack(id, room) { return null; },
    // Lo demas. g = { room, var(n), actorRoom(a), available(pista) }.
    track(g) { return null; },
  },
};
