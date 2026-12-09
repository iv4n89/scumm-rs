//! Formato de sala de SCUMM v2 (Maniac Mansion V2, EGA).
//!
//! Referencia: ScummVM engines/scumm/room.cpp
//! (ScummEngine_v3old::setupRoomSubBlocks) y engines/scumm/gfx.cpp
//! (GdiV2::roomChanged, GdiV2::prepareDrawBitmap).
//!
//! El bloque de recurso de sala empieza por la palabra de longitud, y el
//! encabezado queda en estos desplazamientos (contados desde el inicio del
//! bloque, incluida la longitud):

fn u16le(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

#[derive(Debug, Clone, Copy)]
pub struct RoomHeader {
    /// Longitud total del recurso, incluidos los 2 bytes del campo.
    pub len: u16,
    pub width: u16,
    pub height: u16,
    /// Desplazamiento de los datos de imagen dentro del recurso.
    pub im00: u16,
    pub num_objects: u8,
    /// Desplazamiento (un byte) de la tabla de cajas de colision.
    pub box_offs: u8,
    pub num_sounds: u8,
    pub num_scripts: u8,
    /// Desplazamiento del guion de salida.
    pub excd: u16,
    /// Desplazamiento del guion de entrada.
    pub encd: u16,
}

/// Parsea el encabezado de un recurso de sala. blk debe incluir la palabra
/// de longitud (asi es como lo carga loadResource en los juegos old bundle).
pub fn parse_header(blk: &[u8]) -> Option<RoomHeader> {
    if blk.len() < 28 {
        return None;
    }
    Some(RoomHeader {
        len: u16le(blk, 0),
        width: u16le(blk, 4),
        height: u16le(blk, 6),
        im00: u16le(blk, 0x0A),
        num_objects: blk[20],
        box_offs: blk[0x15],
        num_sounds: blk[22],
        num_scripts: blk[23],
        excd: u16le(blk, 0x18),
        encd: u16le(blk, 0x1A),
    })
}

/// Decodifica el fondo de la sala a indices de paleta (0..15).
///
/// Devuelve width * height bytes en orden POR COLUMNAS: el byte
/// x * height + y es el pixel (x, y).
///
/// El flujo es una secuencia de tiras; cada una codifica una columna de
/// height pixeles como repeticiones:
///
/// * bit 7 a cero -> run = nibble alto, color = nibble bajo (tira solida);
/// * bit 7 a uno  -> run = bits 0..6; la columna NO se reescribe, se repite
///   el pixel de la columna anterior en cada fila (el dither de ScummVM, que
///   mantiene una tabla de color por fila);
/// * si run queda a cero se lee un byte extra con la longitud.
pub fn decode_background(blk: &[u8], h: &RoomHeader) -> Vec<u8> {
    let width = h.width as usize;
    let height = h.height as usize;
    let mut img = vec![0u8; width * height];
    if height == 0 || height > 128 {
        return img;
    }

    let mut src = h.im00 as usize;
    let mut dither_table = vec![0u8; height];
    let mut run: u8 = 1;
    let mut color: u8 = 0;
    let mut dither = false;

    for x in 0..width {
        let base = x * height;
        for y in 0..height {
            run = run.wrapping_sub(1);
            if run == 0 {
                let Some(&data) = blk.get(src) else { return img };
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
                    let Some(&ext) = blk.get(src) else { return img };
                    src += 1;
                    run = ext;
                }
            }
            if !dither {
                dither_table[y] = color;
            }
            img[base + y] = dither_table[y];
        }
    }
    img
}
