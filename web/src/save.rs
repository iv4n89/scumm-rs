//! Guardado y carga del estado del motor.
//!
//! Formato binario propio, versionado. Solo se serializa el estado que el
//! juego puede cambiar: variables, tablas de objetos, actores, sala actual,
//! inventario, nombres, verbos, frase e interfaz. El fondo de la sala y los
//! bloques de recurso se reconstruyen al cargar.

use crate::engine::{Engine, NUM_ACTORS, NUM_NEW_NAMES, NUM_SENTENCE, NUM_VERBS};
use crate::object::NUM_INVENTORY;
use crate::vars::NUM_VARS;

const MAGIC: u32 = 0x4D4D_5632; // "MMV2"
const VERSION: u32 = 1;

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn u8(&mut self, v: u8) {
        self.out.push(v);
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
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
    fn u32(&mut self) -> Option<u32> {
        let mut v = 0u32;
        for i in 0..4 {
            v |= (self.u8()? as u32) << (8 * i);
        }
        Some(v)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(self.u32()? as i32)
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u32()? as usize;
        if self.pos + n > self.data.len() {
            return None;
        }
        let v = self.data[self.pos..self.pos + n].to_vec();
        self.pos += n;
        Some(v)
    }
}

/// Serializa el estado del motor.
pub fn serialize(e: &Engine) -> Vec<u8> {
    let mut w = Writer { out: Vec::new() };
    w.u32(MAGIC);
    w.u32(VERSION);
    w.u32(e.room as u32);

    // Variables.
    w.u32(NUM_VARS as u32);
    for i in 0..NUM_VARS {
        w.i32(e.vars.raw(i));
    }

    // Tablas globales de objetos.
    w.u32(e.objs.state.len() as u32);
    w.out.extend_from_slice(&e.objs.state);
    w.u32(e.objs.owner.len() as u32);
    w.out.extend_from_slice(&e.objs.owner);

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
        w.i32(a.x);
        w.i32(a.y);
        w.i32(a.facing);
        w.u8(a.moving as u8);
        w.i32(a.costume);
        w.u8(a.talk_color);
        w.i32(a.elevation);
        w.u8(a.walkbox);
        w.u8(a.cost.chore() as u8);
        w.u8(a.w.frame());
        for c in a.palette.iter() {
            w.u8(*c);
        }
        for s in a.sound.iter() {
            w.i32(*s);
        }
        w.bytes(&e.actor_names[i]);
    }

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
        w.u8(v.prep);
        w.u8(v.center as u8);
        w.bytes(&v.name);
    }

    // Frase.
    w.u32(e.sentence_num as u32);
    for s in e.sentence.iter() {
        w.i32(s.verb);
        w.i32(s.object_a);
        w.i32(s.object_b);
        w.u8(s.preposition as u8);
        w.u8(s.freeze_count);
    }

    // Interfaz y camara.
    w.u8(e.user_state);
    w.u8(e.user_put as u8);
    w.i32(e.camera_center);
    w.i32(e.camera_dest);
    w.u8(e.camera_mode);
    w.i32(e.camera_follow);
    w.u8(e.string_color);

    // Recursos precargados por la sala (ids de guion y sonido).
    w.bytes(&e.room_preload);

    w.out
}

/// Restaura el estado serializado. Devuelve false si el formato no cuadra.
pub fn deserialize(e: &mut Engine, blob: &[u8]) -> bool {
    match deserialize_inner(e, blob) {
        Some(v) => v,
        None => false,
    }
}

