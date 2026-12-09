//! Tabla de variables de SCUMM v2 (Maniac Mansion V2, DOS/EGA).
//!
//! Referencia: ScummVM engines/scumm/vars.cpp (ScummEngine_v2::setupScummVars)
//! y engines/scumm/script_v2.cpp (ScummEngine_v2::readVar / writeVar).
//!
//! En v2 las variables son enteros de 32 bits con signo y no existen
//! variables de bit ni locales: los bits se manejan con los opcodes
//! o2_setBitVar / o2_getBitVar sobre esta misma tabla.

/// Numero de variables globales del motor.
pub const NUM_VARS: usize = 800;

// --- Numeros de variable de SCUMM v2 ------------------------------------
pub const VAR_EGO: usize = 0;
pub const VAR_CAMERA_POS_X: usize = 2;
pub const VAR_HAVE_MSG: usize = 3;
pub const VAR_ROOM: usize = 4;
pub const VAR_OVERRIDE: usize = 5;
pub const VAR_MACHINE_SPEED: usize = 6;
pub const VAR_CHARCOUNT: usize = 7;
pub const VAR_ACTIVE_VERB: usize = 8;
pub const VAR_ACTIVE_OBJECT1: usize = 9;
pub const VAR_ACTIVE_OBJECT2: usize = 10;
pub const VAR_NUM_ACTOR: usize = 11;
pub const VAR_CURRENT_LIGHTS: usize = 12;
pub const VAR_CURRENTDRIVE: usize = 13;
pub const VAR_MUSIC_TIMER: usize = 17;
pub const VAR_VERB_ALLOWED: usize = 18;
pub const VAR_ACTOR_RANGE_MIN: usize = 19;
pub const VAR_ACTOR_RANGE_MAX: usize = 20;
pub const VAR_CURSORSTATE: usize = 21;
pub const VAR_CAMERA_MIN_X: usize = 23;
pub const VAR_CAMERA_MAX_X: usize = 24;
pub const VAR_TIMER_NEXT: usize = 25;
pub const VAR_SENTENCE_VERB: usize = 26;
pub const VAR_SENTENCE_OBJECT1: usize = 27;
pub const VAR_SENTENCE_OBJECT2: usize = 28;
pub const VAR_SENTENCE_PREPOSITION: usize = 29;
pub const VAR_VIRT_MOUSE_X: usize = 30;
pub const VAR_VIRT_MOUSE_Y: usize = 31;
pub const VAR_CLICK_AREA: usize = 32;
pub const VAR_CLICK_VERB: usize = 33;
pub const VAR_CLICK_OBJECT: usize = 35;
pub const VAR_ROOM_RESOURCE: usize = 36;
pub const VAR_LAST_SOUND: usize = 37;
pub const VAR_BACKUP_VERB: usize = 38;
pub const VAR_KEYPRESS: usize = 39;
pub const VAR_CUTSCENEEXIT_KEY: usize = 40;
pub const VAR_TALK_ACTOR: usize = 41;

/// Tabla de variables globales.
pub struct Vars {
    v: Vec<i32>,
}

impl Vars {
    pub fn new() -> Self {
        Vars { v: vec![0; NUM_VARS] }
    }

    /// Lectura con la semantica de ScummEngine_v2::readVar: las variables
    /// 14, 15 y 16 son indirectas (el indice real es el valor que contienen).
    pub fn read(&self, var: usize) -> i32 {
        let var = if (14..=16).contains(&var) {
            let v = self.v[var];
            if v < 0 || v as usize >= NUM_VARS {
                return 0;
            }
            v as usize
        } else {
            var
        };
        if var >= NUM_VARS {
            return 0;
        }
        self.v[var]
    }

    /// Escritura con la semantica de ScummEngine_v2::writeVar, incluido el
    /// remapeo de la tecla de salida de cinematica.
    pub fn write(&mut self, var: usize, value: i32) {
        if var >= NUM_VARS {
            return;
        }
        let value = if var == VAR_CUTSCENEEXIT_KEY && (value == 4 || value == 13 || value == 64) {
            27
        } else {
            value
        };
        self.v[var] = value;
    }

    /// Acceso directo sin indireccion ni remapeo (para los opcodes de bits).
    pub fn raw(&self, var: usize) -> i32 {
        self.v.get(var).copied().unwrap_or(0)
    }

    pub fn raw_mut(&mut self, var: usize) -> Option<&mut i32> {
        self.v.get_mut(var)
    }

    pub fn reset(&mut self) {
        for v in self.v.iter_mut() {
            *v = 0;
        }
    }
}

impl Default for Vars {
    fn default() -> Self {
        Vars::new()
    }
}
