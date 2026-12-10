# scumm-rs

Motor SCUMM v2 en Rust, compilado a WebAssembly para jugar en el navegador
sin dependencias ni bundler. Nació como el port de
[Maniac Mansion V2 (DOS/EGA)](https://github.com/iv4n89/maniac) y se separó
para reutilizarlo en otros juegos SCUMM v2 (Zak McKracken).

No incluye datos de ningún juego: cada port pone los suyos.

## Qué trae

* **Motor completo de SCUMM v2**: ficheros `.LFL`, salas, guiones y opcodes,
  objetos, actores con cajas de paso, disfraces, texto, sonido de altavoz y
  PCjr, y partidas guardadas.
* **Mejoras sobre el original**, todas genéricas:
  * menú propio dentro del juego, con ayuda de teclado (`?` / F1);
  * «Volver atrás» con un deslizador de hasta 20 s y vista previa;
  * avance rápido;
  * pantalla alta: aprovecha pantallas cuadradas con más filas de
    inventario y una barra rápida;
  * Tab / Enter para recorrer lo que se puede tocar y Mayús para ver las
    teclas de los verbos;
  * panel de personajes con lo que lleva cada uno;
  * avisos de callejón sin salida;
  * autoguardado y exportar/importar partidas;
  * filtro CRT opcional (WebGL).
* **Plantilla web** (`crates/scumm-v2/web/`): `index.html`, `main.js`
  (audio, entrada táctil y de ratón, guardado en `localStorage`, música
  opcional) y `crt.js`.

## Estructura

```
crates/
  scumm-charset    fuente de texto
  scumm-costume    disfraces
  scumm-objimage   imágenes de objetos de sala
  scumm-sound      altavoz interno / PCjr
  scumm-actor      cajas de paso y movimiento de actores
  scumm-v2         el motor, las exportaciones WASM y la plantilla web (web/)
tools/             herramientas para portar y probar (ver abajo)
prompts/           prompt para encargar un port a un agente
.claude/skills/    skill scumm-port: el proceso de port paso a paso
```

## Qué hace falta del juego

**Qué ficheros.** Solo los `.LFL` de la versión de **DOS** de un juego
SCUMM v2: `00.LFL` (el índice) y `01.LFL` … `NN.LFL` (uno por sala). En
Maniac Mansion V2 son `00.LFL` … `53.LFL`.

* Tienen que estar **todos** los números de la serie: la web los pide uno a
  uno hasta `lastLfl` (`game.js`) y se para en el primero que falte.
* Van **tal cual vienen en el disco**, cifrados. El motor los descifra;
  `tools/lfl_decode.py` solo hace falta para inspeccionarlos o para los
  tests.
* Los nombres, con dos cifras y `.LFL` en **mayúsculas**: GitHub Pages
  distingue mayúsculas y minúsculas. Si tu copia trae `00.lfl`, renómbralos.
* El ejecutable (`MANIAC.EXE`…), los `.BAT` y demás no se usan. La fuente de
  texto no está en los datos: el motor la lleva (tablas de ScummVM).

**Cómo saber si sirven.** Descifra el índice
(`python3 tools/lfl_decode.py <datos> /tmp/lfl`) y mira los dos primeros
bytes de `/tmp/lfl/decoded/00.LFL`: tienen que ser `00 01` (el magic
`0x0100`, índice v2 «enhanced»). Sin descifrar se
ven como `FF FE`: `od -An -tx1 -N2 00.LFL` basta para comprobarlo. Otros valores son otras versiones que el
motor no soporta: `31 0A` = v1, `32 01` = C64 y `43 46` = NES. Si no hay
`00.LFL`, sino ficheros `.LEC` o `000.LFL`, es SCUMM v3 o posterior.

**Dónde ponerlos.** Nunca en este repositorio. Hay tres sitios, según el
uso:

| Para qué | Dónde | Notas |
|---|---|---|
| Copia original | `gamedata/` en la raíz del port (en `.gitignore`), o cualquier carpeta fuera de los repositorios | No se modifica: se trabaja sobre copias. Es la ruta que pide `prompts/portar-juego.md` |
| Servirlos en la web | `web/data/` del port | `build.sh` los copia a `dist/data/`. Súbelos al repositorio del port solo si decides publicarlos: son de sus propietarios. Si no, pon `web/data/` en `.gitignore` y explica en el README del port cómo copiarlos |
| Tests con datos reales | Los descifrados, donde apunte `SCUMM_LFL_DIR` (por ejemplo `decomp/lfl/decoded`, en `.gitignore`) | Ver [Tests](#tests) |

**Opcional: música.** Ficheros `.mp3` en `web/music/` del port, con
`loops.json` para los bucles, y el reparto en `game.js` (campo `music`,
explicado en
[`game.example.js`](crates/scumm-v2/web/game.example.js)). El port de Maniac
Mansion usa así la banda sonora de NES.

## Portar con un agente

`prompts/portar-juego.md` es un prompt para rellenar y mandar a Claude Code,
lanzado desde un clon de este repositorio. Con la skill
`.claude/skills/scumm-port/` el agente identifica los datos, crea el
repositorio del port desde una plantilla, adapta el motor detrás de
`GameProfile` si hace falta, lo prueba en Node y en el navegador y lo
publica en GitHub Pages. La skill recoge lo aprendido con Maniac Mansion y
las diferencias conocidas de ScummVM entre Maniac y Zak.

## Herramientas

* `tools/play.mjs`: juega una secuencia de acciones contra el `.wasm` de un
  port, en Node y sin navegador (clics, teclas, capturas, variables,
  objetos, guardar y cargar, traza de opcodes).
* `tools/rooms.mjs`: carga cada sala, guarda una captura y detecta caídas.
* `tools/lfl_decode.py`: descifra los `.LFL` para inspeccionarlos.
* `tools/dump_script.py`: volcado hexadecimal de un guion global.
* `tools/opcodes_v2_reference.md`: referencia de opcodes v2 transcrita de
  ScummVM.

## Hacer un port

Un port es un crate `cdylib` que depende de `scumm-v2`, registra su perfil
de juego y publica la plantilla web con su `game.js` y sus datos (ver
[Qué hace falta del juego](#qué-hace-falta-del-juego)). La skill trae la
plantilla completa en `.claude/skills/scumm-port/plantilla/`. El de
Maniac Mansion sirve de ejemplo completo:
[iv4n89/maniac](https://github.com/iv4n89/maniac) (`web/`).

**1. `Cargo.toml`**

```toml
[package]
name = "zak-web"
version = "0.1.0"
edition = "2021"
license = "GPL-2.0-or-later"

[lib]
crate-type = ["cdylib"]

[dependencies]
scumm-v2 = { git = "https://github.com/iv4n89/scumm-rs" }

[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

**2. `src/lib.rs`: el perfil de juego**

Recoge lo que no está en los datos del juego. Con
`..GameProfile::DEFAULT` basta con el idioma y el título; los textos van sin
tildes porque la fuente del juego no las tiene.

```rust
use scumm_v2::{DeadEnd, Engine, GameProfile, Language};

static PROFILE: GameProfile = GameProfile {
    language: Language::English,      // fuente y preposiciones de la frase
    title: "ZAK MCKRACKEN",
    party_label: "Personajes",
    party: &[1, 2, 3, 4],             // actores jugables (VAR_EGO)
    room_name: |room| match room {    // para el panel de personajes
        1 => Some("casa de Zak"),
        _ => None,
    },
    dead_ends: &[DeadEnd {
        text: &["Ya no se puede terminar la partida."],
        check: |e: &Engine| e.objs.get_owner(42) == 14,
    }],
    // Arreglos de fallos del juego original (como los WORKAROUND de
    // ScummVM): false ignora el startScript / stopScript.
    on_start_script: |_e, _script| true,
    ..GameProfile::DEFAULT
};

scumm_v2::game!(PROFILE);
```

**3. `game.js`**

Contiene los nombres, el número de ficheros `.LFL`, las salas sin
autoguardado y la música opcional. Está explicado campo a campo en
[`crates/scumm-v2/web/game.example.js`](crates/scumm-v2/web/game.example.js).

**4. Compilar y montar la web**

```sh
cargo build --release --target wasm32-unknown-unknown
# Plantilla del motor, en la copia que ha bajado cargo:
web=$(dirname "$(cargo metadata --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"]=="scumm-v2"))')")/web
mkdir -p dist && cp "$web"/index.html "$web"/main.js "$web"/crt.js dist/
cp game.js target/wasm32-unknown-unknown/release/zak_web.wasm dist/
cp -r data dist/        # web/data/: 00.LFL ... NN.LFL (ver «Qué hace falta del juego»)
```

Si el port tiene su propio `index.html` o `crt.js`, basta con copiarlo
encima del de la plantilla.

## Tests

```sh
cargo test --workspace
```

Los tests contra datos reales del juego van detrás de la feature `datos` y
leen los `.LFL` decodificados de `SCUMM_LFL_DIR`:

```sh
python3 tools/lfl_decode.py ruta/al/juego decomp/lfl
SCUMM_LFL_DIR=decomp/lfl/decoded \
  cargo test --workspace --features scumm-actor/datos,scumm-sound/datos
```

Los de `scumm-costume` y `scumm-objimage` se saltan solos si
`SCUMM_LFL_DIR` no está definida.

## Estado

* **Maniac Mansion V2 (DOS)**: se puede jugar de principio a fin.
* **Zak McKracken (DOS)**: usa la misma versión del motor, pero aún no se ha
  probado.
* **SCUMM v3 y posteriores** (Indy 3, Loom...): no están soportados.

## Licencia

GPL-2.0-or-later. Es un trabajo derivado de [ScummVM](https://www.scummvm.org/),
cuyo motor SCUMM sirvió de referencia. Los juegos y sus datos son de sus
propietarios y no se distribuyen aquí.
