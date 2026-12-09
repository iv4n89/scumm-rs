<task_output status="succeeded">
<task_output_cursor next_offset="65536" truncated="true" />
Voy a inspeccionar el árbol de referencia de ScummVM y localizar los ficheros clave; luego leeré las tablas de opcodes y las implementaciones concretas.
Leo ahora `script_v2.cpp` completo junto con las cabeceras v2/v5 para tener la tabla de opcodes y las constantes.
Sigo con el resto de `script_v2.cpp` (701–1718), que contiene la mayoría de los `o2_*` que necesitas transcritos.
Ahora localizo las líneas exactas de las funciones `o5_*` que necesito en `script_v5.cpp`, y las constantes en las cabeceras.
Extraigo ahora los cuerpos de las funciones v5 implicadas, más `o3_setBoxFlags`, `o4_saveLoadGame` y las constantes de estado de objeto.
Las lecturas anteriores se truncaron por los bloques de comentarios; repito con rangos estrechos por función.
Me faltan aún las colas de algunas funciones, `o4_saveLoadGame`, la maquinaria de `script.cpp`, `drawSentence`/`actorTalk` y dónde se fijan los contadores (`_numVariables`, etc.) en la ruta v2.
Cambio de estrategia: en vez de releer rangos, uso búsquedas de contenido puntuales para la maquinaria (`fetchScript*`), los contadores de recursos de v2, `drawSentence` y `actorTalk`.
Localizo ahora `drawSentence`, `actorTalk` y la ruta de índices/counters de v2 (`readIndexFile`, `_numActors`, `_numVariables`).
Leo los ficheros que faltan: índices de v2 (`resource_v2.cpp`), `resetScumm` de v2, `drawSentence` y `actorTalk`.
Último bloque: `readMAXS` de la ruta v3old (que usa v2) y `allocateArrays`, para fijar los contadores.
Verifico la jerarquía de herencia y los valores fijos de `readMAXS` de v4 (que es el que hereda v2), más `allocateArrays`.
Recojo las definiciones auxiliares que faltan para un port fiel (`setObjectName`, `convertMessageToString`, `newDirToOldDir`, `actorToObj`, `derefActor`, máscaras de objeto y el RNG).
Cierro con `convertMessageToString`, `newDirToOldDir`, `loadPtrToResource` (cómo se leen las cadenas del script) y la semántica del RNG.
Dos últimos detalles imprescindibles para un port: cómo avanza el puntero de script al cargar cadenas (`loadPtrToResource`) y qué significan los códigos `0xFF` en `convertMessageToString`.
Última comprobación: `resStrLen` (avance del puntero al leer cadenas) y el resto de `getObjActToObjActDist`.
He terminado la exploración. Todo lo que sigue está leído directamente del árbol de referencia (solo lectura, no he modificado nada).

---

# Referencia de opcodes SCUMM v2 (Maniac Mansion V2, DOS/EGA)

Rutas (todas bajo `/home/ibetanzos/Projects/maniac/tools/scummvm-ref/engines/scumm/`):
`script_v2.cpp`, `script_v5.cpp`, `script_v3.cpp`, `script_v4.cpp`, `script.cpp`, `resource.cpp`, `resource_v2.cpp`, `resource_v4.cpp`, `resource.h`, `object.h`, `object.cpp`, `script.h`, `scumm.h`, `scumm.cpp`, `vars.cpp`, `string.cpp`, `actor.cpp`, `util.cpp`, `util.h`, `actor.h`.

## 0. Primitivas de lectura en v2 (confirmado)

| Primitiva | v2 | Fuente |
|---|---|---|
| `getVar()` | `readVar(fetchScriptByte())` — **1 byte** de índice | `script_v2.cpp:364` |
| `getVarOrDirectByte(mask)` | `(_opcode & mask) ? getVar() : fetchScriptByte()` | `script_v5.cpp:371` |
| `getVarOrDirectWord(mask)` | `(_opcode & mask) ? getVar() : fetchScriptWordSigned()` | `script_v5.cpp:377` |
| `getResultPos()` | `_resultVarNumber = fetchScriptByte()` | `script_v2.cpp:495` |
| `getResultPosIndirect()` | `_resultVarNumber = _scummVars[fetchScriptByte()]` | `script_v2.cpp:491` |
| `setResult(v)` | `writeVar(_resultVarNumber, v)` | `script_v5.cpp:398` |
| `jumpRelative(cond)` | `int16 offset = ScummEngine::fetchScriptWord(); if (!cond) _scriptPointer += offset;` | `script_v5.cpp:402` |
| `fetchScriptByte()` | `refreshScriptPointer(); return *_scriptPointer++;` | `script.cpp:550` |
| `fetchScriptWord()` | LE u16, `+= 2` | `script.cpp:555` |
| `fetchScriptWordSigned()` | `(int16)fetchScriptWord()` | `script.cpp:562` |
| `readVar(var)` | `if (version >= 1 && var >= 14 && var <= 16) var = _scummVars[var];` luego `_scummVars[var]` | `script_v2.cpp:450` |
| `writeVar(var,value)` | reescribe `VAR_CUTSCENEEXIT_KEY` (4/13/64→27) y luego `_scummVars[var] = value` | `script_v2.cpp:459` |

`PARAM_1=0x80`, `PARAM_2=0x40`, `PARAM_3=0x20` (`scumm_v5.h:43-47`).

**Leyenda de la tabla**: `GV`=getVar() · `B1/B2/B3`=getVarOrDirectByte(PARAM_n) · `W1/W2/W3`=getVarOrDirectWord(PARAM_n) · `RB`=fetchScriptByte() · `RW`=fetchScriptWord() · `RWS`=fetchScriptWordSigned() · `RP`=getResultPos() · `RPI`=getResultPosIndirect() · `SR(x)`=setResult(x) · `JR(c)`=jumpRelative(c) · `STR`=cadena terminada en 0 leída del flujo (`loadPtrToResource`).

La columna **bits** es `opcode & 0xE0`, es decir qué parámetros son variables en esa variante concreta.

---

## 1. Tabla de opcodes (`ScummEngine_v2::setupOpcodes`, `script_v2.cpp:39-360`)

### Bloque bajo (0x00–0x7F)

