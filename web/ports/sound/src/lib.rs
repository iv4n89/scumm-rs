#![forbid(unsafe_code)]
//! Reproductor de sonido de SCUMM v2 (altavoz interno / PCjr) — Maniac Mansion (DOS/EGA).
//!
//! Crate hoja, sin dependencias, pensado para compilar a `wasm32-unknown-unknown`.
//! Recibe un recurso de sonido ya extraído del LFL y devuelve PCM mono de 16 bits.
//! **No** hace mezcla de canales ni cola de sonidos: eso lo hace el integrador.
//!
//! # Origen
//!
//! Port de `Scumm::Player_V2` + `Scumm::Player_V2Base` de ScummVM
//! (`engines/scumm/players/player_v2.cpp`, `player_v2base.cpp`, licencia GPL-2.0-or-later).
//! Maniac Mansion V2 DOS declara `MDT_PCSPK | MDT_PCJR` en `detection_tables.h`,
//! y `scumm.cpp` elige para `_game.version <= 2`:
//!
//! ```text
//! _musicEngine = new Player_V2(this, _mixer, MidiDriver::getMusicType(dev) != MT_PCSPK);
//! ```
//!
//! Es decir: **el mismo recurso contiene las dos pistas** y el timbre lo decide el
//! dispositivo elegido por el usuario, no el recurso. En `vars.cpp` eso se refleja
//! en `VAR_SOUNDCARD`: 0 = PC Speaker, 1 = Tandy/PCjr.
//!
//! # Formato del recurso
//!
//! Maniac Mansion V2 es un juego `GF_OLD_BUNDLE`, así que `Player_V2Base` usa
//! `_header_len = 4` y `loadResource()` carga el bloque **incluyendo la palabra de
//! longitud**. El bloque es:
//!
//! ```text
//! offset  tam  contenido
//! ------  ---  ---------------------------------------------------------
//!      0    2  u16 LE  longitud total del recurso (incluye estos 2 bytes)
//!      2    1  u8      desconocido (siempre 0x00 en MM V2)
//!      3    1  u8      desconocido; idéntico en recursos idénticos, así que
//!                      se comporta como un checksum de contenido. ScummVM lo ignora.
//!      4    1  u8      prioridad (0..255). ScummVM: `*(data + _header_len)`.
//!      5    1  u8      "restartable" (0/1). ScummVM: `*(data + _header_len + 1)`.
//!      6    8  u16 LE x4  offsets de los 4 canales del ALTAVOZ INTERNO
//!     14    8  u16 LE x4  offsets de los 4 canales del PCjr
//!     22    …  flujos de script (uno por canal, uno o varios por timbre)
//! ```
//!
//! `Player_V2Base::chainSound` lee los canales en `_header_len + (_pcjr ? 10 : 2)`,
//! o sea en 6 (altavoz) o en 14 (PCjr): de ahí las dos tablas de offsets.
//! Un offset 0 significa "canal sin usar".
//!
//! # Elección de timbre
//!
//! * [`Timbre::Speaker`] — altavoz interno (8253 a 1193000 Hz). Es el timbre por
//!   defecto de [`Player::new`], el que corresponde a `MDT_PCSPK` y a
//!   `VAR_SOUNDCARD == 0`.
//! * [`Timbre::Pcjr`] — Tandy/PCjr (3 canales de onda cuadrada + 1 de ruido).
//!   Se pide con [`Player::with_timbre`]; corresponde a `MDT_PCJR` / `VAR_SOUNDCARD == 1`.
//!
//! Los dos se generan con el mismo intérprete; solo cambian la tabla de
//! frecuencias, los offsets de los canales y el generador de muestras.
//! Un recurso puede no traer una de las dos pistas: consúltalo con
//! [`SoundResource::has_timbre`] antes de construir el reproductor.
//!
//! # Script de canal
//!
//! Cada canal ejecuta un flujo de bytes. Los opcodes >= 0xF8 son de control:
//!
//! ```text
//! 0xF8 b      curva de envolvente (hull)      -> hull_offsets[b/2]
//! 0xF9 b      curva de modulación de frecuencia-> freqmod_offsets[b/4], freqmod_lengths[b/4]
//! 0xFA        limpia el canal actual
//! 0xFB        retorno de subrutina
//! 0xFC oo     llamada a subrutina (offset u16 LE); guarda la dirección de vuelta
//! 0xFD oo     limpia otro canal (oo / sizeof(channel_data)); los indices >= 4 van
//!             a un quinto canal ficticio, igual que en ScummVM
//! 0xFE r oo   bucle: mientras el registro r/2 no llegue a 0, salta oo (i16)
//! 0xFF r vv   escribe vv (u16 LE) en el registro r/2 del canal; r == 0 termina
//! ```
//!
//! Los opcodes < 0xF8 son notas: `(opcode >> 5) & 3` es el canal destino y
//! `opcode & 0x1F` indexa `note_lengths` (multiplicado por el tempo del canal).
//! Con el bit 0x80 alto, la duración es `((opcode & 7) << 8) | byte`; si además
//! 0x10 está alto es una pausa. El byte de nota lleva 0x80 = "última nota de la
//! ráfaga" y 0x7F = pausa.
//!
//! # Temporización
//!
//! El intérprete avanza a **236 Hz** (`FREQ_HZ` en `player_v2.cpp`, "Don't change!").
//! Cada tick actualiza los cuatro canales (`next_freqs`) y, entre ticks, se
//! sintetizan las muestras. La duración no depende de la frecuencia de muestreo:
//! `duration_ms()` son ticks * 1000 / 236.
//!
//! # Bucle y parada
//!
//! El opcode 0xFE puede dejar el sonido sonando indefinidamente. En ese caso
//! [`SoundResource::loops_forever`] devuelve `true`, [`SoundResource::duration_ms`]
//! es la duración de **una** pasada y el integrador debe llamar a [`Player::stop`]
//! (equivalente a `stopSound`) cuando quiera cortarlo. `render_all()` está
//! pensado para efectos cortos y se detiene por seguridad a los 120 s.
//!
//! # Desviaciones respecto a ScummVM
//!
//! Todas son de seguridad; ninguna afecta a los recursos reales de Maniac Mansion V2.
//!
//! * Lecturas fuera del recurso devuelven 0 y los índices fuera de las tablas
//!   se ignoran, en vez de leer memoria ajena.
//! * `0xFB` sin `0xFC` previo (dirección de retorno nula) termina el canal en
//!   vez de desreferenciar un puntero nulo.
//! * `0xFE`/`0xFF` con registro fuera del `channel_data` se ignoran.
//! * Un periodo de onda cuadrada <= 0 se fija a 1 y el bucle interno del
//!   generador tiene tope, para que el sintetizador no se cuelgue.
//! * `setMusicVolume` se fija a 255 (el valor que usa ScummVM al arrancar).
//! * No se portan la cola de sonidos con prioridades (`Player_V2::startSound`),
//!   ni `stopAllSounds`, ni `getSoundStatus`: son del integrador. Sí se exponen
//!   `priority()` e `is_restartable()` para que pueda replicarlos.

