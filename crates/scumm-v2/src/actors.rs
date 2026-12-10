//! Actores: puente entre el motor y los crates `maniac-actor` (cajas y
//! caminar) y `costume` (disfraces y animacion).
//!
//! Referencia: ScummVM engines/scumm/actor.cpp (putActor, showActor,
//! hideActor, setActorCostume, startWalkActor, animateActor, walkActors,
//! processActors, animateCostume) y Actor_v2::prepareDrawActorCostume.
//!
//! El estado de verdad de la posicion, la direccion y el movimiento vive en
//! `Actor::w` (el andador del crate); `Actor::x`, `y`, `facing`, `moving` y
//! `walkbox` son copias que se refrescan con `Actor::sync` tras cada
//! operacion, para que el resto del motor las lea sin conocer el crate.

use scumm_costume::{ActorCostume, Costume};
use scumm_actor::{WalkBoxes, WalkSnap};

use crate::engine::{Actor, Engine, NUM_ACTORS};
use crate::vars;

/// Conecta los avisos del andador (cambio de coreografia o de direccion) con
/// el estado del disfraz, como hace costumeDecodeData en ScummVM.
struct Snap<'a> {
    cost: Option<&'a Costume>,
    state: &'a mut ActorCostume,
    facing: i32,
}

impl WalkSnap for Snap<'_> {
    fn walk_step(&mut self, _actor_id: usize, _direction: u8) -> bool {
        // La animacion de andar avanza en animateCostume, no al dar el paso.
        false
    }
    fn repaint(&mut self, _actor_id: usize) {}
    fn speak(&mut self, _actor_id: usize, _x: i32, _y: i32, _color: u8, _text: &[u8]) {}
    fn anim_start(&mut self, _actor_id: usize, frame: u8) {
        if let Some(c) = self.cost {
            self.state.start_chore(c, frame as usize, self.facing);
        }
    }
    fn facing_changed(&mut self, _actor_id: usize, direction: u8) {
        self.facing = scumm_costume::old_dir_to_new_dir(direction as usize);
        if let Some(c) = self.cost {
            self.state.set_direction(c, self.facing);
        }
    }
}

impl Actor {
    /// Copia el estado del andador en los campos que lee el resto del motor.
    pub fn sync(&mut self) {
        self.x = self.w.x();
        self.y = self.w.y();
        self.facing = self.w.facing() as i32;
        self.moving = self.w.is_moving();
        self.walkbox = self.w.current_box().clamp(0, 255) as u8;
    }
}

impl Engine {
    /// Carga (una vez) el disfraz `n`.
    pub fn ensure_costume(&mut self, n: i32) {
        if n <= 0 {
            return;
        }
        let n = n as usize;
        if self.costumes.len() <= n {
            self.costumes.resize_with(n + 1, || None);
        }
        if self.costumes[n].is_none() {
            self.costumes[n] = self.game.indexed(1, n).and_then(Costume::parse);
        }
    }

    /// Actor_v2::isPlayer: VAR(42) <= numero <= VAR(43).
    pub(crate) fn is_player(&self, id: i32) -> bool {
        self.vars.read(42) <= id && id <= self.vars.read(43)
    }

    /// Ejecuta `f` sobre el andador del actor `i` con un Snap enlazado a su
    /// disfraz. Fuera de la sala actual el disfraz no se toca (startAnimActor
    /// exige isInCurrentRoom).
    fn with_walker<R>(
        &mut self,
        i: usize,
        f: impl FnOnce(&mut scumm_actor::Actor, &WalkBoxes, &mut dyn WalkSnap) -> R,
    ) -> R {
        let in_room = self.actors[i].room == self.room as i32;
        let cnum = self.actors[i].costume;
        if in_room {
            self.ensure_costume(cnum);
        }
        let player = self.is_player(i as i32);
        let cost = if in_room && cnum > 0 {
            self.costumes.get(cnum as usize).and_then(|c| c.as_ref())
        } else {
            None
        };
        let a = &mut self.actors[i];
        a.w.set_player(player);
        let facing = a.w.facing() as i32;
        let mut snap = Snap { cost, state: &mut a.cost, facing };
        let r = f(&mut a.w, &self.walk_boxes, &mut snap);
        a.sync();
        a.need_redraw = true;
        r
    }

