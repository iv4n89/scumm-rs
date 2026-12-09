# Lecciones del port de Maniac Mansion V2

Todo esto se comprobó con los datos de Maniac Mansion V2 (DOS, EGA,
español). Lo que es una convención del juego y no del motor está marcado:
en otro juego hay que volver a comprobarlo.

## Datos

* Los `NN.LFL` van cifrados con XOR 0xFF byte a byte. El motor los recibe
  **tal cual** (descifra él); `tools/lfl_decode.py` los descifra para
  inspeccionarlos.
* `00.LFL` es el índice: magic `0x0100`, número de objetos globales, un byte
  por objeto (nibble bajo = dueño, alto = estado) y cuatro tablas (salas,
  disfraces, guiones, sonidos) con `[n][n salas][n desplazamientos u16]`. Un
  desplazamiento `0xFFFF` es un recurso que no existe.
* Cada fichero de sala es una cadena de recursos `[u16 longitud][datos]`; la
  longitud incluye sus 2 bytes y `0xFFFF` es relleno.
* La fuente no está en los datos: está en el ejecutable y ScummVM la lleva
  en tablas (`charset.cpp`). scumm-charset tiene la base y la española;
  otro idioma con glifos propios (alemán, francés, italiano...) necesita
  portar su tabla de `charset.cpp` a scumm-charset y añadirla a
  `Language::font`.
* Las preposiciones de la frase de verbos dependen del idioma
  (`Language::prepositions`, de `drawPreposition`).

## Motor

* Exportaciones C sin wasm-bindgen (`crates/scumm-v2/src/lib.rs`). El port
  es un `cdylib` y las exportaciones `#[no_mangle]` del motor llegan solas
  al `.wasm`. El símbolo `__scumm_game_profile` también se exporta: es
  normal.
* La memoria de WASM puede crecer en cualquier llamada que reserve (sobre
  todo `mm_render`). En JS, vuelve a crear los `Uint8Array` sobre
  `ex.memory.buffer` **después** de cada llamada; no guardes vistas viejas.
* Para pasar bytes al motor: `ptr = mm_alloc(n)`, escribir en
  `memory.buffer` en `ptr` y llamar a la función (`mm_load_lfl`, `mm_toast`,
  `mm_slot_set`...).
* El dibujo va en coordenadas virtuales (320 × alto virtual) y `layout.rs`
  lo lleva al alto real (200 a 400). El ratón se traduce con
  `Layout::to_virtual`.
* La interfaz propia (menú, ayuda, panel, deslizador de retroceso, avisos)
  está en `menu.rs`, en español y **sin tildes**: la fuente del juego no las
  tiene (`main.js` quita los diacríticos de los avisos).
* Partidas: `save::serialize`/`deserialize`. Cargar para los sonidos y
  rearranca la sala; no toca interfaz, layout ni retroceso. El formato lleva
  versión: si cambias el estado guardado, súbela y mantén la lectura de la
  anterior si se puede.
* «Volver atrás» (`rewind.rs`) guarda una instantánea por segundo de los
  últimos 20 s.

## Variables y convenciones de SCUMM v2

| Qué | Valor | ¿Del motor o del juego? |
|---|---|---|
| VAR_EGO (personaje actual) | var 0 | motor |
| VAR_ROOM | var 4 | motor |
| VAR_CURSORSTATE | var 21; vale 200 durante una escena | comprobado en Maniac |
| VAR_CUTSCENEEXIT_KEY | var 40; distinta de 0 si la escena se puede saltar con ESC | motor |
| Dueño 15 (`OF_OWNER_ROOM`) | el objeto está en su sala | motor |
| Dueño 14 | objeto gastado, ni en la sala ni en un inventario | **Maniac**, compruébalo |
| Bit de estado 8 (intrínseco) | los guiones lo usan como «hecho» (cables arreglados...) | depende del guion |
| Guion de arranque | guion global 1 | motor v2 |
| Teclas | F1 = 315 (ayuda), F5 = 319 (menú de guardar del juego), ESC = 27, Enter = 13, Retroceso = 8 | motor |

En Maniac: chavales = actores 1..7, sala de título 45, intro 33, menú de
guardar 50. En otro juego, búscalos con `s` en `play.mjs`.

## Probar sin navegador

`tools/play.mjs` (acciones al principio del fichero) y `tools/rooms.mjs`
(barrido de salas). Trampas ya pisadas:

* **Un clic en un objeto solo forma la frase.** Para ejecutarla hace falta
  otro clic en el mismo sitio (o en la frase).
* **`give` necesita el objeto en la sala actual**: ve antes a su sala
  (`room:N`).
* `room:N` sin pasar por la partida deja salas a oscuras: `play.mjs` y
  `rooms.mjs` ya lanzan el guion de arranque antes.
* **La traza se borra al apagarla**: `troff` la imprime antes de apagar.
  Limítala a pocos ticks (`tron f:5 troff`); son 9 bytes por opcode.
* Si algo no responde, mira `s` antes de suponer un fallo del motor: puede
  ser una escena en curso (CURSOR=200) o un guion esperando.
* Los puzles a veces dependen de variables de bits por personaje. En Maniac,
  la puerta del garaje se abre solo con el bit del ego en la var 184; en
  pruebas se fuerza con `set:184,255`. Forzar estado (`set`, `ost`,
  `give`) vale para llegar a una parte del juego, no para dar por buena una
  regla.
* Hay escenas que atrapan al personaje (en Maniac, un tentáculo durante el
  corte de luz). Si una prueba se tuerce, guarda antes (`sv:N`) y vuelve
  (`ld:N`).
* Para comparar estados, usa `h` (crc del fotograma) o compara las
  capturas solo en la zona de la sala: los avisos cambian otras filas.

## Avisos de callejón sin salida

Método que funcionó:

1. Guarda justo antes de la acción sospechosa.
2. Vuelca dueños y estados de los objetos implicados (`o:OBJ`) haciéndola
   mal y haciéndola bien.
3. La regla es la combinación que solo se da al hacerla mal y que ya no
   tiene arreglo. Documenta el porqué en el código.
4. El aviso espera a que acabe la escena (el motor ya lo hace).

Las dos reglas de Maniac están en `iv4n89/maniac`, `web/src/lib.rs`.

## Web

* La plantilla (`crates/scumm-v2/web/`) lee todo lo del juego de `GAME`
  (`game.js`). El `id` es el prefijo de `localStorage`: si cambia después
  de publicar, se pierden las partidas.
* Táctil: el clic se hace al soltar y una pulsación larga es el botón
  derecho; con la interfaz propia abierta, pulsar y soltar van al momento
  (para arrastrar).
* Pantalla alta: con pantallas más estrechas que 16:10 sobra alto y se usa
  para inventario y botones. Pruébalo con una ventana cuadrada.
* La música opcional (Maniac usa la de NES) se decide en `game.js`:
  `roomTrack`, `soundTrack`, `track` y `gameMusic`. Para relacionar sonidos
  del juego con momentos, registra los eventos de `mm_sound_events` mientras
  juegas.

## Publicar

* El port fija la versión del motor en su `Cargo.lock`. Después de cambiar
  scumm-rs: `cargo update -p scumm-v2` en el port y commit del lock.
* Pages: workflow de `plantilla/pages.yml` y `build_type=workflow` en la
  configuración de Pages del repositorio.
* Comprueba la web publicada con `curl` (código 200 en `index.html`,
  `game.js`, el `.wasm` y `data/00.LFL`), no solo el workflow en verde.