mod tables;

use tables::{
    FREQMOD_LENGTHS, FREQMOD_OFFSETS, FREQMOD_TABLE, HULLS, HULL_OFFSETS, NOTE_LENGTHS,
    PCJR_FREQ_TABLE, SPK_FREQ_TABLE,
};

/// Frecuencia de tick del intérprete. `FREQ_HZ` en `player_v2.cpp`.
const FREQ_HZ: u32 = 236;
/// Desplazamiento de coma fija usado por el sintetizador.
const FIXP_SHIFT: u32 = 16;

/// `_header_len` para juegos `GF_OLD_BUNDLE` (Maniac Mansion V2).
const HEADER_LEN: usize = 4;
/// Offset de los 4 canales del altavoz interno: `_header_len + 2`.
const SPK_CHAN_OFFSET: usize = HEADER_LEN + 2;
/// Offset de los 4 canales del PCjr: `_header_len + 10`.
const PCJR_CHAN_OFFSET: usize = HEADER_LEN + 10;
/// Tamaño de la cabecera del recurso antes del primer byte de script.
const RESOURCE_HEADER: usize = 22;
/// `sizeof(channel_data) / 2`: el canal es un array de 25 palabras de 16 bits.
const CHANNEL_WORDS: usize = 25;

// Indices de `channel_data` (offset en bytes / 2).
const TIME_LEFT: usize = 0;
const NEXT_CMD: usize = 1;
const BASE_FREQ: usize = 2;
const FREQ_DELTA: usize = 3;
const FREQ: usize = 4;
const VOLUME: usize = 5;
const VOLUME_DELTA: usize = 6;
const TEMPO: usize = 7;
const INTER_NOTE_PAUSE: usize = 8;
const TRANSPOSE: usize = 9;
const NOTE_LENGTH: usize = 10;
const HULL_CURVE: usize = 11;
const HULL_OFFSET: usize = 12;
const HULL_COUNTER: usize = 13;
const FREQMOD_TABLE_IDX: usize = 14;
const FREQMOD_OFFSET: usize = 15;
const FREQMOD_INCR: usize = 16;
const FREQMOD_MULTIPLIER: usize = 17;
const FREQMOD_MODULO: usize = 18;
// 19..=22: `unknown[4]`, solo escribible, nunca leído.
const MUSIC_TIMER: usize = 23;

/// Tope de opcodes consumidos en una sola llamada a `execute_cmd`.
/// Un recurso mide como mucho 65535 bytes y cada opcode consume al menos un
/// byte, así que 65536 no corta ninguna secuencia legítima.
const MAX_OPS_PER_CMD: u32 = 1 << 16;
/// Tope de ticks en la simulación en seco (10 minutos a 236 Hz).
const MAX_SIM_TICKS: u64 = FREQ_HZ as u64 * 600;
/// Muestras de cola que se generan como máximo después de parar el script.
const TAIL_MAX_SAMPLES: u32 = 4096;
/// Tope de `render_all()`, para que un recurso con bucle no se cuelgue.
/// Cubre de sobra el sonido más largo de Maniac Mansion V2 (unos 62 s).
const RENDER_ALL_MAX_SECS: usize = 120;
/// Tamaño de bloque de `render_all()`.
const RENDER_CHUNK: usize = 4096;

/// `NG_PRESET` en `player_v2.cpp`.
const NG_PRESET: u32 = 0x0f35;
/// `FB_WNOISE`.
const FB_WNOISE: u32 = 0x12000;
/// `FB_PNOISE`.
const FB_PNOISE: u32 = 0x08000;
/// `SPK_DECAY` / `PCJR_DECAY`.
const BASE_DECAY: u32 = 0xa000;
/// Reloj del 8253 del altavoz interno, en Hz.
const SPK_CLOCK: u32 = 1_193_000;
/// Reloj del PCjr, en Hz.
const PCJR_CLOCK: u32 = 111_860;

/// Timbre con el que se sintetiza el recurso.
///
/// El recurso trae las dos pistas; el timbre lo elige el integrador (en el juego
/// original, el dispositivo de sonido seleccionado por el usuario).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timbre {
    /// Altavoz interno (PC speaker, 8253 a 1193000 Hz). Valor por defecto.
    Speaker,
    /// Tandy / PCjr: 3 canales de onda cuadrada + 1 de ruido.
    Pcjr,
}

impl Timbre {
    /// Offset de la tabla de canales de este timbre dentro del recurso.
    fn chan_offset(self) -> usize {
        match self {
            Timbre::Speaker => SPK_CHAN_OFFSET,
            Timbre::Pcjr => PCJR_CHAN_OFFSET,
        }
    }

    /// Reloj del generador de onda, en Hz.
    fn clock(self) -> u32 {
        match self {
            Timbre::Speaker => SPK_CLOCK,
            Timbre::Pcjr => PCJR_CLOCK,
        }
    }
}

