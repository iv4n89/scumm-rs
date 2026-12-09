//! Actor de SCUMM v2 — Maniac Mansion V2 (DOS/EGA).
//!
//! Port de engines/scumm/actor.cpp limitado a lo que usa `_game.version <= 2`:
//!
//! * Actor::initActor (actor.cpp:163), Actor_v3::initActor (237) y
//!   Actor_v2::initActor (229).
//! * Actor::startWalkActor (850), rama `version <= 2`.
//! * Actor_v2::walkActor (1249) — el bucle de movimiento de la v2.
//! * Actor_v3::calcMovementFactor (578), que es el que hereda la v2, con la
//!   rama final `version <= 2`.
//! * Actor_v2::actorWalkStep (684) — un paso de camino por fotograma.
//! * Actor::adjustActorPos (2090) y Actor::putActor (1730).
//! * Actor::setDirection (1577), Actor::turnToDirection (1674),
//!   Actor::updateActorDirection (1544) y Actor_v2::remapDirection (1511).
//! * Actor::startWalkAnim (916) y Actor::startAnimActor (2692).
//! * Actor::stopActorMoving (482), Actor::setBox (416).
//!
//! Queda fuera a proposito todo lo que dibuja: el disfraz (costume.cpp,
//! base-costume.cpp), el repintado del fondo (gfx.cpp) y los scripts de
//! andar/hablar (_walkScript / _talkScript, que en la v2 valen 0).
//!
//! # Unidades
//!
//! Posiciones y cajas en unidades virtuales V12 (x en bloques de 8 pixeles, y
//! en bloques de 2 pixeles), igual que ScummVM v2. Ver el modulo boxes.
//!
//! # Direcciones
//!
//! La API publica usa la direccion v2 de 2 bits (0..3) porque es la que
//! significan `dir` y `facing` en los scripts de la v2; internamente
//! `_facing` se guarda en grados (0/90/180/270) como en ScummVM. La
//! conversion esta en dirs.rs.

use crate::boxes::{Point, WalkBoxes, K_BOX_LOCKED, K_BOX_PLAYER_ONLY, K_INVALID_BOX};
use crate::dirs::{actor_turn_interpolate, new_dir_to_old_dir, old_dir_to_new_dir, remap_direction_v2};
use crate::snap::WalkSnap;

/// MoveFlags (actor.h:49).
pub const MF_NEW_LEG: u8 = 1;
pub const MF_IN_LEG: u8 = 2;
pub const MF_TURN: u8 = 4;
pub const MF_LAST_LEG: u8 = 8;
pub const MF_FROZEN: u8 = 0x80;

/// Numero de actores de la v2 (ScummEngine_v2::_numActors).
pub const NUM_ACTORS: usize = 25;

/// Numero de objetos locales de la v2 (_numLocalObjects).
pub const NUM_LOCAL_OBJECTS: usize = 200;

/// ActorWalkData (actor.h:171), con las cajas como i32 en vez de byte.
#[derive(Clone, Copy, Debug, Default)]
struct WalkData {
    dest: Point,
    destbox: i32,
    /// Direccion final en grados, o -1 si no hay que girar al llegar.
    destdir: i32,
    cur: Point,
    curbox: i32,
    next: Point,
    point3: Point,
    delta_x_factor: i32,
    delta_y_factor: i32,
    xfrac: u16,
    yfrac: u16,
    x_add: u16,
    y_add: u16,
    /// Direccion v2 (0..3) de la pierna actual.
    facing: u8,
}

