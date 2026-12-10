//! Composicion del frame completo de MM V2: pantalla de texto (y 0..16),
//! sala (16..144) y pantalla de verbos (144..200).
//!
//! ScummVM pinta por zonas sucias; aqui se recompone todo en cada frame a
//! partir del estado, con el mismo resultado visual. Referencias: gfx.cpp
//! (drawStripToScreen, isLightOn), verbs.cpp (drawVerb, redrawVerbs,
//! redrawV2Inventory, checkV2MouseOver) y script_v2.cpp (drawSentence).

use scumm_charset::{Font, Surface, TRANSPARENT};

use crate::engine::{
    Engine, NUM_VERBS, USERSTATE_IFACE_INVENTORY, USERSTATE_IFACE_SENTENCE, USERSTATE_IFACE_VERBS,
};
use crate::gfx::SCREEN_W;
use crate::object::K_OBJECT_STATE_INTRINSIC;
use crate::input::{MAIN_TOP, VERB_TOP};
use crate::vars;

/// LIGHTMODE_room_lights_on.
const LIGHTMODE_ROOM_LIGHTS_ON: i32 = 1 << 1;
/// LIGHTMODE_flashlight_on.
const LIGHTMODE_FLASHLIGHT_ON: i32 = 1 << 2;
/// LIGHTMODE_actor_use_colors.
const LIGHTMODE_ACTOR_USE_COLORS: i32 = 1 << 3;

/// Esquinas redondeadas de la linterna en v2 (gfx.cpp, v2FwdCurveData y
/// v2BkwdCurveData): una mascara de nibbles a media resolucion.
const V2_FWD_CURVE: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0F, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x0F, 0xFF, 0xFF,
    0x00, 0xFF, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];
const V2_BKWD_CURVE: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00,
    0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
];
/// Color de la linea de frase (_string[2].color en PC).
const SENTENCE_COLOR: u8 = 13;
/// Caracteres visibles por objeto del inventario.
const INV_MAX_CHARS: usize = 18;
/// Mensaje de pausa (gsPause de ScummVM, en espanol).
const PAUSE_MSG: &[u8] = b"Pausa. Pulsa ESPACIO para seguir.";

impl Engine {
    /// Dibuja el frame completo en `self.fb` (320x200 RGBA).
    pub fn render_full(&mut self) {
        let mut screen = Surface::new(SCREEN_W as i32, self.layout.virtual_height());
        screen.data.fill(0);
        self.draw_room(&mut screen);
        // Ultima vista de juego, para las miniaturas de las partidas.
        if self.user_put && self.user_state & USERSTATE_IFACE_VERBS != 0 && !self.ui_open() && self.room != 0 {
            let (a, b) = (MAIN_TOP as usize * SCREEN_W, (MAIN_TOP as usize + crate::support::VIEW_H) * SCREEN_W);
            self.last_view.clear();
            self.last_view.extend_from_slice(&screen.data[a..b]);
            self.last_view_room = self.room as u8;
        }
        self.draw_verb_screen(&mut screen);
        self.draw_assist(&mut screen);
        self.draw_ui_icons(&mut screen);
        // Texto de dialogo por encima de todo.
        for (dst, &src) in screen.data.iter_mut().zip(self.text.surf.data.iter()) {
            if src != TRANSPARENT {
                *dst = src;
            }
        }
        self.draw_dead_end(&mut screen);
        if self.paused {
            // Mensaje de pausa en la linea de texto, como printMessageAndPause.
            let font = self.font();
            for p in screen.data[..SCREEN_W * 8].iter_mut() {
                *p = 0;
            }
            let msg = PAUSE_MSG;
            let w: i32 = msg.iter().map(|&c| font.char_width(c)).sum();
            let x = ((SCREEN_W as i32 - w) / 2).max(0);
            self.draw_ui_string(&font, &mut screen, x, 0, msg, 14);
        }
        // Pantalla final (layout.rs): la interfaz propia se dibuja ya encima.
        let mut out = Surface::new(SCREEN_W as i32, self.layout.height);
        out.data.fill(0);
        let blocks = self.panel_blocks();
        self.layout.compose(&screen, &mut out, &blocks);
        self.draw_ui(&mut out);
        self.fb.resize(out.h as usize);
        for y in 0..out.h as usize {
            for x in 0..SCREEN_W {
                let c = out.data[y * SCREEN_W + x];
                self.fb.put(x, y, c);
            }
        }
    }