    fn actor_slot(&self, id: i32) -> Option<usize> {
        if id > 0 && (id as usize) < NUM_ACTORS {
            Some(id as usize)
        } else {
            None
        }
    }

    /// Actor::putActor.
    pub fn put_actor(&mut self, id: i32, x: i32, y: i32, room: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        if self.actors[i].visible && self.room as i32 != room && self.talking_actor == id {
            self.stop_talk();
        }
        self.actors[i].room = room;
        self.with_walker(i, |w, _, _| w.set_pos(x, y));
        if self.vars.read(vars::VAR_EGO) == id {
            self.ego_positioned = true;
        }
        let in_room = self.actor_in_current_room(id);
        if self.actors[i].visible {
            if in_room {
                self.with_walker(i, |w, boxes, snap| {
                    if w.is_moving() {
                        w.stop_moving();
                        let f = w.stand_frame();
                        w.start_anim(f, snap);
                    }
                    w.adjust_actor_pos(boxes, snap);
                });
            } else {
                self.hide_actor(id);
            }
        } else if in_room {
            self.show_actor(id);
        }
        self.full_redraw = true;
    }

    /// Actor::hideActor.
    pub fn hide_actor(&mut self, id: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        if !self.actors[i].visible {
            return;
        }
        self.with_walker(i, |w, _, snap| {
            if w.is_moving() {
                w.stop_moving();
                let f = w.stand_frame();
                w.start_anim(f, snap);
            }
        });
        let a = &mut self.actors[i];
        a.visible = false;
        a.w.set_visible(false);
        a.cost.sound_counter = 0;
        a.need_redraw = false;
        self.full_redraw = true;
    }

    /// Actor::showActor (rama version <= 2).
    pub fn show_actor(&mut self, id: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        if self.room == 0 || self.actors[i].visible {
            return;
        }
        self.actors[i].cost.reset();
        self.with_walker(i, |w, boxes, snap| {
            w.adjust_actor_pos(boxes, snap);
            for f in [w.stand_frame(), w.init_frame(), w.talk_stop_frame()] {
                w.start_anim(f, snap);
            }
            w.stop_moving();
        });
        let a = &mut self.actors[i];
        a.visible = true;
        a.w.set_visible(true);
        a.need_redraw = true;
    }

    /// ScummEngine::showActors.
    pub fn show_actors(&mut self) {
        for id in 1..NUM_ACTORS as i32 {
            if self.actor_in_current_room(id) {
                self.show_actor(id);
            }
        }
    }

    /// Actor::setActorCostume (GF_OLD_BUNDLE).
    pub fn actor_set_costume(&mut self, id: i32, c: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        if self.actors[i].visible {
            self.hide_actor(id);
            self.actors[i].cost.reset();
            self.actors[i].costume = c;
            self.actors[i].w.set_costume(c as u16);
            self.show_actor(id);
        } else {
            self.actors[i].costume = c;
            self.actors[i].w.set_costume(c as u16);
            self.actors[i].cost.reset();
        }
        let a = &mut self.actors[i];
        for (k, p) in a.palette.iter_mut().enumerate() {
            *p = k as u8;
        }
        a.need_redraw = true;
    }

    /// Actor::startWalkActor.
    pub fn actor_start_walk(&mut self, id: i32, dest_x: i32, dest_y: i32, dir: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        if !self.actor_in_current_room(id) {
            self.with_walker(i, |w, _, _| {
                w.set_pos(dest_x, dest_y);
                if dir != -1 {
                    w.face_degrees(dir as u16);
                }
            });
            return;
        }
        self.with_walker(i, |w, boxes, _| w.start_walk_actor(boxes, dest_x, dest_y, dir));
    }

    /// Actor::stopActorMoving.
    pub fn actor_stop_moving(&mut self, id: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        self.with_walker(i, |w, _, _| w.stop_moving());
    }

    /// Actor::setDirection (grados).
    pub fn actor_set_direction(&mut self, id: i32, direction: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        let d = direction.rem_euclid(360) as u16;
        self.with_walker(i, |w, _, snap| w.set_direction_with(d, snap));
    }

