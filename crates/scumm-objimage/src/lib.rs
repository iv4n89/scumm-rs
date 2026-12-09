//! Imágenes de los objetos de sala de SCUMM v2 — Maniac Mansion V2 (DOS/EGA).
//!
//! Crate hoja, sin dependencias, pensado para compilar a `wasm32-unknown-unknown`.
//! Cubre **el decodificado y el dibujado de la imagen de un objeto de sala**:
//! lo que ScummVM hace en `ScummEngine::drawObject` (object.cpp) y en
//! `Gdi::drawBitmap` / `GdiV2::prepareDrawBitmap` (gfx.cpp). No cubre el
//! estado de los objetos, la cola de dibujo ni el inventario (eso vive en
//! `web/src/object.rs`).
//!
//! # Referencia
//!
//! ScummVM (GPL-2.0-or-later), engines/scumm/:
//!
//! * object.cpp — `ScummEngine::drawObject`, `ScummEngine_v3old::resetRoomObjects`,
//!   `ScummEngine_v4::resetRoomObject`, `getOBIMFromObjectData`, `getObjectImage`.
//! * gfx.cpp — `Gdi::drawBitmap`, `GdiV2::prepareDrawBitmap`,
//!   `GdiV2::generateStripTable`, `GdiV2::decodeMask`.
//!
//! Maniac Mansion V2 es `version == 2` con `GF_OLD_BUNDLE`: el bloque de
//! recurso **incluye** la palabra de longitud y `getObjectImage` devuelve el
//! desplazamiento de imagen tal cual (`ptr += 0`), es decir **la imagen del
//! objeto no tiene cabecera ninguna**.
//!
//! # La tabla de objetos de la sala
//!
//! En `room + 28` (contado desde el inicio del bloque de sala, incluida la
//! palabra de longitud), con `numObjects = room[20]`:
//!
//! | offset | contenido |
//! |---|---|
//! | 28 | `numObjects` × u16 LE: desplazamiento de la **imagen** (OBIM) |
//! | 28 + 2·numObjects | `numObjects` × u16 LE: desplazamiento del **código** (OBCD) |
//!
//! # El OBCD (v2)
//!
//! El desplazamiento de la tabla apunta a la **palabra de longitud** del
//! recurso OBCD. ScummVM (`ScummEngine_v4::resetRoomObject`) hace
//! `ptr = room + OBCDoffset - 2` para `GF_OLD_BUNDLE` y lee los campos
//! respecto a `ptr`; por eso los desplazamientos que se suelen citar (+6, +9,
//! +10…) están **dos bytes antes** de lo que parecen. Respecto al bloque de sala:
//!
//! | offset desde el OBCD | campo |
//! |---|---|
//! | +0 | u16 longitud del recurso |
//! | +2 | u16 sin usar |
//! | +4 | u16 número de objeto |
//! | +6 | u8 clase (lo usa `o2_ifClassOfIs`) |
//! | +7 | u8 x / 8 |
//! | +8 | u8 y / 8 (bit 7 = parentstate) |
//! | +9 | u8 ancho / 8 |
//! | +10 | u8 objeto padre |
//! | +11 | u8 walk_x / 8 |
//! | +12 | u8 walk_y / 8 (bits 0..4) |
//! | +13 | u8 dirección (bits 0..2) | alto (bits 3..7, múltiplos de 8) |
//! | +14 | código del objeto |
//!
//! # Formato de la imagen del objeto
//!
//! El flujo empieza en el desplazamiento de imagen y **no lleva cabecera ni
//! tabla de tiras**: se decodifica entero, columna a columna, de `x = 0` a
//! `width - 1`, con `height` píxeles por columna. `width` y `height` salen
//! del OBCD del objeto que es dueño de ese desplazamiento (`width = bloque * 8`,
//! `height = bloque & 0xF8`).
//!
//! Cada byte de control codifica una repetición **dentro de la columna**:
//!
//! * bit 7 a cero → `run = byte >> 4`, `color = byte & 0x0F` (tira sólida: se
//!   escribe `color` en las siguientes `run` filas);
//! * bit 7 a uno → `run = byte & 0x7F`, `color = byte & 0x0F`, y la columna es
//!   de *dither*: no se escribe `color`, se repite el color que esa fila tenía
//!   en la columna anterior (ScummVM mantiene una tabla de color por fila);
//! * si `run` queda a cero se lee **un byte extra** con la longitud;
//! * estado inicial: `run = 1`, `color = 0` y la tabla de dither a cero
//!   (por eso una columna de dither al principio sale negra).
//!
//! Justo detrás de la imagen, en el mismo flujo, viene la **máscara zplane**,
//! que ocupa `(width / 8) × height` bytes de máscara (una columna de 8 píxeles
//! por `height` filas):
//!
//! * byte de run: si tiene el bit 7 a uno, el byte siguiente es el dato y se
//!   repite `run & 0x7F` veces; si lo tiene a cero, los siguientes `run`
//!   bytes son datos literales;
//! * `run == 0` equivale a 256 repeticiones (aritmética de byte: `--run` desde 0);
//! * cada byte de dato cubre los 8 píxeles de una fila, **bit 7 = píxel más a
//!   la izquierda**;
//! * el flujo se acaba al completar la última columna de 8 píxeles.
//!
//! # En qué se diferencia del fondo de sala
//!
//! | | fondo de sala | objeto de sala |
//! |---|---|---|
//! | tabla de tiras | sí: `GdiV2::generateStripTable` la cachea en `_roomStrips` para redibujar solo las tiras sucias | **no**: `_objectMode` deja `table = nullptr` y se decodifica el flujo entero en cada dibujo |
//! | dimensiones | cabecera de sala (`width` en +4, `height` en +6) | OBCD del objeto dueño de la imagen |
//! | máscara | sigue a la imagen y también queda indexada en la tabla de tiras | sigue a la imagen y se decodifica en el mismo paso |
//! | recorte | por tiras de 8 píxeles | por columnas de píxel (ScummVM también recorta por tiras) |
//! | transparencia | ninguna | ninguna |
//!
//! # Sin transparencia
//!
//! En v2 los objetos se dibujan **opacos**: se escribe el rectángulo
//! `width × height` completo, sin mirar la máscara. El codificador hornea en
//! ese rectángulo una copia del fondo, así que el objeto «recorta» visualmente
//! sin necesitar transparencia; por eso `TRANSPARENT` solo aparece como
//! centinela de `Surface::get` fuera de rango y `draw` nunca lo produce.
//!
//! La máscara **no es transparencia**: es el zplane que esconde a los actores
//! (`getMaskBuffer(x, y, 1)`). Se expone con `mask_at`, `mask_bytes` y
//! `draw_masked` para que el integrador monte su propio buffer de zplanes.
//!
//! # `dbAllowMaskOr`
//!
//! En v2 el flag no tiene ningún efecto sobre los píxeles: `GdiV2::decodeMask`
//! es un no-op y `prepareDrawBitmap` no recibe el flag (solo lo usa el
//! `decodeMask` genérico, que v2 sustituye). `draw` lo acepta y lo ignora.
//!
//! # Objetos sin imagen
//!
//! En los datos reales muchos objetos **no tienen imagen**: su desplazamiento
//! de imagen apunta a un bloque de código o a la imagen de otro objeto. Se
//! detectan porque el flujo imagen+máscara, decodificado con **sus** dimensiones,
//! no termina en el siguiente bloque del recurso. `ObjectImage::parse` devuelve
//! `None` en ese caso, y `object_has_image` / `object_image` responden por
//! objeto. ScummVM no valida nada (toma el desplazamiento tal cual), así que
//! dibujarlos sería decodificar basura con sus dimensiones; el crate los
//! rechaza.
//!
//! # Desviaciones conocidas respecto a ScummVM
//!
//! 1. En `prepareDrawBitmap` la tabla de dither solo avanza en las columnas
//!    que se dibujan (`*dst = *ptr_dither_table++` está dentro del
//!    `if (left <= theX && theX < right)`), así que con un objeto
//!    parcialmente recortado las columnas invisibles corrompen `dither_table[0]`.
//!    Aquí se decodifica siempre la imagen entera y el recorte es un simple
//!    blit, que es lo que hace el motor original.
//! 2. Tras la última columna de máscara ScummVM lee **un byte más** (el
//!    siguiente `run = *src++`); aquí no, porque no hace falta para la máscara.
//!    Con los datos reales el final del flujo del crate queda siempre un byte
//!    antes que el de ScummVM. En seis objetos (sala 1 objetos 52 y 53, sala 3
//!    objeto 72, sala 7 objeto 85, sala 16 objeto 186 y sala 44 objeto 258) el
//!    último `run` de la máscara pide además un byte de dato que ya pertenece
//!    al bloque siguiente: la validación acepta ese desbordamiento de un byte.
//!    Los otros 259 objetos con imagen terminan exactamente en el bloque
//!    siguiente.
//! 3. El recorte es por columnas de píxel; ScummVM recorta por tiras de 8
//!    píxeles. Para coincidir exactamente, el integrador debe pasar
//!    `clip_x0` / `clip_x1` múltiplos de 8.
//! 4. ScummVM lleva el contador de `run` en un `int`; aquí es un `u8` con
//!    `wrapping_sub`. Solo divergen si el byte extra de longitud de la imagen
//!    vale 0 (con `int` el contador queda negativo y no se vuelve a leer; con
//!    `u8` pasa a 255 y se lee un byte nuevo) o si un byte de `run` de la
//!    máscara vale 0x80 o 0x00 (con `int` se repite hasta agotar la imagen;
//!    con `u8` son 256 repeticiones). En los 265 objetos con imagen de los
//!    datos reales no se da ninguno de los dos casos, así que las dos
//!    semánticas dan el mismo resultado.

