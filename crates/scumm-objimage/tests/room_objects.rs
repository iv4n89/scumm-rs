//! Tests contra los objetos de sala reales de Maniac Mansion V2.
//!
//! Los ficheros .LFL ya decodificados (XOR 0xFF quitado) se leen de
//! MANIAC_LFL_DIR, o por defecto de
//! /home/ibetanzos/Projects/maniac/decomp/lfl/decoded.
//!
//! Si el directorio no existe los tests se saltan con un aviso en lugar de
//! fallar, para que el crate siga siendo comprobable sin el juego.

use std::fs;
use std::path::{Path, PathBuf};

use scumm_objimage::{
    object_code_area_start, object_has_image, object_image, object_table, parse_room_objects,
    ObjectImage, RoomObject, Surface, TRANSPARENT,
};

const DEFAULT_DIR: &str = "/home/ibetanzos/Projects/maniac/decomp/lfl/decoded";

/// Salas que pide el encargo.
const REQUIRED_ROOMS: [usize; 6] = [1, 2, 7, 18, 41, 53];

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

fn num_global_objects(dir: &Path) -> usize {
    let d = fs::read(dir.join("00.LFL")).expect("00.LFL");
    u16::from_le_bytes([d[2], d[3]]) as usize
}

fn room_size(room: &[u8]) -> (i32, i32) {
    (
        u16::from_le_bytes([room[4], room[5]]) as i32,
        u16::from_le_bytes([room[6], room[7]]) as i32,
    )
}

fn has_image(room: &[u8], o: &RoomObject) -> bool {
    object_has_image(room, o)
}

#[test]
fn required_rooms_parse() {
    let Some(dir) = data_dir() else { return };
    let nglob = num_global_objects(&dir);
    // (sala, objetos, objetos con imagen) según los datos reales.
    let expected: [(usize, usize, usize); 6] = [
        (1, 19, 16),
        (2, 9, 4),
        (7, 20, 16),
        (18, 27, 19),
        (41, 2, 1),
        (53, 0, 0),
    ];
    for (n, want_objs, want_imgs) in expected {
        let room = room_block(&dir, n).unwrap_or_else(|| panic!("sala {n}"));
        let (rw, rh) = room_size(&room);
        let objs = parse_room_objects(&room);
        assert_eq!(objs.len(), want_objs, "sala {n}: numero de objetos");
        let (obim, obcd) = object_table(&room).expect("tabla de objetos");
        assert_eq!(obim.len(), want_objs);
        assert_eq!(obcd.len(), want_objs);
        for o in &objs {
            assert!(
                (o.obim_offset as usize) < room.len() && (o.obcd_offset as usize) < room.len(),
                "sala {n}: desplazamiento fuera del bloque"
            );
            assert!(o.obj_nr >= 1 && (o.obj_nr as usize) < nglob, "sala {n}: obj_nr");
            assert!(o.width > 0 && o.width <= rw, "sala {n}: ancho {}", o.width);
            assert!(o.height > 0 && o.height <= rh, "sala {n}: alto {}", o.height);
            assert!(o.x_pos >= 0 && o.x_pos < rw, "sala {n}: x {}", o.x_pos);
            assert!(o.y_pos >= 0 && o.y_pos < rh, "sala {n}: y {}", o.y_pos);
            assert!(o.actordir <= 7);
            assert!(o.parentstate == 0 || o.parentstate == 8);
        }
        let imgs = objs.iter().filter(|o| has_image(&room, o)).count();
        assert_eq!(imgs, want_imgs, "sala {n}: objetos con imagen");
        println!("sala {n:2}: {} objetos, {} con imagen", objs.len(), imgs);
    }
}