| op | bits | función | lecturas (en orden) | efecto |
|---|---|---|---|---|
| 00 | – | o5_stopObjectCode | – | `stopObjectCode()` (v2: si `where` es GLOBAL/LOCAL → `stopScript(number)`; si no, mata el slot) |
| 01 | – | o2_putActor | B1 B2 B3 | `act`, `x`, `y` → `a->putActor(x,y)` |
| 02 | – | o5_startMusic | B1 | `_sound->startSound(id)` (DOS v2 = rama `else`) |
| 03 | – | o5_getActorRoom | RP B1 SR | actor inválido → `SR(0)`; si no `SR(a->_room)` |
| 04 | – | o2_isGreaterEqual | GV W1 JR | `a=var`, `b=word`; `JR(b>=a)` (uint16) |
| 05 | – | o2_drawObject | W1 B2 B3 | obj, xpos, ypos (×8); ver cuerpo |
| 06 | – | o2_getActorElevation | RP B1 SR | `SR(a->getElevation())` |
| 07 | – | o2_setStateIntrinsicOn | W1 | obj; `putState \|= 8`; `markObjectRectAsDirty`; `clearDrawObjectQueue` |
| 08 | – | o5_isNotEqual | GV W1 JR | `JR(b != a)` (int16) |
| 09 | – | o5_faceActor | B1 W2 | act, obj → `a->faceToObject(obj)` (derefSafe) |
| 0a | – | o2_assignVarWordIndirect | RPI W1 SR | `SR(word)` en var indirecta |
| 0b | – | o2_setObjPreposition | W1 RB | obj, unk → `OBCD[12] = (OBCD[12] & 0x1F) \| (unk<<5)` |
| 0c | – | o2_resourceRoutines | B1 RB | resid, opcode; ver cuerpo |
| 0d | – | o5_walkActorToActor | B1 B2 RB | nr, nr2, dist (byte crudo) |
| 0e | – | o2_putActorAtObject | B1 W2 | act, obj; si no existe → (30,60) |
| 0f | – | o2_ifStateIntrinsicOn | W1 JR | `JR((state & 8) == 0)` |
| 10 | – | o5_getObjectOwner | RP W1 SR | `SR(getOwner(obj))` |
| 11 | – | o5_animateActor | B1 B2 | act, anim; actor inválido → return |
| 12 | – | o2_panCameraTo | B1 | `panCameraTo(x*8, 0)` |
| 13 | – | o2_actorOps | B1 B2 RB (+RB si subop==2) | ver cuerpo |
| 14 | – | o5_print | B1 + cadena | `_actorToPrintStrFor = B1`; `decodeParseString()` (v2) |
| 15 | – | o2_actorFromPos | RP B1 B2 SR | `x*8`, `y*2` → `SR(getActorFromPos(x,y))` |
| 16 | – | o5_getRandomNr | RP B1 SR | `SR(_rnd.getRandomNumber(max))` |
| 17 | – | o2_setStateTouchable | W1 | `putState &= ~2` |
| 18 | – | o5_jumpRelative | RWS (vía JR(false)) | salto incondicional relativo |
| 19 | – | o2_doSentence | B1 W2 W3 RB | ver cuerpo |
| 1a | – | o5_move | RP W1 SR | `SR(word)` |
| 1b | – | o2_setBitVar | RW B1 B2 | ver cuerpo |
| 1c | – | o5_startSound | B1 | `VAR(VAR_MUSIC_TIMER)=0` (si !=0xFF); `startSound(id)` |
| 1d | – | o2_ifClassOfIs | W1 B2 JR | obj, clsop; sin OBCD → salto incondicional |
| 1e | – | o2_walkActorTo | B1 B2 B3 | `a->startWalkActor(x,y,-1)` |
| 1f | – | o2_ifStateTouchable | W1 JR | `JR((state & 2) != 0)` |
| 20 | – | o5_stopMusic | – | `_sound->stopAllSounds()` |
| 21 | – | o2_putActor | B1 B2 B3 | idem 01 |
| 22 | – | o4_saveLoadGame | RP B1 SR | ver cuerpo |
| 23 | – | o2_getActorY | RP B1 SR | `SR(getObjY(actorToObj(a)))` |
| 24 | – | o2_loadRoomWithEgo | W1 B2 RB RB | obj, room, x(int8), y(int8); ver cuerpo |
| 25 | P3 | o2_drawObject | W1 B2 B3 | ypos es variable |
| 26 | – | o5_setVarRange | RP RB, luego (RB \| RWS)×n | `a`=cuenta; si `_opcode&0x80` cada valor es word con signo |
| 27 | – | o2_setStateLocked | W1 | `putState \|= 4` |
| 28 | – | o5_equalZero | GV JR | `JR(a == 0)` |
| 29 | – | o2_setOwnerOf | W1 B2 | `setOwnerOf(obj, owner)` |
| 2a | – | o2_addIndirect | RPI W1 | `_scummVars[_resultVarNumber] += a` (escritura directa) |
| 2b | – | o5_delayVariable | GV | `slot.delay = getVar(); status=ssPaused; breakHere()` |
| 2c | – | o2_assignVarByte | RP RB SR | `SR(byte)` |
| 2d | – | o2_putActorInRoom | B1 B2 | `a->_room = room`; si room==0 → `putActor(0,0,0)` |
| 2e | – | o2_delay | RB RB RB | delay 24-bit; `delay = 0xFFFFFF - delay`; `ssPaused`; breakHere |
| 2f | – | o2_ifStateLocked | W1 JR | `JR((state & 4) == 0)` |
| 30 | – | o3_setBoxFlags | B1 RB | `setBoxFlags(a, b)` |
| 31 | – | o2_getBitVar | RP RW B1 SR | ver cuerpo |
| 32 | – | o2_setCameraAt | B1 | `setCameraAtEx(x*8)` |
| 33 | – | o2_roomOps | B1 B2 RB | `switch (_opcode & 0x1F)`: 1=scroll, 2=color |
| 34 | – | o5_getDist | RP W1 W2 SR | `SR(getObjActToObjActDist(o1,o2))` |
| 35 | – | o2_findObject | RP B1 B2 SR | `x*8`,`y*2` → `findObject` |
| 36 | – | o2_walkActorToObject | B1 W2 | act, obj (si existe) |
| 37 | – | o2_setStatePickupable | W1 | `putState \|= 1` |
| 38 | – | o2_isLessEqual | GV W1 JR | `JR(b <= a)` |
| 39 | – | o2_doSentence | B1 W2 W3 RB | idem 19 |
| 3a | – | o2_subtract | RP W1 | `_scummVars[_resultVarNumber] -= a` |
| 3b | – | o2_waitForActor | B1 | si `a->_moving`: `_scriptPointer -= 2; breakHere()` |
| 3c | – | o5_stopSound | B1 | `_sound->stopSound(id)` |
| 3d | – | o2_setActorElevation | B1 B2 | `(int8)` en el 2.º parámetro |
| 3e | – | o2_walkActorTo | B1 B2 B3 | idem 1e |
| 3f | – | o2_ifStatePickupable | W1 JR | `JR((state & 1) == 0)` |
| 40 | – | o2_cutscene | – | ver cuerpo |
| 41 | – | o2_putActor | B1 B2 B3 | idem 01 |
| 42 | – | o2_startScript | B1 | `runScript(script,0,0,nullptr)` |
| 43 | – | o2_getActorX | RP B1 SR | `SR(getObjX(actorToObj(a)))` |
| 44 | – | o2_isLess | GV W1 JR | `JR(b < a)` |
| 45 | P2 | o2_drawObject | W1 B2 B3 | xpos es variable |
| 46 | – | o5_increment | RP SR | `SR(readVar(_resultVarNumber) + 1)` |
| 47 | – | o2_setStateIntrinsicOff | W1 | `putState &= ~8`; dirty; clear queue |
| 48 | – | o5_isEqual | **RB** W1 JR | `var = fetchScriptByte()` (v≤2, **sin getResultPos**); `JR(b == a)` |
| 49 | – | o5_faceActor | B1 W2 | idem 09 |
| 4a | – | o2_chainScript | B1 | `stopScript(actual); _currentScript=0xFF; runScript(script,...)` |
| 4b | – | o2_setObjPreposition | W1 RB | idem 0b |
| 4c | – | o2_waitForSentence | – | si `_sentenceNum \|\| isScriptInUse(2)`: `_scriptPointer--; breakHere()` |
| 4d | – | o5_walkActorToActor | B1 B2 RB | idem 0d |
| 4e | – | o2_putActorAtObject | B1 W2 | idem 0e |
| 4f | – | o2_ifStateIntrinsicOff | W1 JR | `JR((state & 8) != 0)` |
| 50 | – | o2_pickupObject | W1 | ver cuerpo |
| 51 | – | o5_animateActor | B1 B2 | idem 11 |
| 52 | – | o5_actorFollowCamera | B1 (mask 0x80 fijo) | `actorFollowCamera(B1)` |
| 53 | – | o2_actorOps | B1 B2 RB | idem 13 |
| 54 | – | o5_setObjectName | W1 + STR | `setObjectName(obj)` lee nombre NUL del flujo |
| 55 | – | o2_actorFromPos | RP B1 B2 SR | idem 15 |
| 56 | – | o5_getActorMoving | RP B1 SR | `SR(a->_moving)` |
| 57 | – | o2_setStateUntouchable | W1 | `putState \|= 2` |
| 58 | – | o2_beginOverride | RB RW (descartados) | guarda `cutScenePtr[0]`/`cutSceneScript[0]` |
| 59 | – | o2_doSentence | B1 W2 W3 RB | idem 19 |
| 5a | – | o2_add | RP W1 | `_scummVars[_resultVarNumber] += a` |
| 5b | – | o2_setBitVar | RW B1 B2 | idem 1b |
| 5c | – | o2_dummy | – | no-op (avisa si `_opcode != 0xEE`) |
| 5d | – | o2_ifClassOfIs | W1 B2 JR | idem 1d |
| 5e | – | o2_walkActorTo | B1 B2 B3 | idem 1e |
| 5f | – | o2_ifStateUntouchable | W1 JR | `JR((state & 2) == 0)` |
| 60 | – | o2_cursorCommand | W1 | `cmd`; `VAR_CURSORSTATE = cmd&0xFF` si !=0; `setUserState(cmd>>8)` |
| 61 | – | o2_putActor | B1 B2 B3 | idem 01 |
| 62 | – | o2_stopScript | B1 | `stopScriptCommon(script)` |
| 63 | – | o5_getActorFacing | RP B1 SR | `SR(newDirToOldDir(a->getFacing()))` |
| 64 | – | o2_loadRoomWithEgo | W1 B2 RB RB | idem 24 |
| 65 | P2P3 | o2_drawObject | W1 B2 B3 | xpos e ypos variables |
| 66 | – | o5_getClosestObjActor | RP W1 SR | ver cuerpo (rango `VAR_ACTOR_RANGE_MAX..MIN`) |
| 67 | – | o2_setStateUnlocked | W1 | `putState &= ~4` |
| 68 | – | o5_isScriptRunning | RP B1 SR | `SR(isScriptRunning(n))` |
| 69 | – | o2_setOwnerOf | W1 B2 | idem 29 |
| 6a | – | o2_subIndirect | RPI W1 | `_scummVars[_resultVarNumber] -= a` |
| 6b | – | o2_dummy | – | no-op |
| 6c | – | o2_getObjPreposition | RP W1 SR | `SR(OBCD[12] >> 5)` o `SR(0xFF)` |
| 6d | – | o2_putActorInRoom | B1 B2 | idem 2d |
| 6e | – | o2_dummy | – | no-op (0x6E sí avisa) |
| 6f | – | o2_ifStateUnlocked | W1 JR | `JR((state & 4) != 0)` |
| 70 | – | o2_lights | B1 RB RB | a, b, c; ver cuerpo |
| 71 | – | o5_getActorCostume | RP B1 SR | `SR(a->_costume)` |
| 72 | – | o5_loadRoom | B1 | `startScene(room,nullptr,0)` si cambia; `_fullRedraw=true` |
| 73 | – | o2_roomOps | B1 B2 RB | idem 33 |
| 74 | P2 | o5_getDist | RP W1 W2 SR | o2 variable |
| 75 | P2 | o2_findObject | RP B1 B2 SR | y variable |
| 76 | P2 | o2_walkActorToObject | B1 W2 | obj variable |
| 77 | – | o2_setStateUnpickupable | W1 | `putState &= ~1` |
| 78 | – | o2_isGreater | GV W1 JR | `JR(b > a)` |
| 79 | – | o2_doSentence | B1 W2 W3 RB | idem 19 |
| 7a | – | o2_verbOps | RB + según caso | ver cuerpo |
| 7b | – | o2_getActorWalkBox | RP B1 SR | `SR(en sala ? _walkbox : 0xFF)` |
| 7c | – | o5_isSoundRunning | RP B1 SR | `SR(snd ? isSoundRunning(snd) : snd)` |
| 7d | – | o2_setActorElevation | B1 B2 | idem 3d |
| 7e | – | o2_walkActorTo | B1 B2 B3 | idem 1e |
| 7f | – | o2_ifStateUnpickupable | W1 JR | `JR((state & 1) != 0)` |

### Bloque alto (0x80–0xFF) — **no es un espejo puro**: varias entradas cambian de función