/// Resultado de simular el script en seco (sin sintetizar audio).
#[derive(Clone, Copy, Debug)]
struct Sim {
    /// Ticks de 236 Hz hasta que el script se detiene (o hasta el primer bucle infinito).
    ticks: u64,
    /// El script ejecuta un 0xFE con contador a 0 y salto hacia atrás: no
    /// termina solo y hay que llamar a `Player::stop()`.
    infinite_loop: bool,
    /// Máscara de canales que llegaron a tener volumen y tiempo a la vez.
    active_mask: u8,
}

/// Recurso de sonido de SCUMM v2 ya parseado.
///
/// Contiene el bloque completo (incluida la palabra de longitud) y los metadatos
/// de la cabecera. Es barato de clonar y no depende del fichero de origen.
#[derive(Clone, Debug)]
pub struct SoundResource {
    data: Vec<u8>,
    priority: u8,
    restartable: bool,
    spk_chans: [u16; 4],
    pcjr_chans: [u16; 4],
    sim_spk: Sim,
    sim_pcjr: Sim,
}

impl SoundResource {
    /// Parsea un bloque de recurso de sonido de SCUMM v2.
    ///
    /// `res` es el bloque completo, **incluyendo** la palabra de longitud u16 LE
    /// inicial. Devuelve `None` si el bloque no parece un recurso de sonido v2:
    /// longitud declarada incoherente, menos de 22 bytes, offsets de canal que
    /// caen fuera del recurso o dentro de la cabecera, o ningún canal en ninguno
    /// de los dos timbres.
    pub fn parse(res: &[u8]) -> Option<SoundResource> {
        if res.len() < RESOURCE_HEADER {
            return None;
        }
        let declared = u16::from_le_bytes([res[0], res[1]]) as usize;
        if declared == 0xFFFF || declared < RESOURCE_HEADER || declared > res.len() {
            return None;
        }
        let data = res[..declared].to_vec();

        let mut spk = [0u16; 4];
        let mut pcjr = [0u16; 4];
        for i in 0..4 {
            spk[i] = u16::from_le_bytes([data[SPK_CHAN_OFFSET + 2 * i], data[SPK_CHAN_OFFSET + 2 * i + 1]]);
            pcjr[i] = u16::from_le_bytes([data[PCJR_CHAN_OFFSET + 2 * i], data[PCJR_CHAN_OFFSET + 2 * i + 1]]);
        }

        let valid = |v: u16| v == 0 || (v as usize) >= RESOURCE_HEADER && (v as usize) < declared;
        if !spk.iter().chain(pcjr.iter()).all(|&v| valid(v)) {
            return None;
        }
        if spk.iter().all(|&v| v == 0) && pcjr.iter().all(|&v| v == 0) {
            return None;
        }

        let priority = data[HEADER_LEN];
        let restartable = data[HEADER_LEN + 1] != 0;

        Some(SoundResource {
            sim_spk: simulate(&data, Timbre::Speaker),
            sim_pcjr: simulate(&data, Timbre::Pcjr),
            data,
            priority,
            restartable,
            spk_chans: spk,
            pcjr_chans: pcjr,
        })
    }

    /// ¿Es música (secuencia larga) o un efecto corto?
    ///
    /// ScummVM v2 no distingue entre música y efectos: todo pasa por `Player_V2`.
    /// Aquí la clasificación es derivada y sirve para que el integrador decida si
    /// consume el sonido con `read_samples` (música, puede ser larga o infinita) o
    /// de una vez con `render_all` (efecto). Se considera música si el script usa
    /// el opcode de bucle 0xFE o si dura más de `MUSIC_MIN_TICKS` ticks (unos 2 s).
    pub fn is_music(&self) -> bool {
        let any = |s: &Sim| s.infinite_loop || s.ticks > MUSIC_MIN_TICKS;
        any(&self.sim_spk) || any(&self.sim_pcjr)
    }

    /// Duración estimada en milisegundos, con el timbre por defecto (altavoz interno).
    ///
    /// Es la duración del **script**: ticks de 236 Hz hasta que se detiene. El PCM
    /// renderizado es algo más largo porque el filtro paso bajo sigue decayendo
    /// unas pocas muestras. Si el recurso tiene bucle infinito, esto es la duración
    /// de una sola pasada.
    pub fn duration_ms(&self) -> u32 {
        self.duration_ms_for(Timbre::Speaker)
    }

    /// Duración estimada en milisegundos para un timbre concreto.
    pub fn duration_ms_for(&self, timbre: Timbre) -> u32 {
        let ticks = match timbre {
            Timbre::Speaker => self.sim_spk.ticks,
            Timbre::Pcjr => self.sim_pcjr.ticks,
        };
        ((ticks as u128 * 1000) / FREQ_HZ as u128).min(u32::MAX as u128) as u32
    }

    /// Prioridad del recurso (0..255), tal y como la lee `Player_V2::startSound`.
    ///
    /// No se usa aquí: sirve para que el integrador replique la cola de sonidos.
    pub fn priority(&self) -> u8 {
        self.priority
    }

    /// ¿Se puede reiniciar el recurso si ya está sonando? (`restartable` en ScummVM).
    pub fn is_restartable(&self) -> bool {
        self.restartable
    }

    /// ¿El recurso trae datos para este timbre?
    ///
    /// Si devuelve `false`, un reproductor con ese timbre sonará en silencio.
    pub fn has_timbre(&self, timbre: Timbre) -> bool {
        let chans = match timbre {
            Timbre::Speaker => &self.spk_chans,
            Timbre::Pcjr => &self.pcjr_chans,
        };
        chans.iter().any(|&v| v != 0)
    }

    /// ¿El script se queda en un bucle infinito (opcode 0xFE con contador a 0
    /// y salto hacia atrás) con el timbre por defecto?
    ///
    /// Si es `true`, `duration_ms()` es una sola pasada y hay que llamar a
    /// `Player::stop()` (equivalente a `stopSound`) para cortarlo.
    pub fn loops_forever(&self) -> bool {
        self.loops_forever_for(Timbre::Speaker)
    }

