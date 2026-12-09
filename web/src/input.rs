//! Entrada de raton/teclado y ejecucion de frases de SCUMM v2.
//!
//! Referencia: ScummVM engines/scumm/input.cpp (processInput),
//! engines/scumm/verbs.cpp (ScummEngine_v2::checkExecVerbs, findVerbAtPos,
//! checkV2Inventory, initV2MouseOver), engines/scumm/script.cpp
//! (ScummEngine_v2::runInputScript, checkAndRunSentenceScript) y
//! engines/scumm/scumm.cpp (scummLoop_updateScummVars).
//!
//! En v2 TODA la entrada pasa por el guion global 4: el motor solo rellena
//! VAR_CLICK_AREA / VAR_CLICK_VERB / VAR_CLICK_OBJECT y lo lanza.

use crate::engine::{Engine, NUM_VERBS, USERSTATE_IFACE_INVENTORY};
use crate::gfx::SCREEN_W;
use crate::script::NO_SCRIPT;
use crate::vars;

/// Pantallas virtuales de MM V2 DOS: initScreens(16, 144).
pub const MAIN_TOP: i32 = 16;
pub const VERB_TOP: i32 = 144;

/// _mouseAndKeyboardStat.
pub const MBS_LEFT_CLICK: u16 = 0x8000;
pub const MBS_RIGHT_CLICK: u16 = 0x4000;
pub const MBS_MOUSE_MASK: u16 = MBS_LEFT_CLICK | MBS_RIGHT_CLICK;
pub const MBS_MAX_KEY: u16 = 0x0200;
pub const KEY_ESCAPE: u16 = 27;

/// Zonas de clic (verbs.h).
pub const K_VERB_CLICK_AREA: i32 = 1;
pub const K_SCENE_CLICK_AREA: i32 = 2;
pub const K_INVENTORY_CLICK_AREA: i32 = 3;
pub const K_KEY_CLICK_AREA: i32 = 4;
pub const K_SENTENCE_CLICK_AREA: i32 = 5;

/// Guion global que recibe la entrada en v2.
const INPUT_SCRIPT: usize = 4;
/// Zona del inventario dentro de la pantalla de verbos.
const INVENTORY_AREA: i32 = 32;

/// Caja de resaltado de initV2MouseOver (coordenadas relativas a VERB_TOP).
#[derive(Clone, Copy, Debug)]
pub struct MouseOverBox {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub color: u8,
    pub hicolor: u8,
}

impl MouseOverBox {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

pub const K_INVENTORY_UP_ARROW: usize = 4;
pub const K_INVENTORY_DOWN_ARROW: usize = 5;
pub const K_SENTENCE_LINE: usize = 6;

/// _hiLiteColorVerbArrow / _hiLiteColorInvSentence en EGA.
pub const HILITE_COLOR: u8 = 14;
const INV_COLOR: u8 = 13;
const ARROW_COLOR: u8 = 1;

const fn mbox(left: i32, top: i32, right: i32, bottom: i32, color: u8) -> MouseOverBox {
    MouseOverBox { left, top, right, bottom, color, hicolor: HILITE_COLOR }
}

/// initV2MouseOver (PC, sin desplazamientos de C64).
pub const MOUSE_OVER_BOXES: [MouseOverBox; 7] = [
    mbox(0, 32, 144, 40, INV_COLOR),
    mbox(176, 32, 320, 40, INV_COLOR),
    mbox(0, 40, 144, 48, INV_COLOR),
    mbox(176, 40, 320, 48, INV_COLOR),
    mbox(144, 32, 176, 40, ARROW_COLOR),
    mbox(144, 40, 176, 48, ARROW_COLOR),
    mbox(0, 0, 320, 8, INV_COLOR),
];

impl Engine {
    // --- eventos desde JS --------------------------------------------------

    /// Mueve el cursor (coordenadas virtuales: 320x200 mas las filas de
    /// inventario extra de la pantalla alta).
    pub fn mouse_move(&mut self, x: i32, y: i32) {
        self.mouse_x = x.clamp(0, SCREEN_W as i32 - 1);
        self.mouse_y = y.clamp(0, self.layout.virtual_height() - 1);
    }

