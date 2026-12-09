//! Cajas de colision ("walk boxes") de SCUMM v2 — Maniac Mansion V2 (DOS/EGA).
//!
//! Port de engines/scumm/boxes.cpp y de la parte de cajas de
//! engines/scumm/actor.cpp, limitado a lo que compila para
//! _game.version <= 2 con GF_OLD_BUNDLE (Maniac Mansion V2).
//!
//! # Referencia
//!
//! * room.cpp:833-897 (resetRoomSubBlocks, rama version <= 2) — de donde sale
//!   el desplazamiento de las cajas (roomptr + *(roomptr + 0x15)) y el tamano
//!   de la matriz (numOfBoxes * (numOfBoxes + 1)).
//! * boxes.cpp:447 (getNumBoxes), 458 (getBoxBaseAddr), 605
//!   (getBoxCoordinates, rama version <= 2), 700 (getBoxMatrixBaseAddr),
//!   729 (getNextBox, rama version <= 2) y 686 (getClosestPtOnBox +
//!   closestPtOnLine).
//! * actor.cpp:1806 (static checkXYInBoxBounds de 4 argumentos) — la unica
//!   comprobacion de pertenencia a caja que usa la v2. Ojo: NO es la
//!   ScummEngine::checkXYInBoxBounds de 2 argumentos (boxes.cpp:520), que es
//!   v5+ y que la v2 no llama nunca.
//!
//! # Unidades
//!
//! Todo este crate trabaja en **unidades virtuales V12**: la x en bloques de
//! 8 pixeles y la y en bloques de 2 pixeles (V12_X_SHIFT = 3,
//! V12_Y_SHIFT = 1, actor.h:44-47). Es el espacio en el que estan las
//! coordenadas crudas de las cajas v2 y en el que ScummVM v2 mantiene _pos del
//! actor: object.cpp:506 (getObjectXYPos) hace x >>= V12_X_SHIFT antes de
//! devolver la posicion de un objeto, y script_v2.cpp:1336 (o2_actorFromPos)
//! multiplica por V12_X_MULTIPLIER para volver a este espacio.
//!
//! Por eso las cajas NO se escalan aqui: multiplicar por 8 y por 2 da pixeles
//! de pantalla (ver WalkBox::to_pixels), pero el actor y las cajas tienen que
//! vivir en el mismo espacio para que la metrica de distancia de
//! checkXYInBoxBounds (que divide la distancia vertical entre 4) sea la
//! correcta.

use std::fmt;

/// Tamano en bytes de una caja v2 (SIZEOF_BOX_V2, boxes.h).
pub const SIZEOF_BOX_V2: usize = 8;

/// Valor de Actor::kInvalidBox para Maniac Mansion V2.
///
/// scumm.cpp:2121 lo fija segun GF_SMALL_HEADER. ScummEngine_v2 deriva de
/// ScummEngine_v3old -> ScummEngine_v3 -> ScummEngine_v4, y el constructor de
/// v4 (scumm.cpp:600) activa GF_SMALL_HEADER, asi que para MM v2 vale
/// kOldInvalidBox = 255.
pub const K_INVALID_BOX: i32 = 255;

// BoxFlags (boxes.h). kBoxPlayerOnly y kBoxIgnoreScale comparten valor.
pub const K_BOX_XFLIP: u8 = 0x08;
pub const K_BOX_YFLIP: u8 = 0x10;
pub const K_BOX_IGNORE_SCALE: u8 = 0x20;
pub const K_BOX_PLAYER_ONLY: u8 = 0x20;
pub const K_BOX_LOCKED: u8 = 0x40;
pub const K_BOX_INVISIBLE: u8 = 0x80;

/// Punto en unidades virtuales V12.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Esquinas de una caja, como las devuelve getBoxCoordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BoxCoords {
    pub ul: Point,
    pub ur: Point,
    pub ll: Point,
    pub lr: Point,
}

/// Una caja v2, con las coordenadas tal cual estan en el bloque de sala
/// (unidades virtuales V12, sin escalar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkBox {
    pub uy: i32,
    pub ly: i32,
    pub ulx: i32,
    pub urx: i32,
    pub llx: i32,
    pub lrx: i32,
    pub mask: u8,
    pub flags: u8,
}

