//! Actor v2: camino por cajas reales, snap to box y destinos inalcanzables.

mod common;

use common::{room_boxes, synth_boxes};
use maniac_actor::{
    new_dir_to_old_dir, old_dir_to_new_dir, Actor, WalkBoxes, WalkSnap, K_INVALID_BOX, MF_IN_LEG,
    MF_LAST_LEG, MF_NEW_LEG, MF_TURN,
};

/// WalkSnap de prueba: cuenta pasos de animacion y repintados.
#[derive(Default)]
struct TestSnap {
    walk_steps: usize,
    repaints: usize,
    anim_starts: Vec<u8>,
    facings: Vec<u8>,
    spoken: Vec<(i32, i32, u8, Vec<u8>)>,
}

impl WalkSnap for TestSnap {
    fn walk_step(&mut self, _actor_id: usize, _direction: u8) -> bool {
        self.walk_steps += 1;
        false
    }

    fn repaint(&mut self, _actor_id: usize) {
        self.repaints += 1;
    }

    fn speak(&mut self, _actor_id: usize, x: i32, y: i32, color: u8, text: &[u8]) {
        self.spoken.push((x, y, color, text.to_vec()));
    }

    fn anim_start(&mut self, _actor_id: usize, frame: u8) {
        self.anim_starts.push(frame);
    }

    fn facing_changed(&mut self, _actor_id: usize, direction: u8) {
        self.facings.push(direction);
    }
}

/// Coloca al actor visible en el centro de una caja y lo ajusta a la caja.
fn actor_in_box(boxes: &WalkBoxes, box_index: usize) -> Actor {
    let mut snap = TestSnap::default();
    let b = boxes.box_at(box_index).expect("caja");
    let mut a = Actor::new(1);
    a.set_costume(1);
    a.set_visible(true);
    a.set_player(true);
    a.put_actor(
        boxes,
        (b.ulx + b.urx) / 2,
        (b.uy + b.ly) / 2,
        &mut snap,
    );
    a
}

#[test]
fn constantes_de_direccion() {
    // util.cpp: oldDirToNewDir = {270, 90, 180, 0}.
    assert_eq!(old_dir_to_new_dir(0), 270);
    assert_eq!(old_dir_to_new_dir(1), 90);
    assert_eq!(old_dir_to_new_dir(2), 180);
    assert_eq!(old_dir_to_new_dir(3), 0);

    for d in 0..4u8 {
        assert_eq!(new_dir_to_old_dir(old_dir_to_new_dir(d)), d);
    }
}

#[test]
fn init_deja_los_valores_de_la_v2() {
    let a = Actor::new(3);
    assert_eq!(a.id(), 3);
    // Actor_v2::initActor: velocidades 1/1 y coreografias 2/0/1/5/4.
    assert_eq!(a.x(), 0);
    assert_eq!(a.y(), 0);
    assert_eq!(a.facing(), 180);
    assert_eq!(a.direction(), 2);
    assert!(!a.is_moving());
    assert_eq!(a.frame(), 0);

    let mut a = Actor::new(1);
    a.init(1);
    assert_eq!(a.facing(), 180);
    a.init(2);
    assert_eq!(a.facing(), 180);
}

#[test]
fn snap_to_box_al_colocar_al_actor() {
    // Sala 01: la caja 1 va de x 8..27, y 58..63.
    let (boxes, _) = room_boxes(1);
    let mut snap = TestSnap::default();
    let mut a = Actor::new(1);
    a.set_costume(1);
    a.set_visible(true);

    // Un punto claramente fuera de toda caja: se ajusta a la mas cercana.
    a.put_actor(&boxes, 12, 100, &mut snap);
    assert_eq!(a.current_box(), boxes.which_box(a.x(), a.y()));
    assert!(a.current_box() >= 0 && a.current_box() != K_INVALID_BOX);
    // Tras el ajuste el actor esta dentro de alguna caja.
    let (dist, _, _) = boxes
        .check_xy_in_box_bounds(a.current_box(), a.x(), a.y())
        .expect("caja valida");
    assert_eq!(dist, 0, "el actor deberia quedar dentro de su caja");
    assert!(!a.is_moving());
}