    /// Huecos de inventario a la vista (4 en el original; mas en pantalla
    /// alta, ver layout.rs).
    pub fn inv_slots(&self) -> i32 {
        self.layout.inv_rows * 2
    }

    /// Cajas de initV2MouseOver ampliadas a `inv_rows` filas, en coordenadas
    /// relativas a VERB_TOP: primero los huecos, luego flecha arriba, flecha
    /// abajo y linea de frase (ver `inv_up`, `inv_down`).
    pub fn mouse_boxes(&self) -> Vec<MouseOverBox> {
        let rows = self.layout.inv_rows;
        let mut v = Vec::with_capacity(rows as usize * 2 + 3);
        for r in 0..rows {
            let top = INVENTORY_AREA + 8 * r;
            v.push(mbox(0, top, 144, top + 8, INV_COLOR));
            v.push(mbox(176, top, 320, top + 8, INV_COLOR));
        }
        let last = INVENTORY_AREA + 8 * (rows - 1);
        v.push(mbox(144, INVENTORY_AREA, 176, INVENTORY_AREA + 8, ARROW_COLOR));
        v.push(mbox(144, last, 176, last + 8, ARROW_COLOR));
        v.push(MOUSE_OVER_BOXES[K_SENTENCE_LINE]);
        v
    }

    pub fn inv_up(&self) -> usize {
        self.inv_slots() as usize
    }

    pub fn inv_down(&self) -> usize {
        self.inv_slots() as usize + 1
    }

    /// Boton pulsado (1 = izquierdo, 2 = derecho).
    pub fn mouse_down(&mut self, x: i32, y: i32, button: u32) {
        self.mouse_move(x, y);
        if self.paused {
            self.paused = false;
            return;
        }
        self.pending_input = if button == 2 { MBS_RIGHT_CLICK } else { MBS_LEFT_CLICK };
    }

    /// Boton soltado: SCUMM solo reacciona a la pulsacion.
    pub fn mouse_up(&mut self, x: i32, y: i32, _button: u32) {
        self.mouse_move(x, y);
    }

    /// Tecla pulsada (codigo ASCII o codigo SCUMM < 0x200).
    pub fn key_down(&mut self, code: u16) {
        // ScummVM v2: la barra espaciadora pausa (printMessageAndPause) sin
        // pasar por los guiones; cualquier tecla o clic la quita.
        if self.paused {
            self.paused = false;
            return;
        }
        if code == b' ' as u16 {
            self.paused = true;
            return;
        }
        if code != 0 && code < MBS_MAX_KEY {
            self.pending_input = code;
        }
    }

    // --- bucle --------------------------------------------------------------

    /// ScummEngine::processInput + processKeyboard (v2): consume el evento
    /// pendiente. ESC salta la cinematica si VAR_CUTSCENEEXIT_KEY != 0 y
    /// llega a los guiones como el valor de esa variable.
    pub fn process_input(&mut self) {
        self.mouse_and_keyboard_stat = self.pending_input;
        self.pending_input = 0;
        if self.mouse_and_keyboard_stat == KEY_ESCAPE {
            let exit_key = self.vars.read(vars::VAR_CUTSCENEEXIT_KEY);
            if exit_key != 0 {
                self.abort_cutscene();
                self.mouse_and_keyboard_stat = exit_key as u16;
            }
        }
        // ScummEngine_v2::processKeyboard: las teclas F1..F9 (315..323) llegan
        // a los guiones v1/v2 como 1..9.
        let stat = self.mouse_and_keyboard_stat as i32;
        if stat != 0 {
            let v = if (315..=323).contains(&stat) { stat - 314 } else { stat };
            self.vars.write(vars::VAR_KEYPRESS, v);
        }
    }

    /// ScummEngine::abortCutscene (v2: un solo nivel de override).
    pub fn abort_cutscene(&mut self) {
        let offs = self.vm.cutscene_ptr[0];
        if offs != 0 {
            let slot = self.vm.cutscene_script[0] as usize;
            if slot < self.vm.slots.len() {
                self.vm.slots[slot].offs = offs;
                self.vm.slots[slot].status = crate::script::SS_RUNNING;
                self.vm.slots[slot].freeze_count = 0;
                self.vm.slots[slot].cutscene_override = false;
            }
            self.vars.write(vars::VAR_OVERRIDE, 1);
            self.vm.cutscene_ptr[0] = 0;
        }
    }

