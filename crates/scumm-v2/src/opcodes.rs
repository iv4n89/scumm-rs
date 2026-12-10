//! Tabla de opcodes de SCUMM v2 (DOS/EGA).
//!
//! Referencia: ScummVM engines/scumm/script_v2.cpp (`setupOpcodes` y los
//! `o2_*`), script_v5.cpp (los `o5_*` que v2 hereda), script_v3.cpp
//! (`o3_setBoxFlags`) y script_v4.cpp (`o4_saveLoadGame`).
//!
//! Detalles de v2 que no deben perderse:
//!
//! * Los bits 7, 6 y 5 del byte de opcode (PARAM_1, PARAM_2, PARAM_3) deciden
//!   si cada parametro es una variable (un byte de indice) o un literal.
//! * `jumpRelative(cond)` lee un desplazamiento i16 y **salta solo si la
//!   condicion es falsa**; por eso los `if` se escriben como
//!   `jump_relative(condicion)` y los "salta si el bit esta a 1" como
//!   `jump_relative(bit == 0)`.
//! * `getResultPos` lee un byte de indice de variable; `getResultPosIndirect`
//!   usa el valor de la variable leida como indice.
//! * En v2 `o5_isEqual` lee el indice de variable con `fetchScriptByte()`
//!   (no `getResultPos`).
//! * Las posiciones de actor se guardan en unidades gruesas: pixeles = x*8,
//!   y*2 (V12_X_MULTIPLIER / V12_Y_MULTIPLIER).
//! * La familia `ifState` salta cuando el bit esta a 1 (`...On`) o a 0
//!   (`...Off`), segun `ifStateNotZeroCommon` / `ifStateZeroCommon`.

use crate::engine::{
    Engine, SentenceTab, NUM_ACTORS, NUM_SENTENCE, NUM_VERBS, USERSTATE_SET_CURSOR,
    USERSTATE_SET_FREEZE, USERSTATE_SET_IFACE, USERSTATE_FREEZE_ON,
};
use crate::object::{
    K_OBJECT_STATE_INTRINSIC, K_OBJECT_STATE_LOCKED, K_OBJECT_STATE_PICKUPABLE,
    K_OBJECT_STATE_UNTOUCHABLE, NUM_LOCAL_OBJECTS,
};
use crate::script::{Where, NO_SCRIPT, PARAM_1, PARAM_2, PARAM_3, SS_PAUSED};
use crate::support::{
    CAMERA_FOLLOW_ACTOR, SENTENCE_SCRIPT, USERSTATE_CURSOR_ON, USERSTATE_IFACE_SENTENCE,
};
use crate::vars;

/// hicolor de los verbos en v2 (_hiLiteColorVerbArrow).
const VERB_HICOLOR: u8 = 0x0E;
const VERB_COLOR: u8 = 2;
const VERB_DIMCOLOR: u8 = 8;

/// Mapa de teclado de los verbos (o2_verbOps).
const VERB_KEYS: [u8; 15] = *b"qwertasdfgzxcvb";

