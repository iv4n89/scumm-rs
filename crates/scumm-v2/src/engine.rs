//! Nucleo del motor: estado global, carga de sala y bucle de frame.
//!
//! Referencia: ScummVM engines/scumm/scumm.cpp (resetScumm, setupScumm),
//! engines/scumm/room.cpp (startScene, setupRoomSubBlocks,
//! resetRoomSubBlocks) y engines/scumm/object.cpp.

use crate::gfx::{Framebuffer, SCREEN_H, SCREEN_W};
use crate::lfl::Game;
use crate::object::{self, ObcdBase, Objects};
use crate::room;
use crate::script::{ScriptVm, Where};
use crate::vars::{self, Vars};

/// Actor minimo: el modulo de actores sustituira este estado.
#[derive(Clone, Debug)]
pub struct Actor {
    pub number: i32,
    pub room: i32,
    pub x: i32,
    pub y: i32,
    pub facing: i32,
    pub moving: bool,
    pub costume: i32,
    pub talk_color: u8,
    pub elevation: i32,
    pub walkbox: u8,
    pub palette: [u8; 16],
    pub sound: [i32; 4],
    /// Visible en la sala actual.
    pub visible: bool,
    pub need_redraw: bool,
    /// Ancho en pixeles (para el hit-test aproximado).
    pub width: i32,
    /// Andador del crate maniac-actor: estado de verdad de la posicion,
    /// direccion y movimiento (ver actors.rs).
    pub w: scumm_actor::Actor,
    /// Estado de animacion del disfraz (CostumeData).
    pub cost: scumm_costume::ActorCostume,
}

impl Actor {
    pub fn new(number: i32) -> Self {
        Actor {
            number,
            room: 0,
            x: 0,
            y: 0,
            facing: 180,
            moving: false,
            costume: 0,
            talk_color: 15,
            elevation: 0,
            walkbox: 0,
            palette: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            sound: [0; 4],
            // ScummVM: un actor nace oculto; showActor lo muestra al
            // entrar en la sala actual.
            visible: false,
            need_redraw: true,
            width: 16,
            w: scumm_actor::Actor::new(number.max(0) as usize),
            cost: scumm_costume::ActorCostume::new(),
        }
    }

    pub fn is_in_current_room(&self, room: i32) -> bool {
        self.room == room
    }
}

/// Ranura de verbo (ScummVM VerbSlot).
#[derive(Clone, Debug, Default)]
pub struct VerbSlot {
    pub verbid: i32,
    pub curmode: u8,
    pub color: u8,
    pub hicolor: u8,
    pub dimcolor: u8,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub orig_left: i32,
    pub key: u8,
    /// ScummVM `saveid`: 0 = verbo activo (v2 nunca guarda verbos).
    pub saveid: u8,
    pub prep: u8,
    pub center: bool,
    pub name: Vec<u8>,
}

/// Entrada de la frase (ScummVM SentenceTab).
#[derive(Clone, Copy, Debug, Default)]
pub struct SentenceTab {
    pub verb: i32,
    pub object_a: i32,
    pub object_b: i32,
    pub preposition: bool,
    pub freeze_count: u8,
}

pub const NUM_SENTENCE: usize = 6;
pub const NUM_VERBS: usize = 100;
pub const NUM_ACTORS: usize = 25;

/// Estado de la interfaz de usuario (USERSTATE_* de ScummVM, scumm.h:226).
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

/// _numNewNames: huecos de nombres nuevos de objeto.
pub const NUM_NEW_NAMES: usize = 50;
/// Numero de huecos de guardado (o4_saveLoadGame devuelve 100).
pub const NUM_SAVE_SLOTS: usize = 100;

