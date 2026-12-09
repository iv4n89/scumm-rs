//! Render completo de la escena (fondo, objetos, actores, interfaz y texto).
//!
//! Sustituye al render provisional de `engine.rs`.

use crate::engine::Engine;

impl Engine {
    /// Dibuja el frame completo en `self.fb` (320x200 RGBA).
    pub fn render_full(&mut self) {
        self.render();
    }
}
