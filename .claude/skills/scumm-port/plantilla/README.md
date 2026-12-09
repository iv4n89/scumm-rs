# {{TITULO}} en el navegador

Port de *{{TITULO}}* (SCUMM v2, DOS) a Rust/WebAssembly sobre el motor
[scumm-rs](https://github.com/iv4n89/scumm-rs). Se juega con ratón, teclado
o pantalla táctil.

Jugar: https://{{DUEÑO}}.github.io/{{NOMBRE_REPO}}/

## Estado

<!-- Lo que se ha probado y cómo, y lo que falta. -->

## Controles

* Ratón o dedo: clic en un verbo y luego en un objeto; pulsación larga =
  botón derecho.
* Menú propio: icono `≡` de la esquina o ESC (guardar, volver atrás hasta
  20 s, velocidad x4, sonido, CRT, exportar e importar partidas).
* `?` o F1: atajos de teclado. Tab / Enter recorren lo que se puede tocar;
  Mayús muestra las teclas de los verbos; Retroceso abre «Volver atrás».

## Compilar

```sh
rustup target add wasm32-unknown-unknown
cd web && ./build.sh                 # genera web/dist/
python3 -m http.server -d dist       # y abrir http://localhost:8000
```

La versión del motor queda fijada en `web/Cargo.lock`; para pasar a la
última: `cargo update -p scumm-v2`.

## Datos del juego

Hacen falta los `.LFL` de la versión de DOS (`00.LFL` … `{{ULTIMO_LFL}}.LFL`,
tal cual vienen en el disco y con el nombre en mayúsculas) en `web/data/`.
<!-- Si se publican: "Están incluidos en el repositorio". Si no: "No se
incluyen: cópialos ahí desde tu copia del juego antes de ./build.sh". -->
Los juegos y sus datos son de sus propietarios.

## Licencia

GPL-2.0-or-later, como scumm-rs (derivado de ScummVM).