pub struct Engine {
    pub game: Game,
    pub vars: Vars,
    pub vm: ScriptVm,
    pub objs: Objects,
    /// Bloque de recurso de la sala actual (con su palabra de longitud).
    pub room_blk: Vec<u8>,
    pub room: usize,
    pub room_w: usize,
    pub room_h: usize,
    /// Fondo de la sala: indices de paleta por columnas.
    pub background: Vec<u8>,
    pub camera_x: usize,
    /// Codigo de los objetos del inventario (rtInventory).
    pub inventory_code: Vec<Vec<u8>>,
    pub actors: Vec<Actor>,
    pub verbs: Vec<VerbSlot>,
    pub sentence: Vec<SentenceTab>,
    pub sentence_num: usize,
    pub user_state: u8,
    pub user_put: bool,
    pub full_redraw: bool,
    pub fb: Framebuffer,
    pub frame: u32,
    /// Maquina del tiempo (no se guarda en las partidas).
    pub rewind: crate::rewind::Rewind,
    /// Objetivo elegido con Tab (ayuda de teclado).
    pub hotspot: Option<crate::hotspots::Target>,
    /// Mostrar las teclas de verbos e inventario (mientras se pulsa Mayus).
    pub key_hints: bool,
    /// Ticks que quedan de "Ver objetos" (hotspots.rs).
    pub show_hotspots: u32,
    /// Avisos de callejon sin salida.
    pub dead_ends: crate::deadends::DeadEnds,
    /// Perfil del juego (profile.rs).
    pub profile: &'static crate::profile::GameProfile,
    /// Menu, ayuda, panel de personajes y avisos (menu.rs).
    pub ui: crate::menu::Ui,
    /// Reparto de la pantalla (layout.rs).
    pub layout: crate::layout::Layout,

    // --- estado añadido para el interprete de guiones -------------------
    pub rng: crate::support::Rng,
    /// _resourceMapper de o5_pseudoRoom.
    pub resource_mapper: [u8; 128],
    /// _roomPalette de o2_roomOps (SO_ROOM_COLOR).
    pub room_palette: [u8; 16],
    /// _flashlight de o2_lights.
    pub flashlight: (u8, u8),
    /// Centro de la camara en pixeles y destino.
    pub camera_center: i32,
    pub camera_dest: i32,
    pub camera_mode: u8,
    /// Actor al que sigue la camara (-1 = ninguno).
    pub camera_follow: i32,
    /// _talkingActor / _haveMsg.
    pub talking_actor: i32,
    pub have_msg: u8,
    /// _string[0].color y _charsetColor.
    pub string_color: u8,
    pub charset_color: u8,
    /// _actorToPrintStrFor.
    pub actor_to_print_str_for: i32,
    /// rtActorName por numero de actor.
    pub actor_names: Vec<Vec<u8>>,
    /// _newNames y los recursos rtObjectName asociados.
    pub new_names: Vec<i32>,
    pub object_name_res: Vec<Vec<u8>>,
    /// Sonidos en curso (ids).
    pub sounds_running: Vec<i32>,
    /// Huecos de guardado en memoria.
    pub save_slots: Vec<Option<Vec<u8>>>,
    /// Escrituras de cada hueco: la web sincroniza su almacen cuando cambia
    /// (dos partidas distintas suelen medir lo mismo).
    pub slot_writes: Vec<u32>,
    /// Datos de cada hueco para la pantalla de partidas (menu.rs): sala,
    /// miniatura y la fecha que anade la web. No van dentro de la partida.
    pub slot_meta: Vec<Vec<u8>>,
    /// Ultima vista de juego (la sala, en colores EGA) para las miniaturas.
    pub last_view: Vec<u8>,
    pub last_view_room: u8,
    /// Velocidad del texto del menu: 0 lento, 1 normal, 2 rapido.
    pub text_speed: u8,
    // --- texto (text.rs) ---------------------------------------------------
    /// _charsetBuffer / _charsetBufPos.
    pub charset_buffer: Vec<u8>,
    pub charset_buf_pos: usize,
    pub keep_text: bool,
    pub msg_count: i32,
    /// _talkDelay en ticks de 1/60 s.
    pub talk_delay: i32,
    pub next_left: i32,
    pub next_top: i32,
    pub default_text_speed: i32,
    pub use_talk_anims: bool,
    /// Capa con el texto impreso y si tiene algo (_charset->_hasMask).
    pub text: crate::text::TextLayer,
    pub text_has_mask: bool,
    // --- entrada (input.rs) -----------------------------------------------
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// Evento recibido de JS y aun no procesado.
    pub pending_input: u16,
    /// _mouseAndKeyboardStat de la vuelta actual.
    pub mouse_and_keyboard_stat: u16,
    /// _cursor.state.
    pub cursor_state: i32,
    pub inventory_offset: i32,
    /// Ticks de 1/60 s acumulados desde la ultima vuelta del bucle.
    pub loop_wait: u32,
    /// _sentenceBuf ya compuesto.
    pub sentence_buf: Vec<u8>,
    pub verb_dirty: bool,
    pub inventory_dirty: bool,
    pub text_dirty: bool,
    pub ego_positioned: bool,
    /// Hay que repintar los objetos de la sala.
    pub objects_dirty: bool,
    /// Imagen decodificada de cada objeto local (mismo indice que objs.local).
    pub obj_images: Vec<Option<scumm_objimage::ObjectImage>>,
    /// Imagen completa de la sala decodificada con su mascara zplane.
    pub room_mask: Option<scumm_objimage::ObjectImage>,
    /// Cajas de la sala actual.
    pub walk_boxes: scumm_actor::WalkBoxes,
    /// Disfraces ya cargados (indice = numero de disfraz).
    pub costumes: Vec<Option<scumm_costume::Costume>>,
    /// Bytes de la lista de recursos que la sala precarga.
    pub room_preload: Vec<u8>,
    /// Trazado de opcodes (depuracion): registros de 9 bytes
    /// [guion i32][opcode u8][pos u32].
    pub trace: Vec<u8>,
    pub trace_on: bool,
    /// Pausa con la barra espaciadora (printMessageAndPause en v2).
    pub paused: bool,
}