    /// Igual que `loops_forever()`, pero para el timbre indicado.
    ///
    /// Las dos pistas del recurso pueden comportarse de forma distinta.
    pub fn loops_forever_for(&self, timbre: Timbre) -> bool {
        match timbre {
            Timbre::Speaker => self.sim_spk.infinite_loop,
            Timbre::Pcjr => self.sim_pcjr.infinite_loop,
        }
    }

    /// Tamaño del bloque de recurso, incluyendo la palabra de longitud.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Siempre `false` para un recurso válido (la cabecera mide 22 bytes).
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Máscara de los canales que llegan a sonar con el timbre indicado.
    ///
    /// Bit N a 1 = el canal N tuvo volumen y tiempo a la vez en algún momento.
    /// El altavoz interno solo deja oír uno a la vez, pero el script puede
    /// alimentar varios.
    pub fn active_channels(&self, timbre: Timbre) -> u8 {
        match timbre {
            Timbre::Speaker => self.sim_spk.active_mask,
            Timbre::Pcjr => self.sim_pcjr.active_mask,
        }
    }

    /// Offsets de los cuatro canales del timbre indicado (0 = sin usar).
    pub fn channel_offsets(&self, timbre: Timbre) -> [u16; 4] {
        match timbre {
            Timbre::Speaker => self.spk_chans,
            Timbre::Pcjr => self.pcjr_chans,
        }
    }

    /// Bytes crudos del recurso, incluida la palabra de longitud.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Ticks a partir de los cuales un recurso se considera música (≈ 2 s).
const MUSIC_MIN_TICKS: u64 = FREQ_HZ as u64 * 2;

// ---------------------------------------------------------------------------
// Intérprete
// ---------------------------------------------------------------------------

/// Estado del intérprete de script (`Player_V2Base` sin la parte de audio).
struct Engine {
    data: Vec<u8>,
    /// Cinco canales: 0..3 reales y 4 el ficticio al que van los 0xFD fuera de rango.
    chans: [[u16; CHANNEL_WORDS]; 5],
    /// Dirección de retorno de la última subrutina llamada (0 = ninguna).
    retaddr: usize,
    /// El script ha terminado (`check_stopped` en ScummVM).
    stopped: bool,
    pcjr: bool,
    infinite_loop: bool,
    active_mask: u8,
    /// Estamos simulando en seco (ver `execute_cmd`).
    sim: bool,
}

impl Engine {
    fn new(data: &[u8], timbre: Timbre) -> Engine {
        let off = timbre.chan_offset();
        let mut chans = [[0u16; CHANNEL_WORDS]; 5];
        let mut any = false;
        for i in 0..4 {
            let cmd = rd_u16(data, off + 2 * i);
            chans[i][NEXT_CMD] = cmd;
            if cmd != 0 {
                chans[i][TIME_LEFT] = 1;
                any = true;
            }
        }
        Engine {
            data: data.to_vec(),
            chans,
            retaddr: 0,
            // Sin canales para este timbre el sonido no arranca nunca.
            stopped: !any,
            pcjr: timbre == Timbre::Pcjr,
            infinite_loop: false,
            active_mask: 0,
            sim: false,
        }
    }

    fn rd_u8(&self, p: usize) -> u8 {
        self.data.get(p).copied().unwrap_or(0)
    }

    fn rd_u16(&self, p: usize) -> u16 {
        u16::from_le_bytes([self.rd_u8(p), self.rd_u8(p + 1)])
    }

    fn clear_channel(&mut self, i: usize) {
        self.chans[i] = [0u16; CHANNEL_WORDS];
    }

    /// `Player_V2Base::check_stopped`.
    fn check_stopped(&mut self) {
        for i in 0..4 {
            if self.chans[i][TIME_LEFT] != 0 {
                return;
            }
        }
        self.stopped = true;
    }

