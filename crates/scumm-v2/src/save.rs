//! Guardado y carga del estado del motor.
//!
//! Formato binario propio, versionado. Se serializa todo el estado vivo:
//! variables, objetos (globales y de la sala), inventario, actores (andador y
//! animacion), cajas, maquina de guiones (ranuras, anidamiento y escena),
//! frase, verbos, texto en pantalla, camara, luces y sonidos en curso. Los
//! recursos (fondo, imagenes, disfraces) se reconstruyen al cargar, y el
//! guion de entrada de la sala NO se vuelve a ejecutar.
//!
//! Referencia: ScummVM engines/scumm/saveload.cpp (saveOrLoad) y
//! script_v4.cpp (o4_saveLoadGame).

use crate::engine::{Engine, NUM_ACTORS, NUM_NEW_NAMES, NUM_SENTENCE, NUM_VERBS};
use crate::object::NUM_INVENTORY;
use crate::script::{Where, NO_SCRIPT};
use crate::vars::NUM_VARS;

const MAGIC: u32 = 0x4D4D_5632; // "MMV2"
const VERSION: u32 = 2;

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn u8(&mut self, v: u8) {
        self.out.push(v);
    }
    fn bool(&mut self, v: bool) {
        self.out.push(v as u8);
    }
    fn u32(&mut self, v: u32) {
        self.out.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.out.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u32(v.len() as u32);
        self.out.extend_from_slice(v);
    }
    fn i32s(&mut self, v: &[i32]) {
        self.u32(v.len() as u32);
        for &x in v {
            self.i32(x);
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
    fn bool(&mut self) -> Option<bool> {
        Some(self.u8()? != 0)
    }
    fn u32(&mut self) -> Option<u32> {
        let b = self.data.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(self.u32()? as i32)
    }
    fn len(&mut self) -> Option<usize> {
        let n = self.u32()? as usize;
        if n > self.data.len() {
            return None;
        }
        Some(n)
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.len()?;
        let v = self.data.get(self.pos..self.pos + n)?.to_vec();
        self.pos += n;
        Some(v)
    }
    fn i32s(&mut self) -> Option<Vec<i32>> {
        let n = self.len()?;
        (0..n).map(|_| self.i32()).collect()
    }
}

fn where_to_u8(w: Where) -> u8 {
    match w {
        Where::Global => 0,
        Where::Local => 1,
        Where::Room => 2,
        Where::Inventory => 3,
        Where::FlObject => 4,
    }
}

fn where_from_u8(v: u8) -> Option<Where> {
    Some(match v {
        0 => Where::Global,
        1 => Where::Local,
        2 => Where::Room,
        3 => Where::Inventory,
        4 => Where::FlObject,
        _ => return None,
    })
}

/// Serializa el estado del motor. `from_script` indica que lo pide un guion
/// (o4_saveLoadGame) a mitad de opcode.
pub fn serialize(e: &Engine, from_script: bool) -> Vec<u8> {
    let mut w = Writer { out: Vec::new() };
    w.u32(MAGIC);
    w.u32(VERSION);
    w.u32(e.room as u32);
    w.bool(from_script);
    w.u32(e.vm.result_var as u32);

    // Variables (incluye las de bit).
    w.u32(NUM_VARS as u32);
    for i in 0..NUM_VARS {
        w.i32(e.vars.raw(i));
    }

    // Objetos: tablas globales, objetos de la sala y cola de dibujo.
    w.bytes(&e.objs.state);
    w.bytes(&e.objs.owner);
    w.u32(e.objs.local.len() as u32);
    for od in &e.objs.local {
        w.i32s(&[
            od.obj_nr as i32,
            od.x_pos,
            od.y_pos,
            od.width,
            od.height,
            od.walk_x,
            od.walk_y,
            od.parent as i32,
            od.parentstate as i32,
            od.actordir as i32,
            od.state as i32,
            od.obim_offset as i32,
            od.obcd_offset as i32,
        ]);
    }
    let dq: Vec<i32> = e.objs.draw_queue.iter().map(|&i| i as i32).collect();
    w.i32s(&dq);

    // Inventario.
    for i in 0..NUM_INVENTORY {
        w.i32(e.objs.inventory[i]);
        w.bytes(&e.inventory_code[i]);
    }

    // Actores.
    for i in 0..NUM_ACTORS {
        let a = &e.actors[i];
        w.i32(a.number);
        w.i32(a.room);
        w.i32(a.costume);
        w.u8(a.talk_color);
        w.i32(a.elevation);
        w.bytes(&a.palette);
        w.i32s(&a.sound);
        w.bool(a.visible);
        w.bool(a.need_redraw);
        w.i32(a.width);
        w.i32s(&a.w.to_words());
        let cw: Vec<i32> = a.cost.to_words().iter().map(|&v| v as i32).collect();
        w.i32s(&cw);
        w.bytes(&e.actor_names[i]);
    }

    // Flags de las cajas (o3_setBoxFlags).
    let n = e.walk_boxes.num_boxes();
    let flags: Vec<u8> = (0..n).map(|i| e.walk_boxes.box_flags(i)).collect();
    w.bytes(&flags);

    // Nombres nuevos de objeto.
    for i in 0..NUM_NEW_NAMES {
        w.i32(e.new_names[i]);
        w.bytes(&e.object_name_res[i]);
    }

    // Verbos.
    for i in 0..NUM_VERBS {
        let v = &e.verbs[i];
        w.i32(v.verbid);
        w.u8(v.curmode);
        w.u8(v.color);
        w.u8(v.hicolor);
        w.u8(v.dimcolor);
        w.i32(v.left);
        w.i32(v.top);
        w.i32(v.right);
        w.i32(v.bottom);
        w.i32(v.orig_left);
        w.u8(v.key);
        w.u8(v.saveid);
        w.u8(v.prep);
        w.bool(v.center);
        w.bytes(&v.name);
    }

    // Frase.
    w.u32(e.sentence_num as u32);
    for s in e.sentence.iter() {
        w.i32(s.verb);
        w.i32(s.object_a);
        w.i32(s.object_b);
        w.bool(s.preposition);
        w.u8(s.freeze_count);
    }
    w.bytes(&e.sentence_buf);

    // Maquina de guiones.
    let vm = &e.vm;
    w.u32(vm.slots.len() as u32);
    for s in &vm.slots {
        w.i32(s.number);
        w.u32(s.offs);
        w.u8(s.status);
        w.u8(where_to_u8(s.where_));
        w.bool(s.freeze_resistant);
        w.bool(s.recursive);
        w.u8(s.freeze_count);
        w.i32(s.delay);
        w.u8(s.cycle);
        w.bool(s.cutscene_override);
    }
    w.u32(vm.nest.len() as u32);
    for n in &vm.nest {
        w.i32(n.number);
        w.u32(n.slot as u32);
        w.u8(n.where_.map(where_to_u8).unwrap_or(0xFF));
    }
    w.u32(vm.num_nested as u32);
    w.u32(vm.current as u32);
    w.i32s(&vm.cutscene_data);
    w.u32(vm.cutscene_ptr[0]);
    w.u8(vm.cutscene_script[0]);
    w.u32(vm.cutscene_stack_ptr as u32);

    // Interfaz, camara, luces.
    w.u8(e.user_state);
    w.bool(e.user_put);
    w.u32(e.camera_x as u32);
    w.i32(e.camera_center);
    w.i32(e.camera_dest);
    w.u8(e.camera_mode);
    w.i32(e.camera_follow);
    w.bytes(&e.resource_mapper);
    w.bytes(&e.room_palette);
    w.u8(e.flashlight.0);
    w.u8(e.flashlight.1);
    w.i32(e.cursor_state);
    w.i32(e.inventory_offset);
    w.u32(e.loop_wait);
    w.bool(e.ego_positioned);
    w.u32(e.rng.seed());

    // Texto.
    w.i32(e.talking_actor);
    w.u8(e.have_msg);
    w.u8(e.string_color);
    w.u8(e.charset_color);
    w.i32(e.actor_to_print_str_for);
    w.bytes(&e.charset_buffer);
    w.u32(e.charset_buf_pos as u32);
    w.bool(e.keep_text);
    w.i32(e.msg_count);
    w.i32(e.talk_delay);
    w.i32(e.next_left);
    w.i32(e.next_top);
    w.i32(e.default_text_speed);
    w.bool(e.use_talk_anims);
    w.bool(e.text_has_mask);
    w.bytes(&e.text.surf.data);

    // Sonidos en curso y recursos precargados.
    w.i32s(&e.sounds_running);
    w.bytes(&e.room_preload);

    w.out
}

/// Restaura el estado serializado. Devuelve false si el formato no cuadra;
/// si el fallo llega a mitad de la lectura el motor puede quedar a medias.
///
/// `from_script`: la carga la pide un guion (o4_saveLoadGame); se retoma el
/// guion que estaba en curso en la partida cargada. Si no, la carga ocurre
/// entre dos vueltas del bucle y no queda ningun guion en ejecucion.
pub fn deserialize(e: &mut Engine, blob: &[u8], from_script: bool) -> bool {
    // Validacion previa: no se toca el motor si el blob no es de este formato.
    let mut probe = Reader { data: blob, pos: 0 };
    if probe.u32() != Some(MAGIC) || probe.u32() != Some(VERSION) {
        return false;
    }
    deserialize_inner(e, blob, from_script).is_some()
}

fn deserialize_inner(e: &mut Engine, blob: &[u8], from_script: bool) -> Option<()> {
    let mut r = Reader { data: blob, pos: 8 };
    let room = r.u32()? as usize;
    let saved_from_script = r.bool()?;
    let saved_result_var = r.u32()? as usize;

    // Silencio y texto fuera antes de reconstruir la sala.
    e.audio_stop_all();
    e.stop_talk();
    if !e.start_room(room) {
        return None;
    }

    if r.u32()? as usize != NUM_VARS {
        return None;
    }
    for i in 0..NUM_VARS {
        let v = r.i32()?;
        e.vars.write(i, v);
    }

    let state = r.bytes()?;
    let owner = r.bytes()?;
    if state.len() != e.objs.state.len() || owner.len() != e.objs.owner.len() {
        return None;
    }
    e.objs.state = state;
    e.objs.owner = owner;
    let n = r.u32()? as usize;
    if n != e.objs.local.len() {
        return None;
    }
    for i in 0..n {
        let v = r.i32s()?;
        if v.len() != 13 {
            return None;
        }
        let od = &mut e.objs.local[i];
        od.obj_nr = v[0] as u16;
        od.x_pos = v[1];
        od.y_pos = v[2];
        od.width = v[3];
        od.height = v[4];
        od.walk_x = v[5];
        od.walk_y = v[6];
        od.parent = v[7] as u8;
        od.parentstate = v[8] as u8;
        od.actordir = v[9] as u8;
        od.state = v[10] as u8;
        od.obim_offset = v[11] as u16;
        od.obcd_offset = v[12] as u16;
    }
    e.objs.draw_queue = r.i32s()?.into_iter().map(|i| i.max(0) as usize).collect();

    for i in 0..NUM_INVENTORY {
        e.objs.inventory[i] = r.i32()?;
        e.inventory_code[i] = r.bytes()?;
    }

    for i in 0..NUM_ACTORS {
        let number = r.i32()?;
        let room_a = r.i32()?;
        let costume = r.i32()?;
        let talk_color = r.u8()?;
        let elevation = r.i32()?;
        let palette = r.bytes()?;
        let sound = r.i32s()?;
        let visible = r.bool()?;
        let need_redraw = r.bool()?;
        let width = r.i32()?;
        let walker = r.i32s()?;
        let cost: Vec<u16> = r.i32s()?.into_iter().map(|v| v as u16).collect();
        let name = r.bytes()?;
        if palette.len() != 16 || sound.len() != 4 {
            return None;
        }
        let a = &mut e.actors[i];
        a.number = number;
        a.room = room_a;
        a.costume = costume;
        a.talk_color = talk_color;
        a.elevation = elevation;
        a.palette.copy_from_slice(&palette);
        a.sound.copy_from_slice(&sound);
        a.visible = visible;
        a.need_redraw = need_redraw;
        a.width = width;
        if !a.w.from_words(&walker) || !a.cost.from_words(&cost) {
            return None;
        }
        a.sync();
        e.actor_names[i] = name;
    }
    for i in 0..NUM_ACTORS {
        if e.actors[i].room == room as i32 {
            let c = e.actors[i].costume;
            e.ensure_costume(c);
        }
    }

    let flags = r.bytes()?;
    for (i, f) in flags.into_iter().enumerate() {
        e.walk_boxes.set_box_flags(i, f);
    }

    for i in 0..NUM_NEW_NAMES {
        e.new_names[i] = r.i32()?;
        e.object_name_res[i] = r.bytes()?;
    }

    for i in 0..NUM_VERBS {
        let v = &mut e.verbs[i];
        v.verbid = r.i32()?;
        v.curmode = r.u8()?;
        v.color = r.u8()?;
        v.hicolor = r.u8()?;
        v.dimcolor = r.u8()?;
        v.left = r.i32()?;
        v.top = r.i32()?;
        v.right = r.i32()?;
        v.bottom = r.i32()?;
        v.orig_left = r.i32()?;
        v.key = r.u8()?;
        v.saveid = r.u8()?;
        v.prep = r.u8()?;
        v.center = r.bool()?;
        v.name = r.bytes()?;
    }

    e.sentence_num = (r.u32()? as usize).min(NUM_SENTENCE);
    for i in 0..NUM_SENTENCE {
        let s = &mut e.sentence[i];
        s.verb = r.i32()?;
        s.object_a = r.i32()?;
        s.object_b = r.i32()?;
        s.preposition = r.bool()?;
        s.freeze_count = r.u8()?;
    }
    e.sentence_buf = r.bytes()?;

    let n = r.u32()? as usize;
    if n != e.vm.slots.len() {
        return None;
    }
    for i in 0..n {
        let s = &mut e.vm.slots[i];
        s.number = r.i32()?;
        s.offs = r.u32()?;
        s.status = r.u8()?;
        s.where_ = where_from_u8(r.u8()?)?;
        s.freeze_resistant = r.bool()?;
        s.recursive = r.bool()?;
        s.freeze_count = r.u8()?;
        s.delay = r.i32()?;
        s.cycle = r.u8()?;
        s.cutscene_override = r.bool()?;
    }
    let n = r.u32()? as usize;
    if n != e.vm.nest.len() {
        return None;
    }
    for i in 0..n {
        let nest = &mut e.vm.nest[i];
        nest.number = r.i32()?;
        nest.slot = r.u32()? as usize;
        let wv = r.u8()?;
        nest.where_ = if wv == 0xFF { None } else { Some(where_from_u8(wv)?) };
    }
    e.vm.num_nested = r.u32()? as usize;
    e.vm.current = r.u32()? as usize;
    let cd = r.i32s()?;
    if cd.len() != e.vm.cutscene_data.len() {
        return None;
    }
    e.vm.cutscene_data.copy_from_slice(&cd);
    e.vm.cutscene_ptr[0] = r.u32()?;
    e.vm.cutscene_script[0] = r.u8()?;
    e.vm.cutscene_stack_ptr = r.u32()? as usize;

    e.user_state = r.u8()?;
    e.user_put = r.bool()?;
    e.camera_x = r.u32()? as usize;
    e.camera_center = r.i32()?;
    e.camera_dest = r.i32()?;
    e.camera_mode = r.u8()?;
    e.camera_follow = r.i32()?;
    let rm = r.bytes()?;
    let pal = r.bytes()?;
    if rm.len() != e.resource_mapper.len() || pal.len() != 16 {
        return None;
    }
    e.resource_mapper.copy_from_slice(&rm);
    e.room_palette.copy_from_slice(&pal);
    e.flashlight = (r.u8()?, r.u8()?);
    e.cursor_state = r.i32()?;
    e.inventory_offset = r.i32()?;
    e.loop_wait = r.u32()?;
    e.ego_positioned = r.bool()?;
    e.rng.set_seed(r.u32()?);

    e.talking_actor = r.i32()?;
    e.have_msg = r.u8()?;
    e.string_color = r.u8()?;
    e.charset_color = r.u8()?;
    e.actor_to_print_str_for = r.i32()?;
    e.charset_buffer = r.bytes()?;
    e.charset_buf_pos = r.u32()? as usize;
    e.keep_text = r.bool()?;
    e.msg_count = r.i32()?;
    e.talk_delay = r.i32()?;
    e.next_left = r.i32()?;
    e.next_top = r.i32()?;
    e.default_text_speed = r.i32()?;
    e.use_talk_anims = r.bool()?;
    e.text_has_mask = r.bool()?;
    let surf = r.bytes()?;
    if surf.len() != e.text.surf.data.len() {
        return None;
    }
    e.text.surf.data = surf;

    let sounds = r.i32s()?;
    e.room_preload = r.bytes()?;
    for id in sounds {
        e.audio_start(id);
    }

    if from_script {
        // El guion que hizo el opcode de carga deja de existir: se retoma el
        // que estaba en curso al guardar (ScummVM: getScriptBaseAddress +
        // resetScriptPointer tras loadState).
        e.get_script_base_address();
        e.reset_script_pointer();
        if e.vm.current == NO_SCRIPT {
            // Partida guardada entre vueltas del bucle: no hay guion que retomar.
            e.vm.num_nested = 0;
        }
    } else {
        if saved_from_script && saved_result_var != 0 {
            // La partida se guardo desde el menu del juego: al retomarse, el
            // guion del menu espera el resultado "cargado" (3).
            e.vars.write(saved_result_var, 3);
        }
        e.vm.current = NO_SCRIPT;
        e.vm.num_nested = 0;
    }
    // Partidas guardadas con la camara atascada: actorFollowCamera hacia otra
    // sala perdia a quien seguir (modo seguir, sin actor). Sigue al ego.
    if e.camera_mode == crate::support::CAMERA_FOLLOW_ACTOR && e.camera_follow < 0 {
        e.camera_follow = e.vars.read(crate::vars::VAR_EGO);
    }
    e.verb_dirty = true;
    e.inventory_dirty = true;
    e.full_redraw = true;
    Some(())
}
