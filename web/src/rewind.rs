//! Maquina del tiempo: instantaneas periodicas del estado para retroceder.
//!
//! Cada segundo de juego se guarda una instantanea completa
//! (`save::serialize`, la misma que una partida guardada) y se conservan las
//! de los ultimos `MAX_SECS` segundos (~2 MB).
//!
//! Para retroceder se abre un deslizador (menu.rs): `rewind_open` guarda el
//! momento actual, `rewind_preview` carga la instantanea elegida para que se
//! vea en pantalla (el juego esta detenido), `rewind_commit` se queda en ella
//! y descarta las posteriores, y `rewind_cancel` vuelve al momento actual.
//!
//! El bufer no forma parte de las partidas guardadas ni sobrevive a una
//! partida nueva.

use std::collections::VecDeque;

use crate::engine::Engine;

/// Ticks entre instantaneas (60 ticks = 1 s).
pub const INTERVAL: u32 = 60;
/// Segundos que se pueden retroceder como mucho.
pub const MAX_SECS: u64 = 20;
const CAPACITY: usize = MAX_SECS as usize + 1;

struct Snapshot {
    /// Tiempo de juego (ticks) en que se tomo.
    at: u64,
    data: Vec<u8>,
}

/// Deslizador abierto.
struct Scrub {
    /// Estado al abrirlo, para cancelar.
    now: Vec<u8>,
    /// 0 = ahora; k = k-esimo punto hacia atras (`points`).
    pos: usize,
}

#[derive(Default)]
pub struct Rewind {
    snaps: VecDeque<Snapshot>,
    /// Tiempo de juego en ticks; retrocede con la partida.
    clock: u64,
    /// Ticks desde la ultima instantanea.
    since: u32,
    scrub: Option<Scrub>,
}

impl Rewind {
    /// Puntos a los que se puede volver, del mas reciente al mas antiguo:
    /// (indice de instantanea, segundos atras). Al menos 1 s y como mucho
    /// `MAX_SECS`.
    pub fn points(&self) -> Vec<(usize, u32)> {
        let mut out: Vec<(usize, u32)> = Vec::new();
        for (i, s) in self.snaps.iter().enumerate().rev() {
            let secs = ((self.clock - s.at + 30) / 60) as u32;
            if secs < 1 || secs as u64 > MAX_SECS || out.last().is_some_and(|p| p.1 == secs) {
                continue;
            }
            out.push((i, secs));
        }
        out
    }

    pub fn can_rewind(&self) -> bool {
        !self.points().is_empty()
    }

    /// Posicion del deslizador (0 = ahora), si esta abierto.
    pub fn scrub_pos(&self) -> Option<usize> {
        self.scrub.as_ref().map(|s| s.pos)
    }

    fn push(&mut self, data: Vec<u8>) {
        if self.snaps.len() == CAPACITY {
            self.snaps.pop_front();
        }
        self.snaps.push_back(Snapshot { at: self.clock, data });
        self.since = 0;
    }
}

impl Engine {
    /// Avanza el reloj de la maquina del tiempo; se llama tras cada pasada
    /// de scummLoop, cuando no hay ningun guion a medias.
    pub fn rewind_tick(&mut self, ticks: u32) {
        if self.rewind.scrub.is_some() {
            return;
        }
        self.rewind.clock += ticks as u64;
        self.rewind.since += ticks;
        if self.rewind.since >= INTERVAL || self.rewind.snaps.is_empty() {
            let data = crate::save::serialize(self, false);
            self.rewind.push(data);
        }
    }

    /// Abre el deslizador. False si no hay adonde volver.
    pub fn rewind_open(&mut self) -> bool {
        if !self.rewind.can_rewind() {
            return false;
        }
        let now = crate::save::serialize(self, false);
        self.rewind.scrub = Some(Scrub { now, pos: 0 });
        true
    }

    /// Mueve el deslizador a `pos` (0 = ahora) y carga ese momento.
    pub fn rewind_preview(&mut self, pos: usize) {
        let points = self.rewind.points();
        let pos = pos.min(points.len());
        let Some(scrub) = self.rewind.scrub.as_ref() else { return };
        if scrub.pos == pos {
            return;
        }
        let data = if pos == 0 {
            scrub.now.clone()
        } else {
            self.rewind.snaps[points[pos - 1].0].data.clone()
        };
        crate::save::deserialize(self, &data, false);
        if let Some(s) = self.rewind.scrub.as_mut() {
            s.pos = pos;
        }
    }

    /// Se queda en el momento elegido. Devuelve los segundos retrocedidos
    /// (0 si se quedo en "ahora").
    pub fn rewind_commit(&mut self) -> u32 {
        let points = self.rewind.points();
        let Some(scrub) = self.rewind.scrub.take() else { return 0 };
        if scrub.pos == 0 {
            return 0;
        }
        let (i, secs) = points[scrub.pos - 1];
        self.rewind.snaps.truncate(i + 1);
        self.rewind.clock = self.rewind.snaps[i].at;
        self.rewind.since = 0;
        secs
    }

    /// Cierra el deslizador volviendo al momento en que se abrio.
    pub fn rewind_cancel(&mut self) {
        if let Some(scrub) = self.rewind.scrub.take() {
            if scrub.pos != 0 {
                crate::save::deserialize(self, &scrub.now, false);
            }
        }
    }
}