#![forbid(unsafe_code)]

/// Valor centinela de «sin píxel» en una `Surface`.
pub const TRANSPARENT: u8 = 0xFF;

/// Tope de dimensiones para no reservar memoria absurda con datos corruptos.
const MAX_DIM: usize = 2048;

/// Superficie indexada (índices de paleta), por filas.
///
/// `new` rellena todo con `TRANSPARENT`. `put` ignora lo que cae fuera y
/// `get` devuelve `TRANSPARENT` fuera de rango.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

impl Surface {
    /// Crea una superficie `w`×`h` rellena de `TRANSPARENT`.
    ///
    /// Las dimensiones negativas se tratan como 0 (no se reserva memoria).
    pub fn new(w: i32, h: i32) -> Surface {
        Surface::filled(w, h, TRANSPARENT)
    }

    /// Crea una superficie `w`×`h` rellena del índice de paleta `c`.
    pub fn filled(w: i32, h: i32, c: u8) -> Surface {
        let (w, h) = (w.max(0), h.max(0));
        Surface {
            w,
            h,
            data: vec![c; (w as usize) * (h as usize)],
        }
    }

    /// Escribe el índice de paleta `c` en (x, y). Ignora lo que cae fuera.
    pub fn put(&mut self, x: i32, y: i32, c: u8) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = (y as usize) * (self.w as usize) + (x as usize);
        if let Some(p) = self.data.get_mut(i) {
            *p = c;
        }
    }

    /// Lee el índice de paleta de (x, y); `TRANSPARENT` fuera de rango.
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return TRANSPARENT;
        }
        let i = (y as usize) * (self.w as usize) + (x as usize);
        self.data.get(i).copied().unwrap_or(TRANSPARENT)
    }
}

