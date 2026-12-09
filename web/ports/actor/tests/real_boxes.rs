//! Cajas de salas reales de Maniac Mansion V2.

mod common;

use common::room_boxes;
use maniac_actor::{WalkBoxes, SIZEOF_BOX_V2};

/// Salas con datos reales: 01 (salon), 02, 07 y 15.
const ROOMS: [u32; 4] = [1, 2, 7, 15];

#[test]
fn cabecera_de_sala_correcta() {
    for room in ROOMS {
        let (_, h) = room_boxes(room);
        assert!(h.width > 0 && h.height > 0, "sala {}: tamano {}", room, h.width);
        assert!(h.im00 > 0, "sala {}: im00", room);
        // box_offs es un unico byte en la v2.
        assert!(h.box_offs > 0, "sala {}: box_offs", room);
    }
}

#[test]
fn numero_de_cajas_y_matriz() {
    for room in ROOMS {
        let (boxes, h) = room_boxes(room);
        let num = boxes.num_boxes();
        assert!(num > 0, "sala {}: sin cajas", room);

        // room.cpp:882 — la matriz mide num * (num + 1) bytes.
        assert_eq!(boxes.matrix_size(), num * (num + 1));
        assert_eq!(
            boxes.matrix_bytes().len(),
            num * (num + 1),
            "sala {}: la matriz deberia caber entera en el bloque",
            room
        );

        // La matriz empieza justo detras de las cajas.
        let blk = common::room_block(room).0;
        let start = h.box_offs as usize + 1 + num * SIZEOF_BOX_V2;
        assert_eq!(
            boxes.matrix_bytes(),
            &blk[start..start + num * (num + 1)],
            "sala {}: matriz fuera de sitio",
            room
        );
    }
}

#[test]
fn geometria_de_cajas_coherente() {
    for room in ROOMS {
        let (boxes, _) = room_boxes(room);
        for i in 0..boxes.num_boxes() {
            let b = boxes.box_at(i).expect("caja existente");
            let p = boxes.box_at_pixels(i).expect("caja existente");

            // Ni en unidades V12 ni escaladas a pixeles puede estar la caja
            // del reves.
            assert!(
                b.ulx <= b.urx && b.llx <= b.lrx,
                "sala {} caja {}: x invertida ({},{}) ({},{})",
                room,
                i,
                b.ulx,
                b.urx,
                b.llx,
                b.lrx
            );
            assert!(b.uy <= b.ly, "sala {} caja {}: y invertida", room, i);
            assert!(p.ulx <= p.urx && p.llx <= p.lrx && p.uy <= p.ly);

            // El escalado es x*8 e y*2 (V12_X_MULTIPLIER / V12_Y_MULTIPLIER).
            assert_eq!(p.ulx, b.ulx * 8);
            assert_eq!(p.uy, b.uy * 2);

            // En pixeles la x de las cajas cae dentro del ancho de la sala.
            // Ojo: la y NO tiene por que caber en la altura del bloque. En la
            // sala 02 la caja 2 tiene ly = 67, es decir 134 pixeles con una
            // altura declarada de 128; el suelo de la v2 puede llegar por
            // debajo del area dibujada. El limite util es la altura de la
            // pantalla EGA (200 pixeles).
            let (_, h) = room_boxes(room);
            assert!(
                p.lrx <= h.width as i32,
                "sala {} caja {}: lrx en pixeles {} > ancho {}",
                room,
                i,
                p.lrx,
                h.width
            );
            assert!(
                p.uy >= 0 && p.ly <= 200,
                "sala {} caja {}: y en pixeles fuera de pantalla ({},{})",
                room,
                i,
                p.uy,
                p.ly
            );
        }
    }
}

