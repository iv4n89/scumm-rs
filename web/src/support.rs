//! Subsistemas de apoyo del motor: actores, camara, cambio de sala, texto,
//! nombres, sonido y guardado/carga.
//!
//! Referencia: ScummVM engines/scumm/{actor,camera,room,string,resource}.cpp,
//! script.cpp y script_v2.cpp.
//!
//! Convenciones de unidades de SCUMM v2 (ver Actor::getPos en actor.h):
//! la posicion almacenada del actor (`x`, `y`) esta en unidades "gruesas";
//! la posicion en pixeles es `(x * 8, y * 2)` (V12_X_MULTIPLIER /
//! V12_Y_MULTIPLIER). Las cajas de colision y `getObjectXYPos` usan tambien
//! unidades gruesas, mientras que `findObject` y `getActorFromPos` trabajan
//! en pixeles.

use crate::engine::{Engine, NUM_ACTORS, NUM_VERBS};
use crate::gfx::SCREEN_W;
use crate::object::{ObcdBase, V12_X_SHIFT, V12_Y_SHIFT};
use crate::script::{Where, NO_SCRIPT, SS_DEAD, SS_RUNNING};
use crate::vars;

/// Generador pseudoaleatorio determinista.
///
/// ScummVM usa `Common::RandomSource::getRandomNumber(max)`, que devuelve un
/// entero en el intervalo cerrado [0, max]. Aqui se usa xorshift32 con el
/// mismo rango; no se busca reproducir la secuencia exacta del original.
pub struct Rng {
    seed: u32,
}

impl Rng {
    pub fn new() -> Self {
        Rng { seed: 0x2545_F491 }
    }

    pub fn set_seed(&mut self, seed: u32) {
        self.seed = if seed == 0 { 0x2545_F491 } else { seed };
    }

    pub fn get_random_number(&mut self, max: i32) -> i32 {
        if max <= 0 {
            return 0;
        }
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x % (max as u32 + 1)) as i32
    }
}

impl Default for Rng {
    fn default() -> Self {
        Rng::new()
    }
}

/// Numero de guion del script de entrada de sala (kScriptNumENCD).
pub const SCRIPT_NUM_ENCD: i32 = 10002;
/// Numero de guion del script de salida de sala (kScriptNumEXCD).
pub const SCRIPT_NUM_EXCD: i32 = 10001;
/// Guion de la frase (SENTENCE_SCRIPT).
pub const SENTENCE_SCRIPT: i32 = 2;
/// Guion de arranque (bootscript) de Maniac Mansion v2.
///
/// Verificado sobre los datos: el guion global 1 empieza por
/// `1a 0b 19 00` (VAR_NUM_ACTOR = 25) y `1a 00 03 00` (VAR_EGO = 3).
pub const BOOTSCRIPT: usize = 1;
/// Guion que se lanza al entrar con `loadRoomWithEgo`.
pub const ROOM_ENTRY_SCRIPT: usize = 5;

/// Preposiciones en ingles (drawPreposition).
/// drawPreposition de ScummVM, fila de ES_ESP (la version de estos datos).
pub const PREPOSITIONS: [&str; 5] = [" ", " en", " con", " en", " a"];

impl Engine {
    // --- actores ---------------------------------------------------------

    /// ScummEngine::isValidActor.
    pub fn is_valid_actor(&self, id: i32) -> bool {
        id >= 0 && (id as usize) < NUM_ACTORS && self.actors[id as usize].number == id
    }

    fn actor_index(&self, id: i32) -> Option<usize> {
        if self.is_valid_actor(id) {
            Some(id as usize)
        } else {
            None
        }
    }

    /// Posicion almacenada (unidades gruesas) del actor.
    pub fn actor_pos(&self, id: i32) -> Option<(i32, i32)> {
        let i = self.actor_index(id)?;
        Some((self.actors[i].x, self.actors[i].y))
    }

    /// Actor::getPos: posicion en pixeles.
    pub fn actor_pos_px(&self, id: i32) -> Option<(i32, i32)> {
        let (x, y) = self.actor_pos(id)?;
        Some((x * 8, y * 2))
    }

    pub fn actor_in_current_room(&self, id: i32) -> bool {
        match self.actor_index(id) {
            Some(i) => self.actors[i].room == self.room as i32,
            None => false,
        }
    }