    /// `Player_V2Base::execute_cmd`.
    ///
    /// `sim` indica que estamos simulando en seco: en ese caso, un 0xFE con
    /// contador a 0 y salto hacia atrás corta la pasada (el reproductor real
    /// sigue saltando, porque el sonido debe seguir sonando).
    fn execute_cmd(&mut self, cur: usize, sim: bool) {
        if self.chans[cur][NEXT_CMD] == 0 {
            self.check_stopped();
            return;
        }
        // `channel` en ScummVM puede reapuntar a otro canal (0xFD); `current_channel`
        // guarda el original para el bloque `end:`.
        let mut ch = cur;
        let mut p = self.chans[cur][NEXT_CMD] as usize;
        let mut ops: u32 = 0;

        'outer: loop {
            ops += 1;
            if ops > MAX_OPS_PER_CMD {
                break 'outer;
            }
            let mut opcode = self.rd_u8(p);
            p += 1;

            if opcode >= 0xf8 {
                match opcode {
                    // set hull curve
                    0xf8 => {
                        let v = self.rd_u8(p);
                        p += 1;
                        self.chans[ch][HULL_CURVE] =
                            HULL_OFFSETS.get((v / 2) as usize).copied().unwrap_or(0);
                    }
                    // set freqmod curve
                    0xf9 => {
                        let v = self.rd_u8(p);
                        p += 1;
                        let idx = (v / 4) as usize;
                        self.chans[ch][FREQMOD_TABLE_IDX] =
                            FREQMOD_OFFSETS.get(idx).copied().unwrap_or(0);
                        self.chans[ch][FREQMOD_MODULO] =
                            FREQMOD_LENGTHS.get(idx).copied().unwrap_or(0);
                    }
                    // clear other channel (cae en 0xfa sobre ese mismo canal)
                    0xfd => {
                        let value = self.rd_u16(p) as usize / (CHANNEL_WORDS * 2);
                        p += 2;
                        ch = if value >= 5 { 4 } else { value };
                        self.clear_channel(ch);
                    }
                    // clear current channel
                    0xfa => {
                        self.clear_channel(ch);
                    }
                    // ret from subroutine
                    0xfb => {
                        if self.retaddr == 0 {
                            // ScummVM desreferenciaría un puntero nulo.
                            break 'outer;
                        }
                        p = self.retaddr;
                    }
                    // call subroutine
                    0xfc => {
                        let offset = self.rd_u16(p) as usize;
                        p += 2;
                        self.retaddr = p;
                        p = offset;
                    }
                    // loop music
                    0xfe => {
                        let reg = self.rd_u8(p);
                        p += 1;
                        let offset = self.rd_u16(p) as i16;
                        p += 2;
                        let idx = (reg / 2) as usize;
                        if idx >= CHANNEL_WORDS {
                            // ScummVM escribiría fuera del struct.
                            self.infinite_loop = true;
                            break 'outer;
                        }
                        // ScummVM: if (!array[idx] || --array[idx]) script_ptr += offset;
                        // Contador a 0 -> salta siempre (bucle infinito). Si no, decrementa
                        // y salta mientras el nuevo valor no sea 0.
                        let v = self.chans[ch][idx];
                        if v == 0 {
                            // Contador a 0: salto incondicional. Hacia delante es un
                            // simple "skip"; hacia atrás es un bucle infinito.
                            if offset < 0 {
                                self.infinite_loop = true;
                                if sim {
                                    break 'outer;
                                }
                            }
                            p = p.wrapping_add(offset as isize as usize);
                        } else {
                            let nv = v - 1;
                            self.chans[ch][idx] = nv;
                            if nv != 0 {
                                p = p.wrapping_add(offset as isize as usize);
                            }
                        }
                    }
                    // set parameter
                    0xff => {
                        let reg = self.rd_u8(p);
                        p += 1;
                        let value = self.rd_u16(p);
                        p += 2;
                        let idx = (reg / 2) as usize;
                        if idx < CHANNEL_WORDS {
                            self.chans[ch][idx] = value;
                        }
                        if reg == 0 {
                            break 'outer;
                        }
                    }
                    _ => {}
                }
            } else {
                // Ráfaga de notas: se consume hasta `is_last_note` o una pausa.
                loop {
                    ops += 1;
                    if ops > MAX_OPS_PER_CMD {
                        break 'outer;
                    }
                    let dest = ((opcode >> 5) & 3) as usize;
                    let note_raw: i32;
                    let is_last: bool;

                    if opcode & 0x80 == 0 {
                        let mut tempo = self.chans[ch][TEMPO];
                        if tempo == 0 {
                            tempo = 1;
                        }
                        let nl = NOTE_LENGTHS.get((opcode & 0x1f) as usize).copied().unwrap_or(0) as u16;
                        self.chans[ch][TIME_LEFT] = tempo.wrapping_mul(nl);
                        let n = self.rd_u8(p);
                        p += 1;
                        is_last = n & 0x80 != 0;
                        note_raw = (n & 0x7f) as i32;
                        if note_raw == 0x7f {
                            // pausa
                            break 'outer;
                        }
                    } else {
                        let lo = self.rd_u8(p);
                        p += 1;
                        self.chans[ch][TIME_LEFT] = (((opcode & 7) as u16) << 8) | lo as u16;
                        if opcode & 0x10 != 0 {
                            // pausa
                            break 'outer;
                        }
                        is_last = false;
                        let n = self.rd_u8(p);
                        p += 1;
                        note_raw = (n & 0x7f) as i32;
                    }

                    let tl = self.chans[ch][TIME_LEFT];
                    self.chans[dest][TIME_LEFT] = tl;
                    self.chans[dest][NOTE_LENGTH] =
                        tl.wrapping_sub(self.chans[dest][INTER_NOTE_PAUSE]);

                    // `note` es int16 en ScummVM: el desplazamiento de transposición
                    // se trunca a 16 bits con signo.
                    let mut note = (note_raw + self.chans[dest][TRANSPOSE] as i32) as i16 as i32;
                    while note < 0 {
                        note += 12;
                    }
                    let octave = note / 12;
                    let note = (note % 12) as usize;

                    self.chans[dest][HULL_OFFSET] = 0;
                    self.chans[dest][HULL_COUNTER] = 1;

                    let myfreq: u16 = if self.pcjr && dest == 3 {
                        self.chans[dest][HULL_CURVE] = (196 + note as u32 * 12) as u16;
                        (384 - 64 * octave) as u16
                    } else {
                        let table = if self.pcjr {
                            &PCJR_FREQ_TABLE
                        } else {
                            &SPK_FREQ_TABLE
                        };
                        // Desplazar >= 16 es UB en C; aquí el resultado queda a 0.
                        let shift = if octave >= 16 { 16 } else { octave as u32 };
                        (table[note] as u32 >> shift) as u16
                    };
                    self.chans[dest][FREQ] = myfreq;
                    self.chans[dest][BASE_FREQ] = myfreq;

                    if is_last {
                        break 'outer;
                    }
                    opcode = self.rd_u8(p);
                    p += 1;
                }
            }
        }

        // end:
        if self.chans[cur][TIME_LEFT] != 0 {
            self.chans[cur][NEXT_CMD] = p as u16;
            return;
        }
        self.chans[cur][NEXT_CMD] = 0;
        self.check_stopped();
    }

