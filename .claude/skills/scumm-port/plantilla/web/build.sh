#!/usr/bin/env bash
# Genera dist/ con todo lo necesario para publicar en GitHub Pages: la
# plantilla web del motor (scumm-rs), game.js, el modulo WASM y los datos.
set -euo pipefail
cd "$(dirname "$0")"

cargo build --target wasm32-unknown-unknown --release

# Plantilla web: va dentro del crate scumm-v2, en la copia que use cargo.
engine=$(cargo metadata --format-version 1 | python3 -c '
import json, os, sys
pkgs = json.load(sys.stdin)["packages"]
print(os.path.dirname(next(p["manifest_path"] for p in pkgs if p["name"] == "scumm-v2")))')

rm -rf dist
mkdir -p dist
cp "$engine"/web/index.html "$engine"/web/main.js "$engine"/web/crt.js "$engine"/web/sw.js dist/
# App instalable (opcional): manifiesto e iconos del port.
if [ -f manifest.webmanifest ]; then cp manifest.webmanifest dist/; fi
if [ -d icons ]; then cp -r icons dist/; fi
cp game.js dist/
cp target/wasm32-unknown-unknown/release/{{WASM}} dist/
cp -r data dist/
# Musica opcional (music/*.mp3 y music/loops.json).
if [ -d music ]; then cp -r music dist/; fi

echo "dist/ listo:"
du -sh dist
ls dist