/// Objeto de sala tal y como aparece en la tabla de objetos del recurso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomObject {
    pub obj_nr: u16,
    pub obim_offset: u16,
    pub obcd_offset: u16,
    pub x_pos: i32,
    pub y_pos: i32,
    pub width: i32,
    pub height: i32,
    pub walk_x: i32,
    pub walk_y: i32,
    pub parent: u8,
    pub parentstate: u8,
    pub actordir: u8,
}

/// Imagen de un objeto de sala ya decodificada (píxeles y máscara zplane).
///
/// Los píxeles son índices de paleta EGA 0..=15. Se guardan **por columnas**,
/// igual que el flujo original: `pixels[x * height + y]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectImage {
    w: usize,
    h: usize,
    /// Índices de paleta, por columnas.
    pixels: Vec<u8>,
    /// Máscara zplane (0 o 1), por columnas.
    mask: Vec<u8>,
    image_offset: usize,
    image_end: usize,
    mask_end: usize,
}

impl ObjectImage {
    /// Decodifica la imagen que vive en `obim_offset` del bloque de sala.
    ///
    /// Como el flujo no lleva cabecera, las dimensiones salen del OBCD del
    /// objeto que es dueño de ese desplazamiento: se prueban todos los
    /// objetos de la tabla que apuntan ahí y se acepta el primero cuyo flujo
    /// imagen+máscara termina en el siguiente bloque del recurso (o un byte
    /// después, ver las desviaciones conocidas). Devuelve `None` si ningún
    /// objeto encaja (objeto sin imagen, desplazamiento de código, bloque
    /// truncado).
    pub fn parse(room: &[u8], obim_offset: usize) -> Option<ObjectImage> {
        if obim_offset >= room.len() || is_code_offset(room, obim_offset) {
            return None;
        }
        let next = next_boundary(room, obim_offset)?;
        for o in parse_room_objects(room) {
            if o.obim_offset as usize != obim_offset {
                continue;
            }
            let Some(end) = stream_end(room, obim_offset, o.width, o.height) else {
                continue;
            };
            if end == next || end == next + 1 {
                return ObjectImage::parse_sized(room, obim_offset, o.width, o.height);
            }
        }
        None
    }