impl WalkBox {
    /// getBoxCoordinates, rama version <= 2 (boxes.cpp:605).
    ///
    /// La v2 no guarda las cuatro esquinas: guarda dos filas (uy/ly) y cuatro
    /// x, asi que ul y ur comparten la y superior y ll y lr la inferior.
    pub fn coords(&self) -> BoxCoords {
        BoxCoords {
            ul: Point { x: self.ulx, y: self.uy },
            ur: Point { x: self.urx, y: self.uy },
            ll: Point { x: self.llx, y: self.ly },
            lr: Point { x: self.lrx, y: self.ly },
        }
    }

    /// La misma caja en pixeles de pantalla (x * 8, y * 2).
    ///
    /// Solo sirve para dibujar o para comparar con la imagen de la sala; el
    /// actor y which_box / next_box trabajan en unidades V12.
    pub fn to_pixels(&self) -> WalkBox {
        WalkBox {
            uy: self.uy * crate::V12_Y_MULTIPLIER,
            ly: self.ly * crate::V12_Y_MULTIPLIER,
            ulx: self.ulx * crate::V12_X_MULTIPLIER,
            urx: self.urx * crate::V12_X_MULTIPLIER,
            llx: self.llx * crate::V12_X_MULTIPLIER,
            lrx: self.lrx * crate::V12_X_MULTIPLIER,
            mask: self.mask,
            flags: self.flags,
        }
    }
}

/// Resultado de Actor_v2::adjustXYToBeInBox (actor.h:89).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdjustBoxResult {
    pub x: i32,
    pub y: i32,
    /// Caja encontrada, o K_INVALID_BOX. Se llama box_index y no box porque
    /// box es palabra reservada en Rust.
    pub box_index: i32,
}

/// Errores de WalkBoxes::parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoxError {
    /// box_offs cae fuera del bloque de sala.
    OffsetOutOfRange { box_offs: usize, len: usize },
    /// El bloque se acaba antes de la ultima caja.
    Truncated { needed: usize, len: usize },
}

impl fmt::Display for BoxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoxError::OffsetOutOfRange { box_offs, len } => write!(
                f,
                "desplazamiento de cajas {} fuera del bloque de {} bytes",
                box_offs, len
            ),
            BoxError::Truncated { needed, len } => write!(
                f,
                "bloque de sala truncado: hacen falta {} bytes y hay {}",
                needed, len
            ),
        }
    }
}

impl std::error::Error for BoxError {}

/// Tabla de cajas de una sala v2 mas su matriz de caminos.
#[derive(Clone, Debug, Default)]
pub struct WalkBoxes {
    boxes: Vec<WalkBox>,
    /// Matriz cruda: num bytes de indice de fila + num filas de num bytes.
    matrix: Vec<u8>,
}

impl WalkBoxes {
    /// Parsea las cajas de un bloque de sala v2.
    ///
    /// * data: bloque de recurso completo, desde el inicio (incluye la palabra
    ///   de longitud de 2 bytes).
    /// * box_offs: blk[0x15]. En v2 es UN byte (room.cpp:836 usa
    ///   *(roomptr + 0x15), no READ_LE_UINT16).
    ///
    /// Disposicion (room.cpp:833-897), con num = data[box_offs]:
    ///
    /// * blk + box_offs: num (un byte).
    /// * blk + box_offs + 1: num cajas de 8 bytes, en el orden
    ///   uy, ly, ulx, urx, llx, lrx, mask, flags.
    /// * blk + box_offs + 1 + 8*num: matriz de num * (num + 1) bytes.
    ///
    /// Si la matriz se sale del bloque se guarda lo que haya y los accesos
    /// fuera de rango devuelven "sin camino" (-1); ScummVM leeria memoria
    /// contigua al recurso, que aqui no existe.
    pub fn parse(data: &[u8], box_offs: usize) -> Result<WalkBoxes, BoxError> {
        if box_offs >= data.len() {
            return Err(BoxError::OffsetOutOfRange {
                box_offs,
                len: data.len(),
            });
        }

        let num = data[box_offs] as usize;
        let boxes_end = box_offs + 1 + num * SIZEOF_BOX_V2;
        if boxes_end > data.len() {
            return Err(BoxError::Truncated {
                needed: boxes_end,
                len: data.len(),
            });
        }

        let mut boxes = Vec::with_capacity(num);
        for i in 0..num {
            let p = box_offs + 1 + i * SIZEOF_BOX_V2;
            boxes.push(WalkBox {
                uy: data[p] as i32,
                ly: data[p + 1] as i32,
                ulx: data[p + 2] as i32,
                urx: data[p + 3] as i32,
                llx: data[p + 4] as i32,
                lrx: data[p + 5] as i32,
                mask: data[p + 6],
                flags: data[p + 7],
            });
        }

        let matrix_size = num * (num + 1);
        let matrix_end = std::cmp::min(boxes_end + matrix_size, data.len());
        let matrix = data[boxes_end..matrix_end].to_vec();

        Ok(WalkBoxes { boxes, matrix })
    }