    /// Actor::putActor.
    pub fn put_actor(&mut self, id: i32, x: i32, y: i32, room: i32) {
        let Some(i) = self.actor_index(id) else { return };
        if self.actors[i].visible && self.room as i32 != room && self.talking_actor == id {
            self.stop_talk();
        }
        {
            let a = &mut self.actors[i];
            a.x = x;
            a.y = y;
            a.room = room;
            a.need_redraw = true;
        }
        if self.vars.read(vars::VAR_EGO) == id {
            self.ego_positioned = true;
        }
        let in_room = self.actor_in_current_room(id);
        if self.actors[i].visible {
            if in_room {
                // stopActorMoving + startAnimActor(standFrame); adjustActorPos
                // llegara con la integracion del crate de cajas.
                self.actor_stop_moving(id);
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
        let Some(i) = self.actor_index(id) else { return };
        if !self.actors[i].visible {
            return;
        }
        if self.actors[i].moving {
            self.actor_stop_moving(id);
        }
        let a = &mut self.actors[i];
        a.visible = false;
        a.need_redraw = false;
        self.full_redraw = true;
    }

    /// Actor::showActor.
    pub fn show_actor(&mut self, id: i32) {
        let Some(i) = self.actor_index(id) else { return };
        if self.room == 0 || self.actors[i].visible {
            return;
        }
        let a = &mut self.actors[i];
        a.visible = true;
        a.need_redraw = true;
    }

    /// ScummEngine::showActors.
    pub fn show_actors(&mut self) {
        for id in 1..self.actors.len() as i32 {
            if self.actor_in_current_room(id) {
                self.show_actor(id);
            }
        }
    }

    /// Actor::startWalkActor. De momento el desplazamiento es directo: el
    /// crate de cajas/actor sustituira esta version con el camino por cajas.
    pub fn actor_start_walk(&mut self, id: i32, dest_x: i32, dest_y: i32, dir: i32) {
        let Some(i) = self.actor_index(id) else { return };
        if !self.actor_in_current_room(id) {
            let a = &mut self.actors[i];
            a.x = dest_x;
            a.y = dest_y;
            if dir != -1 {
                a.facing = dir;
            }
            return;
        }
        let a = &mut self.actors[i];
        a.walk_x = dest_x;
        a.walk_y = dest_y;
        a.moving = true;
        if dir != -1 {
            a.target_facing = dir;
        } else {
            a.target_facing = -1;
        }
    }

    pub fn actor_stop_moving(&mut self, id: i32) {
        let Some(i) = self.actor_index(id) else { return };
        let a = &mut self.actors[i];
        a.moving = false;
        a.walk_x = a.x;
        a.walk_y = a.y;
    }

    /// Actor::setDirection (direccion en grados, 0/90/180/270).
    pub fn actor_set_direction(&mut self, id: i32, direction: i32) {
        let Some(i) = self.actor_index(id) else { return };
        let direction = (direction + 360) % 360;
        let a = &mut self.actors[i];
        if a.facing == direction {
            return;
        }
        a.facing = direction;
        a.need_redraw = true;
    }

    /// Actor::turnToDirection.
    pub fn actor_turn_to_direction(&mut self, id: i32, newdir: i32) {
        if newdir == -1 {
            return;
        }
        let Some(i) = self.actor_index(id) else { return };
        self.actors[i].target_facing = newdir;
        // En v2 el giro se hace paso a paso; aqui se aplica directamente.
        self.actor_set_direction(id, newdir);
    }

    /// Actor::faceToObject (variante v2).
    pub fn actor_face_to_object(&mut self, id: i32, obj: i32) {
        if !self.actor_in_current_room(id) {
            return;
        }
        let Some((x2, y2)) = self.get_object_or_actor_xy(obj) else {
            return;
        };
        let Some((px, py)) = self.actor_pos(id) else {
            return;
        };
        let mut dir = if px < x2 { 1 } else { 0 };
        if (px - x2).abs() < 2 {
            dir = if py > y2 { 3 } else { 2 };
        }
        let dir = crate::object::old_dir_to_new_dir(dir);
        self.actor_turn_to_direction(id, dir);
    }

    /// Actor::animateActor: los 2 bits bajos son la direccion y el resto la
    /// coreografia.
    pub fn actor_animate(&mut self, id: i32, anim: i32) {
        let Some(i) = self.actor_index(id) else { return };
        let a = &mut self.actors[i];
        a.anim = anim as u8;
        a.need_redraw = true;
    }

    /// Actor::setActorCostume.
    pub fn actor_set_costume(&mut self, id: i32, costume: i32) {
        let Some(i) = self.actor_index(id) else { return };
        let a = &mut self.actors[i];
        a.costume = costume;
        a.anim = 0;
        a.frame = 0;
        a.need_redraw = true;
    }

    /// Actor::setPalette.
    pub fn actor_set_palette(&mut self, id: i32, idx: i32, val: i32) {
        let Some(i) = self.actor_index(id) else { return };
        if idx < 0 || idx > 15 {
            return;
        }
        let a = &mut self.actors[i];
        a.palette[idx as usize] = (val & 0x0F) as u8;
        a.need_redraw = true;
    }

    pub fn actor_set_elevation(&mut self, id: i32, elevation: i32) {
        let Some(i) = self.actor_index(id) else { return };
        self.actors[i].elevation = elevation;
    }

    /// Avanza un paso a los actores que estan caminando. Version provisional:
    /// el crate de cajas/actor la sustituira por el camino por cajas.
    pub fn update_actors(&mut self) {
        for i in 1..NUM_ACTORS {
            let a = &mut self.actors[i];
            if !a.moving {
                continue;
            }
            let dx = a.walk_x - a.x;
            let dy = a.walk_y - a.y;
            if dx == 0 && dy == 0 {
                a.moving = false;
                a.need_redraw = true;
                continue;
            }
            // Direccion segun el eje dominante (getAngleFromPos de v2).
            let ax = dx * 8;
            let ay = dy * 2;
            a.facing = if ax.abs() > ay.abs() {
                if ax > 0 {
                    90
                } else {
                    270
                }
            } else if ay > 0 {
                0
            } else {
                180
            };
            a.x += dx.signum();
            a.y += dy.signum();
            a.need_redraw = true;
        }
    }

    // --- objetos y actores como un solo espacio de ids --------------------

    /// ScummEngine::objIsActor: en v2 los ids menores que _numActors son
    /// actores.
    pub fn obj_is_actor(&self, obj: i32) -> bool {
        obj < NUM_ACTORS as i32
    }

    /// ScummEngine::getObjectOrActorXY (unidades gruesas).
    pub fn get_object_or_actor_xy(&self, obj: i32) -> Option<(i32, i32)> {
        if self.obj_is_actor(obj) {
            if !self.actor_in_current_room(obj) {
                return None;
            }
            return self.actor_pos(obj);
        }
        match self.where_is_object(obj) {
            None => None,
            Some(Where::Room) => {
                let idx = self.objs.get_object_index(obj)?;
                let od = self.objs.local[idx];
                Some((od.walk_x >> V12_X_SHIFT, od.walk_y >> V12_Y_SHIFT))
            }
            Some(Where::Inventory) => {
                let owner = self.objs.get_owner(obj) as i32;
                if self.obj_is_actor(owner) && self.actor_in_current_room(owner) {
                    self.actor_pos(owner)
                } else {
                    None
                }
            }
            Some(_) => None,
        }
    }

    /// ScummEngine::getObjX.
    pub fn get_obj_x(&self, obj: i32) -> i32 {
        if obj < 1 {
            return 0;
        }
        if self.obj_is_actor(obj) {
            return self.actor_pos(obj).map(|p| p.0).unwrap_or(0);
        }
        self.get_object_or_actor_xy(obj).map(|p| p.0).unwrap_or(-1)
    }

    /// ScummEngine::getObjY.
    pub fn get_obj_y(&self, obj: i32) -> i32 {
        if obj < 1 {
            return 0;
        }
        if self.obj_is_actor(obj) {
            return self.actor_pos(obj).map(|p| p.1).unwrap_or(0);
        }
        self.get_object_or_actor_xy(obj).map(|p| p.1).unwrap_or(-1)
    }

    /// ScummEngine::getDist: distancia de Chebyshev.
    pub fn get_dist(x: i32, y: i32, x2: i32, y2: i32) -> i32 {
        (y - y2).abs().max((x - x2).abs())
    }

    /// ScummEngine::getObjActToObjActDist.
    pub fn get_obj_act_to_obj_act_dist(&self, a: i32, b: i32) -> i32 {
        let Some((x, y)) = self.get_object_or_actor_xy(a) else {
            return 0xFF;
        };
        let Some((x2, y2)) = self.get_object_or_actor_xy(b) else {
            return 0xFF;
        };
        Engine::get_dist(x, y, x2, y2)
    }

    /// ScummEngine::getActorFromPos (pixeles).
    ///
    /// La comprobacion horizontal de ScummVM usa los bits de uso del
    /// framebuffer (la mascara del disfraz dibujado); aqui se aproxima con el
    /// ancho del actor.
    pub fn get_actor_from_pos(&self, x: i32, y: i32) -> i32 {
        let ego = self.vars.read(vars::VAR_EGO);
        for i in 1..NUM_ACTORS as i32 {
            if i == ego {
                continue;
            }
            if !self.actor_in_current_room(i) {
                continue;
            }
            let Some((px, py)) = self.actor_pos_px(i) else {
                continue;
            };
            let y2 = py;
            let y1 = py - 40 * 2;
            let half = (self.actors[i as usize].width / 2).max(4);
            if y >= y1 && y <= y2 && x >= px - half && x <= px + half {
                return i;
            }
        }
        0
    }

    /// ScummEngine::walkActorToObject (v2).
    pub fn walk_actor_to_object(&mut self, actor: i32, obj: i32) {
        let Some((x, y, dir)) = self.objs.get_object_xy_pos(obj) else {
            return;
        };
        self.actor_start_walk(actor, x, y, dir);
    }

    /// ScummEngine_v5::walkActorToActor (rama v2).
    pub fn walk_actor_to_actor(&mut self, actor: i32, to_actor: i32, dist: i32) {
        if !self.actor_in_current_room(actor) || !self.actor_in_current_room(to_actor) {
            return;
        }
        let Some((ax, _)) = self.actor_pos_px(actor) else {
            return;
        };
        let Some((tx, ty)) = self.actor_pos_px(to_actor) else {
            return;
        };
        let dist = dist * 8;
        let mut x = tx;
        if x < ax {
            x += dist;
        } else {
            x -= dist;
        }
        let x = x / 8;
        let y = ty / 2;
        self.actor_start_walk(actor, x, y, -1);
    }

    // --- nombres ---------------------------------------------------------

    /// Lee una cadena terminada en 0 del flujo del guion (loadPtrToResource).
    /// En versiones <= 7, un byte 0xFF consume ademas el byte de codigo.
    pub fn fetch_string(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let c = self.fetch_byte();
            if c == 0 {
                break;
            }
            out.push(c);
            if c == 0xFF {
                out.push(self.fetch_byte());
            }
            if out.len() > 512 {
                break;
            }
        }
        out
    }

    /// ScummEngine::setObjectName (o5_setObjectName).
    pub fn set_object_name(&mut self, obj: i32) {
        let name = self.fetch_string();
        if self.obj_is_actor(obj) {
            return;
        }
        for i in 0..self.new_names.len() {
            if self.new_names[i] == obj {
                self.new_names[i] = 0;
                self.object_name_res[i].clear();
                break;
            }
        }
        let Some(i) = self.new_names.iter().position(|&n| n == 0) else {
            return;
        };
        self.new_names[i] = obj;
        self.object_name_res[i] = name;
    }

    /// ScummEngine::getObjOrActorName.
    pub fn get_obj_or_actor_name(&self, obj: i32) -> Vec<u8> {
        if self.obj_is_actor(obj) {
            return self
                .actor_names
                .get(obj as usize)
                .cloned()
                .unwrap_or_default();
        }
        for (i, &n) in self.new_names.iter().enumerate() {
            if n == obj {
                return self.object_name_res[i].clone();
            }
        }
        // Nombre por defecto: OBCD + desplazamiento de nombre (byte +16 en
        // GF_OLD_BUNDLE).
        let Some((base, off)) = self.objs.obcd(obj) else {
            return Vec::new();
        };
        let blk = self.obcd_bytes(base, off);
        let Some(&name_off) = blk.get(16) else {
            return Vec::new();
        };
        let start = name_off as usize;
        let mut out = Vec::new();
        let mut p = start;
        while p < blk.len() && blk[p] != 0 && out.len() < 64 {
            out.push(blk[p]);
            p += 1;
        }
        out
    }

    // --- camara ----------------------------------------------------------

    /// ScummEngine::setCameraAt: `pos` es el centro de la pantalla.
    pub fn set_camera_at(&mut self, pos: i32) {
        let half = SCREEN_W as i32 / 2;
        if self.camera_mode != CAMERA_FOLLOW_ACTOR || (pos - self.camera_center).abs() > half {
            self.camera_center = pos;
        }
        self.camera_dest = pos;
        self.clamp_camera();
    }

    /// ScummEngine::setCameraAtEx.
    pub fn set_camera_at_ex(&mut self, at: i32) {
        self.camera_mode = CAMERA_NORMAL;
        self.camera_center = at;
        self.set_camera_at(at);
        self.camera_follow = -1;
    }

    /// ScummEngine::panCameraTo.
    pub fn pan_camera_to(&mut self, x: i32) {
        self.camera_dest = x;
        self.camera_mode = CAMERA_PANNING;
        self.camera_follow = -1;
    }

    /// ScummEngine::actorFollowCamera.
    pub fn actor_follow_camera(&mut self, act: i32) {
        if !self.is_valid_actor(act) {
            return;
        }
        self.camera_mode = CAMERA_FOLLOW_ACTOR;
        self.camera_follow = act;
        if !self.actor_in_current_room(act) {
            let room = self.actors[act as usize].room;
            self.start_scene(room, -1, 0);
            self.camera_mode = CAMERA_FOLLOW_ACTOR;
            if let Some((x, _)) = self.actor_pos_px(act) {
                self.camera_center = x;
                self.set_camera_at(x);
            }
        }
        if let Some((x, _)) = self.actor_pos_px(act) {
            let strip = x / 8 - self.camera_x as i32 / 8;
            if strip < 4 || strip > 36 {
                self.set_camera_at(x);
            }
        }
    }

    fn clamp_camera(&mut self) {
        let half = SCREEN_W as i32 / 2;
        let min = self.vars.read(vars::VAR_CAMERA_MIN_X);
        let max = self.vars.read(vars::VAR_CAMERA_MAX_X);
        if self.camera_center < min {
            self.camera_center = min;
        }
        if self.camera_center > max {
            self.camera_center = max;
        }
        if self.camera_center < half {
            self.camera_center = half;
        } else if self.camera_center > self.room_w as i32 - half {
            self.camera_center = self.room_w as i32 - half;
        }
        if self.camera_center < half {
            self.camera_center = half;
        }
        let left = (self.camera_center - half).max(0);
        self.camera_x = left as usize;
    }

    /// ScummEngine::moveCamera: avanza la camara un paso de 8 pixeles.
    pub fn update_camera(&mut self) {
        if self.camera_mode == CAMERA_FOLLOW_ACTOR && self.camera_follow >= 0 {
            if let Some((x, _)) = self.actor_pos_px(self.camera_follow) {
                self.camera_dest = x;
            }
        }
        if self.camera_center != self.camera_dest {
            if self.camera_center < self.camera_dest {
                self.camera_center = (self.camera_center + 8).min(self.camera_dest);
            } else {
                self.camera_center = (self.camera_center - 8).max(self.camera_dest);
            }
            self.clamp_camera();
        }
    }

    // --- cambio de sala --------------------------------------------------

    /// ScummEngine::killScriptsAndResources: solo mueren los guiones de sala,
    /// de objeto flotante y locales; los globales y los de inventario siguen
    /// vivos (por eso el bootscript continua tras `loadRoom`).
    pub fn kill_scripts_and_resources(&mut self) {
        for i in 0..self.vm.slots.len() {
            let w = self.vm.slots[i].where_;
            if w == Where::Room || w == Where::FlObject || w == Where::Local {
                self.vm.slots[i].status = SS_DEAD;
                self.vm.slots[i].number = 0;
            }
        }
        // Nuke local object names: los de objetos sin propietario o de la sala.
        for i in 0..self.new_names.len() {
            let obj = self.new_names[i];
            if obj != 0 {
                let owner = self.objs.get_owner(obj);
                if owner == 0 || owner == crate::object::OF_OWNER_ROOM {
                    self.new_names[i] = 0;
                    self.object_name_res[i].clear();
                }
            }
        }
        self.objs.clear_draw_object_queue();
    }

    /// ScummEngine::runExitScript: ejecuta el EXCD de la sala actual.
    pub fn run_exit_script(&mut self) {
        if self.room == 0 || self.room_blk.is_empty() {
            return;
        }
        self.stop_script(SCRIPT_NUM_EXCD);
        let Some(off) = self.room_script_offset(false) else {
            return;
        };
        self.run_room_script(SCRIPT_NUM_EXCD, off);
    }

    /// Ejecuta el ENCD de la sala actual.
    pub fn run_entry_script(&mut self) {
        if self.room == 0 || self.room_blk.is_empty() {
            return;
        }
        self.stop_script(SCRIPT_NUM_ENCD);
        let Some(off) = self.room_script_offset(true) else {
            return;
        };
        self.run_room_script(SCRIPT_NUM_ENCD, off);
    }

    /// Desplazamiento del ENCD (`true`) o EXCD (`false`) dentro del bloque.
    pub fn room_script_offset(&self, entry: bool) -> Option<usize> {
        let at = if entry { 0x1A } else { 0x18 };
        let blk = &self.room_blk;
        if blk.len() < at + 2 {
            return None;
        }
        let off = u16::from_le_bytes([blk[at], blk[at + 1]]) as usize;
        if off == 0 || off >= blk.len() {
            return None;
        }
        Some(off)
    }

    fn run_room_script(&mut self, number: i32, off: usize) {
        let Some(slot) = self.get_script_slot() else {
            return;
        };
        let s = &mut self.vm.slots[slot];
        s.number = number;
        s.offs = off as u32;
        s.status = SS_RUNNING;
        s.where_ = Where::Room;
        s.freeze_resistant = false;
        s.recursive = false;
        s.freeze_count = 0;
        s.delay = 0;
        s.cycle = 1;
        s.cutscene_override = false;
        self.run_script_nested(slot);
    }

    /// ScummEngine::startScene (ruta de v2: sin efectos de paleta ni HE).
    ///
    /// `ego` es el actor a colocar en el objeto `object` (-1 = ninguno).
    pub fn start_scene(&mut self, room: i32, ego: i32, object: i32) {
        self.stop_talk();
        // ScummVM solo abandona el guion en curso si es de sala, objeto
        // flotante o local; un guion global sigue ejecutandose.
        if self.vm.current != NO_SCRIPT {
            let w = self.vm.slots[self.vm.current].where_;
            if w == Where::Room || w == Where::FlObject || w == Where::Local {
                self.vm.current = NO_SCRIPT;
            }
        }
        self.run_exit_script();
        self.kill_scripts_and_resources();
        // v1/v2 vacian la frase al cambiar de sala.
        self.reset_sentence();
        for id in 1..self.actors.len() as i32 {
            self.hide_actor(id);
        }
        self.full_redraw = true;
        self.vars.write(vars::VAR_ROOM, room);

        let resource = if room >= 0x80 {
            self.resource_mapper[(room & 0x7F) as usize] as i32
        } else {
            room
        };
        if room <= 0 || !self.start_room(resource as usize) {
            // Sala 0 (o inexistente): sin objetos ni guiones de sala.
            self.room = 0;
            self.room_blk.clear();
            self.room_h = 0;
            self.vars.write(vars::VAR_ROOM_RESOURCE, resource.max(0));
            return;
        }
        // start_room guarda el recurso; la sala logica es `room`.
        self.room = room as usize;

        let half = SCREEN_W as i32 / 2;
        self.vars.write(vars::VAR_CAMERA_MIN_X, half);
        self.vars.write(vars::VAR_CAMERA_MAX_X, self.room_w as i32 - half);
        // En v2 la X de la camara NO se reinicia: solo cambia el modo.
        self.camera_mode = CAMERA_NORMAL;
        self.camera_follow = -1;
        // Mantiene camera_x coherente con el centro conservado y la anchura
        // de la nueva sala (moveCamera haria lo mismo en el siguiente ciclo).
        self.clamp_camera();

        if ego >= 0 && object != 0 {
            if let Some((x, y, dir)) = self.objs.get_object_xy_pos(object) {
                self.put_actor(ego, x, y, room);
                self.actor_set_direction(ego, dir + 180);
                self.actor_stop_moving(ego);
            }
        }
        self.show_actors();
        self.ego_positioned = false;
        self.run_entry_script();
    }

    // --- interfaz de usuario --------------------------------------------

    /// ScummEngine_v2::setUserState.
    pub fn set_user_state(&mut self, state: u8) {
        if state & USERSTATE_SET_IFACE != 0 {
            self.user_state = state & USERSTATE_IFACE_ALL;
        }
        if state & USERSTATE_SET_FREEZE != 0 {
            if state & USERSTATE_FREEZE_ON != 0 {
                self.freeze_scripts();
            } else {
                self.unfreeze_scripts();
            }
        }
        if state & USERSTATE_SET_CURSOR != 0 {
            if state & USERSTATE_CURSOR_ON != 0 {
                self.user_put = true;
            } else {
                self.user_put = false;
            }
        }
        self.redraw_verbs();
        self.redraw_inventory();
    }

    /// ScummEngine::getVerbSlot.
    pub fn get_verb_slot(&self, id: i32, mode: u8) -> usize {
        for i in 1..NUM_VERBS {
            // ScummVM compara `saveid`, no `curmode`.
            if self.verbs[i].verbid == id && self.verbs[i].saveid == mode {
                return i;
            }
        }
        0
    }

    /// ScummEngine::killVerb.
    pub fn kill_verb(&mut self, slot: i32) {
        if slot <= 0 || slot as usize >= NUM_VERBS {
            return;
        }
        let v = &mut self.verbs[slot as usize];
        v.verbid = 0;
        v.curmode = 0;
        v.name.clear();
        self.verb_dirty = true;
    }

    pub fn redraw_verbs(&mut self) {
        self.verb_dirty = true;
    }

    /// ScummEngine_v2::runInventoryScript.
    pub fn redraw_inventory(&mut self) {
        self.inventory_dirty = true;
    }

    // --- texto -----------------------------------------------------------

    /// ScummEngine_v2::decodeParseString: lee la cadena del guion y la
    /// convierte al formato moderno (0xFF + codigo).
    pub fn decode_parse_string(&mut self) {
        let mut buffer: Vec<u8> = Vec::with_capacity(256);
        loop {
            let mut c = self.fetch_byte();
            if c == 0 {
                break;
            }
            let insert_space = c & 0x80 != 0;
            c &= 0x7F;
            if c < 8 {
                buffer.push(0xFF);
                buffer.push(c);
                if c > 3 {
                    let arg = self.fetch_byte();
                    buffer.push(arg);
                    buffer.push(0);
                }
            } else {
                buffer.push(c);
            }
            if insert_space {
                buffer.push(b' ');
            }
            if buffer.len() > 480 {
                break;
            }
        }
        self.actor_talk(buffer);
    }

    /// ScummEngine::actorTalk.
    pub fn actor_talk(&mut self, msg: Vec<u8>) {
        let text = self.convert_message_to_string(&msg);
        if self.actor_to_print_str_for == 0xFF {
            self.stop_talk();
            self.talking_actor = 0xFF;
        } else {
            let act = self.actor_to_print_str_for;
            if !self.actor_in_current_room(act) {
                return;
            }
            self.stop_talk();
            self.talking_actor = act;
        }
        self.charset_color = if self.talking_actor > 0x7F {
            self.string_color
        } else {
            self.actors[self.talking_actor as usize].talk_color
        };
        self.talk_text = text;
        self.talk_pos = 0;
        self.talk_timer = 0;
        self.have_msg = 0xFF;
        self.vars.write(vars::VAR_HAVE_MSG, 0xFF);
        self.vars.write(vars::VAR_CHARCOUNT, 0);
        self.vars.write(vars::VAR_TALK_ACTOR, self.talking_actor);
        self.text_dirty = true;
    }

    /// ScummEngine::convertMessageToString (version < 7).
    pub fn convert_message_to_string(&self, msg: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(msg.len());
        let mut i = 0;
        while i < msg.len() {
            let c = msg[i];
            if c == 0xFF {
                if i + 1 >= msg.len() {
                    break;
                }
                let code = msg[i + 1];
                i += 2;
                match code {
                    1 | 2 | 3 | 8 => {
                        out.push(0xFF);
                        out.push(code);
                    }
                    4 | 5 | 6 | 7 => {
                        let mut val = 0i32;
                        if i + 1 < msg.len() {
                            val = msg[i] as i32 | ((msg[i + 1] as i32) << 8);
                            i += 2;
                        }
                        let text = match code {
                            4 => self.vars.read(val as usize).to_string().into_bytes(),
                            5 => self.verb_name(val),
                            6 => self.get_obj_or_actor_name(val),
                            _ => self.string_resource(val),
                        };
                        out.extend_from_slice(&text);
                    }
                    9 | 10 | 12 | 13 | 14 => {
                        out.push(0xFF);
                        out.push(code);
                        if i + 1 < msg.len() {
                            out.push(msg[i]);
                            out.push(msg[i + 1]);
                            i += 2;
                        }
                    }
                    _ => {}
                }
            } else {
                if c != b'@' {
                    out.push(c);
                }
                i += 1;
            }
        }
        out
    }

    fn verb_name(&self, slot: i32) -> Vec<u8> {
        if slot <= 0 || slot as usize >= NUM_VERBS {
            return Vec::new();
        }
        self.verbs[slot as usize].name.clone()
    }

    fn string_resource(&self, _id: i32) -> Vec<u8> {
        Vec::new()
    }

    /// ScummEngine::stopTalk.
    pub fn stop_talk(&mut self) {
        if self.have_msg == 0 {
            return;
        }
        self.have_msg = 0;
        self.talk_text.clear();
        self.talk_pos = 0;
        self.talking_actor = 0xFF;
        self.vars.write(vars::VAR_HAVE_MSG, 0);
        self.text_dirty = true;
    }

    /// Avanza la revelacion de caracteres del mensaje (CharsetRenderer).
    pub fn update_talk(&mut self, delta: u32) {
        if self.have_msg == 0 || self.talk_text.is_empty() {
            return;
        }
        // Provisional: un paso cada 2 ticks de 1/60 s, independiente del
        // ritmo del bucle. Se sustituira por _talkDelay al rehacer el texto.
        self.talk_timer += delta;
        while self.talk_timer >= 2 && self.have_msg != 0 {
            self.talk_timer -= 2;
            if self.talk_pos < self.talk_text.len() {
                self.talk_pos += 1;
                let n = self.vars.read(vars::VAR_CHARCOUNT) + 1;
                self.vars.write(vars::VAR_CHARCOUNT, n);
                self.text_dirty = true;
            } else if self.talk_pos >= self.talk_text.len() + 30 {
                self.stop_talk();
            } else {
                self.talk_pos += 1;
            }
        }
    }

    /// ScummEngine_v2::drawSentence.
    pub fn draw_sentence(&mut self) {
        if self.user_state & USERSTATE_IFACE_SENTENCE == 0 {
            return;
        }
        let verb = self.vars.read(vars::VAR_SENTENCE_VERB);
        let slot = self.get_verb_slot(verb, 0);
        if slot == 0 {
            return;
        }
        let mut buf = self.verbs[slot].name.clone();
        let obj1 = self.vars.read(vars::VAR_SENTENCE_OBJECT1);
        if obj1 > 0 {
            let name = self.get_obj_or_actor_name(obj1);
            if !name.is_empty() {
                buf.push(b' ');
                buf.extend_from_slice(&name);
            }
        }
        let prep = self.vars.read(vars::VAR_SENTENCE_PREPOSITION);
        if prep > 0 && prep <= 4 {
            buf.extend_from_slice(PREPOSITIONS[prep as usize].as_bytes());
        }
        let obj2 = self.vars.read(vars::VAR_SENTENCE_OBJECT2);
        if obj2 > 0 {
            let name = self.get_obj_or_actor_name(obj2);
            if !name.is_empty() {
                buf.push(b' ');
                buf.extend_from_slice(&name);
            }
        }
        // Maximo de 40 caracteres imprimibles (sin contar '@').
        let mut out = Vec::new();
        let mut len = 0;
        for &c in buf.iter() {
            if c != b'@' {
                len += 1;
            }
            if len > 40 {
                break;
            }
            out.push(c);
        }
        self.sentence_buf = out;
        self.text_dirty = true;
    }

    // --- sonido ----------------------------------------------------------

    pub fn start_sound(&mut self, id: i32) {
        if id <= 0 {
            return;
        }
        self.audio_start(id);
        self.vars.write(vars::VAR_LAST_SOUND, id);
    }

    pub fn stop_sound(&mut self, id: i32) {
        self.audio_stop(id);
    }

    pub fn stop_all_sounds(&mut self) {
        self.audio_stop_all();
    }

    pub fn is_sound_running(&self, id: i32) -> bool {
        self.sounds_running.contains(&id)
    }

    // --- guardar / cargar -------------------------------------------------

    /// ScummEngine_v4::o4_saveLoadGame (rama v2).
    pub fn save_load_game(&mut self, a: u8) -> u8 {
        let mut slot = (a & 0x1F) as usize;
        slot += 1; // en v2 los numeros de hueco empiezan en 0
        let sub = a & 0xE0;
        match sub {
            0x00 => 100, // numero de huecos disponibles
            0x20 => 3,   // unidad: disco duro
            0x40 => {
                // cargar
                if self.load_state(slot) {
                    3
                } else {
                    5
                }
            }
            0x80 => {
                // guardar
                if self.save_state(slot) {
                    0
                } else {
                    2
                }
            }
            0xC0 => {
                // existe el fichero?
                if slot < self.save_slots.len() && self.save_slots[slot].is_some() {
                    6
                } else {
                    7
                }
            }
            _ => 0,
        }
    }

    /// Guardado del estado del motor. Devuelve false si no se pudo.
    pub fn save_state(&mut self, slot: usize) -> bool {
        if slot >= self.save_slots.len() {
            return false;
        }
        let blob = crate::save::serialize(self);
        self.save_slots[slot] = Some(blob);
        true
    }

    pub fn load_state(&mut self, slot: usize) -> bool {
        if slot >= self.save_slots.len() {
            return false;
        }
        let Some(blob) = self.save_slots[slot].clone() else {
            return false;
        };
        crate::save::deserialize(self, &blob)
    }

    // --- arranque ---------------------------------------------------------

    /// ScummEngine::restart.
    pub fn restart(&mut self) {
        self.stop_all_sounds();
        self.kill_scripts_and_resources();
        self.stop_talk();
        self.vars.reset();
        if let Some(index) = self.game.index.as_ref() {
            self.objs = crate::object::Objects::new(&index.object_flags);
        }
        self.actors = (0..NUM_ACTORS)
            .map(|i| crate::engine::Actor::new(i as i32))
            .collect();
        self.verbs = vec![crate::engine::VerbSlot::default(); NUM_VERBS];
        self.sentence = vec![crate::engine::SentenceTab::default(); crate::engine::NUM_SENTENCE];
        self.sentence_num = 0;
        self.new_names = vec![0; crate::engine::NUM_NEW_NAMES];
        self.object_name_res = vec![Vec::new(); crate::engine::NUM_NEW_NAMES];
        self.actor_names = vec![Vec::new(); NUM_ACTORS];
        self.room = 0;
        self.room_blk.clear();
        self.full_redraw = true;
        self.run_bootscript();
    }

    /// Ejecuta el guion de arranque (script 2 en Maniac Mansion v2).
    pub fn run_bootscript(&mut self) {
        self.run_script(BOOTSCRIPT, false, false);
    }

    /// Arranca una partida nueva: reinicia el estado y lanza el bootscript.
    pub fn start_game(&mut self) {
        self.restart();
    }
}

/// Constantes de camara (CameraMode de ScummVM).
pub const CAMERA_NORMAL: u8 = 0;
pub const CAMERA_FOLLOW_ACTOR: u8 = 1;
pub const CAMERA_PANNING: u8 = 2;

/// ScummVM: USERSTATE_*.
pub const USERSTATE_SET_FREEZE: u8 = 0x01;
pub const USERSTATE_SET_CURSOR: u8 = 0x02;
pub const USERSTATE_SET_IFACE: u8 = 0x04;
pub const USERSTATE_FREEZE_ON: u8 = 0x08;
pub const USERSTATE_CURSOR_ON: u8 = 0x10;
pub const USERSTATE_IFACE_SENTENCE: u8 = 0x20;
pub const USERSTATE_IFACE_INVENTORY: u8 = 0x40;
pub const USERSTATE_IFACE_VERBS: u8 = 0x80;
pub const USERSTATE_IFACE_ALL: u8 =
    USERSTATE_IFACE_SENTENCE | USERSTATE_IFACE_INVENTORY | USERSTATE_IFACE_VERBS;

/// Marca de objeto del inventario (ObcdBase::Inventory) sin usar.
#[allow(dead_code)]
fn _unused(_b: ObcdBase) {}
