//! Objetos de SCUMM v2: tablas globales, objetos de sala, inventario y
//! cola de dibujo.
//!
//! Referencia: ScummVM engines/scumm/object.cpp (readGlobalObjects,
//! ScummEngine_v3old::resetRoomObjects, ScummEngine_v4::resetRoomObject,
//! getState/putState, getOwner/putOwner, getObjectIndex, whereIsObject,
//! findObject, getObjectXYPos, addObjectToInventory, setOwnerOf,
//! getOBCDFromObject, getVerbEntrypoint, getOBCDOffs) y object.h.
//!
//! Detalle clave de v2 verificado sobre los datos: el desplazamiento OBCD
//! de la tabla de objetos de la sala apunta a la PALABRA DE LONGITUD del
//! recurso OBCD. Los campos se leen respecto a ese punto:
//!
//!   +0  u16  longitud del recurso
//!   +4  u16  numero de objeto
//!   +6  u8   clase (byte que usa o2_ifClassOfIs)
//!   +7  u8   x / 8
//!   +8  u8   y / 8  (bit 7 = parentstate)
//!   +9  u8   ancho / 8
//!   +10 u8   objeto padre
//!   +11 u8   walk_x / 8
//!   +12 u8   walk_y / 8 (bits 0..4) | preposicion (bits 5..7)
//!   +13 u8   direccion (bits 0..2) | alto (bits 3..7, en multiplos de 8)
//!   +19 tabla de verbos: pares [verbo, desplazamiento] hasta 0; 0xFF =
//!       entrada por defecto

use crate::script::Where;

/// Propietario "la sala" (OF_OWNER_ROOM en juegos anteriores a v7).
pub const OF_OWNER_ROOM: u8 = 0x0F;
pub const OF_OWNER_MASK: u8 = 0x0F;
pub const OF_STATE_SHL: u8 = 4;

pub const K_OBJECT_STATE_PICKUPABLE: u8 = 1;
pub const K_OBJECT_STATE_UNTOUCHABLE: u8 = 2;
pub const K_OBJECT_STATE_LOCKED: u8 = 4;
pub const K_OBJECT_STATE_INTRINSIC: u8 = 8;

pub const V12_X_SHIFT: i32 = 3;
pub const V12_Y_SHIFT: i32 = 1;

/// Numero maximo de objetos locales (_numLocalObjects).
pub const NUM_LOCAL_OBJECTS: usize = 200;
/// Numero maximo de huecos de inventario (_numInventory).
pub const NUM_INVENTORY: usize = 80;

#[derive(Clone, Copy, Debug, Default)]
pub struct ObjectData {
    pub obj_nr: u16,
    pub x_pos: i32,
    pub y_pos: i32,
    pub width: i32,
    pub height: i32,
    pub walk_x: i32,
    pub walk_y: i32,
    pub parent: u8,
    pub parentstate: u8,
    pub actordir: u8,
    /// Copia de getState(obj_nr), la actualiza updateObjectStates.
    pub state: u8,
    pub obim_offset: u16,
    pub obcd_offset: u16,
}

/// Bloque donde vive el OBCD de un objeto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObcdBase {
    Room,
    Inventory(usize),
}

pub struct Objects {
    pub num_global: usize,
    /// _objectStateTable
    pub state: Vec<u8>,
    /// _objectOwnerTable
    pub owner: Vec<u8>,
    /// _objs: el indice 0 no se usa.
    pub local: Vec<ObjectData>,
    /// _inventory: id de objeto por hueco (0 = libre).
    pub inventory: Vec<i32>,
    /// Cola de dibujo de objetos (addObjectToDrawQue).
    pub draw_queue: Vec<usize>,
}

impl Objects {
    /// Crea las tablas globales a partir de los flags del indice.
    pub fn new(object_flags: &[u8]) -> Self {
        let n = object_flags.len();
        let mut state = vec![0u8; n];
        let mut owner = vec![0u8; n];
        for (i, b) in object_flags.iter().enumerate() {
            owner[i] = b & OF_OWNER_MASK;
            state[i] = b >> OF_STATE_SHL;
        }
        Objects {
            num_global: n,
            state,
            owner,
            local: vec![ObjectData::default(); NUM_LOCAL_OBJECTS],
            inventory: vec![0; NUM_INVENTORY],
            draw_queue: Vec::new(),
        }
    }

    pub fn get_state(&self, obj: i32) -> u8 {
        if obj < 0 {
            return 0;
        }
        self.state.get(obj as usize).copied().unwrap_or(0)
    }

    pub fn put_state(&mut self, obj: i32, state: u8) {
        if obj < 0 {
            return;
        }
        if let Some(s) = self.state.get_mut(obj as usize) {
            *s = state;
        }
    }

    pub fn get_owner(&self, obj: i32) -> u8 {
        if obj < 0 {
            return OF_OWNER_ROOM;
        }
        self.owner.get(obj as usize).copied().unwrap_or(OF_OWNER_ROOM)
    }

    pub fn put_owner(&mut self, obj: i32, owner: u8) {
        if obj < 0 {
            return;
        }
        if let Some(o) = self.owner.get_mut(obj as usize) {
            *o = owner;
        }
    }

    /// ScummEngine::getObjectIndex: busca de arriba abajo.
    pub fn get_object_index(&self, obj: i32) -> Option<usize> {
        if obj < 1 {
            return None;
        }
        (1..self.local.len())
            .rev()
            .find(|&i| self.local[i].obj_nr as i32 == obj)
    }

