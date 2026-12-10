//! Pantalla alta (no esta en el original).
//!
//! El juego dibuja 320x200: dialogo y sala arriba (0..144) y debajo la
//! frase, tres filas de verbos y dos de inventario. En pantallas mas altas
//! que 16:10 (un movil cuadrado, una tableta 4:3) la sala no puede crecer
//! porque ya ocupa todo el ancho, asi que el alto que sobra se reparte en la
//! parte de abajo:
//!
//! * el inventario gana filas (hasta 4, 8 objetos a la vista);
//! * las filas de verbos e inventario se separan, y cada una se queda con la
//!   mitad del hueco de encima y de debajo como zona de toque;
//! * al pie queda una barra con botones rapidos (menu.rs).
//!
//! Con mas alto todavia (un movil en vertical) se pasa al panel grande:
//! cada verbo, cada hueco del inventario y las flechas se copian del dibujo
//! del juego al doble de tamano, en una rejilla de dos columnas de verbos y
//! una de inventario. Es el mismo dibujo (fuente y colores de DOS), solo que
//! se lee y se toca con el dedo.
//!
//! El motor sigue trabajando en coordenadas "virtuales" (las de 320x200 con
//! las filas de inventario extra debajo); `compose` lleva el dibujo virtual
//! a la pantalla final y `Engine::to_virtual` hace lo contrario con el raton.

use scumm_charset::Surface;

use crate::engine::{Engine, NUM_VERBS};
use crate::input::VERB_TOP;

/// Alto maximo de la pantalla final (320x720 es 4:9, un movil alto).
pub const MAX_HEIGHT: i32 = 720;
/// Alto minimo para el panel grande.
pub const BIG_MIN_HEIGHT: i32 = 460;
/// Escala del panel grande.
const BIG_SCALE: i32 = 2;
/// Alto de fila del panel grande: minimo y maximo.
const BIG_ROW_MIN: i32 = 20;
const BIG_ROW_MAX: i32 = 30;
const BASE_HEIGHT: i32 = 200;
/// Barra de botones rapidos al pie (solo en pantalla alta).
pub const QUICKBAR_H: i32 = 16;
/// Alto extra minimo para usar la pantalla alta.
const MIN_EXTRA: i32 = 24;
/// Alto extra que hace falta por cada fila de inventario de mas (8 px de
/// fila y el resto en huecos para que no quede apretado).
const EXTRA_PER_ROW: i32 = 40;
const ROW_H: i32 = 8;
/// Separacion entre la ultima fila y la barra rapida.
const QUICKBAR_MARGIN: i32 = 4;
/// Primera fila de inventario (y virtual).
const INV_TOP: i32 = VERB_TOP + 32;

#[derive(Clone, Copy, Debug)]
struct Band {
    /// Fila virtual de origen y alto.
    src: i32,
    h: i32,
    /// Posicion en la pantalla final.
    dst: i32,
    /// Zona de toque en la pantalla final.
    hit_top: i32,
    hit_bottom: i32,
}

#[derive(Clone, Debug)]
pub struct Layout {
    /// Alto de la pantalla final.
    pub height: i32,
    /// Filas de inventario (2 en el original).
    pub inv_rows: i32,
    /// Panel grande (verbos e inventario al doble).
    pub big: bool,
    bands: Vec<Band>,
}

/// Trozo del dibujo virtual que el panel grande copia ampliado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    /// Origen en el dibujo virtual.
    pub sx: i32,
    pub sy: i32,
    pub w: i32,
    pub h: i32,
    /// Destino en la pantalla final y escala.
    pub dx: i32,
    pub dy: i32,
    pub scale: i32,
    /// Zona de toque (y de arriba, y de abajo) en la pantalla final; a lo
    /// ancho, la celda.
    pub hit: (i32, i32, i32, i32),
}

impl Block {
    fn hit(&self, x: i32, y: i32) -> bool {
        x >= self.hit.0 && x < self.hit.2 && y >= self.hit.1 && y < self.hit.3
    }
}

impl Default for Layout {
    fn default() -> Self {
        Layout::new(BASE_HEIGHT)
    }
}

