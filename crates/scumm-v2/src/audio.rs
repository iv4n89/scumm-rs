//! Sonido: cola de eventos para WebAudio y render de PCM.
//!
//! El crate hoja `sound` (port de `Player_V2` de ScummVM) hace la sintesis;
//! este modulo solo la conecta con el motor y con JavaScript:
//!
//! * `audio_start` / `audio_stop` / `audio_stop_all` mantienen
//!   `sounds_running` (lo que consultan los guiones) y encolan eventos.
//! * `audio_poll` serializa la cola: registros de 3 bytes `[tipo u8][id u16 LE]`
//!   con tipo 1 = empezar, 2 = parar, 3 = parar todos.
//! * `audio_render` deja el PCM i16 mono en un buffer estable del modulo;
//!   `audio_pcm_ptr` / `audio_pcm_len` lo describen y el puntero sigue siendo
//!   valido hasta la siguiente llamada a `audio_render`.
//!
//! El wasm es monohilo, asi que el estado propio (cola, PCM y caducidad de los
//! sonidos) vive en `thread_local!` y no hay que tocar el struct del motor.

use std::cell::RefCell;

use scumm_sound::{Player, SoundResource, Timbre};

use crate::engine::Engine;
use crate::lfl::Game;

/// Frecuencia de muestreo por defecto si JS pide una invalida.
const DEFAULT_RATE: u32 = 22_050;
/// Rango de frecuencias de muestreo admitidas (Hz).
const MIN_RATE: u32 = 8_000;
const MAX_RATE: u32 = 48_000;
/// Tope de muestras para un recurso con bucle infinito: una pasada, y como
/// maximo 30 s (el sonido mas largo de Maniac Mansion V2 dura unos 62 s).
const LOOP_MAX_SECS: usize = 30;
/// Tamano de bloque de `read_samples`.
const RENDER_CHUNK: usize = 4096;
/// Frecuencia de tick del motor que se asume para caducar los sonidos.
const TICKS_PER_SECOND: u64 = 60;

thread_local! {
    /// Cola de eventos pendientes, ya serializada.
    static EVENTS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// Sonidos en bucle que JS reproduce en continuo: un Player vivo por id.
    static STREAMS: RefCell<Vec<(i32, Player)>> = const { RefCell::new(Vec::new()) };
    /// Ultimo PCM renderizado (i16 LE mono).
    static PCM: RefCell<Vec<i16>> = const { RefCell::new(Vec::new()) };
    /// Sonidos en curso con su caducidad: (id, frame de inicio, frames de
    /// duracion; 0 = no caduca, es decir, bucle infinito).
    static PLAYING: RefCell<Vec<(i32, u32, u32)>> = const { RefCell::new(Vec::new()) };
}

/// Recurso de sonido `id` ya parseado, o `None` si la ranura esta vacia o el
/// bloque no es un recurso de sonido v2 valido.
fn sound_resource(game: &Game, id: i32) -> Option<SoundResource> {
    if id < 0 {
        return None;
    }
    let blk = game.indexed(3, id as usize)?;
    SoundResource::parse(blk)
}

/// Timbre con el que se sintetiza: se prefiere el PCjr (3 canales de onda
/// cuadrada + ruido) y se cae al altavoz interno si el recurso no trae esa pista.
fn pick_timbre(res: &SoundResource) -> Timbre {
    if res.has_timbre(Timbre::Pcjr) {
        Timbre::Pcjr
    } else {
        Timbre::Speaker
    }
}

fn clamp_rate(rate: u32) -> u32 {
    if rate == 0 {
        DEFAULT_RATE
    } else {
        rate.clamp(MIN_RATE, MAX_RATE)
    }
}

/// Lee como mucho `want` muestras; para antes si el sonido termina.
fn render_bounded(player: &mut Player, want: usize) -> Vec<i16> {
    let mut out: Vec<i16> = Vec::with_capacity(want.min(1 << 20));
    while out.len() < want {
        let chunk = player.read_samples((want - out.len()).min(RENDER_CHUNK));
        if chunk.is_empty() {
            break;
        }
        out.extend_from_slice(&chunk);
    }
    out
}

fn push_event(kind: u8, id: i32) {
    let id = id.clamp(0, u16::MAX as i32) as u16;
    EVENTS.with(|e| {
        let mut e = e.borrow_mut();
        e.push(kind);
        e.extend_from_slice(&id.to_le_bytes());
    });
}

/// Frames de motor que dura un sonido de `ms` milisegundos (0 = sin caducidad).
fn frames_for(ms: u32) -> u32 {
    if ms == 0 {
        return 0;
    }
    let f = (ms as u64 * TICKS_PER_SECOND + 999) / 1000;
    f.clamp(1, u32::MAX as u64) as u32
}

impl Engine {
    /// Un sonido empieza. Si el recurso no existe o no es valido no se encola
    /// nada: los guiones no deben ver sonidos fantasma.
    pub fn audio_start(&mut self, id: i32) {
        let Some(res) = sound_resource(&self.game, id) else {
            return;
        };
        let timbre = pick_timbre(&res);
        let already = self.sounds_running.contains(&id);
        if already && !res.is_restartable() {
            // ScummVM no reinicia un sonido que ya suena si no es reiniciable.
            return;
        }
        if !already {
            self.sounds_running.push(id);
        }
        let frames = if res.loops_forever_for(timbre) {
            0
        } else {
            frames_for(res.duration_ms_for(timbre))
        };
        let now = self.frame;
        PLAYING.with(|p| {
            let mut p = p.borrow_mut();
            p.retain(|e| e.0 != id);
            p.push((id, now, frames));
        });
        push_event(1, id);
    }