#[test]
fn required_rooms_images_decode_and_draw() {
    let Some(dir) = data_dir() else { return };
    for n in REQUIRED_ROOMS {
        let room = room_block(&dir, n).unwrap_or_else(|| panic!("sala {n}"));
        let objs = parse_room_objects(&room);
        for o in objs.iter().filter(|o| has_image(&room, o)) {
            let img = object_image(&room, o).expect("imagen del objeto");
            assert_eq!(img.width(), o.width, "sala {n}: ancho");
            assert_eq!(img.height(), o.height, "sala {n}: alto");
            assert!(img.image_len() > 0);
            assert!(img.stream_end() <= room.len());

            // `ObjectImage::parse` resuelve las dimensiones por la tabla.
            let by_off = ObjectImage::parse(&room, o.obim_offset as usize);
            assert!(by_off.is_some(), "sala {n}: parse por desplazamiento");
            let by_off = by_off.unwrap();
            assert_eq!((by_off.width(), by_off.height()), (o.width, o.height));

            // Todos los píxeles son índices de paleta EGA.
            for y in 0..o.height {
                for x in 0..o.width {
                    assert!(img.pixel(x, y) <= 15, "sala {n}: indice de paleta");
                }
            }

            // El dibujado opaco escribe el rectángulo completo dentro del recorte.
            let mut surf = Surface::new(o.width, o.height);
            img.draw(&mut surf, 0, 0, 0, o.width, true);
            for y in 0..o.height {
                for x in 0..o.width {
                    assert_eq!(surf.get(x, y), img.pixel(x, y), "sala {n}: dibujo");
                }
            }
            // Fuera del rango sigue siendo transparente.
            assert_eq!(surf.get(-1, 0), TRANSPARENT);
            assert_eq!(surf.get(o.width, 0), TRANSPARENT);
        }
    }
}

#[test]
fn objects_without_image_are_rejected() {
    let Some(dir) = data_dir() else { return };
    // Sala 1: los objetos 0, 10 y 14 apuntan al inicio del área de código.
    let room = room_block(&dir, 1).expect("sala 1");
    let code_start = object_code_area_start(&room).expect("área de código");
    let objs = parse_room_objects(&room);
    let sin: Vec<&RoomObject> = objs
        .iter()
        .filter(|o| o.obim_offset as usize == code_start)
        .collect();
    assert_eq!(sin.len(), 3, "sala 1: objetos sin imagen");
    for o in sin {
        assert!(!has_image(&room, o));
        assert!(object_image(&room, o).is_none());
        assert!(ObjectImage::parse(&room, o.obim_offset as usize).is_none());
    }

    // Sala 43: los 24 objetos apuntan al área de código.
    let room = room_block(&dir, 43).expect("sala 43");
    let objs = parse_room_objects(&room);
    assert_eq!(objs.len(), 24);
    assert!(objs.iter().all(|o| !has_image(&room, o)));

    // Sala 10: varios objetos comparten la imagen de otro con tamaños distintos.
    let room = room_block(&dir, 10).expect("sala 10");
    let objs = parse_room_objects(&room);
    let con: Vec<&RoomObject> = objs.iter().filter(|o| has_image(&room, o)).collect();
    assert_eq!(con.len(), 7, "sala 10: objetos con imagen");
}

#[test]
fn all_rooms_invariants() {
    let Some(dir) = data_dir() else { return };
    let nglob = num_global_objects(&dir);
    let (mut total, mut con_imagen) = (0usize, 0usize);
    let (mut sin_codigo, mut sin_compartida) = (0usize, 0usize);
    let mut salas = 0usize;
    for n in 1..=53usize {
        let Some(room) = room_block(&dir, n) else { continue };
        salas += 1;
        let (rw, rh) = room_size(&room);
        let objs = parse_room_objects(&room);
        let (_, obcd) = object_table(&room).expect("tabla");
        for o in &objs {
            total += 1;
            assert!((o.obim_offset as usize) < room.len(), "sala {n}: obim");
            assert!((o.obcd_offset as usize) < room.len(), "sala {n}: obcd");
            assert!(o.obj_nr >= 1 && (o.obj_nr as usize) < nglob, "sala {n}: obj_nr");
            assert!(o.width > 0 && o.width <= rw, "sala {n}: ancho");
            assert!(o.height > 0 && o.height <= rh, "sala {n}: alto");
            if has_image(&room, o) {
                con_imagen += 1;
                let img = object_image(&room, o).expect("imagen");
                assert_eq!((img.width(), img.height()), (o.width, o.height));
                assert!(img.stream_end() <= room.len(), "sala {n}: flujo");
            } else if obcd.iter().any(|&c| c as usize == o.obim_offset as usize) {
                // El desplazamiento de imagen coincide con un bloque de código.
                sin_codigo += 1;
            } else {
                // Apunta a la imagen de otro objeto, pero con otras dimensiones:
                // el flujo no cuadra con este objeto.
                sin_compartida += 1;
            }
        }
    }
    println!(
        "salas {salas}, objetos {total}, con imagen {con_imagen}, \
         sin imagen: {sin_codigo} a codigo + {sin_compartida} compartida"
    );
    if salas == 53 {
        assert_eq!(total, 460, "numero total de objetos de sala");
        assert_eq!(con_imagen, 265, "objetos con imagen propia");
        assert_eq!(sin_codigo, 171, "objetos que apuntan a un bloque de codigo");
        assert_eq!(sin_compartida, 24, "objetos que comparten imagen ajena");
    }
}