fn deserialize_inner(e: &mut Engine, blob: &[u8]) -> Option<bool> {
    let mut r = Reader { data: blob, pos: 0 };
    if r.u32()? != MAGIC || r.u32()? != VERSION {
        return Some(false);
    }
    let room = r.u32()? as usize;

    let n = r.u32()? as usize;
    if n != NUM_VARS {
        return Some(false);
    }
    for i in 0..NUM_VARS {
        let v = r.i32()?;
        e.vars.write(i, v);
    }

    let n = r.u32()? as usize;
    if n != e.objs.state.len() {
        return Some(false);
    }
    for i in 0..n {
        e.objs.state[i] = r.u8()?;
    }
    let n = r.u32()? as usize;
    if n != e.objs.owner.len() {
        return Some(false);
    }
    for i in 0..n {
        e.objs.owner[i] = r.u8()?;
    }

    for i in 0..NUM_INVENTORY {
        e.objs.inventory[i] = r.i32()?;
        e.inventory_code[i] = r.bytes()?;
    }

    for i in 0..NUM_ACTORS {
        let number = r.i32()?;
        let room_a = r.i32()?;
        let x = r.i32()?;
        let y = r.i32()?;
        let facing = r.i32()?;
        let moving = r.u8()? != 0;
        let costume = r.i32()?;
        let talk_color = r.u8()?;
        let elevation = r.i32()?;
        let walkbox = r.u8()?;
        let _chore = r.u8()?;
        let _frame = r.u8()?;
        let mut palette = [0u8; 16];
        for c in palette.iter_mut() {
            *c = r.u8()?;
        }
        let mut sound = [0i32; 4];
        for s in sound.iter_mut() {
            *s = r.i32()?;
        }
        let name = r.bytes()?;
        let a = &mut e.actors[i];
        a.number = number;
        a.room = room_a;
        // El andador y el disfraz se restauran de forma aproximada: posicion,
        // direccion, caja y disfraz; la animacion se reinicia.
        let _ = moving;
        a.w.stop_moving();
        a.w.set_pos(x, y);
        a.w.face_degrees(facing.rem_euclid(360) as u16);
        a.w.set_walkbox(walkbox as i32);
        a.w.set_costume(costume.max(0) as u16);
        a.cost.reset();
        a.sync();
        a.costume = costume;
        a.talk_color = talk_color;
        a.elevation = elevation;
        a.palette = palette;
        a.sound = sound;
        e.actor_names[i] = name;
    }

    for i in 0..NUM_NEW_NAMES {
        e.new_names[i] = r.i32()?;
        e.object_name_res[i] = r.bytes()?;
    }

    for i in 0..NUM_VERBS {
        let verbid = r.i32()?;
        let curmode = r.u8()?;
        let color = r.u8()?;
        let hicolor = r.u8()?;
        let dimcolor = r.u8()?;
        let left = r.i32()?;
        let top = r.i32()?;
        let right = r.i32()?;
        let bottom = r.i32()?;
        let orig_left = r.i32()?;
        let key = r.u8()?;
        let prep = r.u8()?;
        let center = r.u8()? != 0;
        let name = r.bytes()?;
        let v = &mut e.verbs[i];
        v.verbid = verbid;
        v.curmode = curmode;
        v.color = color;
        v.hicolor = hicolor;
        v.dimcolor = dimcolor;
        v.left = left;
        v.top = top;
        v.right = right;
        v.bottom = bottom;
        v.orig_left = orig_left;
        v.key = key;
        v.prep = prep;
        v.center = center;
        v.name = name;
    }

    e.sentence_num = r.u32()? as usize;
    for i in 0..NUM_SENTENCE {
        let verb = r.i32()?;
        let object_a = r.i32()?;
        let object_b = r.i32()?;
        let preposition = r.u8()? != 0;
        let freeze_count = r.u8()?;
        let s = &mut e.sentence[i];
        s.verb = verb;
        s.object_a = object_a;
        s.object_b = object_b;
        s.preposition = preposition;
        s.freeze_count = freeze_count;
    }

    e.user_state = r.u8()?;
    e.user_put = r.u8()? != 0;
    e.camera_center = r.i32()?;
    e.camera_dest = r.i32()?;
    e.camera_mode = r.u8()?;
    e.camera_follow = r.i32()?;
    e.string_color = r.u8()?;
    e.room_preload = r.bytes()?;

    // Reconstruye la sala y vuelve a lanzar su script de entrada.
    e.kill_scripts_and_resources();
    e.stop_talk();
    if !e.start_room(room) {
        return Some(false);
    }
    e.run_entry_script();
    e.full_redraw = true;
    Some(true)
}