    /// Decodifica la imagen de `obim_offset` con dimensiones explícitas, sin
    /// validar contra la tabla de objetos.
    ///
    /// Devuelve `None` si las dimensiones no son válidas o el flujo se sale
    /// del bloque.
    pub fn parse_sized(
        room: &[u8],
        obim_offset: usize,
        width: i32,
        height: i32,
    ) -> Option<ObjectImage> {
        if width <= 0 || height <= 0 || obim_offset >= room.len() {
            return None;
        }
        let (w, h) = (width as usize, height as usize);
        if w > MAX_DIM || h > MAX_DIM {
            return None;
        }
        let (pixels, image_end) = decode_image(room, obim_offset, w, h)?;
        let (mask, mask_end) = decode_mask(room, image_end, w, h)?;
        Some(ObjectImage {
            w,
            h,
            pixels,
            mask,
            image_offset: obim_offset,
            image_end,
            mask_end,
        })
    }

    /// Ancho en píxeles (múltiplo de 8).
    pub fn width(&self) -> i32 {
        self.w as i32
    }

    /// Alto en píxeles (múltiplo de 8).
    pub fn height(&self) -> i32 {
        self.h as i32
    }

    /// Dibuja el objeto con su esquina superior izquierda en (x, y).
    ///
    /// `clip_x0..clip_x1` es el rango de columnas de pantalla visibles (para
    /// el scroll): solo se escriben las columnas `x + i` con
    /// `clip_x0 <= x + i < clip_x1`. El objeto se dibuja opaco, como en v2.
    ///
    /// `allow_mask_or` refleja `dbAllowMaskOr`; en v2 no tiene efecto sobre
    /// los píxeles (ver la documentación del módulo), se acepta por
    /// compatibilidad y se ignora.
    pub fn draw(
        &self,
        surf: &mut Surface,
        x: i32,
        y: i32,
        clip_x0: i32,
        clip_x1: i32,
        allow_mask_or: bool,
    ) {
        // En v2 `dbAllowMaskOr` solo afecta al buffer de zplanes, no a los
        // píxeles: `GdiV2::decodeMask` es un no-op.
        let _ = allow_mask_or;
        self.blit(surf, x, y, clip_x0, clip_x1, false);
    }