    /// ScummEngine::setBoxFlags (o3_setBoxFlags).
    pub fn set_box_flags(&mut self, i: usize, flags: u8) {
        if let Some(b) = self.boxes.get_mut(i) {
            b.flags = flags;
        }
    }

    /// getNumBoxes (boxes.cpp:447): el primer byte del recurso de cajas.
    pub fn num_boxes(&self) -> usize {
        self.boxes.len()
    }

    /// Caja i con las coordenadas crudas (unidades virtuales V12).
    pub fn box_at(&self, i: usize) -> Option<WalkBox> {
        self.boxes.get(i).copied()
    }

    /// Caja i escalada a pixeles de pantalla (x * 8, y * 2).
    pub fn box_at_pixels(&self, i: usize) -> Option<WalkBox> {
        self.boxes.get(i).copied().map(|b| b.to_pixels())
    }

    /// Tamano que ScummVM da a la matriz (room.cpp:882).
    pub fn matrix_size(&self) -> usize {
        self.boxes.len() * (self.boxes.len() + 1)
    }

    /// Bytes de la matriz realmente disponibles en el bloque.
    pub fn matrix_bytes(&self) -> &[u8] {
        &self.matrix
    }

    /// Indice efectivo de una caja, con el apano de getBoxBaseAddr
    /// (boxes.cpp:458-491): en v1-v4, pedir la caja numBoxes devuelve la
    /// ultima, y kOldInvalidBox no devuelve nada.
    fn resolve(&self, box_index: i32) -> Option<usize> {
        let num = self.boxes.len() as i32;
        if box_index < 0 || box_index == K_INVALID_BOX || num == 0 {
            return None;
        }
        let mut b = box_index;
        if b == num {
            b -= 1;
        }
        if b < 0 || b >= num {
            return None;
        }
        Some(b as usize)
    }

    /// getBoxFlags (boxes.cpp:210).
    pub fn box_flags(&self, i: usize) -> u8 {
        self.resolve(i as i32)
            .and_then(|b| self.boxes.get(b))
            .map(|b| b.flags)
            .unwrap_or(0)
    }

    /// getMaskFromBox (boxes.cpp:157).
    pub fn box_mask(&self, i: usize) -> u8 {
        self.resolve(i as i32)
            .and_then(|b| self.boxes.get(b))
            .map(|b| b.mask)
            .unwrap_or(0)
    }

    /// getBoxCoordinates (boxes.cpp:605).
    pub fn box_coords(&self, box_index: i32) -> Option<BoxCoords> {
        self.resolve(box_index)
            .and_then(|b| self.boxes.get(b))
            .map(|b| b.coords())
    }

    /// checkXYInBoxBounds de 4 argumentos (actor.cpp:1806).
    ///
    /// Devuelve (dist, dest_x, dest_y): el punto de la caja mas cercano a
    /// (x, y) y una "distancia" en bloques de 8x8 pixeles. dist == 0 significa
    /// que el punto ya esta dentro de la caja.
    ///
    /// La busqueda binaria del caso "a la izquierda o derecha" termina siempre
    /// con datos validos (el intervalo se reduce y la y esta entre uy y ly); el
    /// limite de iteraciones es solo una red de seguridad para datos corruptos,
    /// donde el original se quedaria colgado.
    pub fn check_xy_in_box_bounds(&self, box_index: i32, x: i32, y: i32) -> Option<(i32, i32, i32)> {
        let coords = self.box_coords(box_index)?;
        let xmin;
        let xmax;
        let dest_y;

        if y < coords.ul.y {
            // Por encima de la caja.
            dest_y = coords.ul.y;
            xmin = coords.ul.x;
            xmax = coords.ur.x;
        } else if y >= coords.ll.y {
            // Por debajo de la caja.
            dest_y = coords.ll.y;
            xmin = coords.ll.x;
            xmax = coords.lr.x;
        } else if x >= coords.ul.x && x >= coords.ll.x && x < coords.ur.x && x < coords.lr.x {
            // Estrictamente dentro.
            xmin = x;
            xmax = x;
            dest_y = y;
        } else {
            // A la izquierda o a la derecha: la y no cambia y la x se busca por
            // biseccion, igual que el motor original.
            dest_y = y;
            let mut ul = coords.ul.x;
            let mut ll = coords.ll.x;
            let mut ur = coords.ur.x;
            let mut lr = coords.lr.x;
            let mut top = coords.ul.y;
            let mut bottom = coords.ll.y;
            let mut xmin_v;
            let mut xmax_v;
            let mut cury;
            let mut guard = 0;
            loop {
                xmin_v = (ul + ll) / 2;
                xmax_v = (ur + lr) / 2;
                cury = (top + bottom) / 2;

                if cury < y {
                    top = cury;
                    ul = xmin_v;
                    ur = xmax_v;
                } else if cury > y {
                    bottom = cury;
                    ll = xmin_v;
                    lr = xmax_v;
                }
                guard += 1;
                if cury == y || guard >= 64 {
                    break;
                }
            }
            xmin = xmin_v;
            xmax = xmax_v;
        }

        let dest_x = if x < xmin {
            xmin
        } else if x > xmax {
            xmax
        } else {
            x
        };

        // Distancia con granularidad de bloques de 8x8 pixeles: la distancia
        // vertical se divide entre 4 porque la y va en bloques de 2 pixeles.
        let x_dist = (x - dest_x).abs();
        let y_dist = (y - dest_y).abs() / 4;
        let dist = if x_dist < y_dist {
            (x_dist >> 1) + y_dist
        } else {
            (y_dist >> 1) + x_dist
        };

        Some((dist, dest_x, dest_y))
    }