| op | bits | función | lecturas | efecto |
|---|---|---|---|---|
| 80 | P1 | **o5_breakHere** | – | `updateScriptPtr(); _currentScript = 0xFF` |
| 81 | P1 | o2_putActor | B1 B2 B3 | idem 01 |
| 82 | P1 | o5_startMusic | B1 | idem 02 |
| 83 | P1 | o5_getActorRoom | RP B1 SR | idem 03 |
| 84 | P1 | o2_isGreaterEqual | GV W1 JR | idem 04 |
| 85 | P1 | o2_drawObject | W1 B2 B3 | obj variable |
| 86 | P1 | o2_getActorElevation | RP B1 SR | idem 06 |
| 87 | P1 | o2_setStateIntrinsicOn | W1 | idem 07 |
| 88 | P1 | o5_isNotEqual | GV W1 JR | idem 08 |
| 89 | P1 | o5_faceActor | B1 W2 | idem 09 |
| 8a | P1 | o2_assignVarWordIndirect | RPI W1 SR | idem 0a |
| 8b | P1 | o2_setObjPreposition | W1 RB | idem 0b |
| 8c | P1 | o2_resourceRoutines | B1 RB | idem 0c |
| 8d | P1 | o5_walkActorToActor | B1 B2 RB | idem 0d |
| 8e | P1 | o2_putActorAtObject | B1 W2 | idem 0e |
| 8f | P1 | o2_ifStateIntrinsicOn | W1 JR | idem 0f |
| 90 | P1 | o5_getObjectOwner | RP W1 SR | idem 10 |
| 91 | P1 | o5_animateActor | B1 B2 | idem 11 |
| 92 | P1 | o2_panCameraTo | B1 | idem 12 |
| 93 | P1 | o2_actorOps | B1 B2 RB | idem 13 |
| 94 | P1 | o5_print | B1 + cadena | idem 14 |
| 95 | P1 | o2_actorFromPos | RP B1 B2 SR | idem 15 |
| 96 | P1 | o5_getRandomNr | RP B1 SR | idem 16 |
| 97 | P1 | o2_setStateTouchable | W1 | idem 17 |
| 98 | P1 | **o2_restart** | – | `restart()` (¡no es jumpRelative!) |
| 99 | P1 | o2_doSentence | B1 W2 W3 RB | idem 19 |
| 9a | P1 | o5_move | RP W1 SR | idem 1a |
| 9b | P1 | o2_setBitVar | RW B1 B2 | idem 1b |
| 9c | P1 | o5_startSound | B1 | idem 1c |
| 9d | P1 | o2_ifClassOfIs | W1 B2 JR | idem 1d |
| 9e | P1 | o2_walkActorTo | B1 B2 B3 | idem 1e |
| 9f | P1 | o2_ifStateTouchable | W1 JR | idem 1f |
| a0 | P1P3 | o5_stopObjectCode | – | idem 00 |
| a1 | P1P3 | o2_putActor | B1 B2 B3 | idem 01 |
| a2 | P1P3 | o4_saveLoadGame | RP B1 SR | idem 22 |
| a3 | P1P3 | o2_getActorY | RP B1 SR | idem 23 |
| a4 | P1P3 | o2_loadRoomWithEgo | W1 B2 RB RB | idem 24 |
| a5 | P1P3 | o2_drawObject | W1 B2 B3 | obj e y variables |
| a6 | P1P3 | o5_setVarRange | RP RB, (RB\|RWS)×n | valores word con signo |
| a7 | P1P3 | o2_setStateLocked | W1 | idem 27 |
| a8 | P1P3 | **o5_notEqualZero** | GV JR | `JR(a != 0)` (asimétrico respecto a 0x28) |
| a9 | P1P3 | o2_setOwnerOf | W1 B2 | idem 29 |
| aa | P1P3 | o2_addIndirect | RPI W1 | idem 2a |
| ab | P1P3 | **o2_switchCostumeSet** | **ninguna en DOS** | en DOS llama a `o2_dummy()`; NES/C64 leen 1 byte |
| ac | P1P3 | **o2_drawSentence** | – | `drawSentence()` |
| ad | P1P3 | o2_putActorInRoom | B1 B2 | idem 2d |
| ae | P1P3 | **o2_waitForMessage** | – | si `VAR_HAVE_MSG`: `_scriptPointer--; breakHere()` |
| af | P1P3 | o2_ifStateLocked | W1 JR | idem 2f |
| b0 | P1P2 | o3_setBoxFlags | B1 RB | idem 30 |
| b1 | P1P2 | o2_getBitVar | RP RW B1 SR | idem 31 |
| b2 | P1P2 | o2_setCameraAt | B1 | idem 32 |
| b3 | P1P2 | o2_roomOps | B1 B2 RB | idem 33 |
| b4 | P1P2 | o5_getDist | RP W1 W2 SR | idem 34 |
| b5 | P1P2 | o2_findObject | RP B1 B2 SR | idem 35 |
| b6 | P1P2 | o2_walkActorToObject | B1 W2 | idem 36 |
| b7 | P1P2 | o2_setStatePickupable | W1 | idem 37 |
| b8 | P1P2 | o2_isLessEqual | GV W1 JR | idem 38 |
| b9 | P1P2 | o2_doSentence | B1 W2 W3 RB | idem 19 |
| ba | P1P2 | o2_subtract | RP W1 | idem 3a |
| bb | P1P2 | o2_waitForActor | B1 | idem 3b |
| bc | P1P2 | o5_stopSound | B1 | idem 3c |
| bd | P1P2 | o2_setActorElevation | B1 B2 | idem 3d |
| be | P1P2 | o2_walkActorTo | B1 B2 B3 | idem 1e |
| bf | P1P2 | o2_ifStatePickupable | W1 JR | idem 3f |
| c0 | P2 | **o2_endCutscene** | – | ver cuerpo |
| c1 | P2 | o2_putActor | B1 B2 B3 | idem 01 |
| c2 | P2 | o2_startScript | B1 | idem 42 |
| c3 | P2 | o2_getActorX | RP B1 SR | idem 43 |
| c4 | P2 | o2_isLess | GV W1 JR | idem 44 |
| c5 | P2 | o2_drawObject | W1 B2 B3 | idem 45 |
| c6 | P2 | **o5_decrement** | RP SR | `SR(readVar(_resultVarNumber) - 1)` (asimétrico respecto a 0x46) |
| c7 | P2 | o2_setStateIntrinsicOff | W1 | idem 47 |
| c8 | P2 | o5_isEqual | RB W1 JR | idem 48 |
| c9 | P2 | o5_faceActor | B1 W2 | idem 09 |
| ca | P2 | o2_chainScript | B1 | idem 4a |
| cb | P2 | o2_setObjPreposition | W1 RB | idem 0b |
| cc | P2 | **o5_pseudoRoom** | RB, luego RB×n hasta 0 | ver cuerpo |
| cd | P2 | o5_walkActorToActor | B1 B2 RB | idem 0d |
| ce | P2 | o2_putActorAtObject | B1 W2 | idem 0e |
| cf | P2 | o2_ifStateIntrinsicOff | W1 JR | idem 4f |
| d0 | P2P3 | o2_pickupObject | W1 | idem 50 |
| d1 | P2P3 | o5_animateActor | B1 B2 | idem 11 |
| d2 | P2P3 | o5_actorFollowCamera | B1 | idem 52 |
| d3 | P2P3 | o2_actorOps | B1 B2 RB | idem 13 |
| d4 | P2P3 | o5_setObjectName | W1 + STR | idem 54 |
| d5 | P2P3 | o2_actorFromPos | RP B1 B2 SR | idem 15 |
| d6 | P2P3 | o5_getActorMoving | RP B1 SR | idem 56 |
| d7 | P2P3 | o2_setStateUntouchable | W1 | idem 57 |
| d8 | P2P3 | **o5_printEgo** | cadena (sin B1) | `_actorToPrintStrFor = VAR(VAR_EGO)`; `decodeParseString()` |
| d9 | P2P3 | o2_doSentence | B1 W2 W3 RB | idem 19 |
| da | P2P3 | o2_add | RP W1 | idem 5a |
| db | P2P3 | o2_setBitVar | RW B1 B2 | idem 1b |
| dc | P2P3 | o2_dummy | – | no-op |
| dd | P2P3 | o2_ifClassOfIs | W1 B2 JR | idem 1d |
| de | P2P3 | o2_walkActorTo | B1 B2 B3 | idem 1e |
| df | P2P3 | o2_ifStateUntouchable | W1 JR | idem 5f |
| e0 | P1P2P3 | o2_cursorCommand | W1 | idem 60 |
| e1 | P1P2P3 | o2_putActor | B1 B2 B3 | idem 01 |
| e2 | P1P2P3 | o2_stopScript | B1 | idem 62 |
| e3 | P1P2P3 | o5_getActorFacing | RP B1 SR | idem 63 |
| e4 | P1P2P3 | o2_loadRoomWithEgo | W1 B2 RB RB | idem 24 |
| e5 | P1P2P3 | o2_drawObject | W1 B2 B3 | idem 05 |
| e6 | P1P2P3 | o5_getClosestObjActor | RP W1 SR | idem 66 |
| e7 | P1P2P3 | o2_setStateUnlocked | W1 | idem 67 |
| e8 | P1P2P3 | o5_isScriptRunning | RP B1 SR | idem 68 |
| e9 | P1P2P3 | o2_setOwnerOf | W1 B2 | idem 29 |
| ea | P1P2P3 | o2_subIndirect | RPI W1 | idem 6a |
| eb | P1P2P3 | o2_dummy | – | no-op |
| ec | P1P2P3 | o2_getObjPreposition | RP W1 SR | idem 6c |
| ed | P1P2P3 | o2_putActorInRoom | B1 B2 | idem 2d |
| ee | P1P2P3 | o2_dummy | – | no-op **legítimo** en MM/Zak |
| ef | P1P2P3 | o2_ifStateUnlocked | W1 JR | idem 6f |
| f0 | P1P2P3 | o2_lights | B1 RB RB | idem 70 |
| f1 | P1P2P3 | o5_getActorCostume | RP B1 SR | idem 71 |
| f2 | P1P2P3 | o5_loadRoom | B1 | idem 72 |
| f3 | P1P2P3 | o2_roomOps | B1 B2 RB | idem 33 |
| f4 | P1P2P3 | o5_getDist | RP W1 W2 SR | idem 34 |
| f5 | P1P2P3 | o2_findObject | RP B1 B2 SR | idem 35 |
| f6 | P1P2P3 | o2_walkActorToObject | B1 W2 | idem 36 |
| f7 | P1P2P3 | o2_setStateUnpickupable | W1 | idem 77 |
| f8 | P1P2P3 | o2_isGreater | GV W1 JR | idem 78 |
| f9 | P1P2P3 | o2_doSentence | B1 W2 W3 RB | idem 19 |
| fa | P1P2P3 | o2_verbOps | RB + según caso | idem 7a |
| fb | P1P2P3 | o2_getActorWalkBox | RP B1 SR | idem 7b |
| fc | P1P2P3 | o5_isSoundRunning | RP B1 SR | idem 7c |
| fd | P1P2P3 | o2_setActorElevation | B1 B2 | idem 3d |
| fe | P1P2P3 | o2_walkActorTo | B1 B2 B3 | idem 1e |
| ff | P1P2P3 | o2_ifStateUnpickupable | W1 JR | idem 7f |

**Trampas confirmadas**: `0x28`≠`0xA8` (equalZero vs notEqualZero), `0x46`≠`0xC6` (increment vs decrement), `0x18`=jumpRelative pero `0x98`=restart, `0xAB`=switchCostumeSet (0 bytes en DOS), `0xAC`=drawSentence, `0xAE`=waitForMessage, `0xCC`=pseudoRoom, `0xD8`=printEgo, `0xC0`=endCutscene, `0x80`=breakHere.

---

## 2. Cuerpos C transcritos

### 2.1 `script_v5.cpp` (heredados por v2)