    fn is_light_on(&self) -> bool {
        self.vars.read(vars::VAR_CURRENT_LIGHTS) & LIGHTMODE_ROOM_LIGHTS_ON != 0
    }

    /// Fondo de la sala con la camara aplicada (objetos y actores: pendiente).
    fn draw_room(&self, screen: &mut Surface) {
        if self.room == 0 || self.room_h == 0 {
            return;
        }
        let h = self.room_h.min((VERB_TOP - MAIN_TOP) as usize);
        for y in 0..h {
            for x in 0..SCREEN_W {
                let sx = x + self.camera_x;
                if sx >= self.room_w {
                    continue;
                }
                let c = self.background[sx * self.room_h + y];
                let c = self.room_palette[(c & 0x0F) as usize];
                screen.put(x as i32, MAIN_TOP + y as i32, c);
            }
        }
        // Mascara zplane visible (fila a fila, 320 x h), como el buffer de
        // getMaskBuffer: la de la sala y encima la de cada objeto dibujado.
        let mut zmask = vec![false; SCREEN_W * h];
        if let Some(img) = &self.room_mask {
            for y in 0..h {
                for x in 0..SCREEN_W {
                    zmask[y * SCREEN_W + x] = img.mask_at((x + self.camera_x) as i32, y as i32);
                }
            }
        }
        self.draw_room_objects(screen, &mut zmask);
        if !self.is_light_on() {
            self.draw_darkness(screen, h);
        }
        self.draw_actors(screen, h as i32, &zmask);
    }

    /// Sala a oscuras: todo negro salvo la linterna, si esta encendida
    /// (ScummEngine_v5::drawFlashlight; en MM sigue al raton). El fondo y los
    /// objetos ya estan dibujados: solo se tapa lo que queda fuera.
    fn draw_darkness(&self, screen: &mut Surface, h: usize) {
        let lights = self.vars.read(vars::VAR_CURRENT_LIGHTS);
        let (xs, ys) = (self.flashlight.0 as usize, self.flashlight.1 as usize);
        let mut lit = vec![false; SCREEN_W * h];
        if lights & LIGHTMODE_FLASHLIGHT_ON != 0 && xs > 0 && ys > 0 {
            let (w, fh) = ((xs * 8).min(SCREEN_W), (ys * 8).min(h));
            let mx = (self.mouse_x.clamp(0, SCREEN_W as i32 - 1) as usize) & !7;
            let my = ((self.mouse_y - MAIN_TOP).max(0) as usize) & !1;
            let fx = mx.saturating_sub(w / 2).min(SCREEN_W - w);
            let fy = my.saturating_sub(fh / 2).min(h - fh);
            for y in 0..fh {
                for x in 0..w {
                    lit[(fy + y) * SCREEN_W + fx + x] = true;
                }
            }
            // Esquinas: 8 filas arriba y abajo, 8 columnas a cada lado.
            if w >= 16 && fh >= 16 {
                let mut off = |x: usize, y: usize| lit[(fy + y) * SCREEN_W + fx + x] = false;
                for i in 0..8 {
                    let (top, bottom) = (i, fh - 1 - i);
                    for jj in 0..4 {
                        let fwd = V2_FWD_CURVE[i * 4 + jj];
                        let bk = V2_BKWD_CURVE[i * 4 + jj];
                        let j = jj * 2;
                        for row in [top, bottom] {
                            if fwd & 0xF0 == 0 { off(j, row); }
                            if fwd & 0x0F == 0 { off(j + 1, row); }
                            if bk & 0x0F == 0 { off(w - 8 + j, row); }
                            if bk & 0xF0 == 0 { off(w - 8 + j + 1, row); }
                        }
                    }
                }
            }
        }
        for y in 0..h {
            for x in 0..SCREEN_W {
                if !lit[y * SCREEN_W + x] {
                    screen.put(x as i32, MAIN_TOP + y as i32, 0);
                }
            }
        }
    }