impl Layout {
    pub fn new(height: i32) -> Layout {
        let height = height.clamp(BASE_HEIGHT, MAX_HEIGHT);
        let tall = height - BASE_HEIGHT >= MIN_EXTRA;
        let big = height >= BIG_MIN_HEIGHT;
        let quickbar = if tall { QUICKBAR_H } else { 0 };
        let inv_rows = if big {
            // 2 filas (4 objetos) y una mas por cada 80 px de sobra.
            2 + ((height - BIG_MIN_HEIGHT) / 80).clamp(0, 2)
        } else if tall {
            2 + ((height - BASE_HEIGHT - quickbar) / EXTRA_PER_ROW).clamp(0, 2)
        } else {
            2
        };
        let virtual_h = (INV_TOP + inv_rows * ROW_H).max(BASE_HEIGHT);

        // Franjas de abajo: frase, 3 filas de verbos, filas de inventario y,
        // con 2 filas, la linea vacia del final.
        let mut rows: Vec<(i32, i32)> = vec![(VERB_TOP, ROW_H)];
        for r in 0..3 {
            rows.push((VERB_TOP + ROW_H * (r + 1), ROW_H));
        }
        for r in 0..inv_rows {
            rows.push((INV_TOP + r * ROW_H, ROW_H));
        }
        let used: i32 = rows.iter().map(|r| r.1).sum::<i32>() + VERB_TOP;
        if used < virtual_h {
            rows.last_mut().unwrap().1 += virtual_h - used;
        }

        // Huecos entre franjas: el sobrante a partes iguales; el resto, entre
        // los verbos y el inventario.
        let margin = if tall { QUICKBAR_MARGIN } else { 0 };
        let spare = (height - quickbar - margin - virtual_h).max(0);
        let n_gaps = rows.len() as i32 - 1;
        let mut gaps = vec![spare / n_gaps; n_gaps as usize];
        gaps[3] += spare % n_gaps; // tras la ultima fila de verbos
        let mut bands = Vec::with_capacity(rows.len());
        let mut y = VERB_TOP;
        for (i, &(src, h)) in rows.iter().enumerate() {
            let above = if i == 0 { 0 } else { gaps[i - 1] - gaps[i - 1] / 2 };
            let below = if i + 1 < rows.len() { gaps[i] / 2 } else { 0 };
            bands.push(Band { src, h, dst: y, hit_top: y - above, hit_bottom: y + h + below });
            y += h + if i + 1 < rows.len() { gaps[i] } else { 0 };
        }
        Layout { height, inv_rows, big, bands }
    }

    pub fn is_tall(&self) -> bool {
        self.height - BASE_HEIGHT >= MIN_EXTRA
    }

    /// Alto del dibujo virtual.
    pub fn virtual_height(&self) -> i32 {
        (INV_TOP + self.inv_rows * ROW_H).max(BASE_HEIGHT)
    }

    /// Barra rapida (arriba, abajo) en la pantalla final.
    pub fn quickbar(&self) -> Option<(i32, i32)> {
        self.is_tall().then_some((self.height - QUICKBAR_H, self.height))
    }

    /// Fila virtual de una fila de la pantalla final; None en la barra
    /// rapida.
    pub fn to_virtual(&self, y: i32) -> Option<i32> {
        if y < VERB_TOP {
            return Some(y.max(0));
        }
        if let Some((top, _)) = self.quickbar() {
            if y >= top {
                return None;
            }
        }
        let b = self
            .bands
            .iter()
            .find(|b| y >= b.hit_top && y < b.hit_bottom)
            .or(self.bands.last())?;
        Some(b.src + (y - b.dst).clamp(0, b.h - 1))
    }

    /// Lleva el dibujo virtual a la pantalla final (en el panel grande, con
    /// los bloques de `Engine::panel_blocks`).
    pub fn compose(&self, src: &Surface, dst: &mut Surface, blocks: &[Block]) {
        if self.big {
            let w = src.w as usize;
            for y in 0..VERB_TOP as usize {
                dst.data[y * w..(y + 1) * w].copy_from_slice(&src.data[y * w..(y + 1) * w]);
            }
            for b in blocks {
                for y in 0..b.h * b.scale {
                    for x in 0..b.w * b.scale {
                        let (sx, sy) = (b.sx + x / b.scale, b.sy + y / b.scale);
                        let (dx, dy) = (b.dx + x, b.dy + y);
                        if sx < 0 || sx >= src.w || sy < 0 || sy >= src.h || dx < 0 || dx >= dst.w || dy < 0 || dy >= dst.h {
                            continue;
                        }
                        dst.data[(dy * dst.w + dx) as usize] = src.data[(sy * src.w + sx) as usize];
                    }
                }
            }
            return;
        }
        let w = src.w as usize;
        let copy = |dst: &mut Surface, from: i32, to: i32| {
            if from < 0 || from >= src.h || to < 0 || to >= dst.h {
                return;
            }
            let (s, d) = (from as usize * w, to as usize * w);
            dst.data[d..d + w].copy_from_slice(&src.data[s..s + w]);
        };
        for y in 0..VERB_TOP {
            copy(dst, y, y);
        }
        for b in &self.bands {
            for k in 0..b.h {
                copy(dst, b.src + k, b.dst + k);
            }
        }
    }
}