/// Actor de la v2.
#[derive(Clone, Debug)]
pub struct Actor {
    id: usize,
    pos: Point,
    walkbox: i32,
    moving: u8,
    /// _facing, en grados.
    facing: u16,
    /// _targetFacing, en grados.
    target_facing: u16,
    frame: u8,
    costume: u16,
    room: u8,
    speedx: u32,
    speedy: u32,
    step_x: u32,
    step_threshold: u32,
    /// _facingXYratio: 3 para la v3, 1 para la v1/v2.
    facing_xy_ratio: i32,
    init_frame: u8,
    walk_frame: u8,
    stand_frame: u8,
    talk_start_frame: u8,
    talk_stop_frame: u8,
    walkdata: WalkData,
    visible: bool,
    ignore_boxes: bool,
    ignore_turns: bool,
    need_redraw: bool,
    talk_color: u8,
    talk_pos_x: i32,
    talk_pos_y: i32,
    is_player: bool,
    anim_finished: bool,
    /// startWalkActor pendiente: walk_to() no recibe las cajas, asi que el
    /// ajuste del destino se hace en el primer update().
    pending_walk: Option<(i32, i32, i32)>,
}

impl Actor {
    /// Crea el actor y lo inicializa por completo (initActor(-1), que es lo que
    /// hace ScummEngine::resetScumm en scumm.cpp:2137).
    pub fn new(id: usize) -> Actor {
        let mut a = Actor {
            id,
            pos: Point::default(),
            walkbox: 0,
            moving: 0,
            facing: 180,
            target_facing: 180,
            frame: 0,
            costume: 0,
            room: 0,
            speedx: 8,
            speedy: 2,
            step_x: 1,
            step_threshold: 0,
            facing_xy_ratio: 1,
            init_frame: 1,
            walk_frame: 2,
            stand_frame: 3,
            talk_start_frame: 4,
            talk_stop_frame: 5,
            walkdata: WalkData::default(),
            visible: false,
            ignore_boxes: false,
            ignore_turns: false,
            need_redraw: false,
            talk_color: 15,
            talk_pos_x: 0,
            talk_pos_y: -80,
            is_player: false,
            anim_finished: false,
            pending_walk: None,
        };
        a.init_actor(-1);
        a
    }

    /// initActor(mode) con mode 1 (actor nuevo: sin disfraz, sin sala, en
    /// (0,0), mirando a 180) o 2 (solo la direccion). El modo -1 de ScummVM
    /// esta en init_full().
    pub fn init(&mut self, mode: u8) {
        self.init_actor(mode as i32);
    }

    /// initActor(-1): reinicio completo.
    pub fn init_full(&mut self) {
        self.init_actor(-1);
    }

    fn init_actor(&mut self, mode: i32) {
        // Actor_v3::initActor (actor.cpp:237) va antes que el de la base.
        if mode == -1 {
            self.step_x = 1;
            self.step_threshold = 0;
        }

        // Actor::initActor (actor.cpp:163).
        if mode == -1 {
            self.need_redraw = false;
            self.visible = false;
            self.speedx = 8;
            self.speedy = 2;
            self.frame = 0;
            self.walkbox = 0;
            self.walkdata = WalkData::default();
            self.walkdata.point3.x = 32000;
        }

        if mode == 1 || mode == -1 {
            self.costume = 0;
            self.room = 0;
            self.pos = Point { x: 0, y: 0 };
            self.facing = 180;
        } else if mode == 2 {
            self.facing = 180;
        }

        self.talk_color = 15;
        self.talk_pos_x = 0;
        self.talk_pos_y = -80;
        self.target_facing = self.facing;
        self.stop_moving();
        // setActorWalkSpeed(8, 2): con _moving a 0 no recalcula nada.
        self.speedx = 8;
        self.speedy = 2;
        self.ignore_boxes = false;
        self.ignore_turns = false;
        self.init_frame = 1;
        self.walk_frame = 2;
        self.stand_frame = 3;
        self.talk_start_frame = 4;
        self.talk_stop_frame = 5;

        // Actor_v2::initActor (actor.cpp:229).
        self.speedx = 1;
        self.speedy = 1;
        self.init_frame = 2;
        self.walk_frame = 0;
        self.stand_frame = 1;
        self.talk_start_frame = 5;
        self.talk_stop_frame = 4;
    }

    /// Actor::setActorCostume (actor.cpp:3661), sin la parte de dibujo.
    pub fn set_costume(&mut self, costume: u16) {
        self.costume = costume;
    }