    /// `Player_V2Base::next_freqs`.
    fn next_freqs(&mut self, i: usize) {
        self.chans[i][VOLUME] = self.chans[i][VOLUME].wrapping_add(self.chans[i][VOLUME_DELTA]);
        self.chans[i][BASE_FREQ] =
            self.chans[i][BASE_FREQ].wrapping_add(self.chans[i][FREQ_DELTA]);

        let modulo = self.chans[i][FREQMOD_MODULO];
        if modulo > 0 {
            let off = self.chans[i][FREQMOD_OFFSET].wrapping_add(self.chans[i][FREQMOD_INCR]);
            self.chans[i][FREQMOD_OFFSET] = off % modulo;
        } else {
            self.chans[i][FREQMOD_OFFSET] = 0;
        }

        let tidx = self.chans[i][FREQMOD_TABLE_IDX] as usize
            + (self.chans[i][FREQMOD_OFFSET] >> 4) as usize;
        let modv = FREQMOD_TABLE.get(tidx).copied().unwrap_or(0) as i32;
        let freq = modv * self.chans[i][FREQMOD_MULTIPLIER] as i32 / 256
            + self.chans[i][BASE_FREQ] as i32;
        self.chans[i][FREQ] = freq as u16;

        if self.chans[i][NOTE_LENGTH] != 0 {
            self.chans[i][NOTE_LENGTH] -= 1;
            if self.chans[i][NOTE_LENGTH] == 0 {
                self.chans[i][HULL_OFFSET] = 16;
                self.chans[i][HULL_COUNTER] = 1;
            }
        }

        self.chans[i][TIME_LEFT] = self.chans[i][TIME_LEFT].wrapping_sub(1);
        if self.chans[i][TIME_LEFT] == 0 {
            self.execute_cmd(i, self.sim);
        }

        // `channel` sigue apuntando al mismo canal, pero `execute_cmd` puede haber
        // reescrito el estado: hay que releerlo.
        let hc = self.chans[i][HULL_COUNTER];
        if hc != 0 {
            self.chans[i][HULL_COUNTER] = hc - 1;
            if self.chans[i][HULL_COUNTER] == 0 {
                let mut guard = 0u32;
                loop {
                    guard += 1;
                    if guard > 64 {
                        break;
                    }
                    let base = self.chans[i][HULL_CURVE] as usize
                        + (self.chans[i][HULL_OFFSET] as usize) / 2;
                    let a = HULLS.get(base).copied();
                    let b = HULLS.get(base + 1).copied();
                    match (a, b) {
                        (Some(a), Some(-1)) => {
                            self.chans[i][VOLUME] = a as u16;
                            if a == 0 {
                                self.chans[i][VOLUME_DELTA] = 0;
                            }
                            self.chans[i][HULL_OFFSET] =
                                self.chans[i][HULL_OFFSET].wrapping_add(4);
                        }
                        (Some(a), Some(b)) => {
                            self.chans[i][VOLUME_DELTA] = a as u16;
                            self.chans[i][HULL_COUNTER] = b as u16;
                            self.chans[i][HULL_OFFSET] =
                                self.chans[i][HULL_OFFSET].wrapping_add(4);
                            break;
                        }
                        // Fuera de la tabla: ScummVM leería memoria ajena.
                        _ => break,
                    }
                }
            }
        }
    }

    /// `Player_V2Base::nextTick` (sin el temporizador de música de V3).
    fn next_tick(&mut self) {
        let mut mask = 0u8;
        for i in 0..4 {
            if self.chans[i][VOLUME] != 0 && self.chans[i][TIME_LEFT] != 0 {
                mask |= 1 << i;
            }
        }
        self.active_mask |= mask;
        for i in 0..4 {
            if self.chans[i][TIME_LEFT] != 0 {
                self.next_freqs(i);
            }
        }
    }

    fn freqs(&self) -> [u16; 4] {
        [
            self.chans[0][FREQ],
            self.chans[1][FREQ],
            self.chans[2][FREQ],
            self.chans[3][FREQ],
        ]
    }

    fn music_timer(&self) -> u16 {
        self.chans[0][MUSIC_TIMER]
    }
}

/// Simula el script en seco: cuenta ticks y detecta bucles.
fn simulate(data: &[u8], timbre: Timbre) -> Sim {
    let mut eng = Engine::new(data, timbre);
    eng.sim = true;
    let mut ticks: u64 = 0;
    while !eng.stopped && ticks < MAX_SIM_TICKS && !eng.infinite_loop {
        eng.next_tick();
        ticks += 1;
    }
    let infinite = eng.infinite_loop || (!eng.stopped && ticks >= MAX_SIM_TICKS);
    Sim {
        ticks,
        infinite_loop: infinite,
        active_mask: eng.active_mask,
    }
}

// ---------------------------------------------------------------------------
// Sintetizador
// ---------------------------------------------------------------------------

/// Generador de muestras de `Player_V2` (altavoz interno y PCjr).
struct Synth {
    sample_rate: u32,
    tick_len: u32,
    next_tick: u32,
    update_step: u32,
    decay: u32,
    level: i32,
    rng: u32,
    volume_table: [u32; 16],
    timer_count: [i32; 4],
    timer_output: u32,
    /// Muestras generadas desde que el script se detuvo.
    tail: u32,
    /// El filtro paso bajo ha dejado de moverse (nivel estable con entrada nula).
    converged: bool,
}

impl Synth {
    fn new(sample_rate: u32, timbre: Timbre) -> Synth {
        let rate = sample_rate.clamp(1, 1_000_000);
        let tick_len = (((rate as u64) << FIXP_SHIFT) / FREQ_HZ as u64) as u32;
        let update_step =
            (((rate as u64) << FIXP_SHIFT) / (timbre.clock() as u64 * 2)).max(1) as u32;

        // `_decay` se adapta a la frecuencia de muestreo: se eleva al cuadrado
        // mientras la frecuencia duplicada siga por debajo de 30000.
        let mut decay: u64 = BASE_DECAY as u64;
        let mut i = 0u32;
        while (rate as u64) << i < 30_000 {
            decay = decay * decay / 65_536;
            i += 1;
        }

        let mut s = Synth {
            sample_rate: rate,
            tick_len,
            next_tick: 0,
            update_step,
            decay: decay as u32,
            level: 0,
            rng: NG_PRESET,
            volume_table: [0; 16],
            timer_count: [0; 4],
            timer_output: 0,
            tail: 0,
            converged: false,
        };
        s.set_music_volume(255);
        s
    }

