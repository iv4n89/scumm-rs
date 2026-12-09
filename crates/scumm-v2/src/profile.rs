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

pub struct GameProfile {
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
}

impl GameProfile {
    pub const DEFAULT: GameProfile = GameProfile {
        title: "SCUMM",
        party_label: "Personajes",
        party: &[],
        room_name: |_| None,
        dead_ends: &[],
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