    /// Caja que contiene (x, y), o -1.
    ///
    /// La v2 no tiene un whichBox propio: el unico sitio donde se decide "esta
    /// caja contiene este punto" es Actor_v2::adjustXYToBeInBox, que recorre
    /// las cajas **de la mas alta a la mas baja** y se queda con la primera
    /// cuyo checkXYInBoxBounds da 0 (actor.cpp:1948-1979). Se reproduce ese
    /// orden, que es el que decide cuando dos cajas se solapan.
    ///
    /// No se filtran las cajas invisibles: eso es cosa de
    /// adjust_xy_to_be_in_box_search.
    pub fn which_box(&self, x: i32, y: i32) -> i32 {
        let num = self.boxes.len() as i32;
        for i in 0..num {
            let box_index = num - 1 - i;
            if let Some((dist, _, _)) = self.check_xy_in_box_bounds(box_index, x, y) {
                if dist == 0 {
                    return box_index;
                }
            }
        }
        -1
    }

    /// Ajusta (x, y) para que caiga dentro de la caja box_index.
    ///
    /// Es checkXYInBoxBounds sin la metrica: deja x e y en el punto de la caja
    /// mas cercano al original. Si la caja no existe no toca nada.
    pub fn adjust_xy_to_be_in_box(&self, box_index: i32, x: &mut i32, y: &mut i32) {
        if let Some((_, dx, dy)) = self.check_xy_in_box_bounds(box_index, *x, *y) {
            *x = dx;
            *y = dy;
        }
    }

    /// Actor_v2::adjustXYToBeInBox (actor.cpp:1948).
    ///
    /// Busca la caja mas cercana a (x, y) recorriendolas de la mas alta a la
    /// mas baja y parando en cuanto una contiene el punto. Salta las cajas
    /// invisibles con la condicion exacta de la v2:
    /// (flags & kBoxInvisible) && !((flags & kBoxPlayerOnly) && !isPlayer()).
    ///
    /// Si ninguna caja vale devuelve box_index = K_INVALID_BOX y las coordenadas sin
    /// tocar, igual que el original.
    pub fn adjust_xy_to_be_in_box_search(&self, x: i32, y: i32, is_player: bool) -> AdjustBoxResult {
        let mut abr = AdjustBoxResult {
            x,
            y,
            box_index: K_INVALID_BOX,
        };
        let num = self.boxes.len() as i32;
        let mut best_dist = 0xFF;

        for i in 0..num {
            let box_index = num - 1 - i;
            let flags = self.box_flags(box_index as usize);
            if (flags & K_BOX_INVISIBLE) != 0 && !((flags & K_BOX_PLAYER_ONLY) != 0 && !is_player) {
                continue;
            }
            let (dist, fx, fy) = match self.check_xy_in_box_bounds(box_index, x, y) {
                Some(v) => v,
                None => continue,
            };
            if dist == 0 {
                abr.x = fx;
                abr.y = fy;
                abr.box_index = box_index;
                break;
            }
            if dist < best_dist {
                best_dist = dist;
                abr.x = fx;
                abr.y = fy;
                abr.box_index = box_index;
            }
        }

        abr
    }

