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
//! El motor sigue trabajando en coordenadas "virtuales" (las de 320x200 con
//! las filas de inventario extra debajo); `compose` lleva el dibujo virtual
//! a la pantalla final y `to_virtual` hace lo contrario con el raton.

use scumm_charset::Surface;

use crate::input::VERB_TOP;

/// Alto maximo de la pantalla final (320x400 es 4:5).
pub const MAX_HEIGHT: i32 = 400;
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
    bands: Vec<Band>,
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
        let quickbar = if tall { QUICKBAR_H } else { 0 };
        let inv_rows = if tall { 2 + ((height - BASE_HEIGHT - quickbar) / EXTRA_PER_ROW).clamp(0, 2) } else { 2 };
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
        Layout { height, inv_rows, bands }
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

    /// Lleva el dibujo virtual a la pantalla final.
    pub fn compose(&self, src: &Surface, dst: &mut Surface) {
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
