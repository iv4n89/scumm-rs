# Plantilla de port

Copia este directorio como raíz del repositorio del port y sustituye:

| Marcador | Ejemplo | Dónde |
|---|---|---|
| `{{CRATE}}` | `zak-web` | `web/Cargo.toml`, `web/build.sh` (con guiones; el `.wasm` sale con guiones bajos: `zak_web.wasm`) |
| `{{WASM}}` | `zak_web.wasm` | `web/game.js`, `web/build.sh` |
| `{{ID}}` | `zakv2` | `web/game.js` (prefijo de `localStorage`; no cambiarlo después de publicar) |
| `{{TITULO}}` | `Zak McKracken` | `web/game.js`, `README.md` |
| `{{TITULO_MENU}}` | `ZAK MCKRACKEN` | `web/src/lib.rs` (sin tildes) |
| `{{IDIOMA}}` | `English` | `web/src/lib.rs` (`scumm_v2::Language`) |
| `{{ULTIMO_LFL}}` | `59` | `web/game.js` |
| `{{DUEÑO}}`, `{{NOMBRE_REPO}}` | `iv4n89`, `zak` | `README.md` |

Además:

* `web/data/`: los `NN.LFL` del juego **sin descifrar**, solo si el prompt
  autoriza publicarlos. Si no, `web/data/` va en `.gitignore` y el README
  explica cómo ponerlos.
* `LICENSE`: copia la de scumm-rs (GPL-2.0-or-later).
* `.github/workflows/pages.yml` publica `web/dist/` en GitHub Pages en cada
  push a `main`.
* Renombra `gitignore` a `.gitignore` (aquí no lleva punto para no afectar
  a scumm-rs) y borra este `LEEME.md` del port.