    /// ScummEngine::scummLoop_updateScummVars (v1/v2).
    pub fn update_scumm_vars(&mut self) {
        self.vars.write(vars::VAR_CAMERA_POS_X, self.camera_center >> 3);
        self.vars.write(vars::VAR_HAVE_MSG, self.have_msg as i32);
        let vx = self.mouse_x + self.camera_x as i32;
        let vy = self.mouse_y - MAIN_TOP;
        self.vars.write(vars::VAR_VIRT_MOUSE_X, vx >> 3);
        self.vars.write(vars::VAR_VIRT_MOUSE_Y, vy >> 1);
    }

    /// ScummEngine_v2::runInputScript.
    pub fn run_input_script(&mut self, click_area: i32, val: i32, _mode: i32) {
        self.vars.write(vars::VAR_CLICK_AREA, click_area);
        match click_area {
            K_VERB_CLICK_AREA => self.vars.write(vars::VAR_CLICK_VERB, val),
            K_INVENTORY_CLICK_AREA => self.vars.write(vars::VAR_CLICK_OBJECT, val),
            _ => {}
        }
        // Los argumentos (area, val, mode) van a variables locales que los
        // guiones v2 no pueden leer.
        self.run_script(INPUT_SCRIPT, false, false);
    }

    /// Rectangulo del verbo `slot` tal como lo deja drawVerb en v2.
    pub fn verb_rect(&self, slot: usize) -> (i32, i32, i32, i32) {
        let v = &self.verbs[slot];
        // getResourceSize(rtVerb) incluye el terminador: (len + 1 - 1) * 8.
        let right = (v.left + v.name.len() as i32 * 8).min(SCREEN_W as i32);
        (v.left, v.top, right, v.top + 8)
    }

    /// ScummEngine::findVerbAtPos.
    pub fn find_verb_at_pos(&self, x: i32, y: i32) -> usize {
        for i in (1..NUM_VERBS).rev() {
            let v = &self.verbs[i];
            if v.curmode != 1 || v.verbid == 0 || v.saveid != 0 {
                continue;
            }
            let (left, top, right, bottom) = self.verb_rect(i);
            if y < top || y >= bottom {
                continue;
            }
            if v.center {
                if x < -(right - 2 * left) || x >= right {
                    continue;
                }
            } else if x < left || x >= right {
                continue;
            }
            return i;
        }
        0
    }

    fn ego_owner(&self) -> u8 {
        self.vars.read(vars::VAR_EGO) as u8
    }

    /// ScummEngine_v2::checkV2Inventory.
    fn check_v2_inventory(&mut self, x: i32, y: i32) -> i32 {
        let y = y - VERB_TOP;
        if y < INVENTORY_AREA || self.mouse_and_keyboard_stat & MBS_LEFT_CLICK == 0 {
            return 0;
        }
        let count = self.objs.get_inventory_count(self.ego_owner());
        let boxes = self.mouse_boxes();
        let slots = self.inv_slots();
        if boxes[self.inv_up()].contains(x, y) {
            if self.inventory_offset >= 2 {
                self.inventory_offset -= 2;
            }
        } else if boxes[self.inv_down()].contains(x, y) && self.inventory_offset + slots < count {
            self.inventory_offset += 2;
        }
        let Some(object) = (0..slots as usize).find(|&i| boxes[i].contains(x, y)) else {
            return 0;
        };
        self.objs
            .find_inventory(self.ego_owner(), object as i32 + 1 + self.inventory_offset)
    }

