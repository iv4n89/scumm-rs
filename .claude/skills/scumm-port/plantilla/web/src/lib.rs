//! {{TITULO}} (SCUMM v2, DOS) en el navegador.
//!
//! El motor es scumm-rs (crate scumm-v2); aqui solo esta lo propio de este
//! juego. El resto del port es web/game.js y la plantilla web del motor (ver
//! build.sh).

use scumm_v2::{GameProfile, Language};

static PROFILE: GameProfile = GameProfile {
    language: Language::{{IDIOMA}},
    title: "{{TITULO_MENU}}",
    // Rellenar solo con datos comprobados (ver la skill scumm-port):
    // party_label: "Personajes",
    // party: &[1, 2, 3, 4],
    // room_name,
    // dead_ends: DEAD_ENDS,
    ..GameProfile::DEFAULT
};

scumm_v2::game!(PROFILE);