/// Bloque de sala sintético: 200 bytes y un objeto de 16x8 píxeles.
///
/// Flujo de imagen (19 bytes = 16 columnas de 8 píxeles = 128 píxeles):
///
/// * `[0x05, 0x08]`: run 0 -> byte extra 8, color 5 (columna 0);
/// * 8 x `[0x77]`: 7 píxeles de color 7 cada uno (columnas 1..7);
/// * `[0x11..0x18]`: un píxel de cada color 1..8 (columna 8);
/// * `[0xB8]`: 56 píxeles de dither (columnas 9..15).
///
/// Máscara (2 bytes): `[0x90, 0xA5]` = 16 bytes de máscara 0xA5.
fn synthetic_room() -> Vec<u8> {
    let mut room = vec![0u8; 200];
    room[0..2].copy_from_slice(&200u16.to_le_bytes());
    room[4..6].copy_from_slice(&320u16.to_le_bytes()); // ancho de sala
    room[6..8].copy_from_slice(&128u16.to_le_bytes()); // alto de sala
    room[20] = 1; // numObjects
    // Tabla: imagen en 79, código en 100.
    room[28..30].copy_from_slice(&79u16.to_le_bytes());
    room[30..32].copy_from_slice(&100u16.to_le_bytes());
    let mut stream = vec![0x05u8, 0x08];
    stream.extend_from_slice(&[0x77u8; 8]);
    stream.extend_from_slice(&[0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18]);
    stream.push(0xB8);
    stream.extend_from_slice(&[0x90, 0xA5]);
    assert_eq!(stream.len(), 21);
    room[79..100].copy_from_slice(&stream);
    // OBCD en 100.
    let obcd: [u8; 14] = [
        14, 0, // longitud
        0, 0, // sin usar
        42, 0, // obj_nr
        0, // clase
        1,    // x / 8
        0x82, // y / 8 con bit 7 (parentstate)
        2,    // ancho / 8
        0,    // padre
        3,    // walk_x / 8
        4,    // walk_y / 8
        0x0D, // dirección 5 | alto 8
    ];
    room[100..114].copy_from_slice(&obcd);
    room
}