#[test]
fn which_box_encuentra_el_centro_de_cada_caja() {
    for room in ROOMS {
        let (boxes, _) = room_boxes(room);
        let num = boxes.num_boxes() as i32;
        for i in 0..boxes.num_boxes() {
            let b = boxes.box_at(i).expect("caja existente");
            let cx = (b.ulx + b.urx) / 2;
            let cy = (b.uy + b.ly) / 2;
            let found = boxes.which_box(cx, cy);
            assert!(
                found >= 0 && found < num,
                "sala {} caja {}: centro ({},{}) no cae en ninguna caja (which_box = {})",
                room,
                i,
                cx,
                cy,
                found
            );
        }
    }
}

#[test]
fn which_box_de_un_punto_fuera_de_todas_las_cajas() {
    for room in ROOMS {
        let (boxes, _) = room_boxes(room);
        // Muy por encima del suelo: ninguna caja llega tan arriba.
        assert_eq!(boxes.which_box(0, 0), -1, "sala {}", room);
    }
}

#[test]
fn punto_central_de_la_sala() {
    // El centro geometrico de la sala no tiene por que caer en una caja: las
    // cajas solo cubren el suelo. Se comprueba que la consulta es coherente y
    // se deja constancia del resultado.
    for room in ROOMS {
        let (boxes, h) = room_boxes(room);
        let cx = (h.width as i32 / 2) >> maniac_actor::V12_X_SHIFT;
        let cy = (h.height as i32 / 2) >> maniac_actor::V12_Y_SHIFT;
        let found = boxes.which_box(cx, cy);
        println!(
            "sala {:02}: centro ({},{}) en unidades V12 -> caja {}",
            room, cx, cy, found
        );
        assert!(found == -1 || (found >= 0 && (found as usize) < boxes.num_boxes()));
    }
}

#[test]
fn punto_de_suelo_conocido_cae_en_caja() {
    // El centro de la caja 1 de cada sala es un punto de suelo valido.
    for room in ROOMS {
        let (boxes, _) = room_boxes(room);
        let b = boxes.box_at(1).expect("caja 1");
        let cx = (b.ulx + b.urx) / 2;
        let cy = (b.uy + b.ly) / 2;
        assert!(boxes.which_box(cx, cy) >= 0, "sala {}", room);
    }
}

#[test]
fn flags_y_mascaras_de_los_datos_reales() {
    // En Maniac Mansion V2 las unicas flags que aparecen son 0x00 y 0x05
    // (bits 0-2 = restriccion de direccion) y las mascaras 0x00/0x01/0x03.
    for room in ROOMS {
        let (boxes, _) = room_boxes(room);
        for i in 0..boxes.num_boxes() {
            let flags = boxes.box_flags(i);
            let mask = boxes.box_mask(i);
            assert!(
                flags == 0x00 || flags == 0x05,
                "sala {} caja {}: flags inesperadas 0x{:02X}",
                room,
                i,
                flags
            );
            assert!(
                mask == 0x00 || mask == 0x01 || mask == 0x03,
                "sala {} caja {}: mascara inesperada 0x{:02X}",
                room,
                i,
                mask
            );
            assert_eq!(boxes.box_flags(i), boxes.box_at(i).unwrap().flags);
            assert_eq!(boxes.box_mask(i), boxes.box_at(i).unwrap().mask);
        }
    }
}

#[test]
fn apano_de_get_box_base_addr() {
    // boxes.cpp:482 — pedir la caja numBoxes devuelve la ultima, y la caja
    // invalida no devuelve nada.
    let (boxes, _) = room_boxes(1);
    let num = boxes.num_boxes();
    assert_eq!(boxes.box_flags(num), boxes.box_flags(num - 1));
    assert_eq!(boxes.box_mask(num), boxes.box_mask(num - 1));
    assert_eq!(boxes.box_flags(255), 0);
    assert_eq!(boxes.box_coords(255), None);
}

#[test]
fn parse_rechaza_desplazamientos_invalidos() {
    let blk = common::room_block(1).0;
    assert!(WalkBoxes::parse(&blk, blk.len()).is_err());
    assert!(WalkBoxes::parse(&blk, usize::MAX).is_err());
    // Un bloque vacio no tiene ni el byte de numero de cajas.
    assert!(WalkBoxes::parse(&[], 0).is_err());
}
