#!/usr/bin/env python3
"""
Decodificador de los ficheros .LFL de Maniac Mansion (SCUMM v1, version DOS).

Formato (verificado sobre los 54 ficheros de gamedata/):

  * Todo el contenido va XOR 0xFF byte a byte.
  * Cada fichero de sala NN.LFL (01..53) es una concatenacion de recursos:
        [uint16 LE longitud][longitud-2 bytes de datos]
    La longitud INCLUYE los 2 bytes del campo. Un valor 0xFFFF es relleno
    (se consume solo el campo de longitud y se continua).
    El recorrido encaja exactamente hasta EOF en los 53 ficheros.
  * 00.LFL es el indice, formato "enhanced" de SCUMM v2 (magic 0x0100):
        uint16 magic            = 0x0100
        uint16 numGlobalObjects
        numGlobalObjects bytes  flags de objeto (nibble alto = estado,
                                             nibble bajo = propietario)
        byte   numRooms   + numRooms   bytes (sala) + numRooms   x uint16 offset
        byte   numCostumes+ numCostumes bytes       + numCostumes x uint16 offset
        byte   numScripts + numScripts  bytes       + numScripts  x uint16 offset
        byte   numSounds  + numSounds   bytes       + numSounds   x uint16 offset
    En la tabla de salas el numero de sala es implicito (indice), por lo que
    los numRooms bytes de sala se ignoran. Offset 0xFFFF = recurso inexistente.
    En las demas tablas, sala = 0 significa "en la sala actual".

Uso:
    python3 tools/lfl_decode.py [dir_gamedata] [dir_salida]
Por defecto: gamedata -> decomp/lfl
"""

import json
import os
import struct
import sys

ENC = 0xFF
MAGIC_ENHANCED = 0x0100


def decode_file(path):
    with open(path, "rb") as f:
        raw = f.read()
    return bytes(b ^ ENC for b in raw)


def walk_resources(data):
    """Devuelve [(offset, longitud, datos)] recorriendo la cadena hasta EOF."""
    out = []
    pos = 0
    size = len(data)
    while pos + 2 <= size:
        ln = struct.unpack_from("<H", data, pos)[0]
        start = pos
        pos += 2
        if ln == 0xFFFF:          # relleno
            continue
        if ln < 2 or pos + ln - 2 > size:
            raise ValueError("cadena rota en offset %d (longitud %d, tamano %d)"
                             % (start, ln, size))
        out.append((start, ln, data[pos:pos + ln - 2]))
        pos += ln - 2
    if pos != size:
        raise ValueError("la cadena no acaba en EOF (%d de %d)" % (pos, size))
    return out


def parse_index(data):
    """Parsea 00.LFL (formato enhanced). Devuelve un diccionario."""
    if len(data) < 4:
        raise ValueError("indice demasiado corto")
    magic = struct.unpack_from("<H", data, 0)[0]
    if magic != MAGIC_ENHANCED:
        raise ValueError("magic 0x%04X no soportado (se esperaba 0x%04X)"
                         % (magic, MAGIC_ENHANCED))

    p = 2
    num_objects = struct.unpack_from("<H", data, p)[0]
    p += 2
    object_flags = list(data[p:p + num_objects])
    p += num_objects

    tables = {}
    for name in ("room", "costume", "script", "sound"):
        num = data[p]
        p += 1
        if name == "room":
            rooms = list(range(num))          # implicito
        else:
            rooms = list(data[p:p + num])
        p += num
        offsets = list(struct.unpack_from("<%dH" % num, data, p))
        p += 2 * num
        tables[name] = (rooms, offsets)

    if p != len(data):
        raise ValueError("el indice no acaba en EOF (%d de %d)" % (p, len(data)))

    return {
        "magic": magic,
        "numGlobalObjects": num_objects,
        "objectFlags": object_flags,
        "numRooms": len(tables["room"][0]),
        "numCostumes": len(tables["costume"][0]),
        "numScripts": len(tables["script"][0]),
        "numSounds": len(tables["sound"][0]),
        "tables": tables,
    }


