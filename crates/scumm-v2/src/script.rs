//! Maquina virtual de guiones de SCUMM v2.
//!
//! Referencia: ScummVM engines/scumm/script.cpp (runScript, runObjectScript,
//! stopScript, stopObjectScript, runScriptNested, getScriptBaseAddress,
//! resetScriptPointer, executeScript, fetchScriptByte/Word, stopObjectCode,
//! freezeScripts/unfreezeScripts, runAllScripts, decreaseScriptDelay),
//! engines/scumm/script_v2.cpp (getVar, getResultPos, getResultPosIndirect,
//! readVar/writeVar) y engines/scumm/script_v5.cpp (getVarOrDirectByte,
//! getVarOrDirectWord, setResult, jumpRelative).
//!
//! Detalle clave de v2: los bits 7, 6 y 5 del byte de opcode deciden si cada
//! parametro es una variable o un literal (PARAM_1 = 0x80, PARAM_2 = 0x40,
//! PARAM_3 = 0x20). La variable se lee con UN byte de indice.

use crate::engine::Engine;

/// Ranuras de guion simultaneas.
pub const NUM_SCRIPT_SLOT: usize = 80;
/// Profundidad maxima de anidamiento.
pub const MAX_NESTING: usize = 15;

pub const SS_DEAD: u8 = 0;
pub const SS_RUNNING: u8 = 1;
pub const SS_PAUSED: u8 = 2;
/// Bit de congelacion que freezeScripts activa en v2.
pub const SS_FROZEN: u8 = 0x80;

/// Valor centinela de "ningun guion en ejecucion" (0xFF en ScummVM).
pub const NO_SCRIPT: usize = 0xFF;

/// Donde vive el codigo de un guion (ScummVM: WIO_*).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Where {
    Global,
    Local,
    Room,
    Inventory,
    FlObject,
}

