# Ramas por juego de ScummVM que afectan a SCUMM v2 de DOS

scumm-rs se escribió siguiendo las ramas de **Maniac Mansion** (`GID_MANIAC`,
versión 2). Esta es la lista de sitios donde ScummVM hace otra cosa para
**Zak McKracken** (`GID_ZAK`) u otras versiones, con el estado en scumm-rs.
Las líneas son de `engines/scumm/` de ScummVM a finales de 2026; si no
coinciden, busca el texto.

Regla: cada diferencia que haga falta va a un campo de `GameProfile`
(`crates/scumm-v2/src/profile.rs`) con el valor por defecto igual al
comportamiento actual, y el port lo activa. Nada de comparar ids de juego en
el motor.

## Zak McKracken (v2 DOS)

| Dónde (ScummVM) | Qué hace | scumm-rs |
|---|---|---|
| `resource_v2.cpp`, `readIndexFile` | El índice v2 «enhanced» (magic `0x0100`) lleva sus tamaños (`readEnhancedIndexFile`); los fijos de `readClassicIndexFile` (Zak: 775 objetos, 61 salas...) son del índice clásico v1 | Igual que ScummVM: `lfl.rs` lee los tamaños del índice. Si el magic no es `0x0100`, no es v2 enhanced (ver fase 2 de la skill) |
| `vars.cpp`, `ScummEngine_v2::resetScummVars` | Zak: `VAR_MACHINE_SPEED = 0x7FFF`, o la intro sale en su versión corta | **Falta.** Campo nuevo, por ejemplo `machine_speed: Option<i32>`, aplicado donde se inicializan las variables al arrancar y al reiniciar |
| `actor.cpp` (~1367), `Actor_v3::walkActor` (lo usa también v2) | Zak: una caja bloquea si sus flags son **igual** a `kBoxLocked`, no si tienen el bit (bug #13399) | **Falta.** scumm-actor usa la máscara (`actor.rs`, `flags & K_BOX_LOCKED`). Opción en `WalkBoxes`/`Actor` puesta desde el perfil |
| `script_v2.cpp` (~1306), `o2_putActorInRoom` | Zak v2: arreglo del caponiano (actor 7) para que no se quede atascado | **Falta.** Arreglo de un fallo del original; implementarlo como gancho del perfil si el recorrido llega ahí |
| `script_v2.cpp` (~1136), `o2_startScript` | Zak SelectWare: salta el guion 15 en la sala 45 (comprobación del CD) | Solo la edición SelectWare. Ignorar salvo que sea esa |
| `scumm.cpp` (~3550), `terminateSaveMenuScript` | Zak: para el guion 8, acaba la escena y relanza el guion 108 si el actor 1 lleva el disfraz 30 | Solo cuando ScummVM sustituye el menú de guardar del juego por el suyo. scumm-rs usa el menú del juego: normalmente no hace falta |
| `input.cpp` (~910) | Maniac: F4 salta escenas además de ESC | El motor ya usa ESC; la interfaz propia también |
| `gfx.cpp` (~4549) | Zak Amiga: otra temporización de fundidos | Solo Amiga |
| `costume.cpp` (~194) | Paleta de actores de Maniac en el renderizador v0/v1 | Solo v0/v1; el v2 de DOS usa el clásico (scumm-costume) |
| `script.cpp` (~56) | Zak v0/v1: arreglo del fragmento amarillo de Annie | Solo v0/v1; corregido en v2 |

## Maniac Mansion: arreglos que trae ScummVM

Por si el recorrido de otra versión de Maniac llega ahí (`script_v2.cpp`):

* `MM_SCRIPT(82)`: Ted no abre la puerta mientras corren los guiones 83/84.
* `MM_SCRIPT(150)`: el tentáculo morado no vuelve al laboratorio ya asaltado.
* `stopScriptCommon`: la luz del laboratorio vuelve si se para el guion 138.
* Sala 26: la salida no para el guion 111 si corre el 84.

Los cuatro están en el port de Maniac (`web/src/lib.rs`) con los ganchos
`on_start_script` / `on_stop_script` del perfil: es el ejemplo a seguir para
los arreglos de otro juego.

## Idioma

* `drawPreposition` (`script_v2.cpp` ~1028): ya está en
  `Language::prepositions`.
* Fuentes por idioma (`charset.cpp`, `*CharsetDataV2`): solo hay base y
  española (`Language::font`). Las demás se portan como `Font::v2_spanish`.

## Cómo buscar más

```sh
grep -n "GID_ZAK\|GID_MANIAC" engines/scumm/*.cpp | grep -v "C64\|NES\|FMTowns\|Amiga\|version == 0\|version == 1"
```

Cada resultado que toque la versión de DOS y el juego que portas es un
candidato. Antes de implementarlo, comprueba en `play.mjs` que el problema
aparece de verdad.