impl Engine {
    /// Bloques del panel grande: frase, verbos en dos columnas (en el orden
    /// de lectura del juego), huecos del inventario en una columna y las
    /// flechas. Vacio si no hay panel grande.
    pub fn panel_blocks(&self) -> Vec<Block> {
        let l = &self.layout;
        if !l.big {
            return Vec::new();
        }
        let mut verbs: Vec<(i32, i32, i32)> = (1..NUM_VERBS)
            .filter(|&i| {
                let v = &self.verbs[i];
                v.verbid != 0 && v.saveid == 0 && v.curmode != 0 && v.top >= VERB_TOP
            })
            .map(|i| {
                let (left, top, right, _) = self.verb_rect(i);
                (left, top, right - left)
            })
            .collect();
        // Por columnas del juego (los verbos de una columna van juntos).
        verbs.sort();
        let verb_rows = (verbs.len() as i32 + 1) / 2;
        let inv_slots = l.inv_rows * 2;
        let bottom = l.height - QUICKBAR_H - QUICKBAR_MARGIN;
        // Frase arriba (al doble si cabe en media pantalla); el resto, filas
        // iguales.
        let sentence_w = self.sentence_buf.len() as i32 * 8;
        let sentence_scale = if sentence_w <= 320 / BIG_SCALE { BIG_SCALE } else { 1 };
        let top = VERB_TOP + 6 + ROW_H * sentence_scale;
        let rows = verb_rows + inv_slots + 1;
        let gap = 6;
        let row = ((bottom - top - gap) / rows.max(1)).clamp(BIG_ROW_MIN, BIG_ROW_MAX);
        let glyph = ROW_H * BIG_SCALE;
        let pad = (row - glyph) / 2;
        let mut v = Vec::with_capacity(verbs.len() + inv_slots as usize + 3);

        v.push(Block {
            sx: 0,
            sy: VERB_TOP,
            w: 320 / sentence_scale,
            h: ROW_H,
            dx: 0,
            dy: VERB_TOP + 3,
            scale: sentence_scale,
            hit: (0, VERB_TOP, 320, top),
        });

        // Dos columnas, rellenas de arriba abajo; el texto de la derecha
        // empieza un poco despues para que no se toquen.
        let cell_w = 160;
        for (k, &(sx, sy, w)) in verbs.iter().enumerate() {
            let (col, r) = (k as i32 / verb_rows.max(1), k as i32 % verb_rows.max(1));
            let x0 = col * cell_w;
            let y0 = top + r * row;
            let w = w.min(cell_w / BIG_SCALE - 1);
            v.push(Block { sx, sy, w, h: ROW_H, dx: x0 + col, dy: y0 + pad, scale: BIG_SCALE, hit: (x0, y0, x0 + cell_w, y0 + row) });
        }

        let boxes = self.mouse_boxes();
        let inv_top = top + verb_rows * row + gap;
        for i in 0..inv_slots as usize {
            let b = boxes[i];
            let y0 = inv_top + i as i32 * row;
            v.push(Block {
                sx: b.left,
                sy: VERB_TOP + b.top,
                w: b.right - b.left,
                h: ROW_H,
                dx: 16,
                dy: y0 + pad,
                scale: BIG_SCALE,
                hit: (0, y0, 320, y0 + row),
            });
        }
        let y0 = inv_top + inv_slots * row;
        for (k, idx) in [self.inv_up(), self.inv_down()].into_iter().enumerate() {
            let b = boxes[idx];
            let x0 = k as i32 * cell_w;
            v.push(Block {
                sx: b.left,
                sy: VERB_TOP + b.top,
                w: b.right - b.left,
                h: ROW_H,
                dx: x0 + (cell_w - (b.right - b.left) * BIG_SCALE) / 2,
                dy: y0 + pad,
                scale: BIG_SCALE,
                hit: (x0, y0, x0 + cell_w, (y0 + row).max(bottom)),
            });
        }
        v
    }

    /// Lleva un punto de la pantalla final al dibujo virtual; None en la
    /// barra rapida y en los huecos del panel grande.
    pub fn to_virtual(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if !self.layout.big {
            return self.layout.to_virtual(y).map(|vy| (x, vy));
        }
        if y < VERB_TOP {
            return Some((x, y.max(0)));
        }
        let b = self.panel_blocks().into_iter().find(|b| b.hit(x, y))?;
        let vx = b.sx + ((x - b.dx) / b.scale).clamp(0, b.w - 1);
        let vy = b.sy + ((y - b.dy) / b.scale).clamp(0, b.h - 1);
        Some((vx, vy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alturas() {
        assert!(!Layout::new(200).big);
        assert!(!Layout::new(400).big);
        let l = Layout::new(700);
        assert!(l.big && l.inv_rows == 4 && l.height == 700);
        assert_eq!(Layout::new(2000).height, MAX_HEIGHT);
    }
}
