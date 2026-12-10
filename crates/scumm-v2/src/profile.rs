//! Perfil de juego: lo que cambia de un juego SCUMM v2 a otro y no esta en
//! sus ficheros de datos (textos del menu, personajes jugables, nombres de
//! salas para el panel y avisos de callejon sin salida).
//!
//! Cada port define un `GameProfile` y lo registra con [`game!`]:
//!
//! ```ignore
//! static PROFILE: scumm_v2::GameProfile = scumm_v2::GameProfile {
//!     title: "MANIAC MANSION",
//!     party_label: "Chavales",
//!     party: &[1, 2, 3, 4, 5, 6, 7],
//!     ..scumm_v2::GameProfile::DEFAULT
//! };
//! scumm_v2::game!(PROFILE);
//! ```
//!
//! Los textos van sin tildes: la fuente de SCUMM v2 no las tiene.

use crate::engine::Engine;

/// Aviso de callejon sin salida (deadends.rs).
pub struct DeadEnd {
    /// Texto del aviso, en lineas de 40 caracteres como mucho.
    pub text: &'static [&'static str],
    /// Devuelve true mientras la partida no tiene solucion.
    pub check: fn(&Engine) -> bool,
}

/// Idioma de los datos del juego: decide las preposiciones de la frase de
/// verbos (drawPreposition) y la fuente.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    English,
    German,
    French,
    Italian,
    Spanish,
    Russian,
    Hebrew,
    Catalan,
}

impl Language {
    /// ScummEngine_v2::drawPreposition: preposiciones 0..=4.
    pub fn prepositions(self) -> [&'static str; 5] {
        match self {
            Language::English => [" ", " in", " with", " on", " to"],
            Language::German => [" ", " mit", " mit", " mit", " zu"],
            Language::French => [" ", " dans", " avec", " sur", " <"],
            Language::Italian => [" ", " in", " con", " su", " a"],
            Language::Spanish => [" ", " en", " con", " en", " a"],
            Language::Russian => [" ", " \x7f", " \x7f", " na", " \x7f"],
            Language::Hebrew => [" ", " B", " SN", " SM", " M"],
            Language::Catalan => [" ", " en", " amb", " en", " a"],
        }
    }

    /// Fuente del juego. De las variantes por idioma de ScummVM solo esta
    /// portada la española; el resto usa la base (ver scumm-charset).
    pub fn font(self) -> scumm_charset::Font {
        match self {
            Language::Spanish => scumm_charset::Font::v2_spanish(),
            _ => scumm_charset::Font::v2(),
        }
    }
}

pub struct GameProfile {
    /// Idioma de los datos del juego.
    pub language: Language,
    /// Titulo del menu del juego (en mayusculas queda mejor).
    pub title: &'static str,
    /// Nombre del panel de personajes en el menu ("Chavales").
    pub party_label: &'static str,
    /// Actores jugables (valores de VAR_EGO). Vacio: sin panel.
    pub party: &'static [u8],
    /// Nombre de una sala para el panel; None muestra "sala N".
    pub room_name: fn(i32) -> Option<&'static str>,
    /// Reglas de callejon sin salida.
    pub dead_ends: &'static [DeadEnd],
    /// Arreglos de fallos del juego original, como los WORKAROUND de
    /// ScummVM: se consultan en el opcode startScript con el numero de
    /// guion. Devolver false ignora la orden.
    pub on_start_script: fn(&mut crate::Engine, i32) -> bool,
    /// Igual para el opcode stopScript (numero tal cual, 0 = el actual).
    pub on_stop_script: fn(&mut crate::Engine, i32) -> bool,
}

impl GameProfile {
    pub const DEFAULT: GameProfile = GameProfile {
        language: Language::English,
        title: "SCUMM",
        party_label: "Personajes",
        party: &[],
        room_name: |_| None,
        dead_ends: &[],
        on_start_script: |_, _| true,
        on_stop_script: |_, _| true,
    };
}

extern "Rust" {
    fn __scumm_game_profile() -> &'static GameProfile;
}

/// Perfil registrado por el port con [`game!`].
pub fn current() -> &'static GameProfile {
    // SAFETY: el simbolo lo define game!() con esta misma firma.
    unsafe { __scumm_game_profile() }
}

/// Registra el perfil del juego. Se llama una vez, en el crate del port.
#[macro_export]
macro_rules! game {
    ($profile:expr) => {
        #[no_mangle]
        fn __scumm_game_profile() -> &'static $crate::GameProfile {
            &$profile
        }
    };
}