impl Engine {
    pub fn new() -> Self {
        Engine {
            game: Game::new(),
            vars: Vars::new(),
            vm: ScriptVm::default(),
            objs: Objects::new(&[]),
            room_blk: Vec::new(),
            room: 0,
            room_w: 0,
            room_h: 0,
            background: Vec::new(),
            camera_x: 0,
            inventory_code: vec![Vec::new(); object::NUM_INVENTORY],
            actors: (0..NUM_ACTORS).map(|i| Actor::new(i as i32)).collect(),
            verbs: vec![VerbSlot::default(); NUM_VERBS],
            sentence: vec![SentenceTab::default(); NUM_SENTENCE],
            sentence_num: 0,
            user_state: 0,
            user_put: true,
            full_redraw: true,
            fb: Framebuffer::new(),
            frame: 0,
            rewind: Default::default(),
            hotspot: None,
            key_hints: false,
            show_hotspots: 0,
            dead_ends: Default::default(),
            profile: crate::profile::current(),
            ui: Default::default(),
            layout: Default::default(),
            rng: crate::support::Rng::new(),
            resource_mapper: [0; 128],
            room_palette: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            flashlight: (0, 0),
            camera_center: SCREEN_W as i32 / 2,
            camera_dest: SCREEN_W as i32 / 2,
            camera_mode: crate::support::CAMERA_NORMAL,
            camera_follow: -1,
            talking_actor: 0xFF,
            have_msg: 0,
            string_color: 15,
            charset_color: 15,
            actor_to_print_str_for: 0xFF,
            actor_names: vec![Vec::new(); NUM_ACTORS],
            new_names: vec![0; NUM_NEW_NAMES],
            object_name_res: vec![Vec::new(); NUM_NEW_NAMES],
            sounds_running: Vec::new(),
            save_slots: vec![None; NUM_SAVE_SLOTS],
            slot_writes: vec![0; NUM_SAVE_SLOTS],
            slot_meta: vec![Vec::new(); NUM_SAVE_SLOTS],
            last_view: Vec::new(),
            last_view_room: 0,
            text_speed: 1,
            charset_buffer: Vec::new(),
            charset_buf_pos: 0,
            keep_text: false,
            msg_count: 0,
            talk_delay: 0,
            next_left: 0,
            next_top: 0,
            default_text_speed: crate::text::DEFAULT_TEXT_SPEED,
            use_talk_anims: false,
            text: crate::text::TextLayer::default(),
            text_has_mask: false,
            mouse_x: 0,
            mouse_y: 0,
            pending_input: 0,
            mouse_and_keyboard_stat: 0,
            cursor_state: 0,
            inventory_offset: 0,
            loop_wait: 0,
            sentence_buf: Vec::new(),
            verb_dirty: true,
            inventory_dirty: true,
            text_dirty: true,
            ego_positioned: false,
            objects_dirty: true,
            obj_images: Vec::new(),
            room_mask: None,
            walk_boxes: scumm_actor::WalkBoxes::default(),
            costumes: Vec::new(),
            room_preload: Vec::new(),
            trace: Vec::new(),
            trace_on: false,
            paused: false,
        }
    }