    pub fn costume(&self) -> u16 {
        self.costume
    }

    /// Marca si el actor es el jugador.
    ///
    /// En ScummVM v2 es Actor_v2::isPlayer (actor.cpp:3894): VAR(42) <= numero
    /// <= VAR(43). Aqui no hay variables de script, asi que lo fija el
    /// integrador. Solo afecta a las cajas invisibles y a kBoxLocked.
    pub fn set_player(&mut self, is_player: bool) {
        self.is_player = is_player;
    }

    pub fn is_player(&self) -> bool {
        self.is_player
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_ignore_turns(&mut self, ignore: bool) {
        self.ignore_turns = ignore;
    }

    /// Actor::setActorWalkSpeed (actor.cpp:492).
    pub fn set_walk_speed(&mut self, speedx: u32, speedy: u32) {
        self.speedx = speedx;
        self.speedy = speedy;
    }

    /// Pide al actor que ande hasta (x, y) sin direccion final.
    ///
    /// No recibe las cajas, asi que el ajuste del destino
    /// (adjustXYToBeInBox) se aplaza al primer update(). Si se necesita el
    /// comportamiento inmediato de startWalkActor, usar walk_to_in().
    pub fn walk_to(&mut self, x: i32, y: i32) {
        self.pending_walk = Some((x, y, -1));
    }

    /// walk_to() con las cajas a mano: startWalkActor inmediato.
    pub fn walk_to_in(&mut self, boxes: &WalkBoxes, x: i32, y: i32) {
        self.pending_walk = None;
        self.start_walk_actor(boxes, x, y, -1);
    }

    /// Actor::startWalkActor (actor.cpp:850), rama version <= 2.
    ///
    /// dir es la direccion final en grados, o -1 si no hay que girar al
    /// llegar (que es lo que hace o2_walkActorTo).
    pub fn start_walk_actor(&mut self, boxes: &WalkBoxes, dest_x: i32, dest_y: i32, dir: i32) {
        let abr = boxes.adjust_xy_to_be_in_box_search(dest_x, dest_y, self.is_player);

        if self.pos.x == abr.x
            && self.pos.y == abr.y
            && (dir == -1 || self.facing as i32 == dir)
        {
            return;
        }

        self.walkdata.dest = Point { x: abr.x, y: abr.y };
        self.walkdata.destbox = abr.box_index;
        self.walkdata.destdir = dir;
        self.walkdata.point3.x = 32000;
        self.walkdata.curbox = self.walkbox;
        self.moving = (self.moving & !MF_LAST_LEG) | MF_IN_LEG | MF_NEW_LEG;
    }

    /// Actor::stopActorMoving (actor.cpp:482): en la v2 solo pone _moving a 0.
    pub fn stop_moving(&mut self) {
        self.moving = 0;
        self.pending_walk = None;
    }

    /// setDirection con direccion v2 (0..3): giro inmediato.
    pub fn face(&mut self, dir: u8) {
        self.facing = old_dir_to_new_dir(dir);
        self.need_redraw = true;
    }

    /// setDirection con angulo en grados (0/90/180/270), como ScummVM.
    pub fn face_degrees(&mut self, degrees: u16) {
        self.facing = degrees % 360;
        self.need_redraw = true;
    }

    /// turnToDirection con direccion v2 (0..3): giro gradual.
    ///
    /// En la v2 turnToDirection no gira de golpe: pone MF_TURN y el giro se
    /// hace paso a paso en walkActor (actor.cpp:1674).
    pub fn turn_to_direction(&mut self, dir: u8) {
        self.turn_to_degrees(old_dir_to_new_dir(dir) as i32);
    }

    /// turnToDirection con angulo en grados; -1 no hace nada.
    pub fn turn_to_degrees(&mut self, degrees: i32) {
        if degrees == -1 || self.ignore_turns {
            return;
        }
        self.target_facing = degrees as u16;
        self.moving |= MF_TURN;
    }

    /// Un fotograma de actor: walkActor() y el puente de animacion/repintado.
    ///
    /// En ScummVM walkActors() se llama una vez por fotograma (scumm.cpp:3322)
    /// y processActors() dibuja despues.
    pub fn update(&mut self, boxes: &WalkBoxes, snap: &mut dyn WalkSnap) {
        if let Some((x, y, dir)) = self.pending_walk.take() {
            self.start_walk_actor(boxes, x, y, dir);
        }

        self.walk_actor(boxes, snap);

        // Puente de animacion: en la v2 el movimiento no depende del disfraz,
        // pero mientras el actor anda hay que avanzar la animacion de caminar.
        if self.moving & (MF_IN_LEG | MF_NEW_LEG) != 0 && self.moving & MF_TURN == 0 {
            self.anim_finished = snap.walk_step(self.id, self.direction());
        }

        if self.need_redraw {
            snap.repaint(self.id);
            self.need_redraw = false;
        }
    }

    /// Actor_v2::walkActor (actor.cpp:1249).
    fn walk_actor(&mut self, boxes: &WalkBoxes, snap: &mut dyn WalkSnap) {
        if self.moving & MF_TURN != 0 {
            let new_dir = self.update_actor_direction(boxes);
            if self.target_facing == new_dir {
                self.moving &= !MF_TURN;
            }
            self.set_direction(new_dir, snap);
            return;
        }

        if self.moving & MF_NEW_LEG == 0 {
            return;
        }

        if self.moving & MF_IN_LEG == 0 {
            self.actor_walk_step();
            return;
        }

        if self.moving & MF_LAST_LEG != 0 {
            self.moving = MF_TURN;
            self.start_anim_actor(self.stand_frame, snap);
            if self.walkdata.destdir != -1 {
                self.turn_to_degrees(self.walkdata.destdir);
            }
            return;
        }

        // Preparar la siguiente pierna.
        let found_path;
        self.set_box(self.walkdata.curbox);

        if self.walkbox == self.walkdata.destbox {
            found_path = self.walkdata.dest;
            self.moving |= MF_LAST_LEG;
        } else {
            let next_box = boxes.next_box(self.walkbox, self.walkdata.destbox);
            if next_box < 0 {
                self.moving |= MF_LAST_LEG;
                return;
            }

            // No se puede andar a traves de cajas bloqueadas.
            let flags = boxes.box_flags(next_box as usize);
            if flags & K_BOX_LOCKED != 0
                && !(flags & K_BOX_PLAYER_ONLY != 0 && !self.is_player)
            {
                self.moving |= MF_LAST_LEG;
                self.walkdata.destdir = -1;
            }

            self.walkdata.curbox = next_box;

            // El punto de paso se calcula como el punto de la caja destino mas
            // cercano al actor, y luego el de la caja actual mas cercano a ese.
            let (tx, ty, _) = match boxes.get_closest_pt_on_box(self.walkdata.curbox, self.pos.x, self.pos.y) {
                Some(v) => (v.0, v.1, v.2),
                None => {
                    self.moving |= MF_LAST_LEG;
                    return;
                }
            };
            let (fx, fy, _) = match boxes.get_closest_pt_on_box(self.walkbox, tx, ty) {
                Some(v) => (v.0, v.1, v.2),
                None => {
                    self.moving |= MF_LAST_LEG;
                    return;
                }
            };
            found_path = Point { x: fx, y: fy };
        }

        self.calc_movement_factor(found_path, snap);
    }

    /// Actor_v3::calcMovementFactor (actor.cpp:578), que es el que usa la v2.
    fn calc_movement_factor(&mut self, next: Point, snap: &mut dyn WalkSnap) -> i32 {
        if self.pos == next {
            // Solo la v2 llega aqui con este comportamiento.
            self.moving |= MF_IN_LEG;
            return 0;
        }

        let diff_x = next.x - self.pos.x;
        let diff_y = next.y - self.pos.y;

        // El recalculo de _stepX es exclusivo de la v3.
        // _stepThreshold = MAX(|dy| / _speedy, |dx| / _stepX); las velocidades
        // se acotan a 1 para no dividir entre cero con datos corruptos.
        let speedy = self.speedy.max(1) as i32;
        let step_x = self.step_x.max(1) as i32;
        self.step_threshold = ((diff_y.abs() / speedy) as u32).max((diff_x.abs() / step_x) as u32);

        let mut delta_x_factor = step_x;
        let mut delta_y_factor = speedy;
        if diff_x < 0 {
            delta_x_factor = -delta_x_factor;
        }
        if diff_y < 0 {
            delta_y_factor = -delta_y_factor;
        }

        self.walkdata.x_add = if delta_x_factor != 0 {
            (diff_x / delta_x_factor) as u16
        } else {
            0
        };
        self.walkdata.y_add = if delta_y_factor != 0 {
            (diff_y / delta_y_factor) as u16
        } else {
            0
        };
        self.walkdata.xfrac = self.walkdata.x_add;
        self.walkdata.yfrac = self.walkdata.y_add;
        self.walkdata.cur = self.pos;
        self.walkdata.next = next;
        self.walkdata.delta_x_factor = delta_x_factor;
        self.walkdata.delta_y_factor = delta_y_factor;
        self.walkdata.facing = if diff_x >= 0 {
            if diff_y >= 0 {
                1
            } else {
                0
            }
        } else if diff_y >= 0 {
            2
        } else {
            3
        };

        let old_dir = if diff_y.abs() * self.facing_xy_ratio > diff_x.abs() {
            3 - (if diff_y >= 0 { 1 } else { 0 })
        } else if diff_x >= 0 {
            1
        } else {
            0
        };
        self.target_facing = old_dir_to_new_dir(old_dir);

        // Rama version <= 2: no se llama a actorWalkStep directamente, antes se
        // limpia MF_IN_LEG y se gira si hace falta.
        self.moving &= !MF_IN_LEG;
        if self.facing != self.target_facing {
            self.moving |= MF_TURN;
        }

        if self.walk_frame != self.frame || self.facing != self.target_facing {
            self.start_walk_anim(1, self.facing as i32, snap);
        }

        if self.moving & MF_TURN != 0 {
            0
        } else {
            self.actor_walk_step();
            0
        }
    }

    /// Actor_v2::actorWalkStep (actor.cpp:684): un paso de camino.
    ///
    /// xfrac e yfrac son uint16 en el original, asi que la suma y la resta se
    /// truncan a 16 bits igual que alli.
    fn actor_walk_step(&mut self) {
        self.need_redraw = true;

        let mut xfrac = self.walkdata.xfrac.wrapping_add(self.walkdata.x_add);
        if xfrac as u32 >= self.step_threshold {
            if self.pos.x != self.walkdata.next.x {
                self.pos.x += self.walkdata.delta_x_factor;
            }
            xfrac = (xfrac as u32).wrapping_sub(self.step_threshold) as u16;
        }
        self.walkdata.xfrac = xfrac;

        let mut yfrac = self.walkdata.yfrac.wrapping_add(self.walkdata.y_add);
        if yfrac as u32 >= self.step_threshold {
            if self.pos.y != self.walkdata.next.y {
                self.pos.y += self.walkdata.delta_y_factor;
            }
            yfrac = (yfrac as u32).wrapping_sub(self.step_threshold) as u16;
        }
        self.walkdata.yfrac = yfrac;

        if self.pos == self.walkdata.next {
            self.moving |= MF_IN_LEG;
        }
    }

    /// Actor::updateActorDirection (actor.cpp:1544) con
    /// Actor_v2::remapDirection (actor.cpp:1511).
    ///
    /// La v2 ignora el parametro is_walking: usa _moving & ~MF_TURN para elegir
    /// entre remapTable2 y remapTable3. El bit 0x400 que devuelve el original
    /// siempre esta puesto en la v2, asi que siempre se interpola un paso.
    fn update_actor_direction(&mut self, boxes: &WalkBoxes) -> u16 {
        let walking = self.moving & !MF_TURN != 0;
        let flags = boxes.box_flags(self.walkbox as usize);
        let remapped = remap_direction_v2(
            self.target_facing,
            walking,
            self.walkdata.facing,
            flags,
        );
        self.target_facing = remapped;
        old_dir_to_new_dir(actor_turn_interpolate(
            new_dir_to_old_dir(remapped),
            new_dir_to_old_dir(self.facing),
        ))
    }

    /// Actor::startWalkAnim (actor.cpp:916) sin _walkScript (que en la v2 es 0).
    fn start_walk_anim(&mut self, cmd: i32, angle: i32, snap: &mut dyn WalkSnap) {
        let angle = if angle == -1 { self.facing as i32 } else { angle };

        if cmd == 3 {
            self.turn_to_degrees(angle);
        } else {
            self.set_direction(angle as u16, snap);
        }

        if cmd == 1 {
            let f = self.walk_frame;
            self.start_anim_actor(f, snap);
        } else if cmd == 3 {
            let f = self.stand_frame;
            self.start_anim_actor(f, snap);
        }
    }

    /// Actor::startAnimActor (actor.cpp:2692), sin costumeDecodeData.
    ///
    /// El original exige isInCurrentRoom() y _costume != 0; este crate no
    /// conoce la sala actual, asi que solo se comprueba el disfraz.
    fn start_anim_actor(&mut self, f: u8, snap: &mut dyn WalkSnap) {
        if self.costume != 0 {
            self.need_redraw = true;
            snap.anim_start(self.id, f);
            self.frame = f;
        }
    }

    /// Actor::setDirection (actor.cpp:1577), sin la actualizacion de los
    /// frames del disfraz (que vive en el crate de disfraces).
    fn set_direction(&mut self, direction: u16, snap: &mut dyn WalkSnap) {
        let direction = direction % 360;
        if self.facing == direction {
            return;
        }
        self.facing = direction;
        if self.costume == 0 {
            return;
        }
        self.need_redraw = true;
        snap.facing_changed(self.id, new_dir_to_old_dir(self.facing));
    }

    /// Actor::setBox (actor.cpp:416). setupActorScale es un no-op en la v2
    /// porque getScale devuelve siempre 255 para version <= 3.
    fn set_box(&mut self, box_index: i32) {
        self.walkbox = box_index;
    }

    /// Actor::adjustActorPos (actor.cpp:2090): el "snap to box" de la v2.
    ///
    /// Coloca al actor en la caja mas cercana a su posicion, para la caja
    /// destino y detiene el movimiento. Si la caja tiene flags de direccion
    /// (bits 0-2) el actor gira hacia su propia direccion, que es lo que hace
    /// el original.
    pub fn adjust_actor_pos(&mut self, boxes: &WalkBoxes, snap: &mut dyn WalkSnap) {
        let abr = boxes.adjust_xy_to_be_in_box_search(self.pos.x, self.pos.y, self.is_player);
        self.pos = Point { x: abr.x, y: abr.y };
        self.walkdata.destbox = abr.box_index;
        self.set_box(abr.box_index);
        self.walkdata.dest.x = -1;
        self.stop_moving();

        if self.walkbox != K_INVALID_BOX {
            let flags = boxes.box_flags(self.walkbox as usize);
            if flags & 7 != 0 {
                self.turn_to_degrees(self.facing as i32);
            }
        }
        let _ = snap;
    }

    /// Actor::putActor (actor.cpp:1730) para el caso "en la sala actual".
    ///
    /// Coloca al actor y, si es visible, lo ajusta a la caja mas cercana.
    pub fn put_actor(&mut self, boxes: &WalkBoxes, x: i32, y: i32, snap: &mut dyn WalkSnap) {
        self.pos = Point { x, y };
        self.need_redraw = true;

        if self.visible {
            if self.moving != 0 {
                self.stop_moving();
                let f = self.stand_frame;
                self.start_anim_actor(f, snap);
            }
            self.adjust_actor_pos(boxes, snap);
        }
    }

    /// Habla: equivalente de talkActor / o2_talkActor para la v2.
    ///
    /// x e y son _talkPosX/_talkPosY, desplazamientos respecto a la posicion
    /// del actor (string.cpp:1074 los suma a la posicion).
    pub fn say(&mut self, text: &[u8], snap: &mut dyn WalkSnap) {
        self.need_redraw = true;
        let f = self.talk_start_frame;
        self.start_anim_actor(f, snap);
        snap.speak(self.id, self.talk_pos_x, self.talk_pos_y, self.talk_color, text);
    }

    // --- Guardado -------------------------------------------------------

    /// Serializa todo el estado del actor como enteros (para partidas
    /// guardadas). El orden lo fija from_words.
    pub fn to_words(&self) -> Vec<i32> {
        let w = &self.walkdata;
        let pw = self.pending_walk;
        vec![
            self.id as i32,
            self.pos.x, self.pos.y,
            self.walkbox,
            self.moving as i32,
            self.facing as i32, self.target_facing as i32,
            self.frame as i32, self.costume as i32, self.room as i32,
            self.speedx as i32, self.speedy as i32,
            self.step_x as i32, self.step_threshold as i32,
            self.facing_xy_ratio,
            self.init_frame as i32, self.walk_frame as i32, self.stand_frame as i32,
            self.talk_start_frame as i32, self.talk_stop_frame as i32,
            w.dest.x, w.dest.y, w.destbox, w.destdir,
            w.cur.x, w.cur.y, w.curbox,
            w.next.x, w.next.y, w.point3.x, w.point3.y,
            w.delta_x_factor, w.delta_y_factor,
            w.xfrac as i32, w.yfrac as i32, w.x_add as i32, w.y_add as i32,
            w.facing as i32,
            self.visible as i32, self.ignore_boxes as i32, self.ignore_turns as i32,
            self.need_redraw as i32, self.talk_color as i32,
            self.talk_pos_x, self.talk_pos_y,
            self.is_player as i32, self.anim_finished as i32,
            pw.is_some() as i32,
            pw.map(|p| p.0).unwrap_or(0), pw.map(|p| p.1).unwrap_or(0), pw.map(|p| p.2).unwrap_or(0),
        ]
    }

    /// Inverso de to_words. Devuelve false si el tamano no cuadra.
    pub fn from_words(&mut self, v: &[i32]) -> bool {
        if v.len() != Self::WORDS {
            return false;
        }
        let mut it = v.iter().copied();
        let mut n = || it.next().unwrap_or(0);
        self.id = n() as usize;
        self.pos = Point { x: n(), y: n() };
        self.walkbox = n();
        self.moving = n() as u8;
        self.facing = n() as u16;
        self.target_facing = n() as u16;
        self.frame = n() as u8;
        self.costume = n() as u16;
        self.room = n() as u8;
        self.speedx = n() as u32;
        self.speedy = n() as u32;
        self.step_x = n() as u32;
        self.step_threshold = n() as u32;
        self.facing_xy_ratio = n();
        self.init_frame = n() as u8;
        self.walk_frame = n() as u8;
        self.stand_frame = n() as u8;
        self.talk_start_frame = n() as u8;
        self.talk_stop_frame = n() as u8;
        let w = &mut self.walkdata;
        w.dest = Point { x: n(), y: n() };
        w.destbox = n();
        w.destdir = n();
        w.cur = Point { x: n(), y: n() };
        w.curbox = n();
        w.next = Point { x: n(), y: n() };
        w.point3 = Point { x: n(), y: n() };
        w.delta_x_factor = n();
        w.delta_y_factor = n();
        w.xfrac = n() as u16;
        w.yfrac = n() as u16;
        w.x_add = n() as u16;
        w.y_add = n() as u16;
        w.facing = n() as u8;
        self.visible = n() != 0;
        self.ignore_boxes = n() != 0;
        self.ignore_turns = n() != 0;
        self.need_redraw = n() != 0;
        self.talk_color = n() as u8;
        self.talk_pos_x = n();
        self.talk_pos_y = n();
        self.is_player = n() != 0;
        self.anim_finished = n() != 0;
        let has = n() != 0;
        let p = (n(), n(), n());
        self.pending_walk = if has { Some(p) } else { None };
        true
    }

    /// Numero de enteros de to_words.
    pub const WORDS: usize = 51;

    // --- Operaciones para el integrador ------------------------------------

    /// Fija _pos sin ajustar a cajas (putActor de un actor fuera de la sala
    /// actual, o restaurar una partida).
    pub fn set_pos(&mut self, x: i32, y: i32) {
        self.pos = Point { x, y };
        self.need_redraw = true;
    }

    /// Fija la caja actual sin mover al actor.
    pub fn set_walkbox(&mut self, box_index: i32) {
        self.set_box(box_index);
    }

    /// Actor::setDirection con notificacion al disfraz.
    pub fn set_direction_with(&mut self, degrees: u16, snap: &mut dyn WalkSnap) {
        self.set_direction(degrees, snap);
    }

    /// Actor::startAnimActor(f) para un actor de la sala actual.
    pub fn start_anim(&mut self, f: u8, snap: &mut dyn WalkSnap) {
        self.start_anim_actor(f, snap);
    }

    /// animateActor, coreografia 3: quita MF_TURN.
    pub fn clear_turn(&mut self) {
        self.moving &= !MF_TURN;
    }

    pub fn init_frame(&self) -> u8 {
        self.init_frame
    }
    pub fn stand_frame(&self) -> u8 {
        self.stand_frame
    }
    pub fn talk_start_frame(&self) -> u8 {
        self.talk_start_frame
    }
    pub fn talk_stop_frame(&self) -> u8 {
        self.talk_stop_frame
    }

    // --- Consultas -------------------------------------------------------

    /// _moving distinto de 0, que es lo que comprueban o2_waitForActor
    /// (script_v2.cpp:687) y o5_getActorMoving.
    ///
    /// Ojo: MF_TURN cuenta como "moviendose", igual que en ScummVM.
    pub fn is_moving(&self) -> bool {
        self.moving != 0 || self.pending_walk.is_some()
    }

    /// Banderas de movimiento crudas.
    pub fn moving_flags(&self) -> u8 {
        self.moving
    }

    /// Caja actual (_walkbox), o K_INVALID_BOX.
    pub fn current_box(&self) -> i32 {
        self.walkbox
    }

    /// Destino del camino (_walkdata.dest).
    pub fn walk_x(&self) -> i32 {
        self.walkdata.dest.x
    }

    pub fn walk_y(&self) -> i32 {
        self.walkdata.dest.y
    }

    /// Posicion real (_pos).
    pub fn x(&self) -> i32 {
        self.pos.x
    }

    pub fn y(&self) -> i32 {
        self.pos.y
    }

    /// Direccion v2 (0..3) en la que mira el actor.
    pub fn direction(&self) -> u8 {
        new_dir_to_old_dir(self.facing)
    }

    /// _facing en grados (0/90/180/270).
    pub fn facing(&self) -> u16 {
        self.facing
    }

    /// _targetFacing en grados.
    pub fn target_facing(&self) -> u16 {
        self.target_facing
    }

    /// Coreografia actual (_frame).
    pub fn frame(&self) -> u8 {
        self.frame
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn set_room(&mut self, room: u8) {
        self.room = room;
    }

    pub fn room(&self) -> u8 {
        self.room
    }

    /// Ultimo valor devuelto por WalkSnap::walk_step.
    pub fn anim_finished(&self) -> bool {
        self.anim_finished
    }

    /// _needRedraw antes de que update() lo limpie.
    pub fn needs_redraw(&self) -> bool {
        self.need_redraw
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn words_roundtrip() {
        let mut a = Actor::new(3);
        a.walk_to(10, 20);
        a.face_degrees(90);
        let v = a.to_words();
        assert_eq!(v.len(), Actor::WORDS);
        let mut b = Actor::new(0);
        assert!(b.from_words(&v));
        assert_eq!(b.to_words(), v);
    }
}