def main():
    gamedata = sys.argv[1] if len(sys.argv) > 1 else "gamedata"
    outdir = sys.argv[2] if len(sys.argv) > 2 else "decomp/lfl"

    decoded_dir = os.path.join(outdir, "decoded")
    os.makedirs(decoded_dir, exist_ok=True)

    # 1) Indice
    idx_data = decode_file(os.path.join(gamedata, "00.LFL"))
    idx = parse_index(idx_data)
    with open(os.path.join(decoded_dir, "00.LFL"), "wb") as f:
        f.write(idx_data)

    # 2) Salas
    room_files = sorted(n for n in os.listdir(gamedata)
                        if n.upper().endswith(".LFL") and n != "00.LFL")
    resources = {}          # sala -> {offset: (longitud, datos)}
    starts = {}             # sala -> set de offsets de recurso
    for name in room_files:
        room = int(name[:2])
        data = decode_file(os.path.join(gamedata, name))
        with open(os.path.join(decoded_dir, name), "wb") as f:
            f.write(data)
        res = walk_resources(data)
        resources[room] = {o: (ln, d) for o, ln, d in res}
        starts[room] = set(resources[room])

    # 3) Manifiesto
    manifest = {
        "formato": "SCUMM v1 (DOS) - LFL XOR 0xFF, recursos [uint16 LE len][datos]",
        "magic": "0x%04X" % idx["magic"],
        "numGlobalObjects": idx["numGlobalObjects"],
        "numRooms": idx["numRooms"],
        "numCostumes": idx["numCostumes"],
        "numScripts": idx["numScripts"],
        "numSounds": idx["numSounds"],
        "objetos": [
            {"id": i, "estado": b >> 4, "propietario": b & 0x0F}
            for i, b in enumerate(idx["objectFlags"])
        ],
        "salas": [],
        "disfraces": [],
        "guiones": [],
        "sonidos": [],
    }

    unresolved = []
    for kind, key in (("room", "salas"), ("costume", "disfraces"),
                      ("script", "guiones"), ("sound", "sonidos")):
        rooms, offsets = idx["tables"][kind]
        for i, (r, o) in enumerate(zip(rooms, offsets)):
            entry = {"id": i, "sala": r, "offset": o}
            if o == 0xFFFF:
                entry["estado"] = "inexistente"
            elif r == 0:
                entry["estado"] = "sala-actual"
                unresolved.append((kind, i, r, o))
            elif r in resources and o in resources[r]:
                ln, _ = resources[r][o]
                entry["estado"] = "ok"
                entry["longitud"] = ln
                entry["fichero"] = "%02d.LFL" % r
            else:
                entry["estado"] = "no-resuelto"
                unresolved.append((kind, i, r, o))
            manifest[key].append(entry)

    manifest["resumen"] = {
        "ficherosSala": len(room_files),
        "recursosEnSalas": sum(len(v) for v in resources.values()),
        "entradasNoResueltas": len(unresolved),
    }

    with open(os.path.join(outdir, "index.json"), "w") as f:
        json.dump(manifest, f, indent=1, ensure_ascii=False)

    print("magic              0x%04X (enhanced)" % idx["magic"])
    print("objetos globales   %d" % idx["numGlobalObjects"])
    print("salas              %d" % idx["numRooms"])
    print("disfraces          %d" % idx["numCostumes"])
    print("guiones            %d" % idx["numScripts"])
    print("sonidos            %d" % idx["numSounds"])
    print("ficheros de sala   %d" % len(room_files))
    print("recursos en salas  %d" % manifest["resumen"]["recursosEnSalas"])
    print("entradas sin resolver %d" % len(unresolved))
    for kind, i, r, o in unresolved:
        print("   %-8s #%3d sala=%3d offset=%6d" % (kind, i, r, o))
    print()
    print("escrito: %s" % outdir)


if __name__ == "__main__":
    main()