    /// `Player_V2::setMusicVolume`: tabla de 16 niveles, 2 dB por paso.
    fn set_music_volume(&mut self, vol: u32) {
        let vol = vol.min(255);
        let mut out = vol as f64 * 128.0 / 3.0;
        for slot in self.volume_table.iter_mut().take(15) {
            *slot = if out > 65_535.0 { 0xffff } else { out as u32 };
            out /= 1.258_925_412;
        }
        self.volume_table[15] = 0;
    }

    /// `Player_V2::lowPassFilter` (mono).
    fn low_pass_filter(&mut self, buf: &mut [i16]) {
        for s in buf.iter_mut() {
            let input = *s;
            let prev = self.level;
            let acc = (prev as u32)
                .wrapping_mul(self.decay)
                .wrapping_add((input as i32 as u32).wrapping_mul(0x10000u32.wrapping_sub(self.decay)));
            self.level = (acc as i32) >> 16;
            // Con entrada nula el nivel decae geométricamente, pero el `>> 16`
            // aritmético lo deja clavado en -1 o -2 si era negativo. Detectarlo
            // permite dar el sonido por terminado en vez de arrastrar la cola.
            if input == 0 && self.level == prev {
                self.converged = true;
            }
            *s = self.level as i16;
        }
    }

    /// `Player_V2::squareGenerator`.
    fn square_generator(&mut self, channel: usize, freq: i32, vol: usize, noise_fb: u32, buf: &mut [i16]) {
        let mut period = (self.update_step as u64).wrapping_mul(freq as u64) as u32 as i32;
        if period == 0 {
            period = self.update_step as i32;
        }
        if period <= 0 {
            // ScummVM se quedaría colgado en el `while` con periodo <= 0.
            period = 1;
        }
        let bit = 1u32 << channel;
        let volv = self.volume_table[vol.min(15)] as i32;

        for s in buf.iter_mut() {
            let mut duration: u32 = 0;
            if self.timer_output & bit != 0 {
                duration = duration.wrapping_add(self.timer_count[channel] as u32);
            }
            self.timer_count[channel] = self.timer_count[channel].wrapping_sub(1 << FIXP_SHIFT);
            let mut spins = 0u32;
            while self.timer_count[channel] <= 0 {
                spins += 1;
                if spins > 1024 {
                    break;
                }
                if noise_fb != 0 {
                    if self.rng & 1 != 0 {
                        self.rng ^= noise_fb;
                        self.timer_output ^= bit;
                    }
                    self.rng >>= 1;
                } else {
                    self.timer_output ^= bit;
                }
                if self.timer_output & bit != 0 {
                    duration = duration.wrapping_add(period as u32);
                }
                self.timer_count[channel] = self.timer_count[channel].wrapping_add(period);
            }
            if self.timer_output & bit != 0 {
                duration = duration.wrapping_sub(self.timer_count[channel] as u32);
            }
            let d = duration.wrapping_sub(0x8000) as i32;
            let m = d.wrapping_mul(volv) >> FIXP_SHIFT;
            let nsample = (*s as i32).wrapping_add(m).clamp(-0x8000, 0x7fff);
            *s = nsample as i16;
        }
    }

    /// `Player_V2::generateSpkSamples`: un solo canal gana, el resto se descarta.
    fn generate_spk(&mut self, chans: &[[u16; CHANNEL_WORDS]; 5], buf: &mut [i16]) {
        let mut winning: Option<usize> = None;
        for i in 0..4 {
            if winning.is_none() && chans[i][VOLUME] != 0 && chans[i][TIME_LEFT] != 0 {
                winning = Some(i);
            }
        }
        for s in buf.iter_mut() {
            *s = 0;
        }
        if let Some(w) = winning {
            self.square_generator(0, chans[w][FREQ] as i32, 0, 0, buf);
        } else if self.level == 0 {
            // atajo: no hay sonido
            return;
        }
        self.low_pass_filter(buf);
    }

    /// `Player_V2::generatePCjrSamples`: canales 0-2 cuadrados, canal 3 de ruido.
    fn generate_pcjr(&mut self, chans: &[[u16; CHANNEL_WORDS]; 5], buf: &mut [i16]) {
        for s in buf.iter_mut() {
            *s = 0;
        }
        let mut hasdata = false;

        for i in 1..3 {
            let freq = chans[i][FREQ] >> 6;
            if chans[i][VOLUME] != 0 && chans[i][TIME_LEFT] != 0 {
                for j in 0..i {
                    if chans[j][VOLUME] != 0
                        && chans[j][TIME_LEFT] != 0
                        && freq == (chans[j][FREQ] >> 6)
                    {
                        // Sincroniza la fase con el canal que suena igual.
                        self.timer_count[i] = self.timer_count[j];
                        self.timer_output ^=
                            (1u32 << i) & (self.timer_output ^ (self.timer_output << (i - j)));
                    }
                }
            }
        }

        for i in 0..4 {
            let mut freq = (chans[i][FREQ] >> 6) as i32;
            let vol = ((65_535u32 - chans[i][VOLUME] as u32) >> 12) as usize;
            if chans[i][VOLUME] == 0 || chans[i][TIME_LEFT] == 0 {
                self.timer_count[i] = self.timer_count[i]
                    .wrapping_sub(((buf.len() as u32) << FIXP_SHIFT) as i32);
                if self.timer_count[i] < 0 {
                    self.timer_count[i] = 0;
                }
            } else if i < 3 {
                hasdata = true;
                self.square_generator(i, freq, vol, 0, buf);
            } else {
                let noise_fb = if freq & 4 != 0 { FB_WNOISE } else { FB_PNOISE };
                let n = freq & 3;
                freq = if n == 3 {
                    2 * ((chans[2][FREQ] >> 6) as i32)
                } else {
                    1 << (5 + n)
                };
                hasdata = true;
                self.square_generator(i, freq, vol, noise_fb, buf);
            }
        }

        if self.level != 0 || hasdata {
            self.low_pass_filter(buf);
        }
    }
}

// ---------------------------------------------------------------------------
// Reproductor
// ---------------------------------------------------------------------------

