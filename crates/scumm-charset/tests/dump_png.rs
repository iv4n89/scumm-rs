//! Vuelca a PNG una muestra del alfabeto completo y palabras reales del juego.
//!
//! Codificador PNG mínimo propio (RGB8, bloques deflate sin comprimir).

use scumm_charset::{Font, Surface, FIRST_CHAR, GLYPH_HEIGHT, GLYPH_WIDTH, LAST_CHAR, TRANSPARENT};
use std::fs;
use std::path::PathBuf;

const SCALE: i32 = 4;
const BG: [u8; 3] = [0x00, 0x00, 0xAA]; // azul EGA
const FG: [u8; 3] = [0xFF, 0xFF, 0xFF];

/// Cadenas reales del juego (extraídas de los LFL decodificados).
const GAME_STRINGS: &[&[u8]] = &[
    b"puerta delantera",
    b"llave radiante",
    b"boton rojo",
    b"sillon de piscina",
    b"viscosidad radioactiva",
    b"experimentos.",
    b"Rascacielos.",
    b"matasellar!",
    b"radioactivo",
    b"!AAAAAAAAAAYYYYY!",
    b"Open  Close  Push  Pull",
    b"Give  Pick up  Look at  Talk to",
];

fn out_dir() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out");
    fs::create_dir_all(&d).expect("crear out/");
    d
}

/// Expande la superficie indexada a RGB8 con factor de escala entero.
fn to_rgb(surf: &Surface, scale: i32) -> (i32, i32, Vec<u8>) {
    let (w, h) = (surf.w * scale, surf.h * scale);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let px = surf.get(x / scale, y / scale);
            let c = if px == TRANSPARENT { BG } else { FG };
            rgb.extend_from_slice(&c);
        }
    }
    (w, h, rgb)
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

/// PNG RGB8 con zlib de bloques almacenados (sin compresión).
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

fn write_png(name: &str, surf: &Surface) {
    let (w, h, rgb) = to_rgb(surf, SCALE);
    let png = encode_png(w, h, &rgb);
    assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let path = out_dir().join(name);
    fs::write(&path, &png).expect("escribir PNG");
    assert!(path.metadata().expect("stat").len() > 100);
    println!("escrito {} ({}x{}, {} bytes)", path.display(), w, h, png.len());
}

#[test]
fn dump_alphabet() {
    let f = Font::v2();
    let cols = 16i32;
    let rows = 8i32;
    let pitch = GLYPH_WIDTH + 1;
    let mut surf = Surface::new(cols * pitch + 1, rows * (GLYPH_HEIGHT + 1) + 1);
    for c in FIRST_CHAR..=LAST_CHAR {
        let i = c as i32;
        let (cx, cy) = (1 + (i % cols) * pitch, 1 + (i / cols) * (GLYPH_HEIGHT + 1));
        f.draw_char(&mut surf, cx, cy, c, 15);
    }
    write_png("alphabet.png", &surf);
}

#[test]
fn dump_game_words() {
    let f = Font::v2();
    let line = f.line_height() + 2;
    let maxw = GAME_STRINGS.iter().map(|s| f.string_width(s)).max().unwrap();
    let mut surf = Surface::new(maxw + 2, GAME_STRINGS.len() as i32 * line + 1);
    for (i, s) in GAME_STRINGS.iter().enumerate() {
        f.draw_string(&mut surf, 1, 1 + i as i32 * line, s, 15);
    }
    write_png("words.png", &surf);
}

#[test]
fn dump_spanish_patch() {
    let (en, es) = (Font::v2(), Font::v2_spanish());
    let s: &[u8] = b"$%'=[\\]{|}~";
    let mut surf = Surface::new(s.len() as i32 * 9 + 1, 2 * 10 + 1);
    en.draw_string(&mut surf, 1, 1, s, 15);
    es.draw_string(&mut surf, 1, 11, s, 14);
    write_png("spanish.png", &surf);
}