    /// Igual que `draw`, pero solo escribe los píxeles cuyo bit de máscara
    /// está a uno (la silueta del objeto).
    ///
    /// ScummVM no hace esto en v2 (dibuja el rectángulo completo); se ofrece
    /// para quien quiera componer el objeto con transparencia.
    pub fn draw_masked(
        &self,
        surf: &mut Surface,
        x: i32,
        y: i32,
        clip_x0: i32,
        clip_x1: i32,
        allow_mask_or: bool,
    ) {
        let _ = allow_mask_or;
        self.blit(surf, x, y, clip_x0, clip_x1, true);
    }

    /// Índice de paleta del píxel (x, y) del objeto; `TRANSPARENT` fuera.
    pub fn pixel(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return TRANSPARENT;
        }
        let i = (x as usize) * self.h + y as usize;
        self.pixels.get(i).copied().unwrap_or(TRANSPARENT)
    }

    /// Bit de máscara zplane del píxel (x, y); `false` fuera de rango.
    pub fn mask_at(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return false;
        }
        let i = (x as usize) * self.h + y as usize;
        self.mask.get(i).copied().unwrap_or(0) != 0
    }

    /// Bytes de máscara en el formato del buffer de zplanes de ScummVM: un
    /// byte por fila y por columna de 8 píxeles, bit 7 = píxel más a la
    /// izquierda. El índice es `columna_de_8px * height + fila`.
    pub fn mask_bytes(&self) -> Vec<u8> {
        let cols = self.w.div_ceil(8);
        let mut out = vec![0u8; cols * self.h];
        for c in 0..cols {
            for y in 0..self.h {
                let mut b = 0u8;
                for bit in 0..8 {
                    let x = c * 8 + bit;
                    if x < self.w && self.mask[x * self.h + y] != 0 {
                        b |= 0x80 >> bit;
                    }
                }
                out[c * self.h + y] = b;
            }
        }
        out
    }

    /// Desplazamiento de la imagen dentro del bloque de sala.
    pub fn image_offset(&self) -> usize {
        self.image_offset
    }

    /// Bytes que ocupa el flujo de imagen (sin la máscara).
    pub fn image_len(&self) -> usize {
        self.image_end - self.image_offset
    }

    /// Bytes que ocupa el flujo de máscara.
    pub fn mask_len(&self) -> usize {
        self.mask_end - self.image_end
    }

    /// Desplazamiento justo detrás de la máscara.
    pub fn stream_end(&self) -> usize {
        self.mask_end
    }

    /// ¿La máscara tiene algún bit a uno?
    pub fn has_mask(&self) -> bool {
        self.mask.iter().any(|&b| b != 0)
    }

    fn blit(&self, surf: &mut Surface, x: i32, y: i32, clip_x0: i32, clip_x1: i32, masked: bool) {
        for ox in 0..self.w as i32 {
            let sx = x + ox;
            if sx < clip_x0 || sx >= clip_x1 {
                continue;
            }
            let base = (ox as usize) * self.h;
            for oy in 0..self.h as i32 {
                let i = base + oy as usize;
                if masked && self.mask[i] == 0 {
                    continue;
                }
                surf.put(sx, y + oy, self.pixels[i]);
            }
        }
    }
}

/// Desplazamientos de imagen (OBIM) y de código (OBCD) de la tabla de objetos
/// de la sala, en el orden de la tabla.
///
/// Devuelve `None` si el bloque es demasiado corto o la tabla no cabe.
pub fn object_table(room: &[u8]) -> Option<(Vec<u16>, Vec<u16>)> {
    if room.len() < 28 {
        return None;
    }
    let num = room[20] as usize;
    let table = 28usize;
    if table + 4 * num > room.len() {
        return None;
    }
    let mut obim = Vec::with_capacity(num);
    let mut obcd = Vec::with_capacity(num);
    for i in 0..num {
        obim.push(u16le(room, table + 2 * i));
        obcd.push(u16le(room, table + 2 * num + 2 * i));
    }
    Some((obim, obcd))
}

