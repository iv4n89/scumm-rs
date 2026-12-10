//! Texto de dialogo de SCUMM v2.
//!
//! Referencia: ScummVM engines/scumm/actor.cpp (actorTalk, stopTalk),
//! engines/scumm/string.cpp (displayDialog, handleNextCharsetCode, newLine),
//! engines/scumm/gfx.cpp (restoreCharsetBg) y engines/scumm/charset.cpp
//! (CharsetRendererV3::printChar / setColor).
//!
//! En v2 el mensaje se imprime ENTERO de una vez; despues `_talkDelay`
//! (60 + `_defaultTextSpeed` por caracter, en ticks de 1/60 s) decide cuanto
//! tarda en borrarse. `VAR_CHARCOUNT` cuenta los caracteres impresos y los
//! guiones lo usan para sincronizar escenas.

use scumm_charset::{Font, Surface, TRANSPARENT};

use crate::engine::Engine;
use crate::gfx::{SCREEN_H, SCREEN_W};
use crate::vars;

/// `_string[0]` en v2: decodeParseString siempre lo deja en (0, 0) con
/// margen derecho en la ultima columna y sin centrar.
const STRING0_XPOS: i32 = 0;
const STRING0_YPOS: i32 = 0;
const STRING0_RIGHT: i32 = SCREEN_W as i32 - 1;
/// VAR_DEFAULT_TALK_DELAY no existe en v2: ScummVM usa 60.
const DEFAULT_TALK_DELAY: i32 = 60;
/// _defaultTextSpeed por defecto (scumm.cpp).
pub const DEFAULT_TEXT_SPEED: i32 = 6;

impl Engine {
    /// Ticks que dura un texto (velocidad del menu; normal = la de ScummVM).
    fn talk_delay_base(&self) -> i32 {
        match self.text_speed {
            0 => DEFAULT_TALK_DELAY * 3 / 2,
            2 => DEFAULT_TALK_DELAY / 2,
            _ => DEFAULT_TALK_DELAY,
        }
    }

    fn talk_delay_per_char(&self) -> i32 {
        match self.text_speed {
            0 => self.default_text_speed * 3 / 2,
            2 => self.default_text_speed / 2,
            _ => self.default_text_speed,
        }
    }
}
const FONT_HEIGHT: i32 = 8;

/// Capa de texto a pantalla completa (indices de color; TRANSPARENT = vacio).
pub struct TextLayer {
    pub surf: Surface,
}

impl TextLayer {
    pub fn new() -> Self {
        TextLayer { surf: Surface::new(SCREEN_W as i32, SCREEN_H as i32) }
    }

    pub fn clear(&mut self) {
        self.surf.data.fill(TRANSPARENT);
    }
}

impl Default for TextLayer {
    fn default() -> Self {
        TextLayer::new()
    }
}

impl Engine {
    /// La fuente del idioma de los datos (GameProfile::language).
    pub fn font(&self) -> Font {
        self.profile.language.font()
    }

    /// ScummEngine::actorTalk.
    pub fn actor_talk(&mut self, msg: Vec<u8>) {
        self.charset_buffer = self.convert_message_to_string(&msg);
        if self.actor_to_print_str_for == 0xFF {
            if !self.keep_text {
                self.stop_talk();
            }
            self.talking_actor = 0xFF;
        } else {
            let act = self.actor_to_print_str_for;
            if !self.is_valid_actor(act) || !self.actor_in_current_room(act) {
                // oldact = 0xFF: el mensaje de un actor fuera de sala se pierde.
                return;
            }
            if !self.keep_text {
                self.stop_talk();
            }
            self.talking_actor = act;
            self.run_actor_talk_script(act, true);
        }
        self.charset_color = if self.talking_actor > 0x7F {
            self.string_color
        } else {
            self.actors[self.talking_actor as usize].talk_color
        };
        self.charset_buf_pos = 0;
        self.talk_delay = 0;
        self.have_msg = 0xFF;
        self.vars.write(vars::VAR_HAVE_MSG, 0xFF);
        self.vars.write(vars::VAR_CHARCOUNT, 0);
        self.display_dialog();
    }

    /// ScummEngine::stopTalk.
    pub fn stop_talk(&mut self) {
        self.have_msg = 0;
        self.talk_delay = 0;
        let act = self.talking_actor;
        if act != 0 && act < 0x80 {
            if self.is_valid_actor(act) && self.actor_in_current_room(act) && self.use_talk_anims {
                self.run_actor_talk_script(act, false);
                self.use_talk_anims = false;
            }
            self.talking_actor = 0xFF;
        }
        self.keep_text = false;
        self.restore_charset_bg();
    }

