//! Interfaz propia dibujada dentro del juego (no esta en el original): menu
//! de opciones, ayuda de teclado, panel de personajes y avisos breves.
//!
//! Se abre con el icono de la esquina superior derecha, con ESC cuando no
//! hay escena que saltar o con F1 (la ayuda). Mientras esta abierta el
//! juego se detiene. Lo que depende del navegador (audio, efecto CRT,
//! archivos, partida nueva) se pide a la pagina con un codigo de accion
//! (`take_ui_action`) y la pagina informa del estado con `set_ui_option`.
//!
//! Los textos van sin tildes: la fuente del juego no las tiene.

use std::collections::VecDeque;

use scumm_charset::Surface;

use crate::engine::Engine;
use crate::gfx::SCREEN_W;
use crate::input::VERB_TOP;
use crate::vars;

// Colores EGA.
const BLACK: u8 = 0;
const GREEN: u8 = 2;
const MAGENTA: u8 = 5;
const GRAY: u8 = 7;
const DARK_GRAY: u8 = 8;
const LIGHT_MAGENTA: u8 = 13;
const YELLOW: u8 = 14;
const WHITE: u8 = 15;

const LINE_H: i32 = 9;
/// Pantalla de partidas: 3 x 3 casillas.
const SAVE_COLS: usize = 3;
const SAVE_CELLS: usize = 9;
/// Teclas propias de la interfaz (ademas de ASCII, ESC = 27 y F1 = 315).
pub const UI_KEY_UP: u16 = 1;
pub const UI_KEY_DOWN: u16 = 2;
pub const UI_KEY_LEFT: u16 = 3;
pub const UI_KEY_RIGHT: u16 = 4;
const KEY_BACKSPACE: u16 = 8;
const KEY_ENTER: u16 = 13;
const KEY_ESC: u16 = 27;
const KEY_F1: u16 = 315;
const KEY_F5: u16 = 319;

/// Iconos de la linea de dialogo: menu (siempre) y ayuda (con teclado).
const MENU_ICON: Rect = Rect { left: 296, top: 0, right: 320, bottom: 14 };
const HELP_ICON: Rect = Rect { left: 272, top: 0, right: 296, bottom: 14 };

/// Avisos breves: unos 3 s (se cuentan fotogramas dibujados).
const TOAST_FRAMES: u32 = 180;

/// Opciones que conoce la pagina.
#[derive(Clone, Copy)]
pub enum UiOption {
    Sound = 0,
    Music = 1,
    Crt = 2,
    CrtAvailable = 3,
    FastForward = 4,
    Keyboard = 5,
    Fullscreen = 6,
    FullscreenAvailable = 7,
    Vibration = 8,
    /// Pantalla tactil (para ofrecer la vibracion).
    Touch = 9,
    PixelPerfect = 10,
}