    /// Parsea el indice y prepara las tablas globales.
    pub fn init(&mut self) -> bool {
        if self.game.build().is_err() {
            return false;
        }
        let Some(index) = self.game.index.as_ref() else {
            return false;
        };
        self.objs = Objects::new(&index.object_flags);
        true
    }

    /// Carga una sala: bloque, fondo, objetos y cajas.
    pub fn start_room(&mut self, room: usize) -> bool {
        let Some(blk) = self.game.indexed(0, room) else {
            return false;
        };
        self.room_blk = blk.to_vec();
        let Some(header) = room::parse_header(&self.room_blk) else {
            return false;
        };
        self.background = room::decode_background(&self.room_blk, &header);
        self.room = room;
        self.room_w = header.width as usize;
        self.room_h = header.height as usize;
        self.objs.reset_room_objects(&self.room_blk);
        self.obj_images = self
            .objs
            .local
            .iter()
            .map(|od| {
                if od.obj_nr == 0 || od.obim_offset == 0 {
                    return None;
                }
                scumm_objimage::ObjectImage::parse_sized(
                    &self.room_blk,
                    od.obim_offset as usize,
                    od.width,
                    od.height,
                )
            })
            .collect();
        self.vars.write(vars::VAR_ROOM_RESOURCE, room as i32);
        // Lista de ids de sonidos y guiones que la sala precarga.
        let num_objects = self.room_blk.get(20).copied().unwrap_or(0) as usize;
        let start = 28 + num_objects * 4;
        self.room_preload = self.room_blk.get(start..).unwrap_or(&[]).to_vec();
        self.room_mask = scumm_objimage::ObjectImage::parse_sized(
            &self.room_blk,
            header.im00 as usize,
            header.width as i32,
            header.height as i32,
        );
        self.walk_boxes =
            scumm_actor::WalkBoxes::parse(&self.room_blk, header.box_offs as usize).unwrap_or_default();
        self.objects_dirty = true;
        self.full_redraw = true;
        true
    }

    // --- acceso a los OBCD -----------------------------------------------

    /// Bytes del OBCD de un objeto, desde la posicion de su palabra de
    /// longitud (igual que ScummEngine::getOBCDFromObject).
    pub fn obcd_bytes(&self, base: ObcdBase, off: usize) -> &[u8] {
        match base {
            ObcdBase::Room => self.room_blk.get(off..).unwrap_or(&[]),
            ObcdBase::Inventory(idx) => self
                .inventory_code
                .get(idx)
                .map(|v| v.get(off..).unwrap_or(&[]))
                .unwrap_or(&[]),
        }
    }

    /// ScummEngine::getOBCDOffs: desplazamiento del OBCD dentro de su bloque.
    pub fn get_obcd_offs(&self, obj: i32) -> Option<usize> {
        self.objs.obcd(obj).map(|(_, off)| off)
    }

    /// ScummEngine::getOBCDFromObject: bloque y desplazamiento.
    pub fn get_obcd_from_object(&self, obj: i32) -> Option<(ObcdBase, usize)> {
        self.objs.obcd(obj)
    }

    /// ScummEngine::whereIsObject.
    pub fn where_is_object(&self, obj: i32) -> Option<Where> {
        self.objs.where_is_object(obj)
    }

    /// ScummEngine::getVerbEntrypoint (v2): la tabla de verbos esta en
    /// OBCD + 15 (GF_SMALL_HEADER: no se suma _resourceHeaderSize) y cada
    /// entrada es [verbo, desplazamiento]; 0xFF es la entrada por defecto.
    pub fn get_verb_entrypoint(&self, obj: i32, entry: i32) -> Option<usize> {
        let (base, off) = self.objs.obcd(obj)?;
        let blk = self.obcd_bytes(base, off);
        let mut p = 15usize;
        loop {
            let verb = *blk.get(p)?;
            if verb == 0 {
                return None;
            }
            if verb as i32 == entry || verb == 0xFF {
                return Some(*blk.get(p + 1)? as usize);
            }
            p += 2;
        }
    }

