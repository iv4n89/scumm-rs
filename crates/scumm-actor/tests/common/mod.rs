#![allow(dead_code)]
//! Utilidades para leer los LFL ya decodificados de Maniac Mansion V2.
//!
//! Cada NN.LFL es una concatenacion de recursos [u16 LE longitud][longitud - 2
//! bytes]; la longitud incluye los 2 bytes y 0xFFFF es relleno. El primer
//! recurso de un LFL de sala es el bloque de sala.

use std::fs;
use std::path::PathBuf;

/// Directorio de los LFL decodificados (sin XOR). Se puede cambiar con la
/// variable de entorno SCUMM_LFL_DIR.
pub fn lfl_dir() -> PathBuf {
    match std::env::var("SCUMM_LFL_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => panic!("define SCUMM_LFL_DIR con los .LFL decodificados (tools/lfl_decode.py)"),
    }
}

/// Bytes completos de NN.LFL.
pub fn read_lfl(room: u32) -> Vec<u8> {
    let path = lfl_dir().join(format!("{:02}.LFL", room));
    fs::read(&path).unwrap_or_else(|e| panic!("no se puede leer {}: {}", path.display(), e))
}

/// Un recurso del LFL: desplazamiento y bytes (incluida la palabra de longitud).
pub struct Resource {
    pub offset: usize,
    pub data: Vec<u8>,
}

/// Trocea un LFL en recursos.
pub fn resources(data: &[u8]) -> Vec<Resource> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 2 <= data.len() {
        let len = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        if len == 0xFFFF {
            pos += 2;
            continue;
        }
        let end = std::cmp::min(pos + len, data.len());
        out.push(Resource {
            offset: pos,
            data: data[pos..end].to_vec(),
        });
        pos += len;
    }
    out
}

/// Cabecera del bloque de sala v2.
#[derive(Debug, Clone, Copy)]
pub struct RoomHeader {
    pub width: u16,
    pub height: u16,
    pub im00: u16,
    pub num_objects: u8,
    pub box_offs: u8,
    pub num_sounds: u8,
    pub num_scripts: u8,
    pub excd: u16,
    pub encd: u16,
}

/// Lee el bloque de sala (primer recurso) y su cabecera.
pub fn room_block(room: u32) -> (Vec<u8>, RoomHeader) {
    let data = read_lfl(room);
    let res = resources(&data);
    assert!(!res.is_empty(), "sala {}: LFL sin recursos", room);
    let blk = res[0].data.clone();
    assert!(blk.len() > 0x1B, "sala {}: bloque demasiado corto", room);

    let word = |o: usize| u16::from_le_bytes([blk[o], blk[o + 1]]);
    let header = RoomHeader {
        width: word(4),
        height: word(6),
        im00: word(0x0A),
        num_objects: blk[20],
        box_offs: blk[0x15],
        num_sounds: blk[22],
        num_scripts: blk[23],
        excd: word(0x18),
        encd: word(0x1A),
    };
    (blk, header)
}

/// Cajas de una sala real.
pub fn room_boxes(room: u32) -> (scumm_actor::WalkBoxes, RoomHeader) {
    let (blk, header) = room_block(room);
    let boxes = scumm_actor::WalkBoxes::parse(&blk, header.box_offs as usize)
        .unwrap_or_else(|e| panic!("sala {}: {}", room, e));
    (boxes, header)
}

/// Construye un bloque de cajas sintetico: [num][cajas de 8 bytes][matriz].
pub fn synth_boxes(boxes: &[(u8, u8, u8, u8, u8, u8, u8, u8)], matrix: &[u8]) -> Vec<u8> {
    let mut out = vec![boxes.len() as u8];
    for b in boxes {
        out.push(b.0);
        out.extend_from_slice(&[b.1, b.2, b.3, b.4, b.5, b.6, b.7]);
    }
    out.extend_from_slice(matrix);
    out
}