impl Engine {
    /// ScummEngine::executeOpcode: tabla de `ScummEngine_v2::setupOpcodes`.
    pub fn execute_opcode(&mut self, op: u8) {
        match op {
            0x00 | 0xa0 => self.o5_stop_object_code(),
            0x01 | 0x21 | 0x41 | 0x61 | 0x81 | 0xa1 | 0xc1 | 0xe1 => self.o2_put_actor(),
            0x02 | 0x82 => self.o5_start_music(),
            0x03 | 0x83 => self.o5_get_actor_room(),
            0x04 | 0x84 => self.o2_is_greater_equal(),
            0x05 | 0x25 | 0x45 | 0x65 | 0x85 | 0xa5 | 0xc5 | 0xe5 => self.o2_draw_object(),
            0x06 | 0x86 => self.o5_get_actor_elevation(),
            0x07 | 0x87 => self.o2_set_state_intrinsic(true),
            0x08 | 0x88 => self.o5_is_not_equal(),
            0x09 | 0x49 | 0x89 | 0xc9 => self.o5_face_actor(),
            0x0a | 0x8a => self.o2_assign_var_word_indirect(),
            0x0b | 0x4b | 0x8b | 0xcb => self.o2_set_obj_preposition(),
            0x0c | 0x8c => self.o2_resource_routines(),
            0x0d | 0x4d | 0x8d | 0xcd => self.o5_walk_actor_to_actor(),
            0x0e | 0x4e | 0x8e | 0xce => self.o2_put_actor_at_object(),
            0x0f | 0x8f => self.o2_if_state(K_OBJECT_STATE_INTRINSIC, true),
            0x10 | 0x90 => self.o5_get_object_owner(),
            0x11 | 0x51 | 0x91 | 0xd1 => self.o5_animate_actor(),
            0x12 | 0x92 => self.o2_pan_camera_to(),
            0x13 | 0x53 | 0x93 | 0xd3 => self.o2_actor_ops(),
            0x14 | 0x94 => self.o5_print(false),
            0x15 | 0x55 | 0x95 | 0xd5 => self.o2_actor_from_pos(),
            0x16 | 0x96 => self.o5_get_random_nr(),
            0x17 | 0x97 => self.o2_clear_state(K_OBJECT_STATE_UNTOUCHABLE),
            0x18 => self.o5_jump_relative(),
            0x19 | 0x39 | 0x59 | 0x79 | 0x99 | 0xb9 | 0xd9 | 0xf9 => self.o2_do_sentence(),
            0x1a | 0x9a => self.o5_move(),
            0x1b | 0x5b | 0x9b | 0xdb => self.o2_set_bit_var(),
            0x1c | 0x9c => self.o5_start_sound(),
            0x1d | 0x5d | 0x9d | 0xdd => self.o2_if_class_of_is(),
            0x1e | 0x3e | 0x5e | 0x7e | 0x9e | 0xbe | 0xde | 0xfe => self.o2_walk_actor_to(),
            0x1f | 0x9f => self.o2_if_state(K_OBJECT_STATE_UNTOUCHABLE, false),
            0x20 => self.o5_stop_music(),
            0x22 | 0xa2 => self.o4_save_load_game(),
            0x23 | 0xa3 => self.o2_get_actor_y(),
            0x24 | 0x64 | 0xa4 | 0xe4 => self.o2_load_room_with_ego(),
            0x26 | 0xa6 => self.o5_set_var_range(),
            0x27 | 0xa7 => self.o2_set_state(K_OBJECT_STATE_LOCKED),
            0x28 => self.o5_equal_zero(),
            0x29 | 0x69 | 0xa9 | 0xe9 => self.o2_set_owner_of(),
            0x2a | 0xaa => self.o2_add_indirect(),
            0x2b => self.o5_delay_variable(),
            0x2c => self.o2_assign_var_byte(),
            0x2d | 0x6d | 0xad | 0xed => self.o2_put_actor_in_room(),
            0x2e => self.o2_delay(),
            0x2f | 0xaf => self.o2_if_state(K_OBJECT_STATE_LOCKED, true),
            0x30 | 0xb0 => self.o3_set_box_flags(),
            0x31 | 0xb1 => self.o2_get_bit_var(),
            0x32 | 0xb2 => self.o2_set_camera_at(),
            0x33 | 0x73 | 0xb3 | 0xf3 => self.o2_room_ops(),
            0x34 | 0x74 | 0xb4 | 0xf4 => self.o5_get_dist(),
            0x35 | 0x75 | 0xb5 | 0xf5 => self.o2_find_object(),
            0x36 | 0x76 | 0xb6 | 0xf6 => self.o2_walk_actor_to_object(),
            0x37 | 0xb7 => self.o2_set_state(K_OBJECT_STATE_PICKUPABLE),
            0x38 | 0xb8 => self.o2_is_less_equal(),
            0x3a | 0xba => self.o2_subtract(),
            0x3b | 0xbb => self.o2_wait_for_actor(),
            0x3c | 0xbc => self.o5_stop_sound(),
            0x3d | 0x7d | 0xbd | 0xfd => self.o2_set_actor_elevation(),
            0x3f | 0xbf => self.o2_if_state(K_OBJECT_STATE_PICKUPABLE, true),
            0x40 => self.o2_cutscene(),
            0x42 | 0xc2 => self.o2_start_script(),
            0x43 | 0xc3 => self.o2_get_actor_x(),
            0x44 | 0xc4 => self.o2_is_less(),
            0x46 => self.o5_increment(),
            0x47 | 0xc7 => self.o2_set_state_intrinsic(false),
            0x48 | 0xc8 => self.o5_is_equal(),
            0x4a | 0xca => self.o2_chain_script(),
            0x4c => self.o2_wait_for_sentence(),
            0x4f | 0xcf => self.o2_if_state(K_OBJECT_STATE_INTRINSIC, false),
            0x50 | 0xd0 => self.o2_pickup_object(),
            0x52 | 0xd2 => self.o5_actor_follow_camera(),
            0x54 | 0xd4 => self.o5_set_object_name(),
            0x56 | 0xd6 => self.o5_get_actor_moving(),
            0x57 | 0xd7 => self.o2_set_state(K_OBJECT_STATE_UNTOUCHABLE),
            0x58 => self.o2_begin_override(),
            0x5a | 0xda => self.o2_add(),
            0x5c | 0x6b | 0x6e | 0xdc | 0xeb | 0xee => self.o2_dummy(),
            0x5f | 0xdf => self.o2_if_state(K_OBJECT_STATE_UNTOUCHABLE, true),
            0x60 | 0xe0 => self.o2_cursor_command(),
            0x62 | 0xe2 => self.o2_stop_script(),
            0x63 | 0xe3 => self.o5_get_actor_facing(),
            0x66 | 0xe6 => self.o5_get_closest_obj_actor(),
            0x67 | 0xe7 => self.o2_clear_state(K_OBJECT_STATE_LOCKED),
            0x68 | 0xe8 => self.o5_is_script_running(),
            0x6a | 0xea => self.o2_sub_indirect(),
            0x6c | 0xec => self.o2_get_obj_preposition(),
            0x6f | 0xef => self.o2_if_state(K_OBJECT_STATE_LOCKED, false),
            0x70 | 0xf0 => self.o2_lights(),
            0x71 | 0xf1 => self.o5_get_actor_costume(),
            0x72 | 0xf2 => self.o5_load_room(),
            0x77 | 0xf7 => self.o2_clear_state(K_OBJECT_STATE_PICKUPABLE),
            0x78 | 0xf8 => self.o2_is_greater(),
            0x7a | 0xfa => self.o2_verb_ops(),
            0x7b | 0xfb => self.o2_get_actor_walk_box(),
            0x7c | 0xfc => self.o5_is_sound_running(),
            0x7f | 0xff => self.o2_if_state(K_OBJECT_STATE_PICKUPABLE, false),
            0x80 => self.o5_break_here(),
            0x98 => self.o2_restart(),
            0xa8 => self.o5_not_equal_zero(),
            0xab => self.o2_dummy(),
            0xac => self.o2_draw_sentence(),
            0xae => self.o2_wait_for_message(),
            0xc0 => self.o2_end_cutscene(),
            0xc6 => self.o5_decrement(),
            0xcc => self.o5_pseudo_room(),
            0xd8 => self.o5_print(true),
        }
    }

    // --- control de flujo -------------------------------------------------

    fn o5_stop_object_code(&mut self) {
        self.stop_object_code();
    }

    fn o5_break_here(&mut self) {
        self.update_script_ptr();
        self.vm.current = NO_SCRIPT;
    }

    fn o5_jump_relative(&mut self) {
        self.jump_relative(false);
    }