    /// Byte de clase del objeto (o2_ifClassOfIs).
    pub fn get_object_class(&self, obj: i32) -> Option<u8> {
        let (base, off) = self.objs.obcd(obj)?;
        self.obcd_bytes(base, off).get(6).copied()
    }

    /// Preposicion del objeto (o2_getObjPreposition / o2_setObjPreposition).
    pub fn get_object_preposition(&self, obj: i32) -> Option<u8> {
        let (base, off) = self.objs.obcd(obj)?;
        self.obcd_bytes(base, off).get(12).map(|b| b >> 5)
    }

    pub fn set_object_preposition(&mut self, obj: i32, prep: u8) {
        let Some((base, off)) = self.objs.obcd(obj) else {
            return;
        };
        let blk = match base {
            ObcdBase::Room => &mut self.room_blk,
            ObcdBase::Inventory(idx) => match self.inventory_code.get_mut(idx) {
                Some(v) => v,
                None => return,
            },
        };
        if let Some(b) = blk.get_mut(off + 12) {
            *b = (*b & 0x1F) | (prep << 5);
        }
    }

    /// ScummEngine::addObjectToInventory (GF_OLD_BUNDLE): copia el recurso
    /// OBCD entero, incluida su palabra de longitud.
    pub fn add_object_to_inventory(&mut self, obj: i32) -> bool {
        let Some((base, off)) = self.objs.obcd(obj) else {
            return false;
        };
        if base != ObcdBase::Room {
            return false;
        }
        let Some(&len) = self.room_blk.get(off) else {
            return false;
        };
        let len = u16::from_le_bytes([len, *self.room_blk.get(off + 1).unwrap_or(&0)]) as usize;
        if len == 0 || off + len > self.room_blk.len() {
            return false;
        }
        let Some(slot) = self.objs.get_inventory_slot() else {
            return false;
        };
        self.objs.inventory[slot] = obj;
        self.inventory_code[slot] = self.room_blk[off..off + len].to_vec();
        true
    }

    // --- bucle de frame ---------------------------------------------------

    /// Avanza un frame: retardos, guiones y actores.
    /// Un tick de 1/60 s (lo llama JS a 60 Hz).
    ///
    /// Como en `ScummEngine::go`, el bucle del juego solo da una vuelta cada
    /// `VAR_TIMER_NEXT` ticks (minimo 1) y recibe ese numero como `delta`.
    pub fn tick(&mut self) {
        if self.paused || self.ui_open() {
            return;
        }
        self.frame = self.frame.wrapping_add(1);
        self.loop_wait += 1;
        let next = self.vars.read(vars::VAR_TIMER_NEXT).max(1) as u32;
        if self.loop_wait < next {
            return;
        }
        let delta = self.loop_wait as i32;
        self.loop_wait = 0;
        self.scumm_loop(delta);
        self.rewind_tick(delta as u32);
        self.dead_ends_tick(delta as u32);
    }

    /// Una vuelta del bucle principal (ScummEngine::scummLoop, ruta v2).
    pub fn scumm_loop(&mut self, delta: i32) {
        let delta = delta.min(15);
        self.decrease_script_delay(delta);
        self.talk_delay = (self.talk_delay - delta).max(0);
        let old_ego = self.vars.read(vars::VAR_EGO);

        self.display_dialog();
        self.process_input();
        self.update_scumm_vars();
        self.run_all_scripts();
        self.check_exec_verbs();
        self.check_and_run_sentence_script();

        if self.room != 0 {
            self.walk_actors();
            self.update_camera();
            self.objs.update_object_states();
            self.animate_actors();
            let ego_changed = old_ego != self.vars.read(vars::VAR_EGO);
            self.handle_mouse_over(ego_changed);
        }
        self.full_redraw = false;
        self.show_hotspots = self.show_hotspots.saturating_sub(1);
    }

    pub fn render(&mut self) {
        self.fb.clear(0);
        if self.room_h == 0 {
            return;
        }
        for y in 0..self.room_h.min(SCREEN_H) {
            for x in 0..SCREEN_W {
                let sx = x + self.camera_x;
                if sx >= self.room_w {
                    continue;
                }
                let c = self.background[sx * self.room_h + y];
                self.fb.put(x, y, c);
            }
        }
    }
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new()
    }
}