    /// Actor::runActorTalkScript: en v2 arranca la animacion de hablar o de
    /// dejar de hablar. Pendiente de la integracion de disfraces.
    fn run_actor_talk_script(&mut self, act: i32, start: bool) {
        if start {
            self.use_talk_anims = true;
        }
        self.actor_talk_frame(act, start);
    }

    /// ScummEngine::restoreCharsetBg.
    pub fn restore_charset_bg(&mut self) {
        self.next_left = STRING0_XPOS;
        self.next_top = STRING0_YPOS;
        if self.text_has_mask {
            self.text_has_mask = false;
            self.text.clear();
        }
    }

    /// ScummEngine::displayDialog (ruta v1-v3, sin texto sobre el actor).
    pub fn display_dialog(&mut self) {
        if self.have_msg == 0 {
            return;
        }
        if self.talk_delay != 0 {
            return;
        }
        if self.have_msg == 1 {
            // Sin voz digital: el mensaje ya se mostro el tiempo debido.
            self.stop_talk();
            return;
        }
        if self.talking_actor < 0x80 && self.is_valid_actor(self.talking_actor) {
            let act = self.talking_actor;
            self.run_actor_talk_script(act, true);
        }
        self.talk_delay = self.talk_delay_base();
        if !self.keep_text {
            self.restore_charset_bg();
            self.msg_count = 0;
        } else {
            self.talk_delay += self.msg_count * self.talk_delay_per_char();
        }

        let font = self.font();
        let mut color = self.charset_color;
        loop {
            let Some(c) = self.next_charset_code(&mut color) else {
                break;
            };
            if c == 0 {
                self.have_msg = 1;
                self.keep_text = false;
                self.msg_count = 0;
                break;
            }
            if c == 13 {
                self.new_line();
                continue;
            }
            if self.next_left >= SCREEN_W as i32 {
                self.new_line();
            }
            self.print_char(&font, c, color);
            self.msg_count += 1;
            self.talk_delay += self.talk_delay_per_char();
            let n = self.vars.read(vars::VAR_CHARCOUNT) + 1;
            self.vars.write(vars::VAR_CHARCOUNT, n);
        }
    }

    /// ScummEngine::newLine (sin centrar ni RTL).
    fn new_line(&mut self) {
        self.next_left = STRING0_XPOS;
        self.next_top += FONT_HEIGHT;
    }

    /// CharsetRendererV3::printChar sobre la capa de texto.
    fn print_char(&mut self, font: &Font, c: u8, color: u8) {
        if c == b'@' {
            return;
        }
        let left = self.next_left;
        let width = font.char_width(c);
        if left + width > STRING0_RIGHT + 1 {
            return;
        }
        // setColor de v2 con GF_16COLOR: bit 7 = sombra, color & 0x0F.
        let shadow = color & 0x80 != 0;
        let col = color & 0x0F;
        if shadow {
            font.draw_char_shadowed(&mut self.text.surf, left, self.next_top, c, col, 0);
        } else {
            font.draw_char(&mut self.text.surf, left, self.next_top, c, col);
        }
        self.text_has_mask = true;
        self.next_left = left + width;
    }

    /// ScummEngine::handleNextCharsetCode. Devuelve el siguiente caracter a
    /// imprimir (13 = salto de linea, 0 = fin) o `None` si el texto se
    /// detiene (codigos 2 y 3).
    fn next_charset_code(&mut self, color: &mut u8) -> Option<u8> {
        loop {
            let c = self.charset_buffer.get(self.charset_buf_pos).copied().unwrap_or(0);
            self.charset_buf_pos += 1;
            if c != 0xFF && c != 0xFE {
                return Some(c);
            }
            let code = self.charset_buffer.get(self.charset_buf_pos).copied().unwrap_or(0);
            self.charset_buf_pos += 1;
            match code {
                1 => {
                    self.msg_count = SCREEN_W as i32;
                    return Some(13);
                }
                2 => {
                    self.have_msg = 0;
                    self.keep_text = true;
                    return None;
                }
                3 => {
                    self.have_msg = 0xFF;
                    self.keep_text = false;
                    self.msg_count = 0;
                    return None;
                }
                9 => {
                    // startAnimActor(frame): pendiente de los disfraces.
                    self.charset_buf_pos += 2;
                }
                12 => {
                    let lo = self.charset_buffer.get(self.charset_buf_pos).copied().unwrap_or(0);
                    let hi = self.charset_buffer.get(self.charset_buf_pos + 1).copied().unwrap_or(0);
                    self.charset_buf_pos += 2;
                    let v = lo as u16 | (hi as u16) << 8;
                    *color = if v == 0xFF { self.charset_color } else { v as u8 };
                }
                13 => self.charset_buf_pos += 2,
                14 => self.charset_buf_pos += 3,
                10 => self.charset_buf_pos += 14,
                _ => {}
            }
        }
    }
}