    /// ScummEngine_v2::checkExecVerbs.
    pub fn check_exec_verbs(&mut self) {
        let stat = self.mouse_and_keyboard_stat;
        if !self.user_put || stat == 0 {
            return;
        }
        if stat < MBS_MAX_KEY {
            for i in 1..NUM_VERBS {
                let v = &self.verbs[i];
                if v.verbid != 0 && v.saveid == 0 && v.curmode == 1 && stat == v.key as u16 {
                    let id = v.verbid;
                    self.run_input_script(K_VERB_CLICK_AREA, id, 1);
                    return;
                }
            }
            let count = self.objs.get_inventory_count(self.ego_owner());
            let object = match stat as u8 {
                b'u' => {
                    if self.inventory_offset >= 2 {
                        self.inventory_offset -= 2;
                    }
                    return;
                }
                b'j' => {
                    if self.inventory_offset + self.inv_slots() < count {
                        self.inventory_offset += 2;
                    }
                    return;
                }
                b'i' => Some(0),
                b'o' => Some(1),
                b'k' => Some(2),
                b'l' => Some(3),
                _ => None,
            };
            if let Some(o) = object {
                let obj = self.objs.find_inventory(self.ego_owner(), o + 1 + self.inventory_offset);
                if obj > 0 {
                    self.run_input_script(K_INVENTORY_CLICK_AREA, obj, 0);
                }
                return;
            }
            self.run_input_script(K_KEY_CLICK_AREA, stat as i32, 1);
        } else if stat & MBS_MOUSE_MASK != 0 {
            let (x, y) = (self.mouse_x, self.mouse_y);
            let code = if stat & MBS_LEFT_CLICK != 0 { 1 } else { 2 };
            let in_verb_screen = y >= VERB_TOP;
            if in_verb_screen && y <= VERB_TOP + 8 {
                self.run_input_script(K_SENTENCE_CLICK_AREA, 0, 0);
            } else if in_verb_screen && y >= VERB_TOP + INVENTORY_AREA {
                let object = self.check_v2_inventory(x, y);
                if object > 0 {
                    self.run_input_script(K_INVENTORY_CLICK_AREA, object, 0);
                }
            } else {
                let over = self.find_verb_at_pos(x, y);
                if over != 0 {
                    let id = self.verbs[over].verbid;
                    self.run_input_script(K_VERB_CLICK_AREA, id, code);
                } else {
                    let in_main = (MAIN_TOP..VERB_TOP).contains(&y);
                    let area = if in_main { K_SCENE_CLICK_AREA } else { K_VERB_CLICK_AREA };
                    self.run_input_script(area, 0, code);
                }
            }
        }
    }

    /// ScummEngine::checkAndRunSentenceScript (v2: el guion de frase es el 2).
    pub fn check_and_run_sentence_script(&mut self) {
        let sentence_script = crate::support::SENTENCE_SCRIPT as usize;
        if self.is_script_in_use(sentence_script as i32) {
            let busy = self.vm.slots.iter().any(|s| {
                s.number == sentence_script as i32
                    && s.status != crate::script::SS_DEAD
                    && s.freeze_count == 0
            });
            if busy {
                return;
            }
        }
        if self.sentence_num == 0 || self.sentence[self.sentence_num - 1].freeze_count != 0 {
            return;
        }
        self.sentence_num -= 1;
        let st = self.sentence[self.sentence_num];
        if st.preposition && st.object_b == st.object_a {
            return;
        }
        self.vars.write(vars::VAR_ACTIVE_VERB, st.verb);
        self.vars.write(vars::VAR_ACTIVE_OBJECT1, st.object_a);
        self.vars.write(vars::VAR_ACTIVE_OBJECT2, st.object_b);
        let allowed = self.get_verb_entrypoint(st.object_a, st.verb).unwrap_or(0) != 0;
        self.vars.write(vars::VAR_VERB_ALLOWED, allowed as i32);
        self.vm.current = NO_SCRIPT;
        self.run_script(sentence_script, false, false);
    }

    /// ScummEngine_v2::handleMouseOver: el resaltado se calcula al pintar;
    /// aqui solo se reinicia el desplazamiento del inventario al cambiar de
    /// personaje.
    pub fn handle_mouse_over(&mut self, ego_changed: bool) {
        if ego_changed {
            self.inventory_offset = 0;
        }
    }

    /// Caja de resaltado bajo el cursor (checkV2MouseOver).
    pub fn mouse_over_box(&self) -> Option<usize> {
        if self.user_state & USERSTATE_IFACE_INVENTORY == 0 || self.cursor_state <= 0 {
            return None;
        }
        let (x, y) = (self.mouse_x, self.mouse_y - VERB_TOP);
        self.mouse_boxes().iter().position(|b| b.contains(x, y))
    }
}