```c
void ScummEngine_v5::o5_print() {
	/* [workaround omitido] */
	injectMISESpeech();

	_actorToPrintStrFor = getVarOrDirectByte(PARAM_1);
	decodeParseString();
}

void ScummEngine_v5::o5_printEgo() {
	injectMISESpeech();

	_actorToPrintStrFor = (byte)VAR(VAR_EGO);
	decodeParseString();
}

void ScummEngine_v5::o5_stopObjectCode() {
	stopObjectCode();
}

void ScummEngine_v5::o5_breakHere() {
	/* [workaround Loom omitido] */
	updateScriptPtr();
	_currentScript = 0xFF;
}

void ScummEngine_v5::o5_jumpRelative() {
	jumpRelative(false);
}

void ScummEngine_v5::o5_delayVariable() {
	assert(_currentScript != 0xFF);
	vm.slot[_currentScript].delay = getVar();
	vm.slot[_currentScript].status = ssPaused;
	o5_breakHere();
}

void ScummEngine_v5::o5_move() {
	getResultPos();
	setResult(getVarOrDirectWord(PARAM_1));
}

void ScummEngine_v5::o5_setVarRange() {
	int a, b;

	getResultPos();
	a = fetchScriptByte();
	do {
		if (_opcode & 0x80)
			b = fetchScriptWordSigned();
		else
			b = fetchScriptByte();

		setResult(b);
		_resultVarNumber++;
	} while (--a);
}

void ScummEngine_v5::o5_increment() {
	getResultPos();
	setResult(readVar(_resultVarNumber) + 1);
}

void ScummEngine_v5::o5_decrement() {
	getResultPos();
	setResult(readVar(_resultVarNumber) - 1);
}

void ScummEngine_v5::o5_equalZero() {
	int a;
	/* [workaround Loom omitido] */
	a = getVar();
	jumpRelative(a == 0);
}

void ScummEngine_v5::o5_notEqualZero() {
	int a;
	/* [workarounds Monkey omitidos] */
	a = getVar();
	jumpRelative(a != 0);
}

void ScummEngine_v5::o5_isEqual() {
	int16 a, b;
	int var;

	if (_game.version <= 2)
		var = fetchScriptByte();
	else
		var = fetchScriptWord();
	a = readVar(var);
	b = getVarOrDirectWord(PARAM_1);

	/* [workarounds omitidos] */

	jumpRelative(b == a);
}

void ScummEngine_v5::o5_isNotEqual() {
	int16 a = getVar();
	int16 b = getVarOrDirectWord(PARAM_1);
	jumpRelative(b != a);
}

void ScummEngine_v5::o5_getRandomNr() {
	getResultPos();
	int max = getVarOrDirectByte(PARAM_1);
	int rnd = _rnd.getRandomNumber(max);
	setResult(rnd);
}

void ScummEngine_v5::o5_getDist() {
	int o1, o2;
	int r;

	getResultPos();

	o1 = getVarOrDirectWord(PARAM_1);
	o2 = getVarOrDirectWord(PARAM_2);

	if (_game.version == 0) // in v0 both parameters are always actor IDs, never objects
		r = getObjActToObjActDist(actorToObj(o1), actorToObj(o2));
	else
		r = getObjActToObjActDist(o1, o2);

	setResult(r);
}

void ScummEngine_v5::o5_getActorRoom() {
	getResultPos();
	int act = getVarOrDirectByte(PARAM_1);

	if (!isValidActor(act)) {
		setResult(0);
		return;
	}

	Actor *a = derefActor(act, "o5_getActorRoom");
	setResult(a->_room);
}

void ScummEngine_v5::o5_getActorCostume() {
	getResultPos();
	int act = getVarOrDirectByte(PARAM_1);
	Actor *a = derefActor(act, "o5_getActorCostume");
	setResult(a->_costume);
}

void ScummEngine_v5::o5_getActorFacing() {
	getResultPos();
	int act = getVarOrDirectByte(PARAM_1);
	Actor *a = derefActor(act, "o5_getActorFacing");
	setResult(newDirToOldDir(a->getFacing()));
}

void ScummEngine_v5::o5_getActorMoving() {
	getResultPos();
	int act = getVarOrDirectByte(PARAM_1);
	Actor *a = derefActor(act, "o5_getActorMoving");
	setResult(a->_moving);
}

void ScummEngine_v5::o5_getClosestObjActor() {
	int obj;
	int act;
	int dist;

	int closest_obj = 0xFF, closest_dist = 0xFF;

	getResultPos();

	act = getVarOrDirectWord(PARAM_1);
	obj = VAR(VAR_ACTOR_RANGE_MAX);

	do {
		dist = getObjActToObjActDist(act, obj);
		if (dist < closest_dist) {
			closest_dist = dist;
			closest_obj = obj;
		}
	} while (--obj >= VAR(VAR_ACTOR_RANGE_MIN));

	setResult(closest_obj);
}

void ScummEngine_v5::o5_getObjectOwner() {
	getResultPos();
	setResult(getOwner(getVarOrDirectWord(PARAM_1)));
}

void ScummEngine_v5::o5_setObjectName() {
	/* [workaround omitido] */
	int obj = getVarOrDirectWord(PARAM_1);
	setObjectName(obj);
}

void ScummEngine_v5::o5_actorFromPos() {   // NO usado por la tabla v2 (v2 usa o2_actorFromPos)
	int x, y;
	getResultPos();
	x = getVarOrDirectWord(PARAM_1);
	y = getVarOrDirectWord(PARAM_2);
	setResult(getActorFromPos(x, y));
}

void ScummEngine_v5::o5_isScriptRunning() {
	getResultPos();
	int scriptNr = getVarOrDirectByte(PARAM_1);
	setResult(isScriptRunning(scriptNr));
	/* [workaround Monkey omitido] */
}

void ScummEngine_v5::o5_isSoundRunning() {
	int snd;
	getResultPos();
	snd = getVarOrDirectByte(PARAM_1);
	if (snd)
		snd = _sound->isSoundRunning(snd);
	setResult(snd);
}

void ScummEngine_v5::o5_animateActor() {
	int act = getVarOrDirectByte(PARAM_1);
	int anim = getVarOrDirectByte(PARAM_2);

	if (!isValidActor(act)) {
		return;
	}

	/* [workaround Zak omitido] */

	Actor *a = derefActor(act, "o5_animateActor");
	a->animateActor(anim);
}

void ScummEngine_v5::o5_faceActor() {
	int act = getVarOrDirectByte(PARAM_1);
	int obj = getVarOrDirectWord(PARAM_2);
	Actor *a = derefActorSafe(act, "o5_faceActor");
	if (a)
		a->faceToObject(obj);
}

void ScummEngine_v5::o5_walkActorToActor() {
	Actor *a, *a2;
	int nr = getVarOrDirectByte(PARAM_1);
	int nr2 = getVarOrDirectByte(PARAM_2);
	int dist = fetchScriptByte();

	if (!isValidActor(nr))
		return;

	a = derefActor(nr, "o5_walkActorToActor");
	if (!a->isInCurrentRoom())
		return;

	if (!isValidActor(nr2))
		return;

	a2 = derefActor(nr2, "o5_walkActorToActor(2)");
	if (!a2->isInCurrentRoom())
		return;

	walkActorToActor(nr, nr2, dist);
}

void ScummEngine_v5::walkActorToActor(int actor, int toActor, int dist) {
	Actor *a = derefActor(actor, "walkActorToActor");
	Actor *to = derefActor(toActor, "walkActorToActor(2)");

	if (_game.version <= 2) {
		dist *= V12_X_MULTIPLIER;
	} else if (dist == 0xFF) {
		dist = a->_scalex * a->_width / 0xFF;
		dist += (to->_scalex * to->_width / 0xFF) / 2;
	}
	int x = to->getPos().x;
	int y = to->getPos().y;
	if (x < a->getPos().x)
		x += dist;
	else
		x -= dist;

	if (_game.version <= 2) {
		x /= V12_X_MULTIPLIER;
		y /= V12_Y_MULTIPLIER;
	}
	if (_game.version <= 3) {
		AdjustBoxResult abr = a->adjustXYToBeInBox(x, y);
		x = abr.x;
		y = abr.y;
	}
	a->startWalkActor(x, y, -1);
}

void ScummEngine_v5::o5_actorFollowCamera() {
	actorFollowCamera(getVarOrDirectByte(0x80));
}

void ScummEngine_v5::o5_startSound() {
	int sound = getVarOrDirectByte(PARAM_1);

	/* [workaround Monkey2 omitido] */

	if (VAR_MUSIC_TIMER != 0xFF)
		VAR(VAR_MUSIC_TIMER) = 0;
	_sound->startSound(sound);
}

void ScummEngine_v5::o5_stopSound() {
	int sound = getVarOrDirectByte(PARAM_1);

	/* [workarounds omitidos] */

	_sound->stopSound(sound);
}

void ScummEngine_v5::o5_startMusic() {
	/* [rama FM-Towns v3 omitida: no aplica a MM DOS v2] */
	_sound->startSound(getVarOrDirectByte(PARAM_1));
}

void ScummEngine_v5::o5_stopMusic() {
	_sound->stopAllSounds();
}

void ScummEngine_v5::o5_loadRoom() {
	int room;

	room = getVarOrDirectByte(PARAM_1);

	/* [workarounds Indy4/Loom omitidos] */

	// For small header games, we only call startScene if the room
	// actually changed.
	if (!(_game.features & GF_SMALL_HEADER) || room != _currentRoom)
		startScene(room, nullptr, 0);

	if (_game.version < 7 || _game.id == GID_FT)
		_fullRedraw = true;
}

void ScummEngine_v5::o5_pseudoRoom() {
	int i = fetchScriptByte(), j;
	while ((j = fetchScriptByte()) != 0) {
		if (j >= 0x80) {
			_resourceMapper[j & 0x7F] = i;
		}
	}
}
```

`o3_setBoxFlags` (`script_v3.cpp:43`) y `o4_saveLoadGame` (`script_v4.cpp:405`):

```c
void ScummEngine_v3::o3_setBoxFlags() {
	int a, b;

	a = getVarOrDirectByte(PARAM_1);
	b = fetchScriptByte();
	setBoxFlags(a, b);
}

void ScummEngine_v4::o4_saveLoadGame() {
	getResultPos();
	byte slot;
	byte a = getVarOrDirectByte(PARAM_1);
	byte result = 0;
	Common::String dummyName;

	int saveRoom = 50;

	if (_game.id == GID_INDY3)
		saveRoom = 14;
	else if (_game.id == GID_LOOM)
		saveRoom = 70;

	_mainMenuIsActive = true;

	if ((_game.id == GID_MANIAC && _game.version <= 1) || (_game.id == GID_ZAK && _game.platform == Common::kPlatformC64)) {
		// V0/V1: 1 = Load, 2 = Save  (NO aplica a MM v2)
		slot = 1;
		switch (a) {
		case 1:  _opcode = 0x40; break;
		case 2:  _opcode = 0x80; break;
		default: error("o4_saveLoadGame: unknown param %d", a);
		}
	} else {
		slot = a & 0x1F;
		// Slot numbers in older games start with 0, in newer games with 1
		if (_game.version <= 2)
			slot++;
		_opcode = a & 0xE0;
	}

	switch (_opcode) {
	case 0x00: // Num slots available
		result = 100;
		break;
	case 0x20: // Drive
		if (_game.version <= 3) {
			result = 3;      // 3 = Hard drive
		} else {
			result = 1;
		}
		break;
	case 0x40: // load
		_lastLoadedRoom = -1;
		/* [rama v3 omitida] */
		if (loadState(slot, false))
			result = 3; // Success
		else
			result = 5; // Failed to load

		if (result == 3 && _currentRoom != saveRoom) {
			_loadFromLauncher = true;
			runBootscript();
			loadState(slot, false);
			_mainMenuIsActive = false;
			return;
		}
		break;
	case 0x80: // Save
		_lastLoadedRoom = -1;
		if (_game.version <= 3) {
			char name[32];
			if (_game.version <= 2) {
				// V2 and below use a hardcoded name for savestates
				Common::sprintf_s(name, "Game %c", 'A' + slot - 1);
			} else {
				/* [rama v3 omitida] */
			}

			_saveLoadDescription = name;
			if (saveState(slot, false, dummyName))
				result = 0;
			else
				result = 2;
		} else {
			result = 2; // Failed to save
		}
		break;
	case 0xC0: // Test if the save file exists
		{
		Common::InSaveFile *file = nullptr;
		bool availableSaves[100];
		bool atLeastOneSaveExists = false;

		listSavegames(availableSaves, ARRAYSIZE(availableSaves));
		Common::String filename = makeSavegameName(slot, false);

		for (int i = 0; i < ARRAYSIZE(availableSaves); i++) {
			if (availableSaves[i]) {
				atLeastOneSaveExists = true;
				break;
			}
		}

		if (availableSaves[slot] && (file = _saveFileMan->openForLoading(filename))) {
			result = 6; // Save file exists
			delete file;
		} else if (_game.id == GID_LOOM && _game.platform == Common::kPlatformFMTowns && slot == 0 && atLeastOneSaveExists) {
			result = 6;
		} else
			result = 7; // Save file does not exist
		}
		break;
	default:
		error("o4_saveLoadGame: unknown subopcode %d", _opcode);
	}

	_mainMenuIsActive = false;

	setResult(result);
}
```

### 2.2 `print`: `decodeParseString` de v2 y `actorTalk`

`ScummEngine_v2::decodeParseString()` (`script_v2.cpp:368`), **sin** los dos workarounds (francés / typo "tring"):