/// Tabla de objetos de la sala ya parseada.
///
/// Se saltan las entradas cuyo OBCD se sale del bloque; el resto se devuelve
/// tal cual, incluidos los objetos sin imagen (ver la documentación del
/// módulo y `object_has_image`).
pub fn parse_room_objects(room: &[u8]) -> Vec<RoomObject> {
    let Some((obim, obcd)) = object_table(room) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(obim.len());
    for i in 0..obim.len() {
        let p = obcd[i] as usize;
        if p + 14 > room.len() {
            continue;
        }
        out.push(RoomObject {
            obj_nr: u16le(room, p + 4),
            obim_offset: obim[i],
            obcd_offset: obcd[i],
            x_pos: room[p + 7] as i32 * 8,
            y_pos: (room[p + 8] & 0x7F) as i32 * 8,
            parentstate: if room[p + 8] & 0x80 != 0 { 8 } else { 0 },
            width: room[p + 9] as i32 * 8,
            parent: room[p + 10],
            walk_x: room[p + 11] as i32 * 8,
            walk_y: (room[p + 12] & 0x1F) as i32 * 8,
            actordir: room[p + 13] & 7,
            height: (room[p + 13] & 0xF8) as i32,
        });
    }
    out
}

/// Primer desplazamiento del área de código de objetos, es decir el final del
/// área de imágenes. Los objetos sin imagen suelen apuntar ahí.
pub fn object_code_area_start(room: &[u8]) -> Option<usize> {
    let (_, obcd) = object_table(room)?;
    obcd.iter().map(|&o| o as usize).min()
}

/// ¿Tiene este objeto una imagen propia en el bloque de sala?
///
/// Es `true` si el flujo imagen+máscara decodificado con las dimensiones del
/// objeto termina en el siguiente bloque del recurso (o un byte después).
pub fn object_has_image(room: &[u8], obj: &RoomObject) -> bool {
    let off = obj.obim_offset as usize;
    if off >= room.len() || is_code_offset(room, off) {
        return false;
    }
    let Some(next) = next_boundary(room, off) else {
        return false;
    };
    match stream_end(room, off, obj.width, obj.height) {
        Some(end) => end == next || end == next + 1,
        None => false,
    }
}

/// Imagen del objeto, o `None` si el objeto no tiene imagen propia.
pub fn object_image(room: &[u8], obj: &RoomObject) -> Option<ObjectImage> {
    if !object_has_image(room, obj) {
        return None;
    }
    ObjectImage::parse_sized(room, obj.obim_offset as usize, obj.width, obj.height)
}

fn u16le(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

/// ¿El desplazamiento coincide con el de un bloque de código (OBCD)?
///
/// En el bloque de sala las imágenes y los códigos no se solapan, así que un
/// desplazamiento de imagen que apunta a un OBCD es siempre un objeto sin
/// imagen (el decodificado de basura podría casar por casualidad con el
/// siguiente bloque).
fn is_code_offset(room: &[u8], off: usize) -> bool {
    match object_table(room) {
        Some((_, obcd)) => obcd.iter().any(|&o| o as usize == off),
        None => false,
    }
}

/// Siguiente inicio de bloque (imagen o código) por detrás de `off`; el
/// tamaño del bloque de sala si no hay ninguno.
fn next_boundary(room: &[u8], off: usize) -> Option<usize> {
    let (obim, obcd) = object_table(room)?;
    let mut best = room.len();
    for &o in obim.iter().chain(obcd.iter()) {
        let o = o as usize;
        if o > off && o < best {
            best = o;
        }
    }
    Some(best)
}

/// Final del flujo imagen+máscara de `off` con esas dimensiones, sin reservar
/// memoria para los píxeles.
fn stream_end(room: &[u8], off: usize, width: i32, height: i32) -> Option<usize> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    if w > MAX_DIM || h > MAX_DIM {
        return None;
    }
    let image_end = scan_image(room, off, w, h)?;
    scan_mask(room, image_end, w, h)
}