    fn o5_delay_variable(&mut self) {
        let delay = self.get_var();
        self.pause_current_script(delay);
    }

    fn o2_delay(&mut self) {
        let b0 = self.fetch_byte() as i32;
        let b1 = self.fetch_byte() as i32;
        let b2 = self.fetch_byte() as i32;
        let delay = 0xFFFFFF - (b0 | (b1 << 8) | (b2 << 16));
        self.pause_current_script(delay);
    }

    fn pause_current_script(&mut self, delay: i32) {
        if self.vm.current != NO_SCRIPT {
            let cur = self.vm.current;
            self.vm.slots[cur].delay = delay;
            self.vm.slots[cur].status = SS_PAUSED;
        }
        self.o5_break_here();
    }

    fn o2_wait_for_actor(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        if self.is_valid_actor(act) && self.actors[act as usize].moving {
            self.vm.pos = self.vm.pos.saturating_sub(2);
            self.o5_break_here();
        }
    }

    fn o2_wait_for_message(&mut self) {
        if self.vars.read(vars::VAR_HAVE_MSG) != 0 {
            self.vm.pos = self.vm.pos.saturating_sub(1);
            self.o5_break_here();
        }
    }

    fn o2_wait_for_sentence(&mut self) {
        if self.sentence_num == 0 && !self.is_script_in_use(SENTENCE_SCRIPT) {
            return;
        }
        self.vm.pos = self.vm.pos.saturating_sub(1);
        self.o5_break_here();
    }

    // --- variables --------------------------------------------------------

    fn o5_move(&mut self) {
        self.get_result_pos();
        let v = self.var_or_direct_word(PARAM_1);
        self.set_result(v);
    }

    fn o5_set_var_range(&mut self) {
        self.get_result_pos();
        let mut a = self.fetch_byte() as i32;
        loop {
            let b = if self.vm.opcode & 0x80 != 0 {
                self.fetch_word_signed() as i32
            } else {
                self.fetch_byte() as i32
            };
            self.set_result(b);
            self.vm.result_var += 1;
            a -= 1;
            if a <= 0 {
                break;
            }
        }
    }

    fn o5_increment(&mut self) {
        self.get_result_pos();
        let var = self.vm.result_var;
        let v = self.vars.read(var) + 1;
        self.set_result(v);
    }

    fn o5_decrement(&mut self) {
        self.get_result_pos();
        let var = self.vm.result_var;
        let v = self.vars.read(var) - 1;
        self.set_result(v);
    }

    fn o2_assign_var_byte(&mut self) {
        self.get_result_pos();
        let v = self.fetch_byte() as i32;
        self.set_result(v);
    }

    fn o2_assign_var_word_indirect(&mut self) {
        self.get_result_pos_indirect();
        let v = self.var_or_direct_word(PARAM_1);
        self.set_result(v);
    }

    fn o2_add(&mut self) {
        self.get_result_pos();
        let a = self.var_or_direct_word(PARAM_1);
        let var = self.vm.result_var;
        let v = self.vars.raw(var).wrapping_add(a);
        self.vars.write(var, v);
    }

    fn o2_subtract(&mut self) {
        self.get_result_pos();
        let a = self.var_or_direct_word(PARAM_1);
        let var = self.vm.result_var;
        let v = self.vars.raw(var).wrapping_sub(a);
        self.vars.write(var, v);
    }

    fn o2_add_indirect(&mut self) {
        self.get_result_pos_indirect();
        let a = self.var_or_direct_word(PARAM_1);
        let var = self.vm.result_var;
        let v = self.vars.raw(var).wrapping_add(a);
        self.vars.write(var, v);
    }

    fn o2_sub_indirect(&mut self) {
        self.get_result_pos_indirect();
        let a = self.var_or_direct_word(PARAM_1);
        let var = self.vm.result_var;
        let v = self.vars.raw(var).wrapping_sub(a);
        self.vars.write(var, v);
    }

    fn o2_set_bit_var(&mut self) {
        let var = self.fetch_word() as i32;
        let a = self.var_or_direct_byte(PARAM_1);
        let bit_var = var + a;
        let bit_offset = bit_var & 0x0F;
        let bit_var = (bit_var >> 4) as usize;
        let on = self.var_or_direct_byte(PARAM_2) != 0;
        if let Some(v) = self.vars.raw_mut(bit_var) {
            if on {
                *v |= 1 << bit_offset;
            } else {
                *v &= !(1 << bit_offset);
            }
        }
    }

    fn o2_get_bit_var(&mut self) {
        self.get_result_pos();
        let var = self.fetch_word() as i32;
        let a = self.var_or_direct_byte(PARAM_1);
        let bit_var = var + a;
        let bit_offset = bit_var & 0x0F;
        let bit_var = (bit_var >> 4) as usize;
        let v = (self.vars.raw(bit_var) & (1 << bit_offset)) != 0;
        self.set_result(v as i32);
    }

    fn o5_get_random_nr(&mut self) {
        self.get_result_pos();
        let max = self.var_or_direct_byte(PARAM_1);
        let rnd = self.rng.get_random_number(max);
        self.set_result(rnd);
    }

    // --- comparaciones ----------------------------------------------------

    fn o5_equal_zero(&mut self) {
        let a = self.get_var();
        self.jump_relative(a == 0);
    }

    fn o5_not_equal_zero(&mut self) {
        let a = self.get_var();
        self.jump_relative(a != 0);
    }

    fn o5_is_equal(&mut self) {
        // En v2 el indice de variable se lee con fetchScriptByte.
        let var = self.fetch_byte() as usize;
        let a = self.vars.read(var);
        let b = self.var_or_direct_word(PARAM_1);
        self.jump_relative(b == a);
    }

    fn o5_is_not_equal(&mut self) {
        let a = self.get_var() as i16;
        let b = self.var_or_direct_word(PARAM_1) as i16;
        self.jump_relative(b != a);
    }

