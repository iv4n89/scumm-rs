//! Ayudas de teclado que no estan en el original.
//!
//! * `Tab` / `Mayus+Tab` recorren los objetos y personajes con los que se
//!   puede interactuar en la parte visible de la sala; el elegido se marca
//!   con un recuadro y su nombre, y el raton virtual se pone encima, asi que
//!   el guion de entrada (por ejemplo "Que es") reacciona como si se hubiera
//!   movido el raton. `Enter` hace clic ahi.
//! * Mientras se mantiene `Mayus`, cada verbo y cada hueco del inventario
//!   muestra la tecla que lo elige (las del original: q w e r t / a s d f g /
//!   z x c v b para los verbos, i o k l para el inventario, u j para sus
//!   flechas).

use scumm_charset::Surface;

use crate::engine::Engine;
use crate::gfx::SCREEN_W;
use crate::input::{MAIN_TOP, VERB_TOP};
use crate::support::USERSTATE_IFACE_INVENTORY;
use crate::vars;

/// Color del recuadro, el nombre y las letras de ayuda (amarillo).
const ASSIST_COLOR: u8 = 14;
/// Teclas del inventario: huecos 0..3 y flechas arriba/abajo.
const INVENTORY_KEYS: [u8; 4] = *b"iokl";
/// Altura que se le supone a un personaje por encima de los pies.
const ACTOR_HEIGHT: i32 = 48;
/// Duracion de "Ver objetos" (3 s).
const SHOW_HOTSPOTS_TICKS: u32 = 180;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Object(i32),
    Actor(usize),
}

/// Un objetivo en pantalla: recuadro y punto donde hacer clic, en
/// coordenadas de pantalla (320x200).
#[derive(Clone, Copy, Debug)]
pub struct Hotspot {
    pub target: Target,
    /// Numero de objeto o de actor, para el nombre.
    pub id: i32,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub x: i32,
    pub y: i32,
}

impl Engine {
    /// Objetos y personajes visibles con los que se puede interactuar,
    /// ordenados de izquierda a derecha.
    pub fn hotspots(&self) -> Vec<Hotspot> {
        let mut out = Vec::new();
        if self.room == 0 || !self.user_put {
            return out;
        }
        let camx = self.camera_x as i32;
        let main_h = (self.room_h as i32).min(VERB_TOP - MAIN_TOP);

        for od in self.objs.local.iter().skip(1) {
            let obj = od.obj_nr as i32;
            if obj < 1 || self.get_obj_or_actor_name(obj).is_empty() {
                continue;
            }
            let left = (od.x_pos - camx).max(0);
            let right = (od.x_pos + od.width - camx).min(SCREEN_W as i32);
            let top = od.y_pos.max(0);
            let bottom = (od.y_pos + od.height).min(main_h);
            if left >= right || top >= bottom {
                continue;
            }
            // Un punto donde findObject devuelva este objeto (otro puede
            // taparlo), con el mismo redondeo que el raton virtual.
            let Some((x, y)) = grid_points(left, top, right, bottom).find(|&(x, y)| {
                self.objs.find_object(((x + camx) >> 3) << 3, (y >> 1) << 1) == obj
            }) else {
                continue;
            };
            out.push(Hotspot {
                target: Target::Object(obj),
                id: obj,
                left,
                top: top + MAIN_TOP,
                right,
                bottom: bottom + MAIN_TOP,
                x,
                y: y + MAIN_TOP,
            });
        }

        let ego = self.vars.read(vars::VAR_EGO);
        for (i, a) in self.actors.iter().enumerate().skip(1) {
            let id = i as i32;
            if id == ego || !a.visible || a.room != self.room as i32 {
                continue;
            }
            if self.get_obj_or_actor_name(id).is_empty() {
                continue;
            }
            let Some((first, last)) = self.actor_strips(i) else { continue };
            let left = (first * 8 - camx).max(0);
            let right = ((last + 1) * 8 - camx).min(SCREEN_W as i32);
            let feet = ((a.y - a.elevation) * 2).min(main_h);
            let top = (feet - ACTOR_HEIGHT).max(0);
            if left >= right || top >= feet {
                continue;
            }
            out.push(Hotspot {
                target: Target::Actor(i),
                id,
                left,
                top: top + MAIN_TOP,
                right,
                bottom: feet + MAIN_TOP,
                x: (left + right) / 2,
                y: (feet - ACTOR_HEIGHT / 2).max(0) + MAIN_TOP,
            });
        }

        out.sort_by_key(|h| (h.left, h.top));
        out
    }

    /// El objetivo elegido con Tab, si sigue en pantalla.
    pub fn current_hotspot(&self) -> Option<Hotspot> {
        let t = self.hotspot?;
        self.hotspots().into_iter().find(|h| h.target == t)
    }