/// Recorre el RLE de imagen y devuelve el final del flujo.
fn scan_image(room: &[u8], start: usize, w: usize, h: usize) -> Option<usize> {
    let mut src = start;
    let mut run: u8 = 1;
    for _x in 0..w {
        for _y in 0..h {
            run = run.wrapping_sub(1);
            if run == 0 {
                let data = *room.get(src)?;
                src += 1;
                run = if data & 0x80 != 0 { data & 0x7F } else { data >> 4 };
                if run == 0 {
                    run = *room.get(src)?;
                    src += 1;
                }
            }
        }
    }
    Some(src)
}

/// Recorre el RLE de máscara y devuelve el final del flujo.
fn scan_mask(room: &[u8], start: usize, w: usize, h: usize) -> Option<usize> {
    let mut src = start;
    let mut run = *room.get(src)?;
    src += 1;
    let mut thex = 0usize;
    let mut they = 0usize;
    while thex < w {
        let run_flag = run & 0x80 != 0;
        if run_flag {
            run &= 0x7F;
            src += 1; // byte de dato
        }
        loop {
            if !run_flag {
                src += 1; // byte de dato literal
            }
            they += 1;
            if they >= h {
                they = 0;
                thex += 8;
                if thex >= w {
                    return Some(src);
                }
            }
            run = run.wrapping_sub(1);
            if run == 0 {
                break;
            }
        }
        run = *room.get(src)?;
        src += 1;
    }
    Some(src)
}

/// Decodifica la imagen: devuelve los píxeles por columnas y el final del flujo.
fn decode_image(room: &[u8], start: usize, w: usize, h: usize) -> Option<(Vec<u8>, usize)> {
    let mut src = start;
    let mut run: u8 = 1;
    let mut color: u8 = 0;
    let mut dither = false;
    let mut table = vec![0u8; h];
    let mut pixels = vec![0u8; w * h];
    for x in 0..w {
        let base = x * h;
        for y in 0..h {
            run = run.wrapping_sub(1);
            if run == 0 {
                let data = *room.get(src)?;
                src += 1;
                if data & 0x80 != 0 {
                    run = data & 0x7F;
                    dither = true;
                } else {
                    run = data >> 4;
                    dither = false;
                }
                color = data & 0x0F;
                if run == 0 {
                    run = *room.get(src)?;
                    src += 1;
                }
            }
            if !dither {
                table[y] = color;
            }
            pixels[base + y] = table[y];
        }
    }
    Some((pixels, src))
}

/// Decodifica la máscara zplane: devuelve un 0/1 por píxel (por columnas) y el
/// final del flujo.
fn decode_mask(room: &[u8], start: usize, w: usize, h: usize) -> Option<(Vec<u8>, usize)> {
    let mut src = start;
    let mut mask = vec![0u8; w * h];
    let mut run = *room.get(src)?;
    src += 1;
    let mut thex = 0usize;
    let mut they = 0usize;
    while thex < w {
        let run_flag = run & 0x80 != 0;
        let mut data = 0u8;
        if run_flag {
            run &= 0x7F;
            data = *room.get(src)?;
            src += 1;
        }
        loop {
            if !run_flag {
                data = *room.get(src)?;
                src += 1;
            }
            for bit in 0..8usize {
                let x = thex + bit;
                if x < w {
                    mask[x * h + they] = if data & (0x80 >> bit) != 0 { 1 } else { 0 };
                }
            }
            they += 1;
            if they >= h {
                they = 0;
                thex += 8;
                if thex >= w {
                    return Some((mask, src));
                }
            }
            run = run.wrapping_sub(1);
            if run == 0 {
                break;
            }
        }
        run = *room.get(src)?;
        src += 1;
    }
    Some((mask, src))
}
