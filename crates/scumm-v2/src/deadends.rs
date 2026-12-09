//! Avisos de callejon sin salida (no estan en el original).
//!
//! Cada regla mira dueños y estados de objetos y detecta una situacion que
//! deja la partida sin solucion. Cuando una regla pasa a cumplirse se
//! muestra un aviso unos segundos, recordando que Retroceso vuelve atras.
//! Si la regla deja de cumplirse (por ejemplo tras retroceder o cargar),
//! puede volver a avisar.
//!
//! Las reglas son de cada juego (`GameProfile::dead_ends`); para escribir
//! una, mira con un volcado de `objs.owner` / `objs.state` que cambia al
//! cometer el error y al hacerlo bien.

use scumm_charset::Surface;

use crate::engine::Engine;
use crate::gfx::SCREEN_W;
use crate::input::{MAIN_TOP, VERB_TOP};

/// Tiempo que se ve el aviso, en ticks de 60 Hz.
const SHOW_TICKS: u32 = 7 * 60;
/// VAR_CURSORSTATE durante las escenas.
const CURSOR_CUTSCENE: i32 = 200;

#[derive(Default)]
pub struct DeadEnds {
    /// Bit i: la regla i se cumplia en la ultima comprobacion.
    active: u32,
    /// Regla cuyo aviso se esta mostrando y ticks que le quedan.
    showing: Option<(usize, u32)>,
    /// Ultima regla que salto, para JS (se lee una vez).
    pending: Option<usize>,
}

impl Engine {
    /// Comprueba las reglas; se llama una vez por vuelta del bucle.
    pub fn dead_ends_tick(&mut self, ticks: u32) {
        // Durante una escena no se ve y la cuenta vuelve a empezar, para que
        // se lea entero al terminar (el error suele disparar una escena).
        if let Some((rule, left)) = self.dead_ends.showing {
            self.dead_ends.showing = if self.in_cutscene() {
                Some((rule, SHOW_TICKS))
            } else {
                left.checked_sub(ticks).filter(|&l| l > 0).map(|l| (rule, l))
            };
        }
        if self.room == 0 {
            return;
        }
        for (i, rule) in self.profile.dead_ends.iter().enumerate() {
            let bit = 1 << i;
            let now = (rule.check)(self);
            if now && self.dead_ends.active & bit == 0 {
                self.dead_ends.showing = Some((i, SHOW_TICKS));
                self.dead_ends.pending = Some(i);
            }
            if now {
                self.dead_ends.active |= bit;
            } else {
                self.dead_ends.active &= !bit;
            }
        }
    }

    fn in_cutscene(&self) -> bool {
        self.vars.read(crate::vars::VAR_CURSORSTATE) == CURSOR_CUTSCENE
    }

    /// Indice de la ultima regla que ha saltado (y la olvida), o None.
    pub fn take_dead_end(&mut self) -> Option<usize> {
        self.dead_ends.pending.take()
    }

    /// Recuadro con el aviso en mitad de la zona de juego.
    pub fn draw_dead_end(&self, screen: &mut Surface) {
        let Some((rule, _)) = self.dead_ends.showing.filter(|_| !self.in_cutscene()) else { return };
        let lines: Vec<&str> = self.profile.dead_ends[rule]
            .text
            .iter()
            .copied()
            .chain(["", "Menu > Volver atras (o Retroceso)."])
            .collect();
        let font = self.font();
        let width = |s: &str| s.bytes().map(|c| font.char_width(c)).sum::<i32>();
        let w = lines.iter().map(|s| width(s)).max().unwrap_or(0) + 12;
        let h = lines.len() as i32 * 8 + 10;
        let x0 = (SCREEN_W as i32 - w) / 2;
        let y0 = MAIN_TOP + (VERB_TOP - MAIN_TOP - h) / 2;
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let edge = y == y0 || y == y0 + h - 1 || x == x0 || x == x0 + w - 1;
                screen.put(x, y, if edge { 12 } else { 4 });
            }
        }
        for (i, line) in lines.iter().enumerate() {
            let mut x = x0 + (w - width(line)) / 2;
            let color = if i + 1 == lines.len() { 14 } else { 15 };
            for c in line.bytes() {
                font.draw_char(screen, x, y0 + 5 + i as i32 * 8, c, color);
                x += font.char_width(c);
            }
        }
    }
}
