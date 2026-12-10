---
name: scumm-port
description: Porta un juego SCUMM v2 de DOS (Zak McKracken, otra versión o idioma de Maniac Mansion...) al navegador sobre el motor scumm-rs, de principio a fin y sin ayuda humana. Crea el repositorio del port, adapta el motor si hace falta, lo verifica en Node y en el navegador, y lo publica en GitHub Pages. Úsala cuando pidan portar, adaptar o publicar un juego de LucasArts sobre scumm-rs, o cuando llegue el prompt de prompts/portar-juego.md.
---

# Portar un juego SCUMM v2 a scumm-rs

Esta skill trae lo aprendido al portar Maniac Mansion V2 (DOS, español):
https://github.com/iv4n89/maniac. Ese repositorio es el ejemplo completo de
port; la plantilla de `plantilla/` sale de él.

Lee antes de empezar:

* `referencias/lecciones.md`: formato de los datos, convenciones del motor,
  trampas ya pisadas y cómo probar sin navegador. **Obligatoria.**
* `referencias/diferencias-scummvm.md`: en qué trata ScummVM distinto a
  Maniac Mansion y a Zak, y dónde va cada cosa en scumm-rs.

## Entradas

Las da el prompt (`prompts/portar-juego.md`). Si falta alguna, usa el valor
por defecto que indica el propio prompt y anótalo en el informe final; no te
pares a preguntar.

## Reglas que no se saltan

1. **Los datos originales del juego no se tocan.** Trabaja sobre copias; el
   directorio de origen es de solo lectura.
2. **Los datos del juego nunca van a scumm-rs.** Al repositorio del port solo
   van si el prompt lo autoriza explícitamente (son de sus propietarios).
3. **Maniac Mansion no puede romperse.** Todo cambio del motor que cambie un
   comportamiento va detrás de un campo de `GameProfile` cuyo valor por
   defecto es el comportamiento actual. Nunca compares con números de juego
   dentro del motor (`if juego == Zak`): el perfil dice qué hacer.
4. **Sin rutas locales en el código** (`/home/...`): variables de entorno o
   argumentos.
5. **Commits pequeños en Conventional Commits** (`feat(engine): ...`,
   `fix(web): ...`), en el idioma y con la identidad y la regla de coautoría
   que diga el prompt.
6. **No inventes datos del juego.** Un nombre de sala, una regla de callejón
   sin salida o una pista de música entra solo si lo has comprobado (traza,
   captura, texto del propio juego). Mejor vacío que equivocado.
7. Licencia GPL-2.0-or-later en todo lo que crees (el motor deriva de
   ScummVM).

## Fases

Lleva una lista de tareas con estas fases y no pases a la siguiente sin
cumplir su criterio de salida. Si una fase falla tres veces por la misma
causa, cambia de enfoque (otra herramienta, leer ScummVM, simplificar) en
vez de insistir.

### 1. Preparar

* Clona scumm-rs (o usa la copia indicada) y comprueba:
  `cargo test --workspace`, `rustup target add wasm32-unknown-unknown`,
  `node --version` (≥ 18), `python3`.
* Consigue la referencia de ScummVM solo con lo necesario:
  `git clone --depth 1 --filter=blob:none --sparse https://github.com/scummvm/scummvm`
  y `git sparse-checkout set engines/scumm`. Va fuera de los repositorios
  (directorio de trabajo temporal).
* Copia los datos del juego a un directorio de trabajo.

**Salida:** tests en verde y datos copiados.

### 2. Identificar los datos

* Lista los ficheros: SCUMM v2 de DOS son `00.LFL` … `NN.LFL` (más el
  ejecutable).
* Decodifica con `python3 tools/lfl_decode.py <datos> <trabajo>/lfl` (XOR
  0xFF; deja los ficheros en `<trabajo>/lfl/decoded`, que es lo que piden
  `SCUMM_LFL_DIR` y `tools/dump_script.py`) y mira la cabecera de `00.LFL`
  decodificado: u16 LE en el
  desplazamiento 0 = `0x0100` (v2 «enhanced», el que soporta el motor) y u16
  en el 2 = número de objetos globales (Maniac: 800; Zak según ScummVM: 775).
* Identifica juego, versión e idioma: textos de las salas (los guiones
  llevan las cadenas en claro tras decodificar), el ejecutable y la
  documentación que acompañe a los datos.

**Si no es SCUMM v2 de DOS** (magic `0x0A31` = v1, `0x0132` = C64,
`0x4643` = NES, ficheros `.LEC`/`.LA0`/`000.LFL` con bloques de 4 letras =
v3 o posterior): no lo fuerces. Termina con un informe que diga qué versión
es y qué le faltaría al motor (opcodes, formato de recursos, gráficos), con
las referencias de ScummVM. Ese informe es un resultado válido.

**Salida:** versión, idioma, número de ficheros y de objetos anotados.

### 3. Crear el port

* Crea el repositorio del port a partir de `plantilla/` (ver
  `plantilla/LEEME.md`): `web/Cargo.toml`, `web/src/lib.rs`, `web/game.js`,
  `web/build.sh`, el workflow de Pages, `.gitignore`, `LICENSE` (copia la de
  scumm-rs) y `README.md`.
* Mientras trabajes, el port depende del motor por ruta
  (`scumm-v2 = { path = "<clon>/crates/scumm-v2" }`); al publicar pasa a
  `git`.
* Perfil mínimo: `language`, `title`; el resto con `..GameProfile::DEFAULT`.
* `game.js`: `id` corto y único (prefijo de `localStorage`; no se cambia
  después de publicar), `wasm`, `lastLfl`, `title`.

**Salida:** `./build.sh` genera `dist/` sin errores.