```c
void ScummEngine_v2::decodeParseString() {
	byte buffer[512];
	byte *ptr = buffer;
	byte c;
	bool insertSpace = false;

	while ((c = fetchScriptByte())) {

		insertSpace = (c & 0x80) != 0;
		c &= 0x7f;

		if (c < 8) {
			// Special codes as seen in displayDialog etc. My guess is that they
			// have a similar function as the corresponding embedded stuff in modern
			// games. Hence for now we convert them to the modern format.
			// This might allow us to reuse the existing code.
			*ptr++ = 0xFF;
			*ptr++ = c;
			if (c > 3) {
				*ptr++ = fetchScriptByte();
				*ptr++ = 0;
			}
		} else
			*ptr++ = c;

		if (insertSpace)
			*ptr++ = ' ';

	}
	*ptr = 0;

	int pixelXOffset = (_game.platform == Common::kPlatformC64) ? 1 : 0;
	int textSlot = 0;
	_string[textSlot].xpos = 0 + pixelXOffset;
	_string[textSlot].ypos = 0;
	_string[textSlot].right = _screenWidth - 1 + pixelXOffset;
	_string[textSlot].center = false;
	_string[textSlot].overhead = false;

	if (_game.id == GID_MANIAC && _actorToPrintStrFor == 0xFF) {
		if (_game.version == 0) {
			_string[textSlot].color = 14;
		} else if (_game.features & GF_DEMO) {
			_string[textSlot].color = (_game.version == 2) ? 15 : 1;
		}
	}

	actorTalk(buffer);
}
```

**Semántica de la cadena**: se leen bytes hasta `0x00`. El bit 7 de cada byte significa "inserta un espacio después"; el byte en sí se enmascara con `0x7F`. Si el carácter (ya enmascarado) es `< 8` es un **código especial** y se convierte al formato moderno `0xFF <código>`; si `c > 3` se lee **un byte adicional** del flujo y se emite como `0xFF <código> <byte> 0x00` (es decir, un argumento de 16 bits LE cuyo valor es ese byte). Códigos 1, 2 y 3 no llevan argumento.

`ScummEngine::actorTalk` (`actor.cpp:3466`), base sin workarounds:

```c
void ScummEngine::actorTalk(const byte *msg) {
	Actor *a;

	convertMessageToString(msg, _charsetBuffer, sizeof(_charsetBuffer));

	if (_actorToPrintStrFor == 0xFF) {
		if (!_keepText) {
			stopTalk();
		}
		setTalkingActor(0xFF);
	} else {
		int oldact;

		a = derefActor(_actorToPrintStrFor, "actorTalk");

		if (!a->isInCurrentRoom()) {
			oldact = 0xFF;
		} else {
			if (!_keepText) {
				stopTalk();
			}
			setTalkingActor(a->_number);
			if (!_string[0].no_talk_anim) {
				a->runActorTalkScript(a->_talkStartFrame);
				_useTalkAnims = true;
			}
			oldact = getTalkingActor();
		}
		if (oldact >= 0x80)
			return;
	}

	if (_game.heversion >= 72 || getTalkingActor() > 0x7F) {
		if (_game.platform == Common::kPlatformNES)
			_charsetColor = 0;
		else
			_charsetColor = (byte)_string[0].color;
	} else {
		a = derefActor(getTalkingActor(), "actorTalk(2)");
		_charsetColor = a->_talkColor;
	}
	_charsetBufPos = 0;
	_talkDelay = 0;
	_haveMsg = 0xFF;
	VAR(VAR_HAVE_MSG) = 0xFF;
	if (VAR_CHARCOUNT != 0xFF)
		VAR(VAR_CHARCOUNT) = 0;
	_haveActorSpeechMsg = true;
	displayDialog();
}
```

**Qué hace `_actorToPrintStrFor == 0xFF`** (texto "de sistema", sin actor):
- En `decodeParseString` de v2 solo cambia `_string[0].color` en casos concretos: MM v0 → 14; MM **demo** → 15 si version==2, 1 si version==1. **En MM v2 no-demo no cambia el color** (se queda el que haya).
- En `actorTalk`: no hay actor hablando → `setTalkingActor(0xFF)`, y como `getTalkingActor() > 0x7F`, el color sale de `_string[0].color` (no de `_talkColor` del actor). Sí se pone `VAR_HAVE_MSG = 0xFF`, `VAR_CHARCOUNT = 0` y se llama a `displayDialog()`.

**Significado de los códigos `< 8`** una vez convertidos a `0xFF <c>` (`convertMessageToString`, `string.cpp:1573-1706`):
- `0xFF 1`, `0xFF 2`, `0xFF 3`, `0xFF 8` → se copian tal cual al buffer (los interpreta el renderizador de charset / `displayDialog`).
- `0xFF 4` → `convertIntMessage` (valor de variable), `0xFF 5` → `convertVerbMessage`, `0xFF 6` → `convertNameMessage` (nombre de objeto/actor), `0xFF 7` → `convertStringMessage`; los cuatro leen un **u16 LE** (en v2: el byte leído + 0x00).
- `0xFF 9/10/12/13/14` → se copian con sus 2 bytes de argumento (no los produce `decodeParseString` de v2).
- Código inválido → se ignora (`num -= 2`).
- Los caracteres `@` se descartan (no se copian al buffer) para version < 7.

### 2.3 `script_v2.cpp` — cuerpos completos pedidos