    /// ScummEngine::whereIsObject.
    pub fn where_is_object(&self, obj: i32) -> Option<Where> {
        if obj < 1 || obj as usize >= self.num_global {
            return None;
        }
        if self.get_owner(obj) != OF_OWNER_ROOM {
            return if self.inventory.iter().any(|&o| o == obj) {
                Some(Where::Inventory)
            } else {
                None
            };
        }
        self.get_object_index(obj)?;
        Some(Where::Room)
    }

    /// ScummEngine_v3old::resetRoomObjects + ScummEngine_v4::resetRoomObject
    /// (con el ajuste de GF_OLD_BUNDLE).
    pub fn reset_room_objects(&mut self, room: &[u8]) {
        for od in self.local.iter_mut() {
            *od = ObjectData::default();
        }
        if room.len() < 28 {
            return;
        }
        let num = room[20] as usize;
        if num == 0 || num >= NUM_LOCAL_OBJECTS {
            return;
        }
        let table = 28usize;
        for i in 0..num {
            let obim = u16le(room, table + 2 * i);
            let obcd = u16le(room, table + 2 * num + 2 * i);
            let mut od = ObjectData { obim_offset: obim, obcd_offset: obcd, ..Default::default() };
            let p = obcd as usize;
            if p + 14 > room.len() {
                continue;
            }
            od.obj_nr = u16le(room, p + 4);
            od.x_pos = room[p + 7] as i32 * 8;
            od.y_pos = (room[p + 8] & 0x7F) as i32 * 8;
            od.parentstate = if room[p + 8] & 0x80 != 0 { 8 } else { 0 };
            od.width = room[p + 9] as i32 * 8;
            od.parent = room[p + 10];
            od.walk_x = room[p + 11] as i32 * 8;
            od.walk_y = (room[p + 12] & 0x1F) as i32 * 8;
            od.actordir = room[p + 13] & 7;
            od.height = (room[p + 13] & 0xF8) as i32;
            self.local[i + 1] = od;
        }
        self.update_object_states();
    }

    /// ScummEngine::updateObjectStates.
    pub fn update_object_states(&mut self) {
        for i in 1..self.local.len() {
            let nr = self.local[i].obj_nr as i32;
            if nr > 0 {
                self.local[i].state = self.get_state(nr);
            }
        }
    }

    /// ScummEngine::findObject (variante v2).
    pub fn find_object(&self, x: i32, y: i32) -> i32 {
        for i in 1..self.local.len() {
            let od = self.local[i];
            if od.obj_nr < 1 {
                continue;
            }
            if od.state & K_OBJECT_STATE_UNTOUCHABLE != 0 {
                continue;
            }
            let mut b = i;
            loop {
                let a = self.local[b].parentstate;
                b = self.local[b].parent as usize;
                if b == 0 {
                    if od.x_pos <= x
                        && od.width + od.x_pos > x
                        && od.y_pos <= y
                        && od.height + od.y_pos > y
                    {
                        return od.obj_nr as i32;
                    }
                    break;
                }
                if b >= self.local.len() {
                    break;
                }
                if self.local[b].state & K_OBJECT_STATE_INTRINSIC != a {
                    break;
                }
            }
        }
        0
    }

    /// ScummEngine::getObjectXYPos (v2): walk_x/walk_y en unidades de
    /// pantalla, y direccion convertida con oldDirToNewDir.
    pub fn get_object_xy_pos(&self, obj: i32) -> Option<(i32, i32, i32)> {
        let idx = self.get_object_index(obj)?;
        let od = self.local[idx];
        let x = od.walk_x >> V12_X_SHIFT;
        let y = od.walk_y >> V12_Y_SHIFT;
        Some((x, y, old_dir_to_new_dir((od.actordir & 3) as i32)))
    }

    pub fn get_inventory_slot(&self) -> Option<usize> {
        self.inventory.iter().position(|&o| o == 0)
    }

    /// ScummEngine::findInventory.
    pub fn find_inventory(&self, owner: u8, idx: i32) -> i32 {
        let mut count = 1;
        for &obj in self.inventory.iter() {
            if obj != 0 && self.get_owner(obj) == owner {
                if count == idx {
                    return obj;
                }
                count += 1;
            }
        }
        0
    }

    /// ScummEngine::getInventoryCount.
    pub fn get_inventory_count(&self, owner: u8) -> i32 {
        self.inventory
            .iter()
            .filter(|&&obj| obj != 0 && self.get_owner(obj) == owner)
            .count() as i32
    }

    /// Bloque y desplazamiento del OBCD de un objeto.
    pub fn obcd(&self, obj: i32) -> Option<(ObcdBase, usize)> {
        if obj < 1 {
            return None;
        }
        if self.get_owner(obj) != OF_OWNER_ROOM {
            let idx = self.inventory.iter().position(|&o| o == obj)?;
            return Some((ObcdBase::Inventory(idx), 0));
        }
        let idx = self.get_object_index(obj)?;
        Some((ObcdBase::Room, self.local[idx].obcd_offset as usize))
    }

    pub fn add_object_to_draw_que(&mut self, idx: usize) {
        if !self.draw_queue.contains(&idx) {
            self.draw_queue.push(idx);
        }
    }

    pub fn clear_draw_object_queue(&mut self) {
        self.draw_queue.clear();
    }
}

/// ScummEngine::oldDirToNewDir.
pub fn old_dir_to_new_dir(dir: i32) -> i32 {
    const NEW_DIR_TABLE: [i32; 4] = [270, 90, 180, 0];
    NEW_DIR_TABLE[(dir & 3) as usize]
}

/// ScummEngine::newDirToOldDir.
pub fn new_dir_to_old_dir(dir: i32) -> i32 {
    if dir >= 71 && dir <= 109 {
        return 1;
    }
    if dir >= 109 && dir <= 251 {
        return 2;
    }
    if dir >= 251 && dir <= 289 {
        return 0;
    }
    3
}

fn u16le(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}