/// Peticiones a la pagina.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiAction {
    ToggleSound = 1,
    ToggleMusic = 2,
    ToggleCrt = 3,
    ToggleFastForward = 4,
    ExportSaves = 5,
    ImportSaves = 6,
    NewGame = 7,
    ToggleFullscreen = 8,
    ToggleVibration = 9,
    TogglePixelPerfect = 10,
    /// La velocidad del texto ha cambiado (la pagina la recuerda).
    TextSpeed = 11,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Overlay {
    #[default]
    None,
    Menu,
    Help,
    Kids,
    /// Deslizador de la maquina del tiempo (rewind.rs).
    Rewind,
    /// Partidas con miniatura (guardar o cargar).
    Saves,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Continue,
    SkipScene,
    SaveLoad,
    Rewind,
    GameMenu,
    ShowObjects,
    Kids,
    FastForward,
    Sound,
    Music,
    Crt,
    TextSpeed,
    PixelPerfect,
    Fullscreen,
    Vibration,
    Export,
    Import,
    Help,
    NewGame,
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[derive(Default)]
pub struct Ui {
    pub overlay: Overlay,
    sel: usize,
    /// "Nueva partida" pide una segunda pulsacion.
    confirm_new: bool,
    /// Arrastrando el deslizador de retroceso.
    dragging: bool,
    options: [bool; 11],
    /// Pantalla de partidas: en modo guardar (si no, cargar).
    saves_save: bool,
    actions: VecDeque<UiAction>,
    toast: Option<(Vec<u8>, u32)>,
}

impl Ui {
    fn opt(&self, o: UiOption) -> bool {
        self.options[o as usize]
    }
}

fn yes_no(label: &str, on: bool) -> Vec<u8> {
    format!("{label}: {}", if on { "si" } else { "no" }).into_bytes()
}

impl Engine {
    pub fn ui_open(&self) -> bool {
        self.ui.overlay != Overlay::None
    }

    pub fn set_ui_option(&mut self, o: usize, on: bool) {
        if let Some(v) = self.ui.options.get_mut(o) {
            *v = on;
        }
    }

    pub fn take_ui_action(&mut self) -> Option<UiAction> {
        self.ui.actions.pop_front()
    }

    /// Aviso breve en la parte baja de la sala.
    pub fn toast(&mut self, text: &[u8]) {
        self.ui.toast = Some((text.to_vec(), TOAST_FRAMES));
    }

    fn open(&mut self, o: Overlay) {
        self.ui.overlay = o;
        self.ui.sel = 0;
        self.ui.confirm_new = false;
        self.hotspot = None;
    }

    fn menu_line_h(&self) -> i32 {
        if self.layout.big {
            20
        } else {
            LINE_H
        }
    }

    fn cutscene_skippable(&self) -> bool {
        self.vars.read(vars::VAR_CUTSCENEEXIT_KEY) != 0
    }

    fn menu_items(&self) -> Vec<(Item, Vec<u8>, bool)> {
        let ui = &self.ui;
        let mut v: Vec<(Item, Vec<u8>, bool)> = vec![(Item::Continue, b"Continuar".to_vec(), true)];
        if self.cutscene_skippable() {
            v.push((Item::SkipScene, b"Saltar escena".to_vec(), true));
        }
        v.push((Item::SaveLoad, b"Guardar o cargar".to_vec(), true));
        v.push((Item::GameMenu, b"Menu del juego (F5)".to_vec(), true));
        v.push((Item::Rewind, b"Volver atras".to_vec(), self.rewind.can_rewind()));
        v.push((Item::ShowObjects, b"Ver objetos".to_vec(), self.user_put));
        if !self.profile.party.is_empty() {
            v.push((Item::Kids, self.profile.party_label.as_bytes().to_vec(), true));
        }
        v.push((
            Item::FastForward,
            format!("Velocidad: {}", if ui.opt(UiOption::FastForward) { "x4" } else { "normal" }).into_bytes(),
            true,
        ));
        v.push((Item::Sound, yes_no("Sonido", ui.opt(UiOption::Sound)), true));
        v.push((Item::Music, yes_no("Musica", ui.opt(UiOption::Music)), true));
        if ui.opt(UiOption::CrtAvailable) {
            v.push((Item::Crt, yes_no("Efecto CRT", ui.opt(UiOption::Crt)), true));
        }
        let speed = ["lento", "normal", "rapido"][self.text_speed.min(2) as usize];
        v.push((Item::TextSpeed, format!("Texto: {speed}").into_bytes(), true));
        v.push((Item::PixelPerfect, yes_no("Pixel exacto", ui.opt(UiOption::PixelPerfect)), true));
        if ui.opt(UiOption::FullscreenAvailable) {
            v.push((Item::Fullscreen, yes_no("Pantalla completa", ui.opt(UiOption::Fullscreen)), true));
        }
        if ui.opt(UiOption::Touch) {
            v.push((Item::Vibration, yes_no("Vibracion", ui.opt(UiOption::Vibration)), true));
        }
        v.push((Item::Export, b"Exportar partidas".to_vec(), true));
        v.push((Item::Import, b"Importar partidas".to_vec(), true));
        v.push((Item::Help, b"Ayuda de teclado".to_vec(), true));
        let new_label: &[u8] = if ui.confirm_new { b"Nueva partida? Pulsa otra vez" } else { b"Nueva partida" };
        v.push((Item::NewGame, new_label.to_vec(), true));
        v
    }

    /// Recuadro del menu y de cada opcion.
    fn menu_layout(&self, items: &[(Item, Vec<u8>, bool)]) -> (Rect, Vec<Rect>) {
        let font = self.font();
        let w = items
            .iter()
            .map(|(_, l, _)| l.iter().map(|&c| font.char_width(c)).sum::<i32>())
            .max()
            .unwrap_or(0)
            .max(120)
            + 24;
        // En el panel grande (movil en vertical) las filas son mas altas
        // para tocarlas con el dedo.
        let lh = self.menu_line_h();
        let h = items.len() as i32 * lh + LINE_H + 12;
        let left = (SCREEN_W as i32 - w) / 2;
        let top = ((self.layout.height - h) / 2).max(0);
        let rows = (0..items.len() as i32)
            .map(|i| {
                let y = top + 6 + LINE_H + i * lh;
                Rect { left: left + 2, top: y, right: left + w - 2, bottom: y + lh }
            })
            .collect();
        (Rect { left, top, right: left + w, bottom: top + h }, rows)
    }

    fn activate(&mut self, item: Item) {
        if item != Item::NewGame {
            self.ui.confirm_new = false;
        }
        let close = |e: &mut Engine| e.ui.overlay = Overlay::None;
        match item {
            Item::Continue => close(self),
            Item::SkipScene => {
                close(self);
                self.key_down(KEY_ESC);
            }
            Item::SaveLoad => {
                self.open(Overlay::Saves);
                self.ui.saves_save = false;
            }
            Item::GameMenu => {
                close(self);
                self.key_down(KEY_F5);
            }
            Item::TextSpeed => {
                self.text_speed = (self.text_speed + 1) % 3;
                self.ui.actions.push_back(UiAction::TextSpeed);
            }
            Item::Rewind => self.start_rewind(),
            Item::ShowObjects => {
                close(self);
                self.show_all_hotspots();
            }
            Item::Kids => self.open(Overlay::Kids),
            Item::Help => self.open(Overlay::Help),
            Item::FastForward => self.ui.actions.push_back(UiAction::ToggleFastForward),
            Item::Sound => self.ui.actions.push_back(UiAction::ToggleSound),
            Item::Music => self.ui.actions.push_back(UiAction::ToggleMusic),
            Item::Crt => self.ui.actions.push_back(UiAction::ToggleCrt),
            Item::PixelPerfect => self.ui.actions.push_back(UiAction::TogglePixelPerfect),
            Item::Fullscreen => self.ui.actions.push_back(UiAction::ToggleFullscreen),
            Item::Vibration => self.ui.actions.push_back(UiAction::ToggleVibration),
            Item::Export => {
                close(self);
                self.ui.actions.push_back(UiAction::ExportSaves);
            }
            Item::Import => {
                close(self);
                self.ui.actions.push_back(UiAction::ImportSaves);
            }
            Item::NewGame => {
                if self.ui.confirm_new {
                    close(self);
                    self.ui.actions.push_back(UiAction::NewGame);
                } else {
                    self.ui.confirm_new = true;
                }
            }
        }
    }

    // --- partidas con miniatura ----------------------------------------------
    // Nueve huecos: el autoguardado (hueco 0, solo para cargar) y los 1..8,
    // que son los mismos que usa el menu del juego.

    /// Recuadro, pestanas (cargar, guardar), casillas y boton Cerrar.
    fn saves_layout(&self) -> (Rect, [Rect; 2], Vec<Rect>, Rect) {
        let (w, h) = (SCREEN_W as i32, 200);
        let top = ((self.layout.height - h) / 2).max(0);
        let frame = Rect { left: 0, top, right: w, bottom: top + h };
        let tab = |i: i32| Rect { left: 4 + i * 80, top: top + 2, right: 80 + i * 80, bottom: top + 14 };
        let tabs = [tab(0), tab(1)];
        let close_btn = Rect { left: w - 76, top: top + 2, right: w - 4, bottom: top + 14 };
        let cells = (0..SAVE_CELLS as i32)
            .map(|i| {
                let (c, r) = (i % SAVE_COLS as i32, i / SAVE_COLS as i32);
                let left = 4 + c * 104;
                let top = top + 17 + r * 60;
                Rect { left, top, right: left + 104, bottom: top + 59 }
            })
            .collect();
        (frame, tabs, cells, close_btn)
    }

    fn saves_activate(&mut self, cell: usize) {
        let slot = cell;
        if self.ui.saves_save {
            if slot == 0 {
                self.toast(b"El autoguardado no se puede elegir");
                return;
            }
            self.ui.overlay = Overlay::None;
            if self.save_state(slot, false) {
                self.toast(format!("Guardada en la partida {slot}").as_bytes());
            }
        } else {
            if self.save_slots[slot].is_none() {
                return;
            }
            self.ui.overlay = Overlay::None;
            if self.load_state(slot, false) {
                self.toast(if slot == 0 { b"Autoguardado cargado".to_vec() } else { format!("Partida {slot} cargada").into_bytes() }.as_slice());
            } else {
                self.toast(b"No se pudo cargar esa partida");
            }
        }
    }

    fn draw_saves(&self, screen: &mut Surface) {
        let (frame, tabs, cells, close_btn) = self.saves_layout();
        Self::draw_frame(screen, frame);
        for (i, (r, label)) in tabs.iter().zip([&b"Cargar"[..], b"Guardar"]).enumerate() {
            let on = (i == 1) == self.ui.saves_save;
            Self::draw_frame(screen, *r);
            let x = r.left + (r.right - r.left - self.text_width(label)) / 2;
            self.text(screen, x, r.top + 2, label, if on { YELLOW } else { GREEN });
        }
        Self::draw_frame(screen, close_btn);
        let x = close_btn.left + (close_btn.right - close_btn.left - self.text_width(b"Cerrar")) / 2;
        self.text(screen, x, close_btn.top + 2, b"Cerrar", GREEN);

        for (slot, r) in cells.iter().enumerate() {
            let has = self.save_slots[slot].is_some();
            let usable = if self.ui.saves_save { slot != 0 } else { has };
            let sel = slot == self.ui.sel;
            // Marco de la casilla: amarillo la elegida.
            for x in r.left..r.right {
                for y in [r.top, r.bottom - 1] {
                    screen.put(x, y, if sel { YELLOW } else { DARK_GRAY });
                }
            }
            for y in r.top..r.bottom {
                for x in [r.left, r.right - 1] {
                    screen.put(x, y, if sel { YELLOW } else { DARK_GRAY });
                }
            }
            let (tx, ty) = (r.left + 12, r.top + 3);
            let meta = &self.slot_meta[slot];
            let thumb = crate::support::THUMB_W * crate::support::THUMB_H;
            if has && meta.len() > thumb {
                for y in 0..crate::support::THUMB_H {
                    for x in 0..crate::support::THUMB_W {
                        let c = meta[1 + y * crate::support::THUMB_W + x];
                        screen.put(tx + x as i32, ty + y as i32, if usable { c } else { DARK_GRAY.min(c) });
                    }
                }
            }
            let color = if usable { GREEN } else { DARK_GRAY };
            let name: Vec<u8> = if slot == 0 { b"Auto".to_vec() } else { format!("{slot}").into_bytes() };
            self.text(screen, r.left + 3, r.top + 3, &name[..1], YELLOW);
            if !has {
                self.text(screen, tx + 24, ty + 12, b"vacia", DARK_GRAY);
                if slot == 0 {
                    self.text(screen, r.left + 4, r.top + 38, b"Autoguardado", DARK_GRAY);
                }
                continue;
            }
            let room = meta.first().copied().unwrap_or(0) as i32;
            let mut place = (self.profile.room_name)(room).map(|n| n.to_string()).unwrap_or_else(|| format!("sala {room}"));
            if slot == 0 {
                place = format!("Auto: {place}");
            }
            let mut place = place.into_bytes();
            place.truncate(12);
            self.text(screen, r.left + 4, r.top + 38, &place, color);
            if meta.len() > 1 + thumb {
                let mut when = meta[1 + thumb..].to_vec();
                when.truncate(12);
                self.text(screen, r.left + 4, r.top + 47, &when, DARK_GRAY);
            }
        }
    }

    // --- deslizador de retroceso -------------------------------------------

    /// Abre el deslizador (o avisa si no hay adonde volver).
    fn start_rewind(&mut self) {
        if self.rewind_open() {
            self.open(Overlay::Rewind);
            self.ui.dragging = false;
        } else {
            self.ui.overlay = Overlay::None;
            self.toast(b"No hay nada a lo que volver");
        }
    }

    fn finish_rewind(&mut self, keep: bool) {
        self.ui.overlay = Overlay::None;
        self.ui.dragging = false;
        if keep {
            let secs = self.rewind_commit();
            if secs > 0 {
                self.toast(format!("Has vuelto {secs} s atras").as_bytes());
            }
        } else {
            self.rewind_cancel();
        }
    }

    /// Recuadro, pista (x0, x1, y), botones Cancelar y Volver.
    fn rewind_layout(&self) -> (Rect, (i32, i32, i32), Rect, Rect) {
        // Encima de los verbos (no hacen falta mientras se elige), para que
        // la sala se vea entera.
        let (w, h) = (SCREEN_W as i32, 56);
        let left = 0;
        let top = self.layout.height - h;
        let frame = Rect { left, top, right: left + w, bottom: top + h };
        let track = (left + 24, left + w - 24, top + 19);
        let by = top + h - 15;
        let cancel = Rect { left: left + 16, top: by, right: left + w / 2 - 8, bottom: by + 12 };
        let ok = Rect { left: left + w / 2 + 8, top: by, right: left + w - 16, bottom: by + 12 };
        (frame, track, cancel, ok)
    }

    /// Posicion del deslizador (0 = ahora) mas cercana a x.
    fn rewind_pos_at(&self, x: i32) -> usize {
        let n = self.rewind.points().len() as i32;
        let (_, (x0, x1, _), _, _) = self.rewind_layout();
        if n == 0 {
            return 0;
        }
        let step = (x1 - x0) as f32 / n as f32;
        ((x1 - x.clamp(x0, x1)) as f32 / step).round() as usize
    }

    fn rewind_step(&mut self, delta: i32) {
        let n = self.rewind.points().len() as i32;
        let cur = self.rewind.scrub_pos().unwrap_or(0) as i32;
        self.rewind_preview((cur + delta).clamp(0, n) as usize);
    }

    fn draw_rewind(&self, screen: &mut Surface) {
        let (frame, (x0, x1, ty), cancel, ok) = self.rewind_layout();
        Self::draw_frame(screen, frame);
        let points = self.rewind.points();
        let pos = self.rewind.scrub_pos().unwrap_or(0);
        let label = if pos == 0 { "ahora".to_string() } else { format!("hace {} s", points[pos - 1].1) };
        let title: &[u8] = b"Volver atras: ";
        let tw = self.text_width(title) + self.text_width(label.as_bytes());
        let tx = frame.left + (frame.right - frame.left - tw) / 2;
        self.text(screen, tx, frame.top + 3, title, LIGHT_MAGENTA);
        self.text(screen, tx + self.text_width(title), frame.top + 3, label.as_bytes(), YELLOW);
        // Pista: a la izquierda lo mas antiguo, a la derecha ahora.
        for x in x0..=x1 {
            screen.put(x, ty, GRAY);
        }
        let n = points.len().max(1) as i32;
        let at = |k: i32| x1 - (k * (x1 - x0)) / n;
        for k in 0..=points.len() as i32 {
            screen.put(at(k), ty - 1, GRAY);
            screen.put(at(k), ty + 1, GRAY);
        }
        let kx = at(pos as i32);
        for y in ty - 4..=ty + 4 {
            for x in kx - 2..=kx + 2 {
                screen.put(x, y, YELLOW);
            }
        }
        let oldest = points.last().map_or(0, |p| p.1);
        self.text(screen, x0 - 8, ty + 6, format!("-{oldest} s").as_bytes(), DARK_GRAY);
        let now: &[u8] = b"ahora";
        self.text(screen, x1 + 8 - self.text_width(now), ty + 6, now, DARK_GRAY);
        for (r, t, c) in [(cancel, &b"Cancelar"[..], GREEN), (ok, &b"Volver aqui"[..], if pos > 0 { YELLOW } else { DARK_GRAY })] {
            Self::draw_frame(screen, r);
            let x = r.left + (r.right - r.left - self.text_width(t)) / 2;
            self.text(screen, x, r.top + 2, t, c);
        }
    }

    // --- entrada ------------------------------------------------------------

    /// Movimiento del raton con la interfaz abierta.
    pub fn ui_mouse_move(&mut self, x: i32, y: i32) {
        if self.ui.overlay == Overlay::Rewind && self.ui.dragging {
            let pos = self.rewind_pos_at(x);
            self.rewind_preview(pos);
        }
        if self.ui.overlay == Overlay::Menu {
            let items = self.menu_items();
            let (_, rows) = self.menu_layout(&items);
            if let Some(i) = rows.iter().position(|r| r.contains(x, y)) {
                if i != self.ui.sel {
                    self.ui.confirm_new = false;
                }
                self.ui.sel = i;
            }
        }
    }

    /// Boton soltado con la interfaz abierta.
    pub fn ui_mouse_up(&mut self) {
        self.ui.dragging = false;
    }

    /// Clic. Devuelve true si lo ha consumido la interfaz.
    pub fn ui_mouse_down(&mut self, x: i32, y: i32) -> bool {
        match self.ui.overlay {
            Overlay::None => {
                if let Some(i) = self.quick_buttons().iter().position(|(r, _, _)| r.contains(x, y)) {
                    self.quick_press(i);
                    return true;
                }
                if MENU_ICON.contains(x, y) {
                    self.open(Overlay::Menu);
                    return true;
                }
                if self.ui.opt(UiOption::Keyboard) && HELP_ICON.contains(x, y) {
                    self.open(Overlay::Help);
                    return true;
                }
                false
            }
            Overlay::Menu => {
                let items = self.menu_items();
                let (frame, rows) = self.menu_layout(&items);
                if let Some(i) = rows.iter().position(|r| r.contains(x, y)) {
                    self.ui.sel = i;
                    if items[i].2 {
                        self.activate(items[i].0);
                    }
                } else if !frame.contains(x, y) {
                    self.ui.overlay = Overlay::None;
                }
                true
            }
            Overlay::Help | Overlay::Kids => {
                self.ui.overlay = Overlay::None;
                true
            }
            Overlay::Saves => {
                let (frame, tabs, cells, close_btn) = self.saves_layout();
                if let Some(i) = cells.iter().position(|r| r.contains(x, y)) {
                    self.ui.sel = i;
                    self.saves_activate(i);
                } else if let Some(t) = tabs.iter().position(|r| r.contains(x, y)) {
                    self.ui.saves_save = t == 1;
                } else if close_btn.contains(x, y) || !frame.contains(x, y) {
                    self.ui.overlay = Overlay::None;
                }
                true
            }
            Overlay::Rewind => {
                let (frame, (x0, x1, ty), cancel, ok) = self.rewind_layout();
                if cancel.contains(x, y) {
                    self.finish_rewind(false);
                } else if ok.contains(x, y) {
                    self.finish_rewind(true);
                } else if x >= x0 - 12 && x <= x1 + 12 && (y - ty).abs() <= 12 {
                    self.ui.dragging = true;
                    let pos = self.rewind_pos_at(x);
                    self.rewind_preview(pos);
                } else if !frame.contains(x, y) {
                    self.finish_rewind(false);
                }
                true
            }
        }
    }

    /// Tecla. Devuelve true si la ha consumido la interfaz.
    pub fn ui_key(&mut self, code: u16) -> bool {
        match self.ui.overlay {
            Overlay::None => {
                if code == KEY_F1 {
                    self.open(Overlay::Help);
                    return true;
                }
                if code == KEY_BACKSPACE {
                    self.start_rewind();
                    return true;
                }
                // ESC salta la escena si se puede; si no, abre el menu.
                if code == KEY_ESC && !self.cutscene_skippable() && !self.paused {
                    self.open(Overlay::Menu);
                    return true;
                }
                false
            }
            Overlay::Menu => {
                let items = self.menu_items();
                let n = items.len();
                match code {
                    UI_KEY_UP => {
                        self.ui.sel = (self.ui.sel + n - 1) % n;
                        self.ui.confirm_new = false;
                    }
                    UI_KEY_DOWN => {
                        self.ui.sel = (self.ui.sel + 1) % n;
                        self.ui.confirm_new = false;
                    }
                    KEY_ENTER | 32 => {
                        let i = self.ui.sel.min(n - 1);
                        if items[i].2 {
                            self.activate(items[i].0);
                        }
                    }
                    KEY_ESC => self.ui.overlay = Overlay::None,
                    KEY_F1 => self.open(Overlay::Help),
                    _ => {}
                }
                true
            }
            Overlay::Saves => {
                let n = SAVE_CELLS;
                match code {
                    UI_KEY_LEFT => self.ui.sel = (self.ui.sel + n - 1) % n,
                    UI_KEY_RIGHT => self.ui.sel = (self.ui.sel + 1) % n,
                    UI_KEY_UP => self.ui.sel = (self.ui.sel + n - SAVE_COLS) % n,
                    UI_KEY_DOWN => self.ui.sel = (self.ui.sel + SAVE_COLS) % n,
                    // Tab o G/C: cambiar entre guardar y cargar.
                    9 => self.ui.saves_save = !self.ui.saves_save,
                    0x67 => self.ui.saves_save = true,
                    0x63 => self.ui.saves_save = false,
                    KEY_ENTER | 32 => {
                        let i = self.ui.sel.min(n - 1);
                        self.saves_activate(i);
                    }
                    KEY_ESC => self.ui.overlay = Overlay::None,
                    _ => {}
                }
                true
            }
            Overlay::Rewind => {
                match code {
                    UI_KEY_LEFT | KEY_BACKSPACE => self.rewind_step(1),
                    UI_KEY_RIGHT => self.rewind_step(-1),
                    KEY_ENTER | 32 => self.finish_rewind(true),
                    KEY_ESC => self.finish_rewind(false),
                    _ => {}
                }
                true
            }
            Overlay::Help | Overlay::Kids => {
                // ESC o F1 vuelven al juego; el resto tambien, salvo
                // flechas (por si se esta leyendo).
                if code != UI_KEY_UP && code != UI_KEY_DOWN {
                    self.ui.overlay = Overlay::None;
                }
                true
            }
        }
    }

    // --- dibujo -------------------------------------------------------------

    /// Iconos de la linea de dialogo (debajo del texto del juego).
    pub fn draw_ui_icons(&self, screen: &mut Surface) {
        // Si el texto del juego llega a la esquina, se quitan para no
        // taparlo (siguen respondiendo al toque).
        let busy = (0..10).any(|y| {
            (HELP_ICON.left..SCREEN_W as i32).any(|x| self.text.surf.get(x, y) != scumm_charset::TRANSPARENT)
        });
        if busy {
            return;
        }
        // Menu: tres rayas.
        for row in [2, 5, 8] {
            for x in 306..314 {
                screen.put(x, row, GRAY);
            }
        }
        if self.ui.opt(UiOption::Keyboard) {
            let font = self.font();
            font.draw_char(screen, 284, 1, b'?', GRAY);
        }
    }

    // --- barra rapida (pantalla alta) ---------------------------------------

    /// Botones de la barra rapida: recuadro, texto y si esta activo.
    fn quick_buttons(&self) -> Vec<(Rect, Vec<u8>, bool)> {
        let Some((top, bottom)) = self.layout.quickbar() else { return Vec::new() };
        let ff = self.ui.opt(UiOption::FastForward);
        let labels = [
            ("Menu".to_string(), false),
            ("Atras".to_string(), false),
            ("Objetos".to_string(), self.show_hotspots > 0),
            ("Rapido".to_string(), ff),
        ];
        let w = SCREEN_W as i32 / labels.len() as i32;
        labels
            .into_iter()
            .enumerate()
            .map(|(i, (l, on))| {
                let left = i as i32 * w;
                (Rect { left, top, right: left + w, bottom }, l.into_bytes(), on)
            })
            .collect()
    }

    fn quick_press(&mut self, i: usize) {
        match i {
            0 => self.open(Overlay::Menu),
            1 => self.start_rewind(),
            2 => self.show_all_hotspots(),
            _ => self.ui.actions.push_back(UiAction::ToggleFastForward),
        }
    }

    fn draw_quickbar(&self, screen: &mut Surface) {
        for (r, label, on) in self.quick_buttons() {
            let inner = Rect { left: r.left + 2, top: r.top + 1, right: r.right - 2, bottom: r.bottom - 1 };
            Self::draw_frame(screen, inner);
            let x = r.left + (r.right - r.left - self.text_width(&label)) / 2;
            self.text(screen, x, r.top + 4, &label, if on { YELLOW } else { GREEN });
        }
    }

    /// Interfaz abierta y aviso breve, encima de todo.
    pub fn draw_ui(&mut self, screen: &mut Surface) {
        self.draw_quickbar(screen);
        match self.ui.overlay {
            Overlay::None => {}
            Overlay::Menu => self.draw_menu(screen),
            Overlay::Help => self.draw_text_panel(screen, b"AYUDA DE TECLADO", &help_lines()),
            Overlay::Kids => {
                let lines = self.kids_lines();
                let title = self.profile.party_label.to_ascii_uppercase();
                self.draw_text_panel(screen, title.as_bytes(), &lines);
            }
            Overlay::Rewind => self.draw_rewind(screen),
            Overlay::Saves => self.draw_saves(screen),
        }
        if let Some((text, left)) = self.ui.toast.take() {
            if self.ui.overlay == Overlay::None {
                self.draw_toast(screen, &text);
            }
            if left > 1 {
                self.ui.toast = Some((text, left - 1));
            }
        }
    }

    fn draw_frame(screen: &mut Surface, r: Rect) {
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                let edge = y == r.top || y == r.bottom - 1 || x == r.left || x == r.right - 1;
                screen.put(x, y, if edge { MAGENTA } else { BLACK });
            }
        }
    }

    fn text(&self, screen: &mut Surface, mut x: i32, y: i32, text: &[u8], color: u8) {
        let font = self.font();
        for &c in text {
            font.draw_char(screen, x, y, c, color);
            x += font.char_width(c);
        }
    }

    fn text_width(&self, text: &[u8]) -> i32 {
        let font = self.font();
        text.iter().map(|&c| font.char_width(c)).sum()
    }

    fn draw_menu(&self, screen: &mut Surface) {
        let items = self.menu_items();
        let (frame, rows) = self.menu_layout(&items);
        Self::draw_frame(screen, frame);
        let title = self.profile.title.as_bytes();
        let tx = frame.left + (frame.right - frame.left - self.text_width(title)) / 2;
        self.text(screen, tx, frame.top + 4, title, LIGHT_MAGENTA);
        for (i, ((_, label, enabled), r)) in items.iter().zip(&rows).enumerate() {
            let color = if !enabled {
                DARK_GRAY
            } else if i == self.ui.sel {
                YELLOW
            } else {
                GREEN
            };
            let ty = r.top + (r.bottom - r.top - LINE_H) / 2;
            if i == self.ui.sel && *enabled {
                self.text(screen, r.left + 4, ty, b">", YELLOW);
            }
            self.text(screen, r.left + 14, ty, label, color);
        }
    }

    fn draw_text_panel(&self, screen: &mut Surface, title: &[u8], lines: &[(Vec<u8>, u8)]) {
        let w = lines
            .iter()
            .map(|(l, _)| self.text_width(l))
            .chain([self.text_width(title)])
            .max()
            .unwrap_or(0)
            + 16;
        let w = w.min(SCREEN_W as i32);
        let h = (lines.len() as i32 + 2) * LINE_H + 10;
        let top = ((self.layout.height - h) / 2).max(0);
        let r = Rect { left: (SCREEN_W as i32 - w) / 2, top, right: (SCREEN_W as i32 - w) / 2 + w, bottom: top + h };
        Self::draw_frame(screen, r);
        let tx = r.left + (w - self.text_width(title)) / 2;
        self.text(screen, tx, r.top + 4, title, LIGHT_MAGENTA);
        for (i, (line, color)) in lines.iter().enumerate() {
            self.text(screen, r.left + 8, r.top + 4 + (i as i32 + 1) * LINE_H, line, *color);
        }
        let foot: &[u8] = b"Pulsa para volver";
        let fx = r.left + (w - self.text_width(foot)) / 2;
        self.text(screen, fx, r.bottom - LINE_H - 2, foot, DARK_GRAY);
    }

    fn draw_toast(&self, screen: &mut Surface, text: &[u8]) {
        let w = self.text_width(text).min(SCREEN_W as i32 - 8) + 12;
        let left = (SCREEN_W as i32 - w) / 2;
        let top = VERB_TOP - LINE_H - 10;
        Self::draw_frame(screen, Rect { left, top, right: left + w, bottom: top + LINE_H + 5 });
        self.text(screen, left + 6, top + 3, text, WHITE);
    }

    /// Lineas del panel de personajes (kids.rs), partidas a lo ancho.
    fn kids_lines(&self) -> Vec<(Vec<u8>, u8)> {
        let report = self.kids_report();
        let mut out = Vec::new();
        let max_w = SCREEN_W as i32 - 32;
        for line in report.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
            let f: Vec<&[u8]> = line.split(|&c| c == b'\t').collect();
            let (name, room, cur, items) = (f[1], f[2], f[3] == b"1", f.get(4).copied().unwrap_or(b""));
            let mut head = name.to_vec();
            head.extend_from_slice(b" - ");
            head.extend_from_slice(room);
            if cur {
                head.extend_from_slice(b" (ahora)");
            }
            out.push((head, if cur { YELLOW } else { WHITE }));
            let names: Vec<&[u8]> = items.split(|&c| c == b'|').filter(|s| !s.is_empty()).collect();
            if names.is_empty() {
                out.push((b"  no lleva nada".to_vec(), GREEN));
                continue;
            }
            let mut cur_line = b"  ".to_vec();
            for (i, n) in names.iter().enumerate() {
                let mut piece = n.to_vec();
                if i + 1 < names.len() {
                    piece.push(b',');
                }
                if cur_line.len() > 2 && self.text_width(&cur_line) + self.text_width(&piece) + 8 > max_w {
                    out.push((std::mem::replace(&mut cur_line, b"  ".to_vec()), GREEN));
                }
                if cur_line.len() > 2 {
                    cur_line.push(b' ');
                }
                cur_line.extend_from_slice(&piece);
            }
            out.push((cur_line, GREEN));
        }
        if out.is_empty() {
            out.push((b"Aun no hay nadie en juego.".to_vec(), WHITE));
        }
        out
    }
}

fn help_lines() -> Vec<(Vec<u8>, u8)> {
    let rows: &[(&str, u8)] = &[
        ("Verbos: Q W E R T / A S D F G", WHITE),
        ("        Z X C V B", WHITE),
        ("Inventario: I O K L, flechas U J", WHITE),
        ("Rueda del raton: pasar inventario", WHITE),
        ("Mayus: ver letras y objetos", GREEN),
        ("Tab: elegir objeto  Enter: usarlo", GREEN),
        ("Retroceso: volver atras", WHITE),
        ("Ctrl (mantener): avance rapido", WHITE),
        ("Espacio: pausa", WHITE),
        ("Esc: saltar escena o abrir menu", GREEN),
        ("F5: menu del juego  F1: ayuda", GREEN),
        ("F6: guardado rapido  F9: cargarlo", GREEN),
    ];
    rows.iter().map(|(s, c)| (s.as_bytes().to_vec(), *c)).collect()
}