### 4. Arrancar

Con `tools/play.mjs` (ver lecciones, «Probar sin navegador»):

```sh
WASM=web/target/wasm32-unknown-unknown/release/<port>.wasm \
  node <scumm-rs>/tools/play.mjs <datos> f:300 png:/tmp/t1.png s f:600 png:/tmp/t2.png s
```

* `mm_init` correcto, el guion de arranque corre (hay guiones vivos) y las
  capturas muestran el título o la intro. **Mira las capturas** (lee los PNG):
  colores, texto y actores tienen que verse como en el juego original.
* Si el motor falla (trap de WASM, opcode desconocido, guion colgado): traza
  con `tron`/`troff`, localiza el opcode o la función en ScummVM
  (`script_v2.cpp`, `script_v5.cpp`...) y corrígelo en scumm-rs con un test
  si se puede. Ver `diferencias-scummvm.md` antes de tocar nada: puede ser
  una rama `GID_ZAK` conocida.

**Salida:** el juego llega solo (o con ESC para saltar la intro) a la
primera pantalla jugable.

### 5. Recorrer el juego

1. **Barrido de salas:**
   `WASM=... node <scumm-rs>/tools/rooms.mjs <datos> <salida> 120`. Ninguna
   caída; revisa las capturas de las salas en negro (pueden ser salas a
   oscuras de verdad).
2. **Partida guiada:** busca un recorrido del juego (guía o walkthrough
   públicos) y juega en `play.mjs` las primeras escenas: elegir personaje si
   lo hay, andar, coger, usar, hablar, cambiar de sala, cambiar de personaje.
   Comprueba cada paso con capturas y `s`. Avanza todo lo que puedas; donde
   te atasques por el motor, corrige; donde te atasques por el puzle,
   fuerza el estado (ver lecciones) y sigue.
3. **Escenas:** ESC las salta (var 40 distinta de 0 durante la escena).
4. **Guardar y cargar:** `sv:1 f:60 ld:1 h` deja el mismo fotograma que
   antes de guardar; también el menú de guardar del propio juego (F5 = 319).
5. **Sonido:** `mm_sound_events` produce eventos al entrar en salas con
   sonido; reprodúcelos con `mm_render_sound` y que no salgan vacíos.

**Salida:** tabla de lo probado (qué, cómo, resultado) para el informe.

### 6. Completar el perfil y la web

* `party`: actores jugables. Salen de los valores que toma VAR_EGO (var 0)
  al cambiar de personaje; compruébalo con `kids` en `play.mjs`.
  `party_label` según el juego («Personajes»).
* `room_name`: solo salas cuyo nombre sale del propio juego o es inequívoco
  en las capturas.
* `dead_ends`: solo reglas verificadas (método en lecciones). Pueden quedar
  vacías.
* `on_start_script` / `on_stop_script`: arreglos de fallos del juego
  original que trae ScummVM para ese juego (ver
  `referencias/diferencias-scummvm.md`). Devuelven false para ignorar la
  orden. Solo los que ScummVM tenga para la versión que portas.
* `game.js`: `noAutosaveRooms` con las salas de título, intro y menú de
  guardar (encuéntralas con `s` mientras se muestran).
* App instalable (opcional): `web/manifest.webmanifest` (nombre del juego,
  `display: fullscreen`) e `web/icons/icon-192.png` / `icon-512.png`, un
  recorte del propio juego (el port de Maniac usa la cara de un chaval de
  la pantalla de elección). `build.sh` los copia si existen.
* Música opcional: solo si el prompt da ficheros; sigue el esquema de
  `web/music/LEEME.md` y `game.js` del port de Maniac.

### 7. Probar en el navegador

Sirve `dist/` en localhost y, si hay herramientas de navegador, comprueba:
carga sin errores en consola, título, menú propio (icono de la esquina o
ESC), clic en verbos y objetos, «Volver atrás», pantalla alta con una
ventana cuadrada y guardar/cargar. Si no hay navegador, dilo en el informe.

### 8. Publicar

* Cambios del motor: rama y commits en scumm-rs; `cargo test --workspace` y
  `cargo build --release --target wasm32-unknown-unknown` en verde.
* **Regresión de Maniac Mansion** si tocaste el motor: clona
  https://github.com/iv4n89/maniac, apunta `web/Cargo.toml` por ruta a tu
  rama, `./build.sh`, y pasa `tools/rooms.mjs` y una partida corta de
  `play.mjs` con `web/data` (los datos van en ese repositorio). Mismo
  resultado que con `main` de scumm-rs. No hagas commits en ese repositorio:
  si la versión nueva del motor le pide cambios (un campo nuevo del perfil),
  anótalo en el informe. Haz push a
  `main` solo si el prompt lo autoriza; si no, deja la rama subida y
  menciónala.
* Port: dependencia `git` hacia scumm-rs, `Cargo.lock` en el repositorio,
  README con estado y controles, workflow de Pages.
* Crea el repositorio y activa Pages solo si el prompt lo autoriza
  (`gh repo create ... --public --source . --push`, y
  `gh api -X POST repos/<dueño>/<repo>/pages -f build_type=workflow`).
* Espera al workflow (`gh run watch`) y comprueba la URL publicada (`curl` a
  `index.html`, `game.js`, el `.wasm` y `data/00.LFL`).

### 9. Informe final

Breve y verificable:

* qué juego, versión e idioma;
* URL del repositorio y de la web;
* cambios hechos al motor, cada uno con su campo de perfil;
* tabla de lo probado y su resultado;
* lo que no funciona o no se pudo comprobar, con la pista para seguir.

No digas que algo funciona si no lo has visto funcionar.