#[test]
fn camina_de_una_caja_a_otra_y_llega_exactamente() {
    let (boxes, _) = room_boxes(1);
    let mut a = actor_in_box(&boxes, 1);
    let mut snap = TestSnap::default();

    // Destino en la caja 9 (x 103..120, y 64), al otro lado de la sala.
    let target = (110, 64);
    a.walk_to(target.0, target.1);
    assert!(a.is_moving());

    let mut frames = 0;
    while a.is_moving() && frames < 100_000 {
        a.update(&boxes, &mut snap);
        frames += 1;
    }

    assert!(!a.is_moving(), "el actor no deberia seguir moviendose");
    assert_eq!((a.x(), a.y()), target, "el actor debe llegar al destino exacto");
    assert_eq!(a.current_box(), 9, "el actor debe acabar en la caja destino");
    assert_eq!((a.walk_x(), a.walk_y()), target);

    // Pasos razonables: la sala mide 120 unidades de ancho y el actor avanza
    // como mucho una unidad por fotograma y eje.
    assert!(frames > 0 && frames < 5_000, "fotogramas: {}", frames);
    assert!(snap.walk_steps > 0);
    assert!(snap.repaints > 0);
    println!(
        "sala 01: {} fotogramas, {} pasos de animacion, {} repintados",
        frames, snap.walk_steps, snap.repaints
    );
}

#[test]
fn camina_y_gira_al_llegar_con_direccion_final() {
    let (boxes, _) = room_boxes(1);
    let mut a = actor_in_box(&boxes, 1);
    let mut snap = TestSnap::default();

    // startWalkActor con direccion final 90 grados (derecha).
    a.start_walk_actor(&boxes, 110, 64, 90);
    let mut frames = 0;
    while a.is_moving() && frames < 100_000 {
        a.update(&boxes, &mut snap);
        frames += 1;
    }
    assert!(!a.is_moving());
    assert_eq!((a.x(), a.y()), (110, 64));
    assert_eq!(a.facing(), 90, "debe quedarse mirando en la direccion pedida");
    assert_eq!(a.direction(), 1);
}

#[test]
fn walk_to_al_mismo_punto_no_mueve_nada() {
    let (boxes, _) = room_boxes(1);
    let mut a = actor_in_box(&boxes, 1);
    let mut snap = TestSnap::default();
    let pos = (a.x(), a.y());

    a.walk_to(pos.0, pos.1);
    a.update(&boxes, &mut snap);
    assert!(!a.is_moving());
    assert_eq!((a.x(), a.y()), pos);
}

#[test]
fn destino_inalcanzable_no_entra_en_bucle() {
    // Matriz sintetica de 2 cajas sin camino de 0 a 1: el actor se queda en
    // su caja y para.
    let boxes_bytes = [(10u8, 20, 0, 10, 0, 10, 0, 0), (10, 20, 20, 30, 20, 30, 0, 0)];
    let matrix = [0u8, 2, 0xFF, 0xFF, 1, 1];
    let data = synth_boxes(&boxes_bytes, &matrix);
    let boxes = WalkBoxes::parse(&data, 0).expect("parse");

    let mut snap = TestSnap::default();
    let mut a = Actor::new(1);
    a.set_costume(1);
    a.set_visible(true);
    a.put_actor(&boxes, 5, 15, &mut snap);
    assert_eq!(a.current_box(), 0);

    a.walk_to(25, 15);
    let mut frames = 0;
    while a.is_moving() && frames < 10_000 {
        a.update(&boxes, &mut snap);
        frames += 1;
    }

    assert!(!a.is_moving(), "bucle infinito: {} fotogramas", frames);
    assert!(frames < 1_000, "fotogramas: {}", frames);
    // Se queda en la caja de origen, que es donde puede estar.
    assert_eq!(a.current_box(), 0);
}