    /// Abre un flujo continuo para el sonido `id` (los que se repiten en
    /// bucle: una "pasada" renderizada no sirve, porque el bucle puede volver
    /// a mitad del tema o no tener final detectable).
    pub fn audio_stream_open(&mut self, id: i32, rate: u32) -> bool {
        let Some(res) = sound_resource(&self.game, id) else {
            return false;
        };
        let player = Player::with_timbre(&res, clamp_rate(rate), pick_timbre(&res));
        STREAMS.with(|st| {
            let mut st = st.borrow_mut();
            st.retain(|e| e.0 != id);
            st.push((id, player));
        });
        true
    }

    /// Siguientes `n` muestras del flujo `id` en el buffer PCM. Devuelve
    /// cuantas hay (0 si el flujo no existe o el sonido termino).
    pub fn audio_stream_read(&mut self, id: i32, n: usize) -> usize {
        let pcm = STREAMS.with(|st| {
            let mut st = st.borrow_mut();
            match st.iter_mut().find(|e| e.0 == id) {
                Some((_, player)) => render_bounded(player, n.min(MAX_RATE as usize * 4)),
                None => Vec::new(),
            }
        });
        let len = pcm.len();
        PCM.with(|p| *p.borrow_mut() = pcm);
        len
    }

    pub fn audio_stream_close(&mut self, id: i32) {
        STREAMS.with(|st| st.borrow_mut().retain(|e| e.0 != id));
    }

    /// Un sonido para.
    pub fn audio_stop(&mut self, id: i32) {
        let Some(pos) = self.sounds_running.iter().position(|&s| s == id) else {
            return;
        };
        self.sounds_running.remove(pos);
        PLAYING.with(|p| p.borrow_mut().retain(|e| e.0 != id));
        push_event(2, id);
    }

    /// Paran todos.
    pub fn audio_stop_all(&mut self) {
        self.sounds_running.clear();
        STREAMS.with(|st| st.borrow_mut().clear());
        PLAYING.with(|p| p.borrow_mut().clear());
        push_event(3, 0);
    }

    /// Devuelve y vacia la cola de eventos pendientes para JS.
    ///
    /// De paso caduca los sonidos que ya han terminado: el motor no tiene
    /// reloj de audio, asi que se usa el contador de frames (`self.frame`,
    /// 60 ticks por segundo) y la duracion estimada del recurso.
    pub fn audio_poll(&mut self) -> Vec<u8> {
        let now = self.frame;
        let mut done: Vec<i32> = Vec::new();
        PLAYING.with(|p| {
            p.borrow_mut().retain(|&(id, start, frames)| {
                if frames == 0 || now.wrapping_sub(start) < frames {
                    true
                } else {
                    done.push(id);
                    false
                }
            });
        });
        // Un sonido que acaba solo no genera evento: JS lo deja terminar.
        for id in done {
            self.sounds_running.retain(|&s| s != id);
        }
        EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
    }

    /// Renderiza el sonido `id` a PCM i16 y devuelve el numero de muestras.
    ///
    /// Un recurso con bucle infinito se renderiza durante una sola pasada
    /// (limitada a 30 s) y es JS quien lo repite.
    pub fn audio_render(&mut self, id: i32, rate: u32) -> usize {
        let pcm = match sound_resource(&self.game, id) {
            None => Vec::new(),
            Some(res) => {
                let timbre = pick_timbre(&res);
                let rate = clamp_rate(rate);
                let mut player = Player::with_timbre(&res, rate, timbre);
                if res.loops_forever_for(timbre) {
                    let one_pass = (res.duration_ms_for(timbre) as u64)
                        .saturating_mul(rate as u64)
                        / 1000;
                    let want = (one_pass as usize)
                        .clamp(rate as usize / 10, rate as usize * LOOP_MAX_SECS);
                    render_bounded(&mut player, want)
                } else {
                    // render_all() se detiene solo cuando el sonido acaba y
                    // tiene su propio tope de seguridad de 120 s.
                    player.render_all()
                }
            }
        };
        let len = pcm.len();
        PCM.with(|p| *p.borrow_mut() = pcm);
        len
    }

    pub fn audio_pcm_ptr(&self) -> *const i16 {
        PCM.with(|p| {
            let p = p.borrow();
            if p.is_empty() {
                std::ptr::null()
            } else {
                p.as_ptr()
            }
        })
    }

    pub fn audio_pcm_len(&self) -> usize {
        PCM.with(|p| p.borrow().len())
    }

    /// bit 0 = musica, bit 1 = bucle, bit 2 = recurso valido.
    ///
    /// El bit de bucle corresponde al timbre con el que se renderiza, que es
    /// el que decide si `audio_render` corta o no.
    pub fn audio_info(&mut self, id: i32) -> u32 {
        let Some(res) = sound_resource(&self.game, id) else {
            return 0;
        };
        let timbre = pick_timbre(&res);
        let mut bits = 0x04;
        if res.is_music() {
            bits |= 0x01;
        }
        if res.loops_forever_for(timbre) {
            bits |= 0x02;
        }
        bits
    }
}