/// Reproductor con estado de un recurso de sonido de SCUMM v2.
///
/// Es necesario que tenga estado porque la música se consume poco a poco:
/// `read_samples` avanza el intérprete de 236 Hz y el generador de onda.
/// Para efectos cortos, `render_all` lo hace de una vez.
pub struct Player {
    eng: Engine,
    synth: Synth,
    timbre: Timbre,
    /// Ticks de 236 Hz ejecutados por `read_samples`.
    ticks: u64,
}

impl Player {
    /// Crea un reproductor con el timbre por defecto: **altavoz interno**.
    ///
    /// `sample_rate` es la frecuencia de salida en Hz (se recorta a 1..=1_000_000).
    pub fn new(res: &SoundResource, sample_rate: u32) -> Player {
        Player::with_timbre(res, sample_rate, Timbre::Speaker)
    }

    /// Crea un reproductor con el timbre indicado.
    ///
    /// El recurso trae las dos pistas; si `timbre` no tiene datos
    /// (`SoundResource::has_timbre`), el reproductor nace ya terminado.
    pub fn with_timbre(res: &SoundResource, sample_rate: u32, timbre: Timbre) -> Player {
        Player {
            eng: Engine::new(&res.data, timbre),
            synth: Synth::new(sample_rate, timbre),
            timbre,
            ticks: 0,
        }
    }

    /// Devuelve hasta `n` muestras mono de 16 bits con signo; vacío cuando termina.
    ///
    /// Una vez terminado, sigue devolviendo un vector vacío. Si el recurso se
    /// queda en bucle infinito, nunca termina: hay que llamar a `stop()`.
    pub fn read_samples(&mut self, n: usize) -> Vec<i16> {
        let mut out: Vec<i16> = Vec::with_capacity(n.min(1 << 16));
        let mut scratch: Vec<i16> = Vec::new();
        self.synth.converged = false;
        while out.len() < n && !self.is_finished() {
            if (self.synth.next_tick >> FIXP_SHIFT) == 0 {
                self.synth.next_tick = self.synth.next_tick.wrapping_add(self.synth.tick_len);
                self.eng.next_tick();
                self.ticks += 1;
            }
            let avail = (self.synth.next_tick >> FIXP_SHIFT) as usize;
            let mut step = n - out.len();
            if step > avail {
                step = avail;
            }
            if step == 0 {
                step = 1;
            }
            scratch.clear();
            scratch.resize(step, 0);
            match self.timbre {
                Timbre::Speaker => self.synth.generate_spk(&self.eng.chans, &mut scratch),
                Timbre::Pcjr => self.synth.generate_pcjr(&self.eng.chans, &mut scratch),
            }
            self.synth.next_tick =
                self.synth.next_tick.wrapping_sub((step as u32) << FIXP_SHIFT);
            out.extend_from_slice(&scratch);

            if self.eng.stopped {
                self.synth.tail = self.synth.tail.saturating_add(step as u32);
                if self.synth.converged || self.synth.tail > TAIL_MAX_SAMPLES {
                    self.synth.level = 0;
                }
            }
        }
        out
    }

    /// ¿Ha terminado el sonido?
    ///
    /// Es `true` cuando el script se ha detenido y el filtro paso bajo ha
    /// decaído a cero. Un recurso con bucle infinito nunca termina por sí solo.
    pub fn is_finished(&self) -> bool {
        self.eng.stopped && self.synth.level == 0
    }

    /// Render completo de una vez (cómodo para efectos cortos).
    ///
    /// Renderiza hasta que el sonido termina o hasta 120 s, lo que ocurra antes;
    /// así un recurso con bucle infinito no se cuelga. Para música larga o con
    /// bucle, usa `read_samples`.
    pub fn render_all(&mut self) -> Vec<i16> {
        let cap = (self.synth.sample_rate as usize).saturating_mul(RENDER_ALL_MAX_SECS);
        let mut out: Vec<i16> = Vec::new();
        while !self.is_finished() && out.len() < cap {
            let chunk = self.read_samples(RENDER_CHUNK);
            if chunk.is_empty() {
                break;
            }
            out.extend_from_slice(&chunk);
        }
        out
    }

    /// Para el sonido (equivalente a `stopSound` de ScummVM).
    ///
    /// Limpia los cuatro canales; el filtro paso bajo deja un pequeño residuo
    /// que se apaga en unas pocas muestras, igual que en el original.
    pub fn stop(&mut self) {
        for i in 0..5 {
            self.eng.clear_channel(i);
        }
        self.eng.stopped = true;
    }

    /// Timbre con el que se está sintetizando.
    pub fn timbre(&self) -> Timbre {
        self.timbre
    }

    /// Frecuencia de muestreo efectiva en Hz.
    pub fn sample_rate(&self) -> u32 {
        self.synth.sample_rate
    }

    /// Frecuencias actuales de los 4 canales, en unidades del recurso (no Hz).
    ///
    /// Para el altavoz interno, la frecuencia audible es `1193000 / valor`;
    /// para el PCjr, `111860 / (valor >> 6)`. Es una ayuda de depuración y de
    /// validación del render.
    pub fn channel_freqs(&self) -> [u16; 4] {
        self.eng.freqs()
    }

    /// Ticks de 236 Hz ejecutados hasta ahora.
    ///
    /// Con `sample_rate` y `read_samples` se puede sincronizar el sonido con
    /// la lógica del juego: `ticks / 236` son los segundos transcurridos.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// `music_timer` del canal 0 (`Player_V2Base::getMusicTimer` en juegos v2).
    ///
    /// Lo escribe el opcode 0xFF con registro 46; el integrador puede usarlo
    /// para sincronizar scripts con la música.
    pub fn music_timer(&self) -> u16 {
        self.eng.music_timer()
    }
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn rd_u8(data: &[u8], p: usize) -> u8 {
    data.get(p).copied().unwrap_or(0)
}

fn rd_u16(data: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([rd_u8(data, p), rd_u8(data, p + 1)])
}