```c
void ScummEngine_v2::o2_actorOps() {
	int act = getVarOrDirectByte(PARAM_1);
	int arg = getVarOrDirectByte(PARAM_2);
	Actor *a;
	int i;

	_opcode = fetchScriptByte();
	if (act == 0 && _opcode == 5) {
		// This case happens in the Zak/MM bootscripts, to set the default talk color (9).
		_string[0].color = arg;
		return;
	}

	a = derefActor(act, "actorOps");

	switch (_opcode) {
	case 1:		// SO_SOUND
		a->_sound[0] = arg;
		break;
	case 2:		// SO_PALETTE
		if (_game.version == 1)
			i = act;
		else
			i = fetchScriptByte();      // <-- v2 lee un byte EXTRA aquí

		a->setPalette(i, arg);
		break;
	case 3:		// SO_ACTOR_NAME
		loadPtrToResource(rtActorName, a->_number, nullptr);   // <-- lee cadena NUL del flujo
		break;
	case 4:		// SO_COSTUME
		a->setActorCostume(arg);
		break;
	case 5:		// SO_TALK_COLOR
		if (_game.id == GID_MANIAC && _game.version == 2 && (_game.features & GF_DEMO) && arg == 1)
			a->_talkColor = 15;
		else
			a->_talkColor = arg;
		break;
	default:
		error("o2_actorOps: opcode %d not yet supported", _opcode);
	}
}

void ScummEngine_v2::o2_verbOps() {
	int verb = fetchScriptByte();
	int slot, state;

	switch (verb) {
	case 0:		// SO_DELETE_VERBS
		slot = getVarOrDirectByte(PARAM_1) + 1;
		assert(0 < slot && slot < _numVerbs);
		killVerb(slot);
		break;

	case 0xFF:	// Verb On/Off
		verb = fetchScriptByte();
		state = fetchScriptByte();
		slot = getVerbSlot(verb, 0);
		_verbs[slot].curmode = state;
		break;

	default: {	// New Verb
		int x = fetchScriptByte() * 8;
		int y = fetchScriptByte() * 8;
		slot = getVarOrDirectByte(PARAM_1) + 1;
		int prep = fetchScriptByte(); // Only used in V1?
		// V1 Maniac verbs are relative to the 'verb area' - under the sentence
		if (_game.platform == Common::kPlatformNES)
			x += 8;
		else if ((_game.id == GID_MANIAC) && (_game.version == 1))
			y += 8;

		VerbSlot *vs;
		assert(0 < slot && slot < _numVerbs);

		vs = &_verbs[slot];
		vs->verbid = verb;
		if (_game.platform == Common::kPlatformNES) {
			vs->color = 1;
			vs->hicolor = 1;
			vs->dimcolor = 1;
		} else if (_game.platform == Common::kPlatformC64) {
			vs->color = 5;
			vs->hicolor = 7;
			vs->dimcolor = 11;
		} else {
			vs->color = (_game.id == GID_MANIAC && (_game.features & GF_DEMO)) ? 13 : 2;
			vs->hicolor = _hiLiteColorVerbArrow;   // 0x0E en v2
			vs->dimcolor = 8;
		}
		vs->type = kTextVerbType;
		vs->charset_nr = _string[0]._default.charset;
		vs->curmode = 1;
		vs->saveid = 0;
		vs->key = 0;
		vs->center = 0;
		vs->imgindex = 0;
		vs->prep = prep;

		vs->curRect.left = vs->origLeft = x;
		vs->curRect.top = y;    /* [workaround italiano omitido] */

		// FIXME: these keyboard map depends on the language of the game.
		{
			static const char keyboard[] = {
					'q','w','e','r','t',
					'a','s','d','f','g',
					'z','x','c','v','b'
					};
			if (1 <= slot && slot <= ARRAYSIZE(keyboard))
				vs->key = keyboard[slot - 1];
		}

		// It follows the verb name
		loadPtrToResource(rtVerb, slot, nullptr);   // <-- lee cadena NUL del flujo
		}
		break;
	}

	// Force redraw of the modified verb slot
	drawVerb(slot, 0, ttsAction);
	verbMouseOver(0);
}

void ScummEngine_v2::o2_doSentence() {
	int a;
	SentenceTab *st;

	a = getVarOrDirectByte(PARAM_1);
	if (a == 0xFC) {
		_sentenceNum = 0;
		stopScript(SENTENCE_SCRIPT);
		return;
	}
	if (a == 0xFB) {
		resetSentence();
		return;
	}

	assert(_sentenceNum < NUM_SENTENCE);
	st = &_sentence[_sentenceNum++];

	st->verb = a;
	st->objectA = getVarOrDirectWord(PARAM_2);
	st->objectB = getVarOrDirectWord(PARAM_3);
	st->preposition = (st->objectB != 0);
	st->freezeCount = 0;

	// Execute or print the sentence
	_opcode = fetchScriptByte();
	switch (_opcode) {
	case 0:
		// Do nothing (besides setting up the sentence above)
		break;
	case 1:
		// Execute the sentence
		_sentenceNum--;

		if (st->verb == 254) {
			ScummEngine::stopObjectScript(st->objectA);
		} else {
			bool isBackgroundScript;
			bool isSpecialVerb;
			if (st->verb != 253 && st->verb != 250) {
				VAR(VAR_ACTIVE_VERB) = st->verb;
				VAR(VAR_ACTIVE_OBJECT1) = st->objectA;
				VAR(VAR_ACTIVE_OBJECT2) = st->objectB;

				isBackgroundScript = false;
				isSpecialVerb = false;
			} else {
				isBackgroundScript = (st->verb == 250);
				isSpecialVerb = true;
				st->verb = 253;
			}

			// Check if an object script for this object is already running. If
			// so, reuse its script slot. (abuse of freezeResistant/recursive)
			int slot = -1;
			ScriptSlot *ss;
			int i;

			ss = vm.slot;
			for (i = 0; i < NUM_SCRIPT_SLOT; i++, ss++) {
				if (st->objectA == ss->number &&
					ss->freezeResistant == isBackgroundScript &&
					ss->recursive == isSpecialVerb &&
					(ss->where == WIO_ROOM || ss->where == WIO_INVENTORY || ss->where == WIO_FLOBJECT)) {
						slot = i;
						break;
				}
			}

			runObjectScript(st->objectA, st->verb, isBackgroundScript, isSpecialVerb, nullptr, slot);
		}
		break;
	case 2:
		// Print the sentence
		_sentenceNum--;

		VAR(VAR_SENTENCE_VERB) = st->verb;
		VAR(VAR_SENTENCE_OBJECT1) = st->objectA;
		VAR(VAR_SENTENCE_OBJECT2) = st->objectB;

		o2_drawSentence();
		break;
	default:
		error("o2_doSentence: unknown subopcode %d", _opcode);
	}
}

void ScummEngine_v2::o2_drawObject() {
	int obj, idx, i;
	ObjectData *od;
	uint16 x, y, w, h;
	int xpos, ypos;

	obj = getVarOrDirectWord(PARAM_1);
	xpos = getVarOrDirectByte(PARAM_2);
	ypos = getVarOrDirectByte(PARAM_3);

	idx = getObjectIndex(obj);
	if (idx == -1)
		return;

	od = &_objs[idx];
	if (xpos != 0xFF) {
		od->walk_x += (xpos * 8) - od->x_pos;
		od->x_pos = xpos * 8;
		od->walk_y += (ypos * 8) - od->y_pos;
		od->y_pos = ypos * 8;
	}
	addObjectToDrawQue(idx);

	x = od->x_pos;
	y = od->y_pos;
	w = od->width;
	h = od->height;

	i = _numLocalObjects;
	while (i--) {
		if (_objs[i].obj_nr && _objs[i].x_pos == x && _objs[i].y_pos == y && _objs[i].width == w && _objs[i].height == h)
			putState(_objs[i].obj_nr, getState(_objs[i].obj_nr) & ~kObjectStateIntrinsic);
	}

	putState(obj, getState(od->obj_nr) | kObjectStateIntrinsic);
}

void ScummEngine_v2::o2_resourceRoutines() {
	const ResType resTypes[] = {
		rtInvalid,
		rtInvalid,
		rtCostume,
		rtRoom,
		rtInvalid,
		rtScript,
		rtSound
	};
	int resid = getVarOrDirectByte(PARAM_1);
	int opcode = fetchScriptByte();

	ResType type = rtInvalid;
	if (0 <= (opcode >> 4) && (opcode >> 4) < (int)ARRAYSIZE(resTypes))
		type = resTypes[opcode >> 4];

	if ((opcode & 0x0f) == 0 || type == rtInvalid)
		return;

	// HACK V2 Maniac Mansion tries to load an invalid sound resource in demo script.
	if (_game.id == GID_MANIAC && _game.version == 2 && currentScriptSlotIs(9) && type == rtSound && resid == 1)
		return;

	if ((opcode & 0x0f) == 1) {
		ensureResourceLoaded(type, resid);
	} else {
		if (opcode & 1)
			_res->lock(type, resid);
		else
			_res->unlock(type, resid);
	}
}

void ScummEngine_v2::o2_loadRoomWithEgo() {
	Actor *a;
	int obj, room, x, y, x2, y2, dir;

	obj = getVarOrDirectWord(PARAM_1);
	room = getVarOrDirectByte(PARAM_2);

	a = derefActor(VAR(VAR_EGO), "o2_loadRoomWithEgo");

	// The original interpreter sets the actors new room X/Y to the last rooms X/Y
	if ((_game.id == GID_MANIAC) && (_game.platform != Common::kPlatformNES)) {
		a->putActor(a->getPos().x, a->getPos().y, room);
	} else {
		a->putActor(0, 0, room);
	}
	_egoPositioned = false;

	x = (int8)fetchScriptByte();
	y = (int8)fetchScriptByte();

	startScene(a->_room, a, obj);

	getObjectXYPos(obj, x2, y2, dir);
	AdjustBoxResult r = a->adjustXYToBeInBox(x2, y2);
	x2 = r.x;
	y2 = r.y;
	a->putActor(x2, y2, _currentRoom);
	a->setDirection(dir + 180);

	camera._dest.x = camera._cur.x = a->getPos().x;
	setCameraAt(a->getPos().x, a->getPos().y);
	setCameraFollows(a);

	_fullRedraw = true;

	resetSentence();

	if (x >= 0 && y >= 0) {
		a->startWalkActor(x, y, -1);
	}
	runScript(5, 0, 0, nullptr);
}

void ScummEngine_v2::o2_cutscene() {
	vm.cutSceneData[0] = _userState | (_userPut ? 16 : 0);
	vm.cutSceneData[1] = (int16)VAR(VAR_CURSORSTATE);
	vm.cutSceneData[2] = _currentRoom;
	vm.cutSceneData[3] = camera._mode;

	VAR(VAR_CURSORSTATE) = 200;

	// Hide inventory, freeze scripts, hide cursor
	setUserState(USERSTATE_SET_IFACE |
		USERSTATE_SET_CURSOR |
		USERSTATE_SET_FREEZE | USERSTATE_FREEZE_ON);

	_sentenceNum = 0;
	stopScript(SENTENCE_SCRIPT);
	resetSentence();

	vm.cutScenePtr[0] = 0;
}

void ScummEngine_v2::o2_endCutscene() {
	vm.cutSceneStackPointer = 0;

	VAR(VAR_OVERRIDE) = 0;
	vm.cutSceneScript[0] = 0;
	vm.cutScenePtr[0] = 0;

	VAR(VAR_CURSORSTATE) = vm.cutSceneData[1];

	// Reset user state to values before cutscene
	setUserState(vm.cutSceneData[0] | USERSTATE_SET_IFACE | USERSTATE_SET_CURSOR | USERSTATE_SET_FREEZE);

	if (_game.id == GID_MANIAC && _game.version < 2 && _game.platform != Common::kPlatformNES) {
		camera._mode = (byte) vm.cutSceneData[3];
		if (camera._mode == kFollowActorCameraMode) {
			actorFollowCamera(VAR(VAR_EGO));
		} else if (vm.cutSceneData[2] != _currentRoom) {
			startScene(vm.cutSceneData[2], nullptr, 0);
		}
	} else {
		actorFollowCamera(VAR(VAR_EGO));      // <-- MM v2 SIEMPRE por esta rama
	}
}

void ScummEngine_v2::o2_beginOverride() {
	vm.cutScenePtr[0] = _scriptPointer - _scriptOrgPointer;
	vm.cutSceneScript[0] = _currentScript;

	// Skip the jump instruction following the override instruction
	fetchScriptByte();
	ScummEngine::fetchScriptWord();
}

void ScummEngine_v2::o2_lights() {
	int a, b, c;

	a = getVarOrDirectByte(PARAM_1);
	b = fetchScriptByte();
	c = fetchScriptByte();

	if (c == 0) {
		if (_game.id == GID_MANIAC && _game.version == 1 && !(_game.platform == Common::kPlatformNES)) {
			// Convert older light mode values into equivalent values of later games.
			if (a == 2)
				VAR(VAR_CURRENT_LIGHTS) = 11;
			else if (a == 1)
				VAR(VAR_CURRENT_LIGHTS) = 4;
			else
				VAR(VAR_CURRENT_LIGHTS) = 0;
		} else
			VAR(VAR_CURRENT_LIGHTS) = a;      // <-- MM v2: asignación directa
	} else if (c == 1) {
		_flashlight.xStrips = a;
		_flashlight.yStrips = b;
	}
	_fullRedraw = true;
}

void ScummEngine_v2::o2_roomOps() {
	int a = getVarOrDirectByte(PARAM_1);
	int b = getVarOrDirectByte(PARAM_2);

	_opcode = fetchScriptByte();
	switch (_opcode & 0x1F) {
	case 1:			// SO_ROOM_SCROLL
		a *= 8;
		b *= 8;
		if (a < (_screenWidth / 2))
			a = (_screenWidth / 2);
		if (b < (_screenWidth / 2))
			b = (_screenWidth / 2);
		if (a > _roomWidth - (_screenWidth / 2))
			a = _roomWidth - (_screenWidth / 2);
		if (b > _roomWidth - (_screenWidth / 2))
			b = _roomWidth - (_screenWidth / 2);
		VAR(VAR_CAMERA_MIN_X) = a;
		VAR(VAR_CAMERA_MAX_X) = b;
		break;
	case 2:			// SO_ROOM_COLOR
		if (_game.version == 1) {
			// V1 zak needs to know when room color is changed
			_roomPalette[0] = 255;
			_roomPalette[1] = a;
			_roomPalette[2] = b;
		} else {
			_roomPalette[b] = a;      // <-- MM v2
		}
		_fullRedraw = true;
		break;
	default:
		break;
	}
}

void ScummEngine_v2::o2_delay() {
	int delay = fetchScriptByte();
	delay |= fetchScriptByte() << 8;
	delay |= fetchScriptByte() << 16;
	delay = 0xFFFFFF - delay;

	assert(_currentScript != 0xFF);
	vm.slot[_currentScript].delay = delay;
	vm.slot[_currentScript].status = ssPaused;
	o5_breakHere();
}

void ScummEngine_v2::o2_waitForActor() {
	Actor *a = derefActor(getVarOrDirectByte(PARAM_1), "o2_waitForActor");
	if (a->_moving) {
		_scriptPointer -= 2;
		o5_breakHere();
	}
}

void ScummEngine_v2::o2_waitForMessage() {
	if (VAR(VAR_HAVE_MSG)) {
		_scriptPointer--;
		o5_breakHere();
	}
}

void ScummEngine_v2::o2_waitForSentence() {
	if (!_sentenceNum && !isScriptInUse(SENTENCE_SCRIPT))
		return;

	_scriptPointer--;
	o5_breakHere();
}

void ScummEngine_v2::o2_pickupObject() {
	int obj = getVarOrDirectWord(PARAM_1);

	if (obj < 1) {
		error("pickupObject received invalid index %d (script %d)", obj, vm.slot[_currentScript].number);
	}

	if (getObjectIndex(obj) == -1)
		return;

	// Don't take an object twice
	if (whereIsObject(obj) == WIO_INVENTORY)
		return;

	addObjectToInventory(obj, _roomResource);
	markObjectRectAsDirty(obj);
	putOwner(obj, VAR(VAR_EGO));
	putState(obj, getState(obj) | kObjectStateIntrinsic | kObjectStateUntouchable);
	clearDrawObjectQueue();

	runInventoryScript(1);
	if (_game.platform == Common::kPlatformNES)
		_sound->triggerSound(51);
}

void ScummEngine_v2::o2_cursorCommand() {// TODO: Define the magic numbers
	uint16 cmd = getVarOrDirectWord(PARAM_1);
	byte state = cmd >> 8;

	if (cmd & 0xFF) {
		VAR(VAR_CURSORSTATE) = cmd & 0xFF;
	}

	setUserState(state);
}

void ScummEngine_v2::setUserState(byte state) {
	if (state & USERSTATE_SET_IFACE) {			// Userface
		if (_game.platform == Common::kPlatformNES)
			_userState = (_userState & ~USERSTATE_IFACE_ALL) | (state & USERSTATE_IFACE_ALL);
		else
			_userState = state & USERSTATE_IFACE_ALL;      // <-- DOS: reemplazo total
	}

	if (state & USERSTATE_SET_FREEZE) {		// Freeze
		if (state & USERSTATE_FREEZE_ON)
			freezeScripts(0);
		else
			unfreezeScripts();
	}

	if (state & USERSTATE_SET_CURSOR) {			// Cursor Show/Hide
		if (_game.platform == Common::kPlatformNES)
			_userState = (_userState & ~USERSTATE_CURSOR_ON) | (state & USERSTATE_CURSOR_ON);
		if (state & USERSTATE_CURSOR_ON) {
			_userPut = 1;
			_cursor.state = 1;
		} else {
			_userPut = 0;
			_cursor.state = 0;
		}
	}

	// Hide all verbs and inventory
	Common::Rect rect;
	rect.top = _virtscr[kVerbVirtScreen].topline;
	rect.bottom = _virtscr[kVerbVirtScreen].topline + 8 * 88;
	rect.right = _virtscr[kVerbVirtScreen].w - 1;
	if (_game.platform == Common::kPlatformNES) {
		rect.left = 16;
	} else {
		rect.left = 0;
	}
	restoreBackground(rect);

	// Draw all verbs and inventory
	redrawVerbs();
	runInventoryScriptEx(1);
}

void ScummEngine_v2::o2_putActorInRoom() {
	Actor *a;
	int act = getVarOrDirectByte(PARAM_1);
	int room = getVarOrDirectByte(PARAM_2);

	a = derefActor(act, "o2_putActorInRoom");

	a->_room = room;
	if (!room) {
		if (_game.id == GID_MANIAC && _game.version <= 1 && _game.platform != Common::kPlatformNES)
			a->setFacing(180);       // <-- NO aplica a MM v2

		a->putActor(0, 0, 0);
	}
	/* [workaround Zak omitido] */
}

void ScummEngine_v2::o2_drawSentence() {
	drawSentence();
}

void ScummEngine_v2::resetSentence() {
	VAR(VAR_SENTENCE_VERB) = VAR(VAR_BACKUP_VERB);
	VAR(VAR_SENTENCE_OBJECT1) = 0;
	VAR(VAR_SENTENCE_OBJECT2) = 0;
	VAR(VAR_SENTENCE_PREPOSITION) = 0;
}

void ScummEngine_v2::runInventoryScript(int) {
	redrawV2Inventory();
}

void ScummEngine_v2::runInventoryScriptEx(int) {
	redrawV2Inventory();
	if (_game.version > 0)
		drawSentence();
}

void ScummEngine_v2::drawPreposition(int index) {
		const char *prepositions[][5] = {
			{ " ", " in", " with", " on", " to" },   // English
			{ " ", " mit", " mit", " mit", " zu" },  // German
			{ " ", " dans", " avec", " sur", " <" }, // French
			{ " ", " in", " con", " su", " a" },     // Italian
			{ " ", " en", " con", " en", " a" },     // Spanish
			{ " ", " \x7f", " \x7f", " na", " \x7f" },// Russian
			{ " ", " B", " SN", " SM", " M" },       // Hebrew
			{ " ", " en", " amb", " en", " a" },     // Catalan
			};
		int lang = 0; /* inglés por defecto (resto de idiomas omitido) */

		if (_game.platform == Common::kPlatformNES) {
			_sentenceBuf += (const char *)(getResourceAddress(rtCostume, 78) + VAR(VAR_SENTENCE_PREPOSITION) * 8 + 2);
		} else
			_sentenceBuf += prepositions[lang][index];
}

void ScummEngine_v2::stopScriptCommon(int script) {
	/* [workarounds MM omitidos: bugs #4112 y #1529] */

	if (script == 0)
		script = vm.slot[_currentScript].number;

	if (_currentScript != 0 && vm.slot[_currentScript].number == script)
		stopObjectCode();
	else
		stopScript(script);
}
```