/// Bloque de codigo al que apunta el guion en ejecucion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CodeBase {
    /// Guion global numero n (tabla de scripts del indice).
    Global(usize),
    /// Bloque de recurso de la sala actual.
    Room,
    /// Codigo de un objeto del inventario (indice de la lista).
    Inventory(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct ScriptSlot {
    pub number: i32,
    pub offs: u32,
    pub status: u8,
    pub where_: Where,
    pub freeze_resistant: bool,
    pub recursive: bool,
    pub freeze_count: u8,
    pub delay: i32,
    pub cycle: u8,
    pub cutscene_override: bool,
}

impl Default for ScriptSlot {
    fn default() -> Self {
        ScriptSlot {
            number: 0,
            offs: 0,
            status: SS_DEAD,
            where_: Where::Global,
            freeze_resistant: false,
            recursive: false,
            freeze_count: 0,
            delay: 0,
            cycle: 1,
            cutscene_override: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Nest {
    pub number: i32,
    pub slot: usize,
    pub where_: Option<Where>,
}

/// Estado de la maquina virtual.
pub struct ScriptVm {
    pub slots: Vec<ScriptSlot>,
    pub nest: Vec<Nest>,
    pub num_nested: usize,
    /// Ranura en ejecucion, o NO_SCRIPT.
    pub current: usize,
    pub code_base: CodeBase,
    /// Posicion dentro del bloque de codigo.
    pub pos: usize,
    pub opcode: u8,
    pub result_var: usize,
    pub stack: Vec<i32>,
    // Estado de cinematica (o2_cutscene / o2_endCutscene / o2_beginOverride).
    pub cutscene_data: [i32; 4],
    pub cutscene_ptr: [u32; 1],
    pub cutscene_script: [u8; 1],
    pub cutscene_stack_ptr: usize,
}

impl Default for ScriptVm {
    fn default() -> Self {
        ScriptVm {
            slots: vec![ScriptSlot::default(); NUM_SCRIPT_SLOT],
            nest: vec![Nest::default(); MAX_NESTING],
            num_nested: 0,
            current: NO_SCRIPT,
            code_base: CodeBase::Room,
            pos: 0,
            opcode: 0,
            result_var: 0,
            stack: Vec::new(),
            cutscene_data: [0; 4],
            cutscene_ptr: [0; 1],
            cutscene_script: [0; 1],
            cutscene_stack_ptr: 0,
        }
    }
}

/// Mascaras de parametro: bits del byte de opcode.
pub const PARAM_1: u8 = 0x80;
pub const PARAM_2: u8 = 0x40;
pub const PARAM_3: u8 = 0x20;

impl Engine {
    // --- acceso al codigo ----------------------------------------------

    /// Byte de codigo en la posicion `pos` del bloque activo.
    pub fn code_at(&self, pos: usize) -> u8 {
        let blk: &[u8] = match self.vm.code_base {
            CodeBase::Global(id) => self.game.indexed(2, id).unwrap_or(&[]),
            CodeBase::Room => &self.room_blk,
            CodeBase::Inventory(idx) => self
                .inventory_code
                .get(idx)
                .map(|v| v.as_slice())
                .unwrap_or(&[]),
        };
        blk.get(pos).copied().unwrap_or(0)
    }

    pub fn fetch_byte(&mut self) -> u8 {
        let b = self.code_at(self.vm.pos);
        self.vm.pos += 1;
        b
    }

    pub fn fetch_word(&mut self) -> u16 {
        let lo = self.fetch_byte() as u16;
        let hi = self.fetch_byte() as u16;
        lo | (hi << 8)
    }

    pub fn fetch_word_signed(&mut self) -> i16 {
        self.fetch_word() as i16
    }

    /// ScummEngine_v2::getVar: indice de variable de un byte.
    pub fn get_var(&mut self) -> i32 {
        let var = self.fetch_byte() as usize;
        self.vars.read(var)
    }

    pub fn var_or_direct_byte(&mut self, mask: u8) -> i32 {
        if self.vm.opcode & mask != 0 {
            self.get_var()
        } else {
            self.fetch_byte() as i32
        }
    }

    pub fn var_or_direct_word(&mut self, mask: u8) -> i32 {
        if self.vm.opcode & mask != 0 {
            self.get_var()
        } else {
            self.fetch_word_signed() as i32
        }
    }

    /// ScummEngine_v2::getResultPos.
    pub fn get_result_pos(&mut self) {
        self.vm.result_var = self.fetch_byte() as usize;
    }

    /// ScummEngine_v2::getResultPosIndirect.
    pub fn get_result_pos_indirect(&mut self) {
        let var = self.fetch_byte() as usize;
        self.vm.result_var = self.vars.raw(var).max(0) as usize;
    }

    pub fn set_result(&mut self, value: i32) {
        let var = self.vm.result_var;
        let mut value = value;
        // Mejora de ScummVM (kEnhRestoredContent, ScummEngine_v2::writeVar):
        // el manual dice que un clic en la linea de frase la ejecuta, pero el
        // guion 4 de MM no pone a 1 la variable 34 en ese caso. Se fuerza en
        // el unico punto donde el guion la pone a 0.
        if var == 34
            && value == 0
            && self.vm.current != NO_SCRIPT
            && self.vm.slots[self.vm.current].number == 4
            && self.vm.slots[self.vm.current].where_ == Where::Global
            && self.vars.read(crate::vars::VAR_CLICK_AREA) == 5
        {
            value = 1;
        }
        self.vars.write(var, value);
    }

    /// ScummEngine_v5::jumpRelative: lee un desplazamiento con signo de 16
    /// bits y salta SOLO si la condicion es falsa.
    pub fn jump_relative(&mut self, cond: bool) {
        let off = self.fetch_word() as i16;
        if !cond {
            self.vm.pos = (self.vm.pos as isize).wrapping_add(off as isize) as usize;
        }
    }

    pub fn push(&mut self, v: i32) {
        self.vm.stack.push(v);
    }

    pub fn pop(&mut self) -> i32 {
        self.vm.stack.pop().unwrap_or(0)
    }

    // --- ranuras --------------------------------------------------------

    /// Primera ranura libre (la 0 se reserva).
    pub fn get_script_slot(&self) -> Option<usize> {
        (1..NUM_SCRIPT_SLOT).find(|&i| self.vm.slots[i].status == SS_DEAD)
    }

    pub fn is_script_in_use(&self, script: i32) -> bool {
        self.vm.slots.iter().any(|s| s.number == script && s.status != SS_DEAD)
    }

    /// Numero del guion que se esta ejecutando (0 si ninguno). Los de sala
    /// usan SCRIPT_NUM_EXCD / SCRIPT_NUM_ENCD.
    pub fn current_script(&self) -> i32 {
        if self.vm.current == NO_SCRIPT {
            0
        } else {
            self.vm.slots[self.vm.current].number
        }
    }

    pub fn is_script_running(&self, script: i32) -> bool {
        self.vm
            .slots
            .iter()
            .any(|s| s.number == script && s.status == SS_RUNNING)
    }

    /// ScummEngine::stopScript: solo guiones globales y locales.
    pub fn stop_script(&mut self, script: i32) {
        if script == 0 {
            return;
        }
        for i in 0..NUM_SCRIPT_SLOT {
            let s = self.vm.slots[i];
            if script == s.number
                && s.status != SS_DEAD
                && (s.where_ == Where::Global || s.where_ == Where::Local)
            {
                self.vm.slots[i].number = 0;
                self.vm.slots[i].status = SS_DEAD;
                if self.vm.current == i {
                    self.vm.current = NO_SCRIPT;
                }
            }
        }
        for i in 0..self.vm.num_nested {
            let n = self.vm.nest[i];
            if n.number == script && (n.where_ == Some(Where::Global) || n.where_ == Some(Where::Local)) {
                self.vm.nest[i].number = 0;
                self.vm.nest[i].slot = NO_SCRIPT;
                self.vm.nest[i].where_ = None;
            }
        }
    }

    /// ScummEngine::stopObjectScript.
    pub fn stop_object_script(&mut self, script: i32) {
        if script == 0 {
            return;
        }
        for i in 0..NUM_SCRIPT_SLOT {
            let s = self.vm.slots[i];
            if script == s.number
                && s.status != SS_DEAD
                && (s.where_ == Where::Room
                    || s.where_ == Where::Inventory
                    || s.where_ == Where::FlObject)
            {
                self.vm.slots[i].number = 0;
                self.vm.slots[i].status = SS_DEAD;
                if self.vm.current == i {
                    self.vm.current = NO_SCRIPT;
                }
            }
        }
        for i in 0..self.vm.num_nested {
            let n = self.vm.nest[i];
            if n.number == script
                && (n.where_ == Some(Where::Room)
                    || n.where_ == Some(Where::Inventory)
                    || n.where_ == Some(Where::FlObject))
            {
                self.vm.nest[i].number = 0;
                self.vm.nest[i].slot = NO_SCRIPT;
                self.vm.nest[i].where_ = None;
            }
        }
    }

    /// ScummEngine::stopObjectCode, variante de v2.
    pub fn stop_object_code(&mut self) {
        if self.vm.current == NO_SCRIPT {
            return;
        }
        let cur = self.vm.current;
        let s = self.vm.slots[cur];
        if s.where_ == Where::Global || s.where_ == Where::Local {
            self.stop_script(s.number);
        } else {
            self.vm.slots[cur].number = 0;
            self.vm.slots[cur].status = SS_DEAD;
        }
        self.vm.current = NO_SCRIPT;
    }

    /// ScummEngine_v5::o5_breakHere: termina el turno del guion actual.
    pub fn break_here(&mut self) {
        self.vm.current = NO_SCRIPT;
    }

    /// freezeScripts de v2: marca con 0x80 todas las ranuras vivas salvo la
    /// actual y las resistentes a congelacion.
    pub fn freeze_scripts(&mut self) {
        for i in 0..NUM_SCRIPT_SLOT {
            if self.vm.current != i
                && self.vm.slots[i].status != SS_DEAD
                && !self.vm.slots[i].freeze_resistant
            {
                self.vm.slots[i].status |= SS_FROZEN;
            }
        }
    }

    /// unfreezeScripts de v2: quita el bit de congelacion a todas.
    pub fn unfreeze_scripts(&mut self) {
        for i in 0..NUM_SCRIPT_SLOT {
            self.vm.slots[i].status &= !SS_FROZEN;
        }
    }

    /// ScummEngine::decreaseScriptDelay: resta `amount` y despierta el guion
    /// cuando el contador queda por debajo de cero (no al llegar a cero).
    pub fn decrease_script_delay(&mut self, amount: i32) {
        for s in self.vm.slots.iter_mut() {
            if s.status == SS_PAUSED {
                s.delay -= amount;
                if s.delay < 0 {
                    s.status = SS_RUNNING;
                    s.delay = 0;
                }
            }
        }
    }

    // --- arranque y ejecucion -------------------------------------------

    /// ScummEngine::getScriptBaseAddress.
    pub fn get_script_base_address(&mut self) {
        if self.vm.current == NO_SCRIPT {
            return;
        }
        let s = self.vm.slots[self.vm.current];
        self.vm.code_base = match s.where_ {
            Where::Global => CodeBase::Global(s.number.max(0) as usize),
            Where::Local | Where::Room | Where::FlObject => CodeBase::Room,
            Where::Inventory => {
                let idx = self
                    .objs
                    .inventory
                    .iter()
                    .position(|&o| o == s.number)
                    .unwrap_or(usize::MAX);
                CodeBase::Inventory(idx)
            }
        };
        if self.code_base_missing() {
            // ScummVM: en v2, si el recurso no existe, la ranura muere.
            self.vm.slots[self.vm.current].status = SS_DEAD;
            self.vm.current = NO_SCRIPT;
        }
    }

    fn code_base_missing(&self) -> bool {
        match self.vm.code_base {
            CodeBase::Global(id) => self.game.indexed(2, id).is_none(),
            CodeBase::Room => self.room_blk.is_empty(),
            CodeBase::Inventory(idx) => idx == usize::MAX,
        }
    }

    /// ScummEngine::resetScriptPointer.
    pub fn reset_script_pointer(&mut self) {
        if self.vm.current == NO_SCRIPT {
            return;
        }
        self.vm.pos = self.vm.slots[self.vm.current].offs as usize;
    }

    /// ScummEngine::updateScriptPtr: guarda el desplazamiento actual.
    pub fn update_script_ptr(&mut self) {
        if self.vm.current == NO_SCRIPT {
            return;
        }
        self.vm.slots[self.vm.current].offs = self.vm.pos as u32;
    }

    /// ScummEngine::runScriptNested.
    pub fn run_script_nested(&mut self, slot: usize) {
        self.update_script_ptr();
        if self.vm.num_nested >= MAX_NESTING {
            return;
        }
        let n = if self.vm.current == NO_SCRIPT {
            Nest { number: 0, slot: NO_SCRIPT, where_: None }
        } else {
            let s = self.vm.slots[self.vm.current];
            Nest { number: s.number, slot: self.vm.current, where_: Some(s.where_) }
        };
        self.vm.nest[self.vm.num_nested] = n;
        self.vm.num_nested += 1;

        self.vm.current = slot;
        self.get_script_base_address();
        self.reset_script_pointer();
        self.execute_script();

        if self.vm.num_nested != 0 {
            self.vm.num_nested -= 1;
        }
        if n.number != 0 {
            let s = self.vm.slots[n.slot];
            if s.number == n.number
                && Some(s.where_) == n.where_
                && s.status != SS_DEAD
                && s.freeze_count == 0
            {
                self.vm.current = n.slot;
                self.get_script_base_address();
                self.reset_script_pointer();
                return;
            }
        }
        self.vm.current = NO_SCRIPT;
    }

    /// ScummEngine::runScript (v2: todos los guiones del indice son globales).
    pub fn run_script(&mut self, script: usize, freeze_resistant: bool, recursive: bool) {
        if script == 0 {
            return;
        }
        if !recursive {
            self.stop_script(script as i32);
        }
        let Some(slot) = self.get_script_slot() else {
            return;
        };
        // En v2 el bytecode empieza en +4 (palabra de longitud + 2 bytes).
        let s = &mut self.vm.slots[slot];
        s.number = script as i32;
        s.offs = crate::script::RESOURCE_HEADER_SIZE as u32;
        s.status = SS_RUNNING;
        s.where_ = Where::Global;
        s.freeze_resistant = freeze_resistant;
        s.recursive = recursive;
        s.freeze_count = 0;
        s.delay = 0;
        s.cycle = 1;
        s.cutscene_override = false;
        self.run_script_nested(slot);
    }

    /// ScummEngine::runObjectScript.
    pub fn run_object_script(
        &mut self,
        object: i32,
        entry: i32,
        freeze_resistant: bool,
        recursive: bool,
        slot: Option<usize>,
    ) {
        if object == 0 {
            return;
        }
        let Some(where_) = self.where_is_object(object) else {
            return;
        };
        if where_ == Where::FlObject {
            return;
        }
        let Some(obcd) = self.get_obcd_offs(object) else {
            return;
        };
        let Some(offs) = self.get_verb_entrypoint(object, entry) else {
            return;
        };
        let slot = match slot {
            Some(s) => s,
            None => match self.get_script_slot() {
                Some(s) => s,
                None => return,
            },
        };
        let s = &mut self.vm.slots[slot];
        s.number = object;
        s.offs = (obcd + offs) as u32;
        s.status = SS_RUNNING;
        s.where_ = where_;
        s.freeze_resistant = freeze_resistant;
        s.recursive = recursive;
        s.freeze_count = 0;
        s.delay = 0;
        s.cycle = 1;
        s.cutscene_override = false;
        self.run_script_nested(slot);
    }

    /// ScummEngine::executeScript.
    pub fn execute_script(&mut self) {
        // Guarda contra guiones que nunca hacen breakHere: sin ella un guion
        // mal interpretado colgaria el navegador.
        let mut guard: u32 = 0;
        while self.vm.current != NO_SCRIPT {
            guard += 1;
            if guard > 200_000 {
                self.vm.current = NO_SCRIPT;
                break;
            }
            let op = self.fetch_byte();
            self.vm.opcode = op;
            if self.trace_on && self.trace.len() < 400_000 {
                let pos = self.vm.pos as u32;
                let n = self.vm.slots[self.vm.current].number as i32;
                self.trace.extend_from_slice(&n.to_le_bytes());
                self.trace.push(op);
                self.trace.extend_from_slice(&pos.to_le_bytes());
            }
            self.execute_opcode(op);
            // ScummVM deriva el puntero de script de `slot.offs`, asi que hay
            // que sincronizarlo tras cada opcode para que una reanudacion
            // posterior continue donde toca.
            if self.vm.current != NO_SCRIPT {
                self.vm.slots[self.vm.current].offs = self.vm.pos as u32;
            }
        }
    }

    /// ScummEngine::runAllScripts (v2: un solo ciclo).
    pub fn run_all_scripts(&mut self) {
        self.vm.current = NO_SCRIPT;
        for i in 0..NUM_SCRIPT_SLOT {
            if self.vm.slots[i].status == SS_RUNNING {
                self.vm.current = i;
                self.get_script_base_address();
                if self.vm.current == NO_SCRIPT {
                    continue;
                }
                self.reset_script_pointer();
                self.execute_script();
            }
        }
        self.vm.current = NO_SCRIPT;
    }
}

/// Tamano de la cabecera de recurso en v2 (GF_OLD_BUNDLE): el bytecode de
/// un guion global empieza 4 bytes despues del inicio del bloque.
pub const RESOURCE_HEADER_SIZE: usize = 4;
