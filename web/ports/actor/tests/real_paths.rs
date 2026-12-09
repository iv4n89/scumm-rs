//! Matriz de caminos: getNextBox de la v2 sobre datos reales y sinteticos.

mod common;

use common::{room_boxes, synth_boxes};
use maniac_actor::{WalkBoxes, K_INVALID_BOX};

#[test]
fn next_box_sala_01() {
    // Filas reales de la matriz de la sala 01 (10 cajas):
    //   from 0 -> [0,1,1,1,1,1,1,1,1,1]
    //   from 1 -> [0,1,2,2,2,2,2,2,2,2]
    //   from 2 -> [1,1,2,5,5,5,5,5,5,5]
    //   from 7 -> [6,6,6,6,6,6,6,7,8,9]
    //   from 8 -> [7,7,7,7,7,7,7,7,8,7]
    //   from 9 -> [7,7,7,7,7,7,7,7,7,9]
    let (boxes, _) = room_boxes(1);
    assert_eq!(boxes.num_boxes(), 10);
    assert_eq!(boxes.next_box(0, 1), 1);
    assert_eq!(boxes.next_box(0, 5), 1);
    assert_eq!(boxes.next_box(1, 9), 2);
    assert_eq!(boxes.next_box(2, 3), 5);
    assert_eq!(boxes.next_box(7, 9), 9);
    // La caja 8 y la 9 no se tocan: el camino pasa por la 7.
    assert_eq!(boxes.next_box(8, 9), 7);
    assert_eq!(boxes.next_box(9, 8), 7);
}

#[test]
fn next_box_sala_15() {
    //   from 0 -> [0,1,2,2,2,1]
    //   from 5 -> [1,1,2,4,4,5]
    let (boxes, _) = room_boxes(15);
    assert_eq!(boxes.num_boxes(), 6);
    assert_eq!(boxes.next_box(0, 5), 1);
    assert_eq!(boxes.next_box(5, 3), 4);
    assert_eq!(boxes.next_box(0, 2), 2);
}

#[test]
fn next_box_sala_07() {
    //   from 0 -> [0,1,1,1]
    //   from 3 -> [2,2,2,3]
    let (boxes, _) = room_boxes(7);
    assert_eq!(boxes.num_boxes(), 4);
    assert_eq!(boxes.next_box(0, 3), 1);
    assert_eq!(boxes.next_box(3, 0), 2);
}

#[test]
fn next_box_casos_especiales() {
    let (boxes, _) = room_boxes(1);
    // boxes.cpp:736-745.
    assert_eq!(boxes.next_box(3, 3), 3);
    assert_eq!(boxes.next_box(2, K_INVALID_BOX), -1);
    assert_eq!(boxes.next_box(K_INVALID_BOX, 4), 4);
    // Fuera de rango: el original haria un assert; aqui no hay camino.
    assert_eq!(boxes.next_box(10, 1), -1);
    assert_eq!(boxes.next_box(1, 10), -1);
    assert_eq!(boxes.next_box(-1, 1), -1);
}

#[test]
fn siguiente_salto_es_una_caja_valida_y_el_camino_termina() {
    // Seguir la cadena de saltos desde cualquier caja hasta cualquier otra
    // tiene que llegar al destino sin ciclos.
    for room in [1u32, 2, 7, 15] {
        let (boxes, _) = room_boxes(room);
        let num = boxes.num_boxes() as i32;
        for from in 0..num {
            for to in 0..num {
                let mut cur = from;
                let mut steps = 0;
                while cur != to {
                    let next = boxes.next_box(cur, to);
                    assert!(
                        next >= 0 && next < num,
                        "sala {}: sin camino de {} a {} (parado en {})",
                        room,
                        from,
                        to,
                        cur
                    );
                    cur = next;
                    steps += 1;
                    assert!(steps <= num * 4, "sala {}: ciclo de {} a {}", room, from, to);
                }
            }
        }
    }
}

#[test]
fn caja_sin_conexion_devuelve_menos_uno() {
    // Matriz sintetica de 2 cajas donde la fila 0 apunta a 0xFF (sin camino).
    // Disposicion v2: 2 bytes de indice de fila + 2 filas de 2 bytes.
    let boxes_bytes = [(10u8, 20, 0, 10, 0, 10, 0, 0), (10, 20, 20, 30, 20, 30, 0, 0)];
    let matrix = [0u8, 2, /* fila 0 */ 0xFF, 0xFF, /* fila 1 */ 1, 1];
    let data = synth_boxes(&boxes_bytes, &matrix);
    let boxes = WalkBoxes::parse(&data, 0).expect("parse");
    assert_eq!(boxes.num_boxes(), 2);

    // 0 -> 1 no tiene camino.
    assert_eq!(boxes.next_box(0, 1), -1);
    // 1 -> 0 si lo tiene.
    assert_eq!(boxes.next_box(1, 0), 1);
}

#[test]
fn matriz_con_0xff_inicial() {
    // getBoxMatrixBaseAddr (boxes.cpp:700) salta un 0xFF al principio.
    let boxes_bytes = [(10u8, 20, 0, 10, 0, 10, 0, 0), (10, 20, 20, 30, 20, 30, 0, 0)];
    let matrix = [0xFFu8, 0, 2, 0, 1, 1, 1];
    let data = synth_boxes(&boxes_bytes, &matrix);
    let boxes = WalkBoxes::parse(&data, 0).expect("parse");
    assert_eq!(boxes.next_box(0, 1), 1);
}

#[test]
fn matriz_truncada_no_rompe() {
    // Si el bloque se acaba antes de la matriz, los accesos fuera de rango
    // devuelven -1 en vez de leer memoria ajena.
    let boxes_bytes = [(10u8, 20, 0, 10, 0, 10, 0, 0), (10, 20, 20, 30, 20, 30, 0, 0)];
    let data = synth_boxes(&boxes_bytes, &[0u8, 2]);
    let boxes = WalkBoxes::parse(&data, 0).expect("parse");
    assert_eq!(boxes.matrix_size(), 6);
    assert_eq!(boxes.matrix_bytes().len(), 2);
    assert_eq!(boxes.next_box(0, 1), -1);
}