    /// Actor::turnToDirection (v2: gira paso a paso con MF_TURN).
    pub fn actor_turn_to_direction(&mut self, id: i32, newdir: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        self.with_walker(i, |w, _, _| w.turn_to_degrees(newdir));
    }

    /// Actor::startAnimActor con un frame explicito.
    pub fn actor_start_anim(&mut self, id: i32, frame: u8) {
        let Some(i) = self.actor_slot(id) else { return };
        self.with_walker(i, |w, _, snap| w.start_anim(frame, snap));
    }

    /// Actor::animateActor (version <= 6): los 2 bits bajos son la direccion
    /// y el resto la coreografia.
    pub fn actor_animate(&mut self, id: i32, anim: i32) {
        let Some(i) = self.actor_slot(id) else { return };
        let dir = scumm_costume::old_dir_to_new_dir((anim & 3) as usize);
        let chore = 0x3F - (anim >> 2) + 2;
        self.with_walker(i, |w, _, snap| match chore {
            2 => {
                let f = w.stand_frame();
                w.start_anim(f, snap);
                w.stop_moving();
            }
            3 => {
                w.clear_turn();
                w.set_direction_with(dir as u16, snap);
            }
            4 => w.turn_to_degrees(dir),
            _ => w.start_anim((anim >> 2) as u8, snap),
        });
    }

    /// Frames de hablar (runActorTalkScript sin guion de habla).
    pub fn actor_talk_frame(&mut self, id: i32, start: bool) {
        let Some(i) = self.actor_slot(id) else { return };
        if !self.actor_in_current_room(id) {
            return;
        }
        self.with_walker(i, |w, _, snap| {
            let f = if start { w.talk_start_frame() } else { w.talk_stop_frame() };
            w.start_anim(f, snap);
        });
    }

    /// ScummEngine::walkActors.
    pub fn walk_actors(&mut self) {
        for i in 1..NUM_ACTORS {
            if self.actor_in_current_room(i as i32) {
                self.with_walker(i, |w, boxes, snap| w.update(boxes, snap));
            }
        }
    }

    /// La parte de processActors que no dibuja: animateCostume de cada actor
    /// de la sala (en la v2 _animSpeed es 0, asi que avanza en cada vuelta).
    pub fn animate_actors(&mut self) {
        for i in 1..NUM_ACTORS {
            if !self.actor_in_current_room(i as i32) {
                continue;
            }
            let c = self.actors[i].costume;
            self.ensure_costume(c);
            if let Some(Some(cost)) = self.costumes.get(c.max(0) as usize) {
                if c > 0 && self.actors[i].cost.advance(cost) {
                    self.actors[i].need_redraw = true;
                }
            }
        }
    }

    /// Actores de la sala actual en el orden de dibujo de processActors
    /// (por y creciente; empate estable por numero).
    pub fn sorted_actors(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (1..NUM_ACTORS)
            .filter(|&i| self.actor_in_current_room(i as i32) && self.actors[i].costume > 0)
            .collect();
        v.sort_by_key(|&i| self.actors[i].y);
        v
    }

    /// Tiras de 8 px de sala (primera, ultima) que ocupa el actor dibujado
    /// (los bits de uso de ScummVM). None si no se dibuja.
    pub fn actor_strips(&self, i: usize) -> Option<(i32, i32)> {
        let a = self.actors.get(i)?;
        if !a.visible || a.costume <= 0 {
            return None;
        }
        let cost = self.costumes.get(a.costume as usize)?.as_ref()?;
        let mut layer = scumm_costume::Surface::new(crate::gfx::SCREEN_W as i32, 128);
        layer.clear(scumm_costume::TRANSPARENT);
        let (sx, sy) = scumm_costume::actor_screen_pos(a.x, a.y, a.elevation, a.facing, self.camera_x as i32);
        let remap = cost.remap(&a.palette);
        let out = a.cost.draw(cost, &mut layer, sx, sy, a.facing, &remap)?;
        let b = out.bounds.intersect(&scumm_costume::Rect::surface(&layer));
        if b.is_empty() {
            return None;
        }
        let left = b.left + self.camera_x as i32;
        let right = b.right - 1 + self.camera_x as i32;
        Some((left.div_euclid(8), right.div_euclid(8)))
    }
}