    /// Tab (dir = 1) o Mayus+Tab (dir = -1). Devuelve false si no hay
    /// ningun objetivo.
    pub fn hotspot_step(&mut self, dir: i32) -> bool {
        let list = self.hotspots();
        if list.is_empty() {
            self.hotspot = None;
            return false;
        }
        let n = list.len() as i32;
        let cur = self.hotspot.and_then(|t| list.iter().position(|h| h.target == t));
        let next = match cur {
            Some(i) => (i as i32 + dir).rem_euclid(n),
            None if dir < 0 => n - 1,
            None => 0,
        } as usize;
        let h = list[next];
        self.hotspot = Some(h.target);
        self.mouse_move(h.x, h.y);
        true
    }

    /// Enter: clic en el objetivo elegido. Devuelve false si no hay.
    pub fn hotspot_click(&mut self) -> bool {
        let Some(h) = self.current_hotspot() else {
            self.hotspot = None;
            return false;
        };
        self.mouse_down(h.x, h.y, 1);
        true
    }

    /// Recuadro del objetivo elegido y letras de ayuda.
    /// "Ver objetos": marca un rato todo lo que se puede tocar.
    pub fn show_all_hotspots(&mut self) {
        self.show_hotspots = SHOW_HOTSPOTS_TICKS;
    }

    pub fn draw_assist(&self, screen: &mut Surface) {
        if self.show_hotspots > 0 || self.key_hints {
            self.draw_all_hotspots(screen);
        } else if let Some(h) = self.current_hotspot() {
            self.draw_hotspot(screen, &h);
        }
        if self.key_hints {
            self.draw_key_hints(screen);
        }
    }

    /// Todos los objetivos a la vez: recuadro y nombre, sin que los nombres
    /// se pisen (el que no cabe baja una linea).
    fn draw_all_hotspots(&self, screen: &mut Surface) {
        let mut taken: Vec<(i32, i32, i32, i32)> = Vec::new();
        for h in self.hotspots() {
            self.draw_box(screen, &h);
            let (text, width) = self.hotspot_label(&h);
            let x = ((h.left + h.right) / 2 - width / 2).clamp(0, (SCREEN_W as i32 - width).max(0));
            let mut y = ((h.top + h.bottom) / 2 - 4).clamp(MAIN_TOP, VERB_TOP - 8);
            while taken.iter().any(|&(l, t, r, b)| x < r && x + width > l && y < b && y + 9 > t) {
                y += 9;
            }
            if y > VERB_TOP - 8 {
                continue;
            }
            taken.push((x - 1, y - 1, x + width + 1, y + 8));
            self.draw_label(screen, x, y, &text, width);
        }
    }

    fn hotspot_label(&self, h: &Hotspot) -> (Vec<u8>, i32) {
        let font = self.font();
        let text = self.convert_message_to_string(&self.get_obj_or_actor_name(h.id));
        let width: i32 = text.iter().map(|&c| font.char_width(c)).sum();
        (text, width)
    }

    fn draw_label(&self, screen: &mut Surface, x: i32, y: i32, text: &[u8], width: i32) {
        let font = self.font();
        for yy in y - 1..y + 8 {
            for xx in x - 1..x + width + 1 {
                screen.put(xx, yy, 0);
            }
        }
        let mut left = x;
        for &c in text {
            font.draw_char(screen, left, y, c, ASSIST_COLOR);
            left += font.char_width(c);
        }
    }

    fn draw_box(&self, screen: &mut Surface, h: &Hotspot) {
        let (r, b) = (h.right - 1, h.bottom - 1);
        for x in h.left..=r {
            screen.put(x, h.top, ASSIST_COLOR);
            screen.put(x, b, ASSIST_COLOR);
        }
        for y in h.top..=b {
            screen.put(h.left, y, ASSIST_COLOR);
            screen.put(r, y, ASSIST_COLOR);
        }
    }

    fn draw_hotspot(&self, screen: &mut Surface, h: &Hotspot) {
        let (r, b) = (h.right - 1, h.bottom - 1);
        for x in h.left..=r {
            screen.put(x, h.top, ASSIST_COLOR);
            screen.put(x, b, ASSIST_COLOR);
        }
        for y in h.top..=b {
            screen.put(h.left, y, ASSIST_COLOR);
            screen.put(r, y, ASSIST_COLOR);
        }
        // Nombre encima del recuadro (debajo si no cabe), sobre fondo negro.
        let font = self.font();
        let text = self.convert_message_to_string(&self.get_obj_or_actor_name(h.id));
        let width: i32 = text.iter().map(|&c| font.char_width(c)).sum();
        let x = ((h.left + h.right) / 2 - width / 2).clamp(0, (SCREEN_W as i32 - width).max(0));
        let y = if h.top - 9 >= MAIN_TOP { h.top - 9 } else { (h.bottom + 1).min(VERB_TOP - 8) };
        for yy in y - 1..y + 8 {
            for xx in x - 1..x + width + 1 {
                screen.put(xx, yy, 0);
            }
        }
        let mut left = x;
        for &c in &text {
            font.draw_char(screen, left, y, c, ASSIST_COLOR);
            left += font.char_width(c);
        }
    }