    /// getNextBox (boxes.cpp:729), rama version <= 2.
    ///
    /// La matriz v2 son num bytes de indice de fila seguidos de num filas de
    /// num bytes; el salto es boxm += numOfBoxes + boxm[from] y se devuelve
    /// boxm[to] como int8 (0xFF = sin camino).
    pub fn next_box(&self, from: i32, to: i32) -> i32 {
        if from == to {
            return to;
        }
        if to == K_INVALID_BOX {
            return -1;
        }
        if from == K_INVALID_BOX {
            return to;
        }

        let num = self.boxes.len();
        if num == 0 || from < 0 || to < 0 || from as usize >= num || to as usize >= num {
            return -1;
        }

        // getBoxMatrixBaseAddr (boxes.cpp:700) salta un 0xFF inicial si lo hay.
        let base = if !self.matrix.is_empty() && self.matrix[0] == 0xFF {
            1
        } else {
            0
        };

        let row_index = match self.matrix.get(base + from as usize) {
            Some(&v) => v as usize,
            None => return -1,
        };
        let idx = base + num + row_index + to as usize;
        match self.matrix.get(idx) {
            Some(&v) => (v as i8) as i32,
            None => -1,
        }
    }

    /// getClosestPtOnBox (boxes.cpp:686): punto de la caja mas cercano a
    /// (x, y) y su distancia al cuadrado.
    pub fn get_closest_pt_on_box(&self, box_index: i32, x: i32, y: i32) -> Option<(i32, i32, u32)> {
        let coords = self.box_coords(box_index)?;
        let p = Point { x, y };
        let mut best = 0xFF_FFFFu32;
        let mut out = Point { x: 0, y: 0 };

        for (a, b) in [
            (coords.ul, coords.ur),
            (coords.ur, coords.lr),
            (coords.lr, coords.ll),
            (coords.ll, coords.ul),
        ] {
            let tmp = closest_pt_on_line(a, b, p);
            let dist = sqr_dist(p, tmp);
            if dist < best {
                best = dist;
                out = tmp;
            }
        }

        Some((out.x, out.y, best))
    }
}

fn sqr_dist(a: Point, b: Point) -> u32 {
    let dx = (a.x - b.x) as i64;
    let dy = (a.y - b.y) as i64;
    let d = dx * dx + dy * dy;
    if d > u32::MAX as i64 {
        u32::MAX
    } else {
        d as u32
    }
}

/// closestPtOnLine (boxes.cpp:92): punto del segmento [line_start, line_end]
/// mas cercano a p, con la aritmetica entera del original.
fn closest_pt_on_line(line_start: Point, line_end: Point, p: Point) -> Point {
    let lxdiff = line_end.x - line_start.x;
    let lydiff = line_end.y - line_start.y;
    let mut result;

    if lxdiff == 0 {
        // Recta vertical.
        result = Point {
            x: line_start.x,
            y: p.y,
        };
    } else if lydiff == 0 {
        // Recta horizontal.
        result = Point {
            x: p.x,
            y: line_start.y,
        };
    } else {
        let dist = lxdiff * lxdiff + lydiff * lydiff;
        if lxdiff.abs() > lydiff.abs() {
            let a = line_start.x * lydiff / lxdiff;
            let b = p.x * lxdiff / lydiff;
            let c = (a + b - line_start.y + p.y) * lydiff * lxdiff / dist;
            result = Point {
                x: c,
                y: c * lydiff / lxdiff - a + line_start.y,
            };
        } else {
            let a = line_start.x * lxdiff / lydiff;
            let b = p.x * lydiff / lydiff;
            let c = (a + b - line_start.x + p.x) * lydiff * lxdiff / dist;
            result = Point {
                x: c * lydiff / lxdiff - a + line_start.x,
                y: c,
            };
        }
    }

    if lydiff.abs() < lxdiff.abs() {
        if lxdiff > 0 {
            if result.x < line_start.x {
                result = line_start;
            } else if result.x > line_end.x {
                result = line_end;
            }
        } else if result.x > line_start.x {
            result = line_start;
        } else if result.x < line_end.x {
            result = line_end;
        }
    } else if lydiff > 0 {
        if result.y < line_start.y {
            result = line_start;
        } else if result.y > line_end.y {
            result = line_end;
        }
    } else if result.y > line_start.y {
        result = line_start;
    } else if result.y < line_end.y {
        result = line_end;
    }

    result
}
