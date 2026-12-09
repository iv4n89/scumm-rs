//! Vuelca a PNG objetos reales de la sala 1 sobre fondo negro.
//!
//! Codificador PNG minimo propio (RGB8, bloques deflate sin comprimir), igual
//! que en ports/charset/tests/dump_png.rs.
//!
//! Los ficheros .LFL ya decodificados (XOR 0xFF quitado) se leen de
//! MANIAC_LFL_DIR, o por defecto de
//! /home/ibetanzos/Projects/maniac/decomp/lfl/decoded.

use std::fs;
use std::path::{Path, PathBuf};

use scumm_objimage::{object_has_image, object_image, parse_room_objects, Surface, TRANSPARENT};

const DEFAULT_DIR: &str = "/home/ibetanzos/Projects/maniac/decomp/lfl/decoded";

/// Paleta EGA de 16 colores (la misma que web/src/gfx.rs).
const EGA: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0xAA),
    (0x00, 0xAA, 0x00),
    (0x00, 0xAA, 0xAA),
    (0xAA, 0x00, 0x00),
    (0xAA, 0x00, 0xAA),
    (0xAA, 0x55, 0x00),
    (0xAA, 0xAA, 0xAA),
    (0x55, 0x55, 0x55),
    (0x55, 0x55, 0xFF),
    (0x55, 0xFF, 0x55),
    (0x55, 0xFF, 0xFF),
    (0xFF, 0x55, 0x55),
    (0xFF, 0x55, 0xFF),
    (0xFF, 0xFF, 0x55),
    (0xFF, 0xFF, 0xFF),
];

fn data_dir() -> Option<PathBuf> {
    let dir = std::env::var("MANIAC_LFL_DIR").unwrap_or_else(|_| DEFAULT_DIR.to_string());
    let p = PathBuf::from(dir);
    if p.join("00.LFL").is_file() {
        Some(p)
    } else {
        eprintln!("AVISO: no encuentro {}; test saltado", p.display());
        None
    }
}

/// Bloque de recurso de la sala `n`: el primer recurso del fichero.
fn room_block(dir: &Path, n: usize) -> Option<Vec<u8>> {
    let d = fs::read(dir.join(format!("{n:02}.LFL"))).ok()?;
    let len = u16::from_le_bytes([d[0], d[1]]) as usize;
    if len < 28 || len > d.len() {
        return None;
    }
    Some(d[..len].to_vec())
}

fn out_dir() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out");
    fs::create_dir_all(&d).expect("crear out/");
    d
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = Vec::with_capacity(4 + data.len());
    body.extend_from_slice(kind);
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

/// PNG RGB8 con zlib de bloques almacenados (sin compresion).
fn encode_png(w: i32, h: i32, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(rgb.len() + h as usize);
    for y in 0..h as usize {
        raw.push(0u8); // filtro None
        let start = y * w as usize * 3;
        raw.extend_from_slice(&rgb[start..start + w as usize * 3]);
    }

    let mut z = vec![0x78u8, 0x01];
    let mut off = 0usize;
    while off < raw.len() {
        let n = (raw.len() - off).min(65535);
        let last = if off + n == raw.len() { 1u8 } else { 0u8 };
        z.push(last);
        z.extend_from_slice(&(n as u16).to_le_bytes());
        z.extend_from_slice(&(!(n as u16)).to_le_bytes());
        z.extend_from_slice(&raw[off..off + n]);
        off += n;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bpp, RGB, sin interlace
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// Expande la superficie indexada a RGB8 con factor de escala entero.
/// El fondo (y cualquier pixel TRANSPARENT) sale en negro.
fn to_rgb(surf: &Surface, scale: i32) -> (i32, i32, Vec<u8>) {
    let (w, h) = (surf.w * scale, surf.h * scale);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let px = surf.get(x / scale, y / scale);
            let c: [u8; 3] = if px == TRANSPARENT {
                [0, 0, 0]
            } else {
                let e = EGA[(px & 0x0F) as usize];
                [e.0, e.1, e.2]
            };
            rgb.extend_from_slice(&c);
        }
    }
    (w, h, rgb)
}

fn write_png(name: &str, surf: &Surface, scale: i32) {
    let (w, h, rgb) = to_rgb(surf, scale);
    let png = encode_png(w, h, &rgb);
    assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let path = out_dir().join(name);
    fs::write(&path, &png).expect("escribir PNG");
    assert!(path.metadata().expect("stat").len() > 100);
    println!("escrito {} ({}x{}, {} bytes)", path.display(), w, h, png.len());
}

/// Los objetos de la sala 1 que tienen imagen propia, con su imagen.
fn room01_images(dir: &Path) -> Vec<(scumm_objimage::RoomObject, scumm_objimage::ObjectImage)> {
    let room = room_block(dir, 1).expect("sala 1");
    parse_room_objects(&room)
        .into_iter()
        .filter(|o| object_has_image(&room, o))
        .map(|o| {
            let img = object_image(&room, &o).expect("imagen del objeto");
            (o, img)
        })
        .collect()
}

/// Hoja de contactos: todos los objetos con imagen de la sala 1 sobre negro.
#[test]
fn dump_room01_sheet() {
    let Some(dir) = data_dir() else { return };
    let imgs = room01_images(&dir);
    assert!(!imgs.is_empty(), "sala 1 sin objetos con imagen");

    let (max_w, gap) = (320i32, 4i32);
    let (mut x, mut y, mut row_h) = (gap, gap, 0i32);
    let mut placed = Vec::new();
    for (_, img) in &imgs {
        let (w, h) = (img.width(), img.height());
        if x + w + gap > max_w {
            x = gap;
            y += row_h + gap;
            row_h = 0;
        }
        placed.push((x, y, w, h));
        x += w + gap;
        row_h = row_h.max(h);
    }
    let mut surf = Surface::filled(max_w, y + row_h + gap, 0);
    for ((_, img), (px, py, w, _)) in imgs.iter().zip(&placed) {
        img.draw(&mut surf, *px, *py, *px, *px + w, true);
    }
    write_png("room01_objects.png", &surf, 2);
}

/// Un PNG por objeto con imagen de la sala 1, sobre fondo negro.
#[test]
fn dump_room01_single_objects() {
    let Some(dir) = data_dir() else { return };
    for (o, img) in room01_images(&dir) {
        let (w, h) = (img.width(), img.height());
        let mut surf = Surface::filled(w, h, 0);
        img.draw(&mut surf, 0, 0, 0, w, true);
        write_png(&format!("room01_obj{:03}.png", o.obj_nr), &surf, 4);
    }
}

/// La mascara zplane del objeto mas grande de la sala 1 (blanco = dentro).
#[test]
fn dump_room01_mask() {
    let Some(dir) = data_dir() else { return };
    let imgs = room01_images(&dir);
    let (o, img) = imgs
        .iter()
        .max_by_key(|(o, _)| o.width * o.height)
        .expect("alguna imagen");
    let (w, h) = (img.width(), img.height());
    let mut surf = Surface::filled(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            if img.mask_at(x, y) {
                surf.put(x, y, 15);
            }
        }
    }
    write_png(&format!("room01_obj{:03}_mask.png", o.obj_nr), &surf, 4);
}