#[test]
fn synthetic_object_matches_the_documented_format() {
    let room = synthetic_room();
    let objs = parse_room_objects(&room);
    assert_eq!(objs.len(), 1);
    let o = objs[0];
    assert_eq!(o.obj_nr, 42);
    assert_eq!((o.x_pos, o.y_pos), (8, 16));
    assert_eq!((o.width, o.height), (16, 8));
    assert_eq!((o.walk_x, o.walk_y), (24, 32));
    assert_eq!(o.parentstate, 8);
    assert_eq!(o.actordir, 5);
    assert!(has_image(&room, &o));

    let img = ObjectImage::parse(&room, 79).expect("imagen");
    assert_eq!((img.width(), img.height()), (16, 8));
    assert_eq!(img.image_len(), 19);
    assert_eq!(img.mask_len(), 2);
    assert_eq!(img.stream_end(), 100);
    // Columna 0: color 5 (byte extra de longitud). Columnas 1..7: color 7.
    // Columna 8: colores 1..8 por fila. Columnas 9..15: dither de la columna 8.
    for y in 0..8 {
        assert_eq!(img.pixel(0, y), 5, "columna 0, fila {y}");
        for x in 1..8 {
            assert_eq!(img.pixel(x, y), 7, "columna {x}, fila {y}");
        }
        for x in 8..16 {
            assert_eq!(img.pixel(x, y), (y + 1) as u8, "columna {x}, fila {y}");
        }
    }
    // Máscara: 0xA5 = 1010_0101, bit 7 = píxel más a la izquierda.
    assert!(img.has_mask());
    for x in 0..16 {
        for y in 0..8 {
            let bit = matches!(x % 8, 0 | 2 | 5 | 7);
            assert_eq!(img.mask_at(x, y), bit, "mascara x={x} y={y}");
        }
    }
    let mb = img.mask_bytes();
    assert_eq!(mb.len(), 2 * 8);
    assert!(mb.iter().all(|&b| b == 0xA5));
}

#[test]
fn draw_clips_to_the_visible_columns() {
    let room = synthetic_room();
    let img = ObjectImage::parse(&room, 79).expect("imagen");

    // Recorte: solo las columnas de pantalla 4..10 (el objeto está en x = 0).
    let mut surf = Surface::filled(16, 8, 0);
    img.draw(&mut surf, 0, 0, 4, 10, true);
    for x in 0..16 {
        for y in 0..8 {
            let esperado = if (4..10).contains(&x) { img.pixel(x, y) } else { 0 };
            assert_eq!(surf.get(x, y), esperado, "columna {x}, fila {y}");
        }
    }

    // Con desplazamiento: el objeto en x = 3 solo se ve en 4..10 -> columnas
    // 1..7 del objeto.
    let mut surf = Surface::filled(20, 8, 0);
    img.draw(&mut surf, 3, 0, 4, 10, true);
    for x in 0..20 {
        for y in 0..8 {
            let ox = x - 3;
            let visible = (4..10).contains(&x) && (0..16).contains(&ox);
            let esperado = if visible { img.pixel(ox, y) } else { 0 };
            assert_eq!(surf.get(x, y), esperado, "columna {x}, fila {y}");
        }
    }

    // Fuera de la superficie no pasa nada (ni panic).
    let mut surf = Surface::filled(4, 4, 9);
    img.draw(&mut surf, -8, -8, i32::MIN, i32::MAX, false);
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(surf.get(x, y), 9);
        }
    }

    // `draw_masked` solo escribe la silueta.
    let mut surf = Surface::filled(16, 8, 0);
    img.draw_masked(&mut surf, 0, 0, 0, 16, true);
    for y in 0..8 {
        for x in 0..16 {
            let esperado = if img.mask_at(x, y) { img.pixel(x, y) } else { 0 };
            assert_eq!(surf.get(x, y), esperado, "columna {x}, fila {y}");
        }
    }
}

#[test]
fn malformed_blocks_do_not_panic() {
    assert!(parse_room_objects(&[]).is_empty());
    assert!(parse_room_objects(&[0u8; 27]).is_empty());
    assert!(object_table(&[0u8; 27]).is_none());
    // Tabla que no cabe en el bloque.
    let mut room = vec![0u8; 40];
    room[20] = 10;
    assert!(parse_room_objects(&room).is_empty());
    assert!(ObjectImage::parse(&room, 0).is_none());
    assert!(ObjectImage::parse(&room, 9999).is_none());
    assert!(ObjectImage::parse_sized(&room, 0, 0, 8).is_none());
    assert!(ObjectImage::parse_sized(&room, 0, 8, 0).is_none());
    // Un bloque demasiado corto para imagen + máscara sí falla.
    assert!(ObjectImage::parse_sized(&[0u8; 10], 0, 8, 8).is_none());
    assert!(ObjectImage::parse_sized(&room, 0, 4096, 4096).is_none());
}