    /// processActors + drawActorCostume: actores de la sala ordenados por y.
    ///
    /// Cada actor usa la mascara de su caja (getMaskFromBox; en v2 solo hay
    /// un plano, asi que cualquier valor distinto de 0 recorta).
    fn draw_actors(&self, screen: &mut Surface, h: i32, zmask: &[bool]) {
        let mut layer = scumm_costume::Surface::new(SCREEN_W as i32, h);
        for i in self.sorted_actors() {
            let a = &self.actors[i];
            if !a.visible {
                continue;
            }
            let Some(Some(cost)) = self.costumes.get(a.costume as usize) else { continue };
            let (sx, sy) =
                scumm_costume::actor_screen_pos(a.x, a.y, a.elevation, a.facing, self.camera_x as i32);
            let use_colors =
                self.vars.read(vars::VAR_CURRENT_LIGHTS) & LIGHTMODE_ACTOR_USE_COLORS != 0;
            let remap = cost.remap_lights(&a.palette, use_colors);
            layer.clear(scumm_costume::TRANSPARENT);
            let Some(out) = a.cost.draw(cost, &mut layer, sx, sy, a.facing, &remap) else {
                continue;
            };
            let masked = self.walk_boxes.box_mask(a.walkbox as usize) != 0 || a.walkbox == 255;
            let b = out.bounds.intersect(&scumm_costume::Rect::surface(&layer));
            for y in b.top..b.bottom {
                for x in b.left..b.right {
                    let c = layer.get(x, y);
                    if c == scumm_costume::TRANSPARENT {
                        continue;
                    }
                    if masked && zmask[(y as usize) * SCREEN_W + x as usize] {
                        continue;
                    }
                    screen.put(x, MAIN_TOP + y, c);
                }
            }
        }
    }

    /// ScummEngine::drawRoomObjects (v2: mascara kObjectStateIntrinsic).
    fn draw_room_objects(&self, screen: &mut Surface, zmask: &mut [bool]) {
        let n = self.objs.local.len().min(self.obj_images.len());
        for i in (1..n).rev() {
            let od = &self.objs.local[i];
            if od.obj_nr > 0 && od.state & K_OBJECT_STATE_INTRINSIC != 0 {
                self.draw_room_object(screen, zmask, i);
            }
        }
    }

    /// ScummEngine::drawRoomObject: solo se dibuja si toda la cadena de
    /// padres esta en el estado que el hijo espera.
    fn draw_room_object(&self, screen: &mut Surface, zmask: &mut [bool], i: usize) {
        let mut od = &self.objs.local[i];
        if od.obj_nr < 1 || od.state == 0 {
            return;
        }
        loop {
            let a = od.parentstate;
            if od.parent == 0 {
                self.draw_object(screen, zmask, i);
                return;
            }
            let Some(p) = self.objs.local.get(od.parent as usize) else { return };
            od = p;
            if od.state & K_OBJECT_STATE_INTRINSIC != a {
                return;
            }
        }
    }