### 2.4 Otros `o2_*` con lecturas no triviales (transcritos)

```c
void ScummEngine_v2::o2_setBitVar() {
	int var = fetchScriptWord();
	byte a = getVarOrDirectByte(PARAM_1);

	int bit_var = var + a;
	int bit_offset = bit_var & 0x0f;
	bit_var >>= 4;

	if (getVarOrDirectByte(PARAM_2))
		_scummVars[bit_var] |= (1 << bit_offset);
	else
		_scummVars[bit_var] &= ~(1 << bit_offset);
}

void ScummEngine_v2::o2_getBitVar() {
	getResultPos();
	int var = fetchScriptWord();
	byte a = getVarOrDirectByte(PARAM_1);

	int bit_var = var + a;
	int bit_offset = bit_var & 0x0f;
	bit_var >>= 4;

	setResult((_scummVars[bit_var] & (1 << bit_offset)) ? 1 : 0);
}

void ScummEngine_v2::o2_ifClassOfIs() {
	int obj = getVarOrDirectWord(PARAM_1);
	int clsop = getVarOrDirectByte(PARAM_2);

	byte *obcd = getOBCDFromObject(obj);

	if (obcd == nullptr) {
		o5_jumpRelative();
		return;
	}

	byte cls = *(obcd + 6);
	jumpRelative((cls & clsop) == clsop);
}

void ScummEngine_v2::o2_setObjPreposition() {
	int obj = getVarOrDirectWord(PARAM_1);
	int unk = fetchScriptByte();

	if (_game.platform == Common::kPlatformNES)
		return;

	if (whereIsObject(obj) != WIO_NOT_FOUND) {
		byte *ptr = getOBCDFromObject(obj) + 12;
		*ptr &= 0x1F;
		*ptr |= unk << 5;
	}
}

void ScummEngine_v2::o2_getObjPreposition() {
	getResultPos();
	int obj = getVarOrDirectWord(PARAM_1);

	if (whereIsObject(obj) != WIO_NOT_FOUND) {
		byte *ptr = getOBCDFromObject(obj) + 12;
		setResult(*ptr >> 5);
	} else {
		setResult(0xFF);
	}
}

void ScummEngine_v2::o2_actorFromPos() {
	int x, y;
	getResultPos();
	x = getVarOrDirectByte(PARAM_1) * V12_X_MULTIPLIER;
	y = getVarOrDirectByte(PARAM_2) * V12_Y_MULTIPLIER;
	setResult(getActorFromPos(x, y));
}

void ScummEngine_v2::o2_findObject() {
	int obj;
	getResultPos();
	int x = getVarOrDirectByte(PARAM_1) * V12_X_MULTIPLIER;
	int y = getVarOrDirectByte(PARAM_2) * V12_Y_MULTIPLIER;
	obj = findObject(x, y);
	/* [rama NES omitida] */
	setResult(obj);
}

void ScummEngine_v2::o2_walkActorTo() {
	int x, y;
	Actor *a;

	int act = getVarOrDirectByte(PARAM_1);
	/* [workaround Zak omitido] */
	a = derefActor(act, "o2_walkActorTo");

	x = getVarOrDirectByte(PARAM_2);
	y = getVarOrDirectByte(PARAM_3);

	a->startWalkActor(x, y, -1);
}

void ScummEngine_v2::o2_putActor() {
	int act = getVarOrDirectByte(PARAM_1);
	int x, y;
	Actor *a;

	a = derefActor(act, "o2_putActor");
	x = getVarOrDirectByte(PARAM_2);
	y = getVarOrDirectByte(PARAM_3);

	a->putActor(x, y);
}

void ScummEngine_v2::o2_putActorAtObject() {
	int obj, x, y;
	Actor *a;

	a = derefActor(getVarOrDirectByte(PARAM_1), "o2_putActorAtObject");
	obj = getVarOrDirectWord(PARAM_2);
	if (whereIsObject(obj) != WIO_NOT_FOUND) {
		getObjectXYPos(obj, x, y);
		AdjustBoxResult r = a->adjustXYToBeInBox(x, y);
		x = r.x;
		y = r.y;
	} else {
		x = 30;
		y = 60;
	}

	a->putActor(x, y);
}

void ScummEngine_v2::o2_walkActorToObject() {
	int actor = getVarOrDirectByte(PARAM_1);
	int obj = getVarOrDirectWord(PARAM_2);
	if (whereIsObject(obj) != WIO_NOT_FOUND) {
		walkActorToObject(actor, obj);
	}
}

void ScummEngine_v2::o2_setActorElevation() {
	int act = getVarOrDirectByte(PARAM_1);
	int elevation = (int8)getVarOrDirectByte(PARAM_2);

	Actor *a = derefActor(act, "o2_setActorElevation");
	a->setElevation(elevation);
}

void ScummEngine_v2::o2_getActorX() {
	int a;
	getResultPos();

	a = getVarOrDirectByte(PARAM_1);
	setResult(getObjX(actorToObj(a)));
}

void ScummEngine_v2::o2_getActorY() {
	int a;
	getResultPos();

	a = getVarOrDirectByte(PARAM_1);
	setResult(getObjY(actorToObj(a)));
}

void ScummEngine_v2::o2_getActorWalkBox() {
	Actor *a;
	getResultPos();
	a = derefActor(getVarOrDirectByte(PARAM_1), "o2_getActorWalkbox");
	setResult(a->isInCurrentRoom() ? a->_walkbox: 0xFF);
}

void ScummEngine_v2::o2_isGreater() {
	uint16 a = getVar();
	uint16 b = getVarOrDirectWord(PARAM_1);
	jumpRelative(b > a);
}

void ScummEngine_v2::o2_isGreaterEqual() {
	uint16 a = getVar();
	uint16 b = getVarOrDirectWord(PARAM_1);
	jumpRelative(b >= a);
}

void ScummEngine_v2::o2_isLess() {
	uint16 a = getVar();
	uint16 b = getVarOrDirectWord(PARAM_1);
	jumpRelative(b < a);
}

void ScummEngine_v2::o2_isLessEqual() {
	uint16 a = getVar();
	uint16 b = getVarOrDirectWord(PARAM_1);
	jumpRelative(b <= a);
}

void ScummEngine_v2::o2_add() {
	int a;
	getResultPos();
	a = getVarOrDirectWord(PARAM_1);
	_scummVars[_resultVarNumber] += a;
}

void ScummEngine_v2::o2_subtract() {
	int a;
	getResultPos();
	a = getVarOrDirectWord(PARAM_1);
	_scummVars[_resultVarNumber] -= a;
}

void ScummEngine_v2::o2_addIndirect() {
	int a;
	getResultPosIndirect();
	a = getVarOrDirectWord(PARAM_1);
	_scummVars[_resultVarNumber] += a;
}

void ScummEngine_v2::o2_subIndirect() {
	int a;
	getResultPosIndirect();
	a = getVarOrDirectWord(PARAM_1);
	_scummVars[_resultVarNumber] -= a;
}

void ScummEngine_v2::o2_assignVarWordIndirect() {
	getResultPosIndirect();
	setResult(getVarOrDirectWord(PARAM_1));
}

void ScummEngine_v2::o2_assignVarByte() {
	getResultPos();
	setResult(fetchScriptByte());
}

void ScummEngine_v2::o2_setOwnerOf() {
	int obj, owner;

	obj = getVarOrDirectWord(PARAM_1);
	owner = getVarOrDirectByte(PARAM_2);

	setOwnerOf(obj, owner);
}

void ScummEngine_v2::o2_setCameraAt() {
	setCameraAtEx(getVarOrDirectByte(PARAM_1) * V12_X_MULTIPLIER);
}

void ScummEngine_v2::o2_panCameraTo() {
	panCameraTo(getVarOrDirectByte(PARAM_1) * V12_X_MULTIPLIER, 0);
}

void ScummEngine_v2::o2_chainScript() {
	int script = getVarOrDirectByte(PARAM_1);
	stopScript(vm.slot[_currentScript].number);
	_currentScript = 0xFF;
	runScript(script, 0, 0, nullptr);
}

void ScummEngine_v2::o2_stopScript() {
	stopScriptCommon(getVarOrDirectByte(PARAM_1));
}

void ScummEngine_v2::o2_restart() {
	restart();
}

void ScummEngine_v2::o2_dummy() {
	// Opcode 0xEE is used in maniac and zak but has no purpose
	if (_opcode != 0xEE)
		warning("o2_dummy invoked (opcode %d)", _opcode);
}

void ScummEngine_v2::o2_switchCostumeSet() {
	// NES version of maniac uses this to switch between the two
	// groups of costumes it has
	if (_game.platform == Common::kPlatformNES)
		NES_loadCostumeSet(fetchScriptByte());
	else if (_game.platform == Common::kPlatformC64)
		fetchScriptByte();
	else
		o2_dummy();          // <-- MM DOS v2: NO consume byte
}

// estados de objeto
int  ScummEngine_v2::getActiveObject() { return getVarOrDirectWord(PARAM_1); }
void ScummEngine_v2::setStateCommon(byte type)   { int obj = getActiveObject(); putState(obj, getState(obj) | type); }
void ScummEngine_v2::clearStateCommon(byte type) { int obj = getActiveObject(); putState(obj, getState(obj) & ~type); }
void ScummEngine_v2::ifStateZeroCommon(byte type)    { int obj = getActiveObject(); jumpRelative((getState(obj) & type) != 0); }
void ScummEngine_v2::ifStateNotZeroCommon(byte type) { int obj = getActiveObject(); jumpRelative((getState(obj) & type) == 0); }
```