#[test]
fn sala_sin_cajas_no_entra_en_bucle() {
    // Hay salas reales de Maniac Mansion sin ninguna caja (34, 35, 39...).
    let (boxes, _) = room_boxes(34);
    assert_eq!(boxes.num_boxes(), 0);

    let mut snap = TestSnap::default();
    let mut a = Actor::new(1);
    a.set_costume(1);
    a.set_visible(true);
    a.put_actor(&boxes, 10, 10, &mut snap);
    assert_eq!(a.current_box(), K_INVALID_BOX);

    a.walk_to(20, 20);
    let mut frames = 0;
    while a.is_moving() && frames < 10_000 {
        a.update(&boxes, &mut snap);
        frames += 1;
    }
    assert!(!a.is_moving(), "bucle infinito: {} fotogramas", frames);
}

#[test]
fn stop_moving_y_giro() {
    let (boxes, _) = room_boxes(1);
    let mut a = actor_in_box(&boxes, 1);
    let mut snap = TestSnap::default();

    a.walk_to(110, 64);
    for _ in 0..5 {
        a.update(&boxes, &mut snap);
    }
    assert!(a.is_moving());
    a.stop_moving();
    assert!(!a.is_moving());
    assert_eq!(a.moving_flags(), 0);

    // turnToDirection en la v2 no gira de golpe: pone MF_TURN.
    a.turn_to_direction(1);
    assert_eq!(a.moving_flags() & MF_TURN, MF_TURN);
    let mut frames = 0;
    while a.is_moving() && frames < 1_000 {
        a.update(&boxes, &mut snap);
        frames += 1;
    }
    assert!(!a.is_moving());
    assert_eq!(a.direction(), 1, "debe acabar mirando a la derecha");
    assert!(frames > 0, "el giro no es instantaneo");
}

#[test]
fn face_es_inmediato_y_turn_es_gradual() {
    let (boxes, _) = room_boxes(1);
    let mut snap = TestSnap::default();
    let mut a = Actor::new(1);
    a.set_costume(1);
    a.set_visible(true);
    a.put_actor(&boxes, 12, 60, &mut snap);

    // face() cambia la direccion en el acto.
    a.face(3);
    assert_eq!(a.facing(), 0);
    assert_eq!(a.direction(), 3);

    // turn_to_direction() deja el giro para walkActor.
    a.turn_to_direction(1);
    assert_eq!(a.target_facing(), 90);
    let mut frames = 0;
    while a.is_moving() && frames < 1_000 {
        a.update(&boxes, &mut snap);
        frames += 1;
    }
    assert_eq!(a.facing(), 90);
    assert!(frames >= 1);
}

#[test]
fn flags_de_movimiento_de_la_v2() {
    // startWalkActor en la v2 deja IN_LEG | NEW_LEG.
    let (boxes, _) = room_boxes(1);
    let mut a = actor_in_box(&boxes, 1);
    a.start_walk_actor(&boxes, 110, 64, -1);
    assert_eq!(a.moving_flags() & (MF_IN_LEG | MF_NEW_LEG), MF_IN_LEG | MF_NEW_LEG);
    assert_eq!(a.moving_flags() & MF_LAST_LEG, 0);
    assert!(a.is_moving());
}

#[test]
fn say_usa_el_puente_de_habla() {
    let (boxes, _) = room_boxes(1);
    let mut snap = TestSnap::default();
    let mut a = actor_in_box(&boxes, 1);

    a.say(b"Hola", &mut snap);
    assert_eq!(snap.spoken.len(), 1);
    let (x, y, color, text) = &snap.spoken[0];
    // _talkPosX/_talkPosY por defecto y _talkColor = 15.
    assert_eq!((*x, *y), (0, -80));
    assert_eq!(*color, 15);
    assert_eq!(text, b"Hola");
    // talkStartFrame de la v2 = 5.
    assert!(snap.anim_starts.contains(&5));
}