    /// ScummEngine::drawObject: opaco, recortado a la ventana de la camara.
    fn draw_object(&self, screen: &mut Surface, zmask: &mut [bool], i: usize) {
        let Some(Some(img)) = self.obj_images.get(i) else { return };
        let od = &self.objs.local[i];
        let x0 = od.x_pos - self.camera_x as i32;
        let max_y = VERB_TOP - MAIN_TOP;
        for x in 0..img.width() {
            let sx = x0 + x;
            if !(0..SCREEN_W as i32).contains(&sx) {
                continue;
            }
            for y in 0..img.height() {
                let ry = od.y_pos + y;
                if ry >= max_y || ry >= self.room_h as i32 {
                    break;
                }
                let c = self.room_palette[(img.pixel(x, y) & 0x0F) as usize];
                screen.put(sx, MAIN_TOP + ry, c);
                if let Some(m) = zmask.get_mut(ry as usize * SCREEN_W + sx as usize) {
                    *m = img.mask_at(x, y);
                }
            }
        }
    }

    /// Dibuja `msg` (con codigos 0xFF ya convertidos) como drawString.
    fn draw_ui_string(&self, font: &Font, screen: &mut Surface, x: i32, y: i32, msg: &[u8], color: u8) {
        let text = self.convert_message_to_string(msg);
        let mut left = x;
        let mut i = 0;
        while i < text.len() {
            let c = text[i];
            if c == 0xFF {
                i += 2;
                continue;
            }
            if left + font.char_width(c) > SCREEN_W as i32 {
                break;
            }
            font.draw_char(screen, left, y, c, color & 0x0F);
            left += font.char_width(c);
            i += 1;
        }
    }

    /// Recolorea `color` -> `hicolor` dentro de una caja (checkV2MouseOver).
    fn highlight_box(screen: &mut Surface, bx: crate::input::MouseOverBox) {
        for y in bx.top..bx.bottom {
            for x in bx.left..bx.right {
                let (sx, sy) = (x, y + VERB_TOP);
                if screen.get(sx, sy) == bx.color {
                    screen.put(sx, sy, bx.hicolor);
                }
            }
        }
    }

    fn draw_verb_screen(&self, screen: &mut Surface) {
        let font = self.font();

        if self.user_state & USERSTATE_IFACE_SENTENCE != 0 {
            self.draw_ui_string(&font, screen, 0, VERB_TOP, &self.sentence_buf, SENTENCE_COLOR);
        }

        if self.user_state & USERSTATE_IFACE_VERBS != 0 {
            let over = if self.cursor_state > 0 {
                self.find_verb_at_pos(self.mouse_x, self.mouse_y)
            } else {
                0
            };
            for i in 1..NUM_VERBS {
                let v = &self.verbs[i];
                if v.saveid != 0 || v.curmode == 0 || v.verbid == 0 {
                    continue;
                }
                let color = if v.curmode == 2 {
                    v.dimcolor
                } else if i == over && v.hicolor != 0 {
                    v.hicolor
                } else {
                    v.color
                };
                self.draw_ui_string(&font, screen, v.left, v.top, &v.name, color);
            }
        }

        if self.user_state & USERSTATE_IFACE_INVENTORY != 0 {
            let ego = self.vars.read(vars::VAR_EGO) as u8;
            let count = self.objs.get_inventory_count(ego);
            let slots = self.inv_slots();
            let boxes = self.mouse_boxes();
            let visible = (count - self.inventory_offset).clamp(0, slots);
            for i in 0..visible as usize {
                let obj = self.objs.find_inventory(ego, i as i32 + 1 + self.inventory_offset);
                if obj == 0 {
                    break;
                }
                let b = boxes[i];
                let mut name = self.get_obj_or_actor_name(obj);
                name.truncate(INV_MAX_CHARS);
                self.draw_ui_string(&font, screen, b.left, b.top + VERB_TOP, &name, b.color);
            }
            if self.inventory_offset > 0 {
                let b = boxes[self.inv_up()];
                self.draw_ui_string(&font, screen, b.left, b.top + VERB_TOP, b" \x01\x02", b.color);
            }
            if self.inventory_offset + slots < count {
                let b = boxes[self.inv_down()];
                self.draw_ui_string(&font, screen, b.left, b.top + VERB_TOP, b" \x03\x04", b.color);
            }
            if let Some(b) = self.mouse_over_box() {
                Self::highlight_box(screen, boxes[b]);
            }
        }
    }
}