### 2.5 `drawSentence` de v2 (`string.cpp:926`, sin ramas NES/C64 ni TTS)

```c
void ScummEngine_v2::drawSentence() {
	Common::Rect sentenceline;
	const byte *temp;
	int slot = getVerbSlot(VAR(VAR_SENTENCE_VERB), 0);

	if (!(_userState & USERSTATE_IFACE_SENTENCE))
		return;

	if (getResourceAddress(rtVerb, slot))
		_sentenceBuf = (char *)getResourceAddress(rtVerb, slot);
	else
		return;

	if (VAR(VAR_SENTENCE_OBJECT1) > 0) {
		temp = getObjOrActorName(VAR(VAR_SENTENCE_OBJECT1));
		if (temp) {
			_sentenceBuf += " ";
			_sentenceBuf += (const char *)temp;
		}
		/* [rama V1 de cálculo de preposición: NO aplica a v2] */
	}

	if (0 < VAR(VAR_SENTENCE_PREPOSITION) && VAR(VAR_SENTENCE_PREPOSITION) <= 4) {
		drawPreposition(VAR(VAR_SENTENCE_PREPOSITION));
	}

	if (VAR(VAR_SENTENCE_OBJECT2) > 0) {
		temp = getObjOrActorName(VAR(VAR_SENTENCE_OBJECT2));
		if (temp) {
			_sentenceBuf += " ";
			_sentenceBuf += (const char *)temp;
		}
	}

	_string[2].charset = 1;
	_string[2].ypos = _virtscr[kVerbVirtScreen].topline;
	_string[2].xpos = 0;
	_string[2].right = _virtscr[kVerbVirtScreen].w - 1;
	_string[2].color = 13;          // DOS

	byte string[80];
	const char *ptr = _sentenceBuf.c_str();
	int i = 0, len = 0;

	// Maximum length of printable characters
	int maxChars = 40;              // DOS
	while (*ptr) {
		if (*ptr != '@')
			len++;
		if (len > maxChars) {
			break;
		}
		string[i++] = *ptr++;
	}
	string[i] = 0;
	/* ... resto: dibujo en la banda de la sentence line (no leído íntegro) */
}
```

### 2.6 Lectura de cadenas desde el flujo (`loadPtrToResource`, `resource.cpp:1217`)

```c
len = resStrLen(source) + 1;      // source == nullptr → usa _scriptPointer
...
if (!source) {
	refreshScriptPointer();
	memcpy(alloced, _scriptPointer, originalLen);
	_scriptPointer += originalLen;      // <-- avanza el PC del script
}
```

`resStrLen` (`script.cpp:1555`): recorre hasta el `0x00`; en versiones ≤7 (v2 incluida, `heversion==0 ≤ 71`), si encuentra `0xFF` consume **un byte extra** (el código) y lo cuenta. Los 2 bytes de argumento de los códigos 4–7 **no** se saltan aquí (a diferencia de v8).

---

## 3. Constantes exactas

### Estado de objeto (`object.h:58-61`)
```c
kObjectStatePickupable  = 1,
kObjectStateUntouchable = 2,
kObjectStateLocked      = 4,
kObjectStateIntrinsic   = 8   // "Some kind of general ON/OFF property for an object"
```
**No existe `kObjectStateUnpickupable`** en ScummVM: "unpickupable" es `putState(obj, getState(obj) & ~kObjectStatePickupable)` (`script_v2.cpp:559`). Lo mismo con "untouchable/unlocked".

### Propietario de objeto
```c
OF_OWNER_MASK = 0x0F   // resource.h:36
OF_STATE_SHL  = 4      // resource.h:39
OF_OWNER_ROOM = 0      // scumm.h:1236 (valor por defecto del miembro)
```
**En tiempo de ejecución v2 vale `0x0F`**, no 0: `scumm.cpp:1771-1774` → `if (_game.version >= 7) OF_OWNER_ROOM = 0xFF; else OF_OWNER_ROOM = 0x0F;`. Los objetos globales se leen como `owner = byte & 0x0F`, `state = byte >> 4` (`resource_v2.cpp:160-164`).

### `USERSTATE_*` (`scumm.h:226-236`)
```c
USERSTATE_SET_FREEZE      = 0x01,
USERSTATE_SET_CURSOR      = 0x02,
USERSTATE_SET_IFACE       = 0x04,
USERSTATE_FREEZE_ON       = 0x08,  // solo si SET_FREEZE
USERSTATE_CURSOR_ON       = 0x10,  // solo si SET_CURSOR
USERSTATE_IFACE_SENTENCE  = 0x20,  // solo si SET_IFACE
USERSTATE_IFACE_INVENTORY = 0x40,
USERSTATE_IFACE_VERBS     = 0x80
#define USERSTATE_IFACE_ALL (USERSTATE_IFACE_SENTENCE | USERSTATE_IFACE_INVENTORY | USERSTATE_IFACE_VERBS)
```
En DOS (no NES), `setUserState` **reemplaza** `_userState` por `state & USERSTATE_IFACE_ALL` (no hace OR incremental).

### Scripts / VM
```c
#define SENTENCE_SCRIPT 2          // script_v2.cpp:362
kScriptNumEXCD = 10001            // script.h:121
kScriptNumENCD = 10002            // script.h:122
NUM_SCRIPT_SLOT = 80              // script.h:75
NUM_SCRIPT_LOCAL = 25             // script.h:76
NUM_SENTENCE = 6                  // scumm.h:113
kMaxCutsceneNum = 5               // script.h:111
kMaxScriptNesting = 15            // script.h:116
kMaxScriptNestingHE = 40          // script.h:117
ssDead=0, ssPaused=1, ssRunning=2 // script.h:81-83
V12_X_MULTIPLIER = 8              // actor.h:42
V12_Y_MULTIPLIER = 2              // actor.h:43
```

### Contadores de recursos para Maniac Mansion V2

Cadena de herencia: `ScummEngine_v2 : ScummEngine_v3old : ScummEngine_v3 : ScummEngine_v4 : ScummEngine_v5` (`scumm_v2.h:32`, `scumm_v3.h:32,58`, `scumm_v4.h:32`). **Ninguna clase ≤v3 redefine `readMAXS`**, así que v2 usa **`ScummEngine_v4::readMAXS`** con valores fijos (`resource_v4.cpp:221-239`), llamado desde `ScummEngine_v2::readEnhancedIndexFile()` / `readClassicIndexFile()` (`resource_v2.cpp:81,144`):

```c
_numVariables     = 800;
_numBitVariables  = 4096;
_numLocalObjects  = 200;
_numArray         = 50;
_numVerbs         = 100;
_numNewNames      = 50;
_numCharsets      = 9;
_numInventory     = 80;
_numGlobalScripts = 200;
_numFlObject      = 50;
```
`_numActors = 25` para `GID_MANIAC` (`scumm.cpp:1762-1763`, cualquier versión). MM V2 (magic `0x0100`) usa `readEnhancedIndexFile`: `_numGlobalObjects`, `_numRooms`, `_numCostumes`, `_numScripts`, `_numSounds` se leen del índice (`resource_v2.cpp:129-153`); para MM v1 el camino clásico fija `_numGlobalObjects=800, _numRooms=55, _numCostumes=35, _numScripts=200, _numSounds=100`.

### Variables de script de v2 (`vars.cpp:125-162`)
```
VAR_EGO=0, VAR_CAMERA_POS_X=2, VAR_HAVE_MSG=3, VAR_ROOM=4, VAR_OVERRIDE=5,
VAR_MACHINE_SPEED=6, VAR_CHARCOUNT=7, VAR_ACTIVE_VERB=8, VAR_ACTIVE_OBJECT1=9,
VAR_ACTIVE_OBJECT2=10, VAR_NUM_ACTOR=11, VAR_CURRENT_LIGHTS=12, VAR_CURRENTDRIVE=13,
VAR_MUSIC_TIMER=17, VAR_VERB_ALLOWED=18, VAR_ACTOR_RANGE_MIN=19, VAR_ACTOR_RANGE_MAX=20,
VAR_CURSORSTATE=21, VAR_CAMERA_MIN_X=23, VAR_CAMERA_MAX_X=24, VAR_TIMER_NEXT=25,
VAR_SENTENCE_VERB=26, VAR_SENTENCE_OBJECT1=27, VAR_SENTENCE_OBJECT2=28,
VAR_SENTENCE_PREPOSITION=29, VAR_VIRT_MOUSE_X=30, VAR_VIRT_MOUSE_Y=31,
VAR_CLICK_AREA=32, VAR_CLICK_VERB=33, VAR_CLICK_OBJECT=35, VAR_ROOM_RESOURCE=36,
VAR_LAST_SOUND=37, VAR_BACKUP_VERB=38, VAR_KEYPRESS=39, VAR_CUTSCENEEXIT_KEY=40,
VAR_TALK_ACTOR=41
```
(Las variables 14, 15 y 16 son las **indirectas** en `readVar`; 21 y 22 no están asignadas.)

### Preposiciones (`drawPreposition`, inglés)
Índice 0..4 → `" "`, `" in"`, `" with"`, `" on"`, `" to"`. Se usan solo si `0 < VAR_SENTENCE_PREPOSITION <= 4`.

### Textos por defecto de los verbos
**No hay textos de verbos por defecto en el motor para v2**: el nombre de cada verbo se carga de un recurso `rtVerb` mediante `loadPtrToResource(rtVerb, slot, nullptr)` en `o2_verbOps`, y `drawSentence` lo obtiene con `getResourceAddress(rtVerb, slot)` (si no existe, `drawSentence` retorna sin dibujar). Lo único hardcodeado en el motor son las **preposiciones** (tabla anterior) y el mapa de teclado `q w e r t / a s d f g / z x c v b` por slot.

### Conversión de direcciones (`util.cpp:41-58`)
```c
int newDirToOldDir(int dir) {
	if (dir >= 71 && dir <= 109)  return 1;
	if (dir >= 109 && dir <= 251) return 2;
	if (dir >= 251 && dir <= 289) return 0;
	return 3;
}
int oldDirToNewDir(int
</task_output>