    fn o2_is_greater_equal(&mut self) {
        let a = self.get_var() as u16;
        let b = self.var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b >= a);
    }

    fn o2_is_greater(&mut self) {
        let a = self.get_var() as u16;
        let b = self.var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b > a);
    }

    fn o2_is_less(&mut self) {
        let a = self.get_var() as u16;
        let b = self.var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b < a);
    }

    fn o2_is_less_equal(&mut self) {
        let a = self.get_var() as u16;
        let b = self.var_or_direct_word(PARAM_1) as u16;
        self.jump_relative(b <= a);
    }

    // --- objetos ----------------------------------------------------------

    fn o2_get_active_object(&mut self) -> i32 {
        self.var_or_direct_word(PARAM_1)
    }

    fn o2_set_state(&mut self, mask: u8) {
        let obj = self.o2_get_active_object();
        let st = self.objs.get_state(obj) | mask;
        self.objs.put_state(obj, st);
    }

    fn o2_clear_state(&mut self, mask: u8) {
        let obj = self.o2_get_active_object();
        let st = self.objs.get_state(obj) & !mask;
        self.objs.put_state(obj, st);
    }

    /// o2_setStateIntrinsicOn / o2_setStateIntrinsicOff.
    fn o2_set_state_intrinsic(&mut self, on: bool) {
        let obj = self.o2_get_active_object();
        let st = self.objs.get_state(obj);
        let st = if on {
            st | K_OBJECT_STATE_INTRINSIC
        } else {
            st & !K_OBJECT_STATE_INTRINSIC
        };
        self.objs.put_state(obj, st);
        self.mark_object_rect_as_dirty(obj);
        self.objs.clear_draw_object_queue();
    }

    /// `ifStateNotZeroCommon` (jump_when_set = true) e `ifStateZeroCommon`.
    fn o2_if_state(&mut self, mask: u8, jump_when_set: bool) {
        let obj = self.o2_get_active_object();
        let set = self.objs.get_state(obj) & mask != 0;
        // jump_relative salta cuando la condicion es falsa.
        self.jump_relative(set != jump_when_set);
    }

    fn o2_set_owner_of(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        let owner = self.var_or_direct_byte(PARAM_2) as u8;
        self.objs.put_owner(obj, owner);
        if owner == crate::object::OF_OWNER_ROOM {
            if let Some(i) = self.objs.inventory.iter().position(|&o| o == obj) {
                self.objs.inventory[i] = 0;
                self.inventory_code[i].clear();
            }
        }
        self.redraw_inventory();
    }

    fn o5_get_object_owner(&mut self) {
        self.get_result_pos();
        let obj = self.var_or_direct_word(PARAM_1);
        let v = self.objs.get_owner(obj) as i32;
        self.set_result(v);
    }

    fn o2_if_class_of_is(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        let clsop = self.var_or_direct_byte(PARAM_2) as u8;
        match self.get_object_class(obj) {
            None => self.o5_jump_relative(),
            Some(cls) => self.jump_relative(cls & clsop == clsop),
        }
    }

    fn o2_set_obj_preposition(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        let unk = self.fetch_byte();
        if self.where_is_object(obj).is_some() {
            self.set_object_preposition(obj, unk);
        }
    }

    fn o2_get_obj_preposition(&mut self) {
        self.get_result_pos();
        let obj = self.var_or_direct_word(PARAM_1);
        let v = match self.get_object_preposition(obj) {
            Some(p) => p as i32,
            None => 0xFF,
        };
        self.set_result(v);
    }

    fn o2_draw_object(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        let xpos = self.var_or_direct_byte(PARAM_2);
        let ypos = self.var_or_direct_byte(PARAM_3);
        let Some(idx) = self.objs.get_object_index(obj) else {
            return;
        };
        if xpos != 0xFF {
            let od = self.objs.local[idx];
            let nx = xpos * 8;
            let ny = ypos * 8;
            let o = &mut self.objs.local[idx];
            o.walk_x += nx - od.x_pos;
            o.x_pos = nx;
            o.walk_y += ny - od.y_pos;
            o.y_pos = ny;
        }
        self.objs.add_object_to_draw_que(idx);

        let od = self.objs.local[idx];
        let (x, y, w, h) = (od.x_pos, od.y_pos, od.width, od.height);
        for i in 1..NUM_LOCAL_OBJECTS {
            let o = self.objs.local[i];
            if o.obj_nr != 0 && o.x_pos == x && o.y_pos == y && o.width == w && o.height == h {
                let nr = o.obj_nr as i32;
                let st = self.objs.get_state(nr) & !K_OBJECT_STATE_INTRINSIC;
                self.objs.put_state(nr, st);
            }
        }
        let st = self.objs.get_state(obj) | K_OBJECT_STATE_INTRINSIC;
        self.objs.put_state(obj, st);
        self.objects_dirty = true;
    }

    fn o2_pickup_object(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        if obj < 1 {
            return;
        }
        if self.objs.get_object_index(obj).is_none() {
            return;
        }
        if self.where_is_object(obj) == Some(Where::Inventory) {
            return;
        }
        self.add_object_to_inventory(obj);
        self.mark_object_rect_as_dirty(obj);
        let ego = self.vars.read(vars::VAR_EGO);
        self.objs.put_owner(obj, ego as u8);
        let st = self.objs.get_state(obj)
            | K_OBJECT_STATE_INTRINSIC
            | K_OBJECT_STATE_UNTOUCHABLE;
        self.objs.put_state(obj, st);
        self.objs.clear_draw_object_queue();
        self.redraw_inventory();
    }

    fn o2_find_object(&mut self) {
        self.get_result_pos();
        let x = self.var_or_direct_byte(PARAM_1) * 8;
        let y = self.var_or_direct_byte(PARAM_2) * 2;
        let obj = self.objs.find_object(x, y);
        self.set_result(obj);
    }

    fn o5_get_dist(&mut self) {
        self.get_result_pos();
        let o1 = self.var_or_direct_word(PARAM_1);
        let o2 = self.var_or_direct_word(PARAM_2);
        let r = self.get_obj_act_to_obj_act_dist(o1, o2);
        self.set_result(r);
    }

    fn o5_get_closest_obj_actor(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_word(PARAM_1);
        let mut closest_obj = 0xFF;
        let mut closest_dist = 0xFF;
        let mut obj = self.vars.read(vars::VAR_ACTOR_RANGE_MAX);
        let min = self.vars.read(vars::VAR_ACTOR_RANGE_MIN);
        loop {
            let dist = self.get_obj_act_to_obj_act_dist(act, obj);
            if dist < closest_dist {
                closest_dist = dist;
                closest_obj = obj;
            }
            obj -= 1;
            if obj < min {
                break;
            }
        }
        self.set_result(closest_obj);
    }

    fn o5_set_object_name(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        self.set_object_name(obj);
    }

    fn mark_object_rect_as_dirty(&mut self, _obj: i32) {
        self.objects_dirty = true;
    }

    // --- actores ----------------------------------------------------------

    fn o2_put_actor(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let x = self.var_or_direct_byte(PARAM_2);
        let y = self.var_or_direct_byte(PARAM_3);
        if !self.is_valid_actor(act) {
            return;
        }
        // Actor::putActor(x, y) conserva la sala del actor.
        let room = self.actors[act as usize].room;
        self.put_actor(act, x, y, room);
    }

    fn o2_put_actor_at_object(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let obj = self.var_or_direct_word(PARAM_2);
        if !self.is_valid_actor(act) {
            return;
        }
        let (x, y) = if self.where_is_object(obj).is_some() {
            match self.objs.get_object_xy_pos(obj) {
                Some((x, y, _)) => (x, y),
                None => (30, 60),
            }
        } else {
            (30, 60)
        };
        // Actor::putActor(x, y) conserva la sala del actor.
        let room = self.actors[act as usize].room;
        self.put_actor(act, x, y, room);
    }

    fn o2_put_actor_in_room(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let room = self.var_or_direct_byte(PARAM_2);
        if !self.is_valid_actor(act) {
            return;
        }
        self.actors[act as usize].room = room;
        if room == 0 {
            self.put_actor(act, 0, 0, 0);
        }
    }

    fn o2_walk_actor_to(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let x = self.var_or_direct_byte(PARAM_2);
        let y = self.var_or_direct_byte(PARAM_3);
        if !self.is_valid_actor(act) {
            return;
        }
        self.actor_start_walk(act, x, y, -1);
    }

    fn o2_walk_actor_to_object(&mut self) {
        let actor = self.var_or_direct_byte(PARAM_1);
        let obj = self.var_or_direct_word(PARAM_2);
        if !self.is_valid_actor(actor) {
            return;
        }
        if self.where_is_object(obj).is_some() {
            self.walk_actor_to_object(actor, obj);
        }
    }

    fn o5_walk_actor_to_actor(&mut self) {
        let nr = self.var_or_direct_byte(PARAM_1);
        let nr2 = self.var_or_direct_byte(PARAM_2);
        let dist = self.fetch_byte() as i32;
        if !self.is_valid_actor(nr) || !self.is_valid_actor(nr2) {
            return;
        }
        self.walk_actor_to_actor(nr, nr2, dist);
    }

    fn o5_face_actor(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let obj = self.var_or_direct_word(PARAM_2);
        if !self.is_valid_actor(act) {
            return;
        }
        self.actor_face_to_object(act, obj);
    }

    fn o5_animate_actor(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let anim = self.var_or_direct_byte(PARAM_2);
        if !self.is_valid_actor(act) {
            return;
        }
        self.actor_animate(act, anim);
    }

    fn o2_set_actor_elevation(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let elevation = self.var_or_direct_byte(PARAM_2) as u8 as i8 as i32;
        if !self.is_valid_actor(act) {
            return;
        }
        self.actor_set_elevation(act, elevation);
    }

    fn o5_get_actor_room(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_byte(PARAM_1);
        if !self.is_valid_actor(act) {
            self.set_result(0);
            return;
        }
        let room = self.actors[act as usize].room;
        self.set_result(room);
    }

    fn o5_get_actor_elevation(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_byte(PARAM_1);
        if !self.is_valid_actor(act) {
            self.set_result(0);
            return;
        }
        let e = self.actors[act as usize].elevation;
        self.set_result(e);
    }

    fn o5_get_actor_costume(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_byte(PARAM_1);
        if !self.is_valid_actor(act) {
            self.set_result(0);
            return;
        }
        let c = self.actors[act as usize].costume;
        self.set_result(c);
    }

    fn o5_get_actor_facing(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_byte(PARAM_1);
        if !self.is_valid_actor(act) {
            self.set_result(0);
            return;
        }
        let dir = crate::object::new_dir_to_old_dir(self.actors[act as usize].facing);
        self.set_result(dir);
    }

    fn o5_get_actor_moving(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_byte(PARAM_1);
        if !self.is_valid_actor(act) {
            self.set_result(0);
            return;
        }
        let m = self.actors[act as usize].w.moving_flags() as i32;
        self.set_result(m);
    }

    fn o2_get_actor_x(&mut self) {
        self.get_result_pos();
        let a = self.var_or_direct_byte(PARAM_1);
        let v = self.get_obj_x(a);
        self.set_result(v);
    }

    fn o2_get_actor_y(&mut self) {
        self.get_result_pos();
        let a = self.var_or_direct_byte(PARAM_1);
        let v = self.get_obj_y(a);
        self.set_result(v);
    }

    fn o2_get_actor_walk_box(&mut self) {
        self.get_result_pos();
        let act = self.var_or_direct_byte(PARAM_1);
        if !self.is_valid_actor(act) {
            self.set_result(0xFF);
            return;
        }
        let v = if self.actor_in_current_room(act) {
            self.actors[act as usize].walkbox as i32
        } else {
            0xFF
        };
        self.set_result(v);
    }

    fn o2_actor_from_pos(&mut self) {
        self.get_result_pos();
        let x = self.var_or_direct_byte(PARAM_1) * 8;
        let y = self.var_or_direct_byte(PARAM_2) * 2;
        let v = self.get_actor_from_pos(x, y);
        self.set_result(v);
    }

    fn o2_actor_ops(&mut self) {
        let act = self.var_or_direct_byte(PARAM_1);
        let arg = self.var_or_direct_byte(PARAM_2);
        let sub = self.fetch_byte();
        if act == 0 && sub == 5 {
            // El bootscript fija asi el color de texto por defecto.
            self.string_color = arg as u8;
            return;
        }
        if !self.is_valid_actor(act) {
            return;
        }
        match sub {
            1 => self.actors[act as usize].sound[0] = arg, // SO_SOUND
            2 => {
                // SO_PALETTE: en v2 se lee un byte extra con el indice.
                let idx = self.fetch_byte() as i32;
                self.actor_set_palette(act, idx, arg);
            }
            3 => {
                // SO_ACTOR_NAME
                let name = self.fetch_string();
                self.actor_names[act as usize] = name;
            }
            4 => self.actor_set_costume(act, arg), // SO_COSTUME
            5 => self.actors[act as usize].talk_color = arg as u8, // SO_TALK_COLOR
            _ => {}
        }
    }

    // --- guiones ----------------------------------------------------------

    fn o2_start_script(&mut self) {
        let script = self.var_or_direct_byte(PARAM_1);
        if !(self.profile.on_start_script)(self, script) {
            return;
        }
        self.run_script(script as usize, false, false);
    }

    fn o2_chain_script(&mut self) {
        let script = self.var_or_direct_byte(PARAM_1) as usize;
        let cur = if self.vm.current != NO_SCRIPT {
            self.vm.slots[self.vm.current].number
        } else {
            0
        };
        self.stop_script(cur);
        self.vm.current = NO_SCRIPT;
        self.run_script(script, false, false);
    }

    fn o2_stop_script(&mut self) {
        let mut script = self.var_or_direct_byte(PARAM_1);
        if !(self.profile.on_stop_script)(self, script) {
            return;
        }
        if script == 0 && self.vm.current != NO_SCRIPT {
            script = self.vm.slots[self.vm.current].number;
        }
        if self.vm.current != NO_SCRIPT
            && self.vm.current != 0
            && self.vm.slots[self.vm.current].number == script
        {
            self.stop_object_code();
        } else {
            self.stop_script(script);
        }
    }

    fn o5_is_script_running(&mut self) {
        self.get_result_pos();
        let n = self.var_or_direct_byte(PARAM_1);
        let v = self.is_script_running(n) as i32;
        self.set_result(v);
    }

    fn o2_restart(&mut self) {
        self.restart();
    }

    // --- frase y verbos ---------------------------------------------------

    fn o2_do_sentence(&mut self) {
        let a = self.var_or_direct_byte(PARAM_1);
        if a == 0xFC {
            self.sentence_num = 0;
            self.stop_script(SENTENCE_SCRIPT);
            return;
        }
        if a == 0xFB {
            self.reset_sentence();
            return;
        }
        if self.sentence_num >= NUM_SENTENCE {
            return;
        }
        let idx = self.sentence_num;
        self.sentence_num += 1;
        let verb = a;
        let object_a = self.var_or_direct_word(PARAM_2);
        let object_b = self.var_or_direct_word(PARAM_3);
        self.sentence[idx] = SentenceTab {
            verb,
            object_a,
            object_b,
            preposition: object_b != 0,
            freeze_count: 0,
        };

        let sub = self.fetch_byte();
        match sub {
            0 => {}
            1 => {
                self.sentence_num -= 1;
                if verb == 254 {
                    self.stop_object_script(object_a);
                } else {
                    let (is_background, is_special) = if verb != 253 && verb != 250 {
                        self.vars.write(vars::VAR_ACTIVE_VERB, verb);
                        self.vars.write(vars::VAR_ACTIVE_OBJECT1, object_a);
                        self.vars.write(vars::VAR_ACTIVE_OBJECT2, object_b);
                        (false, false)
                    } else {
                        let bg = verb == 250;
                        self.sentence[idx].verb = 253;
                        (bg, true)
                    };

                    // Reutiliza la ranura de un guion de objeto ya en marcha.
                    let mut slot = None;
                    for i in 0..self.vm.slots.len() {
                        let ss = self.vm.slots[i];
                        if object_a == ss.number
                            && ss.freeze_resistant == is_background
                            && ss.recursive == is_special
                            && (ss.where_ == Where::Room
                                || ss.where_ == Where::Inventory
                                || ss.where_ == Where::FlObject)
                        {
                            slot = Some(i);
                            break;
                        }
                    }
                    let entry = self.sentence[idx].verb;
                    self.run_object_script(object_a, entry, is_background, is_special, slot);
                }
            }
            2 => {
                self.sentence_num -= 1;
                self.vars.write(vars::VAR_SENTENCE_VERB, verb);
                self.vars.write(vars::VAR_SENTENCE_OBJECT1, object_a);
                self.vars.write(vars::VAR_SENTENCE_OBJECT2, object_b);
                self.draw_sentence();
            }
            _ => {}
        }
    }

    fn o2_draw_sentence(&mut self) {
        self.draw_sentence();
    }

    /// ScummEngine_v2::resetSentence.
    pub fn reset_sentence(&mut self) {
        let backup = self.vars.read(vars::VAR_BACKUP_VERB);
        self.vars.write(vars::VAR_SENTENCE_VERB, backup);
        self.vars.write(vars::VAR_SENTENCE_OBJECT1, 0);
        self.vars.write(vars::VAR_SENTENCE_OBJECT2, 0);
        self.vars.write(vars::VAR_SENTENCE_PREPOSITION, 0);
    }

    fn o2_verb_ops(&mut self) {
        let verb = self.fetch_byte() as i32;
        let slot: usize;
        match verb {
            0 => {
                // SO_DELETE_VERBS
                slot = (self.var_or_direct_byte(PARAM_1) + 1).max(0) as usize;
                self.kill_verb(slot as i32);
            }
            0xFF => {
                // Verb On/Off
                let verb = self.fetch_byte() as i32;
                let state = self.fetch_byte();
                slot = self.get_verb_slot(verb, 0);
                if slot != 0 {
                    self.verbs[slot].curmode = state;
                }
            }
            _ => {
                // New Verb
                let x = self.fetch_byte() as i32 * 8;
                let y = self.fetch_byte() as i32 * 8;
                slot = (self.var_or_direct_byte(PARAM_1) + 1).max(0) as usize;
                let prep = self.fetch_byte();
                if slot == 0 || slot >= NUM_VERBS {
                    // Aun asi hay que consumir el nombre del flujo.
                    let _ = self.fetch_string();
                    return;
                }
                let name = self.fetch_string();
                let v = &mut self.verbs[slot];
                v.verbid = verb;
                v.color = VERB_COLOR;
                v.hicolor = VERB_HICOLOR;
                v.dimcolor = VERB_DIMCOLOR;
                v.curmode = 1;
                v.saveid = 0;
                v.key = 0;
                v.center = false;
                v.prep = prep;
                v.left = x;
                v.orig_left = x;
                v.top = y;
                v.right = x;
                v.bottom = y + 8;
                if (1..=VERB_KEYS.len()).contains(&slot) {
                    v.key = VERB_KEYS[slot - 1];
                }
                v.name = name;
            }
        }
        self.verb_dirty = true;
    }

    // --- sala, camara y luces ---------------------------------------------

    fn o5_load_room(&mut self) {
        let room = self.var_or_direct_byte(PARAM_1);
        // v2 usa cabecera pequeña: solo cambia de sala si cambia el numero.
        if room != self.room as i32 {
            self.start_scene(room, -1, 0);
        }
        self.full_redraw = true;
    }

    fn o2_load_room_with_ego(&mut self) {
        let obj = self.var_or_direct_word(PARAM_1);
        let room = self.var_or_direct_byte(PARAM_2);
        let ego = self.vars.read(vars::VAR_EGO);
        if !self.is_valid_actor(ego) {
            // Consumimos igualmente los dos bytes de posicion.
            let _ = self.fetch_byte();
            let _ = self.fetch_byte();
            return;
        }
        // El interprete original conserva la X/Y de la sala anterior.
        if let Some((x, y)) = self.actor_pos(ego) {
            self.put_actor(ego, x, y, room);
        }
        self.ego_positioned = false;

        let walk_x = self.fetch_byte() as i8 as i32;
        let walk_y = self.fetch_byte() as i8 as i32;

        let ego_room = self.actors[ego as usize].room;
        self.start_scene(ego_room, -1, obj);

        let (x2, y2, dir) = self.objs.get_object_xy_pos(obj).unwrap_or((30, 60, 0));
        let cur_room = self.room as i32;
        self.put_actor(ego, x2, y2, cur_room);
        self.actor_set_direction(ego, dir + 180);

        if let Some((px, _)) = self.actor_pos_px(ego) {
            self.camera_center = px;
            self.camera_dest = px;
            self.set_camera_at(px);
        }
        self.camera_mode = CAMERA_FOLLOW_ACTOR;
        self.camera_follow = ego;
        self.full_redraw = true;
        self.reset_sentence();

        if walk_x >= 0 && walk_y >= 0 {
            self.actor_start_walk(ego, walk_x, walk_y, -1);
        }
        self.run_script(crate::support::ROOM_ENTRY_SCRIPT, false, false);
    }

    fn o2_set_camera_at(&mut self) {
        let x = self.var_or_direct_byte(PARAM_1) * 8;
        self.set_camera_at_ex(x);
    }

    fn o2_pan_camera_to(&mut self) {
        let x = self.var_or_direct_byte(PARAM_1) * 8;
        self.pan_camera_to(x);
    }

    fn o5_actor_follow_camera(&mut self) {
        let act = self.var_or_direct_byte(0x80);
        self.actor_follow_camera(act);
    }

    fn o2_room_ops(&mut self) {
        let mut a = self.var_or_direct_byte(PARAM_1);
        let mut b = self.var_or_direct_byte(PARAM_2);
        let sub = self.fetch_byte();
        match sub & 0x1F {
            1 => {
                // SO_ROOM_SCROLL
                a *= 8;
                b *= 8;
                let half = crate::gfx::SCREEN_W as i32 / 2;
                if a < half {
                    a = half;
                }
                if b < half {
                    b = half;
                }
                let max = self.room_w as i32 - half;
                if a > max {
                    a = max;
                }
                if b > max {
                    b = max;
                }
                self.vars.write(vars::VAR_CAMERA_MIN_X, a);
                self.vars.write(vars::VAR_CAMERA_MAX_X, b);
            }
            2 => {
                // SO_ROOM_COLOR
                if (0..16).contains(&b) {
                    self.room_palette[b as usize] = a as u8;
                }
                self.full_redraw = true;
            }
            _ => {}
        }
    }

    fn o2_lights(&mut self) {
        let a = self.var_or_direct_byte(PARAM_1);
        let b = self.fetch_byte();
        let c = self.fetch_byte();
        if c == 0 {
            self.vars.write(vars::VAR_CURRENT_LIGHTS, a);
        } else if c == 1 {
            self.flashlight = (a as u8, b);
        }
        self.full_redraw = true;
    }

    fn o3_set_box_flags(&mut self) {
        let a = self.var_or_direct_byte(PARAM_1);
        let b = self.fetch_byte();
        if a < 0 {
            return;
        }
        self.walk_boxes.set_box_flags(a as usize, b);
    }

    fn o2_resource_routines(&mut self) {
        const RES_TYPES: [u8; 7] = [0, 0, 2, 3, 0, 5, 6];
        let resid = self.var_or_direct_byte(PARAM_1);
        let opcode = self.fetch_byte();
        let kind = (opcode >> 4) as usize;
        let type_ok = kind < RES_TYPES.len() && RES_TYPES[kind] != 0;
        if (opcode & 0x0F) == 0 || !type_ok {
            return;
        }
        // Todos los recursos del .LFL se cargan bajo demanda desde el bundle,
        // asi que "ensureResourceLoaded" y lock/unlock no tienen efecto aqui.
        let _ = resid;
    }

    fn o5_pseudo_room(&mut self) {
        let i = self.fetch_byte();
        loop {
            let j = self.fetch_byte();
            if j == 0 {
                break;
            }
            if j >= 0x80 {
                self.resource_mapper[(j & 0x7F) as usize] = i as u8;
            }
        }
    }

    // --- cinematica e interfaz -------------------------------------------

    fn o2_cutscene(&mut self) {
        self.vm.cutscene_data[0] =
            (self.user_state | if self.user_put { 16 } else { 0 }) as i32;
        self.vm.cutscene_data[1] = self.vars.read(vars::VAR_CURSORSTATE);
        self.vm.cutscene_data[2] = self.room as i32;
        self.vm.cutscene_data[3] = self.camera_mode as i32;

        self.vars.write(vars::VAR_CURSORSTATE, 200);
        self.set_user_state(
            USERSTATE_SET_IFACE
                | USERSTATE_SET_CURSOR
                | USERSTATE_SET_FREEZE
                | USERSTATE_FREEZE_ON,
        );
        self.sentence_num = 0;
        self.stop_script(SENTENCE_SCRIPT);
        self.reset_sentence();
        self.vm.cutscene_ptr[0] = 0;
    }

    fn o2_end_cutscene(&mut self) {
        self.vm.cutscene_stack_ptr = 0;
        self.vars.write(vars::VAR_OVERRIDE, 0);
        self.vm.cutscene_script[0] = 0;
        self.vm.cutscene_ptr[0] = 0;
        self.vars.write(vars::VAR_CURSORSTATE, self.vm.cutscene_data[1]);
        let state = (self.vm.cutscene_data[0] as u8)
            | USERSTATE_SET_IFACE
            | USERSTATE_SET_CURSOR
            | USERSTATE_SET_FREEZE;
        self.set_user_state(state);
        let ego = self.vars.read(vars::VAR_EGO);
        self.actor_follow_camera(ego);
    }

    fn o2_begin_override(&mut self) {
        self.vm.cutscene_ptr[0] = self.vm.pos as u32;
        // ScummVM guarda la RANURA (_currentScript), no el numero de guion.
        self.vm.cutscene_script[0] = self.vm.current as u8;
        // Se salta la instruccion de salto que sigue al override.
        let _ = self.fetch_byte();
        let _ = self.fetch_word();
    }

    fn o2_cursor_command(&mut self) {
        let cmd = self.var_or_direct_word(PARAM_1) as u16;
        let state = (cmd >> 8) as u8;
        if cmd & 0xFF != 0 {
            self.vars
                .write(vars::VAR_CURSORSTATE, (cmd & 0xFF) as i32);
        }
        self.set_user_state(state);
    }

    // --- texto ------------------------------------------------------------

    fn o5_print(&mut self, ego: bool) {
        if ego {
            self.actor_to_print_str_for = self.vars.read(vars::VAR_EGO) & 0xFF;
        } else {
            self.actor_to_print_str_for = self.var_or_direct_byte(PARAM_1);
        }
        self.decode_parse_string();
    }

    // --- sonido -----------------------------------------------------------

    fn o5_start_music(&mut self) {
        let id = self.var_or_direct_byte(PARAM_1);
        self.start_sound(id);
    }

    fn o5_stop_music(&mut self) {
        self.stop_all_sounds();
    }

    fn o5_start_sound(&mut self) {
        let id = self.var_or_direct_byte(PARAM_1);
        self.vars.write(vars::VAR_MUSIC_TIMER, 0);
        self.start_sound(id);
    }

    fn o5_stop_sound(&mut self) {
        let id = self.var_or_direct_byte(PARAM_1);
        self.stop_sound(id);
    }

    fn o5_is_sound_running(&mut self) {
        self.get_result_pos();
        let mut snd = self.var_or_direct_byte(PARAM_1);
        if snd != 0 {
            snd = self.is_sound_running(snd) as i32;
        }
        self.set_result(snd);
    }

    // --- guardar / cargar -------------------------------------------------

    fn o4_save_load_game(&mut self) {
        self.get_result_pos();
        let a = self.var_or_direct_byte(PARAM_1) as u8;
        let result = self.save_load_game(a) as i32;
        self.set_result(result);
    }

    fn o2_dummy(&mut self) {}
}

/// Marca de que el estado de la frase usa `USERSTATE_IFACE_SENTENCE`.
#[allow(dead_code)]
fn _sentence_iface_flag() -> u8 {
    USERSTATE_IFACE_SENTENCE
}

/// Marca de que el cursor se enciende con `USERSTATE_CURSOR_ON`.
#[allow(dead_code)]
fn _cursor_on_flag() -> u8 {
    USERSTATE_CURSOR_ON
}

/// Numero de actores (para documentar el espacio de ids).
#[allow(dead_code)]
fn _num_actors() -> usize {
    NUM_ACTORS
}

/// Parametro 3 (documentacion de la tabla).
#[allow(dead_code)]
fn _param_3() -> u8 {
    PARAM_3
}