    fn draw_key_hints(&self, screen: &mut Surface) {
        for v in self.verbs.iter().skip(1) {
            if v.saveid == 0 && v.curmode != 0 && v.verbid != 0 && v.key != 0 {
                tiny_key(screen, v.left, v.top, v.key);
            }
        }
        if self.user_state & USERSTATE_IFACE_INVENTORY != 0 {
            let boxes = self.mouse_boxes();
            for (i, &k) in INVENTORY_KEYS.iter().enumerate() {
                let b = boxes[i];
                tiny_key(screen, b.left, b.top + VERB_TOP, k);
            }
            for (b, k) in [(self.inv_up(), b'u'), (self.inv_down(), b'j')] {
                let b = boxes[b];
                tiny_key(screen, b.left, b.top + VERB_TOP, k);
            }
        }
    }
}

/// Puntos de una rejilla de 4 px dentro del recuadro, del centro hacia
/// fuera.
fn grid_points(left: i32, top: i32, right: i32, bottom: i32) -> impl Iterator<Item = (i32, i32)> {
    let (cx, cy) = ((left + right) / 2, (top + bottom) / 2);
    let mut pts: Vec<(i32, i32)> = (top..bottom)
        .step_by(2)
        .flat_map(|y| (left..right).step_by(4).map(move |x| (x, y)))
        .collect();
    pts.sort_by_key(|&(x, y)| (x - cx).abs() + (y - cy).abs());
    pts.into_iter()
}

/// Letra de 3x5 en mayuscula sobre un cuadro negro de 5x7.
fn tiny_key(screen: &mut Surface, x: i32, y: i32, key: u8) {
    let Some(rows) = tiny_glyph(key) else { return };
    for yy in 0..7 {
        for xx in 0..5 {
            screen.put(x + xx, y + yy, 0);
        }
    }
    for (r, bits) in rows.iter().enumerate() {
        for c in 0..3 {
            if bits & (4 >> c) != 0 {
                screen.put(x + 1 + c, y + 1 + r as i32, ASSIST_COLOR);
            }
        }
    }
}

/// Fuente minima de 3x5 (cada fila: 3 bits, el mas alto a la izquierda).
fn tiny_glyph(key: u8) -> Option<[u8; 5]> {
    const FONT: [[u8; 5]; 26] = [
        [0b010, 0b101, 0b111, 0b101, 0b101], // A
        [0b110, 0b101, 0b110, 0b101, 0b110], // B
        [0b011, 0b100, 0b100, 0b100, 0b011], // C
        [0b110, 0b101, 0b101, 0b101, 0b110], // D
        [0b111, 0b100, 0b110, 0b100, 0b111], // E
        [0b111, 0b100, 0b110, 0b100, 0b100], // F
        [0b011, 0b100, 0b101, 0b101, 0b011], // G
        [0b101, 0b101, 0b111, 0b101, 0b101], // H
        [0b111, 0b010, 0b010, 0b010, 0b111], // I
        [0b001, 0b001, 0b001, 0b101, 0b010], // J
        [0b101, 0b101, 0b110, 0b101, 0b101], // K
        [0b100, 0b100, 0b100, 0b100, 0b111], // L
        [0b101, 0b111, 0b111, 0b101, 0b101], // M
        [0b110, 0b101, 0b101, 0b101, 0b101], // N
        [0b010, 0b101, 0b101, 0b101, 0b010], // O
        [0b110, 0b101, 0b110, 0b100, 0b100], // P
        [0b010, 0b101, 0b101, 0b110, 0b011], // Q
        [0b110, 0b101, 0b110, 0b101, 0b101], // R
        [0b011, 0b100, 0b010, 0b001, 0b110], // S
        [0b111, 0b010, 0b010, 0b010, 0b010], // T
        [0b101, 0b101, 0b101, 0b101, 0b111], // U
        [0b101, 0b101, 0b101, 0b101, 0b010], // V
        [0b101, 0b101, 0b111, 0b111, 0b101], // W
        [0b101, 0b101, 0b010, 0b101, 0b101], // X
        [0b101, 0b101, 0b010, 0b010, 0b010], // Y
        [0b111, 0b001, 0b010, 0b100, 0b111], // Z
    ];
    let c = key.to_ascii_lowercase();
    c.is_ascii_lowercase().then(|| FONT[(c - b'a') as usize])
}
