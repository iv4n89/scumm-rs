//! Maquina del tiempo: instantaneas periodicas del estado para retroceder.
//!
//! Cada `INTERVAL` ticks del motor se guarda una instantanea completa
//! (`save::serialize`, la misma que una partida guardada) en un bufer
//! circular de `CAPACITY` entradas. Retroceder carga la mas reciente que
//! tenga al menos `MIN_AGE` ticks. Mientras no se tome una instantanea
//! nueva, cada pulsacion descarta la cargada y va a la anterior, asi que
//! pulsaciones seguidas van cada vez mas atras.
//!
//! El bufer no forma parte de las partidas guardadas ni sobrevive a una
//! partida nueva.

use std::collections::VecDeque;

use crate::engine::Engine;

/// Ticks entre instantaneas (60 ticks = 1 s).
pub const INTERVAL: u32 = 5 * 60;
/// Instantaneas que se conservan: 60 x 5 s = 5 minutos (~6 MB).
pub const CAPACITY: usize = 60;
/// Una instantanea mas reciente que esto se considera "ahora mismo".
pub const MIN_AGE: u64 = 2 * 60;

struct Snapshot {
    /// Tiempo de juego (ticks) en que se tomo.
    at: u64,
    data: Vec<u8>,
}

#[derive(Default)]
pub struct Rewind {
    snaps: VecDeque<Snapshot>,
    /// Tiempo de juego en ticks; retrocede con la partida.
    clock: u64,
    /// Ticks desde la ultima instantanea.
    since: u32,
    /// La ultima instantanea es la que cargo el ultimo retroceso.
    landed: bool,
}

impl Rewind {
    /// Numero de instantaneas disponibles.
    pub fn len(&self) -> usize {
        self.snaps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snaps.is_empty()
    }

    /// Segundos que retrocederia la siguiente pulsacion, o None si no hay
    /// adonde ir.
    pub fn next_age_secs(&self) -> Option<u32> {
        self.target().map(|i| ((self.clock - self.snaps[i].at) / 60) as u32)
    }

    /// Indice de la instantanea a la que iria `rewind`.
    fn target(&self) -> Option<usize> {
        let last = self.snaps.len().checked_sub(1)?;
        if !self.landed && self.clock - self.snaps[last].at >= MIN_AGE {
            Some(last)
        } else {
            last.checked_sub(1)
        }
    }

    fn push(&mut self, data: Vec<u8>) {
        if self.snaps.len() == CAPACITY {
            self.snaps.pop_front();
        }
        self.snaps.push_back(Snapshot { at: self.clock, data });
        self.since = 0;
        self.landed = false;
    }
}

impl Engine {
    /// Avanza el reloj de la maquina del tiempo; se llama tras cada pasada
    /// de scummLoop, cuando no hay ningun guion a medias.
    pub fn rewind_tick(&mut self, ticks: u32) {
        self.rewind.clock += ticks as u64;
        self.rewind.since += ticks;
        if self.rewind.since >= INTERVAL || self.rewind.is_empty() {
            let data = crate::save::serialize(self, false);
            self.rewind.push(data);
        }
    }

    /// Retrocede a la instantanea anterior. Devuelve los segundos
    /// retrocedidos, o None si no habia ninguna.
    pub fn rewind(&mut self) -> Option<u32> {
        let i = self.rewind.target()?;
        let secs = ((self.rewind.clock - self.rewind.snaps[i].at) / 60) as u32;
        self.rewind.snaps.truncate(i + 1);
        let data = std::mem::take(&mut self.rewind.snaps[i].data);
        let ok = crate::save::deserialize(self, &data, false);
        // La partida vuelve a ese momento; la siguiente pulsacion ira a la
        // instantanea anterior.
        let snap = &mut self.rewind.snaps[i];
        snap.data = data;
        self.rewind.clock = snap.at;
        self.rewind.since = 0;
        self.rewind.landed = true;
        ok.then_some(secs)
    }
}